#!/bin/bash
set -eu
cd "$(dirname "$0")"
ndk="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export PATH="$ndk:$PATH"
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
for pair in "${@:-x86_64-linux-android:x86_64}"
do
 target=${pair%:*}
 abi=${pair#*:}
 case "$abi" in
    arm64-v8a) prefix=aarch64-linux-android ;;
    armeabi-v7a) prefix=armv7a-linux-androideabi ;;
    x86_64) prefix=x86_64-linux-android ;;
 esac
 tc=${target//-/_}
 export "CARGO_TARGET_${tc^^}_LINKER=$ndk/${prefix}26-clang"
 export "CC_${tc}=$ndk/${prefix}26-clang"
 export "CXX_${tc}=$ndk/${prefix}26-clang++"
 export "AR_${tc}=$ndk/llvm-ar"
 cargo build --locked -j 3 --release --lib --target "$target"
 mkdir -p "../build/lib/$abi"
 cp "target/$target/release/libsurco_link.so" "../build/lib/$abi/"
done
