#!/bin/bash
set -eu
cd "$(dirname "$0")"
: "${ANDROID_JAR:?}" "${BUILD_TOOLS:?}" "${ZXING:?}" "${SURCO_KEYSTORE:?}" "${SURCO_STOREPASS:?}"
export PATH="$BUILD_TOOLS:$JAVA_HOME/bin:$PATH"
mkdir -p build/{classes,gen,dex} build/assets
for abi in arm64-v8a armeabi-v7a x86_64
do
 test -s "build/lib/$abi/libsurco_mobile.so"
 test -s "build/lib/$abi/libsurco_link.so"
done
rm -rf build/classes build/dex
mkdir -p build/classes build/dex
aapt2 compile --dir res -o build/res.zip
aapt2 link --custom-package app.surco.player --manifest AndroidManifest.xml -I "$ANDROID_JAR" --java build/gen -A assets -o build/app.apk build/res.zip
javac -encoding UTF-8 -source 8 -target 8 -Xlint:-options -bootclasspath "$ANDROID_JAR" -cp "$ZXING:$BUILD_TOOLS/core-lambda-stubs.jar" -d build/classes $(find src build/gen -name '*.java')
jar cf build/app.jar -C build/classes .
d8 --release --min-api 26 --lib "$ANDROID_JAR" --output build/dex build/app.jar "$ZXING"
(cd build/dex && zip -q ../app.apk *.dex)
(cd build && zip -qr app.apk lib)
zipalign -f -P 16 4 build/app.apk build/aligned.apk
apksigner sign --ks "$SURCO_KEYSTORE" --ks-key-alias surco --ks-pass env:SURCO_STOREPASS --out build/Surco.apk build/aligned.apk
apksigner verify --verbose --print-certs build/Surco.apk
