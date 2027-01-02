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
    /// Próximo episódio automático ao fim do episódio atual.
    #[serde(default = "default_true")]
    pub autoplay_next: bool,
    /// Ordem e filtro da biblioteca, discriminantes de
    /// LibrarySort e LibraryFilter do núcleo.
    #[serde(default)]
    pub library_sort: u8,
    #[serde(default)]
    pub library_filter: u8,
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
            autoplay_next: true,
            library_sort: 0,
            library_filter: 0,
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

    /// Ajustes exportáveis em JSON, sem segredo nenhum: fora perfis,
    /// tokens, usuários e endereços de servidor. Só o que a pessoa
    /// escolheu na tela de ajustes, para guardar ou levar a outra
    /// tela do RustFin.
    pub fn export_json(&self) -> String {
        let value = serde_json::json!({
            "app": "RustFin",
            "export_version": 1,
            "auto_connect": self.auto_connect,
            "autoplay_next": self.autoplay_next,
            "lang": self.lang,
            "theme": self.theme,
            "quality": self.quality,
            "audio_lang": self.audio_lang,
            "subtitle_lang": self.subtitle_lang,
            "library_sort": self.library_sort,
            "library_filter": self.library_filter,
        });
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
    }

    /// Endereços candidatos do mesmo servidor, sem repetir, com a
    /// rede local sempre primeiro. Em casa o endereço local responde
    /// direto e rápido mesmo com a tailnet ligada; fora de casa ele
    /// falha no timeout curto e o próximo candidato entra. Guardar
    /// a sessão num endereço da tailnet não pode prender a abertura
    /// nele quando o servidor está na mesma rede.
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
        // Partição estável: rede local primeiro, o resto na ordem
        // em que já estava. Candidato inválido ou repetido sai aqui,
        // para a prova não gastar timeout com endereço morto.
        let (lan, rest): (Vec<String>, Vec<String>) = filter_candidates(urls)
            .into_iter()
            .partition(|url| is_lan_url(url));
        lan.into_iter().chain(rest).collect()
    }
}

/// Hospedeiro sem porta nem colchetes, em minúsculas.
fn url_host(url: &str) -> Option<String> {
    let (host, _) = split_server_input(url, 8097)?;
    Some(
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase(),
    )
}

fn ipv4_octets(host: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut octets = [0u8; 4];
    for (slot, part) in octets.iter_mut().zip(parts) {
        *slot = part.parse().ok()?;
    }
    Some(octets)
}

/// Endereço da rede de casa: faixas privadas, loopback, link local,
/// localhost e nome mDNS. Esse endereço tenta direto primeiro
/// sempre, mesmo com a tailnet rodando. Mandar a rede local pelo
/// SOCKS5 do nó era o loop do Conectando no Wi-Fi de casa: o nó não
/// alcança o IP local como a rede alcança, a prova queimava o
/// timeout inteiro e só então, se fosse erro de rede, caía direto.
pub fn is_lan_url(url: &str) -> bool {
    let Some(host) = url_host(url) else {
        return false;
    };
    if host == "localhost" || host.ends_with(".local") || host == "::1" {
        return true;
    }
    if host.starts_with("fe80:")
        || (host.starts_with("fc") || host.starts_with("fd"))
            && host.contains(':')
            && !host.starts_with("fd7a:115c:a1e0")
    {
        return true;
    }
    match ipv4_octets(&host) {
        Some([10, ..]) => true,
        Some([172, second, ..]) => (16..=31).contains(&second),
        Some([192, 168, ..]) => true,
        Some([127, ..]) => true,
        Some([169, 254, ..]) => true,
        _ => false,
    }
}

/// Endereço que só existe dentro da tailnet: faixa CGNAT do
/// Tailscale, IPv6 dele e nome MagicDNS. Só esse tenta o SOCKS5
/// primeiro; todo o resto, rede local e endereço público, tenta
/// direto primeiro e a tailnet fica de reserva.
pub fn is_tailnet_url(url: &str) -> bool {
    let Some(host) = url_host(url) else {
        return false;
    };
    if host.ends_with(".ts.net") || host.starts_with("fd7a:115c:a1e0") {
        return true;
    }
    match ipv4_octets(&host) {
        Some([100, second, ..]) => (64..=127).contains(&second),
        _ => false,
    }
}

/// Se a primeira tentativa desse endereço vai pelo SOCKS5 da
/// tailnet. Falso é direto primeiro, tailnet só de reserva.
pub fn proxy_first(url: &str) -> bool {
    is_tailnet_url(url)
}

/// Ordem das rotas para um pedido: verdade é SOCKS5, falso é direto.
/// Rota já provada neste servidor vem primeiro, mesmo para endereço
/// de rede local alcançado pela tailnet fora de casa. Sem prova, vale
/// a regra do endereço. A outra rota continua de reserva.
pub fn route_order(url: &str, proven_via_proxy: Option<bool>) -> [bool; 2] {
    let first = proven_via_proxy.unwrap_or_else(|| proxy_first(url));
    [first, !first]
}

/// Chave de cache de imagem sem esquema nem autoridade. A mesma capa
/// pedida pelo endereço de casa, pelo IP da tailnet ou pelo nome
/// MagicDNS reaproveita o arquivo já baixado.
pub fn image_cache_key(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    match rest.find('/') {
        Some(index) => rest[index..].to_string(),
        None => format!("/{rest}"),
    }
}

/// Limpa candidatos antes da prova: barra final fora, repetido fora,
/// endereço sem hospedeiro válido fora e IPv6 sem colchetes fora.
/// A ordem de quem chamou fica preservada.
pub fn filter_candidates(urls: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in urls {
        let url = raw.trim().trim_end_matches('/').to_string();
        let Some((host, port)) = split_server_input(&url, 8097) else {
            continue;
        };
        if host.is_empty() || port == 0 {
            continue;
        }
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if bare.contains(':') && !host.starts_with('[') {
            continue;
        }
        if !out.iter().any(|seen| seen.eq_ignore_ascii_case(&url)) {
            out.push(url);
        }
    }
    out.truncate(8);
    out
}

/// Se uma tentativa que falhou merece a outra rota. Leitura repete
/// na outra rota tanto em erro de rede, status vazio aqui, quanto
/// em resposta de erro HTTP, porque proxy quebrado pode responder
/// status em vez de falhar a conexão e isso não pode encerrar a
/// prova sem tentar o caminho direto. Escrita não repete, para não
/// duplicar ação no servidor.
pub fn should_fallback_route(method: &str, status: Option<u16>) -> bool {
    method == "GET" && status.map(|code| code >= 400).unwrap_or(true)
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
        // Rede local primeiro sempre, mesmo com a sessão guardada
        // no endereço da tailnet: em casa ela responde direto.
        assert_eq!(
            prefs.addresses_for("http://100.64.0.10:8097", "Casa", "abc123"),
            vec![
                "http://192.168.0.10:8097".to_string(),
                "http://100.64.0.10:8097".to_string()
            ]
        );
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
    fn rede_local_direto_primeiro_tailnet_so_reserva() {
        for url in [
            "http://192.168.31.27:8097",
            "http://10.0.0.5:8097",
            "http://172.16.0.5:8097",
            "http://172.31.255.1:8097",
            "http://127.0.0.1:8097",
            "http://servidor.local:8097",
            "http://localhost:8097",
        ] {
            assert!(is_lan_url(url), "{url}");
            assert!(!proxy_first(url), "{url}");
        }
        for url in [
            "http://100.64.0.10:8097",
            "http://100.127.0.10:8097",
            "http://casa.exemplo.ts.net:8097",
        ] {
            assert!(is_tailnet_url(url), "{url}");
            assert!(proxy_first(url), "{url}");
            assert!(!is_lan_url(url), "{url}");
        }
        // Público e 172 fora da faixa privada: direto primeiro.
        assert!(!proxy_first("https://midia.exemplo.com"));
        assert!(!is_lan_url("http://172.32.0.5:8097"));
        assert!(!is_tailnet_url("http://100.128.0.5:8097"));
    }

    #[test]
    fn reserva_entra_em_erro_de_rede_e_em_status_http() {
        assert!(should_fallback_route("GET", None));
        assert!(should_fallback_route("GET", Some(403)));
        assert!(should_fallback_route("GET", Some(502)));
        assert!(!should_fallback_route("GET", Some(200)));
        assert!(!should_fallback_route("POST", None));
        assert!(!should_fallback_route("POST", Some(502)));
    }

    #[test]
    fn rota_provada_vem_primeiro_e_cache_ignora_endereco() {
        assert_eq!(
            route_order("http://192.168.0.10:8097", Some(true)),
            [true, false]
        );
        assert_eq!(
            route_order("http://100.64.0.10:8097", Some(false)),
            [false, true]
        );
        assert_eq!(route_order("http://192.168.0.10:8097", None), [false, true]);
        assert_eq!(
            image_cache_key("http://192.168.0.10:8097/Items/a/Images/Primary?maxWidth=300&tag=t"),
            image_cache_key("http://100.64.0.10:8097/Items/a/Images/Primary?maxWidth=300&tag=t")
        );
    }

    #[test]
    fn candidatos_filtram_repetido_e_ipv6_sem_colchetes() {
        assert_eq!(
            filter_candidates(vec![
                "http://192.168.0.10:8097/".into(),
                "http://192.168.0.10:8097".into(),
                "http://fd7a:115c:a1e0::1:8097".into(),
                "http://[fd7a:115c:a1e0::1]:8097".into(),
                "".into(),
            ]),
            vec![
                "http://192.168.0.10:8097".to_string(),
                "http://[fd7a:115c:a1e0::1]:8097".to_string()
            ]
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
