//! Typed hardware-control contracts shared between UI, CLI, and `omendeck-privileged-helper`.
//!
//! Only two narrowly scoped operations exist:
//! - `SetPlatformProfile` (`low-power` | `balanced` | `performance`)
//! - `SetFanMode` (`Auto` -> `"2"` | `FullSpeed` -> `"0"`)
//!
//! There is deliberately no `Manual` / `"1"` fan mode, no `pwm1` target, no shell
//! execution field, and no arbitrary file-path parameter.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Hard cap on JSON request payload size accepted by `omendeck-privileged-helper`.
pub const MAX_REQUEST_BYTES: usize = 1024;

/// Shared fail-closed diagnostic reason while `8C78` fan-mode writes are disabled.
pub const FAN_CONTROL_SAFETY_HOLD_REASON: &str = "Fan control temporarily disabled: safe restoration of the HP firmware automatic fan curve has not been validated for this board and BIOS.";

/// Strictly allowlisted DMI board gate for initial hardware write controls.
pub fn is_confirmed_8c78_identity(sys_vendor: Option<&str>, board_name: Option<&str>) -> bool {
    let is_hp = sys_vendor
        .map(|v| {
            let lower = v.trim().to_ascii_lowercase();
            lower == "hp" || lower.contains("hewlett-packard") || lower.contains("hp inc")
        })
        .unwrap_or(false);
    let is_8c78 = board_name
        .map(str::trim)
        .is_some_and(|b| b.eq_ignore_ascii_case("8C78"));
    is_hp && is_8c78
}

/// Supported HP OMEN `8C78` platform-profile choices mapped from kernel ABI tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlatformProfileOption {
    #[serde(rename = "low-power")]
    Eco,
    Balanced,
    Performance,
}

impl PlatformProfileOption {
    pub const ALL: [Self; 3] = [Self::Eco, Self::Balanced, Self::Performance];

    /// Exact kernel `/sys/class/platform-profile/*/profile` token.
    pub fn as_kernel_str(self) -> &'static str {
        match self {
            Self::Eco => "low-power",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    /// UI display label inspired by OMEN profiles without implying guaranteed clock/power targets.
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Eco => "Eco",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }

    pub fn from_kernel_str(raw: &str) -> Option<Self> {
        match raw.trim() {
            "low-power" => Some(Self::Eco),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            _ => None,
        }
    }

    /// Parses either CLI friendly names (`eco`, `balanced`, `performance`) or kernel tokens (`low-power`).
    pub fn from_user_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "eco" | "low-power" => Some(Self::Eco),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            _ => None,
        }
    }
}

impl fmt::Display for PlatformProfileOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_kernel_str())
    }
}

/// Safe `hp-wmi` fan modes supported on board `8C78` via `pwm1_enable`.
///
/// Upstream `drivers/platform/x86/hp/hp-wmi.c` (`fb146a38cb119c8d69633851c7a2ce2c8d34861a`)
/// maps `2` -> `PWM_MODE_AUTO` and `0` -> `PWM_MODE_MAX`. Manual mode (`1`) is intentionally
/// omitted and cannot be constructed or serialized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FanMode {
    Auto,
    FullSpeed,
}

impl FanMode {
    /// Exact documented `pwm1_enable` string value written via the privileged helper.
    pub fn pwm1_enable_value(self) -> &'static str {
        match self {
            Self::Auto => "2",
            Self::FullSpeed => "0",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::FullSpeed => "Full Speed",
        }
    }

    pub fn from_pwm1_enable_raw(raw: &str) -> Option<Self> {
        match raw.trim() {
            "2" => Some(Self::Auto),
            "0" => Some(Self::FullSpeed),
            _ => None,
        }
    }

    pub fn from_user_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "full-speed" | "full_speed" | "fullspeed" | "max" => Some(Self::FullSpeed),
            _ => None,
        }
    }
}

impl fmt::Display for FanMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_label())
    }
}

/// Typed privileged-helper request payload passed over bounded stdin JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum HelperRequest {
    SetPlatformProfile {
        /// Optional relative directory (e.g., `sys/class/platform-profile/platform-profile-0`).
        /// Validated strictly inside the helper; omitted means dynamic `hp-wmi` discovery.
        #[serde(default)]
        provider: Option<String>,
        value: PlatformProfileOption,
        /// Last profile observed by caller to detect concurrent external changes.
        #[serde(default)]
        expected_current: Option<String>,
    },
    SetFanMode {
        /// Optional relative hwmon directory name (e.g., `hwmon7`).
        /// Validated strictly inside the helper to ensure `name == "hp"`.
        #[serde(default)]
        hwmon_device: Option<String>,
        mode: FanMode,
        /// Last raw `pwm1_enable` value observed by caller to detect concurrent changes.
        #[serde(default)]
        expected_raw: Option<String>,
        /// Must be `true` when an uncertain/unclassified external controller may be present.
        #[serde(default)]
        acknowledge_uncertain_controller: bool,
    },
}

/// Machine-readable error classification returned by helper or `pkexec` client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelperErrorKind {
    DisabledBySafety,
    UnsupportedBoard,
    ControllerConflict,
    AcknowledgementRequired,
    ConcurrentChange,
    PermissionDenied,
    PolkitDismissed,
    PolkitDenied,
    ReadbackMismatch,
    Unavailable,
    InvalidRequest,
    UnsafePath,
    HelperMissing,
    Timeout,
    Io,
}

/// Structured JSON response emitted by `omendeck-privileged-helper` on every invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperResponse {
    pub ok: bool,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_kind: Option<HelperErrorKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readback: Option<String>,
    pub message: String,
}

/// Classification of an external controller or profile manager found read-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerKind {
    FanController,
    ProfileManager,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerState {
    Active,
    Uncertain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedController {
    pub name: String,
    pub kind: ControllerKind,
    pub state: ControllerState,
    pub source: String,
    pub detail: String,
}

/// Summary of fan-controller conflict state determining whether fan writes may proceed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerConflictStatus {
    #[default]
    Clear,
    /// Potential controller indicator exists (e.g., `/dev/ohman-wmi` stat-only) without confirmed
    /// active daemon; requires explicit user acknowledgement before fan writes.
    UncertainPresence,
    /// Active competing fan controller detected; fan writes are strictly blocked.
    ActiveFanConflict,
}

/// Read-only audit of external fan controllers and power/profile managers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerAudit {
    #[serde(default)]
    pub controllers: Vec<DetectedController>,
}

impl ControllerAudit {
    pub fn fan_status(&self) -> ControllerConflictStatus {
        let mut uncertain = false;
        for c in &self.controllers {
            if c.kind == ControllerKind::FanController {
                match c.state {
                    ControllerState::Active => return ControllerConflictStatus::ActiveFanConflict,
                    ControllerState::Uncertain => uncertain = true,
                }
            }
        }
        if uncertain {
            ControllerConflictStatus::UncertainPresence
        } else {
            ControllerConflictStatus::Clear
        }
    }

    pub fn active_fan_controllers(&self) -> Vec<&DetectedController> {
        self.controllers
            .iter()
            .filter(|c| {
                c.kind == ControllerKind::FanController && c.state == ControllerState::Active
            })
            .collect()
    }

    pub fn uncertain_fan_controllers(&self) -> Vec<&DetectedController> {
        self.controllers
            .iter()
            .filter(|c| {
                c.kind == ControllerKind::FanController && c.state == ControllerState::Uncertain
            })
            .collect()
    }

    pub fn profile_managers(&self) -> Vec<&DetectedController> {
        self.controllers
            .iter()
            .filter(|c| c.kind == ControllerKind::ProfileManager)
            .collect()
    }

    pub fn has_warnings(&self) -> bool {
        !self.controllers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_gate_matches_only_hp_8c78() {
        assert!(is_confirmed_8c78_identity(Some("HP"), Some("8C78")));
        assert!(is_confirmed_8c78_identity(
            Some("Hewlett-Packard"),
            Some(" 8c78 ")
        ));
        assert!(!is_confirmed_8c78_identity(Some("HP"), Some("8BCD")));
        assert!(!is_confirmed_8c78_identity(Some("Other"), Some("8C78")));
        assert!(!is_confirmed_8c78_identity(Some("HP"), None));
    }

    #[test]
    fn fan_mode_maps_only_auto_and_full_speed() {
        assert_eq!(FanMode::Auto.pwm1_enable_value(), "2");
        assert_eq!(FanMode::FullSpeed.pwm1_enable_value(), "0");
        assert_eq!(FanMode::from_pwm1_enable_raw("2"), Some(FanMode::Auto));
        assert_eq!(FanMode::from_pwm1_enable_raw("0"), Some(FanMode::FullSpeed));
        assert_eq!(FanMode::from_pwm1_enable_raw("1"), None);
        assert_eq!(FanMode::from_user_str("manual"), None);
        assert!(
            serde_json::from_str::<HelperRequest>(r#"{"op":"set_fan_mode","mode":"manual"}"#)
                .is_err()
        );
    }

    #[test]
    fn profile_option_maps_kernel_tokens_strictly() {
        assert_eq!(PlatformProfileOption::Eco.as_kernel_str(), "low-power");
        assert_eq!(PlatformProfileOption::Balanced.as_kernel_str(), "balanced");
        assert_eq!(
            PlatformProfileOption::Performance.as_kernel_str(),
            "performance"
        );
        assert_eq!(
            PlatformProfileOption::from_user_str("eco"),
            Some(PlatformProfileOption::Eco)
        );
        assert_eq!(PlatformProfileOption::from_kernel_str("custom"), None);
    }

    #[test]
    fn controller_audit_separates_active_uncertain_and_profile_managers() {
        let mut audit = ControllerAudit::default();
        assert_eq!(audit.fan_status(), ControllerConflictStatus::Clear);

        audit.controllers.push(DetectedController {
            name: "power-profiles-daemon".to_string(),
            kind: ControllerKind::ProfileManager,
            state: ControllerState::Active,
            source: "systemctl".to_string(),
            detail: "active".to_string(),
        });
        assert_eq!(audit.fan_status(), ControllerConflictStatus::Clear);
        assert_eq!(audit.profile_managers().len(), 1);

        audit.controllers.push(DetectedController {
            name: "ohman-wmi".to_string(),
            kind: ControllerKind::FanController,
            state: ControllerState::Uncertain,
            source: "/dev/ohman-wmi (stat only)".to_string(),
            detail: "node present".to_string(),
        });
        assert_eq!(
            audit.fan_status(),
            ControllerConflictStatus::UncertainPresence
        );

        audit.controllers.push(DetectedController {
            name: "fancontrol".to_string(),
            kind: ControllerKind::FanController,
            state: ControllerState::Active,
            source: "/proc".to_string(),
            detail: "running".to_string(),
        });
        assert_eq!(
            audit.fan_status(),
            ControllerConflictStatus::ActiveFanConflict
        );
    }
}
