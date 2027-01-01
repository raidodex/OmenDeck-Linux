# Guided Physical Validation Plan — HP OMEN `8C78` Hardware Controls (`0.2.0` Candidate)

> [!IMPORTANT]
> **Candidate build (pre-merge):** This plan is for validating the `feat/8c78-hardware-controls` candidate package on the confirmed **HP OMEN 16-wf1xxx (`8C78`, BIOS `F.20`, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`)** unit before merging to `main` or publishing a release.
>
> **Safety rules:**
> - **No** artificial stress tests.
> - **No** undocumented EC/WMI commands.
> - **No** manual fan curves, `pwm1` writes, or `pwm1_enable = 1`.
> - OmenDeck Linux performs **zero** automatic hardware writes during installation or startup.
> - Run `omendeck-linux-gui` strictly as your normal user (never with `sudo`). Polkit will prompt only when you click a control button.

## Prerequisites

1. Verify `SHA256SUMS.txt` and install the candidate `.deb`:
   ```bash
   sha256sum -c SHA256SUMS.txt
   sudo apt install ./omendeck-linux_0.2.0_amd64.deb
   ```
   Confirm `omendeck-linux --version` prints `0.2.0` and `systemctl is-enabled omendeck-helper.service || true` prints `disabled` or `not-found`.
2. Capture a baseline redacted report before making any changes:
   ```bash
   omendeck-linux doctor --json --redact > omendeck-8c78-before.json
   omendeck-linux conflicts
   ```

## Phase 1: Performance Profile Switching (Run First)

Perform this phase **before** touching any fan control.

1. **Record the original profile** shown in **Performance (`Ctrl+2`)** and via CLI:
   ```bash
   omendeck-linux profile get
   cat /sys/class/platform-profile/platform-profile-*/profile
   ```
   *(Expected original value on the previous snapshots: `performance`.)*
2. **Select `Balanced`** in the Performance tab. Authenticate when Polkit prompts.
3. **Verify sysfs readback and UI:**
   - Check the Performance status banner reports verified readback `balanced`.
   - Confirm only the **Balanced** button is highlighted.
   - Verify read-only from terminal:
     ```bash
     cat /sys/class/platform-profile/platform-profile-*/name
     cat /sys/class/platform-profile/platform-profile-*/profile
     ```
4. **Select `Performance`** in the Performance tab.
5. **Verify readback and UI:** confirm status banner, UI highlight, and sysfs readback all show `performance`.
6. **Optional check — `Eco` (`low-power`):** if desired, test `Eco`, confirm readback `low-power`, and record whether `power-profiles-daemon` or `tuned` changed the profile concurrently.
7. **Restore the original profile** recorded in step 1 and confirm readback matches.

*Stop here and report results if Phase 1 fails Polkit auth, fails readback, or conflicts with an external profile manager.*

## Phase 2: Shared Fan Mode Control (`Auto` / `Full Speed`)

Proceed to Phase 2 **only after Phase 1 succeeds**.

1. **Confirm no competing fan controller is actively managing the fans:**
   - Check `omendeck-linux conflicts` and the **Cooling (`Ctrl+3`)** conflict banner.
   - Ensure **OHMAN** (`ohman-helper`), `fancontrol`, `nbfc`, `CoolerControl`, or other fan managers are **not** actively running.
   - If `/dev/ohman-wmi` is still present without an active `ohman-helper` process, the app shows an **amber uncertain-presence warning** and requires checking the acknowledgement box before enabling fan buttons. OmenDeck Linux never accesses `/dev/ohman-wmi`.
2. **Record current `pwm1_enable` and both fan RPM readings** (UI + terminal):
   ```bash
   omendeck-linux fan get
   ```
3. **Click `Full Speed (pwm1_enable = 0)`** and **explicitly read & confirm the modal warning** (both CPU and GPU fans share `pwm1_enable` and may run loudly). Authenticate if Polkit prompts.
4. **Verify `pwm1_enable` readback:** confirm the Cooling banner reports `pwm1_enable readback: 0` (check `omendeck-linux fan get`).
5. **Observe both fan RPM readings** for ~10–15 seconds (confirm whether Fan 1 and Fan 2 rise noticeably above idle `2500 RPM`, or note honestly if they stay unchanged).
6. **Click `Return to Auto (pwm1_enable = 2)`.**
7. **Verify `pwm1_enable` returns to `2`** via UI banner and `omendeck-linux fan get`.
8. **Confirm both fans return to firmware-controlled automatic operation** (listen/observe RPM settling back toward baseline over ~15–30 seconds).

## Evidence to Return (Redacted Only)

- Output of `omendeck-linux profile get`, `omendeck-linux fan get`, and `omendeck-linux conflicts` (before, during, and after).
- Any error messages, Polkit prompt behavior, and whether you tested on Wayland or X11 (`echo "$XDG_SESSION_TYPE"`).
- Optional screenshots of **Overview**, **Performance**, and **Cooling** tabs (verify no usernames, serials, CT numbers, or UUIDs appear).
- Clean rollback if needed: `sudo apt purge omendeck-linux` (or reinstall `v0.1.3-beta.1`).
