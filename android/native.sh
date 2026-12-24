#!/bin/bash
set -eu
cd "$(dirname "$0")"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$ndk/armv7a-linux-androideabi26-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ndk/x86_64-linux-android26-clang"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
for pair in x86_64-linux-android:x86_64 aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a
do
  target=${pair%:*}
  abi=${pair#*:}
  cargo build -j 3 --locked --release --manifest-path core/Cargo.toml --target "$target"
  mkdir -p "build/lib/$abi"
  cp "core/target/$target/release/libsurco_mobile.so" "build/lib/$abi/"
done
bash remote/build.sh x86_64-linux-android:x86_64 aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a
