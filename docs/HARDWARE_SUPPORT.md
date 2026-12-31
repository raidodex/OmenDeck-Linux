# Hardware Support Matrix

OmenDeck Linux distinguishes strictly between **evidence directly confirmed from diagnostic output**, **unresolved observations**, **partial owner-reported third-party results**, and **unvalidated controls**. A board listed in upstream Linux `hp-wmi` is not automatically marked fully supported here.

## Initial Target: HP OMEN 16-wf1096TX (`A0EH4PA`, Board `8C78`)

- **DMI product name:** `OMEN by HP Gaming Laptop 16-wf1xxx`
- **DMI board name:** `8C78`
- **CPU:** Intel Core i7-14650HX
- **GPU:** NVIDIA GeForce RTX 4060 Laptop GPU (driver `620.85.02`, observed `pstate: P0`)
- **OS / Kernel observed:** Ubuntu 24.04.5 LTS / `7.0.0-56-generic`
- **Fixture:** `tests/fixtures/8c78-ubuntu-24.04.5-kernel-7.0.0-56.json`

### Bucket A — Confirmed from Supplied Report

| Capability | Observed Value | Status in v0.1 | Source |
| --- | --- | --- | --- |
| DMI product & board identification | `OMEN by HP Gaming Laptop 16-wf1xxx` / `8C78` | `SupportedUnverified` (live app pending) | `/sys/class/dmi/id/*` |
| OS & kernel release | Ubuntu 24.04.5 LTS / `7.0.0-56-generic` | `SupportedUnverified` | `/etc/os-release`, `/proc/version` |
| `hp_wmi` kernel module loaded | Loaded | `SupportedUnverified` | `/proc/modules` / `/sys/module/hp_wmi` |
| `platform_profile` readable choices | `low-power balanced performance` | `ReadOnly` (read verified in report) | Legacy ACPI `platform_profile_choices` |
| `platform_profile` current value | `performance` | `ReadOnly` | Legacy ACPI `platform_profile` |
| `hwmon` device named `hp` present | `name = hp` | `SupportedUnverified` | `/sys/class/hwmon/*/name` |
| `nvidia-smi` identity & P-state | RTX 4060 Laptop GPU, driver `620.85.02`, `P0` | `ReadOnly` | `nvidia-smi` |

### Bucket B — Observed but Unresolved (Do Not Assume)

| Interface | Observed Value | Why Unresolved | OmenDeck Linux Behavior |
| --- | --- | --- | --- |
| `fan1_input` / `fan2_input` | `0` / `0` | Owner reports *"The fan can't be read. HP firmware doesn't allow reading EC."* Upstream commit `fb146a38cb11` separately reports readable RPMs on another `8C78` unit. Cause of divergence is unresolved. | Classified **`ObservedUnresolved` / `FanReading::UnverifiedZero`**. Never labeled "0 RPM (Stopped)". Excluded from charts, alerts, and curves. |
| `pwm1_enable` | `2` | Upstream `hwmon` docs map `2` to automatic mode on conforming drivers, and OHMAN expects `pwm1_enable=2`, but OmenDeck Linux has not independently verified `pwm1_enable` semantics on this firmware revision. | Displayed raw (`2`) as **`ObservedUnresolved`**. Never modified automatically. |

### Bucket C — Not Validated in v0.1

| Capability | Status | Reason |
| --- | --- | --- |
| `platform_profile` write switching | `DisabledBySafety` in live v0.1 CLI/UI | Helper allowlist & Polkit policy are implemented, but real writes on `8C78` have not been tested physically. |
| Manual fan curves / max-fan toggle (`pwm1_enable=0`) | `DisabledBySafety` | Fan RPM feedback is unverified and automatic EC/PWM overrides carry thermal risk. |
| Raw EC register read/write | `DisabledBySafety` | Excluded from v0.1 by design (no custom driver / no raw EC writes). |
| Battery health, power draw, cycle count | `Unavailable` (no sample in `8C78` report) | Not present in original diagnostic; dynamic discovery works when `/sys/class/power_supply/BAT*` exists. |
| GPU utilization, VRAM, temperature, watts | `Unavailable` (no sample in `8C78` report) | Original report captured only name, driver, and P-state. Never guessed from `P0`. |
| Keyboard RGB lighting | `Unavailable` | No `/sys/class/leds` RGB data supplied for `8C78`. |
| GPU MUX switch | `Unavailable` | Requires BIOS/driver interface not confirmed in upstream `hp_wmi` for `8C78`. |
| Battery charge limit | `Unavailable` | Not exposed by mainline `hp_wmi` without out-of-tree patches. |
| Power draw / CPU package temp | `Unavailable` (no sample in `8C78` report) | Discovered dynamically when `coretemp`, `k10temp`, or `powercap` exist. |

### Partial Owner-Reported Evidence: OHMAN

The `8C78` owner reported using third-party **OHMAN** (`P4R1H/ohman`) to override the EC so fans spin above 4,800 RPM. This is recorded strictly as **`PartiallyReported`**:
- OHMAN's public `docs/laptops.md` lists `8C78` **without** a confirmed verification checkmark (`✓`).
- A single owner report of >4,800 RPM override does **not** verify safe fan RPM reading, thermal profiles, keyboard lighting, or long-term firmware compatibility.
- OmenDeck Linux **detects** `/dev/ohman-wmi` read-only (presence only, never opening or sending ioctls) so diagnostics can note when a third-party override driver may be active alongside `hp_wmi`.

## Other Hardware

Non-`8C78` HP OMEN / Victus systems and generic Linux machines fall into `BoardClassification::HpUnverified` or `GenericUnknown`. OmenDeck Linux still exposes standard read-only `/proc`, `hwmon`, `power_supply`, `platform-profile`, and `nvidia-smi` telemetry cleanly without claiming model-specific support.

## Criteria for Future Experimental EC / Fan Control

Before OmenDeck Linux enables any fan override or EC-backed control on `8C78` (or any board):
1. Reproducible thermal/RPM readback verified independently across at least two boots and load states on the exact firmware version.
2. Explicit kernel/firmware revision allowlist matching both DMI board name and BIOS version.
3. Documented automatic restore-to-firmware-auto (`pwm1_enable=2` or equivalent) on crash, exit, suspend, and shutdown.
4. Explicit opt-in flag plus Polkit `auth_admin_keep` authorization and full thermal failsafe disclosure.
5. Zero bundled unreviewed binary blobs and clean licensing separation.
