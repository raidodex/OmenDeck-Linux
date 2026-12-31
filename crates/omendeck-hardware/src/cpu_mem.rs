//! CPU and memory telemetry from `/proc/stat`, `/proc/cpuinfo`, `/proc/loadavg`, `/proc/meminfo`.

use crate::sysfs::SafeSysfs;
use omendeck_core::{CpuInfo, MemoryInfo};

/// Raw cumulative CPU ticks parsed from the aggregate `cpu` line of `/proc/stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuStatSample {
    pub idle: u64,
    pub total: u64,
}

impl CpuStatSample {
    /// Computes percentage CPU usage between two samples; returns `None` if total delta is zero.
    pub fn usage_percent_since(self, prev: CpuStatSample) -> Option<f64> {
        let total_delta = self.total.saturating_sub(prev.total);
        if total_delta == 0 {
            return None;
        }
        let idle_delta = self.idle.saturating_sub(prev.idle);
        let busy = total_delta.saturating_sub(idle_delta);
        Some(((busy as f64 / total_delta as f64) * 100.0).clamp(0.0, 100.0))
    }
}

pub fn read_cpu_stat_sample(sysfs: &SafeSysfs) -> Option<CpuStatSample> {
    let text = sysfs.read_trimmed("proc/stat").ok()?;
    parse_cpu_stat(&text)
}

pub fn parse_cpu_stat(text: &str) -> Option<CpuStatSample> {
    let first = text.lines().find(|l| l.starts_with("cpu "))?;
    let nums: Vec<u64> = first
        .split_whitespace()
        .skip(1)
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3].saturating_add(nums.get(4).copied().unwrap_or(0));
    let total = nums.iter().copied().fold(0u64, u64::saturating_add);
    Some(CpuStatSample { idle, total })
}

pub fn read_cpu_info(
    sysfs: &SafeSysfs,
    prev_stat: Option<CpuStatSample>,
) -> (CpuInfo, Option<CpuStatSample>) {
    let mut info = CpuInfo {
        source: "/proc/cpuinfo, /proc/stat, /proc/loadavg".to_string(),
        ..CpuInfo::default()
    };

    if let Ok(cpuinfo) = sysfs.read_trimmed("proc/cpuinfo") {
        let mut count = 0usize;
        let mut freq_sum = 0.0f64;
        let mut freq_count = 0usize;
        for line in cpuinfo.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                if key == "processor" {
                    count += 1;
                } else if key == "model name" && info.model_name.is_none() && !val.is_empty() {
                    info.model_name = Some(val.to_string());
                } else if key == "cpu MHz" {
                    if let Ok(mhz) = val.parse::<f64>() {
                        if mhz.is_finite() && mhz > 0.0 {
                            freq_sum += mhz;
                            freq_count += 1;
                        }
                    }
                }
            }
        }
        if count > 0 {
            info.logical_cpus = Some(count);
        }
        if freq_count > 0 {
            info.avg_freq_mhz = Some(freq_sum / freq_count as f64);
        }
    }

    if let Ok(loadavg) = sysfs.read_trimmed("proc/loadavg") {
        let mut parts = loadavg.split_whitespace();
        info.load_avg_1m = parts.next().and_then(|s| s.parse().ok());
        info.load_avg_5m = parts.next().and_then(|s| s.parse().ok());
        info.load_avg_15m = parts.next().and_then(|s| s.parse().ok());
    }

    let current_stat = read_cpu_stat_sample(sysfs);
    if let (Some(prev), Some(curr)) = (prev_stat, current_stat) {
        info.usage_percent = curr.usage_percent_since(prev);
    }

    (info, current_stat)
}

pub fn read_memory_info(sysfs: &SafeSysfs) -> MemoryInfo {
    let mut mem = MemoryInfo {
        source: "/proc/meminfo".to_string(),
        ..MemoryInfo::default()
    };
    let Ok(text) = sysfs.read_trimmed("proc/meminfo") else {
        return mem;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let kib = v
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok());
        match k.trim() {
            "MemTotal" => mem.total_kib = kib,
            "MemAvailable" => mem.available_kib = kib,
            "SwapTotal" => mem.swap_total_kib = kib,
            "SwapFree" => mem.swap_free_kib = kib,
            _ => {}
        }
    }
    mem
}
