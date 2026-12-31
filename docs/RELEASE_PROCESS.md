# Release Process

## Pre-Release Verification Gate

Every OmenDeck Linux release must pass the Ubuntu 24.04 CI workflow (`.github/workflows/ci.yml`):

1. **Headless Rust job (`ubuntu-24.04`):**
   - `cargo fmt --all -- --check`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test`
   - `cargo build --release -p omendeck-cli -p omendeck-privileged-helper`
2. **GTK4 UI & `.deb` job (`ubuntu-24.04`):**
   - `cargo clippy -p omendeck-ui --all-targets -- -D warnings`
   - `cargo build --release -p omendeck-ui`
   - `desktop-file-validate packaging/deb/io.github.raidodex.OmenDeckLinux.desktop`
   - `appstreamcli validate --no-net packaging/appstream/io.github.raidodex.OmenDeckLinux.metainfo.xml`
   - `./scripts/package.sh`
   - `dpkg-deb -c dist/*.deb`
   - `lintian --no-tag-display-limit dist/*.deb || true`
3. **Artifact Checksums:**
   - `./scripts/package.sh` writes `dist/SHA256SUMS.txt` alongside `omendeck-linux_<version>_amd64.deb`.

## Honesty Checklist Before Tagging a Release

- Never mark a board `SupportedVerified` unless real physical output from the **tagged binary** has been reviewed.
- Keep `omendeck-helper.service` disabled by default in `.deb` `postinst`.
- Ensure `LICENSE` (MIT) remains clean of any GPL-copied code.
- Attach `SHA256SUMS.txt` and clear release notes documenting what is read-only vs enabled, what was physically tested, and what remains unverified.

## Current `0.1.0` Status

- **Verified in Ubuntu 24.04.5 LTS CI (`rustc 1.101.0`, `gtk4 4.14.5`, `libadwaita-1 1.5.0`, `lintian 2.117.0ubuntu1.6`):**
  - `cargo fmt --all -- --check`, `cargo build --workspace --locked`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo test --workspace --doc --locked`, `cargo audit` (RustSec).
  - Synthetic `8C78` CLI smoke test verifying `unverified_zero`, zero serial leak, and `profile set` refusal.
  - `desktop-file-validate`, `appstreamcli validate --no-net`, stripped `.deb` build, `lintian` (0 errors, 0 warnings), `apt-get install`, Xvfb GUI smoke (`Ctrl+1..8`, `Ctrl+Q` clean exit, screenshots), and `apt-get purge` cleanup.
- **Pending before tagging / public release:**
  - Physical validation on HP OMEN 16-wf1096TX (`8C78`, Ubuntu 24.04.5, kernel `7.0.0-56-generic`) per [HARDWARE_VALIDATION_8C78.md](HARDWARE_VALIDATION_8C78.md).
  - Live Wayland session visual check on physical desktop hardware.
