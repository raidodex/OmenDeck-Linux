//! Verifies CLI `doctor` redacts sensitive identifiers by default.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

type TestResult = Result<(), Box<dyn Error>>;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, std::io::Error> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn doctor_redacts_by_default_and_honors_unredacted_opt_out() -> TestResult {
    let tmp = TempDirGuard::new("omendeck-doctor-redact")?;
    let dmi = tmp.path().join("sys/class/dmi/id");
    fs::create_dir_all(&dmi)?;
    fs::write(dmi.join("sys_vendor"), "HP\n")?;
    fs::write(dmi.join("board_name"), "SYN9\n")?;
    fs::write(dmi.join("product_serial"), "SERIAL_SECRET_999\n")?;
    fs::write(
        dmi.join("product_uuid"),
        "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee\n",
    )?;

    let bin = env!("CARGO_BIN_EXE_omendeck-linux");

    // Default (no --redact flag) must redact.
    let out_default = Command::new(bin)
        .args(["doctor", "--json", "--sysfs-root"])
        .arg(tmp.path())
        .output()?;
    assert!(out_default.status.success());
    let default_json = String::from_utf8(out_default.stdout)?;
    assert!(default_json.contains("\"redacted\": true"));
    assert!(!default_json.contains("SERIAL_SECRET_999"));
    assert!(!default_json.contains("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"));

    // Explicit --redact remains accepted for backwards compatibility.
    let out_redact = Command::new(bin)
        .args(["doctor", "--json", "--redact", "--sysfs-root"])
        .arg(tmp.path())
        .output()?;
    assert!(out_redact.status.success());
    let redact_json = String::from_utf8(out_redact.stdout)?;
    assert!(redact_json.contains("\"redacted\": true"));
    assert!(!redact_json.contains("SERIAL_SECRET_999"));

    // Explicit --unredacted opts out cleanly.
    let out_raw = Command::new(bin)
        .args(["doctor", "--json", "--unredacted", "--sysfs-root"])
        .arg(tmp.path())
        .output()?;
    assert!(out_raw.status.success());
    let raw_json = String::from_utf8(out_raw.stdout)?;
    assert!(raw_json.contains("\"redacted\": false"));
    assert!(raw_json.contains("SERIAL_SECRET_999"));
    Ok(())
}
