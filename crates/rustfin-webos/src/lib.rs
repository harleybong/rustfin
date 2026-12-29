//! Serviço local do RustFin para LG webOS.
//!
//! O binário serve a interface embutida e uma API JSON em
//! 127.0.0.1 para a interface da TV, falando com o servidor
//! Jellyfin ou Ferrofin pelo núcleo compartilhado. Meta de
//! plataforma: webOS 4.x até 26, com 3.x como bônus quando o
//! aparelho aguentar; 1.x e 2.x ficam fora.
//!
//! Downloads offline ficam fora na TV: o armazenamento e o ciclo
//! de vida do webOS não garantem arquivo grande guardado entre
//! sessões. O motivo também vai na resposta de /api/downloads.

pub mod api;
pub mod cache;
pub mod extras;
pub mod server;
pub mod store;
pub mod transport;
pub mod update;

/// Porta local padrão do serviço na TV.
pub const DEFAULT_PORT: u16 = 18097;
