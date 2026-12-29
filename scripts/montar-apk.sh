#!/usr/bin/env bash
# Monta o APK arm64 assinado sem Gradle: aapt2, dex do Media3, biblioteca
# Rust, libc++_shared.so, zipalign de página de 16 KB e apksigner.
# Uso: montar-apk.sh <lib.so> <pasta-dex> <saida.apk>
# TAILNET_SO opcional: librustfin_tailnet.so arm64 da tailnet embutida,
# entra em lib/arm64-v8a ao lado da biblioteca principal.
# Ambiente: SDK ou ANDROID_SDK_ROOT, NDK ou ANDROID_NDK_HOME, JDK ou
# JAVA_HOME, KEYSTORE, KS_PASS_FILE e KEY_PASS_FILE, ou as senhas em
# KS_PASS e KEY_PASS para o CI.
set -euo pipefail
SO=$1; DEXDIR=$2; OUT=$3
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
SDK="${SDK:-${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/workspace/tools/android-sdk}}}"
NDK="${NDK:-${ANDROID_NDK_HOME:-$HOME/workspace/tools/android-ndk}}"
JDK="${JDK:-${JAVA_HOME:-$HOME/workspace/tools/jdk21}}"
export JAVA_HOME="$JDK"; export PATH="$JDK/bin:$PATH"
BT="$(ls -d "$SDK"/build-tools/* | sort -V | tail -n 1)"
RES="$RAIZ/crates/rustfin-android/android/app/src/main/res"
MANIFEST="$RAIZ/crates/rustfin-android/android/app/src/main/AndroidManifest.xml"
W="$(mktemp -d)"; trap 'rm -rf "$W"' EXIT
"$BT/aapt2" compile --dir "$RES" -o "$W/res.zip"
"$BT/aapt2" link -o "$W/unsigned.apk" -I "$SDK/platforms/android-34/android.jar" \
  --manifest "$MANIFEST" "$W/res.zip"
mkdir -p "$W/stage/lib/arm64-v8a"
cp "$SO" "$W/stage/lib/arm64-v8a/librustfin_android.so"
cp "$DEXDIR"/classes*.dex "$W/stage/"
# O Skia pré-compilado do Slint referencia símbolo do libc++ de NDK mais
# novo; sem empacotar o libc++_shared.so o dlopen falha ao abrir.
cp "$NDK/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" \
  "$W/stage/lib/arm64-v8a/"
if [ -n "${TAILNET_SO:-}" ]; then
  cp "$TAILNET_SO" "$W/stage/lib/arm64-v8a/librustfin_tailnet.so"
  echo "tailnet embutida: $TAILNET_SO"
fi
(cd "$W/stage" && zip -q -0 -r "$W/unsigned.apk" classes*.dex lib)
"$BT/zipalign" -f -P 16 4 "$W/unsigned.apk" "$W/aligned.apk"
KS_ARGS=(--ks "$KEYSTORE")
if [ -n "${KS_PASS_FILE:-}" ]; then KS_ARGS+=(--ks-pass "file:$KS_PASS_FILE"); else KS_ARGS+=(--ks-pass "env:KS_PASS"); fi
if [ -n "${KEY_PASS_FILE:-}" ]; then KS_ARGS+=(--key-pass "file:$KEY_PASS_FILE"); else KS_ARGS+=(--key-pass "env:KEY_PASS"); fi
"$BT/apksigner" sign "${KS_ARGS[@]}" --out "$OUT" "$W/aligned.apk"
"$BT/apksigner" verify "$OUT"
"$BT/zipalign" -c -P 16 4 "$OUT" && echo "zipalign pagina ok: $OUT"
