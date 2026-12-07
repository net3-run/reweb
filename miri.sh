#!/usr/bin/env bash

# Run Miri without discovering the repository `.cargo/config.toml`.
#
# Cargo loads config from the working directory only. The repository config
# enables `build-std`, which breaks the sysroot Miri prepares itself, and the
# `+aes` target feature, whose hardware intrinsics Miri cannot execute. Calling
# cargo from a scratch directory outside the repository and pointing it back
# with `--manifest-path` avoids both.
#
# Usage: ./miri.sh -p rejs_gc
# Miri flags go through MIRIFLAGS, e.g. MIRIFLAGS=-Zmiri-stack-size=8388608

set -e
DIR=$(realpath "${BASH_SOURCE[0]}") && DIR=${DIR%/*}

WORK=$(mktemp -d "${TMPDIR:-/tmp}/rejs_miri.XXXXXX")
trap 'rm -rf "$WORK"' EXIT

set -x
cd "$WORK"
cargo +nightly miri test --manifest-path "$DIR/Cargo.toml" "$@"
