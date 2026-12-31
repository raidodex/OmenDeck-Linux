# Beta Testing Guide (`v0.1.0-beta.1`)

Thank you for testing **OmenDeck Linux**! This guide is written for Ubuntu users — you do **not** need Rust, compilers, or source builds to test the beta.

> [!NOTE]
> `v0.1.0-beta.1` is **read-only-first**. Fan control, custom fan curves, platform-profile writes, and raw EC access are intentionally **disabled**. The app never modifies firmware, BIOS, EC registers, kernel modules, or `/sys` permissions.

## 1. System Requirements

- **Operating system:** Ubuntu 24.04 LTS
- **Architecture:** AMD64 (`x86_64`)
- **Desktop libraries:** Standard Ubuntu 24.04 GTK4 (`libgtk-4-1`) and Libadwaita (`libadwaita-1-0`) — `apt` installs missing runtime dependencies automatically.
- **Optional:** `nvidia-smi` (from the NVIDIA proprietary driver) for read-only NVIDIA GPU details.

## 2. Download & Verify Checksum

Download both files from the [v0.1.0-beta.1 GitHub Release](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.0-beta.1) into a clean folder:

```bash
mkdir -p ~/omendeck-beta && cd ~/omendeck-beta
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.0-beta.1/omendeck-linux_0.1.0_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.0-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
```

Confirm the last command prints:

```text
omendeck-linux_0.1.0_amd64.deb: OK
```

*(Checksum verification confirms your download was not corrupted or tampered with in transit; it does not replace reviewing the source code.)*

## 3. Install & Launch

Install the Debian package:

```bash
sudo apt install ./omendeck-linux_0.1.0_amd64.deb
```

Launch the desktop app as your **normal user** (do **not** use `sudo`):
- From your Ubuntu application menu: search for **OmenDeck Linux**, or
- From a terminal:
  ```bash
  omendeck-linux-gui
  ```

*(If running in a VM or without GPU acceleration, you can launch with `GSK_RENDERER=cairo omendeck-linux-gui`.)*

## 4. What to Test

You can click the sidebar sections or press **`Ctrl+1`** through **`Ctrl+8`** to switch views.

1. **Install & launch:** Confirm the window opens cleanly and does not ask for your password.
2. **Overview (`Ctrl+1`):** Check OS/kernel, board ID, memory %, and that CPU % updates after a few seconds (two `/proc/stat` samples are required before the first chart point appears).
3. **Performance (`Ctrl+2`):** Check whether your current platform profile and available choices display accurately. The apply button is intentionally disabled.
4. **Cooling (`Ctrl+3`):** Check what fan and `pwm1_enable` values appear. **Important:** On laptops where firmware blocks EC fan reads (including observed `8C78` reports), raw `0` values appear as **Unverified** — this does **not** mean your fans are stopped.
5. **Battery (`Ctrl+4`):** Check charge %, status, power draw, health, and cycle count (or clean `No Battery` message on desktops).
6. **GPU (`Ctrl+5`):** Check GPU model, driver version, P-state, and whether utilization/VRAM/temperature/watts appear or honestly show `Unavailable`.
7. **Hardware (`Ctrl+6`):** Check DMI board/vendor, `hp_wmi` loaded status, temperature sensors, and whether `/dev/ohman-wmi` is accurately noted (presence check only — never opened).
8. **Diagnostics (`Ctrl+7`):** Review the capability matrix badges and try **Copy Redacted JSON Report**.
9. **Settings (`Ctrl+8`):** Optionally adjust Poll Interval, save, reopen the app, and verify the value persists.
10. **Clarity check:** Note any missing, inaccurate, garbled, or confusing readings.
11. **Responsiveness:** Confirm the window stays responsive while polling and switching tabs.
12. **Normal shutdown:** Close the window (or press **`Ctrl+Q`**) and confirm it exits promptly without hanging.

Please do **not** run experimental hardware writes, enable fan overrides, modify platform profiles, write to `/sys`, or access EC registers while testing this beta.

## 5. Exporting a Redacted Diagnostic Report

You can generate a redacted report from **Diagnostics → Copy Redacted JSON Report** or from a terminal (no `sudo`):

```bash
omendeck-linux doctor --json --redact > omendeck-report.json
```

Quickly review `omendeck-report.json` before sharing it anywhere.

## 6. Feedback to Share

Please open a GitHub issue on [raidodex/OmenDeck-Linux](https://github.com/raidodex/OmenDeck-Linux/issues) or reply directly with:

- Ubuntu version (`lsb_release -d`)
- Kernel version (`uname -r`)
- CPU and GPU model
- Which of the 8 views worked properly
- Any readings that were missing, wrong, or confusing
- Screenshots (optional, helpful for layout or Wayland checks)
- The **redacted** JSON diagnostic report from Step 5

> [!WARNING]
> **Privacy:** Do **not** share serial numbers, product UUIDs, passwords, tokens, home-directory usernames, MAC addresses, or full unredacted system dumps.

## 7. Uninstall

To remove OmenDeck Linux cleanly:

```bash
sudo apt purge omendeck-linux
```

No kernel modules, background services, or hardware overrides are left behind. You can optionally delete `~/.config/omendeck-linux/settings.json` and `~/omendeck-beta`.
