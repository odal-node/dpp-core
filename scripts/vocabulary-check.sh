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
        function without_comments(text, output, i, pair, character) {
            output = ""
            for (i = 1; i <= length(text);) {
                pair = substr(text, i, 2)
                character = substr(text, i, 1)
                if (block_depth > 0) {
                    if (pair == "/*") {
                        block_depth++
                        i += 2
                    } else if (pair == "*/") {
                        block_depth--
                        i += 2
                    } else {
                        i++
                    }
                } else if (in_string) {
                    output = output character
                    if (string_escape) {
                        string_escape = 0
                    } else if (character == "\\") {
                        string_escape = 1
                    } else if (character == "\"") {
                        in_string = 0
                    }
                    i++
                } else if (character == "\"") {
                    in_string = 1
                    output = output character
                    i++
                } else if (pair == "//") {
                    break
                } else if (pair == "/*") {
                    block_depth = 1
                    i += 2
                } else {
                    output = output substr(text, i, 1)
                    i++
                }
            }
            return output
        }
        function brace_code(text) {
            gsub(/"([^"\\]|\\.)*"/, "", text)
            return text
        }
        {
            code = without_comments($0)
            if (!found && index(code, marker)) found = 1
        }
        found {
            print code
            line = brace_code(code)
            opens += gsub(/\{/, "", line)
            closes += gsub(/\}/, "", line)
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

accepted_archive_values="$(printf '%s\n' "$deserializer" \
    | perl -0ne '
        while (/("(?:[^"\\]|\\.)*"(?:\s*\|\s*"(?:[^"\\]|\\.)*")*)\s*=>\s*Ok\s*\(/g) {
            my $arm = $1;
            print "$arm\n" if $arm =~ /"(?:[^"\\]|\\.)*archiv(?:[^"\\]|\\.)*"/i;
        }
    ')"
if [ -n "$accepted_archive_values" ]; then
    printf '%s\n' "$accepted_archive_values"
    echo "ERROR: PassportStatus must not accept an archive vocabulary value as a lifecycle status."
    exit 1
fi
