//! Núcleo compartilhado do RustFin.
//!
//! API do servidor Jellyfin e Ferrofin, modelos, navegação e idiomas.
//! Nenhuma tela mora aqui e nenhum dado pessoal entra no código: endereço,
//! usuário e token chegam em tempo de execução, de quem usa.

pub mod client;
pub mod discovery;
pub mod downloads;
pub mod extras;
pub mod i18n;
pub mod library;
pub mod model;
pub mod nav;
pub mod seek;
pub mod session;

pub use client::{Client, Error, Response, Result, Transport};
pub use discovery::{discover, DiscoveredServer};
pub use downloads::{fmt_bytes, range_header, total_from_headers, DownloadEntry, DownloadStatus};
pub use extras::{
    active_segment, shuffle_items, ItemKind, MediaSegment, MediaSegmentType, MediaSegmentsResult,
    PlayQueue, PlayerState, PlaystateCommand, QueueItem, RemotePlayCommand, RemoteSession,
    RemoteSubtitle, RepeatMode, SyncPlayGroup, TrickplayInfo, TrickplayThumbnail,
};
pub use i18n::{tr, tr_count, Lang};
pub use library::{
    cache_evictions, diagnostic_lines, library_view, next_episode, similar_items, LibraryFilter,
    LibrarySort, COVER_CACHE_CAP_BYTES,
};
pub use model::{
    AuthResult, Item, ItemsResult, MediaSource, MediaStream, NameIdPair, Person, PlaybackInfo,
    QuickConnect, ServerInfo, TrickplayMap, User,
};
pub use nav::{NavStack, Screen};
pub use seek::{
    burn_in_ready, seek_bar_fractions, seek_preview_target, seek_step_seconds, PlayerDir,
    PlayerFocus,
};
pub use session::{
    compose_server_url, filter_candidates, first_reachable, friendly_server_name, host_of,
    image_cache_key, is_lan_url, is_tailnet_url, normalize_server_url, proxy_first, route_order,
    should_fallback_route, split_server_input, KnownServer, Prefs, Session,
};
