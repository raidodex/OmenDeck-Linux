# Upstream Research

All findings below were fetched and inspected directly from official Linux kernel documentation and public GitHub repositories on **2026-12-31**. No code was copied from any GPL-licensed repository into MIT-licensed `OmenDeck-Linux`.

## 1. Linux Kernel `hp-wmi` Commit for Board `8C78`

- **Upstream commit:** `fb146a38cb119c8d69633851c7a2ce2c8d34861a`
- **Stable backport (`6.17.12`):** `e9e9d3059ba59d836282e2604b83ffce65c06e4f` (`platform/x86: hp-wmi: Add Omen 16-wf1xxx fan support`, author Krishna Chomal, reviewed by Ilpo Järvinen, 2025-10-18)
- **Diff summary:** Single-line addition of `"8C78"` to `victus_s_thermal_profile_boards[]` in `drivers/platform/x86/hp/hp-wmi.c`.
- **Commit message test claim:** Reports *"Fan RPMs are readable"* and `echo 0 | sudo tee /sys/devices/platform/hp-wmi/hwmon/*/pwm1_enable` drives fans to max RPM on their tested OMEN 16-wf1xxx (`8C78`).
- **Observed divergence:** Our owner's Ubuntu 24.04.5 / kernel `7.0.0-56-generic` diagnostic shows `fan1_input = 0`, `fan2_input = 0`, `pwm1_enable = 2`, and the owner explicitly states *"The fan can't be read. HP firmware doesn't allow reading EC."* **The root cause of this divergence is unresolved** (possible firmware revision, SKU difference, EC state, or driver quirk — do not speculate).

## 2. Linux Kernel `platform_profile` ABI (`sysfs-platform_profile.rst`)

- **Modern interface (preferred):** `/sys/class/platform-profile/platform-profile-X/` exposing `name`, `choices`, and `profile` per provider.
- **Legacy aggregate interface (deprecated):** `/sys/firmware/acpi/platform_profile` and `/sys/firmware/acpi/platform_profile_choices`. The kernel documentation states removal is intended after the **2028 LTS kernel** and accessing either emits a one-time deprecation notice.
- **Multi-provider rule:** Aggregate displays `custom` if individual providers diverge; writing a common profile updates providers sequentially without automatic rollback on error.
- **Implication for OmenDeck Linux:** Always prefer `/sys/class/platform-profile/*` and fall back to `/sys/firmware/acpi/` only when no class devices exist.

## 3. Linux Kernel `hwmon` ABI (`sysfs-interface.rst`)

- `hwmon` indices (`hwmon0`, `hwmon7`, etc.) are assigned dynamically at probe time and **must never be hardcoded**; discover devices via `/sys/class/hwmon/*/name`.
- `fan[1-*]_input` reports integer RPM; drivers return errors or `0` depending on firmware behavior.
- `pwm1_enable` semantics are driver-specific (`0` = no fan control / full speed on some drivers including `hp-wmi` Victus-S boards, `2` = automatic). Never assume `pwm1_enable` write behavior across boards without direct verification.

## 4. Ecosystem Repositories Inspected (Read-Only)

| Repository | License | Stars / Activity (2026-12-31) | Default Branch | Architecture Summary |
| --- | --- | --- | --- | --- |
| `P4R1H/ohman` | GPL-3.0 (app/helper), GPL-2.0 (`ohman-wmi.c`), OFL-1.1 fonts, LGPL-2.1 PawnIO | 291 / pushed `2026-12-29` | `main` | 3-tier: unprivileged UI + root `ohman-helper` systemd service (`/run/ohman/helper.sock`, `SO_PEERCRED`) + `ohman-wmi.c` DKMS module (`/dev/ohman-wmi`, `0600`, `CAP_SYS_RAWIO`, `ec_read`/`ec_write`/WMI GUID `5FB7F034-2C63-45E9-BE91-3D44E2C707E4`). Leaves `hp-wmi` loaded (`pwm1_enable=2`). Lists `8C78` **without** `✓` in `docs/laptops.md`. |
| `omenspace/omen-space` | GPL-3.0 | 303 / pushed `2026-12-31` | `main` | Rust + GTK4 / Libadwaita + always-on root `omen-space-daemon` over D-Bus (`org.hp.omen.*`) + DKMS `hp-wmi` & `hp-omen-extra` (`gpu_mux_mode`, `battery_charge_mode`, `cpu_core_voltage_offset_mv`, RGB multicolor LEDs). |
| `omenspace/hp-wmi-extended` | GPL-2.0 | 7 / pushed `2026-12-13` | `master` | Companion extended kernel driver repo (GPL-2.0). |
| `evident0/victus-hub` | GPL-3.0 | 7 / pushed `2026-12-29` | `master` | Victus-focused GUI/utility. |
| `SwarritSrivastava/omenctl` | GPL-3.0 | 3 / pushed `2026-04-26` | `main` | Python CustomTkinter / curses tool; blacklists `hp_wmi`. |
| `pelrun/hp-omen-linux-module` | GPL-2.0 | 227 / pushed `2023-03-20` (stale) | `master` | Older out-of-tree kernel module. |

## 5. Licensing Boundary

Every inspected Linux HP OMEN tool uses GPL-2.0 or GPL-3.0. **OmenDeck Linux is MIT-licensed** and is implemented cleanly from scratch using only standard Linux kernel interfaces and public ABI documentation.
