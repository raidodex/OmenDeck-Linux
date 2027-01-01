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

## Current `0.1.2` Pre-release Status

- **Published beta:** [v0.1.2-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.2-beta.1) (Pre-release, pinned to commit `716051ee6c60000ab0e4ada5c88c0b47f0075b09`, Ubuntu 24.04.5 LTS CI passed), consolidating default CLI diagnostic redaction, anomalous idle GPU power detection (`590.01 W` investigation), generalized non-`8C78` capability messages, multi-board synthetic fixtures, validation infrastructure, and the second physical `8C78` evidence snapshot.
- **Earlier betas (preserved):** `v0.1.0-beta.1` and `v0.1.1-beta.1` remain unchanged on GitHub Releases.
- **Single-machine disclosure:** Both physical `8C78` (`BIOS F.20`) snapshots were collected on the **same machine with `/dev/ohman-wmi` present**. Independent `hp_wmi`-only fan verification is not claimed. All write controls remain `DisabledBySafety`.
- **Release notes & tester guide:** [RELEASE_NOTES_v0.1.2-beta.1.md](RELEASE_NOTES_v0.1.2-beta.1.md) and [BETA_TESTING.md](BETA_TESTING.md).
- **Pending follow-up physical validation:** Independent `hp_wmi`-only fan verification (without `/dev/ohman-wmi`), idle-vs-load RPM sweep, remaining GUI tab screenshots (`GPU`, `Battery`, `Hardware`, `Diagnostics`, `Settings`), Wayland/X11 check, and reports from additional HP OMEN / Victus board IDs.
