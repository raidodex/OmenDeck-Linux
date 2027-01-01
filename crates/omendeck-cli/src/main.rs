use clap::{Parser, Subcommand};
use omendeck_core::{FanMode, HelperRequest, PlatformProfileOption};
use omendeck_diagnostics::DiagnosticReport;
use omendeck_hardware::helper_client::send_helper_request;
use omendeck_hardware::{FsRoot, NoopCommandRunner, SnapshotCollector, SystemCommandRunner};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "omendeck-linux",
    version,
    about = "Read-only-first monitoring and gated HP OMEN 8C78 hardware controls for Linux"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Collect a complete read-only hardware diagnostic report.
    Doctor {
        /// Output structured JSON instead of plain text.
        #[arg(long)]
        json: bool,
        /// Redact serial numbers, UUIDs, usernames in /home paths, and MAC addresses (enabled by default).
        #[arg(long, conflicts_with = "unredacted")]
        redact: bool,
        /// Disable default redaction (do NOT share unredacted reports publicly).
        #[arg(long, conflicts_with = "redact")]
        unredacted: bool,
        /// Optional mock sysfs/proc root directory for offline fixture testing.
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Show concise host, board, profile, fan, and conflict status summary.
    Status {
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Print the explicit 10-state capability matrix.
    Capabilities {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Inspect competing fan controllers and platform-profile managers (read-only).
    Conflicts {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Inspect or switch platform profile (writes strictly allowlisted to HP OMEN 8C78 via Polkit).
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Inspect or switch HP OMEN 8C78 fan mode (Auto=2 / Full Speed=0 only via Polkit).
    Fan {
        #[command(subcommand)]
        action: FanAction,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileAction {
    /// Show current platform profile and advertised choices.
    Get {
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Switch platform profile on confirmed HP OMEN 8C78 (eco|low-power|balanced|performance).
    Set { value: String },
}

#[derive(Debug, Subcommand)]
enum FanAction {
    /// Show both fan RPM readings and current raw pwm1_enable state.
    Get {
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Set fan mode on confirmed HP OMEN 8C78 (auto|full-speed). Never sets manual mode (1).
    Set {
        mode: String,
        /// Explicitly acknowledge uncertain external controller presence (active conflicts stay blocked).
        #[arg(long)]
        acknowledge_uncertain_controller: bool,
    },
}

fn collect(sysfs_root: Option<PathBuf>) -> omendeck_hardware::HardwareSnapshot {
    match sysfs_root {
        Some(path) => {
            let mut collector = SnapshotCollector::new(FsRoot::from_path(path));
            collector.collect(&NoopCommandRunner)
        }
        None => {
            let mut collector = SnapshotCollector::new(FsRoot::host());
            let runner = SystemCommandRunner::new();
            collector.collect(&runner)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Doctor {
            json,
            redact: _redact,
            unredacted,
            sysfs_root,
        } => {
            let redact = !unredacted;
            let report = DiagnosticReport::from_snapshot(collect(sysfs_root), redact);
            if json {
                match report.to_json_pretty() {
                    Ok(text) => println!("{text}"),
                    Err(e) => {
                        eprintln!("failed serializing report: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else {
                print!("{}", report.format_plain());
            }
            ExitCode::SUCCESS
        }
        Commands::Status { sysfs_root } => {
            let s = collect(sysfs_root);
            println!(
                "Board: {} ({})",
                s.identity.board_name.as_deref().unwrap_or("unknown"),
                s.board_classification.label()
            );
            println!(
                "hp_wmi: {} | ohman-wmi node: {}",
                if s.hp_wmi_loaded { "loaded" } else { "absent" },
                if s.ohman_wmi_device_present {
                    "present (untouched)"
                } else {
                    "absent"
                }
            );
            if let Some(p) = s.platform_profiles.first() {
                println!(
                    "Profile: {} [{}]",
                    p.current.as_deref().unwrap_or("unknown"),
                    p.choices.join(" ")
                );
            } else {
                println!("Profile: unavailable");
            }
            if let Some(raw) = &s.pwm1_enable_raw {
                println!(
                    "Fan pwm1_enable: {raw} ({})",
                    FanMode::from_pwm1_enable_raw(raw)
                        .map(|m| m.display_label())
                        .unwrap_or("other / unresolved")
                );
            }
            ExitCode::SUCCESS
        }
        Commands::Capabilities { json, sysfs_root } => {
            let s = collect(sysfs_root);
            if json {
                match serde_json::to_string_pretty(&s.capabilities) {
                    Ok(text) => println!("{text}"),
                    Err(e) => {
                        eprintln!("failed serializing capabilities: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else {
                for entry in s.capabilities.iter() {
                    println!(
                        "{:<32} {:<22} {}",
                        entry.id.display_name(),
                        entry.status.label(),
                        entry.reason
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Conflicts { json, sysfs_root } => {
            let s = collect(sysfs_root);
            if json {
                match serde_json::to_string_pretty(&s.controller_audit) {
                    Ok(text) => println!("{text}"),
                    Err(e) => {
                        eprintln!("failed serializing controller audit: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            } else if s.controller_audit.controllers.is_empty() {
                println!("No conflicting fan controllers or profile managers detected.");
            } else {
                println!("Fan conflict state: {:?}", s.controller_audit.fan_status());
                for c in &s.controller_audit.controllers {
                    println!(
                        "  - {} ({:?}, {:?}) via {}: {}",
                        c.name, c.kind, c.state, c.source, c.detail
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Profile { action } => match action {
            ProfileAction::Get { sysfs_root } => {
                let s = collect(sysfs_root);
                if let Some(p) = s.platform_profiles.first() {
                    println!("interface: {}", p.interface_kind);
                    println!("source:    {}", p.source_path);
                    println!(
                        "current:   {}",
                        p.current.as_deref().unwrap_or("unavailable")
                    );
                    println!("choices:   {}", p.choices.join(" "));
                    ExitCode::SUCCESS
                } else {
                    eprintln!("no platform-profile interface detected");
                    ExitCode::FAILURE
                }
            }
            ProfileAction::Set { value } => {
                let Some(option) = PlatformProfileOption::from_user_str(&value) else {
                    eprintln!(
                        "Invalid profile '{value}'. Supported options: eco (low-power), balanced, performance."
                    );
                    return ExitCode::FAILURE;
                };
                let snap = collect(None);
                if !snap.profile_control_eligible {
                    eprintln!("{}", snap.profile_control_reason);
                    return ExitCode::FAILURE;
                }
                let preferred = snap
                    .platform_profiles
                    .iter()
                    .find(|p| {
                        !p.deprecated_interface
                            && p.provider_name
                                .as_deref()
                                .is_some_and(|n| n.eq_ignore_ascii_case("hp-wmi"))
                    })
                    .or_else(|| {
                        snap.platform_profiles
                            .iter()
                            .find(|p| !p.deprecated_interface)
                    })
                    .or_else(|| snap.platform_profiles.first());
                let expected_current = preferred.and_then(|p| p.current.clone());
                let provider = preferred.map(|p| p.source_path.trim_start_matches('/').to_string());
                let resp = send_helper_request(&HelperRequest::SetPlatformProfile {
                    provider,
                    value: option,
                    expected_current,
                });
                println!("{}", resp.message);
                if let Some(rb) = &resp.readback {
                    println!("readback: {rb}");
                }
                if resp.ok {
                    ExitCode::SUCCESS
                } else {
                    eprintln!("Error: {}", resp.message);
                    ExitCode::FAILURE
                }
            }
        },
        Commands::Fan { action } => match action {
            FanAction::Get { sysfs_root } => {
                let s = collect(sysfs_root);
                for sensor in s.hwmon_sensors.iter().filter(|h| h.fan_reading.is_some()) {
                    if let Some(r) = sensor.fan_reading {
                        println!("{}/{}: {r}", sensor.device_name, sensor.attribute);
                    }
                }
                match &s.pwm1_enable_raw {
                    Some(raw) => println!(
                        "pwm1_enable: {raw} ({})",
                        FanMode::from_pwm1_enable_raw(raw)
                            .map(|m| m.display_label())
                            .unwrap_or("other / unresolved")
                    ),
                    None => println!("pwm1_enable: unavailable"),
                }
                println!("fan_control_eligible: {}", s.fan_control_eligible);
                println!("reason: {}", s.fan_control_reason);
                ExitCode::SUCCESS
            }
            FanAction::Set {
                mode,
                acknowledge_uncertain_controller,
            } => {
                let Some(fan_mode) = FanMode::from_user_str(&mode) else {
                    eprintln!(
                        "Invalid fan mode '{mode}'. Supported options: auto (2), full-speed (0). Manual mode (1) is disallowed."
                    );
                    return ExitCode::FAILURE;
                };
                let snap = collect(None);
                if !snap.fan_control_eligible {
                    eprintln!("{}", snap.fan_control_reason);
                    return ExitCode::FAILURE;
                }
                let resp = send_helper_request(&HelperRequest::SetFanMode {
                    hwmon_device: snap.hp_hwmon_dir,
                    mode: fan_mode,
                    expected_raw: snap.pwm1_enable_raw,
                    acknowledge_uncertain_controller,
                });
                if let Some(rb) = &resp.readback {
                    println!("readback: {rb}");
                }
                if resp.ok {
                    println!("{}", resp.message);
                    ExitCode::SUCCESS
                } else {
                    eprintln!("Error: {}", resp.message);
                    ExitCode::FAILURE
                }
            }
        },
    }
}
