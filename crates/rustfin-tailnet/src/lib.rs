//! Tailscale embutido opcional do RustFin, para Android e PC.
//!
//! O desenho segue o estilo do Nightjar: o nó Tailscale vive dentro do
//! próprio app, com nome próprio na tailnet, sem depender do aplicativo
//! do Tailscale instalado no aparelho e sem mudar a rede do sistema. A TV
//! fica de fora.
//!
//! O motor é o `tsnet` oficial, em Go, na pasta `go` desta crate. No PC
//! ele roda como sidecar filho gerenciado por [`TailnetManager`]. No
//! Android ele entra como biblioteca compartilhada dentro do processo.
//! Nos dois casos o lado Go expõe um SOCKS5 só em loopback e emite o
//! mesmo status JSON, lido por [`Status::parse_json`].
//!
//! A opção nasce desligada. Com ela desligada, pedindo login ou em erro,
//! [`route_for`] devolve [`Route::Direct`] e o tráfego do servidor segue
//! pelo caminho de sempre. Só com o nó rodando a rota vira
//! [`Route::Tailnet`], com a URL do proxy para o transporte HTTP e para
//! o player usarem.

mod config;
mod error;
mod manager;
mod status;

pub use config::{validate_hostname, Config, Platform};
pub use error::{Error, Result};
pub use manager::{TailnetManager, AUTH_KEY_ENV};
pub use status::{login_code_from_url, route_for, Peer, Route, State, Status};
