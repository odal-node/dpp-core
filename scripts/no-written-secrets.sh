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
# In every file git tracks, a binary one too:
#
# 1. A signed token: a base64url JSON header and a dot. White space after the brace of
#    the header changes its first letters, and it is a header all the same.
# 2. A private key: a PEM block, or the `d` member of a JWK. Its quotes may be escaped,
#    as in a string, and its value may be on a later line.
#
# In Rust, in a document's examples too:
#
# 3. A passphrase: a string literal, raw or not, handed straight to `KeyStore::create`
#    or an `open`. One that reaches the call through a name is not seen here.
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

# What a JSON header begins with in base64url: `{"` and a letter, or `{`, white space, and
# then white space or a quote.
header='(?:eyJ|(?:eyA|ew[ko0])[giJKN])'
patterns=(
  "$header"'[A-Za-z0-9_-]{8,}\.'
  '-----BEGIN [A-Z ]*PRIVATE KEY-----'
  '\\*"d\\*"\s*:\s*\\*"[A-Za-z0-9_-]{20,}\\*"'
)

excluded=()
for entry in "${exempt[@]}"; do
  path="${entry%%|*}"
  if [ -z "$(git ls-files -- "$path" | head -n 1)" ]; then
    echo "ERROR: '$path' is exempt but names no tracked file; remove the entry" >&2
    exit 1
  fi
  excluded+=(":(exclude)$path")
done

# search <pattern> <what it finds> <path>...
#
# Each file is read whole, since what is searched for may span lines, and as bytes, since
# it may be in a binary file. A file deleted and not yet staged is passed over.
search() {
  local pattern="$1" what="$2" file files=() found=0
  shift 2
  while IFS= read -r -d '' file; do
    if [ -f "$file" ]; then files+=("$file"); fi
  done < <(git ls-files -z -- "$@")
  if [ "${#files[@]}" -eq 0 ]; then
    echo "ERROR: no file to search for $what" >&2
    exit 1
  fi
  # grep answers 0 for a match, 1 for none, and anything else when it did not run.
  LC_ALL=C grep -PzoaH -e "$pattern" -- "${files[@]}" | tr '\0' '\n' || found=$?
  case "$found" in
    0)
      echo "ERROR: the lines above write $what into a file. Make it when the test runs." >&2
      exit 1
      ;;
    1) ;;
    *)
      echo "ERROR: the search for $what did not run (exit $found)" >&2
      exit 1
      ;;
  esac
}

search "$(IFS='|' && echo "${patterns[*]}")" "a key or a token" . "${excluded[@]}"

# In the pattern: a first argument, whose own parentheses are balanced, then a literal as
# the last one. White space or a comment may stand on either side of the literal.
comment='//[^\n]*|/\*(?s:.*?)\*/'
string='"(?:[^"\\]|\\(?s:.))*"'
piece="$comment|[^()\"]|$string"
gap="(?:\\s|$comment)*"
call="KeyStore::(?:create|open)\\w*\\((?:$piece|(\\((?:$piece|(?1))*\\)))*?,$gap&?$gap(?:$string|r(#*)\"(?s:.*?)\"\\g{-1})$gap,?$gap\\)"
search "$call" "a passphrase" '*.rs' '*.md'

echo "no-written-secrets: no key, token or passphrase is written into a file"
