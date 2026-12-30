#!/usr/bin/env bash
# Write what the battery oracle answered in the form every oracle shares, which
# `scripts/oracle-verdicts.sh` describes. The oracle's own `results.json` says more: which
# rules each document broke, and the detail behind each.
#
#   verdicts.sh <results.json> <expected.json> <jars.sha256>
set -euo pipefail

version() { sed -n "s/.*\*$1-\(.*\)\.jar$/\1/p" "$2"; }
name="json-schema-validator $(version json-schema-validator "$3"), jena-shacl $(version jena-shacl "$3")"

mkdir -p target/oracle-verdicts
jq -n --arg version "$name" --slurpfile results "$1" --slurpfile expected "$2" '
    ($results[0].observations) as $observed
    | {
        judge: { name: "Commission battery model 1.0.0", version: $version },
        rows: ($expected[0].observations | to_entries | map(
            ($observed[.key] // { verdict: "no verdict" }) as $actual
            | {
                id: .key,
                kind: (if .key | test("/(positive|negative|vacuous)/") then "control" else "document" end),
                expected: .value.verdict,
                actual: $actual.verdict,
                problems: [
                    (if .value.verdict != $actual.verdict then "another verdict than expected" else empty end),
                    (if (.value.messages // "") != ($actual.messages // "") then "broke other rules than expected" else empty end)
                ]
            }))
    }' > target/oracle-verdicts/battery-commission.json
