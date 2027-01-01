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

## Current `0.1.3` Pre-release Status

- **Published beta:** [v0.1.3-beta.1](https://github.com/raidodex/OmenDeck-Linux/releases/tag/v0.1.3-beta.1) (Pre-release, pinned to commit `d1fe7d90eb671ee1ac8108ad106cf78db4fcf7d1`, Ubuntu 24.04.5 LTS CI passed), adding `CycleCountStatus` / `cycles_display()` honest battery `cycle_count = 0` presentation per Linux `sysfs-class-power` ABI, recording Snapshot 3 and the redacted external HP battery diagnostic comparison (`590` vs sysfs `0`; `590` never substituted), and updating `SECURITY.md` reporting contact.
- **Earlier betas (preserved):** `v0.1.0-beta.1`, `v0.1.1-beta.1`, and `v0.1.2-beta.1` remain unchanged on GitHub Releases.
- **Single-machine disclosure:** All three physical `8C78` (`BIOS F.20`) snapshots were collected on the **same machine with `/dev/ohman-wmi` present**. Independent `hp_wmi`-only fan verification is not claimed. All write controls remain `DisabledBySafety`.
- **Release notes & tester guide:** [RELEASE_NOTES_v0.1.3-beta.1.md](RELEASE_NOTES_v0.1.3-beta.1.md) and [BETA_TESTING.md](BETA_TESTING.md).
- **Pending follow-up physical validation:** Independent `hp_wmi`-only fan verification (without `/dev/ohman-wmi`), idle-vs-load RPM sweep, ACPI `_BIX` dump to clarify `cycle_count = 0` vs external HP `590`, Wayland/X11 session note, and reports from additional HP OMEN / Victus board IDs.
