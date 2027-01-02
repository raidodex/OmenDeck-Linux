#!/usr/bin/env bash
set -euo pipefail

# Lightweight repository hygiene guard for tracked files.
# Blocks high-confidence accidental local paths, session files, and private drafts
# without flagging ordinary engineering terms such as "prompt", "response", or "model".

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

python3 - <<'PY'
import os, re, subprocess, sys

files = [f for f in subprocess.check_output(["git", "ls-files", "-z"]).decode("utf-8", "replace").split("\x00") if f]
errors = []

FORBIDDEN_PATH_RX = re.compile(
    r"(^|/)(transcript\.jsonl|conversation\.jsonl|messages\.json|"
    r"AGENTS\.md|GEMINI\.md|CLAUDE\.md|CODEX\.md|\.aider[^/]*)$|"
    r"(^|/)(\.codex|\.claude|\.cursor|\.gemini|\.antigravity|scratchpad|audits)(/|$)",
    re.I,
)

# High-confidence content patterns (case-insensitive where appropriate).
CONTENT_RULES = [
    ("windows_user_path", re.compile(r"[A-Za-z]:[/\\]Users[/\\][^/\\\s\"'`]+", re.I)),
    ("macos_user_path", re.compile(r"(?<![A-Za-z0-9._-])/Users/[A-Za-z0-9._-]+/")),
    ("linux_personal_home", re.compile(r"(?<![A-Za-z0-9._-])/home/(?!runner(?:/|$)|<)[A-Za-z0-9._-]+/")),
    ("github_token", re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b|\bgithub_pat_[A-Za-z0-9_]{20,}\b")),
    ("private_key_block", re.compile(r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----")),
    ("local_agent_dir", re.compile(r"\.(?:gemini|antigravity|codex|claude)/[A-Za-z0-9._-]+")),
    ("conversation_header", re.compile(r"^(?:System prompt|Developer prompt|User prompt|Context summary|Session transcript):", re.I)),
]

# Synthetic unit-test fixtures that intentionally test username/path redaction.
ALLOW_LINUX_HOME = {"crates/omendeck-core/src/redact.rs"}
# This script contains the detection patterns themselves.
SELF_SKIP = {"scripts/check-repo-hygiene.sh"}

for path in files:
    if FORBIDDEN_PATH_RX.search(path):
        errors.append(f"{path}: forbidden tracked path")
        continue
    if path in SELF_SKIP:
        continue
    if not os.path.isfile(path):
        continue
    raw = open(path, "rb").read()
    if b"\x00" in raw[:4096] or path.lower().endswith((".png", ".jpg", ".jpeg", ".ico", ".svgz")):
        continue
    text = raw.decode("utf-8", errors="replace")
    for lineno, line in enumerate(text.splitlines(), 1):
        for rule_name, rx in CONTENT_RULES:
            if rule_name == "linux_personal_home" and path in ALLOW_LINUX_HOME:
                continue
            if rx.search(line):
                errors.append(f"{path}:{lineno}: matched rule '{rule_name}'")

if errors:
    print("Repository hygiene check failed:", file=sys.stderr)
    for err in errors:
        print(f"  - {err}", file=sys.stderr)
    sys.exit(1)

print(f"[hygiene] OK ({len(files)} tracked files checked)")
PY
