//! User-configurable runtime settings with safe XDG persistence (no secrets).

use crate::OmenDeckError;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_SETTINGS_BYTES: u64 = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Background telemetry refresh interval in milliseconds (clamped to safe bounds).
    pub poll_interval_ms: u64,
    /// Number of real samples retained in UI history ring buffers.
    pub history_capacity: usize,
    /// Default redaction state for exported diagnostic reports.
    pub redact_by_default: bool,
    /// Experimental write controls stay strictly disabled in v0.1.
    pub enable_experimental_writes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            poll_interval_ms: 2_000,
            history_capacity: 120,
            redact_by_default: true,
            enable_experimental_writes: false,
        }
    }
}

impl Settings {
    /// Clamps poll interval to `[500 ms, 30_000 ms]` so background polling cannot spin CPU.
    pub fn clamped_poll_interval_ms(&self) -> u64 {
        self.poll_interval_ms.clamp(500, 30_000)
    }

    /// Clamps ring-buffer capacity to `[10, 600]` samples so memory stays strictly bounded.
    pub fn clamped_history_capacity(&self) -> usize {
        self.history_capacity.clamp(10, 600)
    }

    /// Resolves the XDG config path (`$XDG_CONFIG_HOME/omendeck-linux/settings.json`).
    pub fn default_path() -> Option<PathBuf> {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join("omendeck-linux/settings.json"));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join(".config/omendeck-linux/settings.json"));
            }
        }
        None
    }

    /// Loads settings from `path`, returning sanitized defaults if missing or corrupt.
    pub fn load_from(path: &Path) -> Self {
        let Ok(file) = File::open(path) else {
            return Self::default();
        };
        let mut buf = Vec::new();
        if file
            .take(MAX_SETTINGS_BYTES + 1)
            .read_to_end(&mut buf)
            .is_err()
        {
            return Self::default();
        }
        if buf.len() as u64 > MAX_SETTINGS_BYTES {
            return Self::default();
        }
        let mut parsed: Self = match serde_json::from_slice(&buf) {
            Ok(s) => s,
            Err(_) => return Self::default(),
        };
        parsed.poll_interval_ms = parsed.clamped_poll_interval_ms();
        parsed.history_capacity = parsed.clamped_history_capacity();
        // v0.1 safety invariant: persisted config cannot silently unlock hardware writes.
        parsed.enable_experimental_writes = false;
        parsed
    }

    /// Saves settings atomically via a sibling temporary file + rename.
    pub fn save_to(&self, path: &Path) -> Result<(), OmenDeckError> {
        let parent = path.parent().ok_or_else(|| {
            OmenDeckError::InvalidRequest("settings path has no parent directory".to_string())
        })?;
        fs::create_dir_all(parent)?;
        let mut sanitized = self.clone();
        sanitized.poll_interval_ms = sanitized.clamped_poll_interval_ms();
        sanitized.history_capacity = sanitized.clamped_history_capacity();
        sanitized.enable_experimental_writes = false;

        let json = serde_json::to_vec_pretty(&sanitized).map_err(|e| OmenDeckError::Parse {
            source_name: "settings.json".to_string(),
            message: e.to_string(),
        })?;
        let tmp_path = parent.join(".settings.json.tmp");
        let mut file = File::create(&tmp_path)?;
        file.write_all(&json)?;
        file.flush()?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn roundtrip_clamps_bounds_and_keeps_writes_disabled() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = TempDir::new()?;
        let path = tmp.path().join("cfg/settings.json");
        let s = Settings {
            poll_interval_ms: 50,
            history_capacity: 99_999,
            redact_by_default: false,
            enable_experimental_writes: true,
        };
        s.save_to(&path)?;
        let loaded = Settings::load_from(&path);
        assert_eq!(loaded.poll_interval_ms, 500);
        assert_eq!(loaded.history_capacity, 600);
        assert!(!loaded.redact_by_default);
        assert!(!loaded.enable_experimental_writes);
        Ok(())
    }

    #[test]
    fn corrupt_settings_fall_back_to_defaults() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let path = tmp.path().join("settings.json");
        fs::write(&path, b"{not valid json")?;
        assert_eq!(Settings::load_from(&path), Settings::default());
        Ok(())
    }
}
