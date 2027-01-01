use omendeck_core::{HelperErrorKind, HelperResponse, MAX_REQUEST_BYTES};
use omendeck_privileged_helper::{default_host_root, handle_request_json};
use std::env;
use std::io::{self, Read};
use std::process::ExitCode;

fn emit(resp: &HelperResponse) {
    if let Ok(text) = serde_json::to_string(resp) {
        println!("{text}");
    }
}

fn main() -> ExitCode {
    // Refuse arbitrary CLI arguments (typed JSON is accepted strictly on bounded stdin).
    if env::args_os().len() != 1 {
        let resp = HelperResponse {
            ok: false,
            action: "unknown".to_string(),
            error_kind: Some(HelperErrorKind::InvalidRequest),
            provider: None,
            previous_value: None,
            readback: None,
            message: "omendeck-privileged-helper accepts no command-line arguments".to_string(),
        };
        emit(&resp);
        return ExitCode::FAILURE;
    }

    let mut buf = Vec::new();
    if let Err(err) = io::stdin()
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut buf)
    {
        let resp = HelperResponse {
            ok: false,
            action: "unknown".to_string(),
            error_kind: Some(HelperErrorKind::Io),
            provider: None,
            previous_value: None,
            readback: None,
            message: format!("failed reading stdin: {err}"),
        };
        emit(&resp);
        return ExitCode::FAILURE;
    }

    // Invoked on-demand via pkexec + Polkit (auth_admin_keep); helper enforces 8C78 allowlist,
    // controller-conflict checks, O_NOFOLLOW, value allowlists, and post-write readback.
    let resp = handle_request_json(&buf, &default_host_root(), true);
    emit(&resp);
    if resp.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
