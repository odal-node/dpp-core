#!/usr/bin/env bash
# Keep "archive" meaning one thing on the wire.
#
# EN 18221 clause 4.2 uses "archiving" for the retention of historical versions
# of a passport that is still live, which `ArchivedVersionPort` serves. This
# workspace once spent the word on a terminal lifecycle status too, now
# `PassportStatus::Retired`, and the ESPR Art. 10(4) back-up copy is
# `BackupCopyPort`. While two things wore the word, anyone mapping a passport
# onto the standard by name read a status as clause 4.2 archiving. The rename
# holds only while nothing brings the word back as a value: nothing fails if the
# next status, or a schema enum, is called `archived`. This is what fails.
#
# The rule, over production source (`crates/*/src`, tests aside) and the
# published schemas:
#
#   1. no `"archive"` or `"archived"` string literal, except as the pattern of a
#      match arm that answers it with `Err(`: refusing the old status on input is
#      the one use the word has here, and `PassportStatus`'s deserializer does it;
#   2. no serde `rename` or `alias` containing "archiv";
#   3. no variant named the bare word `Archive` or `Archived` in an enum that
#      derives `Serialize` or `Deserialize`: a derived serializer writes the
#      variant's name to the wire, so this is the one way the word becomes a value
#      with no literal anywhere for rule 1 to find;
#   4. no `"archive"` or `"archived"` value in a schema file.
#
# The word is held to being a *value*, as the paragraph above says, and not to being
# unusable as a name. A variant of an enum that never reaches a serializer names
# nothing on a wire, whatever it is called: a JAdES signature's private
# `Archived` level is the signature at the archive time-stamp stage, in ETSI's own
# term, and no reader takes it for a passport status. A rule that banned the
# identifier everywhere would make every protocol that has an archive of its own
# rename it to satisfy a rule that was never about it.
#
# Not checked, because each is qualified by its own object: `ArchivedVersionPort`
# and its archived versions (clause 4.2 itself), the keystore's archived keys,
# "archiving" in a trusted list's service names (ETSI's own term), and a name of
# any type or variant that is never serialized.
set -euo pipefail

ROOT="${VOCABULARY_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT"

status=0

# Production Rust: crates/*/src without test files, and each file only up to its
# first `#[cfg(test)]`, since a test module sits at the bottom of the file it
# tests. Comment lines are blanked rather than dropped, so line numbers hold: a
# comment is prose, which may name the word to explain it. The view is written to
# a scratch tree with the same paths, and every rule below reads that.
VIEW="$(mktemp -d)"
trap 'rm -rf "$VIEW"' EXIT
while IFS= read -r file; do
    mkdir -p "$VIEW/$(dirname "$file")"
    awk '/^[[:space:]]*#\[cfg\(test\)\]/ { exit }
         { if ($0 ~ /^[[:space:]]*\/\//) print ""; else print }' "$file" > "$VIEW/$file"
done < <(find crates/*/src -name '*.rs' -type f 2> /dev/null \
    | grep -v -E '/tests/' | sort)

production() (
    cd "$VIEW" || exit 1
    grep -rn --include='*.rs' -E "$1" crates 2> /dev/null || true
)

hits="$(production '"archived?"' | grep -v -E '"archived?"[[:space:]]*=>[[:space:]]*Err\(' || true)"
if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "ERROR: \"archive\" or \"archived\" is used as a value. The lifecycle status is \`retired\`; \"archive\" means EN 18221 clause 4.2 version archiving. A literal may appear only where it is refused (\`\"archived\" => Err(\`)."
    status=1
fi

# Across line breaks: an attribute may put `rename =` and its value on two lines.
split_names() (
    cd "$VIEW" || exit 1
    find crates -name '*.rs' -type f -exec perl -0ne \
        'print "$ARGV: $&\n" while /\b(?:rename|alias)\s*=\s*"[^"]*[Aa]rchiv[^"]*"/g' {} + || true
)
hits="$(split_names)"
if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "ERROR: a serde name containing \"archiv\" puts the word on the wire. See the rule at the top of scripts/vocabulary-check.sh."
    status=1
fi

# Variants only, and only of an enum that derives a serializer. String contents
# and line comments are set aside first, so a message such as "Archived keys are
# kept" is not read as a name. A derive marks the next `enum` and is dropped at
# the next item that is not an attribute, so a serialized struct does not carry
# it over to an enum that follows; an attribute that runs over several lines, such
# as a `#[serde(` with its arguments below, is still an attribute until its closing
# bracket. A variant name is the first identifier of each comma-separated entry on a
# line one brace deep, which leaves the types of its fields alone (a comma inside a
# field list does not start a new entry); an enum written on one line is read
# between its braces.
wire_variants() (
    cd "$VIEW" || exit 1
    find crates -name '*.rs' -type f | sort | while IFS= read -r file; do
        sed -E 's/"([^"\\]|\\.)*"/""/g; s://.*$::' "$file" | awk -v file="$file" '
            function bad(name) { return name == "Archive" || name == "Archived" }
            function first_name(text) {
                # a variant may carry its own attributes on the same line
                while (match(text, /^[[:space:]]*#\[[^]]*\]/)) text = substr(text, RLENGTH + 1)
                if (!match(text, /^[[:space:]]*[A-Za-z_][A-Za-z0-9_]*/)) return ""
                text = substr(text, RSTART, RLENGTH)
                gsub(/[[:space:]]/, "", text)
                return text
            }
            function report(entry) {
                if (bad(first_name(entry))) printf "%s:%d: %s\n", file, NR, first_name(entry)
            }
            # every variant named on one line: entries end at a comma outside any field list
            function report_variants(text,    i, c, nest, start) {
                nest = 0
                start = 1
                for (i = 1; i <= length(text); i++) {
                    c = substr(text, i, 1)
                    if (c == "(" || c == "{" || c == "[" || c == "<") nest++
                    else if (c == ")" || c == "}" || c == "]" || c == ">") nest--
                    else if (c == "," && nest == 0) {
                        report(substr(text, start, i - start))
                        start = i + 1
                    }
                }
                report(substr(text, start))
            }
            /^[[:space:]]*#\[(derive|cfg_attr)\(/ { in_derive = 1 }
            in_derive {
                if ($0 ~ /Serialize|Deserialize/) wire = 1
                if ($0 ~ /\)\]/) in_derive = 0
                # an enum that starts on the line the attribute ends on is still read
                if (in_derive || $0 !~ /\)\][[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?enum[[:space:]]/) next
                sub(/^.*\)\][[:space:]]*/, "")
            }
            !in_enum {
                if ($0 ~ /^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?enum[[:space:]]+[A-Za-z_]/) {
                    if (!wire) next
                    in_enum = 1
                    depth = 0
                    if ($0 ~ /\{.*\}/) {
                        body = $0
                        sub(/^[^{]*\{/, "", body)
                        sub(/\}[^}]*$/, "", body)
                        report_variants(body)
                        in_enum = 0
                        wire = 0
                        next
                    }
                } else {
                    line = $0
                    aopen = gsub(/\[/, "[", line)
                    line = $0
                    ashut = gsub(/\]/, "]", line)
                    if (in_attr) {
                        attr_depth += aopen - ashut
                        if (attr_depth <= 0) in_attr = 0
                    } else if ($0 ~ /^[[:space:]]*#\[/) {
                        if (aopen > ashut) {
                            in_attr = 1
                            attr_depth = aopen - ashut
                        }
                    } else if ($0 !~ /^[[:space:]]*$/) {
                        wire = 0
                    }
                    next
                }
            }
            in_enum {
                if (depth == 1) report_variants($0)
                line = $0
                opens = gsub(/\{/, "{", line)
                closes = gsub(/\}/, "}", line)
                depth += opens - closes
                if (depth <= 0 && (opens > 0 || closes > 0)) { in_enum = 0; wire = 0; depth = 0 }
            }
        '
    done
)
hits="$(wire_variants)"
if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "ERROR: a variant named bare \`Archive\` or \`Archived\` in an enum that derives a serializer, which writes the name to the wire. The lifecycle status is \`Retired\`; a clause 4.2 type names what is archived (\`ArchivedVersionPort\`). An enum that is never serialized may use the word."
    status=1
fi

hits="$(grep -rn -E '"archived?"' crates/*/schemas crates/*/document-schemas 2> /dev/null || true)"
if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "ERROR: a schema carries \"archive\" or \"archived\" as a value. See the rule at the top of scripts/vocabulary-check.sh."
    status=1
fi

# The refusal must still be there: without it, a stored `archived` would read as
# an unknown variant and nothing here would notice the rule had lost its anchor.
if ! production '"archived"[[:space:]]*=>[[:space:]]*Err\(' | grep -q .; then
    echo "ERROR: no match arm refuses \"archived\" any more. PassportStatus's deserializer answers the old status with the reason it was renamed; restore it, or rewrite this check."
    status=1
fi

exit "$status"
