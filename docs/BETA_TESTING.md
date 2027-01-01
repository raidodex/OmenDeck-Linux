# Beta Testing & Validation Guide (`v0.1.3-beta.1`)

Thank you for helping validate **OmenDeck Linux**! This guide is written for Ubuntu 24.04 LTS users — no compiler or Rust toolchain is required to test the `.deb` package.

> [!NOTE]
> **`v0.1.3-beta.1` is a read-only-first pre-release** incorporating battery `cycle_count = 0` honesty per the Linux `sysfs-class-power` ABI, Snapshot 3 (`v0.1.2-beta.1`) physical HP OMEN `8C78` (`BIOS F.20`) validation evidence, GPU power-anomaly detection, default CLI redaction, and updated `SECURITY.md` reporting contact. Fan control, custom fan curves, platform-profile writes, and raw EC access remain intentionally **disabled**. The app never modifies firmware, BIOS, EC registers, kernel modules, or `/sys` permissions.

> [!IMPORTANT]
> **Download:** Get `omendeck-linux_0.1.3_amd64.deb` and `SHA256SUMS.txt` directly from the [v0.1.3-beta.1 GitHub Pre-release](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.3-beta.1). Earlier betas (`v0.1.0-beta.1`, `v0.1.1-beta.1`, `v0.1.2-beta.1`) remain available unchanged.

## 1. System Requirements

- **Operating system:** Ubuntu 24.04 LTS
- **Architecture:** AMD64 (`x86_64`)
- **Desktop libraries:** Standard Ubuntu 24.04 GTK4 (`libgtk-4-1`) and Libadwaita (`libadwaita-1-0`) — `apt` resolves runtime dependencies automatically.
- **Optional:** `nvidia-smi` (from the NVIDIA proprietary driver) for read-only NVIDIA GPU inspection.

## 2. Download & Verify Checksum Before Installing

```bash
mkdir -p ~/omendeck-beta && cd ~/omendeck-beta
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/omendeck-linux_0.1.3_amd64.deb
curl -fsSLO https://github.com/raidodex/OmenDeck-Linux/releases/download/v0.1.3-beta.1/SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
```

Confirm the output is exactly:

```text
omendeck-linux_0.1.3_amd64.deb: OK
```

*(Checksum verification confirms file integrity against the CI build output; it does not replace reviewing the source code.)*

## 3. Install & Launch (Upgrade Safely From `0.1.0` / `0.1.1` / `0.1.2`)

Debian package version `0.1.3` compares strictly greater than `0.1.2` (`dpkg --compare-versions 0.1.3 gt 0.1.2`), so `apt` upgrades an existing installation in place:

```bash
sudo apt install ./omendeck-linux_0.1.3_amd64.deb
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

## 4. Targeted `v0.1.3-beta.1` Validation Checklist (Especially HP OMEN `8C78`)

Press **`Ctrl+1`** through **`Ctrl+8`** (or click the sidebar) to check each view. No experimental hardware operations are required.

1. **Battery (`Ctrl+4` — primary `v0.1.3-beta.1` check):**
   - Confirm the Battery page **no longer** presents `0` as an actual cycle count: raw sysfs `0` must display as **`Cycles: Unavailable (raw sysfs: 0 — unconfirmed)`** with an accompanying **`BAT1 / Cycle Count Note`** row explaining the Linux `sysfs-class-power` ABI (and noting the single-unit `8C78` external HP diagnostic `590` comparison as not independently verified via Linux).
   - Confirm **`Est. Health`** remains approximately **`82%`** (`~82.7%`).
   - Confirm positive counts on other laptops display `<N> (sysfs)` and missing attributes display `Unavailable (missing sysfs attribute)`.
2. **GPU (`Ctrl+5`):**
   - Confirm GPU power displays normally (e.g., `~1.9 W` at `P8` idle), or **`Unavailable`** with an explanatory `Note` row if an implausible driver spike recurs (never silently clamped).
3. **Cooling (`Ctrl+3`):**
   - Confirm both fan RPM readings remain visible read-only (e.g., `2500 RPM` / `2500 RPM`), or **`Unverified (raw 0 — not confirmed stopped)`** if raw `0` appears.
   - Confirm raw `pwm1_enable` stays marked **Observed, unresolved — untouched** and **Custom Fan Curves** stays disabled.
4. **Overview (`Ctrl+1`), Performance (`Ctrl+2`), Hardware (`Ctrl+6`), Diagnostics (`Ctrl+7`), Settings (`Ctrl+8`):**
   - Confirm board line shows **`8C78 — Read-Only Fan RPM Observed; Control Disabled`** (when positive RPM is read) and live CPU usage updates after the second poll.
   - Confirm **Apply Profile** stays disabled and `fan_control_write`, `platform_profile_write`, and `raw_ec_access` remain **`Disabled by Safety`**.
   - Confirm `coretemp` **`Package id 0`**, uncertain unlabeled `acpitz` (`10.0 C`), and stat-only `/dev/ohman-wmi` display cleanly.
   - Confirm overall stability while switching tabs and exporting a redacted JSON report (**Copy Redacted JSON Report**).
5. **Safety Refusal Check (CLI, no `sudo`):**
   ```bash
   omendeck-linux profile set balanced
   ```
   Confirm it exits nonzero explaining live writes are disabled.
6. **Clean Exit (`Ctrl+Q`):**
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
