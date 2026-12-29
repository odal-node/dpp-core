#!/usr/bin/env bash
# Self-test for scripts/oracle-verdicts.sh. The refusals matter most: a check that takes
# every file would let a judge skip half of its corpus.
set -euo pipefail

CHECK="$(cd "$(dirname "$0")" && pwd)/oracle-verdicts.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
cd "$TMP"
git init -q -b main .
printf 'two documents\n' > corpus.json
git add corpus.json
git commit -qm corpus

SOUND='{
  "judge": { "name": "judge", "version": "1.2.3" },
  "rows": [
    { "id": "a", "kind": "document", "expected": "accept", "actual": "accept", "problems": [] },
    { "id": "b", "kind": "document", "expected": "refuse", "actual": "accept", "difference": "clause 1", "problems": [] },
    { "id": "b", "kind": "control", "expected": "refuse", "actual": "refuse", "problems": [] }
  ]
}'
pass=0
fail=0

# run_case <accept|refuse> <what the output must say> <documents> <jq edit of the sound file>
run_case() {
    local expect="$1" says="$2" documents="$3" edit="$4" out status=accept
    jq "$edit" <<< "$SOUND" > verdicts.json
    out="$(bash "$CHECK" verdicts.json "$documents" corpus.json 2>&1)" || status=refuse
    if [ "$status" = "$expect" ] && [[ "$out" == *"$says"* ]]; then
        pass=$((pass + 1))
    else
        fail=$((fail + 1))
        printf 'FAIL: %s\n  expected %s and "%s", got %s:\n%s\n' "$edit" "$expect" "$says" "$status" "$out"
    fi
}

run_case accept 'judge 1.2.3: 2 documents, 1 others, 1 known differences, 0 with a problem' 2 .
jq -e --arg commit "$(git rev-parse HEAD)" --arg sum "$(sha256sum corpus.json | cut -d' ' -f1)" \
    '.commit == $commit and .corpus == {"corpus.json": $sum}' verdicts.json > /dev/null \
    || { fail=$((fail + 1)); echo "FAIL: the commit or the corpus is not named"; }
run_case accept '1 with a problem' 2 '.rows[0] += {actual: "refuse", problems: ["no signature"]}'
run_case accept '2 documents' 2 '.rows[0] += {expected: "B-LT valid", actual: "B-LT valid"}'

run_case refuse '2 documents were judged, and the corpus holds 3' 3 .
run_case refuse '2 documents were judged, and the corpus holds 1' 1 .
run_case refuse "the corpus holds '0' documents" 0 '.rows = []'
run_case refuse "the corpus holds '' documents" '' .
run_case refuse 'expected accept, the judge says refuse, and nothing says why' 2 '.rows[0].actual = "refuse"'
run_case refuse 'there is none' 2 '.rows[1].actual = "refuse"'
run_case refuse 'document a has 2 rows' 3 '.rows += [.rows[0]]'
run_case refuse 'does not name its judge' 2 'del(.judge.version)'
run_case refuse 'not of the form' 2 '.rows[0].kind = "file"'
run_case refuse 'not of the form' 2 'del(.rows[0].problems)'
run_case refuse 'not of the form' 2 '.rows[1].difference = ""'
run_case refuse 'not of the form' 2 '.rows = "none"'
for content in '' 'not json'; do
    printf '%s' "$content" > verdicts.json
    if bash "$CHECK" verdicts.json 2 corpus.json > /dev/null 2>&1; then
        fail=$((fail + 1)); echo "FAIL: '$content' was accepted"
    else
        pass=$((pass + 1))
    fi
done

echo "oracle-verdicts: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
