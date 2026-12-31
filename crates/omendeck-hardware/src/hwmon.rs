//! Dynamic `/sys/class/hwmon/*` enumeration — never hardcodes `hwmon7`.

use crate::sysfs::SafeSysfs;
use omendeck_core::{
    parse_millideg_c, BoardClassification, FanReading, HwmonSensor, OmenDeckError,
};

#[derive(Debug, Clone, Default)]
pub struct HwmonScan {
    pub sensors: Vec<HwmonSensor>,
    pub has_hp_hwmon: bool,
    pub cpu_package_temp_c: Option<f64>,
    pub pwm1_enable_raw: Option<String>,
    pub pwm1_enable_source: Option<String>,
    pub permission_denied: Vec<String>,
    pub anomalies: Vec<String>,
}

pub fn scan_hwmon(sysfs: &SafeSysfs, classification: &BoardClassification) -> HwmonScan {
    let mut scan = HwmonScan::default();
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
                        if scan.cpu_package_temp_c.is_none()
                            && matches!(name.as_str(), "coretemp" | "k10temp" | "zenpower")
                        {
                            scan.cpu_package_temp_c = temp_c;
                        }
                        scan.sensors.push(HwmonSensor {
                            device_dir: dir.clone(),
                            device_name: name.clone(),
                            attribute: attr,
                            label,
                            raw_value: raw,
                            temp_c,
                            fan_reading: None,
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

fn is_temp_input(name: &str) -> bool {
    name.starts_with("temp") && name.ends_with("_input")
}

fn is_fan_input(name: &str) -> bool {
    name.starts_with("fan") && name.ends_with("_input")
}
