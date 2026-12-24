#!/usr/bin/env python3
"""Gera installer/rustfin.ico a partir do mesmo desenho do Android.

O desenho vem de crates/rustfin-android/android/app/src/main/res/
drawable/ic_launcher_foreground.xml: círculo azul #00a4dc, quarto
superior direito roxo #aa5cc3 e triângulo de play branco. Gerar por
código mantém o ícone do PC igual ao do celular sem arquivo de
imagem editado à mão. Tamanhos 16 a 256 no mesmo .ico, entradas em
PNG, que o Windows lê desde o Vista.

Uso: python3 scripts/pc/gerar-icone.py
Requer Pillow. A frente do app copia o .ico gerado para
crates/rustfin-pc/assets/rustfin.ico, onde o build.rs procura.
"""

import struct
from pathlib import Path

from PIL import Image, ImageDraw

AZUL = (0, 164, 220, 255)
ROXO = (170, 92, 195, 255)
BRANCO = (255, 255, 255, 255)
TAMANHOS = [16, 24, 32, 48, 64, 128, 256]


def desenhar(lado: int) -> Image.Image:
    # Desenha grande e reduz, para a borda do círculo ficar suave
    # também nos tamanhos pequenos da bandeja e da barra de tarefas.
    escala = 1024
    img = Image.new("RGBA", (escala, escala), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Mesmo desenho do vetor do Android (centro 54, raio 27 num
    # viewport de 108), ampliado em volta do centro: no Android o
    # círculo ocupa metade da largura por causa da zona segura do
    # ícone adaptativo, e no PC isso ficaria ilegível na bandeja.
    # Fator 1.76 leva o raio de 0.25 para 0.44 da largura.
    fator = 1.76

    def ponto(x: float, y: float):
        return (
            escala * (0.5 + (x / 108 - 0.5) * fator),
            escala * (0.5 + (y / 108 - 0.5) * fator),
        )

    caixa = [escala * 0.06, escala * 0.06, escala * 0.94, escala * 0.94]
    d.ellipse(caixa, fill=AZUL)
    # Quarto superior direito roxo: fatia de 270 a 360 graus.
    d.pieslice(caixa, start=270, end=360, fill=ROXO)
    # Play branco, mesmos pontos do vetor: 47,42, 65,54 e 47,66.
    d.polygon([ponto(47, 42), ponto(65, 54), ponto(47, 66)], fill=BRANCO)
    return img.resize((lado, lado), Image.LANCZOS)


def main() -> None:
    destino = Path(__file__).resolve().parents[2] / "installer" / "rustfin.ico"
    destino.parent.mkdir(parents=True, exist_ok=True)
    imagens = []
    for tamanho in TAMANHOS:
        from io import BytesIO

        buf = BytesIO()
        desenhar(tamanho).save(buf, format="PNG")
        imagens.append((tamanho, buf.getvalue()))
    cabecalho = struct.pack("<HHH", 0, 1, len(imagens))
    deslocamento = len(cabecalho) + 16 * len(imagens)
    entradas = b""
    corpo = b""
    for tamanho, png in imagens:
        entradas += struct.pack(
            "<BBBBHHII",
            0 if tamanho >= 256 else tamanho,
            0 if tamanho >= 256 else tamanho,
            0,
            0,
            1,
            32,
            len(png),
            deslocamento,
        )
        deslocamento += len(png)
        corpo += png
    destino.write_bytes(cabecalho + entradas + corpo)
    print(f"ícone gerado em {destino} ({destino.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
