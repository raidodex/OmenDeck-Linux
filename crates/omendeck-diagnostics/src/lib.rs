//! Diagnostic report generation (`omendeck-linux doctor [--json] [--redact]`).

use omendeck_core::{redact_text, redact_value, CapabilityRegistry, CapabilityStatus};
use omendeck_hardware::HardwareSnapshot;
use serde::{Deserialize, Serialize};

/// Serializable diagnostic bundle suitable for bug reports and automated fixture checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub tool: String,
    pub version: String,
    pub redacted: bool,
    pub snapshot: HardwareSnapshot,
}

impl DiagnosticReport {
    pub fn from_snapshot(mut snapshot: HardwareSnapshot, redact: bool) -> Self {
        if redact {
            snapshot.identity.product_serial =
                redact_value(snapshot.identity.product_serial.as_deref(), true);
            snapshot.identity.product_uuid =
                redact_value(snapshot.identity.product_uuid.as_deref(), true);
            snapshot.notes = snapshot
                .notes
                .into_iter()
                .map(|n| redact_text(&n))
                .collect();
        }
        Self {
            tool: "omendeck-linux".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            redacted: redact,
            snapshot,
        }
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn format_plain(&self) -> String {
        let s = &self.snapshot;
        let mut out = String::new();
        out.push_str(&format!(
            "OmenDeck Linux {} — Diagnostic Report (redacted: {})\n",
            self.version, self.redacted
        ));
        out.push_str("======================================================\n");
        out.push_str(&format!(
            "OS:       {}\nKernel:   {}\nProduct:  {}\nBoard:    {}\nClass:    {}\n",
            opt(&s.identity.os_pretty_name),
            opt(&s.identity.kernel_release),
            opt(&s.identity.product_name),
            opt(&s.identity.board_name),
            s.board_classification.label(),
        ));
        if let Some(serial) = &s.identity.product_serial {
            out.push_str(&format!("Serial:   {serial}\n"));
        }
        out.push_str(&format!(
            "hp_wmi:   {}\nohman:    {}\n",
            if s.hp_wmi_loaded {
                "loaded"
            } else {
                "not detected"
            },
            if s.ohman_wmi_device_present {
                "/dev/ohman-wmi present (never opened)"
            } else {
                "not detected"
            }
        ));

        if let Some(prof) = s.platform_profiles.first() {
            out.push_str(&format!(
                "Profile:  {} [choices: {}] ({}{})\n",
                opt(&prof.current),
                if prof.choices.is_empty() {
                    "none".to_string()
                } else {
                    prof.choices.join(", ")
                },
                prof.interface_kind,
                if prof.deprecated_interface {
                    ", deprecated fallback"
                } else {
                    ""
                }
            ));
        }

        if let Some(gpu) = &s.gpu {
            let pwr = gpu
                .power_draw_w
                .map(|w| format!("{w:.1} W"))
                .unwrap_or_else(|| "Unavailable".to_string());
            out.push_str(&format!(
                "GPU:      {} | driver {} | pstate {} | power {}\n",
                opt(&gpu.name),
                opt(&gpu.driver_version),
                opt(&gpu.pstate),
                pwr,
            ));
            if let Some(note) = &gpu.note {
                out.push_str(&format!("GPU note: {note}\n"));
            }
        }

        if let Some(usage) = s.cpu.usage_percent {
            out.push_str(&format!("CPU use:  {usage:.1}%\n"));
        } else {
            out.push_str("CPU use:  pending second /proc/stat sample\n");
        }
        if let Some(temp) = s.cpu.package_temp_c {
            out.push_str(&format!("CPU pkg:  {temp:.1} C\n"));
        }

        for b in &s.batteries {
            let health = b
                .health_percent
                .map(|v| format!("{v:.1}% (est.)"))
                .unwrap_or_else(|| "unavailable".to_string());
            let cycles = b.cycles_display();
            out.push_str(&format!(
                "Battery:  {} {} | est. health {} | cycles {}\n",
                b.name,
                b.capacity_percent
                    .map(|v| format!("{v}%"))
                    .unwrap_or_else(|| "unavailable".to_string()),
                health,
                cycles,
            ));
            if let Some(note) = &b.cycle_count_note {
                out.push_str(&format!("Battery note ({}): {note}\n", b.name));
            }
        }

        if !s.controller_audit.controllers.is_empty() {
            out.push_str(&format!(
                "\nExternal controllers (fan status: {:?}):\n",
                s.controller_audit.fan_status()
            ));
            for c in &s.controller_audit.controllers {
                out.push_str(&format!(
                    "  - {} ({:?}, {:?}) via {}: {}\n",
                    c.name, c.kind, c.state, c.source, c.detail
                ));
            }
        }

        out.push_str("\nCapabilities:\n");
        format_capabilities(&s.capabilities, &mut out);

        if !s.notes.is_empty() {
            out.push_str("\nNotes:\n");
            for note in &s.notes {
                out.push_str(&format!("  - {note}\n"));
            }
        }
        out
    }
}

fn format_capabilities(caps: &CapabilityRegistry, out: &mut String) {
    for entry in caps.iter() {
        let marker = match entry.status {
            CapabilityStatus::SupportedVerified => "[OK]",
            CapabilityStatus::ObservedUnresolved => "[??]",
            CapabilityStatus::DisabledBySafety => "[NO]",
            CapabilityStatus::PartiallyReported => "[~ ]",
            CapabilityStatus::ReadOnly => "[RO]",
            _ => "[--]",
        };
        out.push_str(&format!(
            "  {marker} {:<32} {:<22} {}\n",
            entry.id.display_name(),
            entry.status.label(),
            entry.reason
        ));
    }
}

fn opt(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("unavailable")
}
