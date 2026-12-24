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

clean_up() {
    local sources
    # The lists of what this run compiled name the folder its own sources were unpacked in.
    # Another run has its own, with the same crates in it.
    { grep -rhoE '/registry/src/-[0-9a-f]+/' --include='*.d' "$folder" || true; } | sort -u |
        while read -r sources; do
            rm -rf "${CARGO_HOME:-$HOME/.cargo}$sources"
        done
    rm -rf "$folder"
}
trap clean_up EXIT

# `--allow-dirty`: see `package-check` in the justfile.
CARGO_TARGET_DIR="$folder" cargo package --allow-dirty --workspace \
    --exclude dpp-tests --exclude dpp-benches
