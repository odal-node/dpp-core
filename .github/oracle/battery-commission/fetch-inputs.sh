#!/usr/bin/env bash
# Fetch what the battery gates judge with, and refuse anything that is not what was pinned.
#
#   fetch-inputs.sh <directory>
#
# Writes, under <directory>:
#   commission/        the European Commission's "DPP Registry - Semantic Data Artifacts" release 1.0.0
#   cirpass-battery/   CIRPASS-2/ontologies-battery at the commit in cirpass2-pins.txt
#   cirpass-docs/      CIRPASS-2/ontologies-docs at the commit in cirpass2-pins.txt
#
# Nothing fetched is committed. Release 1.0.0 is EUPL-1.2 and this repository is Apache-2.0. The
# Commission replaced the ZIP behind its download link with release 2.0.0 on 18 December 2026, and
# the host its artefacts name has no DNS record, so release 1.0.0 is read from the copy that
# commission-pins.txt names, at a full commit. Where it comes from proves nothing: every file is held
# to commission-1.0.0.sha256, the sha256 of each entry of the ZIP the Commission served, and only
# the files listed there are copied.
#
# Run from the repository root.
set -euo pipefail

out="${1:?usage: fetch-inputs.sh <directory>}"
here=.github/oracle/battery-commission
manifest=$here/commission-1.0.0.sha256
commission_pins=$here/commission-pins.txt
pins=$here/cirpass2-pins.txt

rm -rf "$out"
mkdir -p "$out/commission"

read -r repo sha dir < <(grep -v -e '^#' -e '^[[:space:]]*$' "$commission_pins")
[[ "$repo" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || { echo "no repository pinned in $commission_pins" >&2; exit 1; }
[[ "$sha" =~ ^[0-9a-f]{40}$ ]] || { echo "no full commit pinned in $commission_pins" >&2; exit 1; }
[[ -n "$dir" && "$dir" != /* && ! "$dir" =~ (^|/)\.\.(/|$) ]] || { echo "the pinned directory is not a path inside the repository: $dir" >&2; exit 1; }

# Only the release's own blobs are downloaded: a partial clone, checked out sparsely.
copy="$out/commission-copy"
git init --quiet "$copy"
git -C "$copy" remote add origin "https://github.com/$repo.git"
git -C "$copy" config core.sparseCheckout true
printf '/%s/\n' "$dir" > "$copy/.git/info/sparse-checkout"
git -C "$copy" fetch --quiet --depth 1 --filter=blob:none origin "$sha"
git -c advice.detachedHead=false -C "$copy" checkout --quiet FETCH_HEAD
[[ "$(git -C "$copy" rev-parse HEAD)" == "$sha" ]] || { echo "$repo is not at $sha" >&2; exit 1; }
echo "release 1.0.0 read from $repo at $sha, $dir"

# The release is exactly the listed files, each with the bytes the Commission served.
listed=0
while read -r _ path; do
    mkdir -p "$out/commission/$(dirname "$path")"
    cp -- "$copy/$dir/$path" "$out/commission/$path"
    listed=$((listed + 1))
done < <(grep -v '^#' "$manifest")
grep -v '^#' "$manifest" | (cd "$out/commission" && sha256sum --check --strict --quiet) || {
    echo "release 1.0.0 is not the one the Commission served: a file differs from $manifest" >&2
    exit 1
}
echo "release 1.0.0: $listed files match $manifest"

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
