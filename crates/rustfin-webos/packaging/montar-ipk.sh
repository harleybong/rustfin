#!/bin/sh
# Monta o IPK unico do RustFin webOS sem depender de ares-package.
# Estrutura ar: debian-binary, control.tar.gz, data.tar.gz.
# Uso:
#   ./montar-ipk.sh <caminho-do-binario-rust> [pasta-de-saida]
# Sem argumento, procura o binario nos lugares padrao de compilacao.
# Saida: <saida>/app.rustfin.webos_1.0.6_arm.ipk e
#        <saida>/rustfin-1.0.6-webos.zip com o IPK dentro.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
CRATE_DIR=$(dirname "$SCRIPT_DIR")
VERSION="1.0.6"
APP_ID="app.rustfin.webos"
SERVICE_ID="app.rustfin.webos.service"

BINARY="${1:-}"
OUT_DIR="${2:-$CRATE_DIR/dist}"

if [ -z "$BINARY" ]; then
  for candidate in \
    "$CRATE_DIR/target/armv7-unknown-linux-gnueabihf/release/rustfin-webos" \
    "$CRATE_DIR/../../target/armv7-unknown-linux-gnueabihf/release/rustfin-webos" \
    "$CRATE_DIR/dist/rustfin-webos"; do
    if [ -f "$candidate" ]; then
      BINARY="$candidate"
      break
    fi
  done
fi

if [ -z "$BINARY" ] || [ ! -f "$BINARY" ]; then
  echo "Erro: binario Rust nao encontrado." >&2
  echo "Passe o caminho como argumento: ./montar-ipk.sh <caminho-do-binario-rust> [pasta-de-saida]" >&2
  echo "O binario esperado e o rustfin-webos compilado para a TV (armv7, glibc antiga da meta webOS 4.x)." >&2
  exit 1
fi

for needed in appinfo.json index.html icon.png largeIcon.png \
  service/services.json service/package.json service/index.js; do
  if [ ! -f "$SCRIPT_DIR/$needed" ]; then
    echo "Erro: arquivo de empacotamento faltando: $SCRIPT_DIR/$needed" >&2
    exit 1
  fi
done

mkdir -p "$OUT_DIR"
OUT_DIR=$(CDPATH= cd -- "$OUT_DIR" && pwd)
IPK_NAME="${APP_ID}_${VERSION}_arm.ipk"
ZIP_NAME="rustfin-${VERSION}-webos.zip"

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT INT TERM

APP_DIR="$STAGE/data/usr/palm/applications/$APP_ID"
SERVICE_DIR="$STAGE/data/usr/palm/services/$SERVICE_ID"
PACKAGE_DIR="$STAGE/data/usr/palm/packages/$APP_ID"
mkdir -p "$APP_DIR" "$SERVICE_DIR" "$PACKAGE_DIR" "$STAGE/control"

# Sem packageinfo.json o appInstallService instala o app mas nao
# registra o servico JS, e a tela de abertura espera para sempre.
# Provado na TV real em 2026-12-24, comparando com o Litefin.
cat > "$PACKAGE_DIR/packageinfo.json" <<EOF
{
  "id": "$APP_ID",
  "version": "$VERSION",
  "app": "$APP_ID",
  "services": [
    "$SERVICE_ID"
  ]
}
EOF

cp "$SCRIPT_DIR/appinfo.json" "$APP_DIR/appinfo.json"
cp "$SCRIPT_DIR/index.html" "$APP_DIR/index.html"
cp "$SCRIPT_DIR/icon.png" "$APP_DIR/icon.png"
cp "$SCRIPT_DIR/largeIcon.png" "$APP_DIR/largeIcon.png"
cp "$SCRIPT_DIR/service/services.json" "$SERVICE_DIR/services.json"
cp "$SCRIPT_DIR/service/package.json" "$SERVICE_DIR/package.json"
cp "$SCRIPT_DIR/service/index.js" "$SERVICE_DIR/index.js"
cp "$BINARY" "$SERVICE_DIR/rustfin-webos"
chmod 755 "$SERVICE_DIR/rustfin-webos"

# O servico JS roda fora do root na TV. Com arquivo 660 e pasta 770,
# como saiu na primeira montagem, ele nao le o proprio index.js e o
# servico nunca responde, tela de abertura presa de novo. Provado na
# TV real em 2026-12-24 comparando com o Litefin, tudo legivel.
chmod -R a+rX "$STAGE/data"

INSTALLED_KB=$(du -sk "$STAGE/data" | cut -f1)
cat > "$STAGE/control/control" <<EOF
Package: $APP_ID
Version: $VERSION
Section: misc
Priority: optional
Architecture: arm
Installed-Size: $INSTALLED_KB
Maintainer: RustFin
Description: Cliente de filmes e series para servidor Jellyfin ou Ferrofin, com servico local em Rust.
webOS-Package-Format-Version: 2
webOS-Packager-Version: rustfin-montar-ipk
EOF

printf '2.0\n' > "$STAGE/debian-binary"

# tar deterministico o bastante: dono root, ordem estavel.
tar -czf "$STAGE/control.tar.gz" --owner=0 --group=0 --numeric-owner \
  -C "$STAGE/control" ./control
tar -czf "$STAGE/data.tar.gz" --owner=0 --group=0 --numeric-owner \
  -C "$STAGE/data" ./usr

# IPK e um arquivo ar. Escreve com python3 para nao depender de binutils.
python3 - "$STAGE" "$OUT_DIR/$IPK_NAME" <<'PYEOF'
import os
import sys
import time

stage, out_path = sys.argv[1], sys.argv[2]
members = ["debian-binary", "control.tar.gz", "data.tar.gz"]
now = int(time.time())
with open(out_path, "wb") as out:
    out.write(b"!<arch>\n")
    for name in members:
        data = open(os.path.join(stage, name), "rb").read()
        header = "%-16s%-12d%-6d%-6d%-8o%-10d`\n" % (
            name + "/", now, 0, 0, 0o100644, len(data))
        out.write(header.encode("ascii"))
        out.write(data)
        if len(data) % 2:
            out.write(b"\n")
PYEOF

# Zip com o IPK dentro, formato de entrega pelo chat.
rm -f "$OUT_DIR/$ZIP_NAME"
python3 - "$OUT_DIR/$IPK_NAME" "$OUT_DIR/$ZIP_NAME" "$IPK_NAME" <<'PYEOF'
import sys
import zipfile

ipk_path, zip_path, arcname = sys.argv[1], sys.argv[2], sys.argv[3]
with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
    z.write(ipk_path, arcname)
PYEOF

echo "IPK pronto: $OUT_DIR/$IPK_NAME"
echo "Zip pronto: $OUT_DIR/$ZIP_NAME"
