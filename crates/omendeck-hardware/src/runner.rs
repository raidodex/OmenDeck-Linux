//! Injectable command execution boundary with timeout protection (never uses a shell).

use omendeck_core::OmenDeckError;
use std::fmt::Debug;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_millis(3_000);
const MAX_OUTPUT_BYTES: u64 = 128 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.status_code == Some(0)
    }
}

pub trait CommandRunner: Debug + Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, OmenDeckError>;
}

/// Real OS process runner invoking fixed binaries directly with bounded runtime and output cap.
#[derive(Debug, Clone, Copy)]
pub struct SystemCommandRunner {
    timeout: Duration,
}

impl Default for SystemCommandRunner {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_COMMAND_TIMEOUT,
        }
    }
}

impl SystemCommandRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            timeout: timeout.clamp(Duration::from_millis(100), Duration::from_secs(15)),
        }
    }
}

impl CommandRunner for SystemCommandRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let stdout_handle = child.stdout.take().map(|pipe| {
            thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.take(MAX_OUTPUT_BYTES).read_to_end(&mut buf);
                buf
            })
        });
        let stderr_handle = child.stderr.take().map(|pipe| {
            thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.take(MAX_OUTPUT_BYTES).read_to_end(&mut buf);
                buf
            })
        });

        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait()? {
                Some(st) => break st,
                None if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(OmenDeckError::Unavailable(format!(
                        "command timed out after {} ms: {program}",
                        self.timeout.as_millis()
                    )));
                }
                None => thread::sleep(Duration::from_millis(20)),
            }
        };

        let stdout = stdout_handle
            .and_then(|h| h.join().ok())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let stderr = stderr_handle
            .and_then(|h| h.join().ok())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();

        Ok(CommandOutput {
            status_code: status.code(),
            stdout,
            stderr,
        })
    }
}

/// Runner that reports commands unavailable — useful for `--sysfs-root` offline fixture inspection.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopCommandRunner;

impl CommandRunner for NoopCommandRunner {
    fn run(&self, program: &str, _args: &[&str]) -> Result<CommandOutput, OmenDeckError> {
        Err(OmenDeckError::Unavailable(format!(
            "command runner disabled for offline scan: {program}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonexistent_binary_returns_io_error() {
        let runner = SystemCommandRunner::with_timeout(Duration::from_millis(500));
        assert!(matches!(
            runner.run("omendeck_definitely_missing_binary_xyz", &[]),
            Err(OmenDeckError::Io(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unix_runner_enforces_timeout_and_output_cap() -> Result<(), Box<dyn std::error::Error>> {
        let fast_timeout = SystemCommandRunner::with_timeout(Duration::from_millis(150));
        let start = Instant::now();
        let res = fast_timeout.run("sleep", &["5"]);
        assert!(matches!(res, Err(OmenDeckError::Unavailable(_))));
        assert!(start.elapsed() < Duration::from_secs(2));

        let cap_runner = SystemCommandRunner::with_timeout(Duration::from_secs(2));
        let out = cap_runner.run("head", &["-c", "200000", "/dev/zero"])?;
        assert!(out.stdout.len() as u64 <= MAX_OUTPUT_BYTES);
        Ok(())
    }
}
