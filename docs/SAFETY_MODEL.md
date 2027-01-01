# Safety Model

OmenDeck Linux is built around one invariant: **never take a destructive or hardware-altering action based on an assumption.**

## v0.1 Safety Boundaries

| Boundary | Enforcement Mechanism |
| --- | --- |
| Zero root GUI | `omendeck-ui` runs solely as the desktop user and never runs `sudo` or `pkexec` on startup. |
| Zero custom kernel modules | Does not ship, compile, load, unload, or blacklist `hp_wmi` or any DKMS driver. |
| Zero raw EC access | Never opens `/dev/port`, `/dev/ec`, `ec_sys`, or `/dev/ohman-wmi` for reads or writes. |
| Zero automatic fan overrides | Never writes `pwm1_enable`, `pwm1`, or `fan*_target` during probing, startup, or installation. On `feat/8c78-hardware-controls` (`0.2.0` candidate), user-initiated `Auto (2)` / `Full Speed (0)` writes are gated exclusively to confirmed HP OMEN `8C78` with positive `fan1_input` + `fan2_input`, `pwm1_enable`, conflict checks, Full Speed confirmation dialog, and Polkit `auth_admin_keep`. Manual PWM (`1`), `pwm1`, and custom curves remain excluded. |
| Controller-conflict protection | Read-only check detects active/uncertain competing fan controllers (`ohman-helper`, `fancontrol`, `nbfc`, `CoolerControl`, `omen-space-daemon`, `victus-hub`, `omenctl`, stat-only `/dev/ohman-wmi`) and profile managers (`power-profiles-daemon`, `tuned`). Active fan conflicts block fan writes; uncertain presence requires explicit acknowledgement. |
| Raw `pwm1_enable` honesty | Observed raw `pwm1_enable` values (such as `2`) are reported as `ObservedUnresolved` and remain uninterpreted and unmodified until backed by independent upstream verification. |
| No fake `0 RPM` safety claims | `fan*_input = 0` on boards with unverified or mixed firmware reads (`8C78`, whether classified `omen8c78_unresolved_fan` or `omen8c78_rpm_observed`) is surfaced as `UnverifiedZero`, never used to trigger alerts or fan curves. |
| Honest sensor quality | `coretemp`/`k10temp`/`zenpower` package temperature prefers `Package id 0`/`Tctl`/`Tdie` (never substituting an individual core sensor). Unlabeled `acpitz` readings below `20 C` remain visible in raw output but are flagged uncertain. Battery health is explicitly labeled as an estimate. |
| Safe sysfs reads | `SafeSysfs` rejects `..` traversal, absolute overrides, null bytes, leaf symlinks (`O_NOFOLLOW` on Linux x86_64/aarch64/x86/arm/riscv64 + `symlink_metadata`), and symlinks escaping `<FsRoot>/sys/`, while allowing internal `/sys/class/<subsys>/<entry>` links required by real Linux kernels. Reads are capped at `MAX_SYSFS_READ_BYTES = 64 KiB`. |
| Bounded command runner | External `nvidia-smi` calls have a `3,000 ms` timeout (child killed on expiry) and `128 KiB` stdout/stderr cap; zero shell execution. |
| Redaction & safe config | `redact_text` scrubs `/home/<user>`, MAC addresses, and UUIDs while preserving hardware names and spacing. XDG `settings.json` uses atomic temp+rename writes, `16 KiB` load cap, strict numeric clamps, and forces `enable_experimental_writes = false`. |
| Forbid `unsafe` Rust | Workspace `Cargo.toml` sets `unsafe_code = "forbid"`. |
| No shell execution | No `sh -c`, `bash -c`, or interpolated command strings anywhere in the workspace. |
| Panic-free library code | Clippy lints warn on `unwrap_used`, `expect_used`, and `panic` across non-test code. |

## Privileged Helper Isolation (`omendeck-privileged-helper`)

Although v0.1 keeps hardware writes disabled by default in the CLI/UI, the repository defines the hardened helper architecture so future profile switching never falls back to running the whole app as root:

1. **Typed allowlist only:** Accepts a single structured JSON command (`SetPlatformProfile { value, provider }`). Unknown commands, fields exceeding size limits, or shell metacharacters are rejected immediately.
2. **Dynamic choice validation:** Before writing any profile string, the helper reads the target provider's `choices` file and rejects any value not explicitly advertised by the kernel.
3. **Board & capability gate:** Requires an exact allowed provider path under `/sys/class/platform-profile/platform-profile-N/profile` or legacy `/sys/firmware/acpi/platform_profile`. Rejects arbitrary paths, symlinks, and parent directory escapes.
4. **Polkit authorization:** `packaging/polkit/org.raidodex.omendeck.policy` enforces `allow_any=no`, `allow_inactive=no`, and `allow_active=auth_admin_keep`.
5. **Hardened systemd unit:** `packaging/systemd/omendeck-helper.service` applies `NoNewPrivileges=yes`, `ProtectSystem=strict`, `ProtectHome=yes`, `PrivateTmp=yes`, `PrivateNetwork=yes`, `CapabilityBoundingSet=`, `RestrictAddressFamilies=AF_UNIX`, and `ReadWritePaths` restricted strictly to platform-profile paths.
6. **Audit logging & readback:** Logs requested value, provider path, outcome, and post-write readback without logging usernames or serials.

## Diagnostic Redaction

`omendeck-linux doctor --redact` strips or replaces:
- Serial numbers (`product_serial`, `board_serial`, `chassis_serial`)
- Product / machine UUIDs (`product_uuid`, `/etc/machine-id`, `/var/lib/dbus/machine-id`)
- Hostnames and current usernames (`USER`, `LOGNAME`, `HOME` paths)
- MAC addresses and IP-like strings inside diagnostic fields
