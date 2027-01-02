//! Integration tests verifying CLI fan-write safety hold and intact read-only fan telemetry.

use omendeck_core::FAN_CONTROL_SAFETY_HOLD_REASON;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

type TestResult = Result<(), Box<dyn Error>>;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_omendeck-linux")
}

fn write_file(root: &Path, rel: &str, content: &str) -> TestResult {
    let p = root.join(rel);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(p, content)?;
    Ok(())
}

fn make_temp_mock(tag: &str) -> Result<std::path::PathBuf, Box<dyn Error>> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = std::env::temp_dir().join(format!("omendeck-cli-safety-{tag}-{nanos}"));
    fs::create_dir_all(&dir)?;
    write_file(&dir, "sys/class/dmi/id/sys_vendor", "HP\n")?;
    write_file(&dir, "sys/class/dmi/id/board_name", "8C78\n")?;
    write_file(
        &dir,
        "sys/class/platform-profile/platform-profile-0/name",
        "hp-wmi\n",
    )?;
    write_file(
        &dir,
        "sys/class/platform-profile/platform-profile-0/choices",
        "low-power balanced performance\n",
    )?;
    write_file(
        &dir,
        "sys/class/platform-profile/platform-profile-0/profile",
        "performance\n",
    )?;
    write_file(&dir, "sys/class/hwmon/hwmon9/name", "hp\n")?;
    write_file(&dir, "sys/class/hwmon/hwmon9/fan1_input", "2500\n")?;
    write_file(&dir, "sys/class/hwmon/hwmon9/fan2_input", "2400\n")?;
    write_file(&dir, "sys/class/hwmon/hwmon9/pwm1_enable", "2\n")?;
    Ok(dir)
}

#[test]
fn cli_rejects_auto_and_full_speed_writes_immediately() -> TestResult {
    for args in [
        &["fan", "set", "full-speed"][..],
        &["fan", "set", "auto"][..],
        &[
            "fan",
            "set",
            "full-speed",
            "--acknowledge-uncertain-controller",
        ][..],
        &["fan", "set", "auto", "--acknowledge-uncertain-controller"][..],
        &["fan", "set", "manual"][..],
    ] {
        let out = Command::new(bin()).args(args).output()?;
        assert!(!out.status.success(), "expected failure for {args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(FAN_CONTROL_SAFETY_HOLD_REASON),
            "unexpected stderr for {args:?}: {stderr}"
        );
    }
    Ok(())
}

#[test]
fn cli_fan_get_and_doctor_preserve_read_only_telemetry_and_profile_eligibility() -> TestResult {
    let mock = make_temp_mock("get")?;
    let fan_out = Command::new(bin())
        .args(["fan", "get", "--sysfs-root"])
        .arg(&mock)
        .output()?;
    assert!(fan_out.status.success());
    let stdout = String::from_utf8_lossy(&fan_out.stdout);
    assert!(stdout.contains("hp/fan1_input: 2500 RPM"), "{stdout}");
    assert!(stdout.contains("hp/fan2_input: 2400 RPM"), "{stdout}");
    assert!(stdout.contains("pwm1_enable: 2 (Auto)"), "{stdout}");
    assert!(stdout.contains("fan_control_eligible: false"), "{stdout}");
    assert!(stdout.contains(FAN_CONTROL_SAFETY_HOLD_REASON), "{stdout}");

    let doc_out = Command::new(bin())
        .args(["doctor", "--json", "--sysfs-root"])
        .arg(&mock)
        .output()?;
    assert!(doc_out.status.success());
    let json = String::from_utf8_lossy(&doc_out.stdout);
    assert!(json.contains("\"fan_control_eligible\": false"));
    assert!(json.contains("\"profile_control_eligible\": true"));
    assert!(json.contains("\"rpm\": 2500"));
    assert!(json.contains("\"rpm\": 2400"));
    assert!(json.contains(FAN_CONTROL_SAFETY_HOLD_REASON));

    let _ = fs::remove_dir_all(&mock);
    Ok(())
}
