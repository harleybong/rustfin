//! Barra de reprodução compartilhada: grafo de foco explícito do
//! player e passo de busca que acelera com a repetição da tecla.
//! Android e PC usam daqui; a TV espelha as mesmas regras no
//! JavaScript da interface, conferidas no check-ui.

/// Direção de seta no player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayerDir {
    Left,
    Right,
    Up,
    Down,
}

/// Zonas focáveis do player, na ordem visual: voltar, centro
/// (voltar 10, play, avançar 10), barra, ações e extras.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlayerFocus {
    Back,
    Back10,
    Toggle,
    Fwd10,
    Seek,
    Action(usize),
    Extra(usize),
}

impl PlayerFocus {
    /// Lista ordenada para Tab e Shift+Tab.
    pub fn order(actions: usize, extras: usize) -> Vec<PlayerFocus> {
        let mut list = vec![
            PlayerFocus::Back,
            PlayerFocus::Back10,
            PlayerFocus::Toggle,
            PlayerFocus::Fwd10,
            PlayerFocus::Seek,
        ];
        list.extend((0..actions).map(PlayerFocus::Action));
        list.extend((0..extras).map(PlayerFocus::Extra));
        list
    }

    pub fn tab(self, actions: usize, extras: usize, reverse: bool) -> PlayerFocus {
        let list = Self::order(actions, extras);
        let pos = list.iter().position(|item| *item == self).unwrap_or(2);
        let next = if reverse {
            (pos + list.len() - 1) % list.len()
        } else {
            (pos + 1) % list.len()
        };
        list[next]
    }

    /// Grafo explícito, sem navegação espacial: o centro desce para
    /// a barra, a barra sobe para o centro e desce para as ações, as
    /// ações sobem para a barra. Esquerda e direita andam dentro da
    /// fileira. Na barra, esquerda e direita são busca e quem chama
    /// trata antes, então aqui elas ficam na barra.
    pub fn moved(self, dir: PlayerDir, actions: usize, extras: usize) -> PlayerFocus {
        use PlayerDir::*;
        use PlayerFocus::*;
        let actions = actions.max(1);
        match (self, dir) {
            (Back, Down) => Back10,
            (Back, Right) => Toggle,
            (Back, _) => Back,
            (Back10, Right) => Toggle,
            (Back10, Down) => Seek,
            (Back10, Up) => Back,
            (Back10, Left) => Back10,
            (Toggle, Left) => Back10,
            (Toggle, Right) => Fwd10,
            (Toggle, Down) => Seek,
            (Toggle, Up) => Back,
            (Fwd10, Left) => Toggle,
            (Fwd10, Down) => Seek,
            (Fwd10, Up) => Back,
            (Fwd10, Right) => Fwd10,
            (Seek, Up) => Toggle,
            (Seek, Down) => Action(0),
            (Seek, Left) | (Seek, Right) => Seek,
            (Action(i), Left) => Action(i.saturating_sub(1)),
            (Action(i), Right) => Action((i + 1).min(actions - 1)),
            (Action(_), Up) => Seek,
            (Action(i), Down) => {
                if extras > 0 {
                    Extra(i.min(extras - 1))
                } else {
                    Action(i)
                }
            }
            (Extra(i), Left) => Extra(i.saturating_sub(1)),
            (Extra(i), Right) => Extra((i + 1).min(extras.saturating_sub(1))),
            (Extra(i), Up) => Action(i.min(actions - 1)),
            (Extra(i), Down) => Extra(i),
        }
    }
}

/// Passo de busca em segundos: base de 1% da duração com piso de 10,
/// acelerando com a repetição segurada da seta. Repetir rápido não
/// pode virar salto absurdo, então o passo tem teto de 300.
pub fn seek_step_seconds(duration: f64, repeats: u32) -> f64 {
    let base = (duration / 100.0).max(10.0);
    let factor = match repeats {
        0..=4 => 1.0,
        5..=9 => 2.0,
        10..=19 => 4.0,
        _ => 8.0,
    };
    (base * factor).min(300.0)
}

/// Alvo da prévia de busca, preso dentro do filme.
pub fn seek_preview_target(current: f64, duration: f64, delta: f64) -> f64 {
    let end = (duration - 1.0).max(0.0);
    (current + delta).clamp(0.0, end)
}

/// Frações desenhadas na barra: marcador e preenchimento seguem a
/// prévia aberta, nunca a posição real escondida atrás dela. O
/// buffer é camada separada e nunca vira progresso. Foto da TV em
/// 2027-01-01: posição 8, prévia 3064, buffer no fim, marcador
/// parado na esquerda e faixa clara inteira.
pub fn seek_bar_fractions(
    position: f64,
    preview: Option<f64>,
    buffered: f64,
    duration: f64,
) -> (f64, f64) {
    if duration <= 0.0 || !duration.is_finite() {
        return (0.0, 0.0);
    }
    let shown = preview.unwrap_or(position);
    let shown = if shown.is_finite() { shown } else { 0.0 };
    let buffered = if buffered.is_finite() { buffered } else { 0.0 };
    let shown_fraction = (shown / duration).clamp(0.0, 1.0);
    // Pipeline pode declarar buffer até o fim antes de codificar.
    // Teto honesto de 60s à frente, nunca filme inteiro pintado.
    let buffered = buffered.min(shown + 60.0);
    (
        shown_fraction,
        (buffered / duration).clamp(shown_fraction, 1.0),
    )
}

/// Queima pronta para retomar: o motor precisa ter trecho à frente
/// já codificado, não só metadados. Dois segundos bastam quando o filme já
/// anda; esperar oito pausado travava o pipeline da TV. Perto do fim,
/// basta o resto inteiro estar pronto.
pub fn burn_in_ready(ready_state: u8, buffered_ahead: f64, remaining: f64) -> bool {
    if ready_state < 3 || !buffered_ahead.is_finite() {
        return false;
    }
    let wanted = remaining.max(0.0).min(2.0);
    buffered_ahead >= wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grafo_centro_barra_acoes() {
        use PlayerDir::*;
        use PlayerFocus::*;
        // O defeito da TV: descer de voltar ou avançar 10 pulava a
        // barra e caía nas ações. Agora o centro inteiro desce nela.
        for center in [Back10, Toggle, Fwd10] {
            assert_eq!(center.moved(Down, 6, 0), Seek);
        }
        assert_eq!(Seek.moved(Up, 6, 0), Toggle);
        assert_eq!(Seek.moved(Down, 6, 0), Action(0));
        for i in 0..6 {
            assert_eq!(Action(i).moved(Up, 6, 0), Seek);
        }
        assert_eq!(Back10.moved(Right, 6, 0), Toggle);
        assert_eq!(Toggle.moved(Right, 6, 0), Fwd10);
        assert_eq!(Fwd10.moved(Left, 6, 0), Toggle);
        assert_eq!(Action(0).moved(Left, 6, 0), Action(0));
        assert_eq!(Action(5).moved(Right, 6, 0), Action(5));
        assert_eq!(Action(2).moved(Right, 6, 0), Action(3));
        assert_eq!(Seek.moved(Left, 6, 0), Seek);
        assert_eq!(Seek.moved(Right, 6, 0), Seek);
    }

    #[test]
    fn grafo_com_extras_e_tab() {
        use PlayerDir::*;
        use PlayerFocus::*;
        assert_eq!(Action(4).moved(Down, 5, 3), Extra(2));
        assert_eq!(Extra(1).moved(Up, 5, 3), Action(1));
        assert_eq!(Toggle.tab(5, 3, false), Fwd10);
        assert_eq!(Fwd10.tab(5, 3, false), Seek);
        assert_eq!(Seek.tab(5, 3, false), Action(0));
        assert_eq!(Extra(2).tab(5, 3, false), Back);
        assert_eq!(Back.tab(5, 3, true), Extra(2));
        assert_eq!(Seek.tab(5, 3, true), Fwd10);
    }

    #[test]
    fn passo_acelera_com_repeticao() {
        assert_eq!(seek_step_seconds(600.0, 0), 10.0);
        assert_eq!(seek_step_seconds(7200.0, 0), 72.0);
        assert_eq!(seek_step_seconds(7200.0, 5), 144.0);
        assert_eq!(seek_step_seconds(7200.0, 10), 288.0);
        assert_eq!(seek_step_seconds(7200.0, 30), 300.0);
        assert_eq!(seek_step_seconds(0.0, 0), 10.0);
    }

    #[test]
    fn marcador_segue_previa_e_buffer_nao_vira_progresso() {
        let (shown, buffered) =
            seek_bar_fractions(8.0, Some(3064.0), 6128.0, 6128.0);
        assert!((shown - 0.5).abs() < 0.0001);
        assert!(buffered < 0.52);
        let (shown, _) = seek_bar_fractions(8.0, None, 6128.0, 6128.0);
        assert!(shown < 0.01);
        assert_eq!(seek_bar_fractions(10.0, None, 10.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn queima_so_retoma_com_trecho_pronto() {
        assert!(!burn_in_ready(2, 30.0, 3600.0));
        assert!(!burn_in_ready(3, 1.0, 3600.0));
        assert!(burn_in_ready(3, 2.0, 3600.0));
        assert!(burn_in_ready(4, 5.0, 5.0));
        assert!(!burn_in_ready(4, f64::NAN, 5.0));
    }

    #[test]
    fn previa_preso_nas_pontas() {
        assert_eq!(seek_preview_target(5.0, 100.0, -10.0), 0.0);
        assert_eq!(seek_preview_target(95.0, 100.0, 10.0), 99.0);
        assert_eq!(seek_preview_target(50.0, 100.0, 10.0), 60.0);
    }
}
