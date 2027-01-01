# Troubleshooting

## `fan1_input` / `fan2_input` on `8C78`: `0` vs Positive RPM

On **HP OMEN 16-wf1xxx (`8C78`)** running Ubuntu `24.04.5 LTS` / kernel `7.0.0-56-generic`:
- An earlier report recorded `fan1_input = 0`, `fan2_input = 0`, and `pwm1_enable = 2`, while the owner reported HP firmware did not allow EC fan reads. OmenDeck Linux still marks raw `0` on `8C78` as **`Unverified (raw 0 — not confirmed stopped)`** (`UnverifiedZero`) so you are never misled into thinking your fans stopped.
- The first physical `v0.1.0-beta.1` diagnostic snapshot (BIOS `F.20`, with `/dev/ohman-wmi` also present) reported **`fan1_input = 2500`** and **`fan2_input = 2500`** (`omen8c78_rpm_observed`). Those readings are displayed read-only; fan control and custom curves remain disabled, and `pwm1_enable = 2` remains unresolved.

Check raw values directly (read-only):

```bash
grep . /sys/class/hwmon/*/name
grep . /sys/class/hwmon/*/fan*_input 2>/dev/null || true
```

## CPU Usage Shows `null` / `Pending second sample`

Single-shot `omendeck-linux doctor` runs take only one `/proc/stat` sample, so `cpu.usage_percent` is intentionally `null` rather than a fake `0%`. The GTK4 app polls continuously and populates CPU utilization on the second sample.

## Unlabeled `acpitz` Sensor Reads `10 C` (Marked Uncertain)

Some ACPI thermal zones report unlabeled low values (for example `hwmon1/temp2_input = 10000`, i.e., `10.0 C`). OmenDeck Linux keeps the raw sensor value visible for transparency but flags unlabeled `acpitz` readings below `20 C` as **uncertain** rather than confirmed component temperatures.

## Battery `cycle_count` Shows `0` & Health Is an Estimate

`cycle_count` is read directly from `/sys/class/power_supply/BAT*/cycle_count` as an optional integer — a missing file reports `Unavailable (missing sysfs attribute)` (`null`), never `0`. Per the Linux kernel `sysfs-class-power` ABI, `0` means `cycle_count` info is not available (not confirmed zero physical cycles). OmenDeck Linux preserves raw `0` in JSON and displays `Unavailable (raw sysfs: 0 — unconfirmed)` along with a note (on one HP `8C78` BIOS `F.20` unit, external HP diagnostics reported `590` cycles while sysfs returned `0`; `590` has not been independently verified via Linux). Health percentage (`energy_full / energy_full_design`) is always labeled as an **estimate**.

## `cpu.package_temp_c` in `v0.1.0-beta.1` Showed a Core Temp (`42 C`)

On `v0.1.0-beta.1`, unsorted `readdir` could cause `coretemp` `temp10_input` (`Core 8`, `42.0 C`) to be picked before `temp1_input` (`Package id 0`, `48.0 C`). Fixed on `main` post-`v0.1.0-beta.1` so `Package id 0` / `Tctl` / `Tdie` always take priority.

## Legacy `platform_profile` Deprecation Notice in `dmesg`

Newer kernels (toward 2028 LTS removal) log a one-time notice when userspace reads `/sys/firmware/acpi/platform_profile*`. OmenDeck Linux checks `/sys/class/platform-profile/platform-profile-*/` first and only touches the legacy ACPI attributes when no class device exists on your kernel.

## `omendeck-linux profile set` Refuses to Write

In `0.1.x`, live profile switching is gated behind **`DisabledBySafety`** until physical validation on `8C78` is completed and `omendeck-privileged-helper` is configured through Polkit (`auth_admin_keep`). Read-only inspection (`profile get`, `capabilities`, `doctor`) continues to work without root.

## NVIDIA Metrics Show `Unavailable`

OmenDeck Linux parses `nvidia-smi` CSV output strictly. If your driver or sandbox only exposes name, driver version, and P-state (or returns `[N/A]` / `[Not Supported]`), utilization, VRAM, temperature, and power draw stay explicitly **`Unavailable`**. `P0` is never converted into a synthetic utilization percentage.

## `/dev/ohman-wmi` Detected

If `doctor` reports `/dev/ohman-wmi` present, a third-party OHMAN kernel module may be loaded alongside `hp_wmi`. OmenDeck Linux never opens or sends ioctls to `/dev/ohman-wmi` and does not interfere with it.

## Keyboard Shortcuts & Headless/VM Rendering

- Switch sections in `omendeck-linux-gui` with **`Ctrl+1`** through **`Ctrl+8`** and exit cleanly with **`Ctrl+Q`**.
- Inside virtual machines or headless Xvfb sessions without GPU acceleration, launch with software Cairo rendering:
  ```bash
  GSK_RENDERER=cairo omendeck-linux-gui
  ```

## Sharing a Bug Report Safely

Always export with `--redact` so serial numbers, UUIDs, hostnames, usernames, and MAC addresses are stripped:

```bash
omendeck-linux doctor --json --redact > omendeck-report.json
```

Inspect the file briefly before uploading it anywhere.
