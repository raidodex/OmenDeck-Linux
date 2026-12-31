#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "[build] Building headless crates (CLI + privileged helper)..."
cargo build --release -p omendeck-cli -p omendeck-privileged-helper

if pkg-config --exists gtk4 libadwaita-1; then
    echo "[build] GTK4 and Libadwaita detected; building omendeck-ui..."
    cargo build --release -p omendeck-ui
else
    echo "[build] GTK4/Libadwaita dev headers not found; skipping omendeck-ui."
    echo "[build] Install on Ubuntu 24.04: sudo apt-get install -y libgtk-4-dev libadwaita-1-dev pkg-config"
fi
