#!/usr/bin/env bash
# Keep the retired passport lifecycle status distinct from EN 18221 archiving.
# This check is deliberately scoped to PassportStatus: archive terminology in
# JAdES, crypto, other protocols, and their schemas belongs to those domains.
set -euo pipefail

ROOT="${VOCABULARY_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
STATUS_SOURCE="$ROOT/crates/dpp-domain/src/status/lifecycle.rs"

if [ ! -f "$STATUS_SOURCE" ]; then
    echo "ERROR: PassportStatus source not found at crates/dpp-domain/src/status/lifecycle.rs."
    exit 1
fi

extract_block() {
    local marker="$1" file="$2"
    awk -v marker="$marker" '
        !found && index($0, marker) { found = 1 }
        found {
            line = $0
            opens += gsub(/\{/, "", line)
            closes += gsub(/\}/, "", line)
            print
            if (opens > 0 && opens == closes) exit
        }
    ' "$file"
}

enum_count="$(grep -cF 'pub enum PassportStatus {' "$STATUS_SOURCE" || true)"
if [ "$enum_count" -ne 1 ]; then
    echo "ERROR: expected exactly one PassportStatus enum in crates/dpp-domain/src/status/lifecycle.rs."
    exit 1
fi

status_enum="$(extract_block 'pub enum PassportStatus {' "$STATUS_SOURCE")"
if [ -z "$status_enum" ]; then
    echo "ERROR: could not read the PassportStatus enum."
    exit 1
fi

# Only enum identifiers are checked here; comments and string values are not
# identifiers. Serde names are checked separately within this enum alone.
enum_code="$(printf '%s\n' "$status_enum" \
    | sed -E '/^[[:space:]]*\/\//d; s/"([^"\\]|\\.)*"/""/g')"
hits="$(printf '%s\n' "$enum_code" \
    | grep -nE '(^|[^A-Za-z0-9_])Archived?([^A-Za-z0-9_]|$)' || true)"
if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "ERROR: PassportStatus must not define a lifecycle variant named Archive or Archived; use the lifecycle term Retired."
    exit 1
fi

serde_names="$(printf '%s\n' "$status_enum" | perl -0ne '
    while (/#\s*\[\s*serde\s*\((.*?)\)\s*\]/sg) {
        my $attribute = $1;
        print "$&\n" if $attribute =~ /\b(?:rename|alias)\s*=\s*"[^"]*archiv[^"]*"/i;
    }
')"
if [ -n "$serde_names" ]; then
    printf '%s\n' "$serde_names"
    echo "ERROR: a PassportStatus serde rename or alias must not use archive vocabulary."
    exit 1
fi

wire_mapping="$(extract_block 'const fn wire_str(&self)' "$STATUS_SOURCE")"
if [ -z "$wire_mapping" ]; then
    echo "ERROR: could not find PassportStatus::wire_str, the lifecycle status wire mapping."
    exit 1
fi
wire_values="$(printf '%s\n' "$wire_mapping" | grep -niE '"[^\"]*archiv[^\"]*"' || true)"
if [ -n "$wire_values" ]; then
    printf '%s\n' "$wire_values"
    echo "ERROR: PassportStatus wire values must not use archive vocabulary."
    exit 1
fi

deserializer="$(extract_block "impl<'de> Deserialize<'de> for PassportStatus" "$STATUS_SOURCE")"
if [ -z "$deserializer" ] || ! printf '%s\n' "$deserializer" \
    | perl -0ne 'exit(/"archived"\s*=>\s*Err\s*\(/ ? 0 : 1)'; then
    echo "ERROR: PassportStatus must continue to explicitly refuse the old \"archived\" lifecycle value."
    exit 1
fi
