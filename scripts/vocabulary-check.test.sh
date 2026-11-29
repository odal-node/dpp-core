#!/usr/bin/env bash
# Self-test for scripts/vocabulary-check.sh. The fixtures prove the guard's
# scope is PassportStatus, not archive vocabulary in unrelated protocols.
set -euo pipefail

GATE="$(cd "$(dirname "$0")" && pwd)/vocabulary-check.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

pass=0
fail=0

scaffold() {
    local root="$1"
    mkdir -p "$root/crates/dpp-domain/src/status"
    cat > "$root/crates/dpp-domain/src/status/lifecycle.rs" <<'EOF'
pub enum PassportStatus {
    Retired,
}

impl PassportStatus {
    const fn wire_str(&self) -> &'static str {
        match self {
            PassportStatus::Retired => "retired",
        }
    }
}

impl<'de> Deserialize<'de> for PassportStatus {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match String::deserialize(deserializer)?.as_str() {
            "archived" => Err(serde::de::Error::custom("use retired")),
            "retired" => Ok(PassportStatus::Retired),
            other => Err(serde::de::Error::unknown_variant(other, &[])),
        }
    }
}
EOF
}

run_case() {
    local name="$1" expect="$2" mutate="$3"
    local root="$TMP/$name"
    scaffold "$root"
    (cd "$root" && eval "$mutate")
    local got
    if VOCABULARY_ROOT="$root" bash "$GATE" > /dev/null 2>&1; then
        got=accept
    else
        got=reject
    fi
    if [ "$got" = "$expect" ]; then
        echo "ok:   $name ($expect)"
        pass=$((pass + 1))
    else
        echo "FAIL: $name — gate said $got, expected $expect"
        fail=$((fail + 1))
    fi
}

run_case "valid_passport_status_is_accepted" accept "true"
run_case "jades_crypto_and_unrelated_wire_vocabularies_are_accepted" accept \
    'mkdir -p crates/dpp-crypto/src/jades crates/other/src crates/other/schemas && printf "%s\n" "pub enum JadesSignatureLevel { Archived }" > crates/dpp-crypto/src/jades/builder.rs && printf "%s\n" "#[serde(rename = \"archived\")]" "struct OtherProtocol;" > crates/other/src/protocol.rs && printf "%s\n" "{ \"enum\": [\"archived\"] }" > crates/other/schemas/protocol.json'
run_case "passport_archived_variant_is_refused" reject \
    "sed -i '/^    Retired,/i\\    Archived,' crates/dpp-domain/src/status/lifecycle.rs"
run_case "comment_brace_does_not_hide_archived_variant" reject \
    "sed -i '/^    Retired,/i\\    /// This brace must not end the enum: }\\n    #[doc = \"This brace is inside a string: }\"]\\n    Archived,' crates/dpp-domain/src/status/lifecycle.rs"
run_case "passport_archive_variant_is_refused" reject \
    "sed -i '/^    Retired,/i\\    Archive,' crates/dpp-domain/src/status/lifecycle.rs"
run_case "passport_serde_rename_is_refused" reject \
    "sed -i '/^    Retired,/i\\    #[serde(rename = \"archived\")]' crates/dpp-domain/src/status/lifecycle.rs"
run_case "passport_serde_alias_split_across_lines_is_refused" reject \
    "sed -i '/^    Retired,/i\\    #[serde(\\n        alias = \\\"archived\\\"\\n    )]' crates/dpp-domain/src/status/lifecycle.rs"
run_case "archived_passport_wire_value_is_refused" reject \
    "sed -i 's/PassportStatus::Retired => \"retired\"/PassportStatus::Retired => \"archived\"/' crates/dpp-domain/src/status/lifecycle.rs"
run_case "removing_the_explicit_passport_refusal_is_refused" reject \
    "sed -i '/\"archived\" => Err/d' crates/dpp-domain/src/status/lifecycle.rs"
run_case "accepted_archive_alias_is_refused" reject \
    "sed -i '/\"retired\" => Ok/i\\            \"archive\" => Ok(PassportStatus::Retired),' crates/dpp-domain/src/status/lifecycle.rs"
run_case "accepted_grouped_archive_alias_is_refused" reject \
    "sed -i '/\"retired\" => Ok/i\\            \"archive\" | \"retired\" => Ok(PassportStatus::Retired),' crates/dpp-domain/src/status/lifecycle.rs"
run_case "commented_refusal_does_not_hide_accepted_archived_arm" reject \
    "sed -i 's/\"archived\" => Err(/\/\/ \"archived\" => Err(/; /\"retired\" => Ok/i\\            \"archived\" => Ok(PassportStatus::Retired),' crates/dpp-domain/src/status/lifecycle.rs"

echo "vocabulary-check.test: $pass passed, $fail failed"
[ "$fail" -eq 0 ]
