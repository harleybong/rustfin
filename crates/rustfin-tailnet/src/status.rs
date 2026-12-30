use crate::error::{Error, Result};
use serde::Deserialize;
use std::fmt;
use std::net::SocketAddr;

/// Estado do nó, do jeito que a tela precisa enxergar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Opção desligada nos Ajustes. Nenhum processo roda.
    Disabled,
    Starting,
    /// Esperando o usuário abrir a URL de login ou aprovar o aparelho.
    NeedsLogin,
    Running,
    Stopped,
    Error,
    #[serde(other)]
    Unknown,
}

/// Status JSON emitido pelo lado Go, uma linha por mudança, tanto no
/// sidecar do PC quanto na biblioteca do Android. Campos novos do lado Go
/// são ignorados aqui, então o protocolo pode crescer sem quebrar o app.
#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct Status {
    pub protocol: u32,
    pub state: State,
    pub enabled: bool,
    pub hostname: String,
    /// Estado bruto do backend do Tailscale, para diagnóstico.
    pub backend_state: Option<String>,
    /// URL do login interativo, quando `state` é `NeedsLogin`.
    pub auth_url: Option<String>,
    /// Código final da URL de login, para mostrar na tela junto da URL.
    pub login_code: Option<String>,
    /// Endereço do SOCKS5 local. Sempre loopback, conferido no parse.
    pub socks5_addr: Option<String>,
    pub socks5_user: Option<String>,
    /// Senha do SOCKS5, gerada a cada subida do nó. Só existe em memória e
    /// no cano entre o sidecar e o app. Nunca persistir nem logar.
    pub socks5_password: Option<String>,
    pub tailscale_ips: Vec<String>,
    pub self_dns_name: Option<String>,
    pub tailnet_name: Option<String>,
    pub magic_dns_suffix: Option<String>,
    pub health: Vec<String>,
    #[serde(default)]
    pub route_all: bool,
    #[serde(default)]
    pub peers: Vec<Peer>,
    pub version: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Peer {
    pub dns_name: Option<String>,
    pub host_name: Option<String>,
    pub tailscale_ips: Vec<String>,
    pub allowed_ips: Vec<String>,
    pub primary_routes: Vec<String>,
    pub online: bool,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            protocol: 1,
            state: State::Unknown,
            enabled: false,
            hostname: String::new(),
            backend_state: None,
            auth_url: None,
            login_code: None,
            socks5_addr: None,
            socks5_user: None,
            socks5_password: None,
            tailscale_ips: Vec::new(),
            self_dns_name: None,
            tailnet_name: None,
            magic_dns_suffix: None,
            health: Vec::new(),
            route_all: false,
            peers: Vec::new(),
            version: None,
            error: None,
        }
    }
}

impl Status {
    pub fn disabled(hostname: &str) -> Self {
        Self {
            state: State::Disabled,
            enabled: false,
            hostname: hostname.to_string(),
            ..Self::default()
        }
    }

    pub fn starting(hostname: &str) -> Self {
        Self {
            state: State::Starting,
            enabled: true,
            hostname: hostname.to_string(),
            ..Self::default()
        }
    }

    pub fn stopped(hostname: &str) -> Self {
        Self {
            state: State::Stopped,
            enabled: true,
            hostname: hostname.to_string(),
            ..Self::default()
        }
    }

    pub fn error(hostname: &str, message: impl Into<String>) -> Self {
        Self {
            state: State::Error,
            enabled: true,
            hostname: hostname.to_string(),
            error: Some(message.into()),
            ..Self::default()
        }
    }

    /// Lê uma linha de status JSON do lado Go e confere o que importa
    /// para segurança antes de qualquer uso.
    pub fn parse_json(line: &str) -> Result<Self> {
        let mut status: Status =
            serde_json::from_str(line.trim()).map_err(|e| Error::InvalidStatus(e.to_string()))?;
        status.normalize()?;
        Ok(status)
    }

    fn normalize(&mut self) -> Result<()> {
        if let Some(addr) = &self.socks5_addr {
            let parsed: SocketAddr = addr
                .parse()
                .map_err(|_| Error::InvalidStatus(format!("endereço SOCKS5 ilegível: {addr}")))?;
            if !parsed.ip().is_loopback() {
                return Err(Error::InvalidStatus(format!(
                    "SOCKS5 fora do loopback recusado: {addr}"
                )));
            }
        }
        if let Some(url) = &self.auth_url {
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return Err(Error::InvalidStatus(
                    "URL de login sem http ou https recusada".to_string(),
                ));
            }
            if self.login_code.is_none() {
                self.login_code = login_code_from_url(url);
            }
        }
        if let Some(name) = &self.self_dns_name {
            self.self_dns_name = Some(name.trim_end_matches('.').to_string());
        }
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.state == State::Running
    }

    pub fn needs_login(&self) -> bool {
        self.state == State::NeedsLogin
    }

    /// URL do proxy para o transporte HTTP e para o player.
    ///
    /// Usa `socks5h` de propósito: o nome do servidor, como o nome
    /// MagicDNS, resolve dentro da tailnet e não no DNS local.
    pub fn socks5_url(&self) -> Option<String> {
        let addr = self.socks5_addr.as_deref()?;
        let user = self.socks5_user.as_deref().unwrap_or("tsnet");
        let password = self.socks5_password.as_deref()?;
        Some(format!(
            "socks5h://{}:{}@{}",
            percent_encode(user),
            percent_encode(password),
            addr
        ))
    }
}

impl fmt::Debug for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Status")
            .field("protocol", &self.protocol)
            .field("state", &self.state)
            .field("enabled", &self.enabled)
            .field("hostname", &self.hostname)
            .field("backend_state", &self.backend_state)
            .field("auth_url", &self.auth_url.as_ref().map(|_| "<oculta>"))
            .field("login_code", &self.login_code.as_ref().map(|_| "<oculto>"))
            .field("socks5_addr", &self.socks5_addr)
            .field("socks5_user", &self.socks5_user)
            .field(
                "socks5_password",
                &self.socks5_password.as_ref().map(|_| "<oculta>"),
            )
            .field("tailscale_ips", &self.tailscale_ips)
            .field("self_dns_name", &self.self_dns_name)
            .field("tailnet_name", &self.tailnet_name)
            .field("magic_dns_suffix", &self.magic_dns_suffix)
            .field("health", &self.health)
            .field("version", &self.version)
            .field("error", &self.error)
            .finish()
    }
}

/// Rota do tráfego do servidor decidida a partir do status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Caminho de sempre, sem proxy. É o padrão com a opção desligada e
    /// também o retorno seguro enquanto o nó não está rodando: login
    /// pendente, erro ou sidecar ausente nunca quebram o acesso direto.
    Direct,
    /// Tráfego do servidor pelo SOCKS5 local do nó embutido.
    Tailnet { proxy_url: String },
}

pub fn route_for(enabled: bool, status: Option<&Status>) -> Route {
    if !enabled {
        return Route::Direct;
    }
    match status {
        Some(status) if status.is_running() => match status.socks5_url() {
            Some(proxy_url) => Route::Tailnet { proxy_url },
            None => Route::Direct,
        },
        _ => Route::Direct,
    }
}

/// O código que a tela mostra é o trecho final da URL de login, depois da
/// última barra, sem consulta nem fragmento.
pub fn login_code_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let code = path.trim_end_matches('/').rsplit('/').next()?;
    if code.is_empty() || code.contains('.') && code.len() < 6 {
        None
    } else {
        Some(code.to_string())
    }
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
