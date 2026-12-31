//! Modern `/sys/class/platform-profile/*` discovery with legacy ACPI fallback.

use crate::sysfs::SafeSysfs;
use omendeck_core::{OmenDeckError, PlatformProfileInfo};

#[derive(Debug, Clone, Default)]
pub struct PlatformProfileScan {
    pub profiles: Vec<PlatformProfileInfo>,
    pub permission_denied: Vec<String>,
}

/// Discovers platform profiles per `sysfs-platform_profile.rst`, preferring class devices.
pub fn discover_platform_profiles(sysfs: &SafeSysfs) -> Vec<PlatformProfileInfo> {
    discover_platform_profiles_detailed(sysfs).profiles
}

pub fn discover_platform_profiles_detailed(sysfs: &SafeSysfs) -> PlatformProfileScan {
    let mut scan = PlatformProfileScan::default();
    match sysfs.read_dir_names("sys/class/platform-profile") {
        Ok(entries) => {
            for entry in entries {
                let base = format!("sys/class/platform-profile/{entry}");
                let current = match sysfs.read_trimmed(&format!("{base}/profile")) {
                    Ok(v) => Some(v),
                    Err(OmenDeckError::PermissionDenied(p)) => {
                        scan.permission_denied.push(format!("/{p}"));
                        None
                    }
                    Err(_) => None,
                };
                let choices = match sysfs.read_trimmed(&format!("{base}/choices")) {
                    Ok(v) => parse_choices(v),
                    Err(OmenDeckError::PermissionDenied(p)) => {
                        scan.permission_denied.push(format!("/{p}"));
                        Vec::new()
                    }
                    Err(_) => Vec::new(),
                };
                if current.is_some() || !choices.is_empty() {
                    scan.profiles.push(PlatformProfileInfo {
                        interface_kind: "class".to_string(),
                        provider_name: sysfs.read_trimmed(&format!("{base}/name")).ok(),
                        current,
                        choices,
                        source_path: format!("/{base}"),
                        deprecated_interface: false,
                    });
                }
            }
        }
        Err(OmenDeckError::PermissionDenied(p)) => {
            scan.permission_denied.push(format!("/{p}"));
        }
        Err(_) => {}
    }

    if !scan.profiles.is_empty() {
        return scan;
    }

    let legacy_current = match sysfs.read_trimmed("sys/firmware/acpi/platform_profile") {
        Ok(v) => Some(v),
        Err(OmenDeckError::PermissionDenied(p)) => {
            scan.permission_denied.push(format!("/{p}"));
            None
        }
        Err(_) => None,
    };
    let legacy_choices = match sysfs.read_trimmed("sys/firmware/acpi/platform_profile_choices") {
        Ok(v) => parse_choices(v),
        Err(OmenDeckError::PermissionDenied(p)) => {
            scan.permission_denied.push(format!("/{p}"));
            Vec::new()
        }
        Err(_) => Vec::new(),
    };
    if legacy_current.is_some() || !legacy_choices.is_empty() {
        scan.profiles.push(PlatformProfileInfo {
            interface_kind: "legacy_acpi".to_string(),
            provider_name: None,
            current: legacy_current,
            choices: legacy_choices,
            source_path: "/sys/firmware/acpi/platform_profile".to_string(),
            deprecated_interface: true,
        });
    }
    scan
}

pub fn parse_choices(raw: String) -> Vec<String> {
    raw.split_whitespace().map(str::to_string).collect()
}
