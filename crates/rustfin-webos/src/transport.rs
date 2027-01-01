//! Transporte HTTP real para o servidor Jellyfin e Ferrofin,
//! implementando o trait do núcleo. É o mesmo ureq com rustls de
//! Android e PC, já presente no lockfile do workspace, então http e
//! https funcionam sem framework pesado e sem depender das
//! bibliotecas de rede da TV.

use rustfin_core::{Error, Response, Transport};
use std::time::Duration;

#[derive(Clone)]
pub struct HttpTransport {
    agent: ureq::Agent,
}

impl HttpTransport {
    pub fn new() -> Self {
        Self::with_timeout(15)
    }

    /// Timeout curto por pedido, igual às outras plataformas:
    /// conectar em 3 segundos e o pedido inteiro no limite dado.
    /// Endereço inalcançável falha rápido em vez de prender a tela.
    pub fn with_timeout(global_secs: u64) -> Self {
        // Agente compartilhado por timeout: capas da TV reaproveitam
        // pool e keepalive em vez de conexão nova por imagem.
        static AGENTS: std::sync::Mutex<Vec<(u64, ureq::Agent)>> =
            std::sync::Mutex::new(Vec::new());
        if let Ok(cache) = AGENTS.lock() {
            if let Some((_, agent)) = cache.iter().find(|(secs, _)| *secs == global_secs) {
                return Self {
                    agent: agent.clone(),
                };
            }
        }
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(3)))
            .timeout_resolve(Some(Duration::from_secs(3)))
            .timeout_global(Some(Duration::from_secs(global_secs)))
            .http_status_as_error(false)
            .build();
        let agent: ureq::Agent = config.into();
        if let Ok(mut cache) = AGENTS.lock() {
            cache.push((global_secs, agent.clone()));
        }
        Self { agent }
    }

    /// Bytes crus com cabeçalhos, para as capas. Devolve também o
    /// tipo de conteúdo que o servidor declarou.
    pub fn bytes(&self, url: &str, headers: &[(&str, &str)]) -> Option<(Vec<u8>, String)> {
        let mut builder = self.agent.get(url);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let mut resp = builder.call().ok()?;
        if resp.status().as_u16() >= 300 {
            return None;
        }
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_string();
        let body = resp.body_mut().read_to_vec().ok()?;
        Some((body, content_type))
    }

    /// Texto com cabeçalhos, para a checagem de atualização.
    pub fn text(&self, url: &str, headers: &[(&str, &str)]) -> Option<String> {
        let (bytes, _) = self.bytes(url, headers)?;
        String::from_utf8(bytes).ok()
    }
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for HttpTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> rustfin_core::Result<Response> {
        macro_rules! send_with {
            (body $builder:expr) => {{
                let mut builder = $builder;
                for (name, value) in headers {
                    builder = builder.header(*name, *value);
                }
                match body {
                    Some(text) => builder.send(text),
                    None => builder.send(""),
                }
            }};
            (plain $builder:expr) => {{
                let mut builder = $builder;
                for (name, value) in headers {
                    builder = builder.header(*name, *value);
                }
                builder.call()
            }};
        }
        let result = match method {
            "POST" => send_with!(body self.agent.post(url)),
            "DELETE" => send_with!(plain self.agent.delete(url)),
            "PUT" => send_with!(body self.agent.put(url)),
            _ => send_with!(plain self.agent.get(url)),
        };
        let mut resp = result.map_err(|e| Error::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| Error::Network(e.to_string()))?;
        Ok(Response { status, body })
    }
}
