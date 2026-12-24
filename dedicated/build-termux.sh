#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export PATH="$ndk:$PATH"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$ndk/aarch64-linux-android26-clang"
export CXX_aarch64_linux_android="$ndk/aarch64-linux-android26-clang++"
export AR_aarch64_linux_android="$ndk/llvm-ar"
export CARGO_TARGET_DIR="$PWD/android/remote/target"
export CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_PANIC=unwind CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32
cargo build -j 3 --release --locked --target aarch64-linux-android --manifest-path android/remote/Cargo.toml --bin surco-enlace
cargo build -j 3 --release --locked --target aarch64-linux-android --bin surco
