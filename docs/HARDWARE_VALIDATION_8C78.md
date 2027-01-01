# Physical Hardware Validation Record — HP OMEN 16-wf1xxx (`8C78`)

This document tracks **evidence-backed physical validation** alongside the safe read-only test checklist for **OmenDeck Linux**. No raw diagnostic JSON or tester-identifying material is stored in this repository.

## First Physical Snapshot (`v0.1.0-beta.1`, Single Machine)

| Field | Observed Value (Redacted) |
| --- | --- |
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

1. **Install `.deb` (`0.1.1` beta candidate):**
   ```bash
   sha256sum -c SHA256SUMS.txt
   sudo apt-get install -y ./omendeck-linux_0.1.1_amd64.deb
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
