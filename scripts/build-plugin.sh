#!/usr/bin/env bash
# build-plugin.sh <plugin directory>
#
# Compiles one product-group plugin to plugins/target, and keeps the folders of this
# machine out of it. A panic message names its source file by its full path, so a plain
# build carries the home folder of whoever ran it, in a file made to be handed on.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$1"

# Asked for here, below plugins/, so that rust-toolchain.toml decides which compiler.
sysroot="$(rustc --print sysroot)"
commit="$(rustc -vV | sed -n 's/^commit-hash: //p')"

# The encoded form takes a path with a space in it, and RUSTFLAGS does not.
flags="--remap-path-prefix=$root=/plugin"
flags+=$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
flags+=$'\x1f'"--remap-path-prefix=$sysroot/lib/rustlib/src/rust=/rustc/$commit"

# The directory is named, because that is where `run-plugins` and a caller look. With
# another one set in the environment, they would find an older build here.
CARGO_ENCODED_RUSTFLAGS="$flags" \
    cargo build --target wasm32-unknown-unknown --release --target-dir "$root/plugins/target"
