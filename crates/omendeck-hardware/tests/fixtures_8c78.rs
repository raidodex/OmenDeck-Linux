use omendeck_core::{
    BoardClassification, CapabilityId, CapabilityStatus, FanReading, OmenDeckError,
};
use omendeck_hardware::{CommandOutput, CommandRunner, FsRoot, SafeSysfs, SnapshotCollector};
use std::error::Error;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug)]
struct MockNvidiaRunner {
    result: Result<CommandOutput, OmenDeckError>,
}

impl MockNvidiaRunner {
    fn ok(stdout: &str) -> Self {
        Self {
            result: Ok(CommandOutput {
                status_code: Some(0),
                stdout: stdout.to_string(),
                stderr: String::new(),
            }),
        }
    }

    fn missing() -> Self {
        Self {
            result: Err(OmenDeckError::Unavailable("nvidia-smi missing".to_string())),
        }
    }

    fn timeout() -> Self {
        Self {
            result: Err(OmenDeckError::Unavailable(
                "command timed out after 3000 ms: nvidia-smi".to_string(),
            )),
        }
    }
}

impl CommandRunner for MockNvidiaRunner {
    fn run(&self, program: &str, _args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        if program == "nvidia-smi" {
            match &self.result {
                Ok(out) => Ok(out.clone()),
                Err(OmenDeckError::Unavailable(msg)) => {
                    Err(OmenDeckError::Unavailable(msg.clone()))
                }
                Err(_) => Err(OmenDeckError::Unavailable("mock error".to_string())),
            }
        } else {
            Err(OmenDeckError::Unavailable(program.to_string()))
        }
    }
}

fn write_file(base: &Path, rel: &str, content: &str) -> TestResult {
    let full = base.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(full, content)?;
    Ok(())
}

#[test]
fn fixture_01_8c78_keeps_zero_fans_unverified_and_uses_legacy_fallback() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();

    write_file(
        r,
        "usr/lib/os-release",
        "PRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\n",
    )?;
    write_file(r, "proc/sys/kernel/osrelease", "7.0.0-56-generic\n")?;
    write_file(r, "sys/class/dmi/id/sys_vendor", "HP\n")?;
    write_file(
        r,
        "sys/class/dmi/id/product_name",
        "OMEN by HP Gaming Laptop 16-wf1xxx\n",
    )?;
    write_file(r, "sys/class/dmi/id/board_name", "8C78\n")?;
    write_file(r, "sys/class/dmi/id/board_vendor", "HP\n")?;
    write_file(r, "sys/class/dmi/id/product_serial", "SECRET_SERIAL_123\n")?;
    write_file(r, "proc/modules", "hp_wmi 32768 0 - Live 0x0\n")?;
    write_file(
        r,
        "sys/firmware/acpi/platform_profile_choices",
        "low-power balanced performance\n",
    )?;
    write_file(r, "sys/firmware/acpi/platform_profile", "performance\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/name", "hp\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/fan1_input", "0\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/fan2_input", "0\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/pwm1_enable", "2\n")?;

    let runner = MockNvidiaRunner::ok(
        "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P0, [N/A], [N/A], [N/A], [N/A], [N/A]\n",
    );
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&runner);

    assert_eq!(
        snap.board_classification,
        BoardClassification::Omen8c78UnresolvedFan
    );
    assert_eq!(
        snap.identity.os_pretty_name.as_deref(),
        Some("Ubuntu 24.04.5 LTS")
    );
    assert!(snap.hp_wmi_loaded);
    assert_eq!(snap.platform_profiles.len(), 1);
    assert!(snap.platform_profiles[0].deprecated_interface);
    assert_eq!(
        snap.platform_profiles[0].current.as_deref(),
        Some("performance")
    );
    assert_eq!(snap.pwm1_enable_raw.as_deref(), Some("2"));
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ObservedUnresolved
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanControlWrite),
        CapabilityStatus::DisabledBySafety
    );
    assert!(!snap.fan_control_eligible);
    assert_eq!(
        snap.fan_control_reason,
        omendeck_core::FAN_CONTROL_SAFETY_HOLD_REASON
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::GpuLiveMetrics),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::RawEcAccess),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::ThirdPartyOhmanWmi),
        CapabilityStatus::Unavailable
    );
    let fans: Vec<FanReading> = snap
        .hwmon_sensors
        .iter()
        .filter_map(|s| s.fan_reading)
        .collect();
    assert_eq!(
        fans,
        vec![FanReading::UnverifiedZero, FanReading::UnverifiedZero]
    );
    assert!(fans.iter().all(|f| f.chartable_rpm().is_none()));
    Ok(())
}

#[test]
fn fixture_02_unknown_laptop_discovers_battery_and_cpu_delta() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();

    write_file(r, "sys/class/dmi/id/sys_vendor", "ExampleCorp\n")?;
    write_file(r, "sys/class/dmi/id/board_name", "UNKNOWN1\n")?;
    write_file(r, "proc/stat", "cpu  100 0 50 850 0 0 0 0\n")?;
    write_file(r, "sys/class/power_supply/BAT1/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT1/capacity", "82\n")?;
    write_file(r, "sys/class/power_supply/BAT1/energy_full", "50000000\n")?;
    write_file(
        r,
        "sys/class/power_supply/BAT1/energy_full_design",
        "60000000\n",
    )?;

    let runner = MockNvidiaRunner::missing();
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let first = collector.collect(&runner);
    assert_eq!(first.cpu.usage_percent, None);
    assert_eq!(first.batteries.len(), 1);
    assert_eq!(first.batteries[0].capacity_percent, Some(82));

    write_file(r, "proc/stat", "cpu  150 0 100 900 0 0 0 0\n")?;
    let second = collector.collect(&runner);
    let usage = second.cpu.usage_percent.ok_or("missing cpu usage")?;
    assert!((usage - 66.66).abs() < 1.0);
    Ok(())
}

#[test]
fn fixture_03_desktop_modern_platform_profile_preferred_over_legacy() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();

    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/name",
        "hp-wmi\n",
    )?;
    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/choices",
        "low-power balanced performance\n",
    )?;
    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/profile",
        "balanced\n",
    )?;
    write_file(r, "sys/firmware/acpi/platform_profile", "performance\n")?;
    write_file(r, "sys/class/hwmon/hwmon11/name", "hp\n")?;
    write_file(r, "sys/class/hwmon/hwmon11/fan1_input", "2400\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&MockNvidiaRunner::missing());

    assert!(snap.batteries.is_empty());
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::BatteryTelemetry),
        CapabilityStatus::Unavailable
    );
    assert_eq!(snap.platform_profiles.len(), 1);
    assert!(!snap.platform_profiles[0].deprecated_interface);
    assert_eq!(snap.platform_profiles[0].interface_kind, "class");
    assert_eq!(
        snap.platform_profiles[0].current.as_deref(),
        Some("balanced")
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ReadOnly
    );
    Ok(())
}

#[test]
fn fixture_04_and_05_nvidia_missing_timeout_and_partial_metrics() -> TestResult {
    let tmp = TempDir::new()?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(tmp.path()));

    let missing = collector.collect(&MockNvidiaRunner::missing());
    assert!(missing.gpu.is_none());
    assert_eq!(
        missing.capabilities.status_of(CapabilityId::GpuIdentity),
        CapabilityStatus::Unavailable
    );

    let timed_out = collector.collect(&MockNvidiaRunner::timeout());
    assert!(timed_out.gpu.is_none());

    let partial = collector.collect(&MockNvidiaRunner::ok(
        "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P0, 12, [N/A], 8188, 49, [Not Supported]\n",
    ));
    let gpu = partial.gpu.ok_or("missing partial gpu")?;
    assert_eq!(gpu.utilization_percent, Some(12.0));
    assert_eq!(gpu.memory_used_mib, None);
    assert_eq!(gpu.memory_total_mib, Some(8188));
    assert_eq!(gpu.temperature_c, Some(49.0));
    assert_eq!(gpu.power_draw_w, None);
    assert_eq!(
        partial.capabilities.status_of(CapabilityId::GpuLiveMetrics),
        CapabilityStatus::ReadOnly
    );
    Ok(())
}

#[test]
fn fixture_06_07_08_missing_profile_missing_hwmon_and_malformed_sensors() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));

    let empty = collector.collect(&MockNvidiaRunner::missing());
    assert_eq!(
        empty
            .capabilities
            .status_of(CapabilityId::PlatformProfileRead),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        empty.capabilities.status_of(CapabilityId::HwmonSensors),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        empty.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::Unavailable
    );

    write_file(r, "sys/class/hwmon/hwmon3/name", "hp\n")?;
    write_file(r, "sys/class/hwmon/hwmon3/temp1_input", "250000\n")?;
    write_file(r, "sys/class/hwmon/hwmon3/temp2_input", "not_a_number\n")?;
    write_file(r, "sys/class/hwmon/hwmon3/fan1_input", "-500\n")?;
    write_file(r, "sys/class/hwmon/hwmon3/fan2_input", "99999\n")?;
    write_file(r, "sys/class/hwmon/hwmon3/fan3_input", "ERR\n")?;
    write_file(
        r,
        "proc/meminfo",
        "MemTotal: 1000 kB\nMemAvailable: 2000 kB\n",
    )?;

    let bad = collector.collect(&MockNvidiaRunner::missing());
    assert_eq!(
        bad.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::Error
    );
    assert!(bad.notes.iter().any(|n| n.contains("negative")));
    assert!(bad.notes.iter().any(|n| n.contains("implausible")));
    assert!(bad.notes.iter().any(|n| n.contains("malformed")));
    assert_eq!(bad.memory.used_percent(), None);
    Ok(())
}

#[test]
fn fixture_09_and_10_disappearing_battery_and_sensor_and_stale_check() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    write_file(r, "sys/class/power_supply/BAT1/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT1/capacity", "75\n")?;
    write_file(r, "sys/class/power_supply/BAT1/status", "Discharging\n")?;
    write_file(r, "sys/class/hwmon/hwmon5/name", "hp\n")?;
    write_file(r, "sys/class/hwmon/hwmon5/fan1_input", "2800\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let p1 = collector.collect(&MockNvidiaRunner::missing());
    assert_eq!(
        p1.capabilities.status_of(CapabilityId::BatteryTelemetry),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        p1.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ReadOnly
    );
    assert!(p1.is_stale_at(p1.timestamp_ms + 10_000, 6_000));

    // Remove battery and hwmon sensor mid-run.
    fs::remove_dir_all(r.join("sys/class/power_supply/BAT1"))?;
    fs::remove_dir_all(r.join("sys/class/hwmon/hwmon5"))?;

    let p2 = collector.collect(&MockNvidiaRunner::missing());
    assert!(p2.batteries.is_empty());
    assert_eq!(
        p2.capabilities.status_of(CapabilityId::BatteryTelemetry),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        p2.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::Unavailable
    );
    Ok(())
}

#[test]
fn ohman_device_node_presence_is_partially_reported_without_opening() -> TestResult {
    let tmp = TempDir::new()?;
    write_file(tmp.path(), "dev/ohman-wmi", "")?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(tmp.path()));
    let snap = collector.collect(&MockNvidiaRunner::missing());
    assert!(snap.ohman_wmi_device_present);
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::ThirdPartyOhmanWmi),
        CapabilityStatus::PartiallyReported
    );
    Ok(())
}

#[test]
fn fixture_11_unsupported_hardware_reports_clean_unavailable() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    write_file(r, "sys/class/dmi/id/sys_vendor", "UnknownOEM\n")?;
    write_file(
        r,
        "sys/class/dmi/id/product_name",
        "Experimental Board X1\n",
    )?;
    write_file(r, "sys/class/dmi/id/board_name", "UNSUP0\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&MockNvidiaRunner::missing());
    assert_eq!(
        snap.board_classification,
        BoardClassification::GenericUnknown
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::HpWmiModule),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::PlatformProfileRead),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::HwmonSensors),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::BatteryTelemetry),
        CapabilityStatus::Unavailable
    );
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::GpuIdentity),
        CapabilityStatus::Unavailable
    );
    Ok(())
}

#[test]
fn fixture_12_8c78_physical_positive_rpm_keeps_controls_disabled_and_fixes_data_quality(
) -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();

    write_file(
        r,
        "usr/lib/os-release",
        "PRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\n",
    )?;
    write_file(r, "proc/sys/kernel/osrelease", "7.0.0-56-generic\n")?;
    write_file(r, "proc/stat", "cpu  200 10 50 1740 0 0 0 0\n")?;
    write_file(
        r,
        "proc/cpuinfo",
        "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i7-14650HX\ncpu MHz\t\t: 1431.97\n",
    )?;
    write_file(
        r,
        "proc/meminfo",
        "MemTotal: 16064544 kB\nMemAvailable: 11534268 kB\n",
    )?;
    write_file(r, "sys/class/dmi/id/sys_vendor", "HP\n")?;
    write_file(
        r,
        "sys/class/dmi/id/product_name",
        "OMEN by HP Gaming Laptop 16-wf1xxx\n",
    )?;
    write_file(r, "sys/class/dmi/id/board_vendor", "HP\n")?;
    write_file(r, "sys/class/dmi/id/board_name", "8C78\n")?;
    write_file(r, "sys/class/dmi/id/bios_version", "F.20\n")?;
    write_file(r, "proc/modules", "hp_wmi 32768 0 - Live 0x0\n")?;
    write_file(r, "dev/ohman-wmi", "")?;
    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/name",
        "hp-wmi\n",
    )?;
    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/choices",
        "low-power balanced performance\n",
    )?;
    write_file(
        r,
        "sys/class/platform-profile/platform-profile-0/profile",
        "performance\n",
    )?;
    write_file(r, "sys/class/hwmon/hwmon1/name", "acpitz\n")?;
    write_file(r, "sys/class/hwmon/hwmon1/temp1_input", "27800\n")?;
    write_file(r, "sys/class/hwmon/hwmon1/temp2_input", "10000\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/name", "hp\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/fan1_input", "2500\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/fan2_input", "2500\n")?;
    write_file(r, "sys/class/hwmon/hwmon7/pwm1_enable", "2\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/name", "coretemp\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp10_input", "42000\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp10_label", "Core 8\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp1_input", "48000\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp1_label", "Package id 0\n")?;
    write_file(r, "sys/class/power_supply/BAT1/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT1/status", "Full\n")?;
    write_file(r, "sys/class/power_supply/BAT1/capacity", "100\n")?;
    write_file(r, "sys/class/power_supply/BAT1/voltage_now", "12810000\n")?;
    write_file(r, "sys/class/power_supply/BAT1/power_now", "0\n")?;
    write_file(r, "sys/class/power_supply/BAT1/energy_now", "68600000\n")?;
    write_file(r, "sys/class/power_supply/BAT1/energy_full", "68600000\n")?;
    write_file(
        r,
        "sys/class/power_supply/BAT1/energy_full_design",
        "83000000\n",
    )?;
    write_file(r, "sys/class/power_supply/BAT1/cycle_count", "0\n")?;

    let runner = MockNvidiaRunner::ok(
        "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P8, 0, 11, 8188, 41.28, 1.79\n",
    );
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let first = collector.collect(&runner);

    // Distinct 8C78 classification when positive HP fan RPM is observed.
    assert_eq!(
        first.board_classification,
        BoardClassification::Omen8c78RpmObserved
    );
    assert_eq!(
        first.identity.classification,
        Some(BoardClassification::Omen8c78RpmObserved)
    );
    assert!(first.board_classification.has_unresolved_zero_fan_quirk());

    // Both positive HP fan RPM readings preserved read-only.
    let fans: Vec<FanReading> = first
        .hwmon_sensors
        .iter()
        .filter_map(|s| s.fan_reading)
        .collect();
    assert_eq!(fans, vec![FanReading::Rpm(2500), FanReading::Rpm(2500)]);
    assert_eq!(
        first.capabilities.status_of(CapabilityId::FanRpmRead),
        CapabilityStatus::ReadOnly
    );
    let fan_reason = first
        .capabilities
        .get(CapabilityId::FanRpmRead)
        .ok_or("missing fan_rpm_read")?
        .reason
        .clone();
    assert!(fan_reason.contains("/dev/ohman-wmi"));

    // On confirmed 8C78 with positive fan1/fan2 and pwm1_enable, profile controls stay
    // enabled (SupportedUnverified), while ALL fan writes stay unconditionally DisabledBySafety
    // until safe firmware Auto restoration is validated on 8C78 BIOS F.20.
    assert_eq!(
        first.capabilities.status_of(CapabilityId::FanControlWrite),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        first
            .capabilities
            .status_of(CapabilityId::PlatformProfileWrite),
        CapabilityStatus::SupportedUnverified
    );
    assert!(first.profile_control_eligible);
    assert!(!first.fan_control_eligible);
    assert_eq!(
        first.fan_control_reason,
        omendeck_core::FAN_CONTROL_SAFETY_HOLD_REASON
    );
    assert_eq!(
        first.controller_audit.fan_status(),
        omendeck_core::ControllerConflictStatus::UncertainPresence
    );
    assert_eq!(
        first.capabilities.status_of(CapabilityId::RawEcAccess),
        CapabilityStatus::DisabledBySafety
    );
    assert_eq!(
        first.capabilities.status_of(CapabilityId::PwmModeRead),
        CapabilityStatus::ObservedUnresolved
    );
    assert_eq!(first.pwm1_enable_raw.as_deref(), Some("2"));
    assert_eq!(
        first
            .capabilities
            .status_of(CapabilityId::ThirdPartyOhmanWmi),
        CapabilityStatus::PartiallyReported
    );

    // Read-only telemetry capabilities no longer claim stale "physical verification pending".
    assert_eq!(
        first.capabilities.status_of(CapabilityId::SystemIdentity),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        first.capabilities.status_of(CapabilityId::CpuTelemetry),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        first.capabilities.status_of(CapabilityId::MemoryTelemetry),
        CapabilityStatus::ReadOnly
    );
    assert_eq!(
        first.capabilities.status_of(CapabilityId::HpWmiModule),
        CapabilityStatus::ReadOnly
    );
    let id_reason = first
        .capabilities
        .get(CapabilityId::SystemIdentity)
        .ok_or("missing system_identity")?
        .reason
        .clone();
    assert!(!id_reason.contains("pending on v0.1 binary"));

    // Package id 0 (48.0 C) must beat Core 8 / temp10_input (42.0 C).
    assert_eq!(first.cpu.package_temp_c, Some(48.0));

    // Unlabeled low acpitz reading (10.0 C) is preserved and explicitly marked uncertain.
    let acpitz_low = first
        .hwmon_sensors
        .iter()
        .find(|s| s.device_name == "acpitz" && s.attribute == "temp2_input")
        .ok_or("missing acpitz temp2_input")?;
    assert_eq!(acpitz_low.temp_c, Some(10.0));
    assert_eq!(acpitz_low.raw_value, "10000");
    assert!(acpitz_low.quality_note.is_some());
    assert!(first
        .notes
        .iter()
        .any(|n| n.contains("10.0 C") && n.contains("uncertain")));

    let acpitz_normal = first
        .hwmon_sensors
        .iter()
        .find(|s| s.device_name == "acpitz" && s.attribute == "temp1_input")
        .ok_or("missing acpitz temp1_input")?;
    assert_eq!(acpitz_normal.temp_c, Some(27.8));
    assert!(acpitz_normal.quality_note.is_none());

    // Battery cycle_count=0 preserves raw sysfs "0" as SysfsZeroUnconfirmed (never replaced with 590),
    // and health ~82.65%.
    let bat = first.batteries.first().ok_or("missing BAT1")?;
    assert_eq!(bat.cycle_count, Some(0));
    assert_eq!(
        bat.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::SysfsZeroUnconfirmed
    );
    assert_eq!(
        bat.cycles_display(),
        "Unavailable (raw sysfs: 0 — unconfirmed)"
    );
    let bat_note = bat
        .cycle_count_note
        .as_deref()
        .ok_or("missing cycle note")?;
    assert!(bat_note.contains("Linux ABI"));
    assert!(bat_note.contains("590"));
    assert!(bat_note.contains("not independently verified via Linux"));
    assert!(first
        .notes
        .iter()
        .any(|n| n.contains("cycle_count=0") && n.contains("590")));
    let health = bat.health_percent.ok_or("missing health_percent")?;
    assert!((health - 82.6506).abs() < 0.01);

    // First sample has cpu.usage_percent == None; second sample computes valid delta.
    assert_eq!(first.cpu.usage_percent, None);
    write_file(r, "proc/stat", "cpu  250 10 100 1840 0 0 0 0\n")?;
    let second = collector.collect(&runner);
    let usage = second.cpu.usage_percent.ok_or("missing second cpu usage")?;
    assert!((usage - 50.0).abs() < 0.1);

    // Missing cycle_count must deserialize as None with Missing status, never 0.
    fs::remove_file(r.join("sys/class/power_supply/BAT1/cycle_count"))?;
    let third = collector.collect(&runner);
    let third_bat = third.batteries.first().ok_or("missing BAT1")?;
    assert_eq!(third_bat.cycle_count, None);
    assert_eq!(
        third_bat.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::Missing
    );
    assert_eq!(
        third_bat.cycles_display(),
        "Unavailable (missing sysfs attribute)"
    );
    Ok(())
}

#[test]
fn battery_cycle_count_status_matrix_on_non_8c78_board() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    write_file(r, "sys/class/dmi/id/sys_vendor", "HP\n")?;
    write_file(r, "sys/class/dmi/id/board_name", "SYN9\n")?;
    write_file(r, "sys/class/power_supply/BAT0/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT0/cycle_count", "0\n")?;
    write_file(r, "sys/class/power_supply/BAT1/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT1/cycle_count", "112\n")?;
    write_file(r, "sys/class/power_supply/BAT2/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT3/type", "Battery\n")?;
    write_file(r, "sys/class/power_supply/BAT3/cycle_count", "bad\n")?;

    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&MockNvidiaRunner::missing());

    let bat0 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT0")
        .ok_or("missing BAT0")?;
    assert_eq!(bat0.cycle_count, Some(0));
    assert_eq!(
        bat0.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::SysfsZeroUnconfirmed
    );
    // Non-8C78 board must NOT cite the 8C78/590 external diagnostic comparison.
    let bat0_note = bat0.cycle_count_note.as_deref().ok_or("missing note")?;
    assert!(bat0_note.contains("sysfs-class-power ABI"));
    assert!(!bat0_note.contains("8C78"));
    assert!(!bat0_note.contains("590"));

    let bat1 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT1")
        .ok_or("missing BAT1")?;
    assert_eq!(bat1.cycle_count, Some(112));
    assert_eq!(
        bat1.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::ReportedPositive
    );
    assert_eq!(bat1.cycle_count_note, None);
    assert_eq!(bat1.cycles_display(), "112 (sysfs)");

    let bat2 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT2")
        .ok_or("missing BAT2")?;
    assert_eq!(bat2.cycle_count, None);
    assert_eq!(
        bat2.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::Missing
    );
    assert_eq!(bat2.cycle_count_note, None);

    let bat3 = snap
        .batteries
        .iter()
        .find(|b| b.name == "BAT3")
        .ok_or("missing BAT3")?;
    assert_eq!(bat3.cycle_count, None);
    assert_eq!(
        bat3.effective_cycle_count_status(),
        omendeck_core::CycleCountStatus::Unavailable
    );
    assert!(bat3.cycle_count_note.is_some());
    Ok(())
}

#[test]
fn coretemp_never_uses_core_sensor_as_package_temp_when_package_missing() -> TestResult {
    let tmp = TempDir::new()?;
    let r = tmp.path();
    write_file(r, "sys/class/hwmon/hwmon9/name", "coretemp\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp10_input", "42000\n")?;
    write_file(r, "sys/class/hwmon/hwmon9/temp10_label", "Core 8\n")?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&MockNvidiaRunner::missing());
    assert_eq!(snap.cpu.package_temp_c, None);
    Ok(())
}

#[test]
fn snapshot_keeps_gpu_live_metrics_readonly_when_idle_power_spike_flagged() -> TestResult {
    let tmp = TempDir::new()?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(tmp.path()));
    let runner = MockNvidiaRunner::ok(
        "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P0, 0, 11, 8188, 40.45, 590.01\n",
    );
    let snap = collector.collect(&runner);
    let gpu = snap.gpu.ok_or("missing gpu")?;
    assert_eq!(gpu.power_draw_w, None);
    assert_eq!(gpu.temperature_c, Some(40.45));
    assert_eq!(gpu.utilization_percent, Some(0.0));
    assert_eq!(gpu.memory_used_mib, Some(11));
    assert!(gpu.note.as_deref().is_some_and(|n| n.contains("590.01 W")));
    assert_eq!(
        snap.capabilities.status_of(CapabilityId::GpuLiveMetrics),
        CapabilityStatus::ReadOnly
    );
    Ok(())
}

#[test]
fn safe_sysfs_rejects_traversal_and_oversized_reads() -> TestResult {
    let tmp = TempDir::new()?;
    write_file(tmp.path(), "small.txt", "ok\n")?;
    write_file(tmp.path(), "big.txt", &"x".repeat(128))?;

    let sysfs = SafeSysfs::with_max_bytes(FsRoot::from_path(tmp.path()), 64);
    assert!(matches!(
        sysfs.read_trimmed("../etc/passwd"),
        Err(OmenDeckError::UnsafePath(_))
    ));
    assert!(matches!(
        sysfs.read_trimmed("/etc/passwd"),
        Err(OmenDeckError::UnsafePath(_))
    ));
    assert!(matches!(
        sysfs.read_trimmed("foo\0bar"),
        Err(OmenDeckError::UnsafePath(_))
    ));
    assert!(matches!(
        sysfs.read_trimmed("big.txt"),
        Err(OmenDeckError::SizeLimitExceeded(_))
    ));
    assert_eq!(sysfs.read_trimmed("small.txt")?, "ok");
    Ok(())
}

#[cfg(unix)]
#[test]
fn unix_sysfs_allows_internal_class_symlink_and_rejects_escapes_and_chmod000() -> TestResult {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let tmp = TempDir::new()?;
    let outside = TempDir::new()?;
    let r = tmp.path();

    write_file(outside.path(), "secret", "nope")?;
    write_file(r, "sys/devices/platform/hp-wmi/hwmon/hwmon7/name", "hp\n")?;
    fs::create_dir_all(r.join("sys/class/hwmon"))?;
    symlink(
        r.join("sys/devices/platform/hp-wmi/hwmon/hwmon7"),
        r.join("sys/class/hwmon/hwmon7"),
    )?;
    symlink(outside.path(), r.join("sys/class/hwmon/hwmon9"))?;

    let sysfs = SafeSysfs::new(FsRoot::from_path(r));
    assert_eq!(sysfs.read_trimmed("sys/class/hwmon/hwmon7/name")?, "hp");
    assert!(matches!(
        sysfs.read_trimmed("sys/class/hwmon/hwmon9/secret"),
        Err(OmenDeckError::UnsafePath(_))
    ));

    // Leaf attribute symlink must also be rejected even inside sys/class/hwmon.
    symlink(
        outside.path().join("secret"),
        r.join("sys/devices/platform/hp-wmi/hwmon/hwmon7/temp1_input"),
    )?;
    assert!(matches!(
        sysfs.read_trimmed("sys/class/hwmon/hwmon7/temp1_input"),
        Err(OmenDeckError::UnsafePath(_))
    ));

    // Permission denied path test (non-root POSIX).
    let restricted = r.join("sys/firmware/acpi");
    fs::create_dir_all(&restricted)?;
    let pf = restricted.join("platform_profile");
    fs::write(&pf, "balanced\n")?;
    fs::set_permissions(&pf, fs::Permissions::from_mode(0o000))?;
    let mut collector = SnapshotCollector::new(FsRoot::from_path(r));
    let snap = collector.collect(&MockNvidiaRunner::missing());
    let _ = fs::set_permissions(&pf, fs::Permissions::from_mode(0o644));
    assert_eq!(
        snap.capabilities
            .status_of(CapabilityId::PlatformProfileRead),
        CapabilityStatus::PermissionDenied
    );
    Ok(())
}
