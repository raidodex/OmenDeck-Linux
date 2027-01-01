# Guided Physical Validation Plan — HP OMEN `8C78` Hardware Controls (`0.2.0` Candidate)

> [!IMPORTANT]
> **Pre-release candidate (do NOT run until approved after audit review):** This plan covers supervised physical validation of the `feat/8c78-hardware-controls` candidate package on the confirmed **HP OMEN 16-wf1xxx (`8C78`, BIOS `F.20`, Ubuntu `24.04.5 LTS`, kernel `7.0.0-56-generic`)** unit before merging to `main` or publishing a release.
>
> **Safety rules:**
> - **No** artificial stress tests.
> - **No** undocumented EC/WMI commands.
> - **No** manual fan curves, `pwm1` writes, or `pwm1_enable = 1`.
> - **Do not** uninstall OHMAN or modify unrelated system services.
> - OmenDeck Linux performs **zero** automatic hardware writes during installation or startup.
> - Always run `omendeck-linux-gui` as your normal desktop user (never with `sudo`). Polkit prompts only when you click a control button.

## Setup & Baseline

1. Verify `SHA256SUMS.txt` and install the candidate `.deb`:
   ```bash
   sha256sum -c SHA256SUMS.txt
   sudo apt install ./omendeck-linux_0.2.0_amd64.deb
   ```
   Confirm `omendeck-linux --version` prints `0.2.0` and `systemctl is-enabled omendeck-helper.service || true` prints `disabled` or `not-found`.
2. Capture a baseline redacted report and check controller conflicts before changing anything:
   ```bash
   omendeck-linux doctor --json --redact > omendeck-8c78-before.json
   omendeck-linux conflicts
   ```

## Phase 1: Performance Profile Switching (Run First)

Complete Phase 1 **before** proceeding to Phase 2.

1. **Capture the original profile** via **Performance (`Ctrl+2`)** and CLI:
   ```bash
   omendeck-linux profile get
   cat /sys/class/platform-profile/platform-profile-*/name
   cat /sys/class/platform-profile/platform-profile-*/profile
   ```
   *(Expected original value from prior snapshots: `performance`.)*
2. **Test `Balanced`:** click **Balanced** in the Performance tab and authenticate when Polkit prompts.
   - Verify the status banner reports verified readback `balanced`, only **Balanced** is highlighted, and `cat /sys/class/platform-profile/platform-profile-*/profile` prints `balanced`.
3. **Test `Performance`:** click **Performance**.
   - Verify status banner, UI highlight, and sysfs readback all show `performance`.
4. **Restore the original profile** captured in step 1 (if different from `performance`) and verify readback matches.
   *(Note if `power-profiles-daemon` or `tuned` is reported on the Performance tab banner — do not stop or modify them.)*

*Stop and report results if Phase 1 fails Polkit authentication, shows a concurrent-change error, or fails readback verification.*

## Phase 2: Shared Fan Mode Control (`Auto` / `Full Speed`)

Proceed **only after Phase 1 succeeds**.

1. **Confirm OHMAN's fan controller and other fan managers are inactive** (`omendeck-linux conflicts`):
   - Check the **Cooling (`Ctrl+3`)** conflict banner. Active fan controllers (`ohman-helper`, `fancontrol`, `nbfc`, `CoolerControl`, etc.) block fan writes automatically.
   - **Do not uninstall OHMAN** or alter system services; if `/dev/ohman-wmi` is still present without an active `ohman-helper` process, the app shows an amber **uncertain-presence warning** and requires checking the acknowledgement box. OmenDeck Linux never opens `/dev/ohman-wmi`.
2. **Confirm initial Auto mode and record both RPM values:**
   ```bash
   omendeck-linux fan get
   ```
   Confirm `pwm1_enable` reads `2` (`Auto`) and both `fan1_input` and `fan2_input` report positive RPM.
3. **Click `Full Speed (pwm1_enable = 0)`** and **explicitly read and confirm the modal warning** (both CPU and GPU fans share `pwm1_enable` and may run loudly). Authenticate if Polkit prompts.
4. **Perform one brief Full Speed verification (~10–15 seconds):**
   - Confirm the persistent amber **Full Speed is ACTIVE** banner appears on both **Overview** and **Cooling**.
   - Confirm `omendeck-linux fan get` reports `pwm1_enable: 0` and record both `fan1_input` and `fan2_input` RPM readings.
5. **Click `Return to Auto (pwm1_enable = 2)`.**
6. **Verify `pwm1_enable` reads `2`** in both the UI banner and `omendeck-linux fan get`, and confirm the fans settle back toward baseline firmware-controlled automatic operation over ~15–30 seconds.

## Recovery to Auto (If Interrupted, Crashed, Suspended, or Closed During Full Speed)

Upstream Linux `drivers/platform/x86/hp/hp-wmi.c` keeps `PWM_MODE_MAX` (`0`) active using an internal kernel `keep_alive_dwork` timer. **Closing or crashing OmenDeck Linux does not automatically restore `Auto` (`2`).** Behavior across suspend/resume is also unverified on `8C78` BIOS `F.20`.

If OmenDeck Linux closes, hangs, crashes, or the laptop suspends while `pwm1_enable = 0`:

1. **Preferred recovery (via OmenDeck CLI + Polkit):**
   ```bash
   omendeck-linux fan set auto
   omendeck-linux fan get
   ```
   *(If `/dev/ohman-wmi` triggers an uncertain-presence prompt after verifying OHMAN is inactive: `omendeck-linux fan set auto --acknowledge-uncertain-controller`.)*
2. **Direct documented kernel `hwmon` fallback (if the app/helper is unavailable):**
   Find the dynamic `hp` hwmon device (never hardcode `hwmon7`), verify it reads `0`, write `2`, and verify readback:
   ```bash
   for d in /sys/class/hwmon/hwmon*; do
     [ "$(cat "$d/name" 2>/dev/null)" = "hp" ] && echo "$d: pwm1_enable=$(cat "$d/pwm1_enable")"
   done
   # Replace <hp_dir> with the exact path printed above:
   echo 2 | sudo tee /sys/class/hwmon/<hp_dir>/pwm1_enable
   cat /sys/class/hwmon/<hp_dir>/pwm1_enable
   ```
   Confirm the final line prints `2`.
3. **If still stuck:** a full reboot clears volatile kernel driver state (do **not** run undocumented EC/WMI commands).

## Evidence to Return (Redacted Only)

- Output of `omendeck-linux profile get`, `omendeck-linux fan get`, and `omendeck-linux conflicts` (before, during, and after).
- Whether Polkit prompts behaved as expected, any error messages, and session type (`echo "$XDG_SESSION_TYPE"`).
- Optional screenshots of **Overview**, **Performance**, and **Cooling** tabs (verify no usernames, serials, CT numbers, or UUIDs appear).
- Clean rollback if needed: `sudo apt purge omendeck-linux` (or reinstall `v0.1.3-beta.1`).
