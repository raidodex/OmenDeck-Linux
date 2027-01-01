//! Aggregated hardware snapshot and capability registry builder.

use crate::battery::discover_batteries_detailed;
use crate::conflicts::detect_controller_conflicts;
use crate::cpu_mem::{read_cpu_info, read_memory_info, CpuStatSample};
use crate::gpu::query_nvidia_gpu;
use crate::hp_wmi::probe_hp_wmi;
use crate::hwmon::scan_hwmon;
use crate::identity::read_system_identity;
use crate::platform::discover_platform_profiles_detailed;
use crate::runner::{CommandRunner, SystemCommandRunner};
use crate::sysfs::{FsRoot, SafeSysfs};
use omendeck_core::{
    is_confirmed_8c78_identity, BatteryInfo, BoardClassification, CapabilityEntry, CapabilityId,
    CapabilityRegistry, CapabilityStatus, ControllerAudit, ControllerConflictStatus, CpuInfo,
    CycleCountStatus, FanReading, GpuInfo, HwmonSensor, MemoryInfo, PlatformProfileInfo,
    PlatformProfileOption, SystemIdentity,
};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Complete point-in-time snapshot assembled safely from read-only providers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareSnapshot {
    pub timestamp_ms: u64,
    pub identity: SystemIdentity,
    pub board_classification: BoardClassification,
    pub cpu: CpuInfo,
    pub memory: MemoryInfo,
    pub gpu: Option<GpuInfo>,
    pub batteries: Vec<BatteryInfo>,
    pub platform_profiles: Vec<PlatformProfileInfo>,
    pub hwmon_sensors: Vec<HwmonSensor>,
    pub pwm1_enable_raw: Option<String>,
    pub hp_wmi_loaded: bool,
    pub ohman_wmi_device_present: bool,
    #[serde(default)]
    pub hp_hwmon_dir: Option<String>,
    #[serde(default)]
    pub profile_control_eligible: bool,
    #[serde(default)]
    pub profile_control_reason: String,
    #[serde(default)]
    pub fan_control_eligible: bool,
    #[serde(default)]
    pub fan_control_reason: String,
    #[serde(default)]
    pub controller_audit: ControllerAudit,
    pub capabilities: CapabilityRegistry,
    pub notes: Vec<String>,
}

impl HardwareSnapshot {
    /// Returns true if the snapshot timestamp is older than `max_age_ms` relative to `now_ms`.
    pub fn is_stale_at(&self, now_ms: u64, max_age_ms: u64) -> bool {
        now_ms.saturating_sub(self.timestamp_ms) > max_age_ms
    }
}

/// Stateful collector retaining only the previous `/proc/stat` sample for CPU delta computation.
#[derive(Debug)]
pub struct SnapshotCollector {
    sysfs: SafeSysfs,
    prev_cpu_stat: Option<CpuStatSample>,
}

impl SnapshotCollector {
    pub fn new(root: FsRoot) -> Self {
        Self {
            sysfs: SafeSysfs::new(root),
            prev_cpu_stat: None,
        }
    }

    pub fn collect(&mut self, runner: &dyn CommandRunner) -> HardwareSnapshot {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let mut identity = read_system_identity(&self.sysfs);
        let initial_classification = identity.board_classification();
        let (mut cpu, new_stat) = read_cpu_info(&self.sysfs, self.prev_cpu_stat);
        self.prev_cpu_stat = new_stat;
        let memory = read_memory_info(&self.sysfs);
        let hwmon = scan_hwmon(&self.sysfs, &initial_classification);
        let positive_hp_fan_rpm = hwmon.sensors.iter().any(|s| {
            s.device_name.eq_ignore_ascii_case("hp")
                && matches!(s.fan_reading, Some(FanReading::Rpm(_)))
        });
        let board_classification =
            initial_classification.refine_with_fan_observation(positive_hp_fan_rpm);
        identity.classification = Some(board_classification.clone());
        cpu.package_temp_c = hwmon.cpu_package_temp_c;
        let platform_scan = discover_platform_profiles_detailed(&self.sysfs);
        let platform_profiles = platform_scan.profiles;
        let battery_scan = discover_batteries_detailed(&self.sysfs);
        let mut batteries = battery_scan.batteries;
        let gpu = query_nvidia_gpu(runner);
        let hp = probe_hp_wmi(&self.sysfs);
        let controller_audit = detect_controller_conflicts(&self.sysfs, runner);

        let mut capabilities = CapabilityRegistry::new();
        let mut notes = Vec::new();
        for msg in hwmon.anomalies {
            notes.push(msg);
        }
        for msg in hwmon.quality_notes {
            notes.push(msg);
        }

        let is_8c78 = is_confirmed_8c78_identity(
            identity.sys_vendor.as_deref(),
            identity.board_name.as_deref(),
        );

        // Select preferred hp-wmi class provider when present.
        let preferred_profile = platform_profiles
            .iter()
            .find(|p| {
                !p.deprecated_interface
                    && p.provider_name
                        .as_deref()
                        .is_some_and(|n| n.eq_ignore_ascii_case("hp-wmi"))
            })
            .or_else(|| platform_profiles.iter().find(|p| !p.deprecated_interface))
            .or_else(|| platform_profiles.first());

        let (profile_control_eligible, profile_control_reason) = if !is_8c78 {
            (
                false,
                "Platform profile writes are restricted to HP OMEN 8C78 during initial hardware-control validation."
                    .to_string(),
            )
        } else if let Some(prof) = preferred_profile {
            let has_supported_choice = prof
                .choices
                .iter()
                .any(|c| PlatformProfileOption::from_kernel_str(c).is_some());
            if has_supported_choice {
                (
                    true,
                    format!(
                        "HP OMEN 8C78 profile switching enabled via omendeck-privileged-helper + Polkit ({}); pending owner physical validation.",
                        prof.source_path
                    ),
                )
            } else {
                (
                    false,
                    "Platform profile provider did not advertise any supported choices (low-power, balanced, performance)."
                        .to_string(),
                )
            }
        } else {
            (
                false,
                "No platform-profile interface detected on this host.".to_string(),
            )
        };

        // Strict fan mode control gate (Auto=2, Full Speed=0) per upstream 8C78 patch fb146a38cb11.
        let hp_fan1_positive = hwmon.sensors.iter().any(|s| {
            s.device_name.eq_ignore_ascii_case("hp")
                && s.attribute == "fan1_input"
                && matches!(s.fan_reading, Some(FanReading::Rpm(_)))
        });
        let hp_fan2_positive = hwmon.sensors.iter().any(|s| {
            s.device_name.eq_ignore_ascii_case("hp")
                && s.attribute == "fan2_input"
                && matches!(s.fan_reading, Some(FanReading::Rpm(_)))
        });
        let fan_conflict_status = controller_audit.fan_status();
        let (fan_control_eligible, fan_control_reason) = if !is_8c78 {
            (
                false,
                "Fan mode controls (Auto / Full Speed) are restricted to HP OMEN 8C78 during initial hardware-control validation."
                    .to_string(),
            )
        } else if hwmon.hp_hwmon_dir.is_none() {
            (false, "No hwmon device named 'hp' detected.".to_string())
        } else if !hp_fan1_positive || !hp_fan2_positive {
            (
                false,
                "Requires both hp/fan1_input and hp/fan2_input to report plausible positive RPM before enabling Auto / Full Speed controls."
                    .to_string(),
            )
        } else if hwmon.pwm1_enable_raw.is_none() {
            (
                false,
                "hp/pwm1_enable attribute is missing or unreadable.".to_string(),
            )
        } else if fan_conflict_status == ControllerConflictStatus::ActiveFanConflict {
            let names: Vec<&str> = controller_audit
                .active_fan_controllers()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            (
                false,
                format!(
                    "Blocked: active conflicting fan controller detected ({}). Only one fan controller should manage this laptop at a time.",
                    names.join(", ")
                ),
            )
        } else if fan_conflict_status == ControllerConflictStatus::UncertainPresence {
            (
                true,
                "HP OMEN 8C78 Auto (2) / Full Speed (0) available via helper + Polkit after acknowledging uncertain external controller presence; pending owner physical validation."
                    .to_string(),
            )
        } else {
            (
                true,
                "HP OMEN 8C78 Auto (2) / Full Speed (0) enabled via omendeck-privileged-helper + Polkit (shared pwm1_enable; pending owner physical validation)."
                    .to_string(),
            )
        };

        let mut has_zero_unconfirmed_cycles = false;
        for bat in &mut batteries {
            if bat.effective_cycle_count_status() == CycleCountStatus::SysfsZeroUnconfirmed {
                has_zero_unconfirmed_cycles = true;
                if is_8c78 {
                    bat.cycle_count_note = Some(
                        "sysfs reported 0 (Linux ABI: cycle count info not available; does not confirm zero cycles). Prior external HP diagnostics on one 8C78 (BIOS F.20) unit reported 590 cycles (not independently verified via Linux)."
                            .to_string(),
                    );
                    notes.push(format!(
                        "Battery {} cycle_count=0 in sysfs (Linux ABI: info not available, unconfirmed); external HP diagnostics on one 8C78 (BIOS F.20) unit reported 590 cycles (not independently verified via Linux).",
                        bat.name
                    ));
                } else {
                    notes.push(format!(
                        "Battery {} cycle_count=0 in sysfs (Linux ABI: cycle count info not available; does not confirm zero physical cycles).",
                        bat.name
                    ));
                }
            }
        }

        // Identity
        let id_present = identity.board_name.is_some() || identity.os_pretty_name.is_some();
        let id_status = if id_present {
            CapabilityStatus::ReadOnly
        } else {
            CapabilityStatus::Unavailable
        };
        let id_reason = if !id_present {
            "No DMI board or OS identity fields could be read."
        } else if board_classification == BoardClassification::Omen8c78RpmObserved {
            "Read-only DMI, OS, and kernel identification active (8C78 single-unit snapshot recorded; not universal)."
        } else {
            "Read-only DMI, OS, and kernel identification active."
        };
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::SystemIdentity,
            id_status,
            "/sys/class/dmi/id, /etc/os-release, /proc/version",
            id_reason,
        ));

        // CPU & Memory
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::CpuTelemetry,
            if cpu.model_name.is_some() || cpu.usage_percent.is_some() {
                CapabilityStatus::ReadOnly
            } else {
                CapabilityStatus::Unavailable
            },
            &cpu.source,
            if cpu.usage_percent.is_none() {
                "Read-only CPU metadata and load averages active; usage requires two /proc/stat samples (computed on subsequent polls)."
            } else {
                "Read-only CPU telemetry and live /proc/stat delta active."
            },
        ));
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::MemoryTelemetry,
            if memory.total_kib.is_some() {
                CapabilityStatus::ReadOnly
            } else {
                CapabilityStatus::Unavailable
            },
            &memory.source,
            "Read-only /proc/meminfo reporting active.",
        ));

        // GPU
        match &gpu {
            Some(g) => {
                capabilities.insert(CapabilityEntry::new(
                    CapabilityId::GpuIdentity,
                    CapabilityStatus::ReadOnly,
                    &g.source,
                    "NVIDIA identity/driver/P-state parsed from nvidia-smi.",
                ));
                let has_live = g.utilization_percent.is_some()
                    || g.memory_used_mib.is_some()
                    || g.temperature_c.is_some()
                    || g.power_draw_w.is_some();
                capabilities.insert(CapabilityEntry::new(
                    CapabilityId::GpuLiveMetrics,
                    if has_live {
                        CapabilityStatus::ReadOnly
                    } else {
                        CapabilityStatus::Unavailable
                    },
                    &g.source,
                    if has_live {
                        "Live GPU metrics reported by nvidia-smi."
                    } else {
                        "Utilization, VRAM, temperature, and power were unavailable; P-state alone never implies load."
                    },
                ));
            }
            None => {
                capabilities.insert(CapabilityEntry::new(
                    CapabilityId::GpuIdentity,
                    CapabilityStatus::Unavailable,
                    "nvidia-smi",
                    "nvidia-smi unavailable or returned no GPU row.",
                ));
                capabilities.insert(CapabilityEntry::new(
                    CapabilityId::GpuLiveMetrics,
                    CapabilityStatus::Unavailable,
                    "nvidia-smi",
                    "No live GPU metrics available.",
                ));
            }
        }

        // Battery
        let (bat_status, bat_reason) = if !batteries.is_empty() {
            (
                CapabilityStatus::ReadOnly,
                if has_zero_unconfirmed_cycles {
                    "Dynamic battery enumeration active; health percentage is an estimate from firmware-reported full/design energy. sysfs cycle_count=0 indicates unavailable info per Linux ABI (unconfirmed)."
                } else {
                    "Dynamic battery enumeration active; health percentage is an estimate from firmware-reported full/design energy."
                },
            )
        } else if !battery_scan.permission_denied.is_empty() {
            (
                CapabilityStatus::PermissionDenied,
                "Permission denied reading /sys/class/power_supply.",
            )
        } else {
            (
                CapabilityStatus::Unavailable,
                "No power_supply device with type=Battery found.",
            )
        };
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::BatteryTelemetry,
            bat_status,
            "/sys/class/power_supply",
            bat_reason,
        ));
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::BatteryChargeLimit,
            if hp.charge_limit_path_present {
                CapabilityStatus::DisabledBySafety
            } else {
                CapabilityStatus::Unavailable
            },
            "/sys/devices/platform/hp-wmi/battery_charge_mode",
            if hp.charge_limit_path_present {
                "Interface detected, but battery charge-limit writes remain disabled by safety policy in v0.1."
            } else if is_8c78 {
                "Not exposed by mainline hp_wmi on observed 8C78 snapshot; out-of-tree writes are disabled in v0.1."
            } else {
                "Battery charge-limit interface not detected on this host; out-of-tree writes are disabled in v0.1."
            },
        ));

        // hwmon
        let has_uncertain_sensor = hwmon.sensors.iter().any(|s| s.quality_note.is_some());
        let (hwmon_status, hwmon_reason) = if !hwmon.sensors.is_empty() {
            (
                CapabilityStatus::ReadOnly,
                match (hwmon.has_hp_hwmon, has_uncertain_sensor) {
                    (true, true) => {
                        "Dynamic scan located hwmon device named 'hp' without hardcoded index; unlabeled low acpitz reading(s) marked uncertain."
                    }
                    (true, false) => {
                        "Dynamic scan located hwmon device named 'hp' without hardcoded index."
                    }
                    (false, true) => {
                        "Dynamic scan found no hwmon device named 'hp'; unlabeled low acpitz reading(s) marked uncertain."
                    }
                    (false, false) => "Dynamic scan found no hwmon device named 'hp'.",
                },
            )
        } else if !hwmon.permission_denied.is_empty() {
            (
                CapabilityStatus::PermissionDenied,
                "Permission denied reading /sys/class/hwmon.",
            )
        } else {
            (
                CapabilityStatus::Unavailable,
                "No readable hwmon sensors found.",
            )
        };
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::HwmonSensors,
            hwmon_status,
            "/sys/class/hwmon/*",
            hwmon_reason,
        ));

        // hp_wmi & ohman-wmi presence
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::HpWmiModule,
            if hp.hp_wmi_loaded {
                CapabilityStatus::ReadOnly
            } else {
                CapabilityStatus::Unavailable
            },
            &hp.hp_wmi_source,
            if hp.hp_wmi_loaded {
                "Upstream hp_wmi module detected (read-only observation; untouched by OmenDeck Linux)."
            } else {
                "hp_wmi module not detected in /sys/module or /proc/modules."
            },
        ));

        if hp.ohman_wmi_device_present {
            notes.push("Detected /dev/ohman-wmi node (presence check only; OmenDeck Linux never opens or calls it).".to_string());
        }
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::ThirdPartyOhmanWmi,
            if hp.ohman_wmi_device_present {
                CapabilityStatus::PartiallyReported
            } else {
                CapabilityStatus::Unavailable
            },
            "/dev/ohman-wmi (stat only)",
            if hp.ohman_wmi_device_present && is_8c78 {
                "Detected /dev/ohman-wmi via stat only (never opened or called). OHMAN lists 8C78 without a verified checkmark; single owner reported >4,800 RPM EC override externally."
            } else if hp.ohman_wmi_device_present {
                "Detected /dev/ohman-wmi via stat only (never opened or called). Third-party kernel module may be active alongside hp_wmi."
            } else {
                "/dev/ohman-wmi not detected on this host. Never accessed by OmenDeck Linux v0.1."
            },
        ));

        // Platform profile
        if let Some(primary) = preferred_profile {
            if primary.deprecated_interface {
                notes.push(
                    "Using deprecated legacy /sys/firmware/acpi/platform_profile fallback (class device absent; kernel removal intended after 2028 LTS)."
                        .to_string(),
                );
            }
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileRead,
                CapabilityStatus::ReadOnly,
                &primary.source_path,
                format!(
                    "Detected {} interface ({} choices).",
                    primary.interface_kind,
                    primary.choices.len()
                ),
            ));
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileWrite,
                if profile_control_eligible {
                    CapabilityStatus::SupportedUnverified
                } else {
                    CapabilityStatus::DisabledBySafety
                },
                &primary.source_path,
                &profile_control_reason,
            ));
        } else if !platform_scan.permission_denied.is_empty() {
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileRead,
                CapabilityStatus::PermissionDenied,
                "/sys/class/platform-profile, /sys/firmware/acpi/platform_profile",
                "Permission denied reading platform-profile attributes.",
            ));
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileWrite,
                CapabilityStatus::PermissionDenied,
                "/sys/class/platform-profile",
                "Permission denied inspecting platform-profile provider.",
            ));
        } else {
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileRead,
                CapabilityStatus::Unavailable,
                "/sys/class/platform-profile, /sys/firmware/acpi/platform_profile",
                "No platform-profile provider detected.",
            ));
            capabilities.insert(CapabilityEntry::new(
                CapabilityId::PlatformProfileWrite,
                CapabilityStatus::Unavailable,
                "/sys/class/platform-profile",
                "No writable platform-profile provider detected.",
            ));
        }

        // Fans & PWM honesty
        let fan_readings: Vec<FanReading> =
            hwmon.sensors.iter().filter_map(|s| s.fan_reading).collect();
        let (fan_status, fan_reason) = if fan_readings.is_empty() {
            (
                CapabilityStatus::Unavailable,
                "No fan*_input attributes found in hwmon.",
            )
        } else if fan_readings
            .iter()
            .all(|r| matches!(r, FanReading::Unavailable))
        {
            (
                CapabilityStatus::Error,
                "Fan sensor attributes returned malformed, negative, or implausible values.",
            )
        } else if fan_readings
            .iter()
            .all(|r| matches!(r, FanReading::UnverifiedZero | FanReading::Unavailable))
        {
            if is_8c78 {
                notes.push(
                    "Fan RPM attributes returned raw 0. Classified as UnverifiedZero (NOT confirmed stopped). Upstream commit fb146a38cb11 conflicts with the 8C78 owner report; root cause is unresolved."
                        .to_string(),
                );
                (
                    CapabilityStatus::ObservedUnresolved,
                    "Raw 0 RPM observed; owner reports HP firmware blocks EC fan reads (diverges from upstream fb146a38cb11). Not shown as stopped.",
                )
            } else {
                notes.push(
                    "Fan RPM attributes returned raw 0. Classified as UnverifiedZero (NOT confirmed stopped without hardware verification)."
                        .to_string(),
                );
                (
                    CapabilityStatus::ObservedUnresolved,
                    "Raw 0 RPM observed; not confirmed stopped without hardware verification.",
                )
            }
        } else if positive_hp_fan_rpm && hp.ohman_wmi_device_present {
            (
                CapabilityStatus::ReadOnly,
                "Positive fan RPM observed via hwmon (read-only). Note: /dev/ohman-wmi is also present; hp_wmi-only readback is not isolated and RPM range/control are unverified.",
            )
        } else {
            (
                CapabilityStatus::ReadOnly,
                "Positive fan RPM observed via hwmon (read-only; single snapshot does not verify fan control or RPM range).",
            )
        };
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::FanRpmRead,
            fan_status,
            "/sys/class/hwmon/*/fan*_input",
            fan_reason,
        ));
        let fan_write_status = if fan_control_eligible {
            CapabilityStatus::SupportedUnverified
        } else if !is_8c78 || fan_conflict_status == ControllerConflictStatus::ActiveFanConflict {
            CapabilityStatus::DisabledBySafety
        } else if hwmon.hp_hwmon_dir.is_none() || hwmon.pwm1_enable_raw.is_none() {
            CapabilityStatus::Unavailable
        } else {
            CapabilityStatus::ObservedUnresolved
        };
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::FanControlWrite,
            fan_write_status,
            hwmon
                .pwm1_enable_source
                .as_deref()
                .unwrap_or("/sys/class/hwmon/*/pwm1_enable"),
            &fan_control_reason,
        ));
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::PwmModeRead,
            if hwmon.pwm1_enable_raw.is_some() {
                CapabilityStatus::ObservedUnresolved
            } else {
                CapabilityStatus::Unavailable
            },
            hwmon
                .pwm1_enable_source
                .as_deref()
                .unwrap_or("/sys/class/hwmon/*/pwm1_enable"),
            if let Some(raw) = &hwmon.pwm1_enable_raw {
                format!(
                    "Observed raw pwm1_enable={raw}; semantics remain unresolved and unmodified."
                )
            } else {
                "pwm1_enable attribute not present on hp hwmon.".to_string()
            },
        ));

        // Optional / disabled v0.1 surfaces
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::KeyboardRgb,
            if hp.rgb_led_paths_present {
                CapabilityStatus::ReadOnly
            } else {
                CapabilityStatus::Unavailable
            },
            "/sys/class/leds/hp::*",
            if hp.rgb_led_paths_present {
                "Detected /sys/class/leds/hp::* path (read-only; RGB writes are not enabled in v0.1)."
            } else if is_8c78 {
                "No confirmed keyboard RGB interface on mainline hp_wmi for observed 8C78 snapshot."
            } else {
                "No /sys/class/leds/hp::* keyboard RGB interface detected on this host."
            },
        ));
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::GpuMuxSwitch,
            if hp.gpu_mux_path_present {
                CapabilityStatus::DisabledBySafety
            } else {
                CapabilityStatus::Unavailable
            },
            "/sys/devices/platform/hp-wmi/gpu_mux_mode",
            if hp.gpu_mux_path_present {
                "GPU MUX interface detected, but switching remains disabled by safety policy in v0.1."
            } else {
                "GPU MUX switching interface not detected; disabled in v0.1."
            },
        ));
        capabilities.insert(CapabilityEntry::new(
            CapabilityId::RawEcAccess,
            CapabilityStatus::DisabledBySafety,
            "EC / WMI mailbox",
            "Zero raw embedded controller writes and zero custom DKMS modules in v0.1.",
        ));

        HardwareSnapshot {
            timestamp_ms: now_ms,
            identity,
            board_classification,
            cpu,
            memory,
            gpu,
            batteries,
            platform_profiles,
            hwmon_sensors: hwmon.sensors,
            pwm1_enable_raw: hwmon.pwm1_enable_raw,
            hp_wmi_loaded: hp.hp_wmi_loaded,
            ohman_wmi_device_present: hp.ohman_wmi_device_present,
            hp_hwmon_dir: hwmon.hp_hwmon_dir,
            profile_control_eligible,
            profile_control_reason,
            fan_control_eligible,
            fan_control_reason,
            controller_audit,
            capabilities,
            notes,
        }
    }
}

/// Convenience one-shot snapshot over the live Linux host.
pub fn collect_snapshot() -> HardwareSnapshot {
    let mut collector = SnapshotCollector::new(FsRoot::host());
    let runner = SystemCommandRunner::new();
    collector.collect(&runner)
}
