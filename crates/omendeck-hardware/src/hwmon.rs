//! Dynamic `/sys/class/hwmon/*` enumeration — never hardcodes `hwmon7`.

use crate::sysfs::SafeSysfs;
use omendeck_core::{
    parse_millideg_c, BoardClassification, FanReading, HwmonSensor, OmenDeckError,
};

#[derive(Debug, Clone, Default)]
pub struct HwmonScan {
    pub sensors: Vec<HwmonSensor>,
    pub has_hp_hwmon: bool,
    pub hp_hwmon_dir: Option<String>,
    pub cpu_package_temp_c: Option<f64>,
    pub pwm1_enable_raw: Option<String>,
    pub pwm1_enable_source: Option<String>,
    pub permission_denied: Vec<String>,
    pub anomalies: Vec<String>,
    pub quality_notes: Vec<String>,
}

/// Below this threshold, unlabeled `acpitz` readings are flagged as uncertain rather than
/// confirmed component temperatures (raw reading is preserved).
const UNCERTAIN_UNLABELED_ACPITZ_BELOW_C: f64 = 20.0;

pub fn scan_hwmon(sysfs: &SafeSysfs, classification: &BoardClassification) -> HwmonScan {
    let mut scan = HwmonScan::default();
    let mut cpu_temp_priority: u8 = 0;
    let dirs = match sysfs.read_dir_names("sys/class/hwmon") {
        Ok(d) => d,
        Err(OmenDeckError::PermissionDenied(p)) => {
            scan.permission_denied.push(format!("/{p}"));
            return scan;
        }
        Err(_) => return scan,
    };
    let zero_is_unresolved = classification.has_unresolved_zero_fan_quirk();

    for dir in dirs {
        let base = format!("sys/class/hwmon/{dir}");
        let name = match sysfs.read_trimmed(&format!("{base}/name")) {
            Ok(n) => n,
            Err(OmenDeckError::PermissionDenied(p)) => {
                scan.permission_denied.push(format!("/{p}"));
                continue;
            }
            Err(_) => continue,
        };
        if name.eq_ignore_ascii_case("hp") {
            scan.has_hp_hwmon = true;
            if scan.hp_hwmon_dir.is_none() {
                scan.hp_hwmon_dir = Some(dir.clone());
            }
        }
        let attrs = match sysfs.read_dir_names(&base) {
            Ok(a) => a,
            Err(OmenDeckError::PermissionDenied(p)) => {
                scan.permission_denied.push(format!("/{p}"));
                continue;
            }
            Err(_) => continue,
        };
        for attr in attrs {
            if is_temp_input(&attr) {
                let path = format!("{base}/{attr}");
                match sysfs.read_trimmed(&path) {
                    Ok(raw) => {
                        let temp_c = parse_millideg_c(&raw);
                        if temp_c.is_none() {
                            scan.anomalies.push(format!(
                                "Ignored malformed or implausible temperature at /{path}: {raw}"
                            ));
                        }
                        let label_attr = attr.replace("_input", "_label");
                        let label = sysfs.read_trimmed(&format!("{base}/{label_attr}")).ok();
                        let candidate_priority =
                            cpu_package_temp_priority(&name, &attr, label.as_deref());
                        if candidate_priority > cpu_temp_priority {
                            if let Some(t) = temp_c {
                                scan.cpu_package_temp_c = Some(t);
                                cpu_temp_priority = candidate_priority;
                            }
                        }
                        let quality_note = temp_c.and_then(|t| {
                            if is_uncertain_acpitz(&name, label.as_deref(), t) {
                                let msg = format!(
                                    "Uncertain unlabeled acpitz reading ({t:.1} C < {UNCERTAIN_UNLABELED_ACPITZ_BELOW_C:.0} C); not confirmed as a component temperature."
                                );
                                scan.quality_notes.push(format!(
                                    "Sensor {dir}/{attr} (acpitz, {t:.1} C) is unlabeled and below {UNCERTAIN_UNLABELED_ACPITZ_BELOW_C:.0} C; marked uncertain rather than a confirmed component temperature."
                                ));
                                Some(msg)
                            } else {
                                None
                            }
                        });
                        scan.sensors.push(HwmonSensor {
                            device_dir: dir.clone(),
                            device_name: name.clone(),
                            attribute: attr,
                            label,
                            raw_value: raw,
                            temp_c,
                            fan_reading: None,
                            quality_note,
                        });
                    }
                    Err(OmenDeckError::PermissionDenied(p)) => {
                        scan.permission_denied.push(format!("/{p}"));
                    }
                    Err(_) => {}
                }
            } else if is_fan_input(&attr) {
                let path = format!("{base}/{attr}");
                match sysfs.read_trimmed(&path) {
                    Ok(raw) => {
                        let (reading, anomaly) =
                            FanReading::from_raw_checked(&raw, zero_is_unresolved, false);
                        if let Some(msg) = anomaly {
                            scan.anomalies.push(format!("/{path}: {msg}"));
                        }
                        let label_attr = attr.replace("_input", "_label");
                        let label = sysfs.read_trimmed(&format!("{base}/{label_attr}")).ok();
                        scan.sensors.push(HwmonSensor {
                            device_dir: dir.clone(),
                            device_name: name.clone(),
                            attribute: attr,
                            label,
                            raw_value: raw,
                            temp_c: None,
                            fan_reading: Some(reading),
                            quality_note: None,
                        });
                    }
                    Err(OmenDeckError::PermissionDenied(p)) => {
                        scan.permission_denied.push(format!("/{p}"));
                    }
                    Err(_) => {}
                }
            } else if attr == "pwm1_enable" && name.eq_ignore_ascii_case("hp") {
                let path = format!("{base}/{attr}");
                match sysfs.read_trimmed(&path) {
                    Ok(raw) => {
                        scan.pwm1_enable_raw = Some(raw.clone());
                        scan.pwm1_enable_source = Some(format!("/{path}"));
                        scan.sensors.push(HwmonSensor {
                            device_dir: dir.clone(),
                            device_name: name.clone(),
                            attribute: attr,
                            label: Some("Raw pwm1_enable (read-only)".to_string()),
                            raw_value: raw,
                            temp_c: None,
                            fan_reading: None,
                            quality_note: None,
                        });
                    }
                    Err(OmenDeckError::PermissionDenied(p)) => {
                        scan.permission_denied.push(format!("/{p}"));
                    }
                    Err(_) => {}
                }
            }
        }
    }

    scan
}

fn cpu_package_temp_priority(device_name: &str, attr: &str, label: Option<&str>) -> u8 {
    if !matches!(device_name, "coretemp" | "k10temp" | "zenpower") {
        return 0;
    }
    if let Some(lbl) = label {
        let lower = lbl.trim().to_ascii_lowercase();
        if lower == "package id 0" || lower == "tctl" || lower == "tdie" {
            return 3;
        }
        if lower.starts_with("package id") {
            return 2;
        }
        // Never substitute an individual core sensor (e.g., Core 8 / temp10_input) for package temp.
        return 0;
    }
    if attr == "temp1_input" {
        1
    } else {
        0
    }
}

fn is_uncertain_acpitz(device_name: &str, label: Option<&str>, temp_c: f64) -> bool {
    device_name.eq_ignore_ascii_case("acpitz")
        && label.is_none()
        && temp_c < UNCERTAIN_UNLABELED_ACPITZ_BELOW_C
}

fn is_temp_input(name: &str) -> bool {
    name.starts_with("temp") && name.ends_with("_input")
}

fn is_fan_input(name: &str) -> bool {
    name.starts_with("fan") && name.ends_with("_input")
}
