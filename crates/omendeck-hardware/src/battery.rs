//! Dynamic `/sys/class/power_supply/*` battery enumeration and unit normalization.

use crate::sysfs::SafeSysfs;
use omendeck_core::{BatteryInfo, CycleCountStatus, OmenDeckError};

#[derive(Debug, Clone, Default)]
pub struct BatteryScan {
    pub batteries: Vec<BatteryInfo>,
    pub permission_denied: Vec<String>,
}

pub fn discover_batteries(sysfs: &SafeSysfs) -> Vec<BatteryInfo> {
    discover_batteries_detailed(sysfs).batteries
}

pub fn discover_batteries_detailed(sysfs: &SafeSysfs) -> BatteryScan {
    let mut scan = BatteryScan::default();
    let entries = match sysfs.read_dir_names("sys/class/power_supply") {
        Ok(e) => e,
        Err(OmenDeckError::PermissionDenied(p)) => {
            scan.permission_denied.push(format!("/{p}"));
            return scan;
        }
        Err(_) => return scan,
    };

    for name in entries {
        let base = format!("sys/class/power_supply/{name}");
        let kind = match sysfs.read_trimmed(&format!("{base}/type")) {
            Ok(k) => k,
            Err(OmenDeckError::PermissionDenied(p)) => {
                scan.permission_denied.push(format!("/{p}"));
                continue;
            }
            Err(_) => continue,
        };
        if !kind.eq_ignore_ascii_case("battery") {
            continue;
        }
        let status = sysfs.read_trimmed(&format!("{base}/status")).ok();
        let capacity_percent = read_u32(sysfs, &format!("{base}/capacity")).filter(|&c| c <= 100);
        let voltage_v =
            read_u64(sysfs, &format!("{base}/voltage_now")).map(BatteryInfo::micro_to_unit);
        let power_w = read_u64(sysfs, &format!("{base}/power_now"))
            .map(BatteryInfo::micro_to_unit)
            .or_else(|| {
                let current_a = read_u64(sysfs, &format!("{base}/current_now"))
                    .map(BatteryInfo::micro_to_unit)?;
                let v = voltage_v?;
                Some(current_a * v)
            });

        let energy_now_wh = read_u64(sysfs, &format!("{base}/energy_now"))
            .map(BatteryInfo::micro_to_unit)
            .or_else(|| charge_to_wh(sysfs, &base, "charge_now", voltage_v));
        let energy_full_wh = read_u64(sysfs, &format!("{base}/energy_full"))
            .map(BatteryInfo::micro_to_unit)
            .or_else(|| charge_to_wh(sysfs, &base, "charge_full", voltage_v));
        let energy_full_design_wh = read_u64(sysfs, &format!("{base}/energy_full_design"))
            .map(BatteryInfo::micro_to_unit)
            .or_else(|| charge_to_wh(sysfs, &base, "charge_full_design", voltage_v));

        let health_percent =
            BatteryInfo::compute_health_percent(energy_full_wh, energy_full_design_wh);
        let (cycle_count, cycle_count_status, cycle_count_note) =
            read_cycle_count(sysfs, &format!("{base}/cycle_count"));

        scan.batteries.push(BatteryInfo {
            name,
            status,
            capacity_percent,
            voltage_v,
            power_w,
            energy_now_wh,
            energy_full_wh,
            energy_full_design_wh,
            health_percent,
            cycle_count,
            cycle_count_status: Some(cycle_count_status),
            cycle_count_note,
            source: format!("/{base}"),
        });
    }
    scan
}

fn read_cycle_count(
    sysfs: &SafeSysfs,
    rel: &str,
) -> (Option<u32>, CycleCountStatus, Option<String>) {
    match sysfs.read_trimmed(rel) {
        Ok(raw) => match raw.parse::<u32>() {
            Ok(0) => (
                Some(0),
                CycleCountStatus::SysfsZeroUnconfirmed,
                Some(
                    "sysfs reported 0; per Linux sysfs-class-power ABI, 0 means cycle count info is not available (does not confirm zero physical cycles)."
                        .to_string(),
                ),
            ),
            Ok(n) => (Some(n), CycleCountStatus::ReportedPositive, None),
            Err(_) => (
                None,
                CycleCountStatus::Unavailable,
                Some("non-numeric or out-of-range cycle_count attribute in sysfs.".to_string()),
            ),
        },
        Err(OmenDeckError::Unavailable(_)) => (None, CycleCountStatus::Missing, None),
        Err(OmenDeckError::PermissionDenied(_)) => (
            None,
            CycleCountStatus::Unavailable,
            Some("permission denied reading sysfs cycle_count.".to_string()),
        ),
        Err(_) => (
            None,
            CycleCountStatus::Unavailable,
            Some("error reading sysfs cycle_count.".to_string()),
        ),
    }
}

fn charge_to_wh(sysfs: &SafeSysfs, base: &str, attr: &str, voltage_v: Option<f64>) -> Option<f64> {
    let v = voltage_v?;
    let ah = read_u64(sysfs, &format!("{base}/{attr}")).map(BatteryInfo::micro_to_unit)?;
    Some(ah * v)
}

fn read_u64(sysfs: &SafeSysfs, rel: &str) -> Option<u64> {
    sysfs.read_trimmed(rel).ok()?.parse::<u64>().ok()
}

fn read_u32(sysfs: &SafeSysfs, rel: &str) -> Option<u32> {
    sysfs.read_trimmed(rel).ok()?.parse::<u32>().ok()
}
