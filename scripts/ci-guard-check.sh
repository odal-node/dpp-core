#!/usr/bin/env bash
# Every guard script in scripts/ must run in CI, or say why it does not.
#
# `just check` is the gate a contributor runs and CI is the gate a pull request
# meets. They are two hand-written lists, and nothing relates them: a guard
# script that runs in `just check` and in no workflow lets a pull request that
# breaks it pass CI, stopped only if its author happened to run `just check`.
#
# The rule: every `scripts/*.sh` that is not a self-test (`*.test.sh`) is named
# on a line of a workflow under `.github/workflows/` that is not a comment, or is
# listed below as local-only, with the reason. A script named only in a comment
# does not count; that is documentation, not a run. A listed script that no
# longer exists is an error too, so an exception cannot outlive what it excuses.
#
# What this cannot see: a guard whose body lives in the justfile rather than in a
# script, such as `plugin-gates-self-test`.
#
# Do not widen the list below to make a new script pass. A script that guards the
# repository belongs in CI; the entries are for what cannot or should not run
# there. A list that grows is this check failing at its job.
set -euo pipefail

ROOT="${CI_GUARD_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT"

# "<script>|<why it does not run in CI>"
local_only=(
  "check-tree.sh|records the working tree id for the local pre-commit hook; CI does not use hooks and has no commits to gate"
  "release-head-check.sh|the pre-release hook runs it, on the machine that publishes: it compares that checkout with origin, and a pull request has nothing to release. CI runs its self-test"
  "release-image-check.sh|the pre-release hook runs it, on the machine that publishes: it asks GitHub whether the image-build workflow passed on the commit being released, and a pull request has no release commit. CI runs its self-test"
)

status=0

# What the workflows run: every line with its comment cut off, a whole-line one
# or one after the command (`run: true # scripts/a-check.sh` runs nothing). A
# comment starts at a `#` that follows whitespace, in YAML and in the shell alike.
# Cutting at one inside a quoted string can only hide a real run, so the error
# that follows is a false alarm, never a false pass.
workflow_lines="$(cat .github/workflows/*.yml | sed -E -e 's/^[[:space:]]*#.*$//' -e 's/[[:space:]]+#.*$//')"

is_local_only() {
  local entry
  for entry in "${local_only[@]}"; do
    [ "${entry%%|*}" = "$1" ] && return 0
  done
  return 1
}

for entry in "${local_only[@]}"; do
  name="${entry%%|*}"
  if [ ! -f "scripts/$name" ]; then
    echo "ERROR: $name is listed as local-only but scripts/$name does not exist — remove the entry." >&2
    status=1
  fi
done

for path in scripts/*.sh; do
  name="$(basename "$path")"
  case "$name" in *.test.sh) continue ;; esac
  # A here-string, not a pipe: under `pipefail`, `grep -q` exiting at the first
  # match can SIGPIPE the writer, and the pipeline then reads as "not found".
  if grep -qF "scripts/$name" <<< "$workflow_lines"; then
    continue
  fi
  if is_local_only "$name"; then
    continue
  fi
  echo "ERROR: scripts/$name is run by no workflow." >&2
  echo "       Add a job that runs it, as the neighbouring guards do, or list it in" >&2
  echo "       scripts/ci-guard-check.sh as local-only and say why." >&2
  status=1
done

exit "$status"
