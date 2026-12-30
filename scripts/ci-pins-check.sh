#!/usr/bin/env bash
# Every tool a workflow installs is named by version, and every job has a time limit.
#
# # What it checks, in each `.github/workflows/*.yml`
#
# 1. Every `toolchain:` input is the channel `rust-toolchain.toml` pins, or
#    `nightly` for the jobs that need it. `stable` is refused: the toolchain file
#    overrides it, so the job downloads a compiler it never runs, and the build
#    cache is keyed on that compiler and thrown away at each Rust release.
# 2. Every `cargo install` names a `--version`. Without one it builds whatever
#    release is newest that day, so the tool changes between two runs of the same
#    commit. A tool installed by `taiki-e/install-action` needs no version: the
#    action is pinned by commit, and that commit carries the version and checksum
#    of each tool it knows.
# 3. Every job has `timeout-minutes`. Without it a hung download or a test that
#    never ends holds the job for six hours.
#
# A comment is not read: what follows a `#` after whitespace is cut off first.
set -euo pipefail

ROOT="${CI_PINS_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT"

status=0
fail() {
  echo "ERROR: $*" >&2
  status=1
}

pinned="$(sed -n 's/^channel *= *"\([^"]*\)".*/\1/p' rust-toolchain.toml)"
if [ -z "$pinned" ]; then
  echo "ERROR: could not read the channel from rust-toolchain.toml; the pattern in this script no longer matches the file" >&2
  exit 1
fi

shopt -s nullglob
workflows=(.github/workflows/*.yml)
if [ "${#workflows[@]}" -eq 0 ]; then
  fail "no .github/workflows/*.yml found; the pattern in this script no longer matches the tree"
fi

for workflow in "${workflows[@]}"; do
  code="$(sed -E -e 's/^[[:space:]]*#.*$//' -e 's/[[:space:]]+#.*$//' "$workflow")"

  while IFS=: read -r lineno _ value; do
    value="$(printf '%s' "$value" | tr -d "\"' ")"
    case "$value" in
      "$pinned" | nightly) ;;
      *) fail "$workflow:$lineno: toolchain '$value' is neither rust-toolchain.toml's $pinned nor nightly" ;;
    esac
  done < <(grep -nE '^[[:space:]]+toolchain:' <<< "$code" || true)

  while IFS=: read -r lineno line; do
    if ! grep -qE -- '--version[= ][0-9]+\.[0-9]+\.[0-9]+' <<< "$line"; then
      fail "$workflow:$lineno: 'cargo install' names no --version"
    fi
  done < <(grep -nE 'cargo install ' <<< "$code" || true)

  while read -r job; do
    fail "$workflow: job '$job' has no timeout-minutes"
  done < <(awk '
    /^jobs:/ { in_jobs = 1; next }
    !in_jobs { next }
    /^  [A-Za-z0-9_-]+:/ {
      if (job != "" && !limited) print job
      job = $1; sub(/:$/, "", job); limited = 0
    }
    /^    timeout-minutes:/ { limited = 1 }
    END { if (job != "" && !limited) print job }
  ' <<< "$code")
done

if [ "$status" -eq 0 ]; then
  echo "ci-pins-check: every workflow names its compiler and tools by version, and every job has a time limit"
fi
exit "$status"
