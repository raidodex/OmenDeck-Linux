//! Read-only GPU telemetry via `nvidia-smi` CSV fallback — never fabricates metrics from P-state.

use crate::runner::CommandRunner;
use omendeck_core::GpuInfo;

const NVIDIA_QUERY_FIELDS: &str =
    "name,driver_version,pstate,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw";

pub fn query_nvidia_gpu(runner: &dyn CommandRunner) -> Option<GpuInfo> {
    let output = runner
        .run(
            "nvidia-smi",
            &[
                &format!("--query-gpu={NVIDIA_QUERY_FIELDS}"),
                "--format=csv,noheader,nounits",
            ],
        )
        .ok()?;
    if !output.success() {
        return None;
    }
    parse_nvidia_smi_csv(&output.stdout)
}

pub fn parse_nvidia_smi_csv(stdout: &str) -> Option<GpuInfo> {
    let line = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    let cols: Vec<&str> = line.split(',').map(str::trim).collect();
    if cols.len() < 3 {
        return None;
    }
    let name = clean_str(cols.first().copied());
    let driver_version = clean_str(cols.get(1).copied());
    let pstate = clean_str(cols.get(2).copied());
    let utilization_percent = cols
        .get(3)
        .copied()
        .and_then(parse_opt_f64)
        .filter(|&v| (0.0..=100.0).contains(&v));
    let memory_used_mib = cols.get(4).copied().and_then(parse_opt_u64);
    let memory_total_mib = cols.get(5).copied().and_then(parse_opt_u64);
    let temperature_c = cols
        .get(6)
        .copied()
        .and_then(parse_opt_f64)
        .filter(|&t| (-20.0..=150.0).contains(&t));
    let power_draw_w = cols
        .get(7)
        .copied()
        .and_then(parse_opt_f64)
        .filter(|&w| (0.0..=1000.0).contains(&w));

    let note = if utilization_percent.is_none()
        && memory_used_mib.is_none()
        && temperature_c.is_none()
        && power_draw_w.is_none()
    {
        Some("Utilization, VRAM, temperature, and power draw were not reported; P-state alone does not imply load.".to_string())
    } else {
        None
    };

    Some(GpuInfo {
        name,
        driver_version,
        pstate,
        utilization_percent,
        memory_used_mib,
        memory_total_mib,
        temperature_c,
        power_draw_w,
        source: "nvidia-smi".to_string(),
        note,
    })
}

fn clean_str(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.is_empty() || is_na(s) {
        None
    } else {
        Some(s.to_string())
    }
}

fn parse_opt_f64(raw: &str) -> Option<f64> {
    if is_na(raw) {
        return None;
    }
    let v = raw.parse::<f64>().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn parse_opt_u64(raw: &str) -> Option<u64> {
    if is_na(raw) {
        return None;
    }
    raw.parse::<u64>().ok()
}

fn is_na(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower == "n/a"
        || lower == "[n/a]"
        || lower == "[not supported]"
        || lower == "[unknown error]"
}
