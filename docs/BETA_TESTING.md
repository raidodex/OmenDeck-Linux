# Beta Testing & Validation Guide (`v0.1.2-beta.1`)

Thank you for helping validate **OmenDeck Linux**! This guide is written for Ubuntu 24.04 LTS users — no compiler or Rust toolchain is required to test the `.deb` package.

> [!NOTE]
> **`v0.1.2-beta.1` is a read-only-first pre-release** consolidating findings from two physical HP OMEN `8C78` (BIOS `F.20`) diagnostic reports, including default CLI redaction and detection of implausible idle GPU `power.draw` spikes. Fan control, custom fan curves, platform-profile writes, and raw EC access remain intentionally **disabled**. The app never modifies firmware, BIOS, EC registers, kernel modules, or `/sys` permissions.

> [!IMPORTANT]
> **Download:** Get `omendeck-linux_0.1.2_amd64.deb` and `SHA256SUMS.txt` directly from the [v0.1.2-beta.1 GitHub Pre-release](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.2-beta.1). Earlier betas (`v0.1.0-beta.1`, `v0.1.1-beta.1`) remain available unchanged.

## 1. System Requirements

- **Operating system:** Ubuntu 24.04 LTS
- **Architecture:** AMD64 (`x86_64`)
- **Desktop libraries:** Standard Ubuntu 24.04 GTK4 (`libgtk-4-1`) and Libadwaita (`libadwaita-1-0`) — `apt` resolves runtime dependencies automatically.
- **Optional:** `nvidia-smi` (from the NVIDIA proprietary driver) for read-only NVIDIA GPU inspection.

## 2. Download & Verify Checksum Before Installing

```bash
mkdir -p ~/omendeck-beta && cd ~/omendeck-beta
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.2-beta.1/omendeck-linux_0.1.2_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.2-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
```

Confirm the output is exactly:

```text
omendeck-linux_0.1.2_amd64.deb: OK
```

*(Checksum verification confirms file integrity against the CI build output; it does not replace reviewing the source code.)*

## 3. Install & Launch (Upgrade Safely From `0.1.0` / `0.1.1`)

Install (or upgrade in place):

```bash
sudo apt install ./omendeck-linux_0.1.2_amd64.deb
```

Confirm the version and that the optional helper service remains disabled:

```bash
dpkg-query -W omendeck-linux
omendeck-linux --version
systemctl is-enabled omendeck-helper.service || true
```

Launch the desktop app as your **normal user** (do **not** use `sudo`):
- From the Ubuntu application menu: **OmenDeck Linux**, or
- From a terminal:
  ```bash
  omendeck-linux-gui
  ```

*(Inside a VM or without GPU acceleration, launch with `GSK_RENDERER=cairo omendeck-linux-gui`.)*

## 4. Targeted `v0.1.2-beta.1` Validation Checklist (Especially HP OMEN `8C78`)

Press **`Ctrl+1`** through **`Ctrl+8`** (or click the sidebar) to check each view:

1. **Overview (`Ctrl+1`):**
   - Board line should show **`8C78 — Read-Only Fan RPM Observed; Control Disabled`** when positive `hp` fan RPM is read, or **`8C78 — Unresolved Fan Readback`** when raw `0` is read.
   - CPU Usage starts at **`Pending second sample`** and updates to a live percentage after the second poll (never a fake `0%`).
2. **Performance (`Ctrl+2`):**
   - Confirm active profile and choices (`low-power`, `balanced`, `performance`) display read-only, and **Apply Profile** stays disabled.
3. **Cooling (`Ctrl+3`):**
   - Note what `fan1_input` / `fan2_input` report at **idle**, then under **medium/high CPU or GPU load** (verify whether RPM rises/falls rather than staying fixed at `2500`).
   - Confirm raw `pwm1_enable` stays marked **Observed, unresolved — untouched**.
   - Confirm **Custom Fan Curves** stays disabled.
   - If raw `0` appears on any boot, confirm it displays as **`Unverified (raw 0 — not confirmed stopped)`** and is **not** plotted as `0 RPM`.
4. **Battery (`Ctrl+4`):**
   - Confirm health displays as **`Est. Health: ~82.7%`** (explicitly labeled as an estimate) and cycles display as **`Cycles: Unavailable (raw sysfs: 0 — unconfirmed)`** when sysfs returns `0` (per Linux ABI, `0` means info is not available), `Cycles: <N> (sysfs)` for positive counts, or `Unavailable (missing sysfs attribute)` when absent.
5. **GPU (`Ctrl+5`):**
   - Confirm RTX 4060 identity, driver version, P-state, load, VRAM, temp, and watts display accurately (or `Unavailable` if `[N/A]`).
6. **Hardware (`Ctrl+6`):**
   - Check `coretemp` **`Package id 0`** vs individual core temperatures.
   - Confirm unlabeled low `acpitz` (`10.0 C`) appears as **`10.0 C (uncertain — unlabeled acpitz)`**.
   - Check whether `/dev/ohman-wmi` is reported as **Present (stat only — never opened)** or **Not detected**.
7. **Diagnostics (`Ctrl+7`):**
   - Confirm `system_identity`, `cpu_telemetry`, `memory_telemetry`, and `hp_wmi_module` show **`Read-Only`** (no stale `"physical verification pending"` text).
   - Confirm `fan_control_write`, `platform_profile_write`, and `raw_ec_access` remain **`Disabled by Safety`**.
   - Confirm `pwm_mode_read` remains **`Observed (Unresolved)`**.
   - Click **Copy Redacted JSON Report**.
8. **Settings (`Ctrl+8`):**
   - Adjust Poll Interval, save, reopen the app, and confirm persistence (`~/.config/omendeck-linux/settings.json`).
9. **Safety Refusal Check (CLI, no `sudo`):**
   ```bash
   omendeck-linux profile set balanced
   ```
   Confirm it exits nonzero explaining live writes are disabled.
10. **Clean Exit (`Ctrl+Q`):**
    Confirm the window closes promptly without hanging.

## 5. High-Value Follow-Up Evidence Requested

To move beyond a single snapshot with `/dev/ohman-wmi` present:

1. **Redacted idle + load JSON reports** (check `cpu.package_temp_c` now picks `Package id 0`, and compare `fan1_input` / `fan2_input` between idle and load):
   ```bash
   omendeck-linux doctor --json --redact > omendeck-8c78-idle.json
   # Run a normal workload/game/benchmark briefly, then capture again:
   omendeck-linux doctor --json --redact > omendeck-8c78-load.json
   ```
2. **If convenient, one clean boot without OHMAN loaded** (so `/dev/ohman-wmi` is **not** present) to determine whether `hp_wmi` alone reports positive fan RPM on BIOS `F.20`. Do **not** alter firmware or BIOS settings just for this check.
3. **Display session note:** Mention whether you tested on **Wayland** or **X11** (`echo "$XDG_SESSION_TYPE"`), plus optional screenshots of Overview, Cooling, and Hardware views.

> [!WARNING]
> **Privacy:** Always inspect redacted reports before sharing. Do **not** include serial numbers, product UUIDs, passwords, tokens, home-directory usernames, MAC addresses, or unredacted dumps.

## 6. Clean Uninstall

```bash
sudo apt purge omendeck-linux
```

No kernel modules, background services, or hardware overrides are left behind. You can optionally remove `~/.config/omendeck-linux/settings.json` and `~/omendeck-beta`.
