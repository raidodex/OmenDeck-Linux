//! Background polling thread keeping all sysfs and `nvidia-smi` reads off the GTK main thread.

use omendeck_hardware::{FsRoot, HardwareSnapshot, SnapshotCollector, SystemCommandRunner};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug)]
pub struct TelemetryWorker {
    pub receiver: mpsc::Receiver<HardwareSnapshot>,
    stop_flag: Arc<AtomicBool>,
    interval_ms: Arc<AtomicU64>,
    handle: Option<JoinHandle<()>>,
}

impl TelemetryWorker {
    pub fn spawn(poll_interval: Duration) -> Self {
        let (tx, rx) = mpsc::channel();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop_flag);
        let initial_ms = (poll_interval.as_millis() as u64).clamp(500, 30_000);
        let interval_ms = Arc::new(AtomicU64::new(initial_ms));
        let interval_ref = Arc::clone(&interval_ms);

        let handle = thread::Builder::new()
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
                        thread::sleep(Duration::from_millis(step_ms));
                        waited_ms = waited_ms.saturating_add(step_ms);
                    }
                }
            })
            .ok();

        Self {
            receiver: rx,
            stop_flag,
            interval_ms,
            handle,
        }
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
    }
}

impl Drop for TelemetryWorker {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}
