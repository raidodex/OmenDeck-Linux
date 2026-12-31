//! Explicit capability status model — never conflates unknown with unsupported or zero.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Ten explicit capability states required across diagnostics, CLI, and UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    /// Confirmed working on physical target hardware with reproducible evidence.
    SupportedVerified,
    /// Interface is present and matches upstream documentation, but not physically verified by this app.
    SupportedUnverified,
    /// Raw value was observed (e.g., `fan1_input = 0` or `pwm1_enable = 2`) with unresolved meaning/conflict.
    ObservedUnresolved,
    /// Partial third-party or owner-reported evidence exists without full independent verification.
    PartiallyReported,
    /// Hardware or firmware does not support this feature.
    Unsupported,
    /// Expected sysfs/proc/command source is not present in this environment.
    Unavailable,
    /// Interface exists but current unprivileged user cannot read or write it.
    PermissionDenied,
    /// Interface can be read safely; write control is not enabled.
    ReadOnly,
    /// Deliberately disabled in v0.1 for thermal/hardware safety.
    DisabledBySafety,
    /// Reading or parsing the interface produced an error.
    Error,
}

impl CapabilityStatus {
    /// Concise human-readable badge label for CLI and GTK UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::SupportedVerified => "Verified",
            Self::SupportedUnverified => "Unverified",
            Self::ObservedUnresolved => "Observed (Unresolved)",
            Self::PartiallyReported => "Partially Reported",
            Self::Unsupported => "Unsupported",
            Self::Unavailable => "Unavailable",
            Self::PermissionDenied => "Permission Denied",
            Self::ReadOnly => "Read-Only",
            Self::DisabledBySafety => "Disabled by Safety",
            Self::Error => "Error",
        }
    }

    /// Whether a control bound to this status may be presented as interactive/writable.
    pub fn is_writable(self) -> bool {
        matches!(self, Self::SupportedVerified)
    }
}

impl fmt::Display for CapabilityStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Stable identifiers for every subsystem tracked by OmenDeck Linux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityId {
    SystemIdentity,
    CpuTelemetry,
    MemoryTelemetry,
    GpuIdentity,
    GpuLiveMetrics,
    BatteryTelemetry,
    BatteryChargeLimit,
    HwmonSensors,
    HpWmiModule,
    PlatformProfileRead,
    PlatformProfileWrite,
    FanRpmRead,
    FanControlWrite,
    PwmModeRead,
    KeyboardRgb,
    GpuMuxSwitch,
    RawEcAccess,
    ThirdPartyOhmanWmi,
}

impl CapabilityId {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::SystemIdentity => "DMI & OS Identity",
            Self::CpuTelemetry => "CPU Telemetry",
            Self::MemoryTelemetry => "Memory Telemetry",
            Self::GpuIdentity => "GPU Identity & Driver",
            Self::GpuLiveMetrics => "GPU Utilization / Temp / Power",
            Self::BatteryTelemetry => "Battery Telemetry",
            Self::BatteryChargeLimit => "Battery Charge Limit",
            Self::HwmonSensors => "hwmon Temperature Sensors",
            Self::HpWmiModule => "hp_wmi Kernel Module",
            Self::PlatformProfileRead => "Platform Profile (Read)",
            Self::PlatformProfileWrite => "Platform Profile (Write)",
            Self::FanRpmRead => "Fan RPM Readback",
            Self::FanControlWrite => "Fan Curve / Max-Fan Control",
            Self::PwmModeRead => "pwm1_enable Observation",
            Self::KeyboardRgb => "Keyboard RGB Lighting",
            Self::GpuMuxSwitch => "GPU MUX Switch",
            Self::RawEcAccess => "Raw Embedded Controller Access",
            Self::ThirdPartyOhmanWmi => "Third-Party ohman-wmi Presence",
        }
    }
}

/// Single capability assessment entry with source and honest explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityEntry {
    pub id: CapabilityId,
    pub status: CapabilityStatus,
    pub source: String,
    pub reason: String,
}

impl CapabilityEntry {
    pub fn new(
        id: CapabilityId,
        status: CapabilityStatus,
        source: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            id,
            status,
            source: source.into(),
            reason: reason.into(),
        }
    }
}

/// Ordered registry mapping each `CapabilityId` to its detected entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityRegistry {
    entries: BTreeMap<CapabilityId, CapabilityEntry>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, entry: CapabilityEntry) {
        self.entries.insert(entry.id, entry);
    }

    pub fn get(&self, id: CapabilityId) -> Option<&CapabilityEntry> {
        self.entries.get(&id)
    }

    pub fn status_of(&self, id: CapabilityId) -> CapabilityStatus {
        self.entries
            .get(&id)
            .map(|e| e.status)
            .unwrap_or(CapabilityStatus::Unavailable)
    }

    pub fn iter(&self) -> impl Iterator<Item = &CapabilityEntry> {
        self.entries.values()
    }

    pub fn entries(&self) -> Vec<&CapabilityEntry> {
        self.entries.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_verified_is_writable() {
        let all = [
            CapabilityStatus::SupportedVerified,
            CapabilityStatus::SupportedUnverified,
            CapabilityStatus::ObservedUnresolved,
            CapabilityStatus::PartiallyReported,
            CapabilityStatus::Unsupported,
            CapabilityStatus::Unavailable,
            CapabilityStatus::PermissionDenied,
            CapabilityStatus::ReadOnly,
            CapabilityStatus::DisabledBySafety,
            CapabilityStatus::Error,
        ];
        for st in all {
            assert_eq!(st.is_writable(), st == CapabilityStatus::SupportedVerified);
        }
    }
}
