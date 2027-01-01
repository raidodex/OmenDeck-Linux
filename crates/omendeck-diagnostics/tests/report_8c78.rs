use omendeck_core::REDACTED;
use omendeck_diagnostics::DiagnosticReport;
use omendeck_hardware::{FsRoot, NoopCommandRunner, SnapshotCollector};
use std::fs;
use tempfile::TempDir;

#[test]
fn redaction_strips_serial_and_uuid_from_json_and_plain() -> Result<(), Box<dyn std::error::Error>>
{
    let tmp = TempDir::new()?;
    let dmi = tmp.path().join("sys/class/dmi/id");
    fs::create_dir_all(&dmi)?;
    fs::write(dmi.join("sys_vendor"), "HP\n")?;
    fs::write(dmi.join("board_name"), "8C78\n")?;
    fs::write(dmi.join("product_serial"), "5CD1234567\n")?;
    fs::write(
        dmi.join("product_uuid"),
        "11111111-2222-3333-4444-555555555555\n",
    )?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(tmp.path()));
    let snap = collector.collect(&NoopCommandRunner);
    let report = DiagnosticReport::from_snapshot(snap, true);

    let json = report.to_json_pretty()?;
    let plain = report.format_plain();
    assert!(!json.contains("5CD1234567"));
    assert!(!json.contains("11111111-2222-3333-4444-555555555555"));
    assert!(json.contains(REDACTED));
    assert!(plain.contains("8C78"));
    Ok(())
}

#[test]
fn diagnostic_report_formats_8c78_positive_rpm_battery_estimate_and_pending_cpu(
) -> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    fs::create_dir_all(r.join("sys/class/dmi/id"))?;
    fs::write(r.join("sys/class/dmi/id/sys_vendor"), "HP\n")?;
    fs::write(r.join("sys/class/dmi/id/board_name"), "8C78\n")?;
    fs::create_dir_all(r.join("sys/class/hwmon/hwmon7"))?;
    fs::write(r.join("sys/class/hwmon/hwmon7/name"), "hp\n")?;
    fs::write(r.join("sys/class/hwmon/hwmon7/fan1_input"), "2500\n")?;
    fs::write(r.join("sys/class/hwmon/hwmon7/fan2_input"), "2500\n")?;
    fs::write(r.join("sys/class/hwmon/hwmon7/pwm1_enable"), "2\n")?;
    fs::create_dir_all(r.join("sys/class/power_supply/BAT1"))?;
    fs::write(r.join("sys/class/power_supply/BAT1/type"), "Battery\n")?;
    fs::write(r.join("sys/class/power_supply/BAT1/capacity"), "100\n")?;
    fs::write(
        r.join("sys/class/power_supply/BAT1/energy_full"),
        "68600000\n",
    )?;
    fs::write(
        r.join("sys/class/power_supply/BAT1/energy_full_design"),
        "83000000\n",
    )?;
    fs::write(r.join("sys/class/power_supply/BAT1/cycle_count"), "0\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&NoopCommandRunner);
    let report = DiagnosticReport::from_snapshot(snap, true);
    let json = report.to_json_pretty()?;
    let plain = report.format_plain();

    assert!(json.contains("\"omen8c78_rpm_observed\""));
    assert!(json.contains("\"cycle_count\": 0"));
    assert!(json.contains("\"cycle_count_status\": \"sysfs_zero_unconfirmed\""));
    assert!(plain.contains("pending second /proc/stat sample"));
    assert!(plain.contains("82.7% (est.)"));
    assert!(plain.contains("cycles Unavailable (raw sysfs: 0 — unconfirmed)"));
    assert!(plain.contains("Battery note (BAT1):"));
    assert!(plain.contains("590 cycles"));
    assert!(plain.contains("Read-Only Fan RPM Observed; Control Disabled"));
    Ok(())
}

#[test]
fn diagnostic_report_surfaces_gpu_power_unavailable_and_note(
) -> Result<(), Box<dyn std::error::Error>> {
    use omendeck_hardware::{CommandOutput, CommandRunner};

    #[derive(Debug)]
    struct AnomalyGpu;
    impl CommandRunner for AnomalyGpu {
        fn run(
            &self,
            program: &str,
            _args: &[&str],
        ) -> Result<CommandOutput, omendeck_core::OmenDeckError> {
            if program == "nvidia-smi" {
                Ok(CommandOutput {
                    status_code: Some(0),
                    stdout: "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P0, 0, 11, 8188, 40.45, 590.01\n".to_string(),
                    stderr: String::new(),
                })
            } else {
                Err(omendeck_core::OmenDeckError::Unavailable(
                    program.to_string(),
                ))
            }
        }
    }

    let tmp = TempDir::new()?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(tmp.path()));
    let snap = collector.collect(&AnomalyGpu);
    let report = DiagnosticReport::from_snapshot(snap, true);
    let plain = report.format_plain();

    assert!(plain.contains("power Unavailable"));
    assert!(plain.contains("GPU note:"));
    assert!(plain.contains("590.01 W"));
    assert!(plain.contains("unavailable/uncertain"));
    Ok(())
}

#[test]
fn diagnostic_report_formats_positive_and_missing_cycle_counts(
) -> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    fs::create_dir_all(r.join("sys/class/power_supply/BAT0"))?;
    fs::write(r.join("sys/class/power_supply/BAT0/type"), "Battery\n")?;
    fs::write(r.join("sys/class/power_supply/BAT0/capacity"), "80\n")?;
    fs::write(r.join("sys/class/power_supply/BAT0/cycle_count"), "112\n")?;
    fs::create_dir_all(r.join("sys/class/power_supply/BAT1"))?;
    fs::write(r.join("sys/class/power_supply/BAT1/type"), "Battery\n")?;
    fs::write(r.join("sys/class/power_supply/BAT1/capacity"), "95\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&NoopCommandRunner);
    let report = DiagnosticReport::from_snapshot(snap, true);
    let json = report.to_json_pretty()?;
    let plain = report.format_plain();

    assert!(json.contains("\"cycle_count_status\": \"reported_positive\""));
    assert!(json.contains("\"cycle_count_status\": \"missing\""));
    assert!(plain.contains("BAT0 80% | est. health unavailable | cycles 112 (sysfs)"));
    assert!(plain.contains(
        "BAT1 95% | est. health unavailable | cycles Unavailable (missing sysfs attribute)"
    ));
    assert!(!plain.contains("Battery note (BAT0):"));
    assert!(!plain.contains("590"));
    Ok(())
}
