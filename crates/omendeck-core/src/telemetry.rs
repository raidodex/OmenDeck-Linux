//! Telemetry structures with provenance, timestamp, unit, and fan-reading honesty.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Quality indicator attached to every `TelemetrySample`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleQuality {
    Live,
    Unverified,
    Stale,
    Unavailable,
}

/// A typed measurement carrying its source path/command, unit, timestamp, and quality.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetrySample<T> {
    pub value: Option<T>,
    pub unit: String,
    pub source: String,
    pub timestamp_ms: u64,
    pub quality: SampleQuality,
}

impl<T> TelemetrySample<T> {
    pub fn live(
        value: T,
        unit: impl Into<String>,
        source: impl Into<String>,
        timestamp_ms: u64,
    ) -> Self {
        Self {
            value: Some(value),
            unit: unit.into(),
            source: source.into(),
            timestamp_ms,
            quality: SampleQuality::Live,
        }
    }

    pub fn unverified(
        value: T,
        unit: impl Into<String>,
        source: impl Into<String>,
        timestamp_ms: u64,
    ) -> Self {
        Self {
            value: Some(value),
            unit: unit.into(),
            source: source.into(),
            timestamp_ms,
            quality: SampleQuality::Unverified,
        }
    }

    pub fn unavailable(
        unit: impl Into<String>,
        source: impl Into<String>,
        timestamp_ms: u64,
    ) -> Self {
        Self {
            value: None,
            unit: unit.into(),
            source: source.into(),
            timestamp_ms,
            quality: SampleQuality::Unavailable,
        }
    }
}

/// Conservative plausibility bounds rejecting corrupt sensor values.
pub const MIN_PLAUSIBLE_TEMP_C: f64 = -20.0;
pub const MAX_PLAUSIBLE_TEMP_C: f64 = 150.0;
pub const MAX_PLAUSIBLE_FAN_RPM: u32 = 20_000;

/// Converts a hwmon millidegree Celsius string into °C, rejecting malformed or implausible values.
pub fn parse_millideg_c(raw: &str) -> Option<f64> {
    let mc = raw.trim().parse::<i64>().ok()?;
    let c = mc as f64 / 1000.0;
    if c.is_finite() && (MIN_PLAUSIBLE_TEMP_C..=MAX_PLAUSIBLE_TEMP_C).contains(&c) {
        Some(c)
    } else {
        None
    }
}

/// Explicit fan RPM representation that refuses to lie about unverified zero readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "rpm")]
pub enum FanReading {
    /// Positive plausible RPM reported by hwmon.
    Rpm(u32),
    /// Raw `0` returned on a board where EC/firmware fan reading is unresolved (e.g., `8C78`).
    UnverifiedZero,
    /// Zero RPM explicitly confirmed (reserved for future verified zero-RPM fan-stop sensors).
    ConfirmedStopped,
    /// Sensor missing, malformed, negative, or implausible.
    Unavailable,
}

impl FanReading {
    pub fn from_raw(raw_rpm: u32, _zero_is_unresolved: bool) -> Self {
        if raw_rpm > MAX_PLAUSIBLE_FAN_RPM {
            Self::Unavailable
        } else if raw_rpm > 0 {
            Self::Rpm(raw_rpm)
        } else {
            Self::UnverifiedZero
        }
    }

    /// Parses a raw hwmon `fan*_input` string with explicit anomaly reason reporting.
    pub fn from_raw_checked(
        raw: &str,
        _zero_is_unresolved: bool,
        confirmed_stopped_evidence: bool,
    ) -> (Self, Option<String>) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return (
                Self::Unavailable,
                Some("empty fan sensor reading".to_string()),
            );
        }
        if let Some(neg) = trimmed.strip_prefix('-') {
            if neg.chars().all(|c| c.is_ascii_digit()) && !neg.is_empty() {
                return (
                    Self::Unavailable,
                    Some(format!("negative fan RPM rejected: {trimmed}")),
                );
            }
        }
        let Ok(rpm) = trimmed.parse::<u32>() else {
            return (
                Self::Unavailable,
                Some(format!("malformed fan RPM rejected: {trimmed}")),
            );
        };
        if rpm > MAX_PLAUSIBLE_FAN_RPM {
            return (
                Self::Unavailable,
                Some(format!(
                    "implausible fan RPM rejected ({rpm} > {MAX_PLAUSIBLE_FAN_RPM})"
                )),
            );
        }
        if rpm > 0 {
            (Self::Rpm(rpm), None)
        } else if confirmed_stopped_evidence {
            (Self::ConfirmedStopped, None)
        } else {
            (Self::UnverifiedZero, None)
        }
    }

    /// Returns a numeric value suitable for sparklines only when physically meaningful.
    pub fn chartable_rpm(self) -> Option<u32> {
        match self {
            Self::Rpm(rpm) => Some(rpm),
            Self::ConfirmedStopped => Some(0),
            Self::UnverifiedZero | Self::Unavailable => None,
        }
    }
}

impl fmt::Display for FanReading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rpm(rpm) => write!(f, "{rpm} RPM"),
            Self::UnverifiedZero => f.write_str("Unverified (raw 0 — not confirmed stopped)"),
            Self::ConfirmedStopped => f.write_str("0 RPM (Confirmed Stopped)"),
            Self::Unavailable => f.write_str("Unavailable"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuInfo {
    pub model_name: Option<String>,
    pub logical_cpus: Option<usize>,
    pub usage_percent: Option<f64>,
    pub package_temp_c: Option<f64>,
    pub avg_freq_mhz: Option<f64>,
    pub load_avg_1m: Option<f64>,
    pub load_avg_5m: Option<f64>,
    pub load_avg_15m: Option<f64>,
    pub source: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_kib: Option<u64>,
    pub available_kib: Option<u64>,
    pub swap_total_kib: Option<u64>,
    pub swap_free_kib: Option<u64>,
    pub source: String,
}

impl MemoryInfo {
    pub fn used_kib(&self) -> Option<u64> {
        let total = self.total_kib?;
        let avail = self.available_kib?;
        if total == 0 || avail > total {
            return None;
        }
        Some(total - avail)
    }

    pub fn used_percent(&self) -> Option<f64> {
        let total = self.total_kib?;
        if total == 0 {
            return None;
        }
        let used = self.used_kib()?;
        Some((used as f64 / total as f64) * 100.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: Option<String>,
    pub driver_version: Option<String>,
    pub pstate: Option<String>,
    pub utilization_percent: Option<f64>,
    pub memory_used_mib: Option<u64>,
    pub memory_total_mib: Option<u64>,
    pub temperature_c: Option<f64>,
    pub power_draw_w: Option<f64>,
    pub source: String,
    pub note: Option<String>,
}

/// Explicit interpretation of `/sys/class/power_supply/<BAT>/cycle_count`.
/// Preserves the raw sysfs integer separately in `BatteryInfo::cycle_count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CycleCountStatus {
    /// Positive integer (`> 0`) returned by sysfs (firmware-reported, not independently calibrated).
    ReportedPositive,
    /// Explicit `"0"` returned by sysfs.
    /// Per Linux ABI (`Documentation/ABI/testing/sysfs-class-power`), `0` means
    /// cycle count info is not available — it does not confirm zero physical cycles.
    SysfsZeroUnconfirmed,
    /// `cycle_count` attribute is not exposed by sysfs.
    Missing,
    /// Attribute could not be read or parsed (e.g., permission denied, I/O error, non-numeric).
    Unavailable,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub name: String,
    pub status: Option<String>,
    pub capacity_percent: Option<u32>,
    pub voltage_v: Option<f64>,
    pub power_w: Option<f64>,
    pub energy_now_wh: Option<f64>,
    pub energy_full_wh: Option<f64>,
    pub energy_full_design_wh: Option<f64>,
    pub health_percent: Option<f64>,
    pub cycle_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_count_status: Option<CycleCountStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle_count_note: Option<String>,
    pub source: String,
}

impl BatteryInfo {
    /// Converts microwatts/microwatt-hours to W / Wh.
    pub fn micro_to_unit(micro: u64) -> f64 {
        micro as f64 / 1_000_000.0
    }

    /// Computes battery health only when both full and positive design capacities are present.
    pub fn compute_health_percent(full: Option<f64>, design: Option<f64>) -> Option<f64> {
        let f = full?;
        let d = design?;
        if d <= 0.0 || !f.is_finite() || !d.is_finite() {
            return None;
        }
        Some(((f / d) * 100.0).clamp(0.0, 150.0))
    }

    /// Returns the explicit cycle-count status, falling back gracefully for older JSON snapshots
    /// that did not serialize `cycle_count_status`.
    pub fn effective_cycle_count_status(&self) -> CycleCountStatus {
        match self.cycle_count_status {
            Some(status) => status,
            None => match self.cycle_count {
                Some(0) => CycleCountStatus::SysfsZeroUnconfirmed,
                Some(_) => CycleCountStatus::ReportedPositive,
                None => CycleCountStatus::Missing,
            },
        }
    }

    /// Formats cycle count honestly for CLI and GUI displays without implying `0` means zero cycles.
    pub fn cycles_display(&self) -> String {
        match (self.effective_cycle_count_status(), self.cycle_count) {
            (CycleCountStatus::ReportedPositive, Some(n)) => format!("{n} (sysfs)"),
            (CycleCountStatus::SysfsZeroUnconfirmed, Some(raw)) => {
                format!("Unavailable (raw sysfs: {raw} — unconfirmed)")
            }
            (CycleCountStatus::ReportedPositive, None)
            | (CycleCountStatus::SysfsZeroUnconfirmed, None) => "Unavailable".to_string(),
            (CycleCountStatus::Missing, _) => "Unavailable (missing sysfs attribute)".to_string(),
            (CycleCountStatus::Unavailable, _) => {
                "Unavailable (unreadable or malformed)".to_string()
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HwmonSensor {
    pub device_dir: String,
    pub device_name: String,
    pub attribute: String,
    pub label: Option<String>,
    pub raw_value: String,
    pub temp_c: Option<f64>,
    pub fan_reading: Option<FanReading>,
    /// Optional non-fatal data-quality note (for example, unlabeled low `acpitz` readings).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformProfileInfo {
    pub interface_kind: String,
    pub provider_name: Option<String>,
    pub current: Option<String>,
    pub choices: Vec<String>,
    pub source_path: String,
    pub deprecated_interface: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_fan_is_never_chartable_as_unverified() {
        assert_eq!(FanReading::from_raw(0, true), FanReading::UnverifiedZero);
        assert_eq!(FanReading::from_raw(0, false), FanReading::UnverifiedZero);
        assert_eq!(FanReading::UnverifiedZero.chartable_rpm(), None);
        assert_eq!(FanReading::from_raw(2400, true).chartable_rpm(), Some(2400));
        assert_eq!(FanReading::from_raw(99_999, true), FanReading::Unavailable);
        assert_eq!(
            FanReading::from_raw_checked("0", true, true).0,
            FanReading::ConfirmedStopped
        );
        assert!(FanReading::from_raw_checked("-100", true, false)
            .1
            .is_some());
        assert!(FanReading::from_raw_checked("ERR", true, false).1.is_some());
        assert!(FanReading::from_raw_checked("50000", true, false)
            .1
            .is_some());
        assert_eq!(parse_millideg_c("54250"), Some(54.25));
        assert_eq!(parse_millideg_c("250000"), None);
        assert_eq!(parse_millideg_c("bad"), None);
    }

    #[test]
    fn battery_health_handles_missing_and_zero_design() {
        assert_eq!(
            BatteryInfo::compute_health_percent(Some(50.0), Some(60.0))
                .map(|v| (v * 10.0).round() / 10.0),
            Some(83.3)
        );
        assert_eq!(
            BatteryInfo::compute_health_percent(Some(50.0), Some(0.0)),
            None
        );
        assert_eq!(BatteryInfo::compute_health_percent(None, Some(60.0)), None);
    }

    #[test]
    fn battery_cycle_count_display_and_legacy_json_fallback(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let zero = BatteryInfo {
            name: "BAT1".to_string(),
            cycle_count: Some(0),
            cycle_count_status: Some(CycleCountStatus::SysfsZeroUnconfirmed),
            ..BatteryInfo::default()
        };
        assert_eq!(
            zero.cycles_display(),
            "Unavailable (raw sysfs: 0 — unconfirmed)"
        );

        let positive = BatteryInfo {
            name: "BAT1".to_string(),
            cycle_count: Some(590),
            cycle_count_status: Some(CycleCountStatus::ReportedPositive),
            ..BatteryInfo::default()
        };
        assert_eq!(positive.cycles_display(), "590 (sysfs)");

        let missing = BatteryInfo {
            name: "BAT1".to_string(),
            cycle_count: None,
            cycle_count_status: Some(CycleCountStatus::Missing),
            ..BatteryInfo::default()
        };
        assert_eq!(
            missing.cycles_display(),
            "Unavailable (missing sysfs attribute)"
        );

        let unreadable = BatteryInfo {
            name: "BAT1".to_string(),
            cycle_count: None,
            cycle_count_status: Some(CycleCountStatus::Unavailable),
            ..BatteryInfo::default()
        };
        assert_eq!(
            unreadable.cycles_display(),
            "Unavailable (unreadable or malformed)"
        );

        // Older snapshots without cycle_count_status infer cleanly while keeping raw value.
        let legacy_zero: BatteryInfo = serde_json::from_str(
            r#"{"name":"BAT1","cycle_count":0,"source":"/sys/class/power_supply/BAT1"}"#,
        )?;
        assert_eq!(
            legacy_zero.effective_cycle_count_status(),
            CycleCountStatus::SysfsZeroUnconfirmed
        );
        assert_eq!(
            legacy_zero.cycles_display(),
            "Unavailable (raw sysfs: 0 — unconfirmed)"
        );

        let legacy_pos: BatteryInfo = serde_json::from_str(
            r#"{"name":"BAT1","cycle_count":112,"source":"/sys/class/power_supply/BAT1"}"#,
        )?;
        assert_eq!(
            legacy_pos.effective_cycle_count_status(),
            CycleCountStatus::ReportedPositive
        );
        assert_eq!(legacy_pos.cycles_display(), "112 (sysfs)");
        Ok(())
    }
}
