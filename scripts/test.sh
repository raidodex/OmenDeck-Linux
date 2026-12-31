#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[test] Checking formatting..."
cargo fmt --all -- --check

echo "[test] Running clippy on default headless workspace..."
cargo clippy --all-targets -- -D warnings

echo "[test] Running headless test suite..."
cargo test

if pkg-config --exists gtk4 libadwaita-1; then
    echo "[test] Running clippy on omendeck-ui..."
    cargo clippy -p omendeck-ui --all-targets -- -D warnings
fi

if command -v desktop-file-validate >/dev/null 2>&1; then
    echo "[test] Validating .desktop entry..."
    desktop-file-validate packaging/deb/io.github.raidodex.OmenDeckLinux.desktop
fi

if command -v appstreamcli >/dev/null 2>&1; then
    echo "[test] Validating AppStream metainfo..."
    appstreamcli validate --no-net packaging/appstream/io.github.raidodex.OmenDeckLinux.metainfo.xml
fi
