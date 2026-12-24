#!/usr/bin/env bash
# Baixa do zero o Media3 1.4.1 (ExoPlayer + HLS) e as dependencias
# transitivas declaradas nos POMs, sem Gradle.
# Fontes conferidas em 2026-12-23:
#   dl.google.com/dl/android/maven2  (androidx)
#   repo1.maven.org/maven2           (guava e afins, kotlin)
# Uso: ./baixar-media3.sh   (artefatos em ./artifacts, ao lado do script)
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
OUT="$DIR/artifacts"
mkdir -p "$OUT"

GOOGLE="https://dl.google.com/dl/android/maven2"
CENTRAL="https://repo1.maven.org/maven2"

baixar() {
    # $1 = URL completa, $2 = nome do arquivo destino
    echo "baixando $2"
    curl -fL --retry 3 --connect-timeout 20 -o "$OUT/$2.tmp" "$1"
    mv "$OUT/$2.tmp" "$OUT/$2"
}

# --- Media3 1.4.1: exoplayer + hls e transitivas media3 dos POMs ---
for a in media3-exoplayer media3-exoplayer-hls media3-common \
         media3-container media3-datasource media3-decoder \
         media3-extractor media3-database; do
    baixar "$GOOGLE/androidx/media3/$a/1.4.1/$a-1.4.1.aar" "$a-1.4.1.aar"
done

# --- AndroidX declarado nos POMs do Media3 ---
baixar "$GOOGLE/androidx/annotation/annotation/1.3.0/annotation-1.3.0.jar" \
       "annotation-1.3.0.jar"
baixar "$GOOGLE/androidx/annotation/annotation-experimental/1.3.1/annotation-experimental-1.3.1.aar" \
       "annotation-experimental-1.3.1.aar"
baixar "$GOOGLE/androidx/collection/collection/1.2.0/collection-1.2.0.jar" \
       "collection-1.2.0.jar"
baixar "$GOOGLE/androidx/core/core/1.8.0/core-1.8.0.aar" \
       "core-1.8.0.aar"
baixar "$GOOGLE/androidx/exifinterface/exifinterface/1.3.6/exifinterface-1.3.6.aar" \
       "exifinterface-1.3.6.aar"

# --- Transitivas do androidx.core 1.8.0 (POM dele) ---
baixar "$GOOGLE/androidx/concurrent/concurrent-futures/1.0.0/concurrent-futures-1.0.0.jar" \
       "concurrent-futures-1.0.0.jar"
baixar "$GOOGLE/androidx/lifecycle/lifecycle-runtime/2.3.1/lifecycle-runtime-2.3.1.aar" \
       "lifecycle-runtime-2.3.1.aar"
baixar "$GOOGLE/androidx/lifecycle/lifecycle-common/2.3.1/lifecycle-common-2.3.1.jar" \
       "lifecycle-common-2.3.1.jar"
baixar "$GOOGLE/androidx/versionedparcelable/versionedparcelable/1.1.1/versionedparcelable-1.1.1.aar" \
       "versionedparcelable-1.1.1.aar"
baixar "$GOOGLE/androidx/arch/core/core-common/2.1.0/core-common-2.1.0.jar" \
       "core-common-2.1.0.jar"
baixar "$GOOGLE/androidx/arch/core/core-runtime/2.1.0/core-runtime-2.1.0.aar" \
       "core-runtime-2.1.0.aar"

# --- Guava 33.0.0-android (media3-common) e transitivas do POM pai ---
# listenablefuture fica fora de proposito: a versao pedida pelo guava e a
# vazia (9999.0-empty-to-avoid-conflict-with-guava) e a classe
# ListenableFuture ja vem dentro do proprio guava; incluir o jar 1.0.0
# pedido pelo concurrent-futures duplicaria a classe no dex.
baixar "$CENTRAL/com/google/guava/guava/33.0.0-android/guava-33.0.0-android.jar" \
       "guava-33.0.0-android.jar"
baixar "$CENTRAL/com/google/guava/failureaccess/1.0.2/failureaccess-1.0.2.jar" \
       "failureaccess-1.0.2.jar"
baixar "$CENTRAL/com/google/code/findbugs/jsr305/3.0.2/jsr305-3.0.2.jar" \
       "jsr305-3.0.2.jar"
baixar "$CENTRAL/org/checkerframework/checker-qual/3.41.0/checker-qual-3.41.0.jar" \
       "checker-qual-3.41.0.jar"
baixar "$CENTRAL/com/google/errorprone/error_prone_annotations/2.23.0/error_prone_annotations-2.23.0.jar" \
       "error_prone_annotations-2.23.0.jar"
baixar "$CENTRAL/com/google/j2objc/j2objc-annotations/2.8/j2objc-annotations-2.8.jar" \
       "j2objc-annotations-2.8.jar"

# --- Kotlin: annotation-experimental 1.3.1 declara kotlin-stdlib 1.7.10 ---
baixar "$CENTRAL/org/jetbrains/kotlin/kotlin-stdlib/1.7.10/kotlin-stdlib-1.7.10.jar" \
       "kotlin-stdlib-1.7.10.jar"
baixar "$CENTRAL/org/jetbrains/annotations/13.0/annotations-13.0.jar" \
       "annotations-13.0.jar"

echo
echo "artefatos em $OUT:"
ls -la "$OUT"
