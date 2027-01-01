# Reusable Hardware Validation Protocol

This step-by-step protocol lets any Ubuntu 24.04 LTS user test **OmenDeck Linux** safely on an HP OMEN or Victus laptop **without compiling Rust**, **without root GUI execution**, and **without touching undocumented hardware interfaces**.

## What We Will Never Ask You To Do

OmenDeck Linux validation is strictly read-only. We will **never** ask you to:
- Disable security features (Secure Boot, AppArmor, Polkit, etc.).
- Change BIOS / UEFI settings.
- Modify `/sys` or `/proc` permissions (`chmod`, `chown`).
- Write to Embedded Controller (EC) registers or WMI mailboxes.
- Override fan speeds or run custom fan curves.
- Modify `platform_profile` settings.
- Install custom DKMS kernel modules.
- Open, query, or send commands to `/dev/ohman-wmi`.

## Step-by-Step Validation (About 5–10 Minutes)

### 1. Installation

Download `omendeck-linux_<version>_amd64.deb` and `SHA256SUMS.txt` from the [GitHub Releases](https://github.com/raidodex/OmenDeck-Linux/releases) page (current beta: [v0.1.1-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.1-beta.1)).

```bash
mkdir -p ~/omendeck-validation && cd ~/omendeck-validation
sha256sum -c SHA256SUMS.txt
sudo apt install ./omendeck-linux_*.deb
```

Confirm `sha256sum` reports `: OK` before installing. Verify the optional helper template stayed disabled:

```bash
systemctl is-enabled omendeck-helper.service || true
```

Expected output: `disabled` or `not-found`.

### 2. First Application Launch

Launch **OmenDeck Linux** from your application menu or run `omendeck-linux-gui` as your **normal desktop user** (never with `sudo`).

Confirm:
- The window opens without asking for your password.
- Sidebar navigation and **`Ctrl+1`** through **`Ctrl+8`** work cleanly.
- Note whether your session is Wayland or X11 (`echo "$XDG_SESSION_TYPE"`).

*(In a virtual machine or without hardware acceleration, use `GSK_RENDERER=cairo omendeck-linux-gui`.)*

### 3. Hardware Identity Verification (`Ctrl+1` Overview & `Ctrl+6` Hardware)

Check that the product family, board identifier (if readable), BIOS version (if readable), Ubuntu version, and kernel release look accurate. On systems other than `8C78`, seeing `HP System (Unverified Board)` is expected and honest.

### 4. CPU and Memory Telemetry (`Ctrl+1` Overview & `Ctrl+6` Hardware)

- On initial startup, CPU Usage intentionally shows **`Pending second sample`** (never a fake `0%`).
- Wait 3–5 seconds (two background polls) and confirm CPU Usage updates to a live percentage and plots on the sparkline.
- Check Memory Used percentage against your system monitor.
- On `Hardware`, confirm CPU package temperature shows `Package id 0` (Intel) or `Tctl` / `Tdie` (AMD) if available, and note any sensors flagged `(uncertain — unlabeled acpitz)`.

### 5. GPU Telemetry (`Ctrl+5` GPU)

- If you have an NVIDIA GPU with `nvidia-smi` installed, check model name, driver version, P-state, and whether utilization, VRAM, temperature, and watts appear (or honestly show `Unavailable`).
- On AMD/Intel iGPU-only systems, seeing `nvidia-smi unavailable or returned no GPU` is expected.

### 6. Battery Information (`Ctrl+4` Battery)

- Confirm charge percentage, status (`Charging`, `Discharging`, `Full`), and power draw make sense.
- Verify health is clearly labeled **`Est. Health`** (derived from firmware `energy_full / energy_full_design`).
- Note `Cycles`: `Unavailable (missing sysfs attribute)` means the file is missing; `Unavailable (raw sysfs: 0 — unconfirmed)` means the kernel/firmware returned `0` (Linux `sysfs-class-power` ABI: info not available); positive integers show `<N> (sysfs)`.
- Desktops without a battery should show a clean `No Battery power_supply device present` message.

### 7. Cooling and Fan RPM Readings (`Ctrl+3` Cooling)

- Record what `fan1_input` / `fan2_input` (or any discovered `fan*_input`) show.
- **Zero-RPM honesty:** Raw `0` values appear as **`Unverified (raw 0 — not confirmed stopped)`** and are **not** plotted as `0 RPM`.
- Confirm raw `pwm1_enable` (if present) stays marked **Observed, unresolved — untouched**.
- Confirm **Custom Fan Curves** stays disabled.
- **Optional observation:** Record fan readings once while **idle**, and once during a **normal everyday workload** (browser tabs, video call, build, or regular game). **Artificial stress tests are not required.**

### 8. Platform-Profile Detection (`Ctrl+2` Performance)

- Record the active profile and advertised choices (`low-power`, `balanced`, `performance`, or `Unavailable`), and whether it shows the modern `class` interface or legacy ACPI fallback.
- Confirm **Apply Profile** stays disabled.

### 9. Diagnostics Export (`Ctrl+7` Diagnostics or CLI)

Redaction is **enabled by default** in both the GUI and CLI (`omendeck-linux doctor --json`). Run:

```bash
omendeck-linux doctor --json > omendeck-report.json
```

*(You can also click **Copy Redacted JSON Report** in the Diagnostics view.)*

**Manually review `omendeck-report.json` before sharing:** confirm no serial numbers, UUIDs, usernames, hostnames, MAC addresses, or private paths appear. Do **not** pass `--unredacted` for public reports.

### 10. Feedback Submission

Submit your findings using:
- GitHub Issue Form: **Hardware Compatibility Report** (`.github/ISSUE_TEMPLATE/hardware_compatibility.yml`), or
- Copy-paste template: [HARDWARE_REPORT_TEMPLATE.md](HARDWARE_REPORT_TEMPLATE.md).

Include whether you were on Wayland or X11, whether any third-party hardware tool (such as OHMAN or `omen-space`) is installed, and optional screenshots if a layout or label looks wrong.

## Clean Exit & Optional Removal

Close the app with **`Ctrl+Q`** and confirm it exits promptly. To uninstall completely:

```bash
sudo apt purge omendeck-linux
```
