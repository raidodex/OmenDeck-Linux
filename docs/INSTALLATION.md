# Installation Guide

> [!NOTE]
> Pre-built Ubuntu 24.04 `.deb` packages are produced by the GitHub Actions `gtk4-ui-and-deb` workflow or on a Linux host via `./scripts/package.sh`. They are **not** built on Windows.

## Build from Source (Ubuntu 24.04 LTS)

### 1. Headless CLI & Privileged Helper (minimal dependencies)

```bash
sudo apt-get update
sudo apt-get install -y build-essential curl git
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

cargo test
cargo build --release -p omendeck-cli -p omendeck-privileged-helper
./target/release/omendeck-linux doctor --redact
```

### 2. Full GTK4 / Libadwaita Desktop UI

```bash
sudo apt-get install -y \
  libgtk-4-dev libadwaita-1-dev pkg-config desktop-file-utils appstream lintian

./scripts/build.sh
./scripts/test.sh
./target/release/omendeck-linux-gui
```

### 3. Build & Install the Local `.deb` Package

```bash
./scripts/package.sh
sudo apt-get install -y ./dist/omendeck-linux_0.1.3_amd64.deb
```

The package installs:
- `/usr/bin/omendeck-linux` (CLI)
- `/usr/bin/omendeck-linux-gui` (unprivileged GTK4 UI)
- `/usr/libexec/omendeck-privileged-helper` (optional Polkit-gated helper)
- `/usr/share/polkit-1/actions/org.raidodex.omendeck.policy`
- `/usr/lib/systemd/system/omendeck-helper.service` (installed **disabled** — never auto-started)
- `/usr/share/doc/omendeck-linux/copyright` (MIT license)
- `/usr/share/applications/io.github.raidodex.OmenDeckLinux.desktop`
- `/usr/share/metainfo/io.github.raidodex.OmenDeckLinux.metainfo.xml`
- `/usr/share/icons/hicolor/scalable/apps/io.github.raidodex.OmenDeckLinux.svg`

The `.deb` installer does **not** install DKMS modules, does **not** touch `hp_wmi`, does **not** chmod `/sys`, and does **not** enable any root daemon automatically.

### Removal

```bash
sudo apt-get remove omendeck-linux
# Or remove package files completely:
sudo apt-get purge omendeck-linux
```

No background daemon, kernel module, or hardware override is left behind on removal. User preferences live optionally at `~/.config/omendeck-linux/settings.json`.

### Optional Runtime Tools
- `nvidia-smi` (from NVIDIA proprietary driver) enables read-only NVIDIA GPU name, driver version, P-state, and — when reported by the driver — utilization, VRAM, temperature, and power draw.
- No `sudo` is required for `omendeck-linux doctor`, `status`, `capabilities`, or `omendeck-linux-gui`.
