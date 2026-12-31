//! DMI, OS, and kernel identity discovery.

use crate::sysfs::SafeSysfs;
use omendeck_core::{BoardClassification, SystemIdentity};

pub fn read_system_identity(sysfs: &SafeSysfs) -> SystemIdentity {
    let os_pretty_name = read_os_pretty_name(sysfs);
    let kernel_release = read_kernel_release(sysfs);
    let sys_vendor = opt_read(sysfs, "sys/class/dmi/id/sys_vendor");
    let product_name = opt_read(sysfs, "sys/class/dmi/id/product_name");
    let board_vendor = opt_read(sysfs, "sys/class/dmi/id/board_vendor");
    let board_name = opt_read(sysfs, "sys/class/dmi/id/board_name");
    let bios_version = opt_read(sysfs, "sys/class/dmi/id/bios_version");
    let product_serial = opt_read(sysfs, "sys/class/dmi/id/product_serial");
    let product_uuid = opt_read(sysfs, "sys/class/dmi/id/product_uuid");
    let classification = Some(BoardClassification::classify(
        sys_vendor.as_deref(),
        board_name.as_deref(),
    ));

    SystemIdentity {
        os_pretty_name,
        kernel_release,
        architecture: std::env::consts::ARCH.to_string(),
        sys_vendor,
        product_name,
        board_vendor,
        board_name,
        bios_version,
        product_serial,
        product_uuid,
        classification,
    }
}

fn opt_read(sysfs: &SafeSysfs, rel: &str) -> Option<String> {
    let val = sysfs.read_trimmed(rel).ok()?;
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn read_os_pretty_name(sysfs: &SafeSysfs) -> Option<String> {
    let content = sysfs.read_os_release().ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            let trimmed = rest.trim().trim_matches('"');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn read_kernel_release(sysfs: &SafeSysfs) -> Option<String> {
    if let Some(rel) = opt_read(sysfs, "proc/sys/kernel/osrelease") {
        return Some(rel);
    }
    let version = sysfs.read_trimmed("proc/version").ok()?;
    let mut parts = version.split_whitespace();
    let _linux = parts.next()?;
    let _version = parts.next()?;
    parts.next().map(str::to_string)
}
