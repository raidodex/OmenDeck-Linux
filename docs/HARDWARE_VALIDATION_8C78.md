# Physical Hardware Validation Record — HP OMEN 16-wf1xxx (`8C78`)

This document tracks **evidence-backed physical validation** alongside the safe read-only test checklist for **OmenDeck Linux**. No unredacted diagnostic JSON or tester-identifying material is stored in this repository.

## First Physical Snapshot (`v0.1.0-beta.1`, `2027-01-01T03:55:56Z`, Single Machine)

*(Recorded separately from Snapshot 2 below; existing evidence preserved unchanged.)*

| Field | Observed Value (Redacted) |
| --- | --- |
| Software version / timestamp | `v0.1.0` (`2027-01-01T03:55:56.413Z`, `timestamp_ms: 1798775756413`) |
| DMI product / board | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` (vendor: `HP`) |
| BIOS version | `F.20` |
| OS / Kernel / Arch | `Ubuntu 24.04.5 LTS` / `7.0.0-56-generic` / `x86_64` |
| CPU | `Intel(R) Core(TM) i7-14650HX` (24 logical CPUs, avg freq `1432.0 MHz`, load `0.64 / 0.63 / 0.39`) |
| Memory | `16,064,544 KiB` total (~16 GB class), `11,534,268 KiB` available |
| GPU (`nvidia-smi`) | `NVIDIA GeForce RTX 4060 Laptop GPU`, driver `620.85.02`, `P8`, `0%`, `11 / 8188 MiB`, `41.28 C`, `1.79 W` |
| Battery (`BAT1`) | `Full`, `100%`, `12.81 V`, `0.0 W`, `68.6 / 68.6 Wh` vs `83.0 Wh` design (**est. health ~82.65%**), `cycle_count = 0` (sysfs value) |
| Platform profile | Class interface `/sys/class/platform-profile/platform-profile-0` (`hp-wmi`), current `performance`, choices `low-power`, `balanced`, `performance` |
| `hwmon` (`hp`) | `fan1_input = 2500`, `fan2_input = 2500`, `pwm1_enable = 2` (raw, read-only) |
| `hwmon` (`coretemp`) | `Package id 0` (`temp1_input`) = **`48.0 C`**; `Core 8` (`temp10_input`) = `42.0 C` *(see defect note below)* |
| `hwmon` (`acpitz`) | `temp1_input = 27.8 C` (unlabeled); `temp2_input = 10.0 C` (unlabeled — **marked uncertain**) |
| Modules / nodes | `hp_wmi` loaded; **`/dev/ohman-wmi` present** (stat-only check; never opened or called) |
| Regression fixture | `tests/fixtures/8c78-physical-positive-rpm-bios-f20.json` (minimal, redacted, no serial/UUID/timestamp) |

## Second Physical Snapshot (`v0.1.1-beta.1`, `2027-01-01T09:13:51Z`, Same Machine)

Historical redacted JSON evidence: [8c78-v0.1.1-diagnostic-2027-01-01.json](validation-evidence/8c78-v0.1.1-diagnostic-2027-01-01.json) (audited: `redacted: true`, `product_serial: null`, `product_uuid: null`, zero personal identifiers).

| Field | Observed Value (Redacted) |
| --- | --- |
| Software version / timestamp | `v0.1.1` (`2027-01-01T09:13:51.348Z`, `timestamp_ms: 1798794831348`) |
| Board classification | **`omen8c78_rpm_observed`** (both `identity.classification` and `board_classification`) |
| DMI product / board / BIOS | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` / `F.20` |
| OS / Kernel / Arch | `Ubuntu 24.04.5 LTS` / `7.0.0-56-generic` / `x86_64` |
| CPU | `Intel(R) Core(TM) i7-14650HX` (24 logical CPUs, `usage_percent: null` in 1-shot CLI, avg freq `1322.2 MHz`, load `0.91 / 0.61 / 2.12`) |
| CPU package temp (`coretemp`) | **`46.0 C`** (`temp1_input` / `Package id 0`; `Core 8` was `39.0 C` — **fix confirmed on physical `8C78`**) |
| Memory | `16,064,544 KiB` total, `10,789,316 KiB` available (`32.8%` used at CLI capture; `31.6%` in GUI screenshot) |
| GPU (`nvidia-smi`) | `NVIDIA GeForce RTX 4060 Laptop GPU`, driver `620.85.02`, **`P0`**, `0.0%`, `11 / 8188 MiB`, `40.45 C`, **`power_draw_w: 590.01`** *(anomalous — see investigation below)* |
| Battery (`BAT1`) | `Full`, `100%`, `12.801 V`, `0.0 W`, `68.6 / 68.6 Wh` vs `83.0 Wh` design (**est. health `82.65%`**), `cycle_count = 0` (sysfs) |
| Platform profile | Class interface `/sys/class/platform-profile/platform-profile-0` (`hp-wmi`), `performance` (`low-power`, `balanced`, `performance`) |
| `hwmon` (`hp`) | `fan1_input = 2500`, `fan2_input = 2500` (read-only), `pwm1_enable = 2` (raw, unresolved) |
| `hwmon` (`acpitz`) | `temp1_input = 27.8 C` (unlabeled); `temp2_input = 10.0 C` (`quality_note` present — **confirmed on physical `8C78`**) |
| Modules / nodes | `hp_wmi` loaded; **`/dev/ohman-wmi` present** (stat-only; never opened or called) |

### Actual `v0.1.1-beta.1` GUI Screenshots (Metadata-Stripped)

Both PNGs were visually inspected for personal information (none present) and had `tEXt` metadata chunks (`Software`, `Creation Time` / local timezone) stripped without altering pixels.

![OmenDeck Linux v0.1.1 Overview view on HP OMEN 8C78 showing live 1.0% CPU usage and corrected classification](validation-evidence/8c78-v0.1.1-overview-2027-01-01.png)

![OmenDeck Linux v0.1.1 Cooling view on HP OMEN 8C78 showing both 2500 RPM read-only readings and disabled custom fan curves](validation-evidence/8c78-v0.1.1-cooling-2027-01-01.png)

- **Overview (`8c78-v0.1.1-overview-2027-01-01.png`):** Shows `Board 8C78 — HP OMEN 16-wf1xxx (8C78 — Read-Only Fan RPM Observed; Control Disabled)`, `CPU Usage: 1.0%` (live sparkline populated after poll #2+), and `Memory Used: 31.6%`.
- **Cooling (`8c78-v0.1.1-cooling-2027-01-01.png`):** Shows `hp / fan1_input: 2500 RPM`, `hp / fan2_input: 2500 RPM`, `hp / pwm1_enable: Raw value: 2 (Observed, unresolved — untouched)`, a mostly flat sparkline around `2500` RPM with one brief slight upward blip (exact value not displayed), and **`Custom Fan Curves (Disabled by Safety Policy in v0.1)`** remaining disabled.
- **CPU usage semantics (`null` vs `1.0%`):** Single-shot `omendeck-linux doctor` runs take only one `/proc/stat` sample, so `cpu.usage_percent` stays `null` (never converted to `0%`). The live GTK4 worker samples continuously and displays `1.0%` after the second sample completes.

### Anomalous GPU Power Investigation (`power_draw_w = 590.01` at `P0` / `0%` / `40.45 C`)

- **Command & parsing audit (`crates/omendeck-hardware/src/gpu.rs`):** `nvidia-smi` is invoked with `--query-gpu=name,driver_version,pstate,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw --format=csv,noheader,nounits` (watts directly; zero scaling or unit conversion). Columns 3–6 align cleanly (`0%`, `11 MiB`, `8188 MiB`, `40.45 C`), and Snapshot 1 from the exact same laptop and driver (`620.85.02`, `P8`) parsed cleanly as `1.79 W`.
- **Root-cause finding:** This is **not** a CSV parser or unit-conversion bug — it is a driver/firmware-reported `nvidia-smi` `power.draw` anomaly (observed in `P0` while utilization was `0%`, VRAM was `11 MiB`, and temperature was `40.45 C`; cannot be independently interpreted from a single snapshot). Previously, `gpu.rs` only applied a `0.0..=1000.0 W` bound, so `590.01 W` passed silently with `note: null`.
- **Fix applied for `v0.1.2-beta.1`:** `gpu.rs` now treats `power.draw` as **`None` (unavailable/uncertain)** with an explicit `gpu.note` preserving the raw driver-reported wattage when either (a) outside `0–1000 W` / malformed, or (b) **`> 300 W` while utilization `<= 5%` and temperature `<= 55 C`**. Values are **never silently clamped or corrected**, legitimate high-load desktop wattages (e.g., `500 W` at `98%` / `78 C`) stay intact, and `omendeck-diagnostics` plain output now displays `power Unavailable` + `GPU note:` consistently with the GUI.
- **Presence caveat across snapshots:** Snapshot 1 (`v0.1.0`), Snapshot 2 (`v0.1.1`), and Snapshot 3 (`v0.1.2`) were captured on the same single `8C78` machine while **`/dev/ohman-wmi` was present**; independent `hp_wmi`-only fan verification is not claimed.

## Third Physical Snapshot (`v0.1.2-beta.1`, `2027-01-01T10:56:37Z`, Same Machine)

Historical redacted JSON evidence: [8c78-v0.1.2-diagnostic-2027-01-01.json](validation-evidence/8c78-v0.1.2-diagnostic-2027-01-01.json) (`redacted: true`, `product_serial: null`, `product_uuid: null`, zero personal identifiers).

| Field | Observed Value (Redacted) |
| --- | --- |
| Software version / timestamp | `v0.1.2` (`2027-01-01T10:56:37.490Z`, `timestamp_ms: 1798800997490`) |
| Board classification | **`omen8c78_rpm_observed`** |
| DMI product / board / BIOS | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` / `F.20` |
| OS / Kernel / Arch | `Ubuntu 24.04.5 LTS` / `7.0.0-56-generic` / `x86_64` |
| CPU | `Intel(R) Core(TM) i7-14650HX` (24 logical CPUs, `usage_percent: null` in 1-shot CLI vs `1.2%` in live GUI, avg freq `1436.2 MHz`, load `1.0 / 1.04 / 1.06`) |
| CPU package temp (`coretemp`) | **`49.0 C`** (`temp1_input` / `Package id 0`) |
| Memory | `16,064,544 KiB` total, `11,387,788 KiB` available (`29.1%` used at CLI capture; `28.8%` in GUI screenshot) |
| GPU (`nvidia-smi`) | `NVIDIA GeForce RTX 4060 Laptop GPU`, driver `620.85.02`, **`P8`**, `0.0%`, `11 / 8188 MiB`, **`42.54 C`**, **`1.87 W`** (`note: null`; GUI screenshot shows `0% / 43 C / 1.9 W`) |
| Battery (`BAT1`) | `Full`, `100%`, `12.799 V`, `0.0 W`, `68.6 / 68.6 Wh` vs `83.0 Wh` design (**est. health `82.65%`**), **`cycle_count = 0`** (raw sysfs — see comparison below) |
| Platform profile | Class interface `/sys/class/platform-profile/platform-profile-0` (`hp-wmi`), `performance` (`low-power`, `balanced`, `performance`) |
| `hwmon` (`hp`) | `fan1_input = 2500`, `fan2_input = 2500` (read-only), `pwm1_enable = 2` (raw, unresolved) |
| `hwmon` (`acpitz`) | `temp1_input = 27.8 C` (unlabeled); `temp2_input = 10.0 C` (`quality_note` present) |
| Modules / nodes | `hp_wmi` loaded; **`/dev/ohman-wmi` present** (stat-only; never opened or called) |

### Actual `v0.1.2-beta.1` GUI Screenshots (Metadata-Stripped)

All five PNGs were visually checked for personal information (none present) and stripped of PNG `tEXt` metadata (`Software`, `Creation Time`) without modifying pixels.

![OmenDeck Linux v0.1.2 Overview view on HP OMEN 8C78](validation-evidence/8c78-v0.1.2-overview-2027-01-01.png)

![OmenDeck Linux v0.1.2 Cooling view on HP OMEN 8C78](validation-evidence/8c78-v0.1.2-cooling-2027-01-01.png)

![OmenDeck Linux v0.1.2 Battery view on HP OMEN 8C78 showing Cycles (sysfs): 0 prior to fix](validation-evidence/8c78-v0.1.2-battery-2027-01-01.png)

![OmenDeck Linux v0.1.2 GPU view on HP OMEN 8C78 showing P8 43 C 1.9 W](validation-evidence/8c78-v0.1.2-gpu-2027-01-01.png)

![OmenDeck Linux v0.1.2 Hardware view on HP OMEN 8C78](validation-evidence/8c78-v0.1.2-hardware-2027-01-01.png)

### Battery Comparison & Cycle-Count Discrepancy (`BAT1` vs External HP Diagnostics)

The contributor also photographed the external HP battery diagnostic screen (`Current version: 10.7.3.0`, displayed timestamp `2027-01-01 10:58:57`). Before committing [8c78-v0.1.2-hp-battery-diag-redacted-2027-01-01.png](validation-evidence/8c78-v0.1.2-hp-battery-diag-redacted-2027-01-01.png), both the **Serial Number** and **CT Number** values were irreversibly overwritten with opaque black pixels and all JPEG/JFIF/ICC metadata was stripped (saved losslessly as PNG). The unredacted original is kept private and is never committed.

![Redacted external HP battery diagnostic screen for HP OMEN 8C78 showing Cycle Count 590](validation-evidence/8c78-v0.1.2-hp-battery-diag-redacted-2027-01-01.png)

| Metric | OmenDeck Linux `v0.1.2` (`/sys/class/power_supply/BAT1`) | External HP Battery Diagnostic (`v10.7.3.0`) | Agreement |
| --- | --- | --- | --- |
| Charge / status | `100%`, `Full` | `68.59 WHr (100%)`, `AC Power: Yes` | Agrees |
| Current / power | `0.0 W` | `0 mA` | Agrees |
| Terminal voltage | `12.799 V` | `12799 mV` | Exact match |
| Design capacity | `83.0 Wh` | `83 WHr` | Agrees |
| Full charge capacity | `68.6 Wh` | `68.59 WHr` | Agrees |
| Estimated health | `82.65%` (`82.7%` in GUI) | `82%` (integer display) | Agrees |
| Battery temperature | *(not exposed in current view)* | `29°C` | External only |
| Adaptive Battery Optimizer | *(not exposed)* | `Enabled/Activated` | External only |
| **Cycle count** | **`0`** (raw `cycle_count` sysfs value) | **`590`** | **Disagrees** |

#### Cycle-Count Investigation Findings

- **Exact `battery.rs` behaviour:** `battery.rs` reads `/sys/class/power_supply/BAT1/cycle_count` directly via `SafeSysfs::read_trimmed`. It did **not** fabricate `0` from a missing file (missing files return `None`) or parse failure; sysfs itself returned `"0"`.
- **Upstream Linux kernel ABI (`Documentation/ABI/testing/sysfs-class-power`):** Defines `/sys/class/power_supply/<supply_name>/cycle_count` valid values as:
  - `Integer > 0`: representing full cycles
  - **`Integer = 0`: `cycle_count info is not available`**
- **Upstream driver path:**
  - `drivers/acpi/battery.c` populates `battery->cycle_count` from ACPI `_BIX` (`extended_info_offsets`) and returns `val->intval = battery->cycle_count` directly for `POWER_SUPPLY_PROP_CYCLE_COUNT` (unlike voltage/current properties, it does not map `ACPI_BATTERY_VALUE_UNKNOWN` to `-ENODEV`).
  - `drivers/platform/x86/hp/hp-wmi.c` exposes `POWER_SUPPLY_PROP_CHARGE_BEHAVIOUR` only; it does **not** expose any documented `cycle_count` sysfs interface.
- **Root-cause boundary (no guessing):** Because `_BIX` / `acpidump` output was not collected on this unit, it is **not established** whether the BIOS `_BIX` method itself returns `0` or whether HP diagnostics queries a separate firmware/EC metric unavailable through standard ACPI `_BIX`. OmenDeck Linux does **not** read undocumented EC/WMI interfaces, does **not** add OHMAN integration, and **never** replaces raw `0` with `590`.
- **Independent verification caveat:** The HP-reported `590` cycle count has **not** been independently verified through Linux.
- **Post-`v0.1.2-beta.1` fix on `main`:** The `v0.1.2-beta.1` Battery screenshot showed `Cycles (sysfs): 0`, risking implying zero physical cycles. `BatteryInfo` now preserves the raw integer (`cycle_count: 0`) alongside `cycle_count_status` (`reported_positive`, `sysfs_zero_unconfirmed`, `missing`, `unavailable`) and displays **`Cycles: Unavailable (raw sysfs: 0 — unconfirmed)`** plus an explanatory note (noting the single-unit `8C78` HP diagnostic `590` comparison only on `8C78`). Positive values stay labeled `sysfs`, missing files stay `Unavailable (missing sysfs attribute)`, and zero values are **not** globally labeled invalid hardware across other models.

### Scope & Caveats

- **Single machine, single snapshot:** Do **not** generalize these observations to all HP OMEN 16-wf1xxx / `8C78` units, other BIOS versions, or other kernels.
- **`/dev/ohman-wmi` presence caveat:** Because `/dev/ohman-wmi` existed on the tester's system during this snapshot, OmenDeck Linux **cannot** isolate whether `hp_wmi` alone produced the `2500 RPM` readback or whether OHMAN influenced EC state. A clean-boot test without OHMAN loaded is still required.
- **Four distinct fan statements:**
  1. **Fan RPM telemetry observed:** **Yes** (one physical snapshot: `2500` / `2500` RPM, read-only).
  2. **Fan control verified:** **No** (disabled by safety policy).
  3. **Custom fan curves verified:** **No** (disabled by safety policy).
  4. **PWM mode interpreted:** **No** (`pwm1_enable = 2` remains raw/unresolved).

### Data-Quality Findings Resolved on `main` (Post-`v0.1.0-beta.1`)

1. **`cpu.package_temp_c` ordering defect:** The `v0.1.0` binary picked `42.0 C` (`temp10_input` / `Core 8`) because unsorted directory traversal hit `temp10_input` before `temp1_input` (`Package id 0` = `48.0 C`). `hwmon.rs` now prioritizes `Package id 0` / `Tctl` / `Tdie` over individual core sensors.
2. **Board classification refinement:** `8C78` now refines from `omen8c78_unresolved_fan` to **`omen8c78_rpm_observed`** only when positive plausible `hp` `fan*_input` RPM is actually observed. Raw `0` on `8C78` still stays `UnverifiedZero` (`omen8c78_unresolved_fan` when no positive RPM exists).
3. **`cpu.usage_percent = null`:** Expected on a single-shot CLI `doctor` call because CPU utilization requires two `/proc/stat` samples. The GTK4 worker polls continuously and computes usage from poll #2 onward; the GUI displays `Pending second sample` rather than `0%`.
4. **Uncertain `acpitz` reading (`10.0 C`):** Unlabeled `acpitz` readings below `20 C` are preserved as raw data but annotated as uncertain rather than confirmed component temperatures.
5. **Battery `cycle_count = 0` & health estimate:** `battery.rs` uses `Option<u32>` so missing files become `None`, never `0`. The reported `0` came directly from `/sys/class/power_supply/BAT1/cycle_count` (firmware may still expose `0` when cycle tracking is unsupported or reset). Health (`68.6 / 83.0 × 100 ≈ 82.65%`) is explicitly labeled as an **estimate**.

## Contemporaneous Cross-Application Comparison (`OmenDeck Linux` vs `OHMAN`)

The original `8C78` contributor (`@Theclasspro1`) supplied a side-by-side screenshot showing **OmenDeck Linux** (`Cooling` view, `v0.1.0-beta.1` UI text) and **OHMAN** (`Performance` view) open simultaneously on the same machine. Before storing [8c78-omendeck-ohman-comparison-2027-01-01.png](validation-evidence/8c78-omendeck-ohman-comparison-2027-01-01.png), the image was visually audited for personal data (no usernames, hostnames, serials, UUIDs, notifications, or account details) and PNG `tEXt` metadata chunks (`Software`, `Creation Time` / local timezone) were stripped without altering image pixels.

![Side-by-side comparison of OmenDeck Linux Cooling view and OHMAN Performance view on HP OMEN 8C78](validation-evidence/8c78-omendeck-ohman-comparison-2027-01-01.png)

| Observation | Visibly Shown in OmenDeck Linux (`Cooling` view) | Visibly Shown in OHMAN (`Performance` view) | Tester-Reported Matching Reading |
| --- | --- | --- | --- |
| CPU temperature | *(not rendered in `Cooling` tab)* | `49°C` (top bar also shows `49`) | `49°C` |
| GPU temperature | *(not rendered in `Cooling` tab)* | `41°C` | `41°C` |
| Fan 1 / CPU fan | `hp / fan1_input`: **`2500 RPM`** | `CPU fan`: **`2500 rpm`** | `2500 RPM` |
| Fan 2 / GPU fan | `hp / fan2_input`: **`2500 RPM`** | `GPU fan`: **`2500 rpm`** | `2500 RPM` |
| Fan mode / `pwm1_enable` | `hp / pwm1_enable`: **`2`** (`Observed, unresolved — untouched`) | Fans: **`Auto`** | OHMAN showed `Auto` |
| Platform profile | *(not shown in `Cooling` tab)* | `Performance` | — |
| OHMAN verification banner | — | `"You're the first to try this on your laptop... we'll mark it verified."` | Confirms OHMAN itself has not marked `8C78` verified |

### Strict Interpretive Boundaries

- **Matching displayed values ≠ independently verified physical fan behaviour:** Two userspace apps displaying `2500 RPM` at the same moment shows contemporaneous agreement between their displayed readouts, **not** independent verification of physical rotor speed, fan RPM range, load response, or safe fan control. Both UIs may reflect the same underlying firmware/kernel telemetry path.
- **No `OmenDeck` → `OHMAN` dependency:** OmenDeck Linux **never** opens, queries, calls, or depends on OHMAN or `/dev/ohman-wmi`. It reads only upstream Linux interfaces (`/sys/class/hwmon/*`, `/sys/class/platform-profile/*`, `/proc/*`, `/sys/class/power_supply/*`, and optional read-only `nvidia-smi`).
- **`/dev/ohman-wmi` caveat preserved:** Because OHMAN was actively running during this comparison, independent `hp_wmi`-only fan RPM verification remains **unestablished**.
- **`pwm1_enable = 2` remains unresolved:** OHMAN displaying `Auto` at the same time `hp / pwm1_enable` reads `2` is recorded strictly as a single-snapshot correlation, **not** authoritative proof of `pwm1_enable` semantics across `8C78` BIOS/kernel revisions.
- **All hardware writes remain disabled:** Fan control, custom curves, `platform_profile` writes, and raw EC access remain `DisabledBySafety`. Note the screenshot shows `v0.1.0-beta.1` UI text (`Custom Fan Curves (Disabled — Unverified RPM)`); the `v0.1.1-beta.1` GUI check (including `Package id 0` in `Hardware` and `Est. Health` in `Battery`) is still pending.

## Remaining Physical Validation Needed

1. Clean boot **without** `/dev/ohman-wmi` loaded to confirm `hp_wmi`-only fan RPM readback across idle and load states.
2. Multi-sample sustained load run (idle, medium, high load) verifying whether `fan1_input` and `fan2_input` track real speed changes across distinct RPM values.
3. Independent BIOS/kernel comparison to resolve the contrast with the earlier `fan1_input=0` / `fan2_input=0` report.
4. Interactive GTK4 GUI check on physical Wayland **and** X11 sessions (all 8 views, live poll #2 CPU chart, battery estimate label, uncertain `acpitz` display, settings persistence).
5. Separate opt-in physical test plan before ever enabling `platform_profile` writes via `omendeck-privileged-helper` + Polkit.

## Step-by-Step Read-Only Checklist (For Additional Testers)

1. **Install `.deb` (`0.1.3` beta):**
   ```bash
   sha256sum -c SHA256SUMS.txt
   sudo apt-get install -y ./omendeck-linux_0.1.3_amd64.deb
   ```
   Confirm `systemctl is-enabled omendeck-helper.service || true` prints `disabled` or `not-found`.
2. **Hardware Identification (CLI, no `sudo`):**
   ```bash
   omendeck-linux status
   omendeck-linux doctor --redact
   omendeck-linux profile get
   omendeck-linux capabilities --json
   ```
3. **Confirm Safety Refusal (no hardware change):**
   ```bash
   omendeck-linux profile set balanced
   ```
   Must exit `1` explaining live writes are disabled in `v0.1`.
4. **Redacted Export (check before sharing):**
   ```bash
   omendeck-linux doctor --json --redact > omendeck-8c78-report.json
   ```
   Verify no serial number, UUID, `/home/<username>`, or MAC address appears.
5. **GTK4 Desktop UI (`omendeck-linux-gui`, no `sudo`):**
   Step through `Ctrl+1`..`Ctrl+8`, confirm CPU chart populates after poll #2, confirm Cooling shows read-only RPM (or `UnverifiedZero` on raw `0`) with fan control disabled, and confirm clean exit with `Ctrl+Q`.
6. **Clean Uninstall:**
   ```bash
   sudo apt-get purge -y omendeck-linux
   ```
