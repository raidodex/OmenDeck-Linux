//! Safe, bounded, traversal- and symlink-resistant sysfs/proc/dev reader.
//!
//! Real Linux kernels expose `/sys/class/<subsystem>/<entry>` (e.g. `hwmon/hwmon7`,
//! `platform-profile/platform-profile-0`, `power_supply/BAT0`, `leds/hp::*`) as
//! symlinks pointing into `/sys/devices/...`, and Ubuntu 24.04 symlinks
//! `/etc/os-release` to `../usr/lib/os-release`.
//!
//! This module therefore:
//! - Rejects `..`, root prefixes, Windows prefixes, and null bytes unconditionally.
//! - Rejects leaf attribute symlinks and enforces `O_NOFOLLOW` on supported Linux targets.
//! - Allows intermediate `/sys/class/<subsys>/<entry>` symlinks ONLY when their canonical
//!   target stays strictly inside `<canonical_root>/sys/`.
//! - Allows no symlinks anywhere outside `/sys/class/`.

use omendeck_core::{OmenDeckError, MAX_SYSFS_READ_BYTES};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

/// Injectable filesystem root (`/` on Linux hosts, `TempDir` in tests and `--sysfs-root`).
#[derive(Debug, Clone)]
pub struct FsRoot {
    root: PathBuf,
}

impl FsRoot {
    pub fn host() -> Self {
        Self {
            root: PathBuf::from("/"),
        }
    }

    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        Self { root: path.into() }
    }

    pub fn as_path(&self) -> &Path {
        &self.root
    }
}

/// Safe read-only interface over an `FsRoot`.
#[derive(Debug, Clone)]
pub struct SafeSysfs {
    root: FsRoot,
    max_bytes: u64,
}

impl SafeSysfs {
    pub fn new(root: FsRoot) -> Self {
        Self {
            root,
            max_bytes: MAX_SYSFS_READ_BYTES,
        }
    }

    pub fn with_max_bytes(root: FsRoot, max_bytes: u64) -> Self {
        Self {
            root,
            max_bytes: max_bytes.max(1),
        }
    }

    pub fn root(&self) -> &FsRoot {
        &self.root
    }

    /// Resolves a relative virtual path (e.g. `sys/class/dmi/id/board_name`) safely under `FsRoot`.
    /// Intermediate symlinks inside `sys/class/<subsys>/<entry>` are allowed only if they stay
    /// strictly inside `<canonical_root>/sys/`. Leaf symlinks are always rejected.
    pub fn resolve_safe(&self, rel: &str) -> Result<PathBuf, OmenDeckError> {
        if rel.is_empty() || rel.contains('\0') {
            return Err(OmenDeckError::UnsafePath(rel.to_string()));
        }
        let rel_path = Path::new(rel);
        let segments: Vec<&str> = rel_path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .collect();
        let mut raw_count = 0usize;
        for comp in rel_path.components() {
            match comp {
                Component::Normal(_) => raw_count += 1,
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(OmenDeckError::UnsafePath(rel.to_string()));
                }
            }
        }
        if raw_count == 0 {
            return Err(OmenDeckError::UnsafePath(rel.to_string()));
        }

        let mut current = self.root.root.clone();
        let mut seen = 0usize;
        for comp in rel_path.components() {
            let Component::Normal(seg) = comp else {
                continue;
            };
            seen += 1;
            let is_leaf = seen == raw_count;
            current.push(seg);

            if let Ok(meta) = fs::symlink_metadata(&current) {
                if meta.file_type().is_symlink() {
                    if !is_leaf && is_sys_class_entry(&segments, seen) {
                        self.verify_stays_in_sys(&current, rel)?;
                        // Re-anchor `current` to canonical target inside `<root>/sys/`.
                        current = fs::canonicalize(&current).map_err(|e| {
                            OmenDeckError::UnsafePath(format!(
                                "symlink canonicalize failed ({rel}): {e}"
                            ))
                        })?;
                    } else {
                        return Err(OmenDeckError::UnsafePath(format!(
                            "symlink rejected: {rel}"
                        )));
                    }
                }
            }
        }
        Ok(current)
    }

    fn verify_stays_in_sys(&self, link_path: &Path, rel: &str) -> Result<(), OmenDeckError> {
        let sys_dir = fs::canonicalize(self.root.root.join("sys")).map_err(|e| {
            OmenDeckError::UnsafePath(format!("cannot canonicalize sys root ({rel}): {e}"))
        })?;
        let target = fs::canonicalize(link_path).map_err(|e| {
            OmenDeckError::UnsafePath(format!("dangling or unreadable symlink ({rel}): {e}"))
        })?;
        if !target.starts_with(&sys_dir) {
            return Err(OmenDeckError::UnsafePath(format!(
                "sys/class symlink escapes sys root: {rel}"
            )));
        }
        Ok(())
    }

    /// Checks whether a relative path exists without following a leaf symlink or opening device nodes.
    pub fn exists_no_follow(&self, rel: &str) -> Result<bool, OmenDeckError> {
        let full = self.resolve_safe(rel)?;
        match fs::symlink_metadata(&full) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                Err(OmenDeckError::PermissionDenied(rel.to_string()))
            }
            Err(e) => Err(OmenDeckError::Io(e)),
        }
    }

    /// Reads a UTF-8 file safely with bounded size and `O_NOFOLLOW` on supported Linux targets.
    pub fn read_trimmed(&self, rel: &str) -> Result<String, OmenDeckError> {
        let full = self.resolve_safe(rel)?;
        let file = open_readonly_no_follow(&full, rel)?;
        let mut buf = Vec::new();
        file.take(self.max_bytes + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > self.max_bytes {
            return Err(OmenDeckError::SizeLimitExceeded(rel.to_string()));
        }
        let text = String::from_utf8(buf).map_err(|e| OmenDeckError::Parse {
            source_name: rel.to_string(),
            message: e.to_string(),
        })?;
        Ok(text.trim().to_string())
    }

    /// Reads `/usr/lib/os-release` first (the real file on Ubuntu 24.04), falling back to
    /// non-symlink `etc/os-release` for mock fixtures.
    pub fn read_os_release(&self) -> Result<String, OmenDeckError> {
        match self.read_trimmed("usr/lib/os-release") {
            Ok(s) => Ok(s),
            Err(OmenDeckError::Unavailable(_)) => self.read_trimmed("etc/os-release"),
            Err(e) => Err(e),
        }
    }

    /// Lists direct child entry names under a relative directory, sorted deterministically.
    pub fn read_dir_names(&self, rel: &str) -> Result<Vec<String>, OmenDeckError> {
        // For reading the directory itself (e.g. `sys/class/hwmon/hwmon7`), allow a verified
        // `sys/class/<subsys>/<entry>` symlink pointing inside `<root>/sys/`.
        let full = self.resolve_dir_safe(rel)?;
        let iter = match fs::read_dir(&full) {
            Ok(it) => it,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(OmenDeckError::Unavailable(rel.to_string()));
            }
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                return Err(OmenDeckError::PermissionDenied(rel.to_string()));
            }
            Err(e) => return Err(OmenDeckError::Io(e)),
        };
        let mut names = Vec::new();
        for entry in iter {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.contains("..") {
                continue;
            }
            names.push(name);
        }
        names.sort();
        Ok(names)
    }

    fn resolve_dir_safe(&self, rel: &str) -> Result<PathBuf, OmenDeckError> {
        let rel_path = Path::new(rel);
        let segments: Vec<&str> = rel_path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .collect();
        if is_sys_class_entry(&segments, segments.len()) {
            let mut raw = self.root.root.clone();
            for comp in rel_path.components() {
                match comp {
                    Component::Normal(seg) => raw.push(seg),
                    Component::CurDir => {}
                    Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                        return Err(OmenDeckError::UnsafePath(rel.to_string()));
                    }
                }
            }
            if let Ok(meta) = fs::symlink_metadata(&raw) {
                if meta.file_type().is_symlink() {
                    self.verify_stays_in_sys(&raw, rel)?;
                    return fs::canonicalize(&raw).map_err(|e| {
                        OmenDeckError::UnsafePath(format!(
                            "symlink canonicalize failed ({rel}): {e}"
                        ))
                    });
                }
            }
        }
        self.resolve_safe(rel)
    }
}

/// True only for segment index 4 (`sys`, `class`, `<subsys>`, `<entry>`).
fn is_sys_class_entry(segments: &[&str], seen_1based: usize) -> bool {
    seen_1based == 4
        && segments.len() >= 4
        && segments[0] == "sys"
        && segments[1] == "class"
        && matches!(
            segments[2],
            "hwmon" | "platform-profile" | "power_supply" | "leds" | "dmi"
        )
}

fn open_readonly_no_follow(full: &Path, rel: &str) -> Result<File, OmenDeckError> {
    let mut opts = OpenOptions::new();
    opts.read(true);

    #[cfg(all(
        unix,
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "x86",
            target_arch = "arm",
            target_arch = "riscv64"
        )
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        const O_NOFOLLOW: i32 = 0o400_000;
        opts.custom_flags(O_NOFOLLOW);
    }

    match opts.open(full) {
        Ok(f) => Ok(f),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            Err(OmenDeckError::Unavailable(rel.to_string()))
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            Err(OmenDeckError::PermissionDenied(rel.to_string()))
        }
        Err(e) => Err(OmenDeckError::Io(e)),
    }
}
