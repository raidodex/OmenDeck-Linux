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

- **Verified locally (Windows 11 x64, `rustc 1.101.0`, `cargo 1.101.0`, `clippy 0.1.101`, portable `MinGW-w64 gcc 16.2.0`):**
  - `cargo fmt --all` / `cargo check --all-targets` / `cargo clippy --all-targets -- -D warnings`: exit `0` (zero warnings, zero `#[allow]` overrides).
  - `cargo test`: `18 passed, 0 failed, 0 ignored` (1 POSIX `#[cfg(unix)]` test compiled/run only on Linux).
  - `cargo build --release -p omendeck-cli -p omendeck-privileged-helper`: exit `0`.
  - Live CLI & hostile helper smoke tests against synthetic `8C78` root: all passed.
  - `bash -n` syntax validation across all 5 scripts (`build.sh`, `test.sh`, `package.sh`, `postinst`, `prerm`): exit `0`.
- **Blocked / pending on Ubuntu 24.04 LTS:**
  - `omendeck-ui` GTK4/Libadwaita compilation and runtime screen inspection.
  - POSIX `#[cfg(unix)]` symlink & `chmod 000` integration test.
  - `desktop-file-validate`, `appstreamcli validate`, `dpkg-deb`, `lintian`, `dist/omendeck-linux_0.1.0_amd64.deb`, `dist/SHA256SUMS.txt`, disposable install/uninstall test.
  - Live physical `8C78` hardware validation.
