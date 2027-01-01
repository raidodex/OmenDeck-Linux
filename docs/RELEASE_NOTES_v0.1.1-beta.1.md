# OmenDeck Linux `v0.1.1-beta.1` — Release Notes (Candidate, Pre-Release)

> **Status:** Published as a GitHub **Pre-release** at [v0.1.1-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.1-beta.1), built from verified commit `e22ea38d07e7a6ed49323e2b6158dffb0f0de92b` (hardware-validation baseline `e0d6bfabf507e2546f136d4a78772cbe8e1b4c87`, package version `0.1.1`, Ubuntu 24.04 LTS `amd64`). The existing `v0.1.0-beta.1` release remains unchanged.

## Summary

`v0.1.1-beta.1` incorporates every finding from the first redacted physical diagnostic report on an **HP OMEN 16-wf1xxx (board `8C78`, BIOS `F.20`, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`)** while keeping **all hardware writes disabled by safety policy**.

## What Changed Since `v0.1.0-beta.1`

- **Positive RPM observation classification (`omen8c78_rpm_observed`):** Board `8C78` now refines from `omen8c78_unresolved_fan` to `omen8c78_rpm_observed` only when positive plausible `hp` `hwmon` `fan*_input` RPM is observed read-only. Raw `0` readings on `8C78` remain classified as `UnverifiedZero` (`has_unresolved_zero_fan_quirk()` stays `true` for both variants).
- **CPU package temperature selection fix (`hwmon.rs`):** Fixed an unsorted directory-traversal bug where `v0.1.0-beta.1` selected `temp10_input` (`Core 8`, `42.0 C`) instead of `temp1_input` (`Package id 0`, `48.0 C`). Package temperature now prioritizes `Package id 0` / `Tctl` / `Tdie` and never substitutes an individual core sensor.
- **Uncertain temperature quality annotations:** Unlabeled `acpitz` readings below `20 C` (such as `hwmon1/temp2_input = 10.0 C` in the physical snapshot) remain visible as raw readings but carry an explicit `quality_note` and diagnostic note marking them uncertain rather than confirmed component temperatures.
- **Explicit estimated battery health:** Battery health derived from `energy_full / energy_full_design` (`68.6 / 83.0 × 100 ≈ 82.65%` in the snapshot) is now labeled as an estimate (`Est. Health` / `(est.)`) in the GUI, plain-text `doctor` output, and capability descriptions.
- **Missing battery cycle count handling:** Verified and regression-tested that `cycle_count` maps to `Option<u32>` — a missing sysfs attribute reports `unavailable` (`null`), never `0`, while an explicit `"0"` from sysfs is preserved as `0` and labeled `(sysfs)`.
- **Clearer CPU sampling behaviour:** Single-shot CLI `doctor` reports continue returning `cpu.usage_percent: null` (requiring two `/proc/stat` samples), displayed clearly as `pending second /proc/stat sample` / `Pending second sample` rather than `0%`. Poll #2+ in the GTK4 worker populates live CPU utilization and the Overview sparkline.
- **Capability matrix accuracy:** Updated read-only subsystems (`system_identity`, `cpu_telemetry`, `memory_telemetry`, `hp_wmi_module`) from `SupportedUnverified` to `ReadOnly` and removed stale `"physical verification pending on v0.1 binary"` text without claiming universal hardware verification.
- **New redacted regression fixture:** Added `tests/fixtures/8c78-physical-positive-rpm-bios-f20.json` (no serial number, product UUID, hostname, username, MAC address, or timestamp). The earlier zero-RPM `8C78` fixture remains intact.

## Physical `8C78` Evidence & Explicit Disclosure

| Field | Single Physical Snapshot (`v0.1.0-beta.1`) |
| --- | --- |
| System / Board / BIOS | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` / `F.20` |
| OS / Kernel / Arch | `Ubuntu 24.04.5 LTS` / `7.0.0-56-generic` / `x86_64` |
| CPU / RAM / GPU | `Intel(R) Core(TM) i7-14650HX` / 16 GB class RAM / `NVIDIA GeForce RTX 4060 Laptop GPU` (driver `620.85.02`) |
| Platform profile | `/sys/class/platform-profile/platform-profile-0` (`hp-wmi`), `performance` (`low-power`, `balanced`, `performance`) — **read-only** |
| `hwmon` (`hp`) | `fan1_input = 2500`, `fan2_input = 2500` (read-only), `pwm1_enable = 2` (raw, **unresolved**) |
| Battery (`BAT1`) | `Full`, `100%`, `68.6 / 83.0 Wh` (est. health `~82.65%`), `cycle_count = 0` (sysfs) |
| Third-party module node | **`/dev/ohman-wmi` present** (stat-only check; never opened or called) |

> [!WARNING]
> **Evidence limits — do not over-claim:**
> - All observations come from **one physical machine and one diagnostic snapshot**.
> - **`/dev/ohman-wmi` was present during capture.** OmenDeck Linux cannot claim independent `hp_wmi`-only fan RPM verification until tested on a clean boot without OHMAN loaded.
> - Positive `2500 / 2500` RPM readings do **not** verify fan control, custom fan curves, safe RPM range, or `pwm1_enable = 2` semantics.

## Safety Boundaries (Unchanged)

- **Fan-control writes:** `DisabledBySafety`
- **Custom fan curves:** `DisabledBySafety`
- **Platform-profile writes:** `DisabledBySafety` (`omendeck-linux profile set` exits nonzero; `omendeck-helper.service` stays installed disabled)
- **Raw EC / WMI mailbox access:** `DisabledBySafety`
- **Custom DKMS kernel modules:** None
- **`/dev/ohman-wmi` access:** Presence check (`stat`) only — never opened or called
- **Root GUI:** Never (`omendeck-linux-gui` runs strictly as your desktop user)

## Package & Verification

- **Artifact:** `omendeck-linux_0.1.1_amd64.deb` (Ubuntu 24.04 LTS `amd64`)
- **Checksums:** See attached `SHA256SUMS.txt` (`sha256sum -c SHA256SUMS.txt`).
- **Installation & validation guide:** See [docs/BETA_TESTING.md](BETA_TESTING.md).

## Outstanding Physical Validation Items

1. Clean boot **without** `/dev/ohman-wmi` loaded to verify independent `hp_wmi`-only fan RPM readback.
2. Multi-sample load sweep (idle, medium, high load) verifying live fan RPM tracking beyond one `2500 / 2500` snapshot.
3. Root-cause comparison explaining the earlier raw-`0` `8C78` report versus this BIOS `F.20` positive-RPM snapshot.
4. Interactive GUI verification on physical Wayland and X11 sessions (poll #2 CPU chart, `Package id 0` temp, uncertain `acpitz` row, `Est. Health`, `Cycles (sysfs)`, settings persistence).
5. Dedicated opt-in physical test protocol before ever enabling `platform_profile` writes via `omendeck-privileged-helper` + Polkit.
