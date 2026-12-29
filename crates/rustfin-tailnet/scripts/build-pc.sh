#!/bin/sh
# Compila o sidecar do PC. Uso: build-pc.sh [pasta-de-saida]
# GOOS e GOARCH do ambiente escolhem o alvo, o padrão é o da máquina.
set -eu
cd "$(dirname "$0")/../go"
saida="${1:-../dist}"
mkdir -p "$saida"
nome="rustfin-tailnet"
if [ "${GOOS:-}" = "windows" ]; then
  nome="rustfin-tailnet.exe"
fi
CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" -o "$saida/$nome" ./cmd/rustfin-tailnet
echo "$saida/$nome"
