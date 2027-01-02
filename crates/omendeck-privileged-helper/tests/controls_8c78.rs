//! Comprehensive offline synthetic tests for `omendeck-privileged-helper` HP OMEN `8C78` controls.
//!
//! Synthetic tests validate logic and safety boundaries only — they do NOT constitute
//! physical hardware control validation.

use omendeck_core::{
    HelperErrorKind, OmenDeckError, FAN_CONTROL_SAFETY_HOLD_REASON, MAX_REQUEST_BYTES,
};
use omendeck_hardware::{CommandOutput, CommandRunner, FsRoot};
use omendeck_privileged_helper::handle_request_json_with_runner;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug, Default)]
struct MockSystemctl {
    states: BTreeMap<String, &'static str>,
}

impl MockSystemctl {
    fn with_active(unit: &str) -> Self {
        let mut states = BTreeMap::new();
        states.insert(unit.to_string(), "active");
        Self { states }
    }
}

impl CommandRunner for MockSystemctl {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        if program == "systemctl" && args.len() == 2 && args[0] == "is-active" {
            let state = self.states.get(args[1]).copied().unwrap_or("inactive");
            return Ok(CommandOutput {
                status_code: Some(if state == "active" { 0 } else { 3 }),
                stdout: format!("{state}\n"),
                stderr: String::new(),
            });
        }
        Err(OmenDeckError::Unavailable(program.to_string()))
    }
}

fn write(root: &Path, rel: &str, content: &str) -> TestResult {
    let p = root.join(rel);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(p, content)?;
    Ok(())
}

fn build_8c78_root() -> Result<TempDir, Box<dyn Error>> {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    write(r, "sys/class/dmi/id/sys_vendor", "HP\n")?;
    write(r, "sys/class/dmi/id/board_name", "8C78\n")?;
    // Put a non-hp-wmi provider at platform-profile-0 to verify dynamic `name` selection.
    write(
        r,
        "sys/class/platform-profile/platform-profile-0/name",
        "other-vendor\n",
    )?;
    write(
        r,
        "sys/class/platform-profile/platform-profile-0/choices",
        "balanced\n",
    )?;
    write(
        r,
        "sys/class/platform-profile/platform-profile-0/profile",
        "balanced\n",
    )?;
    write(
        r,
        "sys/class/platform-profile/platform-profile-1/name",
        "hp-wmi\n",
    )?;
    write(
        r,
        "sys/class/platform-profile/platform-profile-1/choices",
        "low-power balanced performance\n",
    )?;
    write(
        r,
        "sys/class/platform-profile/platform-profile-1/profile",
        "performance\n",
    )?;
    // Use non-default hwmon index to prove zero hardcoding.
    write(r, "sys/class/hwmon/hwmon11/name", "hp\n")?;
    write(r, "sys/class/hwmon/hwmon11/fan1_input", "2500\n")?;
    write(r, "sys/class/hwmon/hwmon11/fan2_input", "2500\n")?;
    write(r, "sys/class/hwmon/hwmon11/pwm1_enable", "2\n")?;
    Ok(tmp)
}

#[test]
fn profile_switching_allowlist_readback_and_provider_selection() -> TestResult {
    let tmp = build_8c78_root()?;
    let root = FsRoot::from_path(tmp.path());
    let ctl = MockSystemctl::default();

    // Eco (low-power) must target hp-wmi at platform-profile-1, never platform-profile-0.
    let eco =
        br#"{"op":"set_platform_profile","value":"low-power","expected_current":"performance"}"#;
    let resp = handle_request_json_with_runner(eco, &root, &ctl, true);
    assert!(resp.ok, "{}", resp.message);
    assert_eq!(
        resp.provider.as_deref(),
        Some("/sys/class/platform-profile/platform-profile-1/profile")
    );
    assert_eq!(resp.previous_value.as_deref(), Some("performance"));
    assert_eq!(resp.readback.as_deref(), Some("low-power"));
    assert_eq!(
        fs::read_to_string(
            tmp.path()
                .join("sys/class/platform-profile/platform-profile-0/profile")
        )?
        .trim(),
        "balanced"
    );

    // Balanced and Performance roundtrip.
    let bal = br#"{"op":"set_platform_profile","value":"balanced","expected_current":"low-power"}"#;
    let r2 = handle_request_json_with_runner(bal, &root, &ctl, true);
    assert!(r2.ok);
    assert_eq!(r2.readback.as_deref(), Some("balanced"));

    // Concurrent profile change rejected without overwriting actual value.
    let stale =
        br#"{"op":"set_platform_profile","value":"performance","expected_current":"low-power"}"#;
    let r3 = handle_request_json_with_runner(stale, &root, &ctl, true);
    assert!(!r3.ok);
    assert_eq!(r3.error_kind, Some(HelperErrorKind::ConcurrentChange));
    assert_eq!(r3.readback.as_deref(), Some("balanced"));
    assert_eq!(
        fs::read_to_string(
            tmp.path()
                .join("sys/class/platform-profile/platform-profile-1/profile")
        )?
        .trim(),
        "balanced"
    );

    // Wrong provider name explicitly rejected.
    let wrong_prov = br#"{"op":"set_platform_profile","provider":"sys/class/platform-profile/platform-profile-0","value":"balanced"}"#;
    let r4 = handle_request_json_with_runner(wrong_prov, &root, &ctl, true);
    assert!(!r4.ok);
    assert_eq!(r4.error_kind, Some(HelperErrorKind::InvalidRequest));

    // Choice missing from provider `choices` rejected.
    write(
        tmp.path(),
        "sys/class/platform-profile/platform-profile-1/choices",
        "balanced performance\n",
    )?;
    let missing_choice = br#"{"op":"set_platform_profile","value":"low-power"}"#;
    let r5 = handle_request_json_with_runner(missing_choice, &root, &ctl, true);
    assert!(!r5.ok);
    assert_eq!(r5.error_kind, Some(HelperErrorKind::InvalidRequest));

    // Disabled flag keeps sysfs untouched.
    let perf = br#"{"op":"set_platform_profile","value":"performance"}"#;
    let r6 = handle_request_json_with_runner(perf, &root, &ctl, false);
    assert!(!r6.ok);
    assert_eq!(r6.error_kind, Some(HelperErrorKind::DisabledBySafety));
    Ok(())
}

#[test]
fn fan_writes_fail_closed_for_both_modes_without_touching_sysfs() -> TestResult {
    let tmp = build_8c78_root()?;
    let root = FsRoot::from_path(tmp.path());
    let ctl = MockSystemctl::default();
    let pwm_path = tmp.path().join("sys/class/hwmon/hwmon11/pwm1_enable");
    let before_bytes = fs::read(&pwm_path)?;

    // Both Full Speed and Auto must be rejected even with allow_writes=true and clear conflicts.
    for req in [
        br#"{"op":"set_fan_mode","mode":"full_speed","expected_raw":"2"}"#.as_slice(),
        br#"{"op":"set_fan_mode","mode":"auto","expected_raw":"2"}"#.as_slice(),
        br#"{"op":"set_fan_mode","mode":"full_speed","acknowledge_uncertain_controller":true}"#
            .as_slice(),
        br#"{"op":"set_fan_mode","mode":"auto","acknowledge_uncertain_controller":true}"#
            .as_slice(),
        br#"{"op":"set_fan_mode","hwmon_device":"hwmon11","mode":"full_speed"}"#.as_slice(),
        br#"{"op":"set_fan_mode","hwmon_device":"hwmon11","mode":"auto"}"#.as_slice(),
    ] {
        let resp = handle_request_json_with_runner(req, &root, &ctl, true);
        assert!(!resp.ok, "expected refusal for {req:?}");
        assert_eq!(resp.error_kind, Some(HelperErrorKind::DisabledBySafety));
        assert_eq!(resp.message, FAN_CONTROL_SAFETY_HOLD_REASON);
        assert_eq!(resp.readback, None);
        assert_eq!(fs::read(&pwm_path)?, before_bytes);
    }

    // Even when pwm1_enable is "0" (Full Speed set externally) or "1" (manual), helper does not write.
    for initial in ["0\n", "1\n", "9\n"] {
        write(tmp.path(), "sys/class/hwmon/hwmon11/pwm1_enable", initial)?;
        let resp = handle_request_json_with_runner(
            br#"{"op":"set_fan_mode","mode":"auto","acknowledge_uncertain_controller":true}"#,
            &root,
            &ctl,
            true,
        );
        assert!(!resp.ok);
        assert_eq!(resp.error_kind, Some(HelperErrorKind::DisabledBySafety));
        assert_eq!(resp.message, FAN_CONTROL_SAFETY_HOLD_REASON);
        assert_eq!(fs::read_to_string(&pwm_path)?, initial);
    }

    // Manual mode (1) and pwm1 targets remain strictly disallowed by schema.
    for bad in [
        br#"{"op":"set_fan_mode","mode":"manual"}"#.as_slice(),
        br#"{"op":"set_fan_mode","mode":"1"}"#.as_slice(),
    ] {
        assert_eq!(
            handle_request_json_with_runner(bad, &root, &ctl, true).error_kind,
            Some(HelperErrorKind::InvalidRequest)
        );
    }

    // Even with /dev/ohman-wmi present or ohman-helper active, safety hold returns DisabledBySafety
    // with zero sysfs writes.
    write(tmp.path(), "dev/ohman-wmi", "")?;
    let conflict_ctl = MockSystemctl::with_active("ohman-helper.service");
    let r_blk = handle_request_json_with_runner(
        br#"{"op":"set_fan_mode","mode":"full_speed","acknowledge_uncertain_controller":true}"#,
        &root,
        &conflict_ctl,
        true,
    );
    assert!(!r_blk.ok);
    assert_eq!(r_blk.error_kind, Some(HelperErrorKind::DisabledBySafety));
    assert_eq!(r_blk.message, FAN_CONTROL_SAFETY_HOLD_REASON);
    assert_eq!(fs::read_to_string(&pwm_path)?, "9\n");
    Ok(())
}

#[test]
fn rejects_wrong_board_injection_and_preserves_readback_error_contract() -> TestResult {
    let ctl = MockSystemctl::default();

    // 1. Wrong board identity (HP / 8BCD) rejected.
    let wrong_board = build_8c78_root()?;
    write(wrong_board.path(), "sys/class/dmi/id/board_name", "8BCD\n")?;
    let r_b = handle_request_json_with_runner(
        br#"{"op":"set_platform_profile","value":"balanced"}"#,
        &FsRoot::from_path(wrong_board.path()),
        &ctl,
        true,
    );
    assert_eq!(r_b.error_kind, Some(HelperErrorKind::UnsupportedBoard));

    // 2. Wrong hardware vendor (Other / 8C78) rejected.
    let wrong_vendor = build_8c78_root()?;
    write(
        wrong_vendor.path(),
        "sys/class/dmi/id/sys_vendor",
        "Other\n",
    )?;
    let r_v = handle_request_json_with_runner(
        br#"{"op":"set_fan_mode","mode":"auto"}"#,
        &FsRoot::from_path(wrong_vendor.path()),
        &ctl,
        true,
    );
    assert_eq!(r_v.error_kind, Some(HelperErrorKind::UnsupportedBoard));

    // 3. Missing hp hwmon / bad RPM / missing pwm1_enable still never write on fan requests.
    let no_hwmon = build_8c78_root()?;
    fs::remove_dir_all(no_hwmon.path().join("sys/class/hwmon/hwmon11"))?;
    let r_nh = handle_request_json_with_runner(
        br#"{"op":"set_fan_mode","mode":"auto"}"#,
        &FsRoot::from_path(no_hwmon.path()),
        &ctl,
        true,
    );
    assert_eq!(r_nh.error_kind, Some(HelperErrorKind::DisabledBySafety));
    assert_eq!(r_nh.message, FAN_CONTROL_SAFETY_HOLD_REASON);

    // 4. Fail-closed provider check: missing `name` and legacy ACPI fallback while class exists.
    let unnamed = build_8c78_root()?;
    fs::remove_file(
        unnamed
            .path()
            .join("sys/class/platform-profile/platform-profile-1/name"),
    )?;
    let r_un = handle_request_json_with_runner(
        br#"{"op":"set_platform_profile","provider":"sys/class/platform-profile/platform-profile-1","value":"balanced"}"#,
        &FsRoot::from_path(unnamed.path()),
        &ctl,
        true,
    );
    assert!(!r_un.ok);
    assert_eq!(r_un.error_kind, Some(HelperErrorKind::InvalidRequest));
    let r_leg = handle_request_json_with_runner(
        br#"{"op":"set_platform_profile","provider":"sys/firmware/acpi/platform_profile","value":"balanced"}"#,
        &FsRoot::from_path(unnamed.path()),
        &ctl,
        true,
    );
    assert!(!r_leg.ok);
    assert_eq!(r_leg.error_kind, Some(HelperErrorKind::InvalidRequest));

    // 5. Post-write readback failure contract remains intact for profile writes.
    let rb_err = omendeck_privileged_helper::post_write_readback_error(
        "set_platform_profile",
        "/sys/class/platform-profile/platform-profile-1/profile".to_string(),
        "performance".to_string(),
        "balanced",
        OmenDeckError::PermissionDenied(
            "sys/class/platform-profile/platform-profile-1/profile".to_string(),
        ),
    );
    assert!(!rb_err.ok);
    assert_eq!(rb_err.error_kind, Some(HelperErrorKind::ReadbackMismatch));
    assert!(rb_err.message.contains("unverified"));
    assert!(rb_err.message.contains("Write of 'balanced' completed"));

    // 6. Oversize, unknown op, extra field, traversal, and wrong hwmon name all rejected.
    let valid = build_8c78_root()?;
    let vroot = FsRoot::from_path(valid.path());
    let big = vec![b' '; MAX_REQUEST_BYTES + 1];
    assert_eq!(
        handle_request_json_with_runner(&big, &vroot, &ctl, true).error_kind,
        Some(HelperErrorKind::InvalidRequest)
    );
    for bad in [
        br#"{"op":"write_ec","reg":1}"#.as_slice(),
        br#"{"op":"set_platform_profile","value":"balanced","cmd":"id"}"#.as_slice(),
        br#"{"op":"set_platform_profile","value":"turbo-hack"}"#.as_slice(),
        br#"{"op":"set_platform_profile","provider":"../etc/shadow","value":"balanced"}"#
            .as_slice(),
        br#"{"op":"set_fan_mode","hwmon_device":"../hp","mode":"auto"}"#.as_slice(),
    ] {
        assert!(!handle_request_json_with_runner(bad, &vroot, &ctl, true).ok);
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn unix_helper_rejects_symlinks_and_permission_denied() -> TestResult {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let tmp = build_8c78_root()?;
    let outside = TempDir::new()?;
    let victim = outside.path().join("victim");
    fs::write(&victim, "orig")?;
    let ctl = MockSystemctl::default();

    // Leaf symlink on profile rejected (zero write to victim).
    let prof_sym = tmp
        .path()
        .join("sys/class/platform-profile/platform-profile-1/profile");
    fs::remove_file(&prof_sym)?;
    symlink(&victim, &prof_sym)?;
    let r_sym_prof = handle_request_json_with_runner(
        br#"{"op":"set_platform_profile","value":"balanced"}"#,
        &FsRoot::from_path(tmp.path()),
        &ctl,
        true,
    );
    assert_eq!(r_sym_prof.error_kind, Some(HelperErrorKind::UnsafePath));
    assert_eq!(fs::read_to_string(&victim)?, "orig");

    // Fan write on symlinked pwm1_enable fails closed before opening any file (victim untouched).
    let pwm = tmp.path().join("sys/class/hwmon/hwmon11/pwm1_enable");
    fs::remove_file(&pwm)?;
    symlink(&victim, &pwm)?;
    let r_sym = handle_request_json_with_runner(
        br#"{"op":"set_fan_mode","mode":"full_speed"}"#,
        &FsRoot::from_path(tmp.path()),
        &ctl,
        true,
    );
    assert_eq!(r_sym.error_kind, Some(HelperErrorKind::DisabledBySafety));
    assert_eq!(r_sym.message, FAN_CONTROL_SAFETY_HOLD_REASON);
    assert_eq!(fs::read_to_string(&victim)?, "orig");

    // Non-root chmod 0444 read-only file produces PermissionDenied cleanly when run unprivileged.
    let ro = build_8c78_root()?;
    let prof = ro
        .path()
        .join("sys/class/platform-profile/platform-profile-1/profile");
    fs::set_permissions(&prof, fs::Permissions::from_mode(0o444))?;
    let r_ro = handle_request_json_with_runner(
        br#"{"op":"set_platform_profile","value":"balanced"}"#,
        &FsRoot::from_path(ro.path()),
        &ctl,
        true,
    );
    let _ = fs::set_permissions(&prof, fs::Permissions::from_mode(0o644));
    // Root CI runners ignore chmod 0444; only assert PermissionDenied when unprivileged.
    if r_ro.error_kind.is_some() {
        assert_eq!(r_ro.error_kind, Some(HelperErrorKind::PermissionDenied));
    }
    Ok(())
}
