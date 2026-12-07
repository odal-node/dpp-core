#!/usr/bin/env bash
# Refuse a release unless the image-build workflow passed on the commit being released.
#
# A release publishes the crates and tags them after, so a check that runs on the tag
# comes too late: `.github/workflows/image-build.yml` builds the harness image from
# every commit pushed to main and runs the W3C VC-JOSE-COSE suite against it, and this
# is what makes a red run stop a release. It is a step of the pre-release hook (`just
# pre-release`), after `release-head-check.sh` has shown that HEAD is origin's main, so
# HEAD is the commit that workflow ran on. It runs in a dry run too, so the dry run
# shows the refusal instead of skipping the question.
#
# Passes only when the most recent run of that workflow on HEAD has finished and its
# conclusion is `success`. Everything else refuses, and each way of not knowing is one:
#
#   - no run on this commit: the push has not started one yet, or the workflow was not
#     on main when the commit landed (the API answers 404 or an empty list);
#   - a run that is queued or in progress: a release does not wait for it, and a run
#     that is not finished is not a pass;
#   - a failed, cancelled, skipped, timed-out or otherwise inconclusive run;
#   - a question that could not be put: `gh` missing or not signed in, no network, a
#     rate limit, an answer that is not the JSON this expects.
#
# The latest run decides, not any run: a commit whose workflow was dispatched again and
# failed is a commit that fails now, because the workflow reads a sibling repository's
# main and can turn red with no commit here. A re-run of a failed run is the same run
# with a later attempt, so it replaces the failure.
#
# It asks `gh api`, not `curl`: `gh` takes the repository from this checkout's remote and
# signs the request with the token it already holds, so the 60 requests an hour an
# anonymous caller gets (shared by everyone behind one address) never decide a release.
# `GH_REPO` and `GH_TOKEN` are read by `gh` as usual. The run is looked up by the commit,
# and the answer is checked against it again here, so a response that ignored the filter
# cannot vouch for another commit.
#
# Inputs: IMAGE_BUILD_WORKFLOW (the workflow's file name under .github/workflows/,
# default image-build.yml). Run from inside the checkout being released.
set -euo pipefail

workflow="${IMAGE_BUILD_WORKFLOW:-image-build.yml}"

fail() {
    printf 'release-image-check: %s\n' "$1" >&2
    shift
    for line in "$@"; do printf '%s\n' "$line" >&2; done
    exit 1
}

head="$(git rev-parse --verify 'HEAD^{commit}')" \
    || fail "could not read HEAD, so there is no commit to look a run up for."

command -v gh > /dev/null \
    || fail "gh is not installed, so the workflow's run on $head cannot be looked up." \
        "Install the GitHub CLI and sign in with: gh auth login"
command -v jq > /dev/null \
    || fail "jq is not installed, so the answer about $head cannot be read."

# `timeout`: a machine that is offline can leave a request waiting for a minute or more.
answer="$(timeout 60 gh api \
    "repos/{owner}/{repo}/actions/workflows/$workflow/runs?head_sha=$head&per_page=100" 2>&1)" \
    || fail "could not ask GitHub for the runs of $workflow on $head, so the release is refused:" \
        "$answer" \
        "Check the network and 'gh auth status', and run it again. A 404 means $workflow is not on main yet."

# The run of this commit that began last. An answer that is not the expected JSON, or
# that holds no run of HEAD, leaves `run` empty.
run="$(jq -c --arg head "$head" '
        [.workflow_runs[]? | select(.head_sha == $head)]
        | sort_by(.created_at) | last // empty' <<< "$answer" 2> /dev/null)" \
    || fail "GitHub's answer about $head was not the list of runs this expects:" "$answer"

[ -n "$run" ] || fail "$workflow has no run on $head." \
    "It runs on every push to main, so it may not have started yet; check the Actions tab." \
    "A commit that landed before the workflow did needs it dispatched on main: gh workflow run $workflow"

status="$(jq -r '.status // "unknown"' <<< "$run")"
conclusion="$(jq -r '.conclusion // "none"' <<< "$run")"
url="$(jq -r '.html_url // "(no link)"' <<< "$run")"

[ "$status" = completed ] \
    || fail "the run of $workflow on $head is $status, not finished." \
        "Wait for it to finish, then release: $url"
[ "$conclusion" = success ] \
    || fail "the run of $workflow on $head concluded $conclusion, not success." \
        "Read it, fix what it names, and release a commit it passes on: $url"

echo "release-image-check: $workflow passed on $head ($url)."
