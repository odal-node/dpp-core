#!/usr/bin/env bash
# Self-test for scripts/package-check.sh.
#
# Packages a workspace of two crates, one of which calls the other, again and again at
# one version number, as a release that is tried a second time does. Each run has to
# judge the crates as they are then, and to leave nothing behind.
set -euo pipefail

GATE="$(cd "$(dirname "$0")" && pwd)/package-check.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Nothing here has a dependency to fetch.
export CARGO_HOME="$TMP/home" CARGO_NET_OFFLINE=true
unset CARGO_TARGET_DIR

crate() {
    mkdir -p "$TMP/workspace/$1/src"
    {
        printf '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2024"\n' "$1"
        printf 'license = "MIT"\ndescription = "x"\n%s\n' "$2"
    } > "$TMP/workspace/$1/Cargo.toml"
}
crate called ''
crate caller '[dependencies]
called = { path = "../called", version = "0.1.0" }'
printf '[workspace]\nmembers = ["called", "caller"]\nresolver = "3"\n' > "$TMP/workspace/Cargo.toml"
printf 'pub fn call() {\n    called::kept()\n}\n' > "$TMP/workspace/caller/src/lib.rs"

# What another run unpacked at the same time: the same crates, and newer than any start.
other="$CARGO_HOME/registry/src/-0123456789abcdef"
mkdir -p "$other/called-0.1.0" "$other/caller-0.1.0"
touch -d '1 hour' "$other"

pass=0
fail=0

# run_case <name> <accept|reject> <the function the called crate has>
run_case() {
    local name="$1" expect="$2" got left
    printf 'pub fn %s() {}\n' "$3" > "$TMP/workspace/called/src/lib.rs"
    if (cd "$TMP/workspace" && bash "$GATE" > "$TMP/log" 2>&1); then
        got=accept
    else
        got=reject
    fi
    left="$(find "$TMP/workspace/target" "$CARGO_HOME/registry/src" -mindepth 1 -maxdepth 1 \
        -not -path "$other")"
    if [ ! -d "$other/called-0.1.0" ]; then
        echo "FAIL: $name: the sources of another run are gone"
        fail=$((fail + 1))
    elif [ "$got" = "$expect" ] && [ -z "$left" ]; then
        echo "ok:   $name ($expect)"
        pass=$((pass + 1))
    else
        echo "FAIL: $name: the check said $got, expected $expect; left behind: ${left:-nothing}"
        sed 's/^/      /' "$TMP/log"
        fail=$((fail + 1))
    fi
}

run_case "two crates that fit" accept kept
run_case "the function that is called is gone, at the same version" reject renamed
run_case "it is back, at the same version" accept kept

echo "$pass passed, $fail failed"
[ "$fail" -eq 0 ]
