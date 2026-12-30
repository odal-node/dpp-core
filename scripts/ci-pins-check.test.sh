#!/usr/bin/env bash
# Self-test for scripts/ci-pins-check.sh.
#
# Each case builds a small tree, breaks one thing in it and asserts what the
# check says. No network, no cargo.
set -euo pipefail

CHECK="$(cd "$(dirname "$0")" && pwd)/ci-pins-check.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

pass=0
fail=0

# A tree the check must accept.
scaffold() {
  local root="$1"
  mkdir -p "$root/.github/workflows"
  printf '%s\n' '[toolchain]' 'channel = "1.100.0"' > "$root/rust-toolchain.toml"
  cat > "$root/.github/workflows/ci.yml" <<'EOF'
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - uses: dtolnay/rust-toolchain@0000000000000000000000000000000000000000
        with:
          toolchain: 1.100.0
      # `cargo install some-tool` in a comment installs nothing.
      - run: cargo install cargo-fuzz --locked --version 0.13.2
  fuzz:
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - uses: dtolnay/rust-toolchain@0000000000000000000000000000000000000000
        with:
          toolchain: nightly
EOF
}

run_case() {
  local name="$1" expect="$2" mutate="$3"
  local root="$TMP/$name" got
  scaffold "$root"
  (cd "$root" && eval "$mutate")
  if CI_PINS_ROOT="$root" bash "$CHECK" > /dev/null 2>&1; then got=accept; else got=reject; fi
  if [ "$got" = "$expect" ]; then
    echo "ok:   $name ($got)"
    pass=$((pass + 1))
  else
    echo "FAIL: $name: the check said $got, expected $expect"
    fail=$((fail + 1))
  fi
}

F=.github/workflows/ci.yml

# Without this case the others would pass against a check that rejects everything.
run_case "a_pinned_tree_is_accepted" accept "true"

run_case "a_toolchain_on_stable_is_refused" reject \
  "sed -i 's/toolchain: 1.100.0/toolchain: stable/' $F"
run_case "a_toolchain_bump_without_the_workflows_is_refused" reject \
  "sed -i 's/1.100.0/1.100.1/' rust-toolchain.toml"
run_case "a_quoted_toolchain_with_a_comment_is_accepted" accept \
  "sed -i 's/toolchain: 1.100.0/toolchain: \"1.100.0\" # the pin/' $F"

run_case "an_install_without_a_version_is_refused" reject \
  "sed -i 's/ --version 0.13.2//' $F"
run_case "a_version_only_in_a_comment_is_refused" reject \
  "sed -i 's/ --version 0.13.2/ # --version 0.13.2/' $F"

run_case "a_job_without_a_limit_is_refused" reject \
  "sed -i '0,/    timeout-minutes: 30/{/    timeout-minutes: 30/d}' $F"
run_case "a_last_job_without_a_limit_is_refused" reject \
  "printf '%s\n' '  last:' '    runs-on: ubuntu-latest' >> $F"
run_case "a_limit_on_a_step_is_not_one_on_the_job" reject \
  "printf '%s\n' '  last:' '    runs-on: ubuntu-latest' '    steps:' '      - run: true' '        timeout-minutes: 5' >> $F"

run_case "a_tree_without_workflows_is_refused" reject "rm $F"

echo
echo "$pass passed, $fail failed"
[ "$fail" -eq 0 ]
