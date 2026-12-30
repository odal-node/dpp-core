#!/usr/bin/env bash
# Check what a conformance oracle wrote about its run, and add what it judged.
#
#   oracle-verdicts.sh <verdicts.json> <documents> <corpus file>...
#
# An oracle's exit code says that a run was green, and nothing about which documents were
# judged. So each judge writes one file, in one form for all of them:
#
#   {
#     "judge": { "name": "jose", "version": "6.1.0" },
#     "rows": [
#       {
#         "id": "suite/row-1",
#         "kind": "document",
#         "expected": "accept",
#         "actual": "accept",
#         "problems": []
#       }
#     ]
#   }
#
# `kind` is one of:
#
#   document   one the corpus holds. There is a row for each.
#   part       one that a document of the corpus carries inside it.
#   control    one the judge made itself, to show that it can refuse.
#   reference  one from somewhere else, such as a specification's own example.
#
# `expected` is the verdict this repository says is right and `actual` is the judge's:
# `accept` or `refuse`, or the words the judge has for it. A known difference between the
# two has its reason in `difference`. `problems` is what failed the run about that document,
# and a judge that found one exits non-zero itself.
#
# <documents> is how many the corpus holds, counted from the corpus and not by the judge.
# A file with fewer rows is refused: a judge that skipped a document would otherwise look
# like one that agreed. What passes gets the commit and the sha256 of each corpus file.
set -euo pipefail

if [ "$#" -lt 3 ]; then
    echo "usage: oracle-verdicts.sh <verdicts.json> <documents> <corpus file>..." >&2
    exit 2
fi
file="$1" documents="$2"
shift 2

[ -s "$file" ] || { echo "::error::$file: the judge wrote no verdicts" >&2; exit 1; }
[[ "$documents" =~ ^[1-9][0-9]*$ ]] || { echo "::error::$file: the corpus holds '$documents' documents" >&2; exit 1; }

faults="$(jq -r --argjson documents "$documents" '
    def text: type == "string" and length > 0;
    def formed:
        type == "object" and (.id | text) and (.kind | IN("document", "part", "control", "reference"))
        and (.expected | text) and (.actual | text)
        and (.problems | type == "array" and all(.[]; text))
        and (if has("difference") then .difference | text else true end);
    if (.judge.name | text) and (.judge.version | text) then empty
    else "it does not name its judge and the version" end,
    (.rows[] | select(formed | not) | "this row is not of the form: \(tojson)"),
    (.rows | map(select(formed)) | group_by([.kind, .id])[] | select(length > 1)
        | "\(.[0].kind) \(.[0].id) has \(length) rows"),
    (.rows[] | select(formed and .expected != .actual and .problems == [] and (has("difference") | not))
        | "\(.id): expected \(.expected), the judge says \(.actual), and nothing says why"),
    (.rows[] | select(formed and has("difference") and .expected == .actual)
        | "\(.id): has a reason for a difference, and there is none"),
    (.rows | map(select(.kind == "document")) | length | select(. != $documents)
        | "\(.) documents were judged, and the corpus holds \($documents)")
' "$file")" || faults="it is not of the form"
if [ -n "$faults" ]; then
    while IFS= read -r fault; do echo "::error::$file: $fault" >&2; done <<< "$faults"
    exit 1
fi

corpus='{}'
for path in "$@"; do
    sum="$(sha256sum "$path")"
    corpus="$(jq --arg path "$path" --arg sum "${sum%% *}" '. + {($path): $sum}' <<< "$corpus")"
done
jq --arg commit "$(git rev-parse HEAD)" --argjson corpus "$corpus" \
    '{judge, commit: $commit, corpus: $corpus, rows}' "$file" > "$file.checked"
mv "$file.checked" "$file"

jq -r '
    def count(f): map(select(f)) | length;
    "\(.judge.name) \(.judge.version): " + (.rows | [
        "\(count(.kind == "document")) documents",
        "\(count(.kind != "document")) others",
        "\(count(has("difference"))) known differences",
        "\(count(.problems != [])) with a problem"
    ] | join(", "))' "$file"
