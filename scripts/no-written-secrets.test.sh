#!/usr/bin/env bash
# Self-test for scripts/no-written-secrets.sh.
#
# Each case plants one thing in a small repository and asserts what the check says.
# The planted values are put together here from parts, or this file would hold what
# the check refuses.
set -euo pipefail

CHECK="$(cd "$(dirname "$0")" && pwd)/no-written-secrets.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

pass=0
fail=0

SUITE=crates/dpp-vc/src/jose/fixtures/w3c-vc-jose-cose

b64url() { base64 -w0 | tr '+/' '-_' | tr -d '='; }

random="$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')"
token="$(printf '{"alg":"EdDSA"}' | b64url).$(printf '{}' | b64url).$random"
pem="-----BEGIN ""PRIVATE KEY-----"
jwk="$(printf '{ "%s": "%s" }' d "$random")"

# A repository in which every exempt path holds a file, at $1.
repository() {
  local path
  mkdir -p "$1"
  while IFS= read -r path; do
    case "$path" in */) path="${path}recorded" ;; esac
    mkdir -p "$1/$(dirname "$path")"
    echo recorded > "$1/$path"
  done < <(sed -n '/^exempt=(/,/^)/s/^  "\([^|]*\)|.*/\1/p' "$CHECK")
  mkdir -p "$1/src"
  echo 'fn main() {}' > "$1/src/main.rs"
  git -C "$1" init -q
}

# report <name> <accept|reject> <root>
report() {
  local got
  git -C "$3" add -A
  if WRITTEN_SECRETS_ROOT="$3" bash "$CHECK" > /dev/null 2>&1; then got=accept; else got=reject; fi
  if [ "$got" = "$2" ]; then
    echo "ok:   $1 ($got)"
    pass=$((pass + 1))
  else
    echo "FAIL: $1: the check said $got, expected $2"
    fail=$((fail + 1))
  fi
}

# run_case <name> <accept|reject> <file> <content>
run_case() {
  local root="$TMP/$1"
  repository "$root"
  mkdir -p "$root/$(dirname "$3")"
  printf '%s\n' "$4" > "$root/$3"
  report "$1" "$2" "$root"
}

# Without these the others would pass against a check that refuses everything.
run_case "a_clean_tree_is_accepted" accept src/a.rs 'let signature = "a signature";'
run_case "a_header_alone_is_accepted" accept src/a.rs "const HEADER: &str = \"${token%%.*}\";"
run_case "a_passphrase_made_when_it_runs_is_accepted" accept src/a.rs \
  'let s = KeyStore::create(dir.join("a.json"), &new_passphrase()).expect("a store");'

run_case "a_literal_after_the_call_is_accepted" accept src/a.rs \
  'assert!(KeyStore::open(path, &PASSPHRASE).is_err(), "it opened");'

run_case "a_signed_token_is_refused" reject src/a.rs "let jws = \"$token\";"
run_case "a_header_with_a_made_up_signature_is_refused" reject src/a.rs "\"${token%%.*}.from\""
run_case "a_pem_private_key_is_refused" reject src/key.pem "$pem"
run_case "a_jwk_private_key_is_refused" reject src/key.json "$jwk"
run_case "a_key_in_a_document_is_refused" reject README.md "# $jwk"

run_case "a_passphrase_is_refused" reject src/a.rs 'KeyStore::create(&path, "pass").unwrap();'
run_case "a_passphrase_to_an_upgrade_is_refused" reject src/a.rs 'KeyStore::open_and_migrate(&path, "pass");'
run_case "a_passphrase_after_a_nested_call_is_refused" reject src/a.rs 'KeyStore::open(at(name("a"), 1), "pass");'
run_case "a_passphrase_on_its_own_line_is_refused" reject src/a.rs "$(printf 'KeyStore::open(\n    dir.join("a.json"),\n    "pass",\n);')"
run_case "a_passphrase_in_a_document_is_refused" reject README.md 'let store = KeyStore::open(path, "pass")?;'

run_case "a_published_vector_is_accepted" accept "$SUITE/vm.json" "$jwk $token"

# An exemption for a path that is gone is refused.
root="$TMP/an_exemption_for_nothing_is_refused"
repository "$root"
rm -r "${root:?}/$SUITE"
report "an_exemption_for_nothing_is_refused" reject "$root"

# A tree with no Rust in it was not checked, so it does not pass.
root="$TMP/a_tree_with_no_source_is_refused"
repository "$root"
find "$root" -name '*.rs' -delete
sed 's#^  "[^"]*\.rs|.*##' "$CHECK" > "$TMP/check.sh"
CHECK="$TMP/check.sh"
report "a_tree_with_no_source_is_refused" reject "$root"

echo
echo "$pass passed, $fail failed"
[ "$fail" -eq 0 ]
