#!/bin/sh
# Compila a biblioteca compartilhada do Android, uma ABI por vez.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk build-android.sh [arm64-v8a|armeabi-v7a|x86_64] [pasta-de-saida]
set -eu
abi="${1:-arm64-v8a}"
saida="${2:-../dist/jniLibs/$abi}"
api="${ANDROID_API:-24}"
: "${ANDROID_NDK_HOME:?defina ANDROID_NDK_HOME com o caminho do NDK}"
case "$abi" in
  arm64-v8a)   goarch=arm64; clang="aarch64-linux-android${api}-clang" ;;
  armeabi-v7a) goarch=arm;   clang="armv7a-linux-androideabi${api}-clang" ;;
  x86_64)      goarch=amd64; clang="x86_64-linux-android${api}-clang" ;;
  *) echo "ABI não suportada: $abi" >&2; exit 2 ;;
esac
# O NDK traz o clang por sistema do host. Linux e macOS usam o mesmo
# nome de pasta nas versões atuais, Windows usa windows-x86_64.
host="linux-x86_64"
case "$(uname -s)" in
  Darwin) host="darwin-x86_64" ;;
  MINGW*|MSYS*|CYGWIN*) host="windows-x86_64" ;;
esac
cc="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$host/bin/$clang"
cd "$(dirname "$0")/../go"
mkdir -p "$saida"
GOOS=android GOARCH="$goarch" CGO_ENABLED=1 CC="$cc" \
  go build -tags cshared -trimpath -ldflags "-s -w" \
  -buildmode=c-shared -o "$saida/librustfin_tailnet.so" ./cmd/rustfin-tailnet-lib
# O cabeçalho gerado fica para consulta da FFI, não entra no APK.
rm -f "$saida/librustfin_tailnet.h"
echo "$saida/librustfin_tailnet.so"
