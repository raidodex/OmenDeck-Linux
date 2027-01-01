//! Reusable multi-board synthetic fixture suite.
//!
//! All data here is purely synthetic — it exercises discovery logic, safety
//! boundaries, and graceful degradation without claiming physical compatibility
//! for any real HP OMEN or Victus board ID.

use omendeck_core::{
    BoardClassification, CapabilityId, CapabilityStatus, FanReading, OmenDeckError,
};
use omendeck_hardware::{CommandOutput, CommandRunner, FsRoot, SnapshotCollector};
use std::error::Error;
use std::fs;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug)]
struct StaticGpuRunner(Option<&'static str>);

impl CommandRunner for StaticGpuRunner {
    fn run(&self, program: &str, _args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        if program != "nvidia-smi" {
            return Err(OmenDeckError::Unavailable(program.to_string()));
        }
        match self.0 {
            Some(row) => Ok(CommandOutput {
                status_code: Some(0),
                stdout: format!("{row}\n"),
                stderr: String::new(),
            }),
            None => Err(OmenDeckError::Unavailable("nvidia-smi missing".to_string())),
        }
    }
}

struct MockBoardSpec<'a> {
    files: &'a [(&'a str, &'a str)],
    gpu_csv: Option<&'static str>,
}

fn collect_mock_board(
    spec: MockBoardSpec<'_>,
) -> Result<(TempDir, omendeck_hardware::HardwareSnapshot), Box<dyn Error>> {
    let tmp = TempDir::new()?;
    let root = tmp.path();
    for &(rel, content) in spec.files {
        let full = root.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(full, content)?;
    }
    let mut collector = SnapshotCollector::new(FsRoot::from_path(root));
    let snap = collector.collect(&StaticGpuRunner(spec.gpu_csv));
    Ok((tmp, snap))
}

fn assert_writes_stay_disabled(snap: &omendeck_hardware::HardwareSnapshot) {
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanControlWrite),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::RawEcAccess),
        CapabilityStatus::DisabledBySafety
    );
    assert_ne!(
        snap.capabilities
            .status_of(CapabilityId::PlatformProfileWrite),
        CapabilityStatus::SupportedVerified
    );
}

#[test]
fn multiboard_reindexed_hwmon_and_positive_rpm_on_unverified_hp_board() -> TestResult {
    // Deliberately use high/unusual hwmon indexes (hwmon0, hwmon14, hwmon42) and a synthetic board ID.
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            ("sys/class/dmi/id/sys_vendor", "HP\n"),
            ("sys/class/dmi/id/product_name", "Synthetic HP Laptop\n"),
            ("sys/class/dmi/id/board_name", "SYN0\n"),
            ("sys/class/hwmon/hwmon0/name", "acpitz\n"),
            ("sys/class/hwmon/hwmon0/temp1_input", "31000\n"),
            ("sys/class/hwmon/hwmon14/name", "k10temp\n"),
            ("sys/class/hwmon/hwmon14/temp1_input", "52500\n"),
            ("sys/class/hwmon/hwmon14/temp1_label", "Tctl\n"),
            ("sys/class/hwmon/hwmon42/name", "hp\n"),
            ("sys/class/hwmon/hwmon42/fan1_input", "3100\n"),
            ("sys/class/hwmon/hwmon42/fan2_input", "2950\n"),
            ("sys/class/hwmon/hwmon42/pwm1_enable", "2\n"),
            ("proc/modules", "hp_wmi 32768 0 - Live 0x0\n"),
            ("dev/ohman-wmi", ""),
        ],
        gpu_csv: None,
    })?;

    // Must NOT misclassify a non-8C78 HP board as 8C78 even with positive fan RPM.
    assert_eq!(snap.board_classification, BoardClassification::HpUnverified);
    assert_eq!(snap.cpu.package_temp_c, Some(52.5));
    let fans: Vec<FanReading> = snap
        .hwmon_sensors
        .iter()
        .filter_map(|s| s.fan_reading)
        .collect();
    assert_eq!(fans.len(), 2);
    assert!(fans.contains(&FanReading::Rpm(3100)));
    assert!(fans.contains(&FanReading::Rpm(2950)));
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::PwmModeRead),
        CapabilityStatus::ObservedUnresolved
    );
    let ohman_reason = snap
        .capabilities
        .get(CapabilityId::ThirdPartyOhmanWmi)
        .ok_or("missing ohman entry")?
        .reason
        .clone();
    assert!(!ohman_reason.contains("8C78"));
    let charge_reason = snap
        .capabilities
        .get(CapabilityId::BatteryChargeLimit)
        .ok_or("missing charge limit entry")?
        .reason
        .clone();
    assert!(!charge_reason.contains("8C78"));
    let rgb_reason = snap
        .capabilities
        .get(CapabilityId::KeyboardRgb)
        .ok_or("missing rgb entry")?
        .reason
        .clone();
    assert!(!rgb_reason.contains("8C78"));
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[test]
fn multiboard_multiple_batteries_mixed_energy_and_charge_units() -> TestResult {
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            ("sys/class/dmi/id/sys_vendor", "HP\n"),
            ("sys/class/dmi/id/board_name", "SYN1\n"),
            ("sys/class/power_supply/AC/type", "Mains\n"),
            // Battery 0: energy_* + explicit cycle_count=12.
            ("sys/class/power_supply/BAT0/type", "Battery\n"),
            ("sys/class/power_supply/BAT0/status", "Discharging\n"),
            ("sys/class/power_supply/BAT0/capacity", "64\n"),
            ("sys/class/power_supply/BAT0/voltage_now", "15200000\n"),
            ("sys/class/power_supply/BAT0/power_now", "12500000\n"),
            ("sys/class/power_supply/BAT0/energy_now", "32000000\n"),
            ("sys/class/power_supply/BAT0/energy_full", "50000000\n"),
            (
                "sys/class/power_supply/BAT0/energy_full_design",
                "60000000\n",
            ),
            ("sys/class/power_supply/BAT0/cycle_count", "12\n"),
            // Battery 1: charge_* + current_now, missing cycle_count -> None.
            ("sys/class/power_supply/BAT1/type", "Battery\n"),
            ("sys/class/power_supply/BAT1/status", "Full\n"),
            ("sys/class/power_supply/BAT1/capacity", "100\n"),
            ("sys/class/power_supply/BAT1/voltage_now", "12000000\n"),
            ("sys/class/power_supply/BAT1/current_now", "500000\n"),
            ("sys/class/power_supply/BAT1/charge_now", "4000000\n"),
            ("sys/class/power_supply/BAT1/charge_full", "4000000\n"),
            (
                "sys/class/power_supply/BAT1/charge_full_design",
                "5000000\n",
            ),
        ],
        gpu_csv: None,
    })?;

    assert_eq!(snap.batteries.len(), 2);
    let bat0 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT0")
        .ok_or("missing BAT0")?;
    assert_eq!(bat0.cycle_count, Some(12));
    assert!((bat0.health_percent.ok_or("missing BAT0 health")? - 83.33).abs() < 0.1);

    let bat1 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT1")
        .ok_or("missing BAT1")?;
    assert_eq!(bat1.cycle_count, None);
    assert!((bat1.power_w.ok_or("missing BAT1 power")? - 6.0).abs() < 0.01);
    assert!((bat1.health_percent.ok_or("missing BAT1 health")? - 80.0).abs() < 0.1);
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[test]
fn multiboard_missing_fans_missing_sensors_and_uncertain_acpitz_matrix() -> TestResult {
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            ("sys/class/dmi/id/sys_vendor", "HP\n"),
            ("sys/class/dmi/id/board_name", "SYN2\n"),
            // hp hwmon exists with zero fan*_input files.
            ("sys/class/hwmon/hwmon9/name", "hp\n"),
            ("sys/class/hwmon/hwmon9/temp1_input", "39000\n"),
            // acpitz: unlabeled 10 C (uncertain), unlabeled 24 C (ok), labeled 15 C (ok).
            ("sys/class/hwmon/hwmon2/name", "acpitz\n"),
            ("sys/class/hwmon/hwmon2/temp1_input", "10000\n"),
            ("sys/class/hwmon/hwmon2/temp2_input", "24000\n"),
            ("sys/class/hwmon/hwmon2/temp3_input", "15000\n"),
            ("sys/class/hwmon/hwmon2/temp3_label", "Ambient Zone\n"),
        ],
        gpu_csv: Some("Synthetic GPU, 570.00, P8, [N/A], 0, 6144, 38, [Not Supported]"),
    })?;

    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::PlatformProfileRead),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::GpuLiveMetrics),
        CapabilityStatus::ReadOnly
    );

    let t1 = snap
        .hwmon_sensors
        .iter()
        .find(|s| s.device_name == "acpitz" && s.attribute == "temp1_input")
        .ok_or("missing acpitz temp1")?;
    assert!(t1.quality_note.is_some());

    let t2 = snap
        .hwmon_sensors
        .iter()
        .find(|s| s.device_name == "acpitz" && s.attribute == "temp2_input")
        .ok_or("missing acpitz temp2")?;
    assert!(t2.quality_note.is_none());

    let t3 = snap
        .hwmon_sensors
        .iter()
        .find(|s| s.device_name == "acpitz" && s.attribute == "temp3_input")
        .ok_or("missing acpitz temp3")?;
    assert!(t3.quality_note.is_none());
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[test]
fn multiboard_incomplete_identity_and_zero_rpm_stays_generic_honest() -> TestResult {
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            // Missing sys_vendor, product_name, board_name, bios_version.
            ("usr/lib/os-release", "PRETTY_NAME=\"Synthetic Linux\"\n"),
            ("sys/class/hwmon/hwmon3/name", "hp\n"),
            ("sys/class/hwmon/hwmon3/fan1_input", "0\n"),
        ],
        gpu_csv: None,
    })?;

    assert_eq!(
        snap.board_classification,
        BoardClassification::GenericUnknown
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::SystemIdentity),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ObservedUnresolved
    );
    let fan_reason = snap
        .capabilities
        .get(CapabilityId::FanRpmRead)
        .ok_or("missing fan_rpm_read")?
        .reason
        .clone();
    assert!(!fan_reason.contains("8C78"));
    assert!(!fan_reason.contains("fb146a38cb11"));
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[test]
fn multiboard_gpu_variants_and_detected_optional_paths_stay_safe() -> TestResult {
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            ("sys/class/dmi/id/sys_vendor", "HP\n"),
            ("sys/class/dmi/id/board_name", "SYN3\n"),
            ("sys/devices/platform/hp-wmi/battery_charge_mode", "1\n"),
            ("sys/devices/platform/hp-wmi/gpu_mux_mode", "0\n"),
        ],
        gpu_csv: Some("Synthetic Discrete GPU, 575.00, P0, 45, 1024, 8192, 62.5, 42.3"),
    })?;

    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::BatteryChargeLimit),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::GpuMuxSwitch),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::KeyboardRgb),
        CapabilityStatus::Unavailable
    );
    let gpu = snap.gpu.as_ref().ok_or("missing gpu")?;
    assert_eq!(gpu.utilization_percent, Some(45.0));
    assert_eq!(gpu.power_draw_w, Some(42.3));
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[cfg(unix)]
#[test]
fn multiboard_unix_keyboard_rgb_led_path_stays_read_only() -> TestResult {
    let (_tmp, snap) = collect_mock_board(MockBoardSpec {
        files: &[
            ("sys/class/dmi/id/sys_vendor", "HP\n"),
            ("sys/class/dmi/id/board_name", "SYN3\n"),
            ("sys/class/leds/hp::kbd_backlight/brightness", "1\n"),
        ],
        gpu_csv: None,
    })?;
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::KeyboardRgb),
        CapabilityStatus::ReadOnly
    );
    assert_writes_stay_disabled(&snap);
    Ok(())
}

#[cfg(unix)]
#[test]
fn multiboard_unix_permission_denied_across_subsystems() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::new()?;
    let root = tmp.path();
    let ps = root.join("sys/class/power_supply");
    let hw = root.join("sys/class/hwmon");
    let pf = root.join("sys/class/platform-profile");
    fs::create_dir_all(&ps)?;
    fs::create_dir_all(&hw)?;
    fs::create_dir_all(&pf)?;
    fs::set_permissions(&ps, fs::Permissions::from_mode(0o000))?;
    fs::set_permissions(&hw, fs::Permissions::from_mode(0o000))?;
    fs::set_permissions(&pf, fs::Permissions::from_mode(0o000))?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(root));
    let snap = collector.collect(&StaticGpuRunner(None));

    // Restore permissions so TempDir cleanup succeeds reliably.
    let _ = fs::set_permissions(&ps, fs::Permissions::from_mode(0o755));
    let _ = fs::set_permissions(&hw, fs::Permissions::from_mode(0o755));
    let _ = fs::set_permissions(&pf, fs::Permissions::from_mode(0o755));

    assert_eq!(
        snap.capabilities.status_of(CapabilityId::BatteryTelemetry),
        CapabilityStatus::PermissionDenied
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::HwmonSensors),
        CapabilityStatus::PermissionDenied
    );
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::PlatformProfileRead),
        CapabilityStatus::PermissionDenied
    );
    assert_writes_stay_disabled(&snap);
    Ok(())
}
