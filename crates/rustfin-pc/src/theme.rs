//! Temas claro, escuro e OLED auditados: em nenhum deles ícone ou
//! texto secundário some. A cara escura segue a prévia aprovada, fundo
//! quase preto, barra superior escura e azul como cor de ação.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Dark,
    Light,
    Oled,
}

impl Theme {
    pub fn from_pref(value: i32) -> Theme {
        match value {
            1 => Theme::Light,
            2 => Theme::Oled,
            _ => Theme::Dark,
        }
    }
    pub fn to_pref(self) -> i32 {
        match self {
            Theme::Dark => 0,
            Theme::Light => 1,
            Theme::Oled => 2,
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub bg: u32,
    pub bg_deep: u32,
    pub topbar: u32,
    pub sidebar: u32,
    pub card: u32,
    pub card_hover: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub input: u32,
    pub chip: u32,
    pub danger: u32,
    pub ok: u32,
}

pub fn palette(theme: Theme) -> Palette {
    match theme {
        // Prévia aprovada: fundo #101010, barra #1c1c1c, azul #00a4dc.
        Theme::Dark => Palette {
            bg: 0x101010,
            bg_deep: 0x0a0a0a,
            topbar: 0x1c1c1c,
            sidebar: 0x161616,
            card: 0x1f1f1f,
            card_hover: 0x2a2a2a,
            border: 0x333333,
            text: 0xffffff,
            muted: 0xb8b8b8,
            faint: 0x8a8a8a,
            accent: 0x00a4dc,
            accent_text: 0xffffff,
            input: 0x262626,
            chip: 0x2b2b2b,
            danger: 0xff6b6b,
            ok: 0x4ade80,
        },
        Theme::Light => Palette {
            bg: 0xf4f4f6,
            bg_deep: 0xe9e9ee,
            topbar: 0xffffff,
            sidebar: 0xffffff,
            card: 0xffffff,
            card_hover: 0xeef6fb,
            border: 0xd4d4dc,
            text: 0x16161a,
            muted: 0x4c4c55,
            faint: 0x6d6d78,
            accent: 0x0077a8,
            accent_text: 0xffffff,
            input: 0xffffff,
            chip: 0xe6e6ec,
            danger: 0xc62828,
            ok: 0x1b7a43,
        },
        // OLED: preto puro no fundo, mas borda, texto secundário e
        // ícone inativo em cinza claro legível, nunca sumindo.
        Theme::Oled => Palette {
            bg: 0x000000,
            bg_deep: 0x000000,
            topbar: 0x000000,
            sidebar: 0x000000,
            card: 0x0d0d0d,
            card_hover: 0x1a1a1a,
            border: 0x3d3d3d,
            text: 0xffffff,
            muted: 0xd0d0d0,
            faint: 0xa8a8a8,
            accent: 0x00b4f0,
            accent_text: 0xffffff,
            input: 0x141414,
            chip: 0x1c1c1c,
            danger: 0xff8585,
            ok: 0x5eeaa0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: u32) -> f32 {
        let (r, g, b) = (
            ((c >> 16) & 0xff) as f32,
            ((c >> 8) & 0xff) as f32,
            (c & 0xff) as f32,
        );
        (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
    }

    #[test]
    fn nenhum_tema_apaga_texto_nem_icone() {
        for theme in [Theme::Dark, Theme::Light, Theme::Oled] {
            let p = palette(theme);
            // Contraste grosseiro de luminância entre fundo e textos.
            assert!((lum(p.bg) - lum(p.text)).abs() > 0.55, "{theme:?} texto");
            assert!((lum(p.bg) - lum(p.muted)).abs() > 0.32, "{theme:?} suave");
            assert!((lum(p.bg) - lum(p.faint)).abs() > 0.22, "{theme:?} fraco");
            assert!((lum(p.topbar) - lum(p.text)).abs() > 0.5, "{theme:?} barra");
            assert!(
                (lum(p.sidebar) - lum(p.muted)).abs() > 0.3,
                "{theme:?} menu"
            );
            assert_ne!(p.border, p.bg, "{theme:?} borda some");
        }
        assert_eq!(palette(Theme::Oled).bg, 0);
    }
}
