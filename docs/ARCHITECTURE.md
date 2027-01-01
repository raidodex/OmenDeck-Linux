# Architecture

OmenDeck Linux is structured as a modular six-crate Rust workspace (`edition = "2021"`, `rust-version = "1.78"`, `#![forbid(unsafe_code)]`) separating pure domain types, injectable Linux hardware discovery, diagnostics formatting, privilege isolation, CLI tooling, and the GTK4 / Libadwaita desktop frontend.

```text
+-------------------------------------------------------------------+
|  omendeck-ui (GTK4 / Libadwaita)       omendeck-cli (clap)        |
|  Unprivileged desktop frontend         doctor / status / caps     |
+---------------------+-------------------------+-------------------+
                      |                         |
                      v                         v
+-----------------------------------+   +---------------------------+
|  omendeck-diagnostics             |   | omendeck-privileged-helper|
|  Report builder, JSON, --redact   |   | Optional Polkit-gated     |
+-----------------+-----------------+   | allowlisted write engine  |
                  |                     +-------------+-------------+
                  v                                   |
+-----------------------------------------------------+-------------+
|  omendeck-hardware                                                |
|  SafeSysfs (FsRoot), dynamic discovery, providers, snapshot       |
|  - DMI / OS / Kernel   - hwmon (dynamic name scan)                |
|  - /proc/stat & meminfo - platform-profile (class -> legacy ACPI) |
|  - power_supply (BAT*)  - hp_wmi & read-only ohman-wmi probe      |
|  - nvidia-smi fallback  - PCI/DRM GPU detection                   |
+---------------------------------+---------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|  omendeck-core                                                    |
|  CapabilityStatus (10 states), TelemetrySample<T>, FanReading,    |
|  BoardClassification, RingBuffer<T>, redaction, errors, settings  |
+-------------------------------------------------------------------+
```

## Workspace Member Split

`Cargo.toml` excludes `crates/omendeck-ui` from `default-members`. This keeps the five headless crates (`omendeck-core`, `omendeck-hardware`, `omendeck-diagnostics`, `omendeck-privileged-helper`, `omendeck-cli`) buildable and testable on minimal CI runners or laptops without GTK4 / Libadwaita C headers.

## Core Design Rules

### 1. Explicit Capability Model
Every subsystem reports one of 10 `CapabilityStatus` values (`SupportedVerified`, `SupportedUnverified`, `ObservedUnresolved`, `PartiallyReported`, `Unsupported`, `Unavailable`, `PermissionDenied`, `ReadOnly`, `DisabledBySafety`, `Error`), accompanied by the backing sysfs/proc/command source and a plain-language reason. The UI and CLI never silently render unavailable metrics as `0`.

### 2. Injectable Filesystem and Command Runner
`omendeck-hardware` never calls `std::fs::read_to_string("/sys/...")` directly inside providers. All reads go through `SafeSysfs` backed by a configurable `FsRoot` (defaulting to `/` in production, pointing to materialized `tempfile` directories in tests and `--sysfs-root`). `SafeSysfs` rejects `..`, root prefixes, Windows prefixes, null bytes, leaf symlinks (`O_NOFOLLOW` on supported Linux targets), and symlinks escaping `<FsRoot>/sys/`, while permitting intermediate `/sys/class/<subsys>/<entry>` symlinks used by real Linux kernels (and preferring `/usr/lib/os-release` over Ubuntu 24.04's symlinked `/etc/os-release`). External commands (`nvidia-smi`) run through `CommandRunner` with a bounded timeout (`3,000 ms` default, output capped at `128 KiB`, child killed on timeout) and zero shell execution.

### 3. Modern `platform-profile` Discovery with Legacy Fallback
Per Linux kernel documentation (`sysfs-platform_profile.rst`), `/sys/firmware/acpi/platform_profile*` is deprecated with removal intended after the 2028 LTS kernel. `PlatformProfileProvider` always enumerates `/sys/class/platform-profile/platform-profile-*/` first, recording provider `name`, `choices`, and `profile`, and falls back to `/sys/firmware/acpi/` only when no class devices exist (which is the case on the earlier zero-RPM `8C78` synthetic fixture). Permission failures (`PermissionDenied`) are surfaced separately from missing interfaces (`Unavailable`).

### 4. Dynamic `hwmon` and Battery Enumeration
Paths such as `hwmon7` or `BAT0` are never hardcoded. `HwmonProvider` scans `/sys/class/hwmon/*/name` (matching `hp`, `coretemp`, `k10temp`, `acpitz`, etc.), rejects malformed/negative/implausible readings (`> 20,000 RPM` or outside `[-20 °C, 150 °C]`), and records anomaly notes. `BatteryProvider` scans `/sys/class/power_supply/*` filtering `type == "Battery"`, validates `capacity <= 100`, and normalizes µW / µWh / µAh / µV into consistent display units.

### 5. Non-Blocking Desktop UI & Persisted Settings
`omendeck-ui` runs hardware polling on a dedicated background worker thread and sends immutable `HardwareSnapshot` updates to the GTK main loop through `std::sync::mpsc` polled by `glib::timeout_add_local`. Closing the window stops the worker and returns `ControlFlow::Break` to avoid post-destroy UI updates. Snapshot staleness is flagged when age exceeds `3 × poll_interval_ms` (minimum `6 s`). Non-sensitive settings (`poll_interval_ms`, `history_capacity`, `redact_by_default`) persist atomically under `$XDG_CONFIG_HOME/omendeck-linux/settings.json`; `enable_experimental_writes` is forcibly reset to `false` in `v0.1`.

### 6. History Without Fake Curves
`RingBuffer<T>` stores real polled samples (default capacity 120 samples) for Cairo sparkline rendering. When a metric is unavailable or `Unverified` (such as `8C78` fan RPM), no synthetic data point is pushed.
