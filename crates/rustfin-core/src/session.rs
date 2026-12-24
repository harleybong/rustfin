//! Sessão e preferências guardadas no aparelho. Endereço, usuário e
//! token chegam de quem usa, em tempo de execução, e nunca entram no
//! código.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Session {
    pub server_url: String,
    pub server_name: String,
    #[serde(default)]
    pub server_id: String,
    pub user_id: String,
    pub user_name: String,
    pub token: String,
    pub device_id: String,
    pub lang: String,
}

impl Session {
    pub fn is_valid(&self) -> bool {
        !self.server_url.is_empty() && !self.user_id.is_empty() && !self.token.is_empty()
    }
}

/// Servidor lembrado: aparece na tela de conexão mesmo fora da rede
/// local, como o endereço do Tailscale, que a descoberta não enxerga.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct KnownServer {
    pub name: String,
    pub url: String,
    /// Id do servidor, quando conhecido pela descoberta ou pelo login.
    /// É ele que junta os dois endereços do mesmo servidor, rede local
    /// e Tailscale, numa entrada só.
    #[serde(default)]
    pub id: String,
    /// Outros endereços do mesmo servidor, para queda automática
    /// quando o principal não responde.
    #[serde(default)]
    pub alt_urls: Vec<String>,
}

impl KnownServer {
    pub fn all_urls(&self) -> Vec<String> {
        let mut urls = vec![self.url.clone()];
        for alt in &self.alt_urls {
            if !urls.contains(alt) {
                urls.push(alt.clone());
            }
        }
        urls
    }
}

/// Preferências do aparelho: conexão automática, idioma e servidores
/// lembrados. Ficam fora da sessão para sobreviver ao sair da conta.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prefs {
    #[serde(default = "default_true")]
    pub auto_connect: bool,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub known_servers: Vec<KnownServer>,
    /// Perfis guardados neste aparelho, um por usuário e servidor.
    /// Trocar de perfil não pede senha de novo.
    #[serde(default)]
    pub profiles: Vec<Session>,
    /// Tema: 0 escuro, 1 claro, 2 OLED.
    #[serde(default)]
    pub theme: i32,
    /// Qualidade padrão da reprodução, índice da lista do player.
    #[serde(default)]
    pub quality: usize,
    /// Idioma padrão de áudio e legenda, código de três letras ou
    /// vazio para o padrão do servidor. Legenda "off" desliga.
    #[serde(default)]
    pub audio_lang: String,
    #[serde(default)]
    pub subtitle_lang: String,
}

fn default_true() -> bool {
    true
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            auto_connect: true,
            lang: String::new(),
            known_servers: Vec::new(),
            profiles: Vec::new(),
            theme: 0,
            quality: 0,
            audio_lang: String::new(),
            subtitle_lang: String::new(),
        }
    }
}

impl Prefs {
    /// Lembra o servidor no topo da lista, sem duplicar pelo endereço.
    pub fn remember(&mut self, name: &str, url: &str) {
        self.remember_id(name, url, "");
    }

    /// Lembra um endereço do servidor juntando com a entrada que já
    /// existe dele, pelo Id quando conhecido, pelo endereço ou pelo
    /// nome. Assim rede local e Tailscale do mesmo servidor ficam
    /// guardados juntos e a queda automática tem para onde ir.
    pub fn remember_id(&mut self, name: &str, url: &str, id: &str) {
        let url = url.trim_end_matches('/').to_string();
        if url.is_empty() {
            return;
        }
        let mut urls = vec![url.clone()];
        let mut kept_name = name.to_string();
        let mut kept_id = id.to_string();
        self.known_servers.retain(|s| {
            let same = (!id.is_empty() && s.id == id)
                || s.all_urls().contains(&url)
                || (!name.is_empty() && s.name == name);
            if same {
                for other in s.all_urls() {
                    if !urls.contains(&other) {
                        urls.push(other);
                    }
                }
                if kept_name.is_empty() {
                    kept_name = s.name.clone();
                }
                if kept_id.is_empty() {
                    kept_id = s.id.clone();
                }
            }
            !same
        });
        let alt_urls = urls.split_off(1);
        self.known_servers.insert(
            0,
            KnownServer {
                name: if kept_name.is_empty() {
                    host_of(&url)
                } else {
                    kept_name
                },
                url,
                id: kept_id,
                alt_urls,
            },
        );
        self.known_servers.truncate(8);
    }

    /// Guarda ou atualiza o perfil da sessão, sem duplicar usuário
    /// no mesmo servidor.
    pub fn remember_profile(&mut self, session: &Session) {
        self.profiles.retain(|p| {
            !(p.user_id == session.user_id
                && (p.server_id == session.server_id
                    || p.server_url.trim_end_matches('/')
                        == session.server_url.trim_end_matches('/')))
        });
        self.profiles.insert(0, session.clone());
        self.profiles.truncate(8);
    }

    pub fn forget_profile(&mut self, user_id: &str, server_id: &str) {
        self.profiles
            .retain(|p| !(p.user_id == user_id && p.server_id == server_id));
    }

    /// Endereços candidatos do mesmo servidor, o atual primeiro e os
    /// outros conhecidos depois, sem repetir. É a ordem da queda
    /// automática: Tailscale primeiro cai para a rede local e vice
    /// versa, conforme o endereço guardado na sessão.
    pub fn addresses_for(&self, current_url: &str, name: &str, id: &str) -> Vec<String> {
        let current = current_url.trim_end_matches('/').to_string();
        let mut urls = vec![current.clone()];
        for server in &self.known_servers {
            let same = (!id.is_empty() && server.id == id)
                || server.all_urls().contains(&current)
                || (!name.is_empty() && server.name == name);
            if same {
                for other in server.all_urls() {
                    if !urls.contains(&other) {
                        urls.push(other);
                    }
                }
            }
        }
        urls
    }
}

/// Nome amigável do servidor para a tela. Servidor que se anuncia
/// só pelo código hexadecimal, como o da captura dele nos Ajustes,
/// aparece pelo endereço, nunca pelo código.
pub fn friendly_server_name(name: &str, id: &str, url: &str) -> String {
    let name = name.trim();
    let looks_like_code = name.len() >= 8
        && !name.contains(char::is_whitespace)
        && name.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if name.is_empty() || name == id || looks_like_code {
        let host = host_of(url);
        if host.is_empty() {
            "Servidor".to_string()
        } else {
            host
        }
    } else {
        name.to_string()
    }
}

/// Tenta cada endereço candidato na ordem e devolve o primeiro que
/// responde, com o valor da prova. Endereço inalcançável não prende:
/// quem prova impõe o timeout curto e o próximo endereço entra.
/// Erro só quando nenhum responde, com o último erro guardado.
pub fn first_reachable<T, E>(
    candidates: &[String],
    mut probe: impl FnMut(&str) -> Result<T, E>,
) -> Result<(String, T), Option<E>> {
    let mut last_error = None;
    for candidate in candidates {
        match probe(candidate) {
            Ok(value) => return Ok((candidate.clone(), value)),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error)
}

/// Aceita o que a pessoa digita: com ou sem http, com barra no fim,
/// endereço da rede de casa com porta. Devolve a base limpa da API.
pub fn normalize_server_url(input: &str) -> Option<String> {
    let text = input.trim().trim_end_matches('/');
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let with_scheme = if text.contains("://") {
        text.to_string()
    } else {
        format!("http://{text}")
    };
    let rest = with_scheme.split("://").nth(1)?;
    if rest.is_empty() || !rest.contains(['.', ':']) && rest != "localhost" {
        return None;
    }
    Some(with_scheme)
}

/// Separa o endereço colado em hospedeiro e porta para os dois campos
/// da tela de conexão. Aceita com ou sem esquema, com ou sem porta e
/// com caminho no fim, que é descartado. Sem porta, devolve a padrão.
pub fn split_server_input(input: &str, default_port: u16) -> Option<(String, u16)> {
    let text = input.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let rest = match text.split_once("://") {
        Some((_, rest)) => rest,
        None => text,
    };
    let authority = rest.split('/').next()?.trim_end_matches('/');
    if authority.is_empty() {
        return None;
    }
    // IPv6 entre colchetes pode trazer a porta depois do fecha-colchete.
    if let Some(end) = authority.find(']') {
        let host = &authority[..=end];
        let port = match authority[end + 1..].strip_prefix(':') {
            Some(p) => p.parse().ok()?,
            None => default_port,
        };
        return Some((host.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() => {
            let port: u16 = port.parse().ok()?;
            Some((host.to_string(), port))
        }
        _ => Some((authority.to_string(), default_port)),
    }
}

/// Monta o endereço final a partir dos dois campos. Se a pessoa colar
/// o endereço completo no campo do hospedeiro, a porta colada vence o
/// campo da porta, para a colagem funcionar do jeito que ela espera.
pub fn compose_server_url(host_input: &str, port_input: &str) -> Option<String> {
    let port_field: u16 = port_input.trim().parse().unwrap_or(8097);
    let (host, port) = split_server_input(host_input, port_field)?;
    if host.is_empty() || (!host.contains('.') && host != "localhost" && !host.starts_with('[')) {
        return None;
    }
    let scheme = if host_input
        .trim()
        .to_ascii_lowercase()
        .starts_with("https://")
    {
        "https"
    } else {
        "http"
    };
    Some(format!("{scheme}://{host}:{port}"))
}

/// Hospedeiro de um endereço guardado, para mostrar na lista.
pub fn host_of(url: &str) -> String {
    split_server_input(url, 8097)
        .map(|(host, port)| format!("{host}:{port}"))
        .unwrap_or_else(|| url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_endereco_digitado() {
        assert_eq!(
            normalize_server_url("192.168.0.10:8097").as_deref(),
            Some("http://192.168.0.10:8097")
        );
        assert_eq!(
            normalize_server_url(" http://servidor.local:8096/ ").as_deref(),
            Some("http://servidor.local:8096")
        );
        assert_eq!(
            normalize_server_url("https://midia.exemplo.com").as_deref(),
            Some("https://midia.exemplo.com")
        );
        assert_eq!(normalize_server_url(""), None);
        assert_eq!(normalize_server_url("sem espaco nao"), None);
    }

    #[test]
    fn separa_endereco_colado_em_hospedeiro_e_porta() {
        assert_eq!(
            split_server_input("192.168.0.10:8097", 8097),
            Some(("192.168.0.10".into(), 8097))
        );
        assert_eq!(
            split_server_input("http://servidor.local:8096/web/index.html", 8097),
            Some(("servidor.local".into(), 8096))
        );
        assert_eq!(
            split_server_input("100.64.0.10", 8097),
            Some(("100.64.0.10".into(), 8097))
        );
        assert_eq!(split_server_input("", 8097), None);
        assert_eq!(split_server_input("com espaco", 8097), None);
    }

    #[test]
    fn monta_endereco_dos_dois_campos() {
        assert_eq!(
            compose_server_url("192.168.0.10", "8097").as_deref(),
            Some("http://192.168.0.10:8097")
        );
        // Colagem completa no campo do hospedeiro: a porta colada vence.
        assert_eq!(
            compose_server_url("http://servidor.local:8096/", "8097").as_deref(),
            Some("http://servidor.local:8096")
        );
        assert_eq!(
            compose_server_url("https://midia.exemplo.com", "443").as_deref(),
            Some("https://midia.exemplo.com:443")
        );
        assert_eq!(compose_server_url("", "8097"), None);
        assert_eq!(compose_server_url("sem-ponto", "8097"), None);
    }

    #[test]
    fn servidor_lembrado_sobe_sem_duplicar() {
        let mut prefs = Prefs::default();
        assert!(prefs.auto_connect);
        prefs.remember("Casa", "http://192.168.0.10:8097/");
        prefs.remember("", "http://100.64.0.10:8097");
        prefs.remember("Casa", "http://192.168.0.10:8097");
        assert_eq!(prefs.known_servers.len(), 2);
        assert_eq!(prefs.known_servers[0].name, "Casa");
        assert_eq!(prefs.known_servers[1].name, "100.64.0.10:8097");
    }

    #[test]
    fn dois_enderecos_do_mesmo_servidor_ficam_juntos() {
        let mut prefs = Prefs::default();
        // Visto no Tailscale pelo login, com Id.
        prefs.remember_id("Casa", "http://100.64.0.10:8097", "abc123");
        // Visto depois na rede local pela descoberta, mesmo Id.
        prefs.remember_id("Casa", "http://192.168.0.10:8097", "abc123");
        assert_eq!(prefs.known_servers.len(), 1);
        assert_eq!(prefs.known_servers[0].all_urls().len(), 2);
        // Sessão no Tailscale: ele primeiro, rede local de reserva.
        assert_eq!(
            prefs.addresses_for("http://100.64.0.10:8097", "Casa", "abc123"),
            vec![
                "http://100.64.0.10:8097".to_string(),
                "http://192.168.0.10:8097".to_string()
            ]
        );
        // Sessão na rede local: o inverso.
        assert_eq!(
            prefs.addresses_for("http://192.168.0.10:8097", "Casa", "abc123")[1],
            "http://100.64.0.10:8097"
        );
    }

    #[test]
    fn endereco_inalcancavel_cai_para_o_outro() {
        // Simulação do caminho: o primeiro endereço não responde,
        // como o Tailscale fora do ar, e o segundo responde.
        let candidates = vec![
            "http://100.64.0.10:8097".to_string(),
            "http://192.168.0.10:8097".to_string(),
        ];
        let (url, _) = first_reachable(&candidates, |url| {
            if url.contains("100.64") {
                Err("timeout")
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(url, "http://192.168.0.10:8097");
        // Nenhum responde: erro, sem prender.
        let none: Result<(String, ()), Option<&str>> =
            first_reachable(&candidates, |_| Err("timeout"));
        assert_eq!(none.unwrap_err(), Some("timeout"));
    }

    #[test]
    fn preferencias_antigas_sem_campos_novos_carregam() {
        let prefs: Prefs = serde_json::from_str("{}").unwrap();
        assert!(prefs.auto_connect);
        assert!(prefs.known_servers.is_empty());
    }

    #[test]
    fn nome_amigavel_nunca_e_codigo() {
        assert_eq!(
            friendly_server_name("d2ce09bacb09", "d2ce09bacb09", "http://192.168.0.10:8097"),
            "192.168.0.10:8097"
        );
        assert_eq!(
            friendly_server_name("Casa", "abc", "http://192.168.0.10:8097"),
            "Casa"
        );
        assert_eq!(
            friendly_server_name("", "", "http://100.64.0.10:8097"),
            "100.64.0.10:8097"
        );
    }

    #[test]
    fn perfis_guardam_e_trocam_sem_duplicar() {
        let mut prefs = Prefs::default();
        let mut a = Session {
            server_url: "http://h:8097".into(),
            server_id: "s1".into(),
            user_id: "u1".into(),
            user_name: "Ana".into(),
            token: "t1".into(),
            ..Default::default()
        };
        prefs.remember_profile(&a);
        a.token = "t2".into();
        prefs.remember_profile(&a);
        assert_eq!(prefs.profiles.len(), 1);
        assert_eq!(prefs.profiles[0].token, "t2");
        prefs.forget_profile("u1", "s1");
        assert!(prefs.profiles.is_empty());
    }
}
