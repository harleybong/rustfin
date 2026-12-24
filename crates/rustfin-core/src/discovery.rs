//! Descoberta de servidores na rede local, pelo protocolo oficial do
//! Jellyfin conferido na documentação de rede do projeto: broadcast
//! UDP na porta 7359 com a mensagem "Who is JellyfinServer?" e
//! resposta JSON com Address, Id e Name. Fora da rede local, como no
//! Tailscale, a descoberta não enxerga nada e quem resolve é a lista
//! de servidores lembrados.

use serde::Deserialize;
use std::collections::HashSet;
use std::net::UdpSocket;
use std::time::Duration;

pub const DISCOVERY_PORT: u16 = 7359;
pub const DISCOVERY_MESSAGE: &[u8] = b"Who is JellyfinServer?";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredServer {
    pub id: String,
    pub name: String,
    pub address: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiscoveryReply {
    #[serde(default)]
    address: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

/// Lê uma resposta da descoberta. Resposta ilegível ou sem endereço
/// volta vazia, nunca derruba a busca.
pub fn parse_reply(bytes: &[u8]) -> Option<DiscoveredServer> {
    let reply: DiscoveryReply = serde_json::from_slice(bytes).ok()?;
    let address = reply.address.trim().trim_end_matches('/').to_string();
    if address.is_empty() {
        return None;
    }
    Some(DiscoveredServer {
        id: reply.id,
        name: if reply.name.is_empty() {
            crate::session::host_of(&address)
        } else {
            reply.name
        },
        address,
    })
}

/// Junta as respostas sem duplicar: o mesmo servidor com duas
/// interfaces responde duas vezes, e a deduplicação é pelo Id, não
/// pelo endereço, como fazem os clientes oficiais.
pub fn dedupe(servers: Vec<DiscoveredServer>) -> Vec<DiscoveredServer> {
    let mut seen_ids = HashSet::new();
    let mut seen_addresses = HashSet::new();
    let mut out = Vec::new();
    for server in servers {
        let fresh = if server.id.is_empty() {
            seen_addresses.insert(server.address.clone())
        } else {
            seen_ids.insert(server.id.clone())
        };
        if fresh {
            out.push(server);
        }
    }
    out
}

/// Procura servidores na rede local por alguns segundos. Bloqueia a
/// thread chamadora; a interface chama fora da thread da tela.
pub fn discover(timeout: Duration) -> Vec<DiscoveredServer> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(400)));
    if socket
        .send_to(DISCOVERY_MESSAGE, ("255.255.255.255", DISCOVERY_PORT))
        .is_err()
    {
        return Vec::new();
    }
    let deadline = std::time::Instant::now() + timeout;
    let mut found = Vec::new();
    let mut buffer = [0u8; 2048];
    while std::time::Instant::now() < deadline {
        match socket.recv_from(&mut buffer) {
            Ok((len, _)) => {
                if let Some(server) = parse_reply(&buffer[..len]) {
                    found.push(server);
                }
            }
            Err(_) => continue,
        }
    }
    dedupe(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_resposta_da_descoberta() {
        let server = parse_reply(
            br#"{"Address":"http://192.168.0.10:8097","Id":"abc123","Name":"Casa","EndpointAddress":null}"#,
        )
        .unwrap();
        assert_eq!(server.name, "Casa");
        assert_eq!(server.address, "http://192.168.0.10:8097");
        assert_eq!(server.id, "abc123");
    }

    #[test]
    fn resposta_ilegivel_nao_derruba() {
        assert!(parse_reply(b"oi").is_none());
        assert!(parse_reply(br#"{"Id":"x"}"#).is_none());
    }

    #[test]
    fn deduplica_pelo_id_do_servidor() {
        let a = DiscoveredServer {
            id: "mesmo".into(),
            name: "Casa".into(),
            address: "http://192.168.0.10:8097".into(),
        };
        let b = DiscoveredServer {
            id: "mesmo".into(),
            name: "Casa".into(),
            address: "http://10.0.0.10:8097".into(),
        };
        let c = DiscoveredServer {
            id: "outro".into(),
            name: "Vizinho".into(),
            address: "http://192.168.0.20:8096".into(),
        };
        let out = dedupe(vec![a, b, c]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].address, "http://192.168.0.10:8097");
    }
}
