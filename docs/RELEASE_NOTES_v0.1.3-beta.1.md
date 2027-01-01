# OmenDeck Linux `v0.1.3-beta.1` | Battery Cycle-Count Accuracy & Physical Validation Update

> **Pre-release (`0.1.3`, Ubuntu 24.04 LTS `amd64`):** Delivers the honest battery `cycle_count = 0` telemetry fix informed by the third physical HP OMEN `8C78` (`BIOS F.20`) validation snapshot and redacted external HP battery diagnostic comparison. **Read-only-first:** all hardware write controls remain disabled. Earlier betas (`v0.1.0-beta.1`, `v0.1.1-beta.1`, `v0.1.2-beta.1`) remain untouched.

## Quick Install & Upgrade (Ubuntu 24.04 LTS)

Debian package version `0.1.3` compares strictly greater than `0.1.2`, upgrading existing `0.1.0`, `0.1.1`, or `0.1.2` installations in place:

```bash
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/omendeck-linux_0.1.3_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
sudo apt install ./omendeck-linux_0.1.3_amd64.deb
```

Launch **OmenDeck Linux** from your application menu or run `omendeck-linux-gui` (never as root).

## What Changed Since `v0.1.2-beta.1`

### 1. Battery Cycle-Count Accuracy (`CycleCountStatus`)
- Per the upstream Linux kernel ABI (`Documentation/ABI/testing/sysfs-class-power`), `/sys/class/power_supply/<BAT>/cycle_count` returning `0` means **`cycle_count info is not available`** — not confirmed zero physical cycles.
- `BatteryInfo` now preserves the raw sysfs integer in `cycle_count` while adding `cycle_count_status` (`reported_positive`, `sysfs_zero_unconfirmed`, `missing`, `unavailable`) and optional `cycle_count_note` (backwards-compatible with older snapshots that omit `cycle_count_status`).
- Shared `cycles_display()` keeps JSON, CLI (`omendeck-linux doctor`), and the GTK4 Battery view consistent:
  - Positive sysfs value `N` → `N (sysfs)` (firmware-reported, not independently calibrated).
  - Raw sysfs `0` → **`Unavailable (raw sysfs: 0 — unconfirmed)`** plus an explanatory detail row (`BAT1 / Cycle Count Note`). On `8C78` only, the note cites the single-unit external HP diagnostic observation (`590`, not independently verified via Linux). Zero values are **not** globally labeled invalid hardware across other models.
  - Missing attribute → `Unavailable (missing sysfs attribute)` (`cycle_count: null`).
  - Unreadable, permission-denied, or malformed attribute → `Unavailable (unreadable or malformed)` (`cycle_count: null`).
- OmenDeck Linux **never** substitutes the external HP-reported `590` value, never queries undocumented EC/WMI interfaces, and never integrates OHMAN.

### 2. Third Physical `8C78` Validation Snapshot & Redacted HP Comparison
- Recorded Snapshot 3 (`v0.1.2-beta.1`, `2027-01-01T10:56:37Z`, same single `8C78` / `BIOS F.20` unit): CPU package `49.0 C`, GPU `P8` `42.54 C` / `1.87 W`, `fan1_input = 2500` / `fan2_input = 2500`, `BAT1` `68.6 / 83.0 Wh` (`82.65%` est. health), `12.799 V`.
- Archived sanitized diagnostic JSON, five metadata-stripped GUI screenshots (`Overview`, `Cooling`, `Battery`, `GPU`, `Hardware`), and the redacted external HP battery diagnostic image (both `Serial Number` and `CT Number` irreversibly overwritten with opaque black pixels; metadata stripped; original kept private).

### 3. Security Reporting Correction
- Updated `SECURITY.md` to direct private vulnerability reports to the existing maintainer contact (`raido.dex@gmail.com`) rather than the Windows repository advisory endpoint, because GitHub Private Vulnerability Reporting is currently disabled on `raidodex/OmenDeck-Linux`.

### 4. Preserved Capabilities & Safety Guarantees
- **GPU anomaly handling preserved:** implausible idle `nvidia-smi` `power.draw` spikes (e.g. `590.01 W` at `P0` / `0%` / `40.45 C`) become `Unavailable` with the raw driver value preserved in `gpu.note`; normal idle and legitimate load wattages stay intact without silent clamping.
- **Default CLI redaction preserved:** `omendeck-linux doctor` redacts serial numbers, UUIDs, `/home/<user>` paths, and MAC tokens by default (`--unredacted` opts out).
- **Read-only-first safety preserved:** `fan_control_write`, custom fan curves, `platform_profile_write`, and `raw_ec_access` remain `DisabledBySafety`; `pwm1_enable = 2` remains `ObservedUnresolved`; `/dev/ohman-wmi` stays stat-only (never opened or called).

## Known Limitations & Remaining Physical Validation
1. **Single-machine `/dev/ohman-wmi` caveat:** All three physical `8C78` snapshots were captured on one unit with `/dev/ohman-wmi` present; independent `hp_wmi`-only fan verification is not established.
2. **External HP cycle count (`590`) unverified via Linux:** Without ACPI `_BIX` / `acpidump` data from the machine, it is not established whether BIOS `_BIX` returns `0` or whether HP diagnostics queries a separate firmware/EC metric.
3. **Unresolved fan/PWM semantics:** `2500` / `2500` RPM observations do not establish RPM range, load response, or safe fan control; `pwm1_enable = 2` remains uninterpreted.
4. **Other models & sessions untested:** No physical reports exist yet for non-`8C78` HP OMEN or Victus boards, and Wayland vs X11 session details remain open.

See [docs/BETA_TESTING.md](BETA_TESTING.md) and [docs/HARDWARE_VALIDATION_8C78.md](HARDWARE_VALIDATION_8C78.md) for the updated verification checklist and full evidence record.
