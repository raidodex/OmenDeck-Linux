//! Background polling and privileged-control worker threads.
//!
//! Keeps all sysfs reads, `nvidia-smi` calls, and `pkexec` helper invocations off the GTK main thread.

use omendeck_core::{HelperRequest, HelperResponse};
use omendeck_hardware::helper_client::send_helper_request;
use omendeck_hardware::{FsRoot, HardwareSnapshot, SnapshotCollector, SystemCommandRunner};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug)]
pub struct TelemetryWorker {
    pub receiver: mpsc::Receiver<HardwareSnapshot>,
    pub control_results: mpsc::Receiver<HelperResponse>,
    control_tx: mpsc::Sender<HelperRequest>,
    stop_flag: Arc<AtomicBool>,
    refresh_now: Arc<AtomicBool>,
    interval_ms: Arc<AtomicU64>,
    telemetry_handle: Option<JoinHandle<()>>,
    control_handle: Option<JoinHandle<()>>,
}

impl TelemetryWorker {
    pub fn spawn(poll_interval: Duration) -> Self {
        let (tx, rx) = mpsc::channel();
        let (ctrl_req_tx, ctrl_req_rx) = mpsc::channel::<HelperRequest>();
        let (ctrl_res_tx, ctrl_res_rx) = mpsc::channel::<HelperResponse>();

        let stop_flag = Arc::new(AtomicBool::new(false));
        let refresh_now = Arc::new(AtomicBool::new(false));
        let initial_ms = (poll_interval.as_millis() as u64).clamp(500, 30_000);
        let interval_ms = Arc::new(AtomicU64::new(initial_ms));

        let flag = Arc::clone(&stop_flag);
        let refresh_poll = Arc::clone(&refresh_now);
        let interval_ref = Arc::clone(&interval_ms);
        let telemetry_handle = thread::Builder::new()
            .name("omendeck-telemetry".to_string())
            .spawn(move || {
                let mut collector = SnapshotCollector::new(FsRoot::host());
                let runner = SystemCommandRunner::new();
                while !flag.load(Ordering::Relaxed) {
                    let snapshot = collector.collect(&runner);
                    if tx.send(snapshot).is_err() {
                        break;
                    }
                    let target_ms = interval_ref.load(Ordering::Relaxed).clamp(500, 30_000);
                    let mut waited_ms = 0u64;
                    let step_ms = 100u64;
                    while waited_ms < target_ms && !flag.load(Ordering::Relaxed) {
                        if refresh_poll.swap(false, Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(step_ms));
                        waited_ms = waited_ms.saturating_add(step_ms);
                    }
                }
            })
            .ok();

        let flag_ctrl = Arc::clone(&stop_flag);
        let refresh_ctrl = Arc::clone(&refresh_now);
        let control_handle = thread::Builder::new()
            .name("omendeck-control".to_string())
            .spawn(move || {
                while !flag_ctrl.load(Ordering::Relaxed) {
                    let Ok(req) = ctrl_req_rx.recv() else {
                        break;
                    };
                    if flag_ctrl.load(Ordering::Relaxed) {
                        break;
                    }
                    if !TelemetryWorker::request_allowed(&req) {
                        let resp = HelperResponse {
                            ok: false,
                            action: "set_fan_mode".to_string(),
                            error_kind: Some(omendeck_core::HelperErrorKind::DisabledBySafety),
                            provider: None,
                            previous_value: None,
                            readback: None,
                            message: omendeck_core::FAN_CONTROL_SAFETY_HOLD_REASON.to_string(),
                        };
                        if ctrl_res_tx.send(resp).is_err() {
                            break;
                        }
                        continue;
                    }
                    let resp = send_helper_request(&req);
                    refresh_ctrl.store(true, Ordering::Relaxed);
                    if ctrl_res_tx.send(resp).is_err() {
                        break;
                    }
                }
            })
            .ok();

        Self {
            receiver: rx,
            control_results: ctrl_res_rx,
            control_tx: ctrl_req_tx,
            stop_flag,
            refresh_now,
            interval_ms,
            telemetry_handle,
            control_handle,
        }
    }

    /// Fail-closed allowlist for UI-submitted helper operations (fan writes disabled).
    pub fn request_allowed(req: &HelperRequest) -> bool {
        matches!(req, HelperRequest::SetPlatformProfile { .. })
    }

    /// Queues a typed helper request without blocking the GTK main thread.
    pub fn send_control(&self, req: HelperRequest) -> bool {
        if !Self::request_allowed(&req) {
            return false;
        }
        self.control_tx.send(req).is_ok()
    }

    pub fn set_poll_interval_ms(&self, ms: u64) {
        self.interval_ms
            .store(ms.clamp(500, 30_000), Ordering::Relaxed);
    }

    pub fn poll_interval_ms(&self) -> u64 {
        self.interval_ms.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.refresh_now.store(true, Ordering::Relaxed);
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        self.refresh_now.store(true, Ordering::Relaxed);
        // Drop sender side so any blocked `ctrl_req_rx.recv()` wakes up immediately.
        let (dummy_tx, _dummy_rx) = mpsc::channel();
        self.control_tx = dummy_tx;
        if let Some(handle) = self.telemetry_handle.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.control_handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omendeck_core::{FanMode, PlatformProfileOption};

    #[test]
    fn worker_blocks_all_fan_mode_requests_and_allows_profiles() {
        assert!(!TelemetryWorker::request_allowed(
            &HelperRequest::SetFanMode {
                hwmon_device: Some("hwmon7".to_string()),
                mode: FanMode::FullSpeed,
                expected_raw: Some("2".to_string()),
                acknowledge_uncertain_controller: true,
            }
        ));
        assert!(!TelemetryWorker::request_allowed(
            &HelperRequest::SetFanMode {
                hwmon_device: Some("hwmon7".to_string()),
                mode: FanMode::Auto,
                expected_raw: Some("0".to_string()),
                acknowledge_uncertain_controller: true,
            }
        ));
        assert!(TelemetryWorker::request_allowed(
            &HelperRequest::SetPlatformProfile {
                provider: Some("sys/class/platform-profile/platform-profile-0".to_string()),
                value: PlatformProfileOption::Balanced,
                expected_current: Some("performance".to_string()),
            }
        ));
    }
}
