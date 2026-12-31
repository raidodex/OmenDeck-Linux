# Troubleshooting

## `fan1_input` / `fan2_input` show `0` (Marked `Unverified`)

On **HP OMEN 16-wf1xxx (`8C78`)** running Ubuntu 24.04.5 / kernel `7.0.0-56-generic`, the supplied report shows `fan1_input = 0`, `fan2_input = 0`, and `pwm1_enable = 2`, while the owner reports HP firmware does not allow reading EC fan speeds. OmenDeck Linux intentionally displays **`Unverified (0 raw)`** instead of `0 RPM (Stopped)` so you are not misled into thinking your fans have failed.

Check raw values directly (read-only):

```bash
grep . /sys/class/hwmon/*/name
grep . /sys/class/hwmon/*/fan*_input 2>/dev/null || true
```

## Legacy `platform_profile` Deprecation Notice in `dmesg`

Newer kernels (toward 2028 LTS removal) log a one-time notice when userspace reads `/sys/firmware/acpi/platform_profile*`. OmenDeck Linux checks `/sys/class/platform-profile/platform-profile-*/` first and only touches the legacy ACPI attributes when no class device exists on your kernel.

## `omendeck-linux profile set` Refuses to Write

In `0.1.0`, live profile switching is gated behind **`DisabledBySafety`** until physical validation on `8C78` is completed and `omendeck-privileged-helper` is configured through Polkit (`auth_admin_keep`). Read-only inspection (`profile get`, `capabilities`, `doctor`) continues to work without root.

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
