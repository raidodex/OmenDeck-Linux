use omendeck_privileged_helper::{default_host_root, handle_request_json, MAX_REQUEST_BYTES};
use std::io::{self, Read};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut buf = Vec::new();
    if let Err(err) = io::stdin()
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut buf)
    {
        eprintln!("omendeck-privileged-helper: failed reading stdin: {err}");
        return ExitCode::FAILURE;
    }

    // Live writes remain gated off in v0.1 until physical validation on target hardware.
    let allow_writes = false;
    match handle_request_json(&buf, &default_host_root(), allow_writes) {
        Ok(resp) => {
            if let Ok(text) = serde_json::to_string(&resp) {
                println!("{text}");
            }
            if resp.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            eprintln!("omendeck-privileged-helper: {err}");
            ExitCode::FAILURE
        }
    }
}
