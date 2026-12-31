# OmenDeck Linux

A lightweight, local-first, read-only-first hardware diagnostics and monitoring application for HP OMEN laptops on Linux, built by **Raido Dex** in Rust and GTK4 / Libadwaita.

> [!IMPORTANT]
> **Verified `0.1.0` status (Ubuntu 24.04.5 LTS CI):**
> - **Verified software functionality:** All 6 Rust crates (including the GTK4 `4.14.5` / Libadwaita `1.5.0` desktop UI) pass `cargo fmt`, `cargo build`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`, doc tests, RustSec `cargo audit` (112 crates), `desktop-file-validate`, `appstreamcli validate`, `lintian` (0 errors, 0 warnings), `.deb` install & purge, and an Xvfb GTK4 GUI smoke test navigating all 8 views (`Ctrl+1..8`) with dark Libadwaita rendering and clean `Ctrl+Q` shutdown.
> - **Automated synthetic hardware testing:** 11 JSON fixtures cover board `8C78` (`UnverifiedZero` fan quirk), unknown laptops, desktops without batteries, missing/partial/timed-out NVIDIA, malformed sensors, `PermissionDenied`, disappearing batteries/sensors, and unsupported hardware.
> - **Discovered but unverified / physical hardware pending:** Physical validation on **HP OMEN 16-wf1096TX (`A0EH4PA`, board `8C78`)** has **not** yet been run. Live platform-profile writes, fan curves, and raw EC access remain **disabled by safety policy in `v0.1`**. See [docs/HARDWARE_SUPPORT.md](docs/HARDWARE_SUPPORT.md) and [docs/HARDWARE_VALIDATION_8C78.md](docs/HARDWARE_VALIDATION_8C78.md).

## Why OmenDeck Linux Exists

Windows **OmenDeck** (`v1.4.3`, MIT, zero WinRing0) focuses on honest diagnostics, minimal overhead, and never lying about unsupported hardware. **OmenDeck Linux** brings that same engineering ethic to Linux without forcing users to install custom out-of-tree DKMS drivers or keep an always-on root daemon running just to inspect temperatures, battery health, GPU state, and kernel interfaces.

Key principles:
- **Zero custom kernel drivers** — works strictly with upstream `hp_wmi`, `hwmon`, `platform-profile`, `power_supply`, DMI, `/proc`, and optional read-only `nvidia-smi`.
- **Zero raw EC / WMI mailbox writes** — v0.1 never writes to the Embedded Controller, never overwrites `pwm1_enable`, and never runs fan curves off unverified sensors.
- **No root GUI** — the GTK4 / Libadwaita desktop app runs strictly unprivileged. Any future write action passes through a narrow, allowlisted `omendeck-privileged-helper` gated by Polkit (`auth_admin_keep`).
- **Explicit capability honesty** — every sensor and control carries one of 10 explicit states (including `Unverified` and `PartiallyReported`), never conflating `0 RPM` with a confirmed stopped fan or `P0` with GPU load.

## Quick Start (Ubuntu 24.04 LTS)

Headless CLI and diagnostics (no GTK4 headers required):

```bash
cargo test
cargo build --release -p omendeck-cli -p omendeck-privileged-helper
./target/release/omendeck-linux doctor --redact
./target/release/omendeck-linux doctor --json --redact
```

Desktop UI (requires GTK4 & Libadwaita development headers):

```bash
sudo apt-get install -y libgtk-4-dev libadwaita-1-dev pkg-config desktop-file-utils appstream lintian
./scripts/build.sh
./scripts/test.sh
./scripts/package.sh
```

See [docs/INSTALLATION.md](docs/INSTALLATION.md) for full instructions.

## Initial Hardware Target: Board `8C78`

| Field | Value |
| --- | --- |
| Commercial model | HP OMEN 16-wf1096TX (`A0EH4PA`) |
| DMI product / board | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` |
| CPU / GPU | Intel Core i7-14650HX / NVIDIA GeForce RTX 4060 Laptop GPU (driver `620.85.02`) |
| OS / Kernel | Ubuntu 24.04.5 LTS / `7.0.0-56-generic` |
| Observed `hp_wmi` | Loaded; `platform_profile` = `performance` (`low-power balanced performance`) |
| Observed `hwmon` (`hp`) | `fan1_input = 0`, `fan2_input = 0`, `pwm1_enable = 2` |
| Owner update | Reports HP firmware blocks EC fan reads and uses OHMAN to push fans above 4,800 RPM |

Because `fan1_input=0` / `fan2_input=0` conflicts with upstream kernel commit `fb146a38cb119c8d69633851c7a2ce2c8d34861a` (which reported readable RPMs on another `8C78` unit), OmenDeck Linux classifies `8C78` fan RPM readings as **`Unverified`** and does **not** report them as stopped fans or offer automatic fan curves.

## Workspace Layout

| Crate | Purpose |
| --- | --- |
| `crates/omendeck-core` | Capability states, telemetry sample metadata, `FanReading`, ring buffer, unit math, redaction, error types |
| `crates/omendeck-hardware` | Injectable `FsRoot`, `SafeSysfs`, dynamic `hwmon` / `power_supply` / `platform-profile` / DMI / `hp_wmi` / `nvidia-smi` providers |
| `crates/omendeck-diagnostics` | Human-readable & JSON `doctor` reports with default secret/serial redaction |
| `crates/omendeck-privileged-helper` | Allowlisted write helper (`set-platform-profile` validated against advertised choices, zero shell exec, zero EC writes) |
| `crates/omendeck-cli` | `omendeck-linux` CLI (`doctor`, `status`, `capabilities`, `profile get/set`) |
| `crates/omendeck-ui` | GTK4 / Libadwaita GUI with 8 views (Overview, Performance, Cooling, Battery, GPU, Hardware, Diagnostics, Settings) |

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Hardware Support & `8C78` Matrix](docs/HARDWARE_SUPPORT.md)
- [Physical `8C78` Validation Plan](docs/HARDWARE_VALIDATION_8C78.md)
- [Safety Model](docs/SAFETY_MODEL.md)
- [Upstream Research](docs/UPSTREAM_RESEARCH.md)
- [Product Differentiation](docs/PRODUCT_DIFFERENTIATION.md)
- [Installation Guide](docs/INSTALLATION.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Release Process](docs/RELEASE_PROCESS.md)
- [Security Policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)

## License

MIT License — see [LICENSE](LICENSE). No code is copied from GPL-licensed HP OMEN Linux projects.
