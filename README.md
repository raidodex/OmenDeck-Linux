# OmenDeck Linux

A lightweight, read-only-first hardware monitoring and diagnostics utility for supported **HP OMEN and Victus** laptops on Linux, built by **Raido Dex** in **Rust** with **GTK4** and **Libadwaita**.

> [!IMPORTANT]
> **Early Beta (`v0.1.3-beta.1`):** This read-only-first beta incorporates findings from three physical snapshots on one HP OMEN `8C78` (`BIOS F.20`) laptop, battery `cycle_count = 0` honesty per the Linux `sysfs-class-power` ABI, default CLI diagnostic redaction, and anomalous idle GPU power detection. **Fan-control writes, custom fan curves, platform-profile writes, and raw EC access remain disabled.** Missing or unresolved telemetry is reported explicitly rather than displayed as `0`.

## Download Beta (`v0.1.3-beta.1`)

- **Target platform:** Ubuntu 24.04 LTS (`amd64` / `x86_64`)
- **Format:** Debian package (`.deb`), `645,210` bytes (no compilation or Rust toolchain required; upgrades `0.1.0` / `0.1.1` / `0.1.2` in place)
- **Release page:** [OmenDeck Linux v0.1.3-beta.1 (Pre-release)](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.3-beta.1)
- **Direct package download:** [omendeck-linux_0.1.3_amd64.deb](https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/omendeck-linux_0.1.3_amd64.deb)
- **Checksums:** [SHA256SUMS.txt](https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/SHA256SUMS.txt)
- **Previous betas (preserved):** [v0.1.2-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.2-beta.1) | [v0.1.1-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.1-beta.1) | [v0.1.0-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.0-beta.1)

Quick install and verification on Ubuntu 24.04 LTS:

```bash
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/omendeck-linux_0.1.3_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
sudo apt install ./omendeck-linux_0.1.3_amd64.deb
```

Launch **OmenDeck Linux** from your application menu or run `omendeck-linux-gui` (do **not** run as root). Full step-by-step testing and uninstall instructions are in [docs/BETA_TESTING.md](docs/BETA_TESTING.md).

## Beta Status & Verification

- **Verified in Ubuntu 24.04.5 LTS CI:** All 6 Rust crates pass formatting, debug & release builds, `--all-features` Clippy (`-D warnings`), **42 automated tests** (including battery `CycleCountStatus`, POSIX symlink, `chmod 000`, `hp::kbd_backlight`, default CLI redaction, GPU power-anomaly, multiboard, and `8C78` regression tests), doc tests, RustSec `cargo audit` (`112` crate dependencies), `dpkg --compare-versions 0.1.3 gt 0.1.2`, `desktop-file-validate`, `appstreamcli validate`, `lintian`, automated Xvfb GUI smoke testing across all 8 views (`Ctrl+1..8`, `Ctrl+Q`, `GUI exit code: 0`), and disposable `apt` install/purge verification.
- **Physical `8C78` snapshots received (1 machine, 3 snapshots — all with `/dev/ohman-wmi` present):** Snapshot 1 (`v0.1.0`, `2027-01-01T03:55:56Z`), Snapshot 2 (`v0.1.1`, `2027-01-01T09:13:51Z`), and Snapshot 3 (`v0.1.2`, `2027-01-01T10:56:37Z` + redacted external HP battery diagnostic comparison). Independent `hp_wmi`-only fan verification is **not** claimed; external HP `590` cycle count is **not** verified via Linux. Raw `pwm1_enable = 2` remains unresolved.
- **Still unverified / disabled:** Independent `hp_wmi`-only fan RPM readback (without `/dev/ohman-wmi`), sustained multi-load RPM behavior, ACPI `_BIX` dump for `cycle_count`, Wayland/X11 GUI session identification, other HP OMEN / Victus models, and all hardware write controls (`DisabledBySafety`).

> [!NOTE]
> **`v0.1.3-beta.1` updates:** Preserves raw sysfs `cycle_count` while displaying `0` as **`Unavailable (raw sysfs: 0 — unconfirmed)`** per the Linux `sysfs-class-power` ABI (without substituting external HP `590` cycles), keeps JSON/CLI/GUI consistent via `CycleCountStatus` and `cycles_display()`, records Snapshot 3 and the redacted HP battery diagnostic comparison, and updates `SECURITY.md` reporting contact. See [docs/RELEASE_NOTES_v0.1.3-beta.1.md](docs/RELEASE_NOTES_v0.1.3-beta.1.md).

## Key Design Principles

- **Zero custom kernel drivers** — works strictly with upstream `hp_wmi`, `hwmon`, `platform-profile`, `power_supply`, DMI, `/proc`, and optional read-only `nvidia-smi`.
- **Zero raw EC / WMI mailbox writes** — `v0.1` never writes to the Embedded Controller, never modifies `pwm1_enable`, and never builds fan curves on unverified sensors.
- **No root GUI** — the GTK4 / Libadwaita app runs strictly as your desktop user. The bundled `omendeck-privileged-helper` template stays disabled and refuses live writes in `v0.1`.
- **Explicit capability honesty** — every subsystem reports one of 10 explicit states (including `Observed (Unresolved)` and `Partially Reported`), never conflating `0 RPM` with a confirmed stopped fan or `P0` with GPU load.

## Eight Desktop Views

1. **Overview** — OS/kernel, board classification, CPU/memory summary, real-sample CPU sparkline
2. **Performance** — Active platform profile and advertised choices (read-only)
3. **Cooling** — Dynamic `hwmon` fan and raw `pwm1_enable` inspection with explicit `UnverifiedZero` handling
4. **Battery** — Dynamic `/sys/class/power_supply/*` telemetry and estimated health calculation
5. **GPU** — Read-only `nvidia-smi` identity, P-state, and live metrics when actually reported
6. **Hardware** — DMI identity, `hp_wmi` status, temperature sensors, and stat-only `/dev/ohman-wmi` notice
7. **Diagnostics** — Full capability matrix and one-click redacted JSON export
8. **Settings** — Persisted polling interval, chart history capacity, and default redaction toggle (`~/.config/omendeck-linux/settings.json`)

## Initial Hardware Reference: Board `8C78` (Three Physical Snapshots, One Machine)

| Field | Observed Value |
| --- | --- |
| DMI product / board / BIOS | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` / `F.20` |
| CPU / Memory / GPU | `Intel(R) Core(TM) i7-14650HX` / 16 GB class RAM / `NVIDIA GeForce RTX 4060 Laptop GPU` (driver `620.85.02`) |
| OS / Kernel | Ubuntu `24.04.5 LTS` / `7.0.0-56-generic` (`x86_64`) |
| `hp_wmi` / `platform_profile` | Loaded; class interface `performance` (`low-power`, `balanced`, `performance`), **read-only** |
| `hwmon` (`hp`) | `fan1_input = 2500`, `fan2_input = 2500` (read-only), `pwm1_enable = 2` (raw, unresolved) |
| Battery (`BAT1`) | `Full`, `100%`, `68.6 / 83.0 Wh` (est. health `~82.65%`), raw sysfs `cycle_count = 0` (`Unavailable (raw sysfs: 0 — unconfirmed)`; external HP diag `590` not verified via Linux) |
| Third-party caveat | `/dev/ohman-wmi` was present in all 3 snapshots (stat-only, never opened); `hp_wmi`-only readback is not isolated |
| Classification (`main`) | `omen8c78_rpm_observed` when positive `hp` RPM is seen; `omen8c78_unresolved_fan` on raw `0` |

Do not generalize these three snapshots from one machine to every `8C78` unit or BIOS revision. **Fan RPM readback being observed does not verify or enable fan control, custom fan curves, or `pwm1_enable` interpretation.** Raw `0` readings on `8C78` remain classified as **`UnverifiedZero`** (never confirmed stopped). See [docs/HARDWARE_SUPPORT.md](docs/HARDWARE_SUPPORT.md) and [docs/HARDWARE_VALIDATION_8C78.md](docs/HARDWARE_VALIDATION_8C78.md).

## CLI Diagnostics

Redaction is enabled by default in `omendeck-linux doctor` (`--redact` remains accepted for compatibility; `--unredacted` opts out explicitly).

```bash
omendeck-linux status
omendeck-linux doctor
omendeck-linux doctor --json > omendeck-report.json
omendeck-linux capabilities
omendeck-linux profile get
```

## Workspace Layout

| Crate | Purpose |
| --- | --- |
| `crates/omendeck-core` | Capability states, telemetry models, `FanReading`, ring buffer, redaction, XDG settings, errors |
| `crates/omendeck-hardware` | Injectable `FsRoot`, `SafeSysfs`, timeout-bounded command runner, dynamic Linux discovery |
| `crates/omendeck-diagnostics` | Plain-text & JSON `doctor` reports with default secret/serial redaction |
| `crates/omendeck-privileged-helper` | Narrow allowlist helper template (`set-platform-profile`, live writes locked off in `v0.1`) |
| `crates/omendeck-cli` | `omendeck-linux` headless CLI |
| `crates/omendeck-ui` | GTK4 / Libadwaita GUI (`omendeck-linux-gui`, 8 views) |

## Documentation

- [Hardware Compatibility Matrix](docs/HARDWARE_COMPATIBILITY_MATRIX.md)
- [Hardware Validation Protocol](docs/HARDWARE_VALIDATION_PROTOCOL.md)
- [Hardware Report Template](docs/HARDWARE_REPORT_TEMPLATE.md)
- [Beta Testing Guide](docs/BETA_TESTING.md)
- [Hardware Support & `8C78` Matrix](docs/HARDWARE_SUPPORT.md)
- [Physical `8C78` Validation Plan](docs/HARDWARE_VALIDATION_8C78.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Safety Model](docs/SAFETY_MODEL.md)
- [Upstream Research](docs/UPSTREAM_RESEARCH.md)
- [Product Differentiation](docs/PRODUCT_DIFFERENTIATION.md)
- [Build from Source & Installation](docs/INSTALLATION.md)
- [Troubleshooting](docs/TROUBLESHOOTING.md)
- [Release Process](docs/RELEASE_PROCESS.md)
- [Security Policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
- [Contributors](CONTRIBUTORS.md)

## License

MIT License — see [LICENSE](LICENSE). No code is copied from GPL-licensed HP OMEN Linux projects.
