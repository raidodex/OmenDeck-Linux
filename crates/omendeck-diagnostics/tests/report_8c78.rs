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
    assert!(plain.contains("pending second /proc/stat sample"));
    assert!(plain.contains("82.7% (est.)"));
    assert!(plain.contains("cycles 0 (sysfs)"));
    assert!(plain.contains("Read-Only Fan RPM Observed; Control Disabled"));
    Ok(())
}
