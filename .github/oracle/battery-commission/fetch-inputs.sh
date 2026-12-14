#!/usr/bin/env bash
# Fetch what the battery gates judge with, and refuse anything that is not what was pinned.
#
#   fetch-inputs.sh <directory>
#
# Writes, under <directory>:
#   commission/        the European Commission's "DPP Registry - Semantic Data Artifacts" ZIP, unpacked
#   cirpass-battery/   CIRPASS-2/ontologies-battery at the commit in cirpass2-pins.txt
#   cirpass-docs/      CIRPASS-2/ontologies-docs at the commit in cirpass2-pins.txt
#
# Nothing fetched is committed. The ZIP is EUPL-1.2 and this repository is Apache-2.0, and the
# Commission replaces its documents under the same link, so the ZIP is downloaded at run time and
# held to the sha256 recorded in the vocabulary record. That record is the single source for both
# the URL and the hash: change the pin there, not here.
#
# Run from the repository root.
set -euo pipefail

out="${1:?usage: fetch-inputs.sh <directory>}"
record=crates/dpp-vocab/vocabularies/ec-registry-semantic-artifacts.json
pins=.github/oracle/battery-commission/cirpass2-pins.txt

url=$(jq -er '.pins[] | select(.kind == "url-sha256" and (.target | contains("Semantic%20Data%20Artifacts"))) | .target' "$record")
want=$(jq -er '.pins[] | select(.kind == "url-sha256" and (.target | contains("Semantic%20Data%20Artifacts"))) | .value' "$record")
[[ "$want" =~ ^[0-9a-f]{64}$ ]] || { echo "the recorded pin is not a sha256: $want" >&2; exit 1; }

rm -rf "$out"
mkdir -p "$out/commission"

echo "fetching the Commission artifacts: $url"
curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 --max-time 120 \
    --output "$out/artifacts.zip" "$url"

got=$(sha256sum "$out/artifacts.zip" | cut -d' ' -f1)
if [[ "$got" != "$want" ]]; then
    echo "the Commission ZIP is not the pinned one: wanted $want, got $got" >&2
    exit 1
fi
echo "artifacts.zip sha256 $got matches the pin"

# A ZIP is untrusted until proven otherwise: no absolute paths, no `..`, no links.
if unzip -Z1 "$out/artifacts.zip" | grep -E '(^/|(^|/)\.\.(/|$))'; then
    echo "the ZIP holds a path that leaves its directory" >&2
    exit 1
fi
if unzip -Z "$out/artifacts.zip" | grep -E '^l'; then
    echo "the ZIP holds a symbolic link" >&2
    exit 1
fi
unzip -q "$out/artifacts.zip" -d "$out/commission"
echo "unpacked $(find "$out/commission" -type f | wc -l) files"

# `git fetch` of one full commit, then proof that the tree is that commit.
fetch_pinned() {
    local name=$1 dir=$2 sha
    sha=$(awk -v n="$name" '$1 == n { print $2 }' "$pins")
    [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || { echo "no full commit pinned for $name in $pins" >&2; exit 1; }
    git init --quiet "$dir"
    git -C "$dir" remote add origin "https://github.com/CIRPASS-2/$name.git"
    git -C "$dir" fetch --quiet --depth 1 origin "$sha"
    git -c advice.detachedHead=false -C "$dir" checkout --quiet FETCH_HEAD
    [[ "$(git -C "$dir" rev-parse HEAD)" == "$sha" ]] || { echo "$name is not at $sha" >&2; exit 1; }
    echo "$name at $sha"
}
fetch_pinned ontologies-battery "$out/cirpass-battery"
fetch_pinned ontologies-docs "$out/cirpass-docs"
