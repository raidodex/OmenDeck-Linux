#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PREINST="$ROOT_DIR/packaging/deb/preinst"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

sh -n "$PREINST"

# Execute verbatim preinst logic against synthetic hwmon trees (no env-var backdoors in preinst).
run_case() {
    local label="$1"
    local action="$2"
    local expected_rc="$3"
    local setup_fn="$4"

    local case_dir="$TMP/$label"
    local mock_hwmon="$case_dir/hwmon"
    mkdir -p "$mock_hwmon"
    "$setup_fn" "$mock_hwmon"

    local patched="$case_dir/preinst"
    sed "s|/sys/class/hwmon|$mock_hwmon|g" "$PREINST" > "$patched"

    local rc=0
    local out
    out="$(sh "$patched" "$action" 2>&1)" || rc=$?
    if [ "$rc" -ne "$expected_rc" ]; then
        echo "FAIL [$label]: expected rc=$expected_rc, got rc=$rc; output=$out" >&2
        exit 1
    fi
    if [ "$expected_rc" -ne 0 ] && ! printf '%s' "$out" | grep -q "pwm1_enable is 0"; then
        echo "FAIL [$label]: missing diagnostic message; output=$out" >&2
        exit 1
    fi
    echo "PASS [$label]: action=$action rc=$rc"
}

s_hp_zero()       { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; printf '0\n' > "$1/hwmon7/pwm1_enable"; }
s_hp_auto()       { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; printf '2\n' > "$1/hwmon7/pwm1_enable"; }
s_hp_manual()     { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; printf '1\n' > "$1/hwmon7/pwm1_enable"; }
s_other_zero()    { mkdir -p "$1/hwmon3"; printf 'coretemp\n' > "$1/hwmon3/name"; printf '0\n' > "$1/hwmon3/pwm1_enable"; }
s_empty_dir()     { :; }
s_hp_no_pwm()     { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; }
s_hp_empty_pwm()  { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; : > "$1/hwmon7/pwm1_enable"; }
s_two_hp_second() {
    mkdir -p "$1/hwmon4" "$1/hwmon9"
    printf 'hp\n' > "$1/hwmon4/name"; printf '2\n' > "$1/hwmon4/pwm1_enable"
    printf 'hp\n' > "$1/hwmon9/name"; printf '0\n' > "$1/hwmon9/pwm1_enable"
}
s_hp_zero_ws()    { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; printf ' 0 \n' > "$1/hwmon7/pwm1_enable"; }
s_hp_garbage()    { mkdir -p "$1/hwmon7"; printf 'hp\n' > "$1/hwmon7/name"; printf 'invalid\n' > "$1/hwmon7/pwm1_enable"; }
s_absent_root()   { rmdir "$1"; }

run_case "hp_zero_upgrade_refused"      "upgrade"       1 s_hp_zero
run_case "hp_zero_install_refused"      "install"       1 s_hp_zero
run_case "hp_zero_ws_upgrade_refused"   "upgrade"       1 s_hp_zero_ws
run_case "hp_zero_abort_allowed"        "abort-upgrade" 0 s_hp_zero
run_case "hp_zero_remove_allowed"       "remove"        0 s_hp_zero
run_case "hp_auto_upgrade_allowed"      "upgrade"       0 s_hp_auto
run_case "hp_manual_upgrade_allowed"    "upgrade"       0 s_hp_manual
run_case "other_zero_upgrade_allowed"   "upgrade"       0 s_other_zero
run_case "empty_hwmon_allowed"          "upgrade"       0 s_empty_dir
run_case "hp_no_pwm_allowed"            "upgrade"       0 s_hp_no_pwm
run_case "hp_empty_pwm_allowed"         "upgrade"       0 s_hp_empty_pwm
run_case "hp_garbage_pwm_allowed"       "upgrade"       0 s_hp_garbage
run_case "second_hp_zero_refused"       "upgrade"       1 s_two_hp_second
run_case "absent_hwmon_root_allowed"    "install"       0 s_absent_root

echo "[test-preinst] All 14 preinst safeguard test cases passed."
