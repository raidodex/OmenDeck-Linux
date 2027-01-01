//! Narrow allowlist privileged helper engine for HP OMEN `8C78` controls.
//!
//! Strictly enforced boundaries:
//! - Only two typed operations exist: `SetPlatformProfile` (`low-power` | `balanced` | `performance`)
//!   and `SetFanMode` (`Auto` -> `"2"` | `FullSpeed` -> `"0"`).
//! - Manual PWM mode (`pwm1_enable = 1`), `pwm1`, arbitrary RPM setpoints, raw EC offsets,
//!   `/dev/ohman-wmi`, arbitrary file paths, and shell commands do not exist in this engine.
//! - Re-validates DMI HP `8C78` identity, dynamic sysfs paths, `O_NOFOLLOW`, controller conflicts,
//!   concurrent state changes, and post-write readback on every request.

use omendeck_core::{
    is_confirmed_8c78_identity, ControllerConflictStatus, FanMode, FanReading, HelperErrorKind,
    HelperRequest, HelperResponse, OmenDeckError, PlatformProfileOption, MAX_REQUEST_BYTES,
};
use omendeck_hardware::identity::read_system_identity;
use omendeck_hardware::platform::parse_choices;
use omendeck_hardware::{
    detect_controller_conflicts, CommandRunner, FsRoot, SafeSysfs, SystemCommandRunner,
};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Validates and applies a typed JSON request under `root` using an absolute `/usr/bin/systemctl` runner.
pub fn handle_request_json(raw_json: &[u8], root: &FsRoot, allow_writes: bool) -> HelperResponse {
    let runner = PrivilegedSystemctlRunner;
    handle_request_json_with_runner(raw_json, root, &runner, allow_writes)
}

/// Fixed-path runner inside the privileged helper so `$PATH` cannot spoof `systemctl`.
#[derive(Debug, Clone, Copy)]
struct PrivilegedSystemctlRunner;

impl CommandRunner for PrivilegedSystemctlRunner {
    fn run(
        &self,
        program: &str,
        args: &[&str],
    ) -> Result<omendeck_hardware::CommandOutput, OmenDeckError> {
        if program != "systemctl" {
            return Err(OmenDeckError::UnsafePath(format!(
                "privileged helper refuses to execute '{program}'"
            )));
        }
        let abs = if Path::new("/usr/bin/systemctl").is_file() {
            "/usr/bin/systemctl"
        } else if Path::new("/bin/systemctl").is_file() {
            "/bin/systemctl"
        } else {
            return Err(OmenDeckError::Unavailable("systemctl".to_string()));
        };
        SystemCommandRunner::new().run(abs, args)
    }
}

/// Fully injectable entry point for deterministic offline testing.
pub fn handle_request_json_with_runner(
    raw_json: &[u8],
    root: &FsRoot,
    runner: &dyn CommandRunner,
    allow_writes: bool,
) -> HelperResponse {
    if raw_json.len() > MAX_REQUEST_BYTES {
        return err_resp(
            "unknown",
            HelperErrorKind::InvalidRequest,
            None,
            None,
            None,
            format!("helper request exceeds {MAX_REQUEST_BYTES} bytes"),
        );
    }
    let req: HelperRequest = match serde_json::from_slice(raw_json) {
        Ok(r) => r,
        Err(e) => {
            return err_resp(
                "unknown",
                HelperErrorKind::InvalidRequest,
                None,
                None,
                None,
                format!("malformed or disallowed request: {e}"),
            );
        }
    };
    handle_request_with_runner(&req, root, runner, allow_writes)
}

pub fn handle_request_with_runner(
    req: &HelperRequest,
    root: &FsRoot,
    runner: &dyn CommandRunner,
    allow_writes: bool,
) -> HelperResponse {
    let sysfs = SafeSysfs::new(root.clone());
    let identity = read_system_identity(&sysfs);
    let action = match req {
        HelperRequest::SetPlatformProfile { .. } => "set_platform_profile",
        HelperRequest::SetFanMode { .. } => "set_fan_mode",
    };

    if !is_confirmed_8c78_identity(
        identity.sys_vendor.as_deref(),
        identity.board_name.as_deref(),
    ) {
        let board = identity.board_name.as_deref().unwrap_or("unknown");
        let vendor = identity.sys_vendor.as_deref().unwrap_or("unknown");
        return log_and_return(err_resp(
            action,
            HelperErrorKind::UnsupportedBoard,
            None,
            None,
            None,
            format!(
                "refused: board '{vendor} / {board}' is not in the confirmed HP OMEN 8C78 allowlist"
            ),
        ));
    }

    let resp = match req {
        HelperRequest::SetPlatformProfile {
            provider,
            value,
            expected_current,
        } => handle_set_platform_profile(
            &sysfs,
            provider.as_deref(),
            *value,
            expected_current.as_deref(),
            allow_writes,
        ),
        HelperRequest::SetFanMode {
            hwmon_device,
            mode,
            expected_raw,
            acknowledge_uncertain_controller,
        } => handle_set_fan_mode(
            &sysfs,
            runner,
            hwmon_device.as_deref(),
            *mode,
            expected_raw.as_deref(),
            *acknowledge_uncertain_controller,
            allow_writes,
        ),
    };
    log_and_return(resp)
}

fn handle_set_platform_profile(
    sysfs: &SafeSysfs,
    requested_provider: Option<&str>,
    option: PlatformProfileOption,
    expected_current: Option<&str>,
    allow_writes: bool,
) -> HelperResponse {
    let action = "set_platform_profile";
    let value = option.as_kernel_str();
    let (profile_rel, choices_rel) = match resolve_profile_provider(sysfs, requested_provider) {
        Ok(pair) => pair,
        Err(e) => return map_err(action, None, None, e),
    };
    let provider_display = format!("/{profile_rel}");

    let choices_raw = match sysfs.read_trimmed(&choices_rel) {
        Ok(c) => c,
        Err(e) => return map_err(action, Some(provider_display), None, e),
    };
    let choices = parse_choices(choices_raw);
    if !choices.iter().any(|c| c == value) {
        return err_resp(
            action,
            HelperErrorKind::InvalidRequest,
            Some(provider_display),
            None,
            None,
            format!(
                "profile '{value}' is not advertised in choices [{}]",
                choices.join(", ")
            ),
        );
    }

    let previous = match sysfs.read_trimmed(&profile_rel) {
        Ok(p) => p,
        Err(e) => return map_err(action, Some(provider_display), None, e),
    };

    if let Some(expected) = expected_current {
        if previous != expected.trim() {
            return err_resp(
                action,
                HelperErrorKind::ConcurrentChange,
                Some(provider_display),
                Some(previous.clone()),
                Some(previous.clone()),
                format!(
                    "platform profile changed concurrently (expected '{}', observed '{previous}'); refresh and retry",
                    expected.trim()
                ),
            );
        }
    }

    let target_path = match sysfs.resolve_safe(&profile_rel) {
        Ok(p) => p,
        Err(e) => return map_err(action, Some(provider_display), Some(previous), e),
    };

    if !allow_writes {
        return err_resp(
            action,
            HelperErrorKind::DisabledBySafety,
            Some(provider_display),
            Some(previous.clone()),
            Some(previous),
            format!("validated '{value}' for '/{profile_rel}', but writes are disabled"),
        );
    }

    if let Err(e) = write_no_follow(&target_path, value, &profile_rel) {
        let current_after = sysfs.read_trimmed(&profile_rel).ok();
        return map_err_with_readback(
            action,
            Some(provider_display),
            Some(previous),
            current_after,
            e,
        );
    }

    let readback = match sysfs.read_trimmed(&profile_rel) {
        Ok(v) => v,
        Err(e) => return post_write_readback_error(action, provider_display, previous, value, e),
    };
    let ok = readback == value;
    HelperResponse {
        ok,
        action: action.to_string(),
        error_kind: if ok {
            None
        } else {
            Some(HelperErrorKind::ReadbackMismatch)
        },
        provider: Some(provider_display),
        previous_value: Some(previous),
        readback: Some(readback.clone()),
        message: if ok {
            format!(
                "Platform profile set to {} ({value}) and verified via readback.",
                option.display_label()
            )
        } else {
            format!("Write completed, but readback reported '{readback}' instead of '{value}'.")
        },
    }
}

fn handle_set_fan_mode(
    sysfs: &SafeSysfs,
    runner: &dyn CommandRunner,
    requested_hwmon: Option<&str>,
    mode: FanMode,
    expected_raw: Option<&str>,
    acknowledge_uncertain_controller: bool,
    allow_writes: bool,
) -> HelperResponse {
    let action = "set_fan_mode";
    let hwmon_dir = match resolve_hp_hwmon_dir(sysfs, requested_hwmon) {
        Ok(d) => d,
        Err(e) => return map_err(action, None, None, e),
    };
    let pwm_rel = format!("sys/class/hwmon/{hwmon_dir}/pwm1_enable");
    let provider_display = format!("/{pwm_rel}");

    // Require BOTH fan1_input and fan2_input to exist and report plausible positive RPM.
    if let Err(e) = verify_positive_fan(sysfs, &hwmon_dir, "fan1_input") {
        return map_err(action, Some(provider_display), None, e);
    }
    if let Err(e) = verify_positive_fan(sysfs, &hwmon_dir, "fan2_input") {
        return map_err(action, Some(provider_display), None, e);
    }

    // Re-check controller conflicts strictly inside the privileged helper.
    let audit = detect_controller_conflicts(sysfs, runner);
    match audit.fan_status() {
        ControllerConflictStatus::ActiveFanConflict => {
            let names: Vec<&str> = audit
                .active_fan_controllers()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            return err_resp(
                action,
                HelperErrorKind::ControllerConflict,
                Some(provider_display),
                None,
                None,
                format!(
                    "fan write blocked: active conflicting fan controller detected ({}). Only one fan controller should actively manage this laptop at a time.",
                    names.join(", ")
                ),
            );
        }
        ControllerConflictStatus::UncertainPresence if !acknowledge_uncertain_controller => {
            let names: Vec<&str> = audit
                .uncertain_fan_controllers()
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            return err_resp(
                action,
                HelperErrorKind::AcknowledgementRequired,
                Some(provider_display),
                None,
                None,
                format!(
                    "potential external fan controller detected ({}); explicit user acknowledgement is required before changing fan mode",
                    names.join(", ")
                ),
            );
        }
        ControllerConflictStatus::Clear | ControllerConflictStatus::UncertainPresence => {}
    }

    let previous = match sysfs.read_trimmed(&pwm_rel) {
        Ok(v) => v,
        Err(e) => return map_err(action, Some(provider_display), None, e),
    };

    if let Some(expected) = expected_raw {
        if previous != expected.trim() {
            return err_resp(
                action,
                HelperErrorKind::ConcurrentChange,
                Some(provider_display),
                Some(previous.clone()),
                Some(previous.clone()),
                format!(
                    "pwm1_enable changed concurrently (expected '{}', observed '{previous}'); refresh and retry",
                    expected.trim()
                ),
            );
        }
    }

    // Refuse entering Full Speed from an unrecognized/manual initial pwm1_enable mode,
    // while still permitting Return to Auto (2) from any readable state for fail-safe recovery.
    if mode == FanMode::FullSpeed && FanMode::from_pwm1_enable_raw(&previous).is_none() {
        return err_resp(
            action,
            HelperErrorKind::InvalidRequest,
            Some(provider_display),
            Some(previous.clone()),
            Some(previous.clone()),
            format!(
                "refused Full Speed from unexpected initial pwm1_enable='{previous}' (expected '2' Auto or '0' Full Speed); return to Auto (2) first"
            ),
        );
    }

    let target_path = match sysfs.resolve_safe(&pwm_rel) {
        Ok(p) => p,
        Err(e) => return map_err(action, Some(provider_display), Some(previous), e),
    };
    let target_value = mode.pwm1_enable_value();

    if !allow_writes {
        return err_resp(
            action,
            HelperErrorKind::DisabledBySafety,
            Some(provider_display),
            Some(previous.clone()),
            Some(previous),
            format!("validated fan mode '{mode}' ({target_value}) for '/{pwm_rel}', but writes are disabled"),
        );
    }

    if let Err(e) = write_no_follow(&target_path, target_value, &pwm_rel) {
        let current_after = sysfs.read_trimmed(&pwm_rel).ok();
        return map_err_with_readback(
            action,
            Some(provider_display),
            Some(previous),
            current_after,
            e,
        );
    }

    let readback = match sysfs.read_trimmed(&pwm_rel) {
        Ok(v) => v,
        Err(e) => {
            return post_write_readback_error(action, provider_display, previous, target_value, e)
        }
    };
    let ok = readback == target_value;
    HelperResponse {
        ok,
        action: action.to_string(),
        error_kind: if ok {
            None
        } else {
            Some(HelperErrorKind::ReadbackMismatch)
        },
        provider: Some(provider_display),
        previous_value: Some(previous),
        readback: Some(readback.clone()),
        message: if ok {
            format!(
                "Fan mode set to {} (pwm1_enable={target_value}) and verified via readback.",
                mode.display_label()
            )
        } else {
            format!(
                "Write completed, but pwm1_enable readback reported '{readback}' instead of '{target_value}'."
            )
        },
    }
}

fn verify_positive_fan(
    sysfs: &SafeSysfs,
    hwmon_dir: &str,
    attr: &str,
) -> Result<u32, OmenDeckError> {
    let rel = format!("sys/class/hwmon/{hwmon_dir}/{attr}");
    let raw = sysfs.read_trimmed(&rel)?;
    let (reading, anomaly) = FanReading::from_raw_checked(&raw, true, false);
    match reading {
        FanReading::Rpm(rpm) => Ok(rpm),
        _ => Err(OmenDeckError::InvalidRequest(format!(
            "/{rel} did not return a plausible positive RPM (raw='{raw}'{})",
            anomaly.map(|a| format!(", {a}")).unwrap_or_default()
        ))),
    }
}

fn resolve_profile_provider(
    sysfs: &SafeSysfs,
    requested: Option<&str>,
) -> Result<(String, String), OmenDeckError> {
    if let Some(rel) = requested {
        let trimmed = rel.trim_start_matches('/').trim_end_matches('/');
        if trimmed.contains("..") || trimmed.contains('\0') {
            return Err(OmenDeckError::UnsafePath(rel.to_string()));
        }
        if is_valid_class_provider_dir(trimmed) {
            // Fail closed: require `name` to exist and identify `hp-wmi`.
            let name = sysfs
                .read_trimmed(&format!("{trimmed}/name"))
                .map_err(|e| {
                    OmenDeckError::InvalidRequest(format!(
                        "cannot verify provider identity for '{trimmed}/name': {e}"
                    ))
                })?;
            if !name.eq_ignore_ascii_case("hp-wmi") {
                return Err(OmenDeckError::InvalidRequest(format!(
                    "platform-profile provider '{trimmed}' has name '{name}', expected 'hp-wmi'"
                )));
            }
            return Ok((format!("{trimmed}/profile"), format!("{trimmed}/choices")));
        }
        if trimmed == "sys/firmware/acpi/platform_profile" || trimmed == "sys/firmware/acpi" {
            let has_class_devices = sysfs
                .read_dir_names("sys/class/platform-profile")
                .map(|entries| entries.iter().any(|e| e.starts_with("platform-profile-")))
                .unwrap_or(false);
            if has_class_devices {
                return Err(OmenDeckError::InvalidRequest(
                    "legacy ACPI platform_profile fallback rejected while /sys/class/platform-profile devices exist"
                        .to_string(),
                ));
            }
            return Ok((
                "sys/firmware/acpi/platform_profile".to_string(),
                "sys/firmware/acpi/platform_profile_choices".to_string(),
            ));
        }
        return Err(OmenDeckError::UnsafePath(format!(
            "provider path not in allowlist: {rel}"
        )));
    }

    let mut has_class_devices = false;
    if let Ok(entries) = sysfs.read_dir_names("sys/class/platform-profile") {
        for entry in entries {
            if !entry.starts_with("platform-profile-") {
                continue;
            }
            has_class_devices = true;
            let base = format!("sys/class/platform-profile/{entry}");
            if let Ok(name) = sysfs.read_trimmed(&format!("{base}/name")) {
                if name.eq_ignore_ascii_case("hp-wmi") {
                    return Ok((format!("{base}/profile"), format!("{base}/choices")));
                }
            }
        }
    }

    if !has_class_devices
        && sysfs
            .exists_no_follow("sys/firmware/acpi/platform_profile")
            .unwrap_or(false)
    {
        return Ok((
            "sys/firmware/acpi/platform_profile".to_string(),
            "sys/firmware/acpi/platform_profile_choices".to_string(),
        ));
    }
    Err(OmenDeckError::Unavailable(
        "no allowlisted hp-wmi platform-profile provider found".to_string(),
    ))
}

fn resolve_hp_hwmon_dir(
    sysfs: &SafeSysfs,
    requested: Option<&str>,
) -> Result<String, OmenDeckError> {
    if let Some(dir) = requested {
        let clean = dir.trim_matches('/');
        if !is_valid_hwmon_dir_name(clean) {
            return Err(OmenDeckError::UnsafePath(format!(
                "hwmon device name not in allowlist: {dir}"
            )));
        }
        let name = sysfs.read_trimmed(&format!("sys/class/hwmon/{clean}/name"))?;
        if !name.eq_ignore_ascii_case("hp") {
            return Err(OmenDeckError::InvalidRequest(format!(
                "hwmon device '{clean}' has name '{name}', expected 'hp'"
            )));
        }
        return Ok(clean.to_string());
    }

    let entries = sysfs.read_dir_names("sys/class/hwmon")?;
    for dir in entries {
        if !is_valid_hwmon_dir_name(&dir) {
            continue;
        }
        if let Ok(name) = sysfs.read_trimmed(&format!("sys/class/hwmon/{dir}/name")) {
            if name.eq_ignore_ascii_case("hp") {
                return Ok(dir);
            }
        }
    }
    Err(OmenDeckError::Unavailable(
        "no hwmon device named 'hp' found".to_string(),
    ))
}

fn is_valid_class_provider_dir(trimmed: &str) -> bool {
    let Some(suffix) = trimmed.strip_prefix("sys/class/platform-profile/platform-profile-") else {
        return false;
    };
    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_hwmon_dir_name(name: &str) -> bool {
    let Some(suffix) = name.strip_prefix("hwmon") else {
        return false;
    };
    !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
}

fn write_no_follow(path: &Path, value: &str, rel: &str) -> Result<(), OmenDeckError> {
    let mut opts = OpenOptions::new();
    // Truncate matches standard sysfs shell redirection (`>`) and prevents trailing bytes on regular mock files.
    opts.write(true).truncate(true);

    #[cfg(all(
        unix,
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "x86",
            target_arch = "arm",
            target_arch = "riscv64"
        )
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        const O_NOFOLLOW: i32 = 0o400_000;
        opts.custom_flags(O_NOFOLLOW);
    }

    let mut file = opts.open(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            OmenDeckError::PermissionDenied(rel.to_string())
        } else {
            OmenDeckError::Io(e)
        }
    })?;
    file.write_all(value.as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Builds a clear error when sysfs write completed but post-write readback could not confirm state.
pub fn post_write_readback_error(
    action: &str,
    provider: String,
    previous: String,
    requested: &str,
    err: OmenDeckError,
) -> HelperResponse {
    err_resp(
        action,
        HelperErrorKind::ReadbackMismatch,
        Some(provider),
        Some(previous),
        None,
        format!(
            "Write of '{requested}' completed, but post-write readback failed ({err}); actual hardware state is unverified — check sysfs before retrying."
        ),
    )
}

fn map_err(
    action: &str,
    provider: Option<String>,
    previous: Option<String>,
    err: OmenDeckError,
) -> HelperResponse {
    map_err_with_readback(action, provider, previous, None, err)
}

fn map_err_with_readback(
    action: &str,
    provider: Option<String>,
    previous: Option<String>,
    readback: Option<String>,
    err: OmenDeckError,
) -> HelperResponse {
    let kind = match &err {
        OmenDeckError::UnsafePath(_) => HelperErrorKind::UnsafePath,
        OmenDeckError::PermissionDenied(_) => HelperErrorKind::PermissionDenied,
        OmenDeckError::Unavailable(_) => HelperErrorKind::Unavailable,
        OmenDeckError::SizeLimitExceeded(_)
        | OmenDeckError::Parse { .. }
        | OmenDeckError::InvalidRequest(_) => HelperErrorKind::InvalidRequest,
        OmenDeckError::DisabledBySafety(_) => HelperErrorKind::DisabledBySafety,
        OmenDeckError::UnsupportedBoard(_) => HelperErrorKind::UnsupportedBoard,
        OmenDeckError::ControllerConflict(_) => HelperErrorKind::ControllerConflict,
        OmenDeckError::AcknowledgementRequired(_) => HelperErrorKind::AcknowledgementRequired,
        OmenDeckError::ConcurrentChange(_) => HelperErrorKind::ConcurrentChange,
        OmenDeckError::Io(_) => HelperErrorKind::Io,
    };
    err_resp(action, kind, provider, previous, readback, err.to_string())
}

fn err_resp(
    action: &str,
    kind: HelperErrorKind,
    provider: Option<String>,
    previous_value: Option<String>,
    readback: Option<String>,
    message: String,
) -> HelperResponse {
    HelperResponse {
        ok: false,
        action: action.to_string(),
        error_kind: Some(kind),
        provider,
        previous_value,
        readback,
        message,
    }
}

/// Logs non-PII structured audit output (no username, serial, UUID, or hostname).
fn log_and_return(resp: HelperResponse) -> HelperResponse {
    eprintln!(
        "omendeck-privileged-helper: action={} ok={} target={} prev={} readback={} err={:?}",
        resp.action,
        resp.ok,
        resp.provider.as_deref().unwrap_or("-"),
        resp.previous_value.as_deref().unwrap_or("-"),
        resp.readback.as_deref().unwrap_or("-"),
        resp.error_kind
    );
    resp
}

/// Ensures callers cannot pass arbitrary host paths outside `FsRoot::host()`.
pub fn default_host_root() -> FsRoot {
    FsRoot::from_path(PathBuf::from("/"))
}
