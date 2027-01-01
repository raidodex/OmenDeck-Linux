# OmenDeck Linux `v0.1.2-beta.1` | Consolidated Physical Validation & GPU Telemetry Update

> **Pre-release (`0.1.2`, Ubuntu 24.04 LTS `amd64`):** Consolidates every change merged on `main` since `v0.1.1-beta.1`, including default CLI diagnostic redaction, anomalous idle NVIDIA GPU power detection, generalized non-`8C78` capability messages, multi-board validation infrastructure, and the second physical HP OMEN `8C78` evidence snapshot. **Read-only-first:** all hardware write controls remain disabled. Earlier betas (`v0.1.0-beta.1`, `v0.1.1-beta.1`) remain untouched.

## Quick Install & Verify (Ubuntu 24.04 LTS)

```bash
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.2-beta.1/omendeck-linux_0.1.2_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.2-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
sudo apt install ./omendeck-linux_0.1.2_amd64.deb
```

Launch **OmenDeck Linux** from your application menu or run `omendeck-linux-gui` (do **not** run as root). Full validation instructions are in [docs/BETA_TESTING.md](https://github.com/raidodex/OmenDeck-Linux/blob/main/docs/BETA_TESTING.md).

## What Changed Since `v0.1.1-beta.1`

- **GPU power plausibility detection & consistent GUI/CLI reporting:**
  - Investigated the anomalous `power_draw_w: 590.01` reading reported by `nvidia-smi` (`P0`, `0%`, `11 MiB`, `40.45 C`) in the second physical `8C78` snapshot (`v0.1.1-beta.1`). Confirmed it is **not** a CSV parser or unit-conversion bug.
  - Marks `power_draw_w` as **`None` (`Unavailable`)** — never silently clamping or inventing a wattage — when driver-reported `power.draw` is malformed, outside `0–1000 W`, or **`> 300 W` while utilization `<= 5%` and temperature `<= 55 C`**.
  - Preserves the raw driver-reported wattage in `gpu.note` and displays it consistently across both the GTK4 **GPU** view (`Unavailable` + `Note`) and plain-text `omendeck-linux doctor` (`power Unavailable` + `GPU note:`).
  - Preserves normal laptop idle readings (e.g., `1.79 W`), legitimate loaded desktop readings (e.g., `500 W` at `98%` / `78 C`), and high wattages when state context (`util`/`temp`) is missing.
- **Default CLI diagnostic redaction:** `omendeck-linux doctor` now redacts serial numbers, UUIDs, `/home/<user>` segments, and standalone MAC tokens **by default** (`--redact` remains accepted for compatibility; `--unredacted` is an explicit opt-out conflicting with `--redact`).
- **Generalized non-`8C78` capability messages:** Removed hardcoded `8C78` references from capability/refusal messages emitted on other HP OMEN, Victus, and generic systems, and fixed descriptions when optional `battery_charge_mode`, `gpu_mux_mode`, or `hp::*` paths are detected (keeping all write operations `DisabledBySafety` / read-only).
- **Hardware validation & contributor infrastructure:** Added [docs/HARDWARE_COMPATIBILITY_MATRIX.md](https://github.com/raidodex/OmenDeck-Linux/blob/main/docs/HARDWARE_COMPATIBILITY_MATRIX.md), [docs/HARDWARE_VALIDATION_PROTOCOL.md](https://github.com/raidodex/OmenDeck-Linux/blob/main/docs/HARDWARE_VALIDATION_PROTOCOL.md), [docs/HARDWARE_REPORT_TEMPLATE.md](https://github.com/raidodex/OmenDeck-Linux/blob/main/docs/HARDWARE_REPORT_TEMPLATE.md), `.github/ISSUE_TEMPLATE/hardware_compatibility.yml`, updated `CONTRIBUTING.md`, and added [CONTRIBUTORS.md](https://github.com/raidodex/OmenDeck-Linux/blob/main/CONTRIBUTORS.md) acknowledging `@Theclasspro1`.
- **Expanded automated tests:** Added reusable multi-board synthetic fixtures (`fixtures_multiboard.rs`, incl. POSIX `chmod 000` and `hp::kbd_backlight`), CLI default-redaction test (`doctor_redaction.rs`), GPU anomaly unit & snapshot tests (`gpu.rs`, `fixtures_8c78.rs`), and plain-text GPU-note test (`report_8c78.rs`).
- **Recorded physical `8C78` evidence (no personal data):** Added the `v0.1.0` OHMAN side-by-side comparison screenshot plus the `v0.1.1` redacted diagnostic JSON, `Overview` screenshot (`CPU Usage: 1.0%`), and `Cooling` screenshot (`2500` / `2500 RPM`, disabled custom curves) under `docs/validation-evidence/` with PNG `tEXt` metadata stripped.

## Physical `8C78` Evidence Summary & Explicit Disclosure

Two physical diagnostic snapshots exist so far — **both collected on the same single machine** (`OMEN by HP Gaming Laptop 16-wf1xxx`, board `8C78`, BIOS `F.20`, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`, `i7-14650HX`, `RTX 4060 Laptop GPU` driver `620.85.02`) **with `/dev/ohman-wmi` present**:

| Snapshot | Software Version / UTC Time | Key Observations |
| --- | --- | --- |
| Snapshot 1 | `v0.1.0` (`2027-01-01T03:55:56Z`) | `P8` / `1.79 W`, `fan1_input = 2500`, `fan2_input = 2500`, `pwm1_enable = 2`, `Package id 0 = 48.0 C` (bug picked `Core 8` `42.0 C`), `BAT1` est. health `82.65%`, `/dev/ohman-wmi` present. |
| Snapshot 2 | `v0.1.1` (`2027-01-01T09:13:51Z`) | `omen8c78_rpm_observed`, `Package id 0 = 46.0 C`, `cpu.usage_percent: null` in 1-shot CLI vs `1.0%` in live Overview GUI, `acpitz` `10.0 C` flagged uncertain, `fan1_input = 2500`, `fan2_input = 2500`, `pwm1_enable = 2`, `P0` / `0%` / `40.45 C` with anomalous `590.01 W` `power.draw`, `/dev/ohman-wmi` present. |

> [!WARNING]
> **Evidence limits:**
> - **Both physical snapshots were collected while `/dev/ohman-wmi` was present.** Independent `hp_wmi`-only fan RPM verification is **not** claimed. OmenDeck Linux never opens, calls, or depends on `/dev/ohman-wmi`.
> - **Do not generalize beyond one laptop.** All other HP OMEN and Victus board IDs remain `Not tested`.
> - Positive `2500 / 2500` RPM readouts do **not** verify fan control, custom fan curves, RPM range, load response, or `pwm1_enable = 2` semantics.

## Safety Boundaries (Unchanged)

- **Fan-control writes & custom fan curves:** `DisabledBySafety`
- **Platform-profile writes:** `DisabledBySafety` (`omendeck-linux profile set` exits nonzero; `omendeck-helper.service` stays installed disabled)
- **Raw EC / WMI mailbox access:** `DisabledBySafety`
- **`pwm1_enable = 2`:** `ObservedUnresolved` (uninterpreted and unmodified)
- **`/dev/ohman-wmi`:** `stat`-only presence detection (never opened or called)
- **Custom DKMS modules / root GUI:** None

## Remaining Physical Validation Gaps

1. Independent `hp_wmi`-only fan RPM readback (without `/dev/ohman-wmi` present).
2. Live fan RPM range across idle and sustained load states, and resolution of the earlier raw-`0` `8C78` report divergence.
3. Physical `v0.1.2-beta.1` screenshots of remaining tabs (`GPU`, `Battery`, `Hardware`, `Diagnostics`, `Settings`) and explicit Wayland/X11 session identification.
4. Reports from additional HP OMEN and Victus board IDs via the new GitHub Hardware Compatibility issue template.
