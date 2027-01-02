# OmenDeck Linux

A lightweight, safety-first hardware monitoring, diagnostics, and board-allowlisted control utility for **HP OMEN and Victus** laptops on Linux, built by **Raido Dex** in **Rust** with **GTK4** and **Libadwaita**.

> [!IMPORTANT]
> **Current Experimental Pre-Release (`v0.2.0-beta.2`):** Supersedes `v0.2.0-beta.1` and is built from the safety branch (`fix/8c78-fan-safety-lock`, commit `f7ce7d24530242d56421d0aa4f9a209cf6dbef15`).
> - **Application version (`omendeck-linux --version`):** `0.2.0`
> - **Debian package version (`dpkg-query`):** `0.2.0+beta.2` (Ubuntu 24.04 LTS `amd64`)
> - **ALL fan-mode writes are temporarily disabled by safety (`DisabledBySafety`).** Both `Full Speed` (`pwm1_enable = 0`) and explicit `Auto` (`pwm1_enable = 2`) writes are rejected unconditionally across the GUI, CLI, and privileged helper pending validated safe restoration of the HP firmware automatic fan curve.
> - **No raw EC/WMI mailbox writes, no custom fan curves, no manual PWM (`pwm1_enable = 1`), no custom DKMS driver, and no always-on root daemon.**
> - **`main` remains the read-only-first `0.1.x` baseline (`v0.1.3-beta.1`)** until the safety branch is merged.

## Download Current Experimental Release (`v0.2.0-beta.2`)

- **Target platform:** Ubuntu 24.04 LTS (`amd64` / `x86_64`)
- **Application version:** `0.2.0` | **Debian package version:** `0.2.0+beta.2` (upgrades cleanly over `0.2.0` / `0.1.3` unless the read-only `preinst` safeguard detects `hp/pwm1_enable = 0`)
- **Release page:** [OmenDeck Linux 0.2.0 Beta 2 - Hardware Safety Update](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.2.0-beta.2)
- **Debian package:** [omendeck-linux_0.2.0+beta.2_amd64.deb](https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.2.0-beta.2/omendeck-linux_0.2.0%2Bbeta.2_amd64.deb) (`723,908` bytes)
  - SHA-256: `549745248324a319c0e20ce6931a4727e369bfd14e2d81ae01d01cba6e04b4d2`
- **Tester bundle (includes `.deb`, `SHA256SUMS.txt`, and validation/recovery guides):** [omendeck-linux-0.2.0+beta.2-8c78-tester-bundle.zip](https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.2.0-beta.2/omendeck-linux-0.2.0%2Bbeta.2-8c78-tester-bundle.zip) (`732,396` bytes)
  - SHA-256: `f2185cabef7fa8d262cc2a2a856a530f32c24a91004748224d71730ba35c68dd`

### Quick Install & Verify (Ubuntu 24.04 LTS `amd64`)

```bash
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.2.0-beta.2/omendeck-linux_0.2.0%2Bbeta.2_amd64.deb
echo "549745248324a319c0e20ce6931a4727e369bfd14e2d81ae01d01cba6e04b4d2  omendeck-linux_0.2.0+beta.2_amd64.deb" | sha256sum -c -
sudo apt install ./omendeck-linux_0.2.0+beta.2_amd64.deb
dpkg-query -W -f='${Package} ${Version}\n' omendeck-linux
omendeck-linux --version
omendeck-linux-gui
```

Run `omendeck-linux-gui` as your **normal desktop user** (never with `sudo`). If the read-only `DEBIAN/preinst` safeguard blocks installation because an `hp` hwmon device reports `pwm1_enable = 0`, leave your existing package installed, do **not** force-bypass `dpkg` or write `pwm1_enable = 2` manually, and do **not** assume a reboot or cold power-off guarantees safe EC restoration. See `RECOVERY.md` inside the tester bundle.

### Historical Releases (Preserved)

| Release | Status | Notes |
| --- | --- | --- |
| [v0.2.0-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.2.0-beta.1) | **Superseded by `v0.2.0-beta.2`** | Retained for historical reference only; do not use for fan-control testing |
| [v0.1.3-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.3-beta.1) | Historical read-only beta (`main` baseline) | Battery `cycle_count = 0` honesty fix and third physical `8C78` snapshot |
| [v0.1.2-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.2-beta.1) | Historical read-only beta | GPU idle power-anomaly detection and default CLI redaction |
| [v0.1.1-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.1-beta.1) | Historical read-only beta | First `8C78` physical snapshot and `Package id 0` sensor fix |
| [v0.1.0-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.0-beta.1) | Historical read-only beta | Initial public read-only-first release |

## Feature & Physical Validation Status (`v0.2.0-beta.2`)

Physical validation data comes from **one machine** (**HP OMEN 16-wf1xxx, board `8C78`, BIOS `F.20`, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`**). Do **not** treat other HP OMEN or Victus models as validated; compatibility is not claimed beyond that single `8C78` unit, and all other boards remain read-only.

| Capability | Status in `v0.2.0-beta.2` | Evidence / Notes |
| --- | --- | --- |
| CPU, memory & sensor monitoring | Read-only | `/proc` & `hwmon`; `Package id 0` / `Tctl` / `Tdie` prioritized; unlabeled low `acpitz` flagged uncertain |
| GPU monitoring | Read-only | Optional `nvidia-smi`; implausible idle power spikes marked `Unavailable` with raw value in diagnostic note |
| Battery monitoring | Read-only | Dynamic `/sys/class/power_supply/*`; estimated health labeled `(est.)`; sysfs `cycle_count = 0` treated as unconfirmed |
| Hardware identification & diagnostics | Read-only | DMI identity, capability matrix, redacted plain-text/JSON reports by default (`omendeck-linux doctor`) |
| Fan RPM monitoring | Read-only (physically observed on `8C78`) | `2500 / 2500` RPM in earlier snapshots and `2000–2600` RPM with `ohman-helper` inactive; earlier `0/0` discrepancy with `ohman-helper` active remains unresolved; raw `0` on `8C78` stays `UnverifiedZero` |
| Platform-profile switching (`Eco` / `Balanced` / `Performance`) | `8C78` allowlist only (Polkit-gated) | **CLI** switching (`balanced`, `eco` -> `low-power`, `performance`) passed 60-second readback checks on one `8C78` BIOS `F.20` unit with `power-profiles-daemon` active. **GUI profile switching and PPD/EPP sync still require separate validation.** |
| Fan mode writes (`Full Speed` / explicit `Auto`) | **Disabled by safety (`DisabledBySafety`)** | Both `0` and `2` writes rejected unconditionally in UI, worker, CLI, snapshot eligibility, and helper; zero physical fan-control writes validated |
| Custom fan curves, manual PWM (`1`), raw EC/WMI writes | **Not implemented / excluded** | No DKMS driver, no always-on root daemon, `/dev/ohman-wmi` stat-only (never opened) |

### Why Fan Mode Writes Are Disabled

Inspection of Ubuntu `linux-hwe-7.0` (`7.0.0-56.56~24.04.1`) and upstream mainline `hp-wmi.c` found that writing `pwm1_enable = 2` (`Auto`) on `8C78` sends `0x10`, `0x27 {0}`, `0x10`, `0x27 {0}`, and `0x2E {0, 0}`, lacks `hp_wmi_fan_speed_auto_reapply()` (and mainline does not assign `8C78` to that path), and reads back cached `priv->mode` rather than live EC confirmation. Related `0x2E {0, 0}` / `0 RPM` freezes are documented on other HP boards (`8C58`, `8A3D`). The existing automatic HP firmware fan curve remains outside OmenDeck's control until safe restoration is validated.

## Verification (`v0.2.0-beta.2`, Commit `f7ce7d2`)

Verified in Ubuntu 24.04.5 LTS CI ([run 53290951713](https://github.com/raidodex/OmenDeck-Linux/actions/runs/53290951713)):
- Repository hygiene check (`112` tracked files), `cargo fmt`, debug & release builds, `--all-features` Clippy (`-D warnings`), and RustSec `cargo audit`.
- **55 workspace tests passed / 0 failed**, doc tests passed (`0` failed), and **`14/14` `preinst` safeguard tests** passed.
- `dpkg --compare-versions 0.2.0+beta.2` verified `> 0.2.0`, `> 0.1.3`, `< 0.2.1`, `< 0.3.0`.
- `desktop-file-validate`, `appstreamcli validate --no-net`, `lintian`, APT upgrade `0.2.0 -> 0.2.0+beta.2`, installed `fan set auto` / `fan set full-speed` refusal, Xvfb 8-view GUI smoke test (`GUI exit code: 0`), and clean `apt-get purge`.

## Key Design Principles

- **Zero custom kernel drivers** — uses standard upstream `hp_wmi`, `hwmon`, `platform-profile`, `power_supply`, DMI, `/proc`, and optional read-only `nvidia-smi`.
- **Zero raw EC / WMI mailbox writes** — never modifies the Embedded Controller or custom fan curves.
- **No root GUI** — the GTK4 / Libadwaita app runs strictly as your desktop user; privileged profile writes on `8C78` run on demand through `omendeck-privileged-helper` and Polkit (`auth_admin_keep`).
- **Explicit capability honesty** — every subsystem reports one of 10 explicit states, never conflating unverified `0 RPM` with a confirmed stopped fan or `P0` with GPU load.

## Eight Desktop Views

1. **Overview** — OS/kernel, board classification, CPU/memory summary, real-sample CPU sparkline
2. **Performance** — Active platform profile and choices (read-only on `main` `0.1.x`; Polkit-gated `8C78` switching in `v0.2.0-beta.2`)
3. **Cooling** — Dynamic `hwmon` fan and raw `pwm1_enable` inspection (read-only; fan-mode writes disabled by safety)
4. **Battery** — Dynamic `/sys/class/power_supply/*` telemetry, estimated health, and unconfirmed `cycle_count = 0` handling
5. **GPU** — Read-only `nvidia-smi` identity, P-state, and live metrics with idle power-anomaly filtering
6. **Hardware** — DMI identity, `hp_wmi` status, temperature sensors, and stat-only `/dev/ohman-wmi` notice
7. **Diagnostics** — Full capability matrix and one-click redacted JSON export
8. **Settings** — Persisted polling interval, chart history capacity, and default redaction toggle (`~/.config/omendeck-linux/settings.json`)

## Initial Hardware Reference: Board `8C78` (Single Machine)

| Field | Observed Value |
| --- | --- |
| DMI product / board / BIOS | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` / `F.20` |
| CPU / Memory / GPU | `Intel(R) Core(TM) i7-14650HX` / 16 GB class RAM / `NVIDIA GeForce RTX 4060 Laptop GPU` (driver `620.85.02`) |
| OS / Kernel | Ubuntu `24.04.5 LTS` / `7.0.0-56-generic` (`x86_64`) |
| `hp_wmi` / `platform_profile` | Loaded; `/sys/class/platform-profile/platform-profile-0` (`low-power`, `balanced`, `performance`); CLI switching verified in `v0.2.0-beta.2` (GUI pending) |
| `hwmon` (`hp`) | `2500 / 2500` RPM (earlier snapshots), `2000–2600` RPM with `ohman-helper` inactive; `pwm1_enable = 2` (read-only; fan writes disabled) |
| Battery (`BAT1`) | `Full`, `100%`, `68.6 / 83.0 Wh` (est. health `~82.65%`), raw sysfs `cycle_count = 0` (`Unavailable (raw sysfs: 0 — unconfirmed)`) |
| Third-party caveat | `/dev/ohman-wmi` present in earlier snapshots (stat-only, never opened); `power-profiles-daemon` active during CLI profile checks |

Do not generalize observations from one machine to every `8C78` unit, BIOS revision, or other HP OMEN / Victus model. See [docs/HARDWARE_SUPPORT.md](docs/HARDWARE_SUPPORT.md) and [docs/HARDWARE_VALIDATION_8C78.md](docs/HARDWARE_VALIDATION_8C78.md).

## CLI Diagnostics

Redaction is enabled by default in `omendeck-linux doctor` (`--redact` remains accepted; `--unredacted` opts out explicitly).

```bash
omendeck-linux status
omendeck-linux doctor
omendeck-linux doctor --json > omendeck-report.json
omendeck-linux capabilities
omendeck-linux profile get
# Available in v0.2.0-beta.2 (fix/8c78-fan-safety-lock):
omendeck-linux fan get
omendeck-linux conflicts
```

## Workspace Layout

| Crate | Purpose |
| --- | --- |
| `crates/omendeck-core` | Capability states, telemetry models, `FanReading`, ring buffer, redaction, XDG settings, errors |
| `crates/omendeck-hardware` | Injectable `FsRoot`, `SafeSysfs`, timeout-bounded command runner, dynamic Linux discovery |
| `crates/omendeck-diagnostics` | Plain-text & JSON `doctor` reports with default secret/serial redaction |
| `crates/omendeck-privileged-helper` | Narrow allowlist helper (`set-platform-profile`; locked read-only on `main` `0.1.x`, `8C78`-allowlisted in `v0.2.0-beta.2`, fan writes disabled) |
| `crates/omendeck-cli` | `omendeck-linux` headless CLI |
| `crates/omendeck-ui` | GTK4 / Libadwaita GUI (`omendeck-linux-gui`, 8 views) |

## Documentation

- [Hardware Compatibility Matrix](docs/HARDWARE_COMPATIBILITY_MATRIX.md)
- [Hardware Validation Protocol](docs/HARDWARE_VALIDATION_PROTOCOL.md)
- [Hardware Report Template](docs/HARDWARE_REPORT_TEMPLATE.md)
- [Beta Testing Guide](docs/BETA_TESTING.md)
- [Hardware Support & `8C78` Matrix](docs/HARDWARE_SUPPORT.md)
- [Physical `8C78` Validation Record](docs/HARDWARE_VALIDATION_8C78.md)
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
