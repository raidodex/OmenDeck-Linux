# Hardware Support Matrix

OmenDeck Linux separates every claim into explicit evidence categories: **physically observed on one machine**, **confirmed via synthetic tests**, **read-only support**, **unverified functionality**, **disabled by safety policy**, and **unavailable**. A single diagnostic snapshot or upstream `hp-wmi` commit never authorizes broadening support claims to an entire model family.

See also the cross-model [Hardware Compatibility Matrix](HARDWARE_COMPATIBILITY_MATRIX.md), [Hardware Validation Protocol](HARDWARE_VALIDATION_PROTOCOL.md), and [Hardware Report Template](HARDWARE_REPORT_TEMPLATE.md).

## Initial Reference Hardware: HP OMEN 16-wf1xxx (`8C78`)

Three distinct physical snapshots (same `8C78` unit, all with `/dev/ohman-wmi` present) plus one earlier zero-RPM fixture exist in this repository:

1. **Physical Snapshot 1 (`v0.1.0-beta.1`, `2027-01-01T03:55:56Z`, BIOS `F.20`):**
   - DMI: `OMEN by HP Gaming Laptop 16-wf1xxx` / board `8C78` / BIOS `F.20`
   - OS / Kernel: `Ubuntu 24.04.5 LTS` / `7.0.0-56-generic` (`x86_64`)
   - CPU / RAM / GPU: `Intel(R) Core(TM) i7-14650HX` (24 logical CPUs) / 16 GB class RAM / `NVIDIA GeForce RTX 4060 Laptop GPU` (driver `620.85.02`, `P8`, `1.79 W`)
   - Third-party caveat: **`/dev/ohman-wmi` was present** during capture (stat-only, never opened or called); `hp_wmi`-only fan readback is not isolated from OHMAN.
   - Redacted regression fixture: `tests/fixtures/8c78-physical-positive-rpm-bios-f20.json` (no serial, UUID, hostname, username, MAC, or timestamp).
2. **Physical Snapshot 2 (`v0.1.1-beta.1`, `2027-01-01T09:13:51Z`, same machine):**
   - Confirmed `board_classification: omen8c78_rpm_observed`, `cpu.package_temp_c: 46.0` (`Package id 0`), uncertain `acpitz` `10.0 C` `quality_note`, `BAT1` est. health `82.65%`, `fan1_input = 2500` / `fan2_input = 2500`, `pwm1_enable = 2`, live GUI `CPU Usage: 1.0%` (vs `null` in 1-shot CLI), and disabled custom fan curves.
   - Recorded anomalous `nvidia-smi` `power_draw_w: 590.01` at `P0` / `0%` / `11 MiB` / `40.45 C` (driver/firmware-reported anomaly; handled on `main` as unavailable/uncertain with raw value preserved in `gpu.note`).
   - Evidence: [JSON](validation-evidence/8c78-v0.1.1-diagnostic-2027-01-01.json), [Overview](validation-evidence/8c78-v0.1.1-overview-2027-01-01.png), [Cooling](validation-evidence/8c78-v0.1.1-cooling-2027-01-01.png).
3. **Physical Snapshot 3 (`v0.1.2-beta.1`, `2027-01-01T10:56:37Z`, same machine):**
   - `cpu.package_temp_c: 49.0`, GPU `P8` `42.54 C` / `1.87 W` (`note: null`), `fan1_input = 2500` / `fan2_input = 2500`, `pwm1_enable = 2`, live GUI `CPU Usage: 1.2%` / `Memory Used: 28.8%` / `GPU: 0% / 43 C / 1.9 W`.
   - `BAT1` capacities and health agree with external HP battery diagnostics (`68.6 Wh` vs `68.59 WHr`, `83.0 Wh` vs `83 WHr`, `12.799 V` vs `12799 mV`, `82.65%` vs `82%`), while Linux sysfs `cycle_count = 0` disagrees with HP diagnostics `590` (not independently verified via Linux). On `main`, `cycle_count = 0` is preserved as raw sysfs data and presented as `Unavailable (raw sysfs: 0 — unconfirmed)` per Linux `sysfs-class-power` ABI.
   - Evidence: [JSON](validation-evidence/8c78-v0.1.2-diagnostic-2027-01-01.json), [Overview](validation-evidence/8c78-v0.1.2-overview-2027-01-01.png), [Cooling](validation-evidence/8c78-v0.1.2-cooling-2027-01-01.png), [Battery](validation-evidence/8c78-v0.1.2-battery-2027-01-01.png), [GPU](validation-evidence/8c78-v0.1.2-gpu-2027-01-01.png), [Hardware](validation-evidence/8c78-v0.1.2-hardware-2027-01-01.png), [HP diag (redacted)](validation-evidence/8c78-v0.1.2-hp-battery-diag-redacted-2027-01-01.png).
4. **Earlier synthetic / owner-reported zero-RPM fixture:**
   - Fixture: `tests/fixtures/8c78-ubuntu-24.04.5-kernel-7.0.0-56.json` (`fan1_input = 0`, `fan2_input = 0`, legacy ACPI `platform_profile`, `nvidia-smi` identity/P-state only). Preserved intact to guard zero-RPM honesty (`UnverifiedZero`).

### Board Classification (`BoardClassification`)

| Classification | JSON value | When assigned |
| --- | --- | --- |
| `Omen8c78RpmObserved` | `omen8c78_rpm_observed` | HP `8C78` when positive plausible `hp` `fan*_input` RPM is observed read-only. Does **not** imply fan control, custom curves, RPM range validation, or interpreted `pwm1_enable`. Raw `0` on later reads still stays `UnverifiedZero`. |
| `Omen8c78UnresolvedFan` | `omen8c78_unresolved_fan` | HP `8C78` when no positive `hp` fan RPM is observed (for example, raw `0` firmware reads). |
| `HpUnverified` | `hp_unverified` | Any other HP board ID (untested). |
| `GenericUnknown` | `generic_unknown` | Non-HP or unidentified systems (standard Linux read-only interfaces apply). |

### Fan Capability Distinction (`8C78`)

| Statement | Supported by current evidence? | Status |
| --- | --- | --- |
| Fan RPM telemetry observed (read-only) | **Yes** — one snapshot reported `fan1_input = 2500`, `fan2_input = 2500` (`/dev/ohman-wmi` also present) | `ReadOnly` |
| Fan control verified | **No** | `DisabledBySafety` |
| Custom fan curves verified | **No** | `DisabledBySafety` |
| PWM mode (`pwm1_enable = 2`) interpreted | **No** | `ObservedUnresolved` |

### Capability Matrix — Physical `8C78` Snapshot (`BIOS F.20`, `7.0.0-56-generic`)

| Capability | Evidence Category | Status on `main` | Observed Detail / Caveat |
| --- | --- | --- | --- |
| `system_identity` | Physically observed (1 unit) | `ReadOnly` | DMI product/board/BIOS, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`. |
| `cpu_telemetry` | Physically observed (1 unit) + synthetic delta test | `ReadOnly` | `i7-14650HX`, 24 threads, freq & load averages; `usage_percent` requires 2 `/proc/stat` samples (`null` in 1-shot CLI). `package_temp_c` fix selects `Package id 0` (`48.0 C`) instead of `Core 8` (`42.0 C`). |
| `memory_telemetry` | Physically observed (1 unit) | `ReadOnly` | `/proc/meminfo` (`16,064,544 KiB` total, `11,534,268 KiB` available, swap totals). |
| `gpu_identity` | Physically observed (1 unit) | `ReadOnly` | `RTX 4060 Laptop GPU`, driver `620.85.02`, `P8` via `nvidia-smi`. |
| `gpu_live_metrics` | Physically observed (1 unit, 3 snapshots) | `ReadOnly` | Snap 1 (`P8`): `0%`, `11 / 8188 MiB`, `41.28 C`, `1.79 W`. Snap 2 (`P0`): `0%`, `11 / 8188 MiB`, `40.45 C`, anomalous driver-reported `590.01 W` (not a parser bug; `main` marks state-implausible idle power `> 300 W` at `<= 5%` / `<= 55 C` as unavailable/uncertain with raw value in `gpu.note`). Snap 3 (`P8`): `0%`, `11 / 8188 MiB`, `42.54 C`, `1.87 W`. |
| `battery_telemetry` | Physically observed (1 unit, 3 snapshots) | `ReadOnly` | `BAT1` `Full`, `100%`, `12.799 V`, `68.6 / 83.0 Wh` -> **est. health `~82.65%`** (matches external HP diagnostic `68.59 / 83 WHr`, `82%`). Raw sysfs `cycle_count = 0` disagrees with external HP diagnostic `590` (not verified via Linux); per Linux `sysfs-class-power` ABI, `0` indicates cycle-count info is unavailable, so `main` keeps raw `cycle_count = 0` and displays `Unavailable (raw sysfs: 0 — unconfirmed)`. |
| `hwmon_sensors` | Physically observed (1 unit) | `ReadOnly` | Dynamic scan found `acpitz`, `nvme` (x2), `hp`, `iwlwifi_1`, `coretemp`. Unlabeled `acpitz` `10.0 C` (`temp2_input`) is flagged uncertain. |
| `hp_wmi_module` | Physically observed (1 unit) | `ReadOnly` | `hp_wmi` loaded (untouched). |
| `platform_profile_read` | Physically observed (1 unit) | `ReadOnly` | Modern class interface `/sys/class/platform-profile/platform-profile-0`, `performance` (`low-power`, `balanced`, `performance`). |
| `fan_rpm_read` | Physically observed (1 unit, OHMAN present) | `ReadOnly` | `fan1_input = 2500`, `fan2_input = 2500` (also matched OHMAN's displayed `2500`/`2500 rpm` in a side-by-side `v0.1.0-beta.1` screenshot; [evidence](validation-evidence/8c78-omendeck-ohman-comparison-2027-01-01.png)). Matching displayed values do **not** prove independent physical fan behaviour, RPM range, control, or `hp_wmi`-only isolation. OmenDeck Linux never accesses OHMAN or `/dev/ohman-wmi`. Raw `0` remains `UnverifiedZero`. |
| `pwm_mode_read` | Observed, unresolved | `ObservedUnresolved` | Raw `pwm1_enable = 2` displayed unmodified and uninterpreted (observed once contemporaneously while OHMAN displayed `Auto`; single correlation does not establish firmware semantics). |
| `third_party_ohman_wmi` | Partially reported (presence only) | `PartiallyReported` | `/dev/ohman-wmi` detected via stat only (never opened/called). OHMAN lists `8C78` without a verified checkmark; earlier owner reported >4,800 RPM override externally. |
| `platform_profile_write` | Disabled by safety | `DisabledBySafety` | Helper/Polkit allowlist exists; live writes remain locked off. |
| `fan_control_write` | Disabled by safety | `DisabledBySafety` | Positive RPM readback does **not** authorize fan overrides or custom curves. |
| `raw_ec_access` | Disabled by safety | `DisabledBySafety` | Zero raw EC writes and zero custom DKMS modules. |
| `battery_charge_limit` | Unavailable | `Unavailable` | Not exposed by mainline `hp_wmi` on this snapshot. |
| `keyboard_rgb` | Unavailable | `Unavailable` | No `/sys/class/leds/hp::*` RGB interface observed. |
| `gpu_mux_switch` | Unavailable | `Unavailable` | Not exposed by mainline `hp_wmi` on this snapshot. |

### Synthetic-Only Test Coverage (Not Physical Hardware Proof)

Automated tests in `crates/omendeck-hardware/tests/fixtures_8c78.rs`, `crates/omendeck-diagnostics/tests/report_8c78.rs`, and `crates/omendeck-privileged-helper/src/lib.rs` cover:
- Zero-RPM `8C78` quirk (`UnverifiedZero` never plotted as stopped)
- Multi-sample `/proc/stat` CPU delta calculation
- Missing `cycle_count` -> `None` (`Missing`), malformed -> `None` (`Unavailable`), explicit `"0"` -> `Some(0)` (`SysfsZeroUnconfirmed`), positive -> `Some(n)` (`ReportedPositive`)
- `coretemp` `Package id 0` vs `Core 8` ordering and unlabeled low `acpitz` uncertainty
- Disappearing battery/hwmon devices, malformed/negative/implausible sensors, `nvidia-smi` timeout/partial output
- POSIX symlink-escape rejection, leaf symlink rejection, `chmod 000` permission handling, and report redaction

## Other Hardware

Non-`8C78` HP OMEN / Victus systems and generic Linux machines fall into `HpUnverified` or `GenericUnknown`. Standard read-only `/proc`, `hwmon`, `power_supply`, `platform-profile`, and `nvidia-smi` telemetry works without claiming board-specific verification.

## Criteria Before Enabling Any Write or Fan Control

1. Reproducible RPM/thermal readback across multiple boots and load states on the exact board + BIOS version **without** third-party EC override modules loaded.
2. Explicit allowlist matching both DMI board ID and BIOS version.
3. Documented automatic restore-to-firmware-auto on exit, crash, suspend, and shutdown.
4. Explicit opt-in flag plus Polkit `auth_admin_keep` authorization and thermal failsafe disclosure.
5. Zero bundled unreviewed binary blobs and clean licensing separation.
