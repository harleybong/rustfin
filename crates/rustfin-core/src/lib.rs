//! Núcleo compartilhado do RustFin.
//!
//! API do servidor Jellyfin e Ferrofin, modelos, navegação e idiomas.
//! Nenhuma tela mora aqui e nenhum dado pessoal entra no código: endereço,
//! usuário e token chegam em tempo de execução, de quem usa.

pub mod client;
pub mod discovery;
pub mod downloads;
pub mod i18n;
pub mod model;
pub mod nav;
pub mod session;

pub use client::{Client, Error, Response, Result, Transport};
pub use discovery::{discover, DiscoveredServer};
pub use downloads::{fmt_bytes, range_header, total_from_headers, DownloadEntry, DownloadStatus};
pub use i18n::{tr, tr_count, Lang};
pub use model::{
    AuthResult, Item, ItemsResult, MediaSource, MediaStream, Person, PlaybackInfo, QuickConnect,
    ServerInfo, User,
};
pub use nav::{NavStack, Screen};
pub use session::{
    compose_server_url, first_reachable, friendly_server_name, host_of, normalize_server_url,
    split_server_input, KnownServer, Prefs, Session,
};
