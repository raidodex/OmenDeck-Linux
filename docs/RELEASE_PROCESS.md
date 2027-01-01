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

## Current `0.1.1` Beta Candidate Status (Not Yet Published)

- **Baseline code commit:** `e0d6bfabf507e2546f136d4a78772cbe8e1b4c87` (verified in, Ubuntu 24.04.5 LTS CI passed).
- **Existing published beta:** `v0.1.0-beta.1` remains unchanged on GitHub Releases.
- **Included in `0.1.1` (`v0.1.1-beta.1` candidate):** `omen8c78_rpm_observed` refinement, `coretemp` `Package id 0` selection fix, uncertain unlabeled `acpitz` annotations, explicit estimated battery health, missing `cycle_count` (`None`) test, clearer pending CPU sampling, capability matrix cleanup, and redacted fixture `tests/fixtures/8c78-physical-positive-rpm-bios-f20.json`.
- **Single-machine disclosure:** First physical `8C78` (`BIOS F.20`) report came from **one machine with `/dev/ohman-wmi` present**. Independent `hp_wmi`-only fan verification is not claimed. All write controls remain `DisabledBySafety`.
- **Release notes & tester guide:** [RELEASE_NOTES_v0.1.1-beta.1.md](RELEASE_NOTES_v0.1.1-beta.1.md) and [BETA_TESTING.md](BETA_TESTING.md).
- **Pending before tagging/publishing `v0.1.1-beta.1`:** Explicit maintainer approval to tag and publish the GitHub Pre-release; follow-up physical validation (clean boot without `/dev/ohman-wmi`, idle-vs-load RPM sweep, Wayland/X11 GUI check).
