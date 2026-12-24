//! Ícone do RustFin desenhado em código: círculo em gradiente azul
//! para roxo com play branco, igual ao logo da prévia. Serve para a
//! bandeja e para a notificação sem depender de arquivo solto. O
//! mesmo desenho foi gerado em assets/rustfin.ico e rustfin.png.

/// RGBA do ícone no tamanho pedido, canto transparente.
#[allow(dead_code)]
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let size = size.max(8);
    let mut out = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 / 2.0;
    let r = size as f32 * 0.48;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r {
                continue;
            }
            let t = (x + y) as f32 / (2.0 * size as f32);
            let (mut red, mut green, mut blue) = (
                (0x00 as f32 + (0x8b - 0x00) as f32 * t) as u8,
                (0xa4 as f32 + (0x5c - 0xa4) as f32 * t) as u8,
                (0xdc as f32 + (0xf6 - 0xdc) as f32 * t) as u8,
            );
            // Play branco no centro.
            let fx = x as f32 / size as f32;
            let fy = y as f32 / size as f32;
            let in_play = fx > 0.40 && fx < 0.70 && {
                let half = 0.18 * (1.0 - (fx - 0.40) / 0.30);
                (fy - 0.50).abs() < half
            };
            if in_play {
                red = 255;
                green = 255;
                blue = 255;
            }
            let alpha = if dist < r - 1.0 {
                255
            } else {
                (255.0 * (r - dist).clamp(0.0, 1.0)) as u8
            };
            let i = ((y * size + x) * 4) as usize;
            out[i] = red;
            out[i + 1] = green;
            out[i + 2] = blue;
            out[i + 3] = alpha;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icone_tem_circulo_e_play() {
        let rgba = icon_rgba(128);
        assert_eq!(rgba.len(), 128 * 128 * 4);
        assert_eq!(rgba[3], 0, "canto transparente");
        let centro = (64 * 128 + 64) * 4;
        assert_eq!(&rgba[centro..centro + 3], &[255, 255, 255], "play branco");
        let borda = (64 * 128 + 8) * 4;
        assert_eq!(rgba[borda + 3], 255, "círculo opaco na borda esquerda");
    }
}
