use clap::{Parser, Subcommand};
use omendeck_diagnostics::DiagnosticReport;
use omendeck_hardware::{FsRoot, NoopCommandRunner, SnapshotCollector, SystemCommandRunner};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "omendeck-linux",
    version,
    about = "Read-only-first hardware diagnostics and monitoring for HP OMEN laptops on Linux"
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
    /// Show concise host, board, profile, and hardware status summary.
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
    /// Inspect or request a platform profile change (writes disabled in v0.1).
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileAction {
    /// Show current platform profile and advertised choices.
    Get {
        #[arg(long)]
        sysfs_root: Option<PathBuf>,
    },
    /// Request a platform profile change (refused cleanly in v0.1).
    Set { value: String },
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
                eprintln!(
                    "Refused to write platform profile '{value}': live writes are disabled by safety policy in v0.1 until explicit per-board physical validation is complete. See docs/SAFETY_MODEL.md."
                );
                ExitCode::FAILURE
            }
        },
    }
}
