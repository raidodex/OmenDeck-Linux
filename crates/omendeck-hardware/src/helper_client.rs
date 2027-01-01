//! Unprivileged client invoking `/usr/libexec/omendeck-privileged-helper` via `pkexec`.
//!
//! Security boundaries:
//! - Never uses a shell (`sh -c`).
//! - Uses a fixed absolute helper path matching the Polkit policy `exec.path` annotation.
//! - Passes typed JSON strictly over `stdin` (`<= MAX_REQUEST_BYTES`), never via CLI argv.
//! - Enforces a bounded timeout (`60 s` to allow interactive Polkit authentication) and kills
//!   the child process on expiry.
//! - Maps `pkexec` exit codes (`126` dismissed, `127` denied) distinctly without pretending success.

use omendeck_core::{HelperErrorKind, HelperRequest, HelperResponse, MAX_REQUEST_BYTES};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const HELPER_BINARY_PATH: &str = "/usr/libexec/omendeck-privileged-helper";
pub const PKEXEC_BINARY: &str = "/usr/bin/pkexec";
const MAX_RESPONSE_BYTES: u64 = 16 * 1024;
const DEFAULT_HELPER_TIMEOUT: Duration = Duration::from_secs(60);

/// Sends a typed request to the privileged helper through `/usr/bin/pkexec` without blocking forever.
pub fn send_helper_request(req: &HelperRequest) -> HelperResponse {
    let action = match req {
        HelperRequest::SetPlatformProfile { .. } => "set_platform_profile",
        HelperRequest::SetFanMode { .. } => "set_fan_mode",
    };

    if !Path::new(PKEXEC_BINARY).is_file() {
        return err_response(
            action,
            HelperErrorKind::HelperMissing,
            format!(
                "Polkit launcher not installed at {PKEXEC_BINARY}. Install policykit-1 / pkexec."
            ),
        );
    }

    if !Path::new(HELPER_BINARY_PATH).is_file() {
        return err_response(
            action,
            HelperErrorKind::HelperMissing,
            format!("Privileged helper not installed at {HELPER_BINARY_PATH}."),
        );
    }

    let payload = match serde_json::to_vec(req) {
        Ok(bytes) if bytes.len() <= MAX_REQUEST_BYTES => bytes,
        Ok(_) => {
            return err_response(
                action,
                HelperErrorKind::InvalidRequest,
                format!("Serialized request exceeds {MAX_REQUEST_BYTES} bytes."),
            );
        }
        Err(e) => {
            return err_response(
                action,
                HelperErrorKind::InvalidRequest,
                format!("Failed serializing helper request: {e}"),
            );
        }
    };

    run_pkexec_with_timeout(
        PKEXEC_BINARY,
        HELPER_BINARY_PATH,
        &payload,
        action,
        DEFAULT_HELPER_TIMEOUT,
    )
}

/// Lower-level execution helper made public for deterministic offline timeout/exit-code testing.
pub fn run_pkexec_with_timeout(
    pkexec_bin: &str,
    helper_path: &str,
    payload: &[u8],
    action: &str,
    timeout: Duration,
) -> HelperResponse {
    let mut child = match Command::new(pkexec_bin)
        .arg(helper_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return err_response(
                action,
                HelperErrorKind::HelperMissing,
                format!("Polkit launcher '{pkexec_bin}' not found. Install policykit-1 / pkexec."),
            );
        }
        Err(e) => {
            return err_response(
                action,
                HelperErrorKind::Io,
                format!("Failed launching '{pkexec_bin}': {e}"),
            );
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload);
        let _ = stdin.flush();
    }

    // Drain stdout/stderr concurrently with bounded reads to prevent pipe-buffer deadlocks.
    let stdout_handle = child
        .stdout
        .take()
        .map(|pipe| thread::spawn(move || read_bounded(Some(pipe))));
    let stderr_handle = child
        .stderr
        .take()
        .map(|pipe| thread::spawn(move || read_bounded(Some(pipe))));

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return err_response(
                        action,
                        HelperErrorKind::Timeout,
                        "Timed out waiting for Polkit / privileged helper response.",
                    );
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return err_response(
                    action,
                    HelperErrorKind::Io,
                    format!("Failed waiting for helper process: {e}"),
                );
            }
        }
    };

    let stdout = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    classify_process_result(action, status.code(), &stdout, &stderr)
}

/// Maps process exit code and stdout/stderr into a structured `HelperResponse`.
pub fn classify_process_result(
    action: &str,
    exit_code: Option<i32>,
    stdout: &str,
    stderr: &str,
) -> HelperResponse {
    if let Ok(parsed) = serde_json::from_str::<HelperResponse>(stdout.trim()) {
        return parsed;
    }

    match exit_code {
        Some(126) => err_response(
            action,
            HelperErrorKind::PolkitDismissed,
            "Polkit authentication dialog was dismissed. No hardware setting was changed.",
        ),
        Some(127) => {
            let detail = stderr.trim();
            let msg = if detail.is_empty() {
                "Polkit authorization was denied. No hardware setting was changed.".to_string()
            } else {
                format!("Polkit authorization denied: {detail}")
            };
            err_response(action, HelperErrorKind::PolkitDenied, msg)
        }
        Some(0) => err_response(
            action,
            HelperErrorKind::ReadbackMismatch,
            "Helper exited 0 without returning a verifiable JSON readback response.",
        ),
        _ => {
            let detail = if !stderr.trim().is_empty() {
                stderr.trim()
            } else if !stdout.trim().is_empty() {
                stdout.trim()
            } else {
                "privileged helper exited with an unknown error"
            };
            err_response(
                action,
                HelperErrorKind::Io,
                format!("Helper failed (exit {:?}): {detail}", exit_code),
            )
        }
    }
}

fn read_bounded(pipe: Option<impl Read>) -> String {
    let Some(reader) = pipe else {
        return String::new();
    };
    let mut buf = Vec::new();
    let _ = reader.take(MAX_RESPONSE_BYTES).read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).into_owned()
}

fn err_response(action: &str, kind: HelperErrorKind, message: impl Into<String>) -> HelperResponse {
    HelperResponse {
        ok: false,
        action: action.to_string(),
        error_kind: Some(kind),
        provider: None,
        previous_value: None,
        readback: None,
        message: message.into(),
    }
}
