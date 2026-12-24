#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
: "${ANDROID_NDK_HOME:=${ANDROID_NDK_ROOT:-}}"
if [[ -z "$ANDROID_NDK_HOME" ]]; then echo "Set ANDROID_NDK_HOME to an installed Android NDK" >&2; exit 1; fi
HOST_TAG="linux-x86_64"
TOOLCHAIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$TOOLCHAIN/aarch64-linux-android26-clang"
cd "$ROOT"
rustup target add aarch64-linux-android
cargo build --release --target aarch64-linux-android
mkdir -p module/bin
install -m 0755 target/aarch64-linux-android/release/voltrixd module/bin/voltrixd
install -m 0755 target/aarch64-linux-android/release/voltrixctl module/bin/voltrixctl
