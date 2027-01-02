//! Core domain types and safety invariants for OmenDeck Linux.

pub mod board;
pub mod capability;
pub mod control;
pub mod error;
pub mod redact;
pub mod ring_buffer;
pub mod settings;
pub mod telemetry;

pub use board::{BoardClassification, SystemIdentity};
pub use capability::{CapabilityEntry, CapabilityId, CapabilityRegistry, CapabilityStatus};
pub use control::{
    is_confirmed_8c78_identity, ControllerAudit, ControllerConflictStatus, ControllerKind,
    ControllerState, DetectedController, FanMode, HelperErrorKind, HelperRequest, HelperResponse,
    PlatformProfileOption, FAN_CONTROL_SAFETY_HOLD_REASON, MAX_REQUEST_BYTES,
};
pub use error::OmenDeckError;
pub use redact::{redact_path_usernames, redact_text, redact_value, REDACTED};
pub use ring_buffer::RingBuffer;
pub use settings::Settings;
pub use telemetry::{
    parse_millideg_c, BatteryInfo, CpuInfo, CycleCountStatus, FanReading, GpuInfo, HwmonSensor,
    MemoryInfo, PlatformProfileInfo, SampleQuality, TelemetrySample, MAX_PLAUSIBLE_FAN_RPM,
    MAX_PLAUSIBLE_TEMP_C, MIN_PLAUSIBLE_TEMP_C,
};

/// Maximum bytes allowed when reading a single sysfs or proc attribute file.
pub const MAX_SYSFS_READ_BYTES: u64 = 64 * 1024;
