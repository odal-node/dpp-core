#!/usr/bin/env bash
# Ask DSS to judge every artefact `jades_oracle_artifact` writes, and say what each must be.
#
# One list, run by both `just jades-oracle` and `jades-oracle.yml`, so that the two cannot
# drift apart. Each line is: artefact, the baseline level DSS must recognise, the signature's
# indication and sub-indication, then the outcome of each time-stamp in the order DSS lists
# them (`-` for none).
#
# Nothing here asserts trust. The signing and time-stamping certificates are self-signed, so
# DSS reports a valid signature as INDETERMINATE / NO_CERTIFICATE_CHAIN_FOUND, which is the
# correct answer, and the line that matters is a *valid* time-stamp reading
# INDETERMINATE and a corrupted one reading FAILED: the first shows DSS reconstructed the
# imprint this crate time-stamped, the second that it notices when it does not.
#
# Every artefact is judged, also after one that fails, and what DSS said about each is kept in
# `target/oracle-verdicts/dss.json`. `scripts/oracle-verdicts.sh` describes the form.
set -euo pipefail

oracle="${1:-.github/oracle/jades/target/jades-oracle.jar}"
dir="${2:-target/jades-oracle}"

untrusted=INDETERMINATE
chain=NO_CERTIFICATE_CHAIN_FOUND
valid="INDETERMINATE/$chain"

kept="target/oracle-verdicts/dss.json"
mkdir -p "$(dirname "$kept")"
version="$(unzip -p "$oracle" META-INF/maven/eu.europa.ec.joinup.sd-dss/dss-jades/pom.properties | sed -n 's/^version=//p')"
rows="$(mktemp)"
trap 'jq -s --arg version "$version" "{judge: {name: \"DSS\", version: \$version}, rows: .}" "$rows" > "$kept"; rm -f "$rows"' EXIT
failed=0

expect() {
    local report problems='[]'
    if ! report="$(java -jar "$oracle" "$dir/$1" "${@:2}" 2>&1)"; then
        failed=$((failed + 1))
        problems="$(grep -E '^(FAIL|DSS does|DSS found|expected exactly|no artefact)' <<< "$report" | jq -R . | jq -s 'if . == [] then ["DSS did not finish"] else . end')"
    fi
    printf '%s\n' "$report"
    jq -n --arg id "$1" --arg expected "$2 $3/$4 $5" --argjson problems "$problems" \
        --arg actual "$(sed -n 's/^verdict: //p' <<< "$report")" \
        '{id: $id, kind: "document", expected: $expected, actual: (if $actual == "" then "no verdict" else $actual end), problems: $problems}' >> "$rows"
}

for artefact in signature-b-b signature-es256 signature-es384 signature-es512; do
    expect "$artefact.jws" JAdES_BASELINE_B "$untrusted" "$chain" -
done

expect signature.jws JAdES_BASELINE_T "$untrusted" "$chain" "$valid"
for curve in es256 es384 es512; do
    expect "signature-$curve-b-t.jws" JAdES_BASELINE_T "$untrusted" "$chain" "$valid"
done
expect signature-invalid-timestamp.jws JAdES_BASELINE_T "$untrusted" "$chain" FAILED/SIG_CRYPTO_FAILURE

expect signature-b-lt.jws JAdES_BASELINE_LT "$untrusted" "$chain" "$valid"
for curve in es256 es384 es512; do
    expect "signature-$curve-b-lt.jws" JAdES_BASELINE_LT "$untrusted" "$chain" "$valid"
done

expect signature-b-lta.jws JAdES_BASELINE_LTA "$untrusted" "$chain" "$valid,$valid"
for curve in es256 es384 es512; do
    expect "signature-$curve-b-lta.jws" JAdES_BASELINE_LTA "$untrusted" "$chain" "$valid,$valid"
done
expect signature-b-lta-renewed.jws JAdES_BASELINE_LTA "$untrusted" "$chain" "$valid,$valid,$valid"
expect signature-b-lta-renewed-invalid-imprint.jws JAdES_BASELINE_LTA "$untrusted" "$chain" \
    "$valid,$valid,FAILED/HASH_FAILURE"
expect signature-es256-invalid-archive-imprint.jws JAdES_BASELINE_LTA "$untrusted" "$chain" \
    "$valid,FAILED/HASH_FAILURE"

# The same signatures under clear-JSON incorporation, where `etsiU` holds JSON objects. Only
# up to B-LT: DSS 6.5.2 does not canonicalize ("Canonicalization is not supported in the current
# version"), so it reads a clear-JSON archive time-stamp as HASH_FAILURE whatever was hashed.
# That input is covered by unit tests alone and is not claimed.
expect signature-clear-json-b-t.jws JAdES_BASELINE_T "$untrusted" "$chain" "$valid"
expect signature-clear-json-b-lt.jws JAdES_BASELINE_LT "$untrusted" "$chain" "$valid"

if [ "$failed" -gt 0 ]; then
    echo "$failed artefact(s) are not what they must be." >&2
    exit 1
fi
