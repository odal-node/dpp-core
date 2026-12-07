#!/usr/bin/env bash
# Self-test for scripts/release-image-check.sh.
#
# Puts a stand-in `gh` first on PATH that answers from a file, so no request leaves
# the machine, and asks the gate about a one-commit repository. The refusals are the
# cases that matter: the gate runs only when a release is cut, so one that accepts
# everything would be found out after the crates were published. Each way a run can
# fail to vouch for the commit is one case, and so is each way of not being able to ask.
set -euo pipefail

GATE="$(cd "$(dirname "$0")" && pwd)/release-image-check.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

repo="$TMP/repo"
git init -q -b main "$repo"
git -C "$repo" commit -q --allow-empty -m "first"
head="$(git -C "$repo" rev-parse HEAD)"
other=2222222222222222222222222222222222222222

# The stand-in: prints the answer file, or fails the way `gh` does when it cannot ask,
# and records how it was called.
mkdir "$TMP/bin"
cat > "$TMP/bin/gh" << 'STUB'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$STUB_LOG"
if [ "${STUB_EXIT:-0}" != 0 ]; then
    echo "gh: ${STUB_ERROR:-HTTP 500}" >&2
    exit "$STUB_EXIT"
fi
cat "$STUB_ANSWER"
STUB
chmod +x "$TMP/bin/gh"

# A PATH with what the gate needs and no `gh`, for the machine that has not got one.
mkdir "$TMP/nogh"
for tool in git jq timeout; do ln -s "$(command -v "$tool")" "$TMP/nogh/$tool"; done

# run_json <head sha> <status> <conclusion or null> <created_at>: one run as the API lists it.
run_json() {
    jq -nc --arg sha "$1" --arg status "$2" --arg created "$4" --argjson conclusion "${3:-null}" \
        '{id: 1, head_sha: $sha, status: $status, conclusion: $conclusion, created_at: $created,
          html_url: "https://example.test/run/1"}'
}
# answer <name> <run json>...: the file `gh` prints for a case.
answer() {
    local name="$1"
    shift
    jq -nc '{total_count: ($ARGS.positional | length), workflow_runs: $ARGS.positional}' \
        --jsonargs "$@" > "$TMP/$name.json"
}

early=2026-12-01T10:00:00Z
late=2026-12-02T10:00:00Z

answer success "$(run_json "$head" completed '"success"' $early)"
answer failure "$(run_json "$head" completed '"failure"' $early)"
answer cancelled "$(run_json "$head" completed '"cancelled"' $early)"
answer timed_out "$(run_json "$head" completed '"timed_out"' $early)"
answer skipped "$(run_json "$head" completed '"skipped"' $early)"
answer running "$(run_json "$head" in_progress null $early)"
answer queued "$(run_json "$head" queued null $early)"
answer none
answer other_commit "$(run_json $other completed '"success"' $early)"
answer failed_after_pass \
    "$(run_json "$head" completed '"success"' $early)" "$(run_json "$head" completed '"failure"' $late)"
answer passed_after_fail \
    "$(run_json "$head" completed '"failure"' $early)" "$(run_json "$head" completed '"success"' $late)"
answer pass_beside_other \
    "$(run_json "$head" completed '"success"' $early)" "$(run_json $other completed '"failure"' $late)"
printf 'not json at all' > "$TMP/garbage.json"
printf '[]' > "$TMP/array.json"
printf '{"message":"Not Found","status":"404"}' > "$TMP/not_found.json"

pass=0
fail=0

# run_case <name> <accept|reject> <answer file> [VAR=value...]
run_case() {
    local name="$1" expect="$2" file="$3"
    shift 3
    local got
    : > "$TMP/log"
    if (cd "$repo" && env -i PATH="$TMP/bin:$PATH" HOME="$TMP" STUB_ANSWER="$TMP/$file.json" \
        STUB_LOG="$TMP/log" "$@" bash "$GATE" > "$TMP/out" 2>&1); then
        got=accept
    else
        got=reject
    fi
    if [ "$got" = "$expect" ]; then
        echo "ok:   $name ($expect)"
        pass=$((pass + 1))
    else
        echo "FAIL: $name — gate said $got, expected $expect"
        sed 's/^/      | /' "$TMP/out"
        fail=$((fail + 1))
    fi
}

run_case "a run that succeeded on this commit" accept success
run_case "a run that failed on this commit" reject failure
run_case "a run that was cancelled" reject cancelled
run_case "a run that timed out" reject timed_out
run_case "a run that was skipped" reject skipped
run_case "a run still in progress" reject running
run_case "a run still queued" reject queued
run_case "no run on this commit" reject none
run_case "a run on another commit, though the answer lists it" reject other_commit
run_case "a pass followed by a failure on the same commit" reject failed_after_pass
run_case "a failure followed by a pass on the same commit" accept passed_after_fail
run_case "a pass here beside a failure on another commit" accept pass_beside_other
run_case "an answer that is not JSON" reject garbage
run_case "an answer that is not a list of runs" reject array
run_case "a workflow that main does not have" reject not_found STUB_EXIT=1 STUB_ERROR="HTTP 404: Not Found"
run_case "a machine that cannot reach GitHub" reject success STUB_EXIT=1 STUB_ERROR="error connecting to api.github.com"
run_case "a gh that is not signed in" reject success STUB_EXIT=4 STUB_ERROR="run: gh auth login"

# The question asked is the right one, or a pass proves nothing about this commit.
run_case "the query" accept success
if grep -qF "/actions/workflows/image-build.yml/runs?head_sha=$head" "$TMP/log"; then
    echo "ok:   the query names the workflow and this commit"
    pass=$((pass + 1))
else
    echo "FAIL: the query did not name the workflow and this commit: $(cat "$TMP/log")"
    fail=$((fail + 1))
fi

# The workflow's name is an input, so a rename here is one edit.
run_case "another workflow name" accept success IMAGE_BUILD_WORKFLOW=other.yml
if grep -qF "/actions/workflows/other.yml/runs" "$TMP/log"; then
    echo "ok:   the query follows the workflow name it is given"
    pass=$((pass + 1))
else
    echo "FAIL: the query ignored IMAGE_BUILD_WORKFLOW: $(cat "$TMP/log")"
    fail=$((fail + 1))
fi

# No `gh` at all: the success answer is there, and nothing can read it.
if (cd "$repo" && env -i PATH="$TMP/nogh" HOME="$TMP" "$(command -v bash)" "$GATE" > "$TMP/out" 2>&1); then
    echo "FAIL: a machine with no gh — gate said accept, expected reject"
    fail=$((fail + 1))
else
    echo "ok:   a machine with no gh (reject)"
    pass=$((pass + 1))
fi

echo "release-image-check.test: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
