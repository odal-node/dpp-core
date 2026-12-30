#!/usr/bin/env bash
# No private key, signed token or key-store passphrase is written into a file.
#
# A written one looks the same whether it was made up or leaked, to a reader and to
# a secret scanner. So a test makes its own when it runs: a key from
# `MemoryKeyStore`, a passphrase from a new UUID. A test that needs a signature only
# to be present says so in the value ("a signature").
#
# # What counts
#
# In every file git tracks:
#
# 1. A signed token: a base64url JSON header and a dot.
# 2. A private key: a PEM block, or the `d` member of a JWK.
#
# In Rust, in a document's examples too:
#
# 3. A passphrase: a string literal handed straight to `KeyStore::create` or an
#    `open`. One that reaches the call through a name is not seen here.
#
# # What is exempt
#
# Published vectors, which prove something only as they were published, and recorded
# output that no test can make again. Do not add a path here to make a new test pass.
set -euo pipefail

ROOT="${WRITTEN_SECRETS_ROOT:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$ROOT"

# "<path>|<why it is written down>"
exempt=(
  "crates/dpp-crypto/src/cose/fixtures/|the keys of the W3C VC-JOSE-COSE test suite"
  "crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/|the W3C VC-JOSE-COSE test suite"
  "crates/dpp-vc/src/jose/fixtures/w3c-vc-jose-cose/|the W3C VC-JOSE-COSE test suite"
  "crates/dpp-crypto/src/sd_jwt/tests/common/appendix.rs|the examples of the SD-JWT specification"
  "crates/dpp-crypto/src/sd_jwt/tests/common/sections.rs|the examples of the SD-JWT specification"
  "crates/dpp-tests/fixtures/transfer/|a transfer record as an earlier release signed it, for the test that it still verifies"
  "fuzz/seeds/|what the fuzz targets start from: a parser's input has to be the token"
)

patterns=(
  'eyJ[A-Za-z0-9_-]{8,}\.'
  '-----BEGIN [A-Z ]*PRIVATE KEY-----'
  '"d" *: *"[A-Za-z0-9_-]{20,}"'
)

arguments=()
for pattern in "${patterns[@]}"; do arguments+=(-e "$pattern"); done

excluded=()
for entry in "${exempt[@]}"; do
  path="${entry%%|*}"
  if [ -z "$(git ls-files -- "$path" | head -n 1)" ]; then
    echo "ERROR: '$path' is exempt but names no tracked file; remove the entry" >&2
    exit 1
  fi
  excluded+=(":(exclude)$path")
done

# grep and `git grep` answer 0 for a match, 1 for none, and anything else when the
# search did not run.
refuse_a_match() {
  case "$1" in
    0)
      echo "ERROR: the lines above write $2 into a file. Make it when the test runs." >&2
      exit 1
      ;;
    1) ;;
    *)
      echo "ERROR: the search for $2 did not run (exit $1)" >&2
      exit 1
      ;;
  esac
}

found=0
git grep -nIoE "${arguments[@]}" -- . "${excluded[@]}" || found=$?
refuse_a_match "$found" "a key or a token"

# The call may span lines, so each file is read whole. In the pattern: a first argument,
# whose own parentheses are balanced, then a literal as the last one.
mapfile -d '' -t sources < <(git ls-files -z -- '*.rs' '*.md')
if [ "${#sources[@]}" -eq 0 ]; then
  echo "ERROR: no Rust source found; passphrases were not checked" >&2
  exit 1
fi
call='KeyStore::(?:create|open)\w*\((?:[^()"]|"[^"]*"|(\((?:[^()"]|"[^"]*"|(?1))*\)))*?,\s*&?"[^"]*"\s*,?\s*\)'
found=0
grep -PzoH "$call" -- "${sources[@]}" | tr '\0' '\n' || found=$?
refuse_a_match "$found" "a passphrase"

echo "no-written-secrets: no key, token or passphrase is written into a file"
