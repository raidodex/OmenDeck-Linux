//! Synthetic offline tests for external controller conflict detection and `pkexec` response handling.

use omendeck_core::{ControllerConflictStatus, HelperErrorKind, OmenDeckError};
use omendeck_hardware::helper_client::{classify_process_result, run_pkexec_with_timeout};
use omendeck_hardware::{
    detect_controller_conflicts, CommandOutput, CommandRunner, FsRoot, SafeSysfs,
};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug, Default)]
struct FakeSystemctl {
    units: BTreeMap<String, &'static str>,
}

impl CommandRunner for FakeSystemctl {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        if program == "systemctl" && args.len() == 2 && args[0] == "is-active" {
            let st = self.units.get(args[1]).copied().unwrap_or("inactive");
            return Ok(CommandOutput {
                status_code: Some(if st == "active" { 0 } else { 3 }),
                stdout: format!("{st}\n"),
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

#[test]
fn detects_active_fan_controllers_and_profile_managers_separately() -> TestResult {
    let tmp = TempDir::new()?;
    let sysfs = SafeSysfs::new(FsRoot::from_path(tmp.path()));
    let mut ctl = FakeSystemctl::default();

    // Clean host.
    assert_eq!(
        detect_controller_conflicts(&sysfs, &ctl).fan_status(),
        ControllerConflictStatus::Clear
    );

    // Profile managers warn without blocking fan writes.
    ctl.units
        .insert("power-profiles-daemon.service".to_string(), "active");
    ctl.units.insert("tuned.service".to_string(), "active");
    let audit_prof = detect_controller_conflicts(&sysfs, &ctl);
    assert_eq!(audit_prof.fan_status(), ControllerConflictStatus::Clear);
    assert_eq!(audit_prof.profile_managers().len(), 2);

    // Uncertain /dev/ohman-wmi stat-only node triggers UncertainPresence.
    write(tmp.path(), "dev/ohman-wmi", "")?;
    let audit_unc = detect_controller_conflicts(&sysfs, &ctl);
    assert_eq!(
        audit_unc.fan_status(),
        ControllerConflictStatus::UncertainPresence
    );

    // Running fancontrol process escalates to ActiveFanConflict.
    write(tmp.path(), "proc/1234/comm", "fancontrol\n")?;
    let audit_act = detect_controller_conflicts(&sysfs, &ctl);
    assert_eq!(
        audit_act.fan_status(),
        ControllerConflictStatus::ActiveFanConflict
    );

    // Active CoolerControl / nbfc via systemctl also triggers ActiveFanConflict.
    for unit in [
        "ohman-helper.service",
        "nbfc_service.service",
        "coolercontrold.service",
    ] {
        let t = TempDir::new()?;
        let s = SafeSysfs::new(FsRoot::from_path(t.path()));
        let mut c = FakeSystemctl::default();
        c.units.insert(unit.to_string(), "active");
        assert_eq!(
            detect_controller_conflicts(&s, &c).fan_status(),
            ControllerConflictStatus::ActiveFanConflict,
            "expected conflict for {unit}"
        );
    }
    Ok(())
}

#[test]
fn classifies_polkit_dismissal_denial_bad_exit_and_missing_binary() {
    let dismissed = classify_process_result("set_fan_mode", Some(126), "", "");
    assert!(!dismissed.ok);
    assert_eq!(dismissed.error_kind, Some(HelperErrorKind::PolkitDismissed));

    let denied = classify_process_result("set_platform_profile", Some(127), "", "Not authorized");
    assert!(!denied.ok);
    assert_eq!(denied.error_kind, Some(HelperErrorKind::PolkitDenied));

    let no_json_ok = classify_process_result("set_fan_mode", Some(0), "ok", "");
    assert!(!no_json_ok.ok);
    assert_eq!(
        no_json_ok.error_kind,
        Some(HelperErrorKind::ReadbackMismatch)
    );

    let json_err = classify_process_result(
        "set_fan_mode",
        Some(1),
        r#"{"ok":false,"action":"set_fan_mode","error_kind":"readback_mismatch","readback":"2","message":"mismatch"}"#,
        "",
    );
    assert!(!json_err.ok);
    assert_eq!(json_err.error_kind, Some(HelperErrorKind::ReadbackMismatch));
    assert_eq!(json_err.readback.as_deref(), Some("2"));

    let missing = run_pkexec_with_timeout(
        "definitely-nonexistent-pkexec-binary-omendeck",
        "/usr/libexec/omendeck-privileged-helper",
        b"{}",
        "set_fan_mode",
        Duration::from_secs(1),
    );
    assert!(!missing.ok);
    assert_eq!(missing.error_kind, Some(HelperErrorKind::HelperMissing));

    // Helper crash (SIGSEGV exit 139, signal kill None, truncated JSON stdout) never reports ok.
    let segfault = classify_process_result("set_fan_mode", Some(139), "", "Segmentation fault");
    assert!(!segfault.ok);
    assert_eq!(segfault.error_kind, Some(HelperErrorKind::Io));

    let killed = classify_process_result("set_platform_profile", None, "", "");
    assert!(!killed.ok);
    assert_eq!(killed.error_kind, Some(HelperErrorKind::Io));

    let truncated = classify_process_result("set_fan_mode", Some(1), r#"{"ok":true,"act"#, "");
    assert!(!truncated.ok);
    assert_eq!(truncated.error_kind, Some(HelperErrorKind::Io));
}

#[test]
fn systemctl_timeout_or_error_is_uncertain_not_inactive() -> TestResult {
    #[derive(Debug)]
    struct TimeoutSystemctl;
    impl CommandRunner for TimeoutSystemctl {
        fn run(&self, _program: &str, _args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
            Err(OmenDeckError::Unavailable(
                "command timed out after 3000 ms".to_string(),
            ))
        }
    }

    let tmp = TempDir::new()?;
    let sysfs = SafeSysfs::new(FsRoot::from_path(tmp.path()));
    let audit = detect_controller_conflicts(&sysfs, &TimeoutSystemctl);
    assert_eq!(
        audit.fan_status(),
        ControllerConflictStatus::UncertainPresence
    );
    Ok(())
}
