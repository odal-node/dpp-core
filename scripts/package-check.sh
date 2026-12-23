#!/usr/bin/env bash
# Package every publishable crate of the workspace in the current directory and build each
# from its packaged form, the way crates.io receives it.
#
# cargo builds the packaged crates against each other through a registry it makes in the
# build folder, and it takes a version in a registry never to change. So on a second run
# at one version number it reuses the libraries it compiled and the sources it unpacked
# the first time: a crate that no longer builds passes, and one that was repaired fails.
#
# To empty the build folder is not enough. The sources are unpacked in cargo's home,
# under a name made from the folder's path. So each run has a folder with a path of its
# own, and takes the folder and those sources away when it ends.
set -euo pipefail

target="${CARGO_TARGET_DIR:-target}"
mkdir -p "$target"
folder="$(mktemp -d "$(cd "$target" && pwd)/package-check.XXXXXX")"
touch "$folder/started"

clean_up() {
    local unpacked crate packaged
    # Of a run that fails, the packages are still in the registry in the folder.
    packaged="$(find "$folder" -name '*.crate' -printf '%f\n')"
    for unpacked in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/-*/; do
        # Only what this run unpacked: newer than its start, and nothing in it but crates
        # that this run packaged.
        [ "$unpacked" -nt "$folder/started" ] || continue
        for crate in "$unpacked"*/; do
            grep -qxF "$(basename "$crate").crate" <<< "$packaged" || continue 2
        done
        rm -rf "$unpacked"
    done
    rm -rf "$folder"
}
trap clean_up EXIT

# `--allow-dirty`: see `package-check` in the justfile.
CARGO_TARGET_DIR="$folder" cargo package --allow-dirty --workspace \
    --exclude dpp-tests --exclude dpp-benches
