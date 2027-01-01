//! DMI board classification distinguishing known-quirk targets from unknown systems.

use serde::{Deserialize, Serialize};

/// Classification of the host laptop board ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardClassification {
    /// HP OMEN 16-wf1xxx (`8C78`): target board when positive fan RPM has not been observed yet.
    Omen8c78UnresolvedFan,
    /// HP OMEN 16-wf1xxx (`8C78`): positive read-only fan RPM observed; fan/profile writes remain disabled and PWM mode unresolved.
    Omen8c78RpmObserved,
    /// HP system with a board ID not yet observed by OmenDeck Linux.
    HpUnverified,
    /// Non-HP or unidentified system; standard Linux interfaces still apply.
    GenericUnknown,
}

impl BoardClassification {
    pub fn classify(sys_vendor: Option<&str>, board_name: Option<&str>) -> Self {
        let is_hp = sys_vendor
            .map(|v| {
                let lower = v.trim().to_ascii_lowercase();
                lower == "hp" || lower.contains("hewlett-packard") || lower.contains("hp inc")
            })
            .unwrap_or(false);
        let board = board_name.map(str::trim).unwrap_or("");

        if is_hp && board.eq_ignore_ascii_case("8C78") {
            return Self::Omen8c78UnresolvedFan;
        }
        if is_hp {
            return Self::HpUnverified;
        }
        Self::GenericUnknown
    }

    /// Refines `8C78` once positive plausible `hp` hwmon fan RPM has been observed read-only.
    /// Does not imply verified fan control, custom curves, or interpreted `pwm1_enable` semantics.
    pub fn refine_with_fan_observation(self, positive_hp_fan_rpm_observed: bool) -> Self {
        if self == Self::Omen8c78UnresolvedFan && positive_hp_fan_rpm_observed {
            Self::Omen8c78RpmObserved
        } else {
            self
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Omen8c78UnresolvedFan => "HP OMEN 16-wf1xxx (8C78 — Unresolved Fan Readback)",
            Self::Omen8c78RpmObserved => {
                "HP OMEN 16-wf1xxx (8C78 — Read-Only Fan RPM Observed; Control Disabled)"
            }
            Self::HpUnverified => "HP System (Unverified Board)",
            Self::GenericUnknown => "Generic / Unidentified System",
        }
    }

    /// True when `fan*_input = 0` must be classified as `UnverifiedZero` instead of stopped.
    pub fn has_unresolved_zero_fan_quirk(&self) -> bool {
        matches!(
            self,
            Self::Omen8c78UnresolvedFan | Self::Omen8c78RpmObserved
        )
    }
}

/// Host identity discovered from DMI, `/etc/os-release`, and `/proc/version`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemIdentity {
    pub os_pretty_name: Option<String>,
    pub kernel_release: Option<String>,
    pub architecture: String,
    pub sys_vendor: Option<String>,
    pub product_name: Option<String>,
    pub board_vendor: Option<String>,
    pub board_name: Option<String>,
    pub bios_version: Option<String>,
    pub product_serial: Option<String>,
    pub product_uuid: Option<String>,
    pub classification: Option<BoardClassification>,
}

impl SystemIdentity {
    pub fn board_classification(&self) -> BoardClassification {
        self.classification.clone().unwrap_or_else(|| {
            BoardClassification::classify(self.sys_vendor.as_deref(), self.board_name.as_deref())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_8c78_case_insensitively() {
        assert_eq!(
            BoardClassification::classify(Some("HP"), Some("8c78")),
            BoardClassification::Omen8c78UnresolvedFan
        );
        let refined = BoardClassification::classify(Some("HP"), Some("8C78"))
            .refine_with_fan_observation(true);
        assert_eq!(refined, BoardClassification::Omen8c78RpmObserved);
        assert!(refined.has_unresolved_zero_fan_quirk());
        assert_eq!(
            BoardClassification::classify(Some("HP"), Some("8BCD"))
                .refine_with_fan_observation(true),
            BoardClassification::HpUnverified
        );
        assert_eq!(
            BoardClassification::classify(Some("HP"), Some("8BCD")),
            BoardClassification::HpUnverified
        );
        assert_eq!(
            BoardClassification::classify(Some("ExampleCorp"), Some("UNKNOWN1")),
            BoardClassification::GenericUnknown
        );
    }
}
