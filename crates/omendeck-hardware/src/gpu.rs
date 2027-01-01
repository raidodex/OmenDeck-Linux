//! Read-only GPU telemetry via `nvidia-smi` CSV fallback — never fabricates metrics from P-state.

use crate::runner::CommandRunner;
use omendeck_core::GpuInfo;

const NVIDIA_QUERY_FIELDS: &str =
    "name,driver_version,pstate,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw";

/// Hard upper/lower bounds rejecting clearly corrupt driver wattage readings.
const MIN_PLAUSIBLE_GPU_POWER_W: f64 = 0.0;
const MAX_PLAUSIBLE_GPU_POWER_W: f64 = 1000.0;

/// Threshold above which reported power draw is treated as implausible/uncertain when the GPU
/// simultaneously reports near-idle utilization (`<= 5%`) and cool temperature (`<= 55 C`).
/// Never clamps or invents a replacement wattage.
const IDLE_ANOMALY_POWER_W: f64 = 300.0;
const IDLE_ANOMALY_MAX_UTIL_PCT: f64 = 5.0;
const IDLE_ANOMALY_MAX_TEMP_C: f64 = 55.0;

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
    let (power_draw_w, power_note) =
        evaluate_power_draw(cols.get(7).copied(), utilization_percent, temperature_c);

    let mut notes = Vec::new();
    if utilization_percent.is_none()
        && memory_used_mib.is_none()
        && temperature_c.is_none()
        && power_draw_w.is_none()
    {
        notes.push("Utilization, VRAM, temperature, and power draw were not reported; P-state alone does not imply load.".to_string());
    }
    if let Some(msg) = power_note {
        notes.push(msg);
    }
    let note = if notes.is_empty() {
        None
    } else {
        Some(notes.join(" "))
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

/// Parses `nvidia-smi` `power.draw` (in watts via `nounits`) without clamping or inventing values.
/// Returns `(None, Some(reason))` when the reading is malformed, out of range, or implausible
/// relative to simultaneous low utilization and cool GPU temperature.
fn evaluate_power_draw(
    raw_col: Option<&str>,
    utilization_percent: Option<f64>,
    temperature_c: Option<f64>,
) -> (Option<f64>, Option<String>) {
    let Some(raw) = raw_col else {
        return (None, None);
    };
    if is_na(raw) {
        return (None, None);
    }
    let Ok(w) = raw.parse::<f64>() else {
        return (
            None,
            Some(format!(
                "Ignored malformed nvidia-smi power.draw value '{raw}'; marked unavailable."
            )),
        );
    };
    if !w.is_finite() {
        return (
            None,
            Some(format!(
                "Ignored non-finite nvidia-smi power.draw value '{raw}'; marked unavailable."
            )),
        );
    }
    if !(MIN_PLAUSIBLE_GPU_POWER_W..=MAX_PLAUSIBLE_GPU_POWER_W).contains(&w) {
        return (
            None,
            Some(format!(
                "Driver reported out-of-range power.draw={w:.2} W (outside {MIN_PLAUSIBLE_GPU_POWER_W:.0}–{MAX_PLAUSIBLE_GPU_POWER_W:.0} W); marked unavailable without clamping or correcting."
            )),
        );
    }
    if w > IDLE_ANOMALY_POWER_W {
        if let (Some(util), Some(temp)) = (utilization_percent, temperature_c) {
            if util <= IDLE_ANOMALY_MAX_UTIL_PCT && temp <= IDLE_ANOMALY_MAX_TEMP_C {
                return (
                    None,
                    Some(format!(
                        "Driver reported power.draw={w:.2} W while utilization={util:.0}% and temperature={temp:.2} C; marked unavailable/uncertain (not clamped or corrected) because the reading is implausible for this idle/low-load operating state."
                    )),
                );
            }
        }
    }
    (Some(w), None)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_implausible_idle_power_spike_unavailable_without_clamping() -> Result<(), &'static str>
    {
        let gpu = parse_nvidia_smi_csv(
            "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P0, 0, 11, 8188, 40.45, 590.01\n",
        )
        .ok_or("expected parsed gpu")?;
        assert_eq!(gpu.pstate.as_deref(), Some("P0"));
        assert_eq!(gpu.utilization_percent, Some(0.0));
        assert_eq!(gpu.memory_used_mib, Some(11));
        assert_eq!(gpu.memory_total_mib, Some(8188));
        assert_eq!(gpu.temperature_c, Some(40.45));
        assert_eq!(gpu.power_draw_w, None);
        let note = gpu.note.ok_or("expected anomaly note")?;
        assert!(note.contains("590.01 W"));
        assert!(note.contains("0%"));
        assert!(note.contains("40.45 C"));
        assert!(note.contains("unavailable/uncertain"));
        Ok(())
    }

    #[test]
    fn marks_out_of_range_and_malformed_power_unavailable_with_reason() -> Result<(), &'static str>
    {
        let neg = parse_nvidia_smi_csv("Test GPU, 570.00, P8, 0, 10, 4096, 35, -5.00")
            .ok_or("expected neg gpu")?;
        assert_eq!(neg.power_draw_w, None);
        assert!(neg
            .note
            .as_deref()
            .is_some_and(|n| n.contains("-5.00 W") && n.contains("out-of-range")));

        let high = parse_nvidia_smi_csv("Test GPU, 570.00, P0, 80, 4000, 8192, 70, 1500.00")
            .ok_or("expected high gpu")?;
        assert_eq!(high.power_draw_w, None);
        assert!(high
            .note
            .as_deref()
            .is_some_and(|n| n.contains("1500.00 W") && n.contains("out-of-range")));

        let bad = parse_nvidia_smi_csv("Test GPU, 570.00, P0, 10, 100, 4096, 40, ERR")
            .ok_or("expected bad gpu")?;
        assert_eq!(bad.power_draw_w, None);
        assert!(bad
            .note
            .as_deref()
            .is_some_and(|n| n.contains("malformed") && n.contains("ERR")));
        Ok(())
    }

    #[test]
    fn preserves_normal_laptop_idle_and_loaded_desktop_power() -> Result<(), &'static str> {
        let idle = parse_nvidia_smi_csv(
            "NVIDIA GeForce RTX 4060 Laptop GPU, 620.85.02, P8, 0, 11, 8188, 41.28, 1.79",
        )
        .ok_or("expected idle gpu")?;
        assert_eq!(idle.power_draw_w, Some(1.79));
        assert_eq!(idle.note, None);

        let loaded =
            parse_nvidia_smi_csv("Desktop GPU, 575.00, P0, 98, 16000, 24576, 78.0, 500.00")
                .ok_or("expected loaded gpu")?;
        assert_eq!(loaded.power_draw_w, Some(500.0));
        assert_eq!(loaded.note, None);

        // Without state context (util/temp missing), do not falsely discard high wattage.
        let unknown_state =
            parse_nvidia_smi_csv("Unknown GPU, 575.00, P0, [N/A], 100, 24576, [N/A], 590.01")
                .ok_or("expected unknown_state gpu")?;
        assert_eq!(unknown_state.power_draw_w, Some(590.01));
        assert_eq!(unknown_state.note, None);
        Ok(())
    }
}
