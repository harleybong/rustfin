#!/usr/bin/env bash
# Prova de compilacao da cola Java do player: javac contra o android.jar
# e os jars do Media3, depois d8 gerando os dex da cola mais dependencias.
# Nao assina APK e nao toca em manifesto, Rust nem Slint.
# Uso: ./compilar-player.sh   (dex em ./dex, ao lado do script)
# Caminhos podem ser trocados por variavel de ambiente: JDK, SDK, FONTE.
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ART="$DIR/artifacts"
DEX="$DIR/dex"
TRABALHO="$DIR/build"
JDK="${JDK:-${JAVA_HOME:-$HOME/workspace/tools/jdk21}}"
SDK="${SDK:-${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/workspace/tools/android-sdk}}}"
ANDROID_JAR="$SDK/platforms/android-34/android.jar"
D8="$SDK/build-tools/36.0.0/d8"
RAIZ="$(cd "$DIR/.." && pwd)"
FONTE="${FONTE:-$RAIZ/crates/rustfin-android/android/app/src/main/java/app/rustfin/PlayerBridge.java}"
export JAVA_HOME="$JDK"
export PATH="$JDK/bin:$PATH"

if [ ! -d "$ART" ] || [ -z "$(ls -A "$ART" 2>/dev/null)" ]; then
    echo "artefatos ausentes, rodando baixar-media3.sh" >&2
    "$DIR/baixar-media3.sh"
fi

rm -rf "$TRABALHO" "$DEX"
mkdir -p "$TRABALHO/jars" "$TRABALHO/classes" "$DEX"

# AAR entra no dex pelo classes.jar de dentro dele. Recursos (res, R.txt)
# dos AARs nao sao mesclados aqui: a cola nao usa recurso nenhum.
JARS=()
for aar in "$ART"/*.aar; do
    nome="$(basename "$aar" .aar)"
    unzip -q -o "$aar" classes.jar -d "$TRABALHO/jars/$nome"
    JARS+=("$TRABALHO/jars/$nome/classes.jar")
done
for jar in "$ART"/*.jar; do
    JARS+=("$jar")
done

CP="$ANDROID_JAR"
for jar in "${JARS[@]}"; do
    CP="$CP:$jar"
done

echo "javac $FONTE e servico de download"
FONTES=("$FONTE" "$(dirname "$FONTE")/DownloadService.java" "$(dirname "$FONTE")/BootReceiver.java")
"$JDK/bin/javac" -source 8 -target 8 -encoding UTF-8 \
    -cp "$CP" -d "$TRABALHO/classes" "${FONTES[@]}"

echo "d8 (min-api 26, igual ao minSdk do manifesto)"
# Sem --release: o d8 gera classes.dex e, se passar do limite de metodos,
# classes2.dex em diante, no mesmo diretorio.
EXTRA=()
if [ -n "${EXTRA_DEX:-}" ]; then EXTRA+=("$EXTRA_DEX"); fi
"$D8" --min-api 26 --lib "$ANDROID_JAR" --output "$DEX" \
    "$TRABALHO"/classes/app/rustfin/*.class \
    "${JARS[@]}" "${EXTRA[@]}"

echo
echo "dex gerados em $DEX:"
ls -la "$DEX"
if [ -f "$DEX/classes2.dex" ]; then
    echo "multidex: sim"
else
    echo "multidex: nao"
fi
