# Hardware Compatibility Report Template

Use this template (or the **Hardware Compatibility Report** GitHub issue form) to report read-only observations from an HP OMEN, HP Victus, or other Linux laptop.

> **Privacy check before posting:** Do **not** include serial numbers, product UUIDs, usernames, hostnames, MAC addresses, passwords, tokens, or personal account details. Review any redacted JSON file manually before attaching it.

---

## System Summary

- **Laptop product family:** *(e.g. HP OMEN 16-wf1xxx, HP Victus 15-fa0xxx)*
- **Board identifier (`board_name`):** *(if available; leave blank if unreadable)*
- **BIOS version:** *(if available)*
- **CPU:** *(e.g. Intel Core i7-14650HX / AMD Ryzen 7 7840HS)*
- **GPU:** *(e.g. NVIDIA RTX 4060 Laptop GPU, driver version, or iGPU only)*
- **Linux distribution:** *(e.g. Ubuntu 24.04.5 LTS)*
- **Kernel version:** *(output of `uname -r`)*
- **Display session:** *(`Wayland` / `X11` / `unknown`)*
- **OmenDeck Linux version:** *(output of `omendeck-linux --version`)*

## Third-Party Hardware Tools (Optional)

- **Installed / loaded tools:** *(e.g. None observed, OHMAN / `/dev/ohman-wmi`, `omen-space`, TLP, `auto-cpufreq` — report presence only; do not open or modify them)*

## Telemetry Observed

Mark each item as **Working**, **Unavailable**, **Uncertain / Confusing**, or **Error**:

- **Hardware discovery (DMI / OS / `hp_wmi`):**
- **CPU usage (after 2nd poll) & package temperature:**
- **Memory & swap:**
- **GPU identity & live metrics:**
- **Battery charge, `Est. Health`, & `Cycles (sysfs)`:**
- **Fan RPM readings (`Cooling` view, idle / normal workload):**
- **Raw `pwm1_enable` (if shown):**
- **Platform-profile detection (active + choices):**
- **GUI stability (`Ctrl+1..8`, `Ctrl+Q`):**

## What Was Unavailable, Incorrect, or Confusing

*(Describe missing sensors, unexpected values, permission errors, or layout glitches.)*

## Optional Attachments

- [ ] Redacted diagnostic JSON (`omendeck-linux doctor --json`), **manually inspected** for zero serials, UUIDs, usernames, hostnames, or MAC addresses.
- [ ] Optional screenshots (cropped or checked to exclude personal details, terminal prompts with usernames/hostnames, or open apps).
