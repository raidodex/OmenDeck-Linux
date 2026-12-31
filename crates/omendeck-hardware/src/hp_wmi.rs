//! Read-only detection of `hp_wmi` module and optional third-party `ohman-wmi` device node.
//! Never opens `/dev/ohman-wmi`, never performs ioctls, and never writes EC registers.

use crate::sysfs::SafeSysfs;

#[derive(Debug, Clone, Default)]
pub struct HpWmiStatus {
    pub hp_wmi_loaded: bool,
    pub hp_wmi_source: String,
    pub ohman_wmi_device_present: bool,
    pub charge_limit_path_present: bool,
    pub gpu_mux_path_present: bool,
    pub rgb_led_paths_present: bool,
}

pub fn probe_hp_wmi(sysfs: &SafeSysfs) -> HpWmiStatus {
    let mut status = HpWmiStatus {
        hp_wmi_source: "/proc/modules, /sys/module/hp_wmi".to_string(),
        ..HpWmiStatus::default()
    };

    if sysfs.exists_no_follow("sys/module/hp_wmi").unwrap_or(false) {
        status.hp_wmi_loaded = true;
    } else if let Ok(mods) = sysfs.read_trimmed("proc/modules") {
        status.hp_wmi_loaded = mods
            .lines()
            .any(|l| l.split_whitespace().next() == Some("hp_wmi"));
    }

    // Presence check only — never open or issue ioctls to /dev/ohman-wmi.
    status.ohman_wmi_device_present = sysfs.exists_no_follow("dev/ohman-wmi").unwrap_or(false);

    status.charge_limit_path_present = sysfs
        .exists_no_follow("sys/devices/platform/hp-wmi/battery_charge_mode")
        .unwrap_or(false);
    status.gpu_mux_path_present = sysfs
        .exists_no_follow("sys/devices/platform/hp-wmi/gpu_mux_mode")
        .unwrap_or(false);

    if let Ok(leds) = sysfs.read_dir_names("sys/class/leds") {
        status.rgb_led_paths_present = leds
            .iter()
            .any(|l| l.starts_with("hp::kbd") || l.starts_with("hp::lightbar"));
    }

    status
}
