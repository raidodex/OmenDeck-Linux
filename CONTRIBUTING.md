# Contributing to OmenDeck Linux

Thank you for helping expand safe, evidence-backed Linux hardware support for HP OMEN and Victus laptops.

## Ways to Contribute

1. **Hardware compatibility reports:** Run the read-only validation steps in [docs/HARDWARE_VALIDATION_PROTOCOL.md](docs/HARDWARE_VALIDATION_PROTOCOL.md) and submit a redacted report via the **Hardware Compatibility Report** GitHub issue template (or [docs/HARDWARE_REPORT_TEMPLATE.md](docs/HARDWARE_REPORT_TEMPLATE.md)).
2. **Documentation:** Improve troubleshooting notes, clarity, or matrix entries backed by real redacted evidence (never promote unverified models as compatible).
3. **Synthetic hardware fixtures:** Add offline mock `/sys` and `/proc` test scenarios in `crates/omendeck-hardware/tests/fixtures_multiboard.rs` (or a sibling test file) using strictly synthetic data — never commit raw personal dumps.
4. **Automated tests:** Add unit, integration, redaction, or security regression tests without weakening existing assertions.
5. **Bug fixes:** Fix reproducible telemetry parsing, UI honesty, or packaging bugs with minimal targeted diffs and regression tests.
6. **Pull requests:** Open focused PRs against `main` describing the problem, evidence, verification output, and confirming all safety boundaries remain intact.

## Contributor Workflow

1. **Feature branches:** Create a focused branch from `main` (or fork the repository) for each change — do not push directly to `main` or publish releases without maintainer coordination.
2. **Pull requests:** Open a PR against `main` with a clear summary, scope, test output, and confirmation that safety gates remain intact.
3. **Code review:** All PRs require code review before merging.
4. **Physical validation for hardware-facing changes:** Changes that affect hardware discovery, `hwmon`/sensor parsing, `platform_profile` handling, or control allowlists require redacted physical hardware evidence (in addition to synthetic fixture tests) before merging or enabling behavior on any board.

Good starter areas include Linux telemetry parsing, `hwmon` edge cases, synthetic hardware compatibility fixtures, documentation, and diagnostics.

## Safety Constraints (Non-Negotiable)

In `v0.2.0-beta.2`, `platform_profile` writes are enabled **only** for the explicitly allowlisted HP OMEN `8C78` through `omendeck-privileged-helper` and Polkit (`auth_admin_keep`). CLI profile switching has passed physical validation on one `8C78` (`BIOS F.20`) machine; **GUI profile switching remains pending separate physical validation**.

Contributors must follow these rules:

- **Preserve the existing allowlisted `8C78` `platform_profile` implementation.**
- **Do not extend profile-write support to additional boards** without source-level review, automated tests, physical hardware validation, and maintainer approval.
- **Do not bypass existing DMI checks, provider validation, privileged-helper restrictions, or Polkit authorization.**
- **Do not claim GUI physical validation** for profile switching until separately established.
- **Keep fan-control writes unconditionally disabled** (`Full Speed` and explicit `Auto` remain disabled by safety; no max-fan toggles).
- **Raw Embedded Controller (EC) / undocumented WMI mailbox writes and custom fan curves remain prohibited.**
- No custom DKMS kernel modules and no blacklisting/replacing `hp_wmi`.
- No direct opens or ioctls against `/dev/ohman-wmi` (stat-only presence check only).
- Never run the GTK4 GUI as root (`sudo` / `pkexec`).
- Do not interpret raw `pwm1_enable` values without independent upstream evidence.
- Do not mark read-only telemetry as write support, or infer compatibility for an entire HP model family from one board.
- Do not add analytics, telemetry uploads, or disable default report redaction.

## Building & Testing Locally

### Headless Rust Workspace (works on Linux, macOS, Windows without GTK4 headers)

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
cargo test --doc --locked
```

### Full Workspace Including GTK4 / Libadwaita UI (Ubuntu 24.04 LTS)

Install build dependencies (`build-essential pkg-config libgtk-4-dev libadwaita-1-dev desktop-file-utils appstream lintian`), then run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --doc --locked
```

*(Optionally run `cargo audit` if installed and check `./scripts/package.sh` when changing code or packaging.)*

## Privacy & Redaction Rules

- Export diagnostics with `omendeck-linux doctor --json` (redaction is enabled by default; `--unredacted` is opt-in and must never be posted publicly).
- Always inspect JSON reports and screenshots manually before attaching them to a public issue or PR.
- Preserve license cleanliness: this project is MIT-licensed — do **not** copy GPL-2.0 / GPL-3.0 code from third-party HP OMEN Linux projects.

## Attribution

We do not list external testers' names or GitHub usernames in contributor records until their preferred attribution is explicitly confirmed.
