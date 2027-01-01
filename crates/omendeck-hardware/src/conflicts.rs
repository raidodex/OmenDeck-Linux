//! Read-only detection of competing fan controllers and platform-profile managers.
//!
//! Safety boundaries:
//! - Never stops, signals, disables, uninstalls, or modifies any external service.
//! - Never opens `/dev/ohman-wmi` (stat-only presence check via `exists_no_follow`).
//! - Never invokes a shell; uses fixed `systemctl is-active <unit>` arguments only.

use crate::runner::CommandRunner;
use crate::sysfs::SafeSysfs;
use omendeck_core::{ControllerAudit, ControllerKind, ControllerState, DetectedController};
use std::collections::BTreeSet;

struct WatchSpec {
    display_name: &'static str,
    kind: ControllerKind,
    units: &'static [&'static str],
    proc_names: &'static [&'static str],
    unit_files: &'static [&'static str],
}

const WATCH_LIST: &[WatchSpec] = &[
    WatchSpec {
        display_name: "ohman-helper",
        kind: ControllerKind::FanController,
        units: &["ohman-helper.service"],
        proc_names: &["ohman-helper"],
        unit_files: &[
            "etc/systemd/system/ohman-helper.service",
            "usr/lib/systemd/system/ohman-helper.service",
            "lib/systemd/system/ohman-helper.service",
        ],
    },
    WatchSpec {
        display_name: "fancontrol",
        kind: ControllerKind::FanController,
        units: &["fancontrol.service"],
        proc_names: &["fancontrol"],
        unit_files: &[
            "etc/systemd/system/fancontrol.service",
            "usr/lib/systemd/system/fancontrol.service",
            "lib/systemd/system/fancontrol.service",
        ],
    },
    WatchSpec {
        display_name: "nbfc",
        kind: ControllerKind::FanController,
        units: &["nbfc_service.service", "nbfc.service"],
        proc_names: &["nbfc_service", "nbfc"],
        unit_files: &[
            "etc/systemd/system/nbfc_service.service",
            "usr/lib/systemd/system/nbfc_service.service",
            "lib/systemd/system/nbfc_service.service",
            "etc/systemd/system/nbfc.service",
        ],
    },
    WatchSpec {
        display_name: "CoolerControl",
        kind: ControllerKind::FanController,
        units: &["coolercontrold.service"],
        proc_names: &["coolercontrold", "coolercontrol"],
        unit_files: &[
            "etc/systemd/system/coolercontrold.service",
            "usr/lib/systemd/system/coolercontrold.service",
            "lib/systemd/system/coolercontrold.service",
        ],
    },
    WatchSpec {
        display_name: "omen-space-daemon",
        kind: ControllerKind::FanController,
        units: &["omen-space-daemon.service", "omen-space.service"],
        proc_names: &["omen-space-daem", "omen-space-daemon"],
        unit_files: &[
            "etc/systemd/system/omen-space-daemon.service",
            "usr/lib/systemd/system/omen-space-daemon.service",
        ],
    },
    WatchSpec {
        display_name: "victus-hub",
        kind: ControllerKind::FanController,
        units: &["victus-hub.service"],
        proc_names: &["victus-hub"],
        unit_files: &["etc/systemd/system/victus-hub.service"],
    },
    WatchSpec {
        display_name: "omenctl",
        kind: ControllerKind::FanController,
        units: &["omenctl.service"],
        proc_names: &["omenctl"],
        unit_files: &["etc/systemd/system/omenctl.service"],
    },
    WatchSpec {
        display_name: "power-profiles-daemon",
        kind: ControllerKind::ProfileManager,
        units: &["power-profiles-daemon.service"],
        proc_names: &["power-profiles-"],
        unit_files: &[
            "usr/lib/systemd/system/power-profiles-daemon.service",
            "lib/systemd/system/power-profiles-daemon.service",
        ],
    },
    WatchSpec {
        display_name: "tuned",
        kind: ControllerKind::ProfileManager,
        units: &["tuned.service"],
        proc_names: &["tuned"],
        unit_files: &[
            "usr/lib/systemd/system/tuned.service",
            "lib/systemd/system/tuned.service",
        ],
    },
];

/// Runs read-only detection of external fan controllers and profile managers.
pub fn detect_controller_conflicts(
    sysfs: &SafeSysfs,
    runner: &dyn CommandRunner,
) -> ControllerAudit {
    let mut audit = ControllerAudit::default();
    let proc_comms = collect_proc_comms(sysfs);
    let mut ohman_active = false;

    for spec in WATCH_LIST {
        if let Some(comm) = spec
            .proc_names
            .iter()
            .copied()
            .find(|name| proc_comms.contains(*name))
        {
            if spec.display_name == "ohman-helper" {
                ohman_active = true;
            }
            audit.controllers.push(DetectedController {
                name: spec.display_name.to_string(),
                kind: spec.kind,
                state: ControllerState::Active,
                source: format!("/proc/*/comm ({comm})"),
                detail: format!(
                    "Running process '{comm}' detected; only one controller should actively manage the laptop at a time."
                ),
            });
            continue;
        }

        let mut detected_state: Option<(ControllerState, String, String)> = None;
        for &unit in spec.units {
            match query_systemd_unit(runner, unit) {
                UnitCheck::Active(state_text) => {
                    detected_state = Some((
                        ControllerState::Active,
                        format!("systemctl is-active {unit}"),
                        format!("Service '{unit}' reported state '{state_text}'."),
                    ));
                    break;
                }
                UnitCheck::Uncertain(reason) => {
                    if detected_state.is_none() {
                        detected_state = Some((
                            ControllerState::Uncertain,
                            format!("systemctl is-active {unit}"),
                            reason,
                        ));
                    }
                }
                UnitCheck::Inactive => {}
            }
        }

        // If systemctl was unavailable/silent, still surface uncertain presence for fan controllers
        // whose unit file is installed on disk (never for inactive profile managers to avoid noise).
        if detected_state.is_none()
            && spec.kind == ControllerKind::FanController
            && spec
                .unit_files
                .iter()
                .any(|p| sysfs.exists_no_follow(p).unwrap_or(false))
        {
            detected_state = Some((
                ControllerState::Uncertain,
                "systemd unit file (read-only stat)".to_string(),
                format!(
                    "Installed unit for '{}' was found, but active state could not be conclusively confirmed.",
                    spec.display_name
                ),
            ));
        }

        if let Some((state, source, detail)) = detected_state {
            if spec.display_name == "ohman-helper" && state == ControllerState::Active {
                ohman_active = true;
            }
            audit.controllers.push(DetectedController {
                name: spec.display_name.to_string(),
                kind: spec.kind,
                state,
                source,
                detail,
            });
        }
    }

    // Stat-only checks for OHMAN artifacts (NEVER opens /dev/ohman-wmi or /run/ohman socket).
    let ohman_dev = sysfs.exists_no_follow("dev/ohman-wmi").unwrap_or(false);
    let ohman_run = sysfs.exists_no_follow("run/ohman").unwrap_or(false);
    if !ohman_active && (ohman_dev || ohman_run) {
        let mut indicators = Vec::new();
        if ohman_dev {
            indicators.push("/dev/ohman-wmi");
        }
        if ohman_run {
            indicators.push("/run/ohman");
        }
        audit.controllers.push(DetectedController {
            name: "ohman-wmi".to_string(),
            kind: ControllerKind::FanController,
            state: ControllerState::Uncertain,
            source: format!("{} (stat only)", indicators.join(", ")),
            detail: "OHMAN device/runtime indicator is present (never opened or called by OmenDeck Linux). Confirm OHMAN is not actively controlling fans before changing fan mode.".to_string(),
        });
    }

    audit
}

enum UnitCheck {
    Active(String),
    Inactive,
    Uncertain(String),
}

fn query_systemd_unit(runner: &dyn CommandRunner, unit: &str) -> UnitCheck {
    match runner.run("systemctl", &["is-active", unit]) {
        Ok(out) => {
            let state = out.stdout.trim().to_ascii_lowercase();
            match state.as_str() {
                "active" | "activating" | "reloading" => UnitCheck::Active(state),
                "inactive" | "failed" | "deactivating" | "not-found" => UnitCheck::Inactive,
                "" => {
                    if out
                        .stderr
                        .to_ascii_lowercase()
                        .contains("could not be found")
                        || matches!(out.status_code, Some(3) | Some(4))
                    {
                        UnitCheck::Inactive
                    } else if out.status_code == Some(0) {
                        UnitCheck::Active("active".to_string())
                    } else {
                        UnitCheck::Uncertain(format!(
                            "Service '{unit}' check returned empty output (exit {:?}).",
                            out.status_code
                        ))
                    }
                }
                "unknown" => UnitCheck::Uncertain(format!(
                    "Service '{unit}' state could not be conclusively determined ('unknown')."
                )),
                other => UnitCheck::Uncertain(format!(
                    "Service '{unit}' returned unexpected state '{other}'."
                )),
            }
        }
        Err(omendeck_core::OmenDeckError::Unavailable(msg))
            if msg.contains("command runner disabled") =>
        {
            UnitCheck::Inactive
        }
        Err(omendeck_core::OmenDeckError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            UnitCheck::Inactive
        }
        Err(e) => UnitCheck::Uncertain(format!(
            "Failed querying service '{unit}' ({e}); active state is uncertain."
        )),
    }
}

fn collect_proc_comms(sysfs: &SafeSysfs) -> BTreeSet<String> {
    let mut comms = BTreeSet::new();
    let Ok(entries) = sysfs.read_dir_names("proc") else {
        return comms;
    };
    for entry in entries {
        if !entry.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = sysfs.read_trimmed(&format!("proc/{entry}/comm")) {
            let trimmed = comm.trim();
            if !trimmed.is_empty() {
                comms.insert(trimmed.to_string());
            }
        }
    }
    comms
}
