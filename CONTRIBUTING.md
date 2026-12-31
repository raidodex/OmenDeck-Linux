# Contributing to OmenDeck Linux

Thank you for helping improve safe, honest Linux hardware support for HP OMEN and Victus laptops.

## Principles
1. Never claim support for a board without real observed evidence.
2. Never add raw EC register offsets or undocumented WMI commands without documented verification, thermal failsafes, and explicit opt-in gating.
3. Keep hardware discovery separate from GTK4 UI code and back every new quirk with a JSON fixture and unit test.
4. Preserve license cleanliness — do not copy GPL-2.0/GPL-3.0 code into this MIT-licensed workspace.

## Submitting Hardware Support
Run the read-only diagnostic command (serials and usernames are redacted by default):

```bash
omendeck-linux doctor --json --redact > board-report.json
```

Review `board-report.json` before attaching it to an issue to verify no personal identifiers remain.

## Local Checks
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
On machines without GTK4/Libadwaita headers, omit `--workspace` or rely on the default headless members in `Cargo.toml`.
