# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` | Yes (initial read-only-first release) |

## Security Architecture

- **No root GUI:** `omendeck-linux-gui` never runs as root and never invokes `sudo`.
- **No custom kernel driver in v0.1:** Uses standard upstream Linux interfaces (`sysfs`, `hwmon`, `platform_profile`, `/proc`, `power_supply`, DMI) and read-only GPU queries (`nvidia-smi` fallback). Does not ship, load, or replace kernel modules (`hp-wmi` stays loaded and untouched).
- **Zero raw EC / WMI mailbox writes:** Initial release performs **zero** embedded-controller writes, **zero** undocumented WMI calls, and **zero** automatic fan overrides on startup or probing.
- **Explicit allowlist privileged helper (`omendeck-privileged-helper`):** Ships as an optional, separate binary guarded by Polkit (`auth_admin_keep`, `allow_any=no`, `allow_inactive=no`) and a hardened systemd unit (`NoNewPrivileges=yes`, `ProtectSystem=strict`, `PrivateNetwork=yes`). It accepts only typed allowlisted operations (currently `set-platform-profile` validated against dynamically advertised choices), rejects path traversal, rejects symlink escapes (`O_NOFOLLOW` on Unix), bounds all input sizes, logs actions, and never executes shell commands.
- **Forbid `unsafe` Rust:** Workspace lint forbids `unsafe_code` across crates.
- **Redacted diagnostics:** `omendeck-linux doctor` redacts serial numbers, UUIDs, `/home/<user>` segments, and standalone MAC tokens by default (`--redact` remains accepted; `--unredacted` opts out explicitly). Hostnames and machine IDs are not read or exported. Always inspect exported JSON manually before sharing publicly.

## Reporting a Vulnerability

GitHub private vulnerability reporting is not currently enabled on this repository. Please report security vulnerabilities privately by emailing the maintainer:
- [raido.dex@gmail.com](mailto:raido.dex@gmail.com)

Do not submit security vulnerabilities through public GitHub issues or disclose exploitable details publicly before a fix is available.

Include the OmenDeck Linux version, board ID, OS/kernel version, minimal reproduction steps, and expected vs actual behavior.
