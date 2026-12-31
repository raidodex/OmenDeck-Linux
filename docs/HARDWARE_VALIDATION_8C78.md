# Safe Physical Hardware Validation Plan — HP OMEN 16-wf1096TX (`8C78`)

This procedure validates **OmenDeck Linux `0.1.0`** safely with **zero hardware writes**, **zero EC changes**, **zero DKMS installs**, and **no `sudo` for running the app**.

## Target Machine
- Commercial model: HP OMEN 16-wf1096TX (`A0EH4PA`), DMI board `8C78`
- CPU / GPU: Intel Core i7-14650HX / NVIDIA GeForce RTX 4060 Laptop GPU
- OS / Kernel: Ubuntu 24.04.5 LTS / `7.0.0-56-generic`
- Known context: `hp_wmi` loaded; OHMAN used externally by owner; firmware does not expose readable fan RPM through the currently observed interface.

## Step-by-Step Read-Only Checklist

1. **Install `.deb` (after CI builds it):**
   ```bash
   sha256sum -c SHA256SUMS.txt
   sudo apt-get install -y ./omendeck-linux_0.1.0_amd64.deb
   ```
   Confirm `systemctl is-enabled omendeck-helper.service || true` prints `disabled` / `not-found` (never auto-started).

2. **Hardware Identification (CLI, no `sudo`):**
   ```bash
   omendeck-linux status
   ```
   Verify `Board: 8C78`, `hp_wmi: loaded`, and accurate `/dev/ohman-wmi` presence (stat-only).

3. **Sensor Discovery, CPU, Memory, Battery, GPU & Platform Profile:**
   ```bash
   omendeck-linux doctor --redact
   omendeck-linux profile get
   omendeck-linux capabilities --json
   ```
   Check:
   - OS shows `Ubuntu 24.04.5 LTS` (reads `/usr/lib/os-release`).
   - `hwmon` device named `hp` is discovered dynamically (any index).
   - CPU model, load average, memory totals populate; battery appears dynamically if present.
   - NVIDIA GPU reports name, driver, P-state; missing utilization/VRAM/temp/watts stay `Unavailable` (never `0`).
   - Platform profile reads cleanly (`low-power balanced performance`).
   - `fan1_input=0` / `fan2_input=0` appear as **`Observed (Unresolved)` / `unverified_zero`** — **NOT** `0 RPM (Stopped)`.
   - `pwm1_enable=2` appears raw and untouched.

4. **Confirm Safety Refusal (no hardware change):**
   ```bash
   omendeck-linux profile set balanced
   ```
   Must exit `1` explaining live writes are disabled in `v0.1`.

5. **Redacted Diagnostic Export (verify before sharing):**
   ```bash
   omendeck-linux doctor --json --redact > omendeck-8c78-report.json
   ```
   Verify no serial number, UUID, `/home/<username>`, or MAC address appears.

6. **GTK4 Desktop UI (`omendeck-linux-gui`, no `sudo`):**
   - Launch from app menu or terminal `omendeck-linux-gui`.
   - Step through all 8 screens (`Ctrl+1`..`Ctrl+8`): Overview, Performance, Cooling, Battery, GPU, Hardware, Diagnostics, Settings.
   - Confirm Cooling explains `UnverifiedZero` and does **not** plot `0 RPM`.
   - Confirm Overview CPU chart populates after 2 polls and remains responsive.
   - Test Diagnostics → **Copy Redacted JSON Report**.
   - Test Settings → adjust Poll Interval → **Save Settings** → relaunch and confirm persistence (`~/.config/omendeck-linux/settings.json`).

7. **Clean Shutdown:**
   Close the window and confirm `pgrep -a omendeck-linux-gui` returns nothing (background worker stopped).

8. **Clean Uninstall:**
   ```bash
   sudo apt-get purge -y omendeck-linux
   ```
   Confirm `/usr/bin/omendeck-linux`, `/usr/bin/omendeck-linux-gui`, `/usr/libexec/omendeck-privileged-helper`, and `/usr/share/polkit-1/actions/org.raidodex.omendeck.policy` are removed, with `hp_wmi` untouched.
