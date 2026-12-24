//! Pilha de telas compartilhada: voltar navega dentro do app e só
//! fecha no fim da pilha, igual nos três alvos.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Home,
    Library { id: String, title: String },
    Details { id: String },
    Search,
    Downloads,
    Settings,
    Player { id: String },
}

#[derive(Debug, Clone)]
pub struct NavStack {
    stack: Vec<Screen>,
}

impl Default for NavStack {
    fn default() -> Self {
        Self {
            stack: vec![Screen::Home],
        }
    }
}

impl NavStack {
    pub fn new(root: Screen) -> Self {
        Self { stack: vec![root] }
    }

    pub fn current(&self) -> &Screen {
        self.stack.last().expect("pilha nunca vazia")
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn push(&mut self, screen: Screen) {
        if self.current() != &screen {
            self.stack.push(screen);
        }
    }

    /// Voltar: devolve a tela atual depois de voltar, ou None quando a
    /// pilha acabou e o sistema pode fechar o app.
    pub fn back(&mut self) -> Option<&Screen> {
        if self.stack.len() > 1 {
            self.stack.pop();
            Some(self.current())
        } else {
            None
        }
    }

    /// Trocar de aba entra na pilha: o voltar do celular retorna
    /// para a aba anterior e só fecha no fim da pilha, padrão dele.
    /// A pilha antiga limpava aqui e o voltar fechava o app em
    /// qualquer aba, defeito provado no teste real da 0.2.0.
    pub fn switch_tab(&mut self, tab: Screen) {
        if self.current() != &tab {
            self.stack.push(tab);
            if self.stack.len() > 24 {
                self.stack.remove(1);
            }
        }
    }

    /// Índice da aba da tela, para a interface sincronizar ao voltar.
    pub fn tab_index(screen: &Screen) -> i32 {
        match screen {
            Screen::Library { .. } => 1,
            Screen::Search => 2,
            Screen::Downloads => 3,
            Screen::Settings => 4,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voltar_sobe_a_pilha_e_so_fecha_no_fim() {
        let mut nav = NavStack::default();
        nav.push(Screen::Library {
            id: "1".into(),
            title: "Filmes".into(),
        });
        nav.push(Screen::Details { id: "9".into() });
        assert_eq!(nav.depth(), 3);
        assert!(matches!(nav.back(), Some(Screen::Library { .. })));
        assert!(matches!(nav.back(), Some(Screen::Home)));
        assert!(nav.back().is_none());
        assert_eq!(nav.current(), &Screen::Home);
    }

    #[test]
    fn trocar_de_aba_entra_na_pilha_e_voltar_retorna() {
        let mut nav = NavStack::default();
        nav.switch_tab(Screen::Library {
            id: String::new(),
            title: String::new(),
        });
        nav.switch_tab(Screen::Search);
        nav.switch_tab(Screen::Search);
        assert_eq!(nav.depth(), 3);
        assert!(matches!(nav.back(), Some(Screen::Library { .. })));
        assert!(matches!(nav.back(), Some(Screen::Home)));
        assert!(nav.back().is_none());
        assert_eq!(NavStack::tab_index(&Screen::Downloads), 3);
        assert_eq!(NavStack::tab_index(&Screen::Settings), 4);
    }
}
