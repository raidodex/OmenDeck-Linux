//! Narrow allowlist privileged helper engine.
//!
//! Only `set_platform_profile` is defined in v0.1, validated against dynamically
//! advertised kernel choices and safe sysfs paths. No shell execution, no raw EC
//! writes, and no PWM overrides exist here.

use omendeck_core::OmenDeckError;
use omendeck_hardware::platform::parse_choices;
use omendeck_hardware::{FsRoot, SafeSysfs};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Hard cap on JSON request payload size accepted on stdin or socket.
pub const MAX_REQUEST_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum HelperRequest {
    SetPlatformProfile {
        /// Optional relative provider directory (e.g. `sys/class/platform-profile/platform-profile-0`).
        /// When omitted, selects the first modern class device, else legacy ACPI fallback.
        provider: Option<String>,
        /// Profile string that must match the provider's dynamically advertised `choices`.
        value: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperResponse {
    pub ok: bool,
    pub action: String,
    pub provider: Option<String>,
    pub readback: Option<String>,
    pub message: String,
}

/// Validates and optionally applies a typed helper request under `root`.
///
/// When `allow_writes` is `false` (default in v0.1), performs full validation and returns
/// `OmenDeckError::DisabledBySafety` without modifying sysfs.
pub fn handle_request_json(
    raw_json: &[u8],
    root: &FsRoot,
    allow_writes: bool,
) -> Result<HelperResponse, OmenDeckError> {
    if raw_json.len() > MAX_REQUEST_BYTES {
        return Err(OmenDeckError::SizeLimitExceeded(format!(
            "helper request exceeds {MAX_REQUEST_BYTES} bytes"
        )));
    }
    let req: HelperRequest = serde_json::from_slice(raw_json).map_err(|e| {
        OmenDeckError::InvalidRequest(format!("malformed or disallowed request: {e}"))
    })?;
    handle_request(&req, root, allow_writes)
}

pub fn handle_request(
    req: &HelperRequest,
    root: &FsRoot,
    allow_writes: bool,
) -> Result<HelperResponse, OmenDeckError> {
    match req {
        HelperRequest::SetPlatformProfile { provider, value } => {
            validate_profile_token(value)?;
            let sysfs = SafeSysfs::new(root.clone());
            let (profile_rel, choices_rel) = resolve_allowed_provider(&sysfs, provider.as_deref())?;
            let choices_raw = sysfs.read_trimmed(&choices_rel)?;
            let choices = parse_choices(choices_raw);
            if !choices.iter().any(|c| c == value) {
                return Err(OmenDeckError::InvalidRequest(format!(
                    "profile '{value}' is not advertised in choices [{}]",
                    choices.join(", ")
                )));
            }

            let target_path = sysfs.resolve_safe(&profile_rel)?;
            if !allow_writes {
                return Err(OmenDeckError::DisabledBySafety(format!(
                    "validated '{value}' for '/{profile_rel}', but live writes are disabled in v0.1"
                )));
            }

            write_no_follow(&target_path, value, &profile_rel)?;
            let readback = sysfs.read_trimmed(&profile_rel)?;
            let ok = readback == *value;
            Ok(HelperResponse {
                ok,
                action: "set_platform_profile".to_string(),
                provider: Some(format!("/{profile_rel}")),
                readback: Some(readback),
                message: if ok {
                    "platform profile updated and verified via readback".to_string()
                } else {
                    "write succeeded but readback did not match requested value".to_string()
                },
            })
        }
    }
}

fn validate_profile_token(value: &str) -> Result<(), OmenDeckError> {
    if value.is_empty() || value.len() > 32 || value.starts_with('-') {
        return Err(OmenDeckError::InvalidRequest(
            "profile value length or leading character invalid".to_string(),
        ));
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(OmenDeckError::InvalidRequest(
            "profile value contains disallowed characters".to_string(),
        ));
    }
    Ok(())
}

fn resolve_allowed_provider(
    sysfs: &SafeSysfs,
    requested: Option<&str>,
) -> Result<(String, String), OmenDeckError> {
    if let Some(rel) = requested {
        let trimmed = rel.trim_start_matches('/').trim_end_matches('/');
        if trimmed.contains("..") || trimmed.contains('\0') {
            return Err(OmenDeckError::UnsafePath(rel.to_string()));
        }
        if is_valid_class_provider_dir(trimmed) {
            return Ok((format!("{trimmed}/profile"), format!("{trimmed}/choices")));
        }
        if trimmed == "sys/firmware/acpi/platform_profile" || trimmed == "sys/firmware/acpi" {
            return Ok((
                "sys/firmware/acpi/platform_profile".to_string(),
                "sys/firmware/acpi/platform_profile_choices".to_string(),
            ));
        }
        return Err(OmenDeckError::UnsafePath(format!(
            "provider path not in allowlist: {rel}"
        )));
    }

    if let Ok(entries) = sysfs.read_dir_names("sys/class/platform-profile") {
        if let Some(first) = entries
            .into_iter()
            .find(|e| e.starts_with("platform-profile-"))
        {
            let base = format!("sys/class/platform-profile/{first}");
            return Ok((format!("{base}/profile"), format!("{base}/choices")));
        }
    }
    if sysfs
        .exists_no_follow("sys/firmware/acpi/platform_profile")
        .unwrap_or(false)
    {
        return Ok((
            "sys/firmware/acpi/platform_profile".to_string(),
            "sys/firmware/acpi/platform_profile_choices".to_string(),
        ));
    }
    Err(OmenDeckError::Unavailable(
        "no allowlisted platform-profile provider found".to_string(),
    ))
}

fn is_valid_class_provider_dir(trimmed: &str) -> bool {
    let Some(suffix) = trimmed.strip_prefix("sys/class/platform-profile/platform-profile-") else {
        return false;
    };
    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
}

fn write_no_follow(path: &Path, value: &str, rel: &str) -> Result<(), OmenDeckError> {
    let mut opts = OpenOptions::new();
    opts.write(true).truncate(false);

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

    let mut file = opts
        .open(path)
        .map_err(|_| OmenDeckError::PermissionDenied(rel.to_string()))?;
    file.write_all(value.as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Ensures callers cannot pass arbitrary host paths outside `FsRoot::host()`.
pub fn default_host_root() -> FsRoot {
    FsRoot::from_path(PathBuf::from("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn rejects_traversal_unknown_ops_invalid_choices_and_oversize(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let base = tmp
            .path()
            .join("sys/class/platform-profile/platform-profile-0");
        fs::create_dir_all(&base)?;
        fs::write(base.join("choices"), "low-power balanced performance\n")?;
        fs::write(base.join("profile"), "balanced\n")?;
        let root = FsRoot::from_path(tmp.path());

        let big = vec![b' '; MAX_REQUEST_BYTES + 1];
        assert!(matches!(
            handle_request_json(&big, &root, false),
            Err(OmenDeckError::SizeLimitExceeded(_))
        ));

        let bad_op = br#"{"op":"write_ec","reg":1}"#;
        assert!(matches!(
            handle_request_json(bad_op, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        let bad_path = br#"{"op":"set_platform_profile","provider":"sys/class/hwmon/hwmon0/pwm1_enable","value":"balanced"}"#;
        assert!(matches!(
            handle_request_json(bad_path, &root, true),
            Err(OmenDeckError::UnsafePath(_))
        ));

        let traversal =
            br#"{"op":"set_platform_profile","provider":"../etc/shadow","value":"balanced"}"#;
        assert!(matches!(
            handle_request_json(traversal, &root, true),
            Err(OmenDeckError::UnsafePath(_))
        ));

        let bad_choice = br#"{"op":"set_platform_profile","value":"turbo-hack"}"#;
        assert!(matches!(
            handle_request_json(bad_choice, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        let shell_inj = br#"{"op":"set_platform_profile","value":"balanced;id"}"#;
        assert!(matches!(
            handle_request_json(shell_inj, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        let newline_inj = br#"{"op":"set_platform_profile","value":"balanced\n"}"#;
        assert!(matches!(
            handle_request_json(newline_inj, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        let extra_field = br#"{"op":"set_platform_profile","value":"balanced","cmd":"id"}"#;
        assert!(matches!(
            handle_request_json(extra_field, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        let valid_v01 = br#"{"op":"set_platform_profile","value":"performance"}"#;
        assert!(matches!(
            handle_request_json(valid_v01, &root, false),
            Err(OmenDeckError::DisabledBySafety(_))
        ));

        let applied = handle_request_json(valid_v01, &root, true)?;
        assert!(applied.ok);
        assert_eq!(applied.readback.as_deref(), Some("performance"));

        let flag_like = br#"{"op":"set_platform_profile","value":"-balanced"}"#;
        assert!(matches!(
            handle_request_json(flag_like, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));

        assert!(matches!(
            handle_request_json(b"", &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));
        assert!(matches!(
            handle_request_json(b"{oops", &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));
        let non_digit = br#"{"op":"set_platform_profile","provider":"sys/class/platform-profile/platform-profile-abc","value":"balanced"}"#;
        assert!(matches!(
            handle_request_json(non_digit, &root, true),
            Err(OmenDeckError::UnsafePath(_))
        ));
        let uppercase = br#"{"op":"set_platform_profile","value":"PERFORMANCE"}"#;
        assert!(matches!(
            handle_request_json(uppercase, &root, true),
            Err(OmenDeckError::InvalidRequest(_))
        ));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn unix_helper_rejects_leaf_symlink_profile_escape() -> Result<(), Box<dyn std::error::Error>> {
        use std::os::unix::fs::symlink;

        let tmp = TempDir::new()?;
        let outside = TempDir::new()?;
        let victim = outside.path().join("victim");
        fs::write(&victim, "original")?;

        let base = tmp
            .path()
            .join("sys/class/platform-profile/platform-profile-0");
        fs::create_dir_all(&base)?;
        fs::write(base.join("choices"), "low-power balanced performance\n")?;
        symlink(&victim, base.join("profile"))?;

        let req = br#"{"op":"set_platform_profile","value":"performance"}"#;
        assert!(matches!(
            handle_request_json(req, &FsRoot::from_path(tmp.path()), true),
            Err(OmenDeckError::UnsafePath(_))
        ));
        assert_eq!(fs::read_to_string(&victim)?, "original");

        // Directory symlink escaping sys root must also be rejected.
        let tmp2 = TempDir::new()?;
        fs::create_dir_all(tmp2.path().join("sys/class/platform-profile"))?;
        symlink(
            outside.path(),
            tmp2.path()
                .join("sys/class/platform-profile/platform-profile-0"),
        )?;
        assert!(matches!(
            handle_request_json(req, &FsRoot::from_path(tmp2.path()), true),
            Err(OmenDeckError::UnsafePath(_))
        ));
        Ok(())
    }
}
