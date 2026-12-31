//! Safe, injectable Linux hardware discovery backend for OmenDeck Linux.

pub mod battery;
pub mod cpu_mem;
pub mod gpu;
pub mod hp_wmi;
pub mod hwmon;
pub mod identity;
pub mod platform;
pub mod runner;
pub mod snapshot;
pub mod sysfs;

pub use runner::{CommandOutput, CommandRunner, NoopCommandRunner, SystemCommandRunner};
pub use snapshot::{collect_snapshot, HardwareSnapshot, SnapshotCollector};
pub use sysfs::{FsRoot, SafeSysfs};
