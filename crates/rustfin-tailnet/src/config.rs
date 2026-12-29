use crate::error::{Error, Result};
use std::fmt;
use std::path::PathBuf;

/// Plataforma que hospeda o nó embutido. A TV fica de fora de propósito:
/// o nó existe só no Android e no PC, como no desenho aprovado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Android,
    Pc,
}

impl Platform {
    /// Nome do nó na tailnet. Fixo por plataforma para o usuário reconhecer
    /// o aparelho na lista do Tailscale e para a ACL poder mirar nele.
    pub fn hostname(self) -> &'static str {
        match self {
            Platform::Android => "rustfin-android",
            Platform::Pc => "rustfin-pc",
        }
    }

    pub fn current() -> Self {
        if cfg!(target_os = "android") {
            Platform::Android
        } else {
            Platform::Pc
        }
    }
}

/// Configuração do nó embutido.
///
/// Desligado por padrão: quem não liga a opção nos Ajustes continua no
/// caminho direto de sempre, sem processo novo e sem mudança de rota.
#[derive(Clone)]
pub struct Config {
    pub enabled: bool,
    pub platform: Platform,
    pub hostname: String,
    /// Pasta persistente do estado do tsnet. Guarda a identidade do nó,
    /// então precisa sobreviver a reinício do app e ficar em área privada
    /// do app: no Android, `filesDir/tailnet`; no PC, a pasta de dados do
    /// RustFin seguida de `tailnet`. Apagar a pasta desloga o nó.
    pub state_dir: PathBuf,
    /// Caminho do executável sidecar no PC. No Android a biblioteca Go vai
    /// dentro do processo e este campo fica vazio.
    pub sidecar_path: Option<PathBuf>,
    /// Chave de autenticação opcional. Sem ela, o login é interativo pela
    /// URL que o status entrega. Nunca vai para log nem para a linha de
    /// comando do sidecar, só por variável de ambiente do processo filho.
    pub auth_key: Option<String>,
    /// URL do servidor de coordenação, para quem usa Headscale. Vazio usa
    /// o padrão do Tailscale.
    pub control_url: Option<String>,
    pub verbose: bool,
}

impl Config {
    /// `base_dir` é a pasta de dados privada do app na plataforma.
    pub fn new(platform: Platform, base_dir: impl Into<PathBuf>) -> Self {
        let base_dir = base_dir.into();
        Self {
            enabled: false,
            platform,
            hostname: platform.hostname().to_string(),
            state_dir: base_dir.join("tailnet"),
            sidecar_path: None,
            auth_key: None,
            control_url: None,
            verbose: false,
        }
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_sidecar_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.sidecar_path = Some(path.into());
        self
    }

    pub fn with_auth_key(mut self, auth_key: Option<String>) -> Self {
        self.auth_key = auth_key.filter(|k| !k.trim().is_empty());
        self
    }

    pub fn with_control_url(mut self, control_url: Option<String>) -> Self {
        self.control_url = control_url.filter(|u| !u.trim().is_empty());
        self
    }

    pub fn validate(&self) -> Result<()> {
        validate_hostname(&self.hostname)?;
        if self.state_dir.as_os_str().is_empty() {
            return Err(Error::InvalidConfig("pasta de estado vazia".to_string()));
        }
        if let Some(url) = &self.control_url {
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return Err(Error::InvalidConfig(
                    "URL de coordenação precisa começar com http ou https".to_string(),
                ));
            }
        }
        Ok(())
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("enabled", &self.enabled)
            .field("platform", &self.platform)
            .field("hostname", &self.hostname)
            .field("state_dir", &self.state_dir)
            .field("sidecar_path", &self.sidecar_path)
            .field("auth_key", &self.auth_key.as_ref().map(|_| "<oculta>"))
            .field("control_url", &self.control_url)
            .field("verbose", &self.verbose)
            .finish()
    }
}

/// Rótulo DNS simples: letras, números e hífen, sem começar nem terminar
/// com hífen, até 63 caracteres.
pub fn validate_hostname(hostname: &str) -> Result<()> {
    let ok = !hostname.is_empty()
        && hostname.len() <= 63
        && !hostname.starts_with('-')
        && !hostname.ends_with('-')
        && hostname
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidConfig(format!(
            "nome de nó inválido: {hostname}"
        )))
    }
}
