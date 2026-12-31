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
