#![cfg_attr(windows, windows_subsystem = "windows")]

//! RustFin para PC em GPUI, espelhado com o Android 1.0.0: mesma cara
//! da prévia aprovada, barra superior escura com logo, abas Início e
//! Favoritos, busca e avatar, combinada com o menu lateral padrão de
//! PC dele. Player libmpv carregado em runtime, downloads offline,
//! perfis, três idiomas e temas claro, escuro e OLED.
//!
//! Modo demonstração sem servidor: RUSTFIN_DEMO=1, com saída visível
//! na barra superior. RUSTFIN_LANG, RUSTFIN_THEME e RUSTFIN_PAGE
//! ajudam a auditoria visual junto do demo.

mod backend;
mod icon;
mod mpv;
mod platform;
mod theme;

use backend::{demo, HttpTransport, QUALITIES, QUALITY_ORDER, SPEEDS};
use gpui::{
    div, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, size,
    Animation, AnimationExt, App, Application, Bounds, Context, FocusHandle, FontWeight,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    RenderImage, ScrollHandle, SharedString, StyledImage, TitlebarOptions, Window, WindowBounds,
    WindowOptions,
};
use rustfin_core::{
    active_segment, compose_server_url, diagnostic_lines, discover, fmt_bytes,
    friendly_server_name, host_of, library_view, next_episode, seek_bar_fractions,
    seek_preview_target, seek_step_seconds, similar_items, split_server_input, tr, tr_count,
    Client, DownloadEntry, DownloadStatus, Item, Lang, LibraryFilter, LibrarySort, MediaSegment,
    Person, PlayQueue, PlayerDir, PlayerFocus, PlaystateCommand, Prefs, RemotePlayCommand,
    RemoteSession, RemoteSubtitle, RepeatMode, Session, SyncPlayGroup, TrickplayInfo,
};
use rustfin_tailnet::{
    route_for, Config as TailnetConfig, Platform as TailnetPlatform, Route as TailnetRoute,
    State as TailnetState, Status as TailnetStatus, TailnetManager,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{palette, Palette, Theme};

const SIDEBAR_W: f32 = 208.0;
const TOPBAR_H: f32 = 56.0;
static MINIMIZE_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Vigia adaptativa: 120 ms com player tocando ou janela visível
/// em uso, cerca de 1 s escondida na bandeja ou minimizada. Antes
/// era 120 ms sempre, 500 acordadas por minuto mesmo escondida;
/// escondida agora são 60 por minuto, e o pedido de mostrar da
/// segunda abertura e a vigia de ressurreição continuam no tick,
/// só chegam no máximo 1 s depois.
const TICK_FAST_MS: u64 = 120;
const TICK_SLOW_MS: u64 = 1000;

fn tick_interval_ms(player_playing: bool, window_active: bool) -> u64 {
    if player_playing || window_active {
        TICK_FAST_MS
    } else {
        TICK_SLOW_MS
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Connect,
    Home,
    Library,
    Favorites,
    Music,
    Photos,
    Collections,
    Playlists,
    Queue,
    Devices,
    Photo,
    Search,
    Downloads,
    Settings,
    Details,
    Player,
}

/// Lista das telas novas: qual consulta do núcleo alimenta a grade
/// ou a lista atual, com título próprio quando entra num álbum,
/// playlist, coleção ou álbum de fotos.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Browse {
    Albums,
    Artists,
    Songs,
    Photos,
    PhotoAlbums,
    Collections,
    Playlists,
    AlbumTracks(String),
    ArtistMix(String),
    PlaylistItems(String),
    CollectionItems(String),
    PhotoAlbumItems(String),
}

impl Browse {
    fn demo_key(&self) -> &'static str {
        match self {
            Browse::Albums => "albums",
            Browse::Artists => "artists",
            Browse::Songs => "songs",
            Browse::Photos => "photos",
            Browse::PhotoAlbums => "photo_albums",
            Browse::Collections => "collections",
            Browse::Playlists => "playlists",
            Browse::AlbumTracks(_) => "tracks",
            Browse::ArtistMix(_) => "songs",
            Browse::PlaylistItems(_) => "playlist_items",
            Browse::CollectionItems(_) => "collection_items",
            Browse::PhotoAlbumItems(_) => "photo_album_items",
        }
    }
    fn is_list(&self) -> bool {
        matches!(
            self,
            Browse::Songs
                | Browse::AlbumTracks(_)
                | Browse::ArtistMix(_)
                | Browse::PlaylistItems(_)
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Host,
    Port,
    User,
    Pass,
    Search,
    GroupName,
}

/// Etapas do Esc e do voltar no player: primeiro fecha o painel,
/// depois fecha só a interface mantendo a reprodução como está,
/// pausada inclusive, e só então sai do player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PlayerBackStage {
    ClosePanel,
    HideControls,
    ExitPlayer,
}

fn player_back_stage(panel_open: bool, controls_visible: bool) -> PlayerBackStage {
    if panel_open {
        PlayerBackStage::ClosePanel
    } else if controls_visible {
        PlayerBackStage::HideControls
    } else {
        PlayerBackStage::ExitPlayer
    }
}

/// Como trocar de legenda sem travar a imagem. Embutida em direct
/// play, inclusive legenda de imagem como PGS e VobSub, troca só o
/// sid do mpv, sem renegociar o stream. Externa entra por sub-add.
/// Burn-in Encode já vem gravada nos quadros pelo servidor, então
/// trocar ou desligar exige renegociar, e a tela declara isso.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SubtitleSwitch {
    Sid,
    External,
    RenegotiateBurnIn,
}

fn subtitle_switch(
    method: &str,
    current_delivery: Option<&str>,
    target: Option<&rustfin_core::MediaStream>,
) -> SubtitleSwitch {
    match target {
        None => {
            if current_delivery == Some("Encode") {
                SubtitleSwitch::RenegotiateBurnIn
            } else {
                SubtitleSwitch::Sid
            }
        }
        Some(stream) => {
            if stream.delivery_method.as_deref() == Some("Encode") {
                SubtitleSwitch::RenegotiateBurnIn
            } else if stream.is_external_delivery() {
                SubtitleSwitch::External
            } else if method == "DirectPlay" || method == "DirectStream" || method.is_empty() {
                SubtitleSwitch::Sid
            } else {
                // Transcodificado sem a faixa embutida no stream:
                // sid não alcança, só renegociando.
                SubtitleSwitch::RenegotiateBurnIn
            }
        }
    }
}

/// Ordem da faixa no sid do mpv: só embutidas contam. Externa
/// entregue como External, mesmo com IsExternal falso, entra por
/// sub-add e não ocupa sid; contar ela deslocava todas as
/// embutidas seguintes em ordem mista.
fn embedded_subtitle_order(
    source: &rustfin_core::MediaSource,
    index: Option<i64>,
) -> Option<usize> {
    let index = index?;
    source
        .streams_of("Subtitle")
        .into_iter()
        .filter(|stream| !stream.is_external_delivery() && !stream.is_encode_delivery())
        .position(|stream| stream.index == index)
}

/// Resultado de rebuscar os arquivos de legenda no servidor:
/// quantas faixas a lista tem agora e quantas entraram ou saíram
/// em relação à lista que o painel mostrava.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct SubtitleRefreshOutcome {
    total: usize,
    added: usize,
    removed: usize,
}

/// Mescla as faixas de legenda recém-buscadas no servidor na fonte
/// que já está tocando, sem tocar em mais nada: vídeo, áudio, id da
/// fonte, endereço de transcode e método de entrega das faixas que
/// já existiam ficam como estão, porque o stream em reprodução não
/// muda. Arquivo de legenda novo entra na lista do painel e só é
/// aplicado quando a pessoa escolher a faixa, pelo caminho de
/// sempre (sid ou sub-add). Devolve None sem fonte fresca, e quem
/// chama mantém a lista antiga.
fn merge_refreshed_subtitles(
    current: &mut rustfin_core::MediaSource,
    fresh_sources: &[rustfin_core::MediaSource],
) -> Option<SubtitleRefreshOutcome> {
    let fresh = fresh_sources
        .iter()
        .find(|source| source.id == current.id)
        .or_else(|| fresh_sources.first())?;
    let old: Vec<rustfin_core::MediaStream> = current
        .media_streams
        .iter()
        .filter(|s| s.stream_type.eq_ignore_ascii_case("Subtitle"))
        .cloned()
        .collect();
    let mut refreshed: Vec<rustfin_core::MediaStream> = fresh
        .media_streams
        .iter()
        .filter(|s| s.stream_type.eq_ignore_ascii_case("Subtitle"))
        .cloned()
        .collect();
    for stream in &mut refreshed {
        // A busca do item nem sempre traz o método de entrega que a
        // negociação de reprodução calculou; faixa que já existia
        // mantém o dela, para burn-in Encode continuar declarado.
        if stream.delivery_method.is_none() {
            stream.delivery_method = old
                .iter()
                .find(|s| s.index == stream.index)
                .and_then(|s| s.delivery_method.clone());
        }
        if stream.delivery_url.is_none() {
            stream.delivery_url = old
                .iter()
                .find(|s| s.index == stream.index)
                .and_then(|s| s.delivery_url.clone());
        }
        if old.iter().any(|s| s.index == stream.index && s.is_external) {
            stream.is_external = true;
        }
    }
    let outcome = SubtitleRefreshOutcome {
        total: refreshed.len(),
        added: refreshed
            .iter()
            .filter(|s| !old.iter().any(|o| o.index == s.index))
            .count(),
        removed: old
            .iter()
            .filter(|o| !refreshed.iter().any(|s| s.index == o.index))
            .count(),
    };
    // As legendas novas ocupam o lugar das antigas na lista, para a
    // ordem das faixas embutidas, que o sid do mpv segue, não mudar.
    let insert_at = current
        .media_streams
        .iter()
        .position(|s| s.stream_type.eq_ignore_ascii_case("Subtitle"));
    current
        .media_streams
        .retain(|s| !s.stream_type.eq_ignore_ascii_case("Subtitle"));
    let insert_at = insert_at
        .unwrap_or(current.media_streams.len())
        .min(current.media_streams.len());
    for (offset, stream) in refreshed.into_iter().enumerate() {
        current.media_streams.insert(insert_at + offset, stream);
    }
    current.default_subtitle_stream_index = fresh.default_subtitle_stream_index;
    Some(outcome)
}

/// Aviso do resultado da atualização, nos três idiomas e com o
/// plural certo.
fn subtitle_refresh_notice(lang: Lang, outcome: SubtitleRefreshOutcome) -> String {
    let (total, added) = (outcome.total, outcome.added);
    match lang {
        Lang::Pt => {
            let faixas = if total == 1 { "faixa" } else { "faixas" };
            let novas = match added {
                0 => "nenhuma nova".to_string(),
                1 => "1 nova".to_string(),
                n => format!("{n} novas"),
            };
            format!("Arquivos de legenda atualizados: {total} {faixas}, {novas}.")
        }
        Lang::En => {
            let tracks = if total == 1 { "track" } else { "tracks" };
            let new = match added {
                0 => "no new ones".to_string(),
                1 => "1 new".to_string(),
                n => format!("{n} new"),
            };
            format!("Subtitle files refreshed: {total} {tracks}, {new}.")
        }
        Lang::Es => {
            let pistas = if total == 1 { "pista" } else { "pistas" };
            let nuevas = match added {
                0 => "ninguna nueva".to_string(),
                1 => "1 nueva".to_string(),
                n => format!("{n} nuevas"),
            };
            format!("Archivos de subtítulos actualizados: {total} {pistas}, {nuevas}.")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    None,
    Audio,
    Subtitle,
    Quality,
    Speed,
    More,
    Profiles,
    Queue,
}

#[derive(Clone)]
struct ServerRow {
    name: String,
    url: String,
    id: String,
    on_network: bool,
}

#[derive(Default)]
struct HomeData {
    views: Vec<Item>,
    resume: Vec<Item>,
    next_up: Vec<Item>,
    latest: Vec<(String, Vec<Item>)>,
    loading: bool,
    error: bool,
    loaded: bool,
}

struct PlayerState {
    item_id: String,
    item_type: String,
    series_id: Option<String>,
    title: String,
    subtitle: String,
    demo: bool,
    offline_file: Option<String>,
    mpv: Option<mpv::Mpv>,
    position: f64,
    duration: f64,
    buffered: f64,
    playing: bool,
    muted: bool,
    speed: f32,
    quality: usize,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    source: Option<rustfin_core::MediaSource>,
    play_session: String,
    method: String,
    error: Option<String>,
    buffering: bool,
    segments: Vec<MediaSegment>,
    dismissed_segment: Option<String>,
    trickplay: Option<TrickplayInfo>,
    audio_only: bool,
    subtitle_off_explicit: bool,
    last_report: Instant,
    #[allow(dead_code)]
    fullscreen: bool,
}

enum UpdateState {
    Idle,
    Store,
    Checking,
    UpToDate,
    Downloading(String, u64, u64),
    Ready(String),
    NoAsset(String),
    Failed,
}

enum Msg {
    Discovered(Vec<ServerRow>),
    Connected(u64, Result<(Session, String), String>),
    QuickCode(u64, Result<(String, String), String>),
    QuickDone(u64, Result<Session, String>),
    HomeViews(Result<Vec<Item>, ()>),
    HomeResume(Result<Vec<Item>, ()>),
    HomeNext(Result<Vec<Item>, ()>),
    HomeLatest(String, Result<Vec<Item>, ()>),
    Library(Result<Vec<Item>, ()>),
    Favorites(Result<Vec<Item>, ()>),
    Search(u64, Result<Vec<Item>, ()>),
    Details(String, Result<Item, ()>),
    Seasons(Result<Vec<Item>, ()>),
    Episodes(Result<Vec<Item>, ()>),
    Image(String, Arc<RenderImage>),
    PlaybackReady(Box<PlaybackReady>),
    PlaybackFailed(String),
    DownloadProgress(String, u64, u64),
    DownloadDone(String, String),
    Browse(u64, Result<Vec<Item>, ()>),
    RemoteSubtitles(Result<Vec<RemoteSubtitle>, ()>),
    SubtitleTracksRefreshed(String, Result<Vec<rustfin_core::MediaSource>, ()>),
    RemoteSubtitleDownloaded(String, Result<(), ()>),
    Devices(Result<(Vec<RemoteSession>, Vec<SyncPlayGroup>), ()>),
    DeviceAction(Result<String, ()>),
    SyncPlayJoined(Result<(String, String), ()>),
    Similar(String, Vec<Item>),
    NextEpisode(String, Option<Item>),
    UpdateChecked(backend::UpdateCheck),
    UpdateProgress(u64, u64),
    UpdateDone(Result<String, ()>),
}

struct PlaybackReady {
    item: Item,
    segments: Vec<MediaSegment>,
    trickplay: Option<TrickplayInfo>,
    url: String,
    source: rustfin_core::MediaSource,
    play_session: String,
    method: String,
    start_seconds: f64,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    subtitle_url: Option<String>,
}

struct RustFin {
    lang: Lang,
    theme: Theme,
    prefs: Prefs,
    session: Option<Session>,
    demo: bool,
    page: Page,
    stack: Vec<Page>,
    page_seq: u64,
    focus: FocusHandle,
    field: Option<Field>,
    host: String,
    port: String,
    user: String,
    pass: String,
    search_text: String,
    servers: Vec<ServerRow>,
    discovering: bool,
    connecting: Option<String>,
    connect_error: Option<String>,
    quick_code: Option<String>,
    generation: u64,
    home: HomeData,
    library_title: String,
    library_id: Option<String>,
    // Rc para a grade desenhar por referência e índices sem
    // clonar a lista inteira a cada quadro.
    library_items: std::rc::Rc<Vec<Item>>,
    library_loading: bool,
    library_error: bool,
    favorites_items: std::rc::Rc<Vec<Item>>,
    favorites_loading: bool,
    search_items: Vec<Item>,
    searching: bool,
    search_error: bool,
    search_seq: u64,
    searched_text: String,
    search_changed: Instant,
    details: Option<Item>,
    details_loading: bool,
    details_error: bool,
    similar_items: std::rc::Rc<Vec<Item>>,
    similar_for: String,
    /// Episódio que já pediu o próximo automático: guarda contra
    /// repetir o pedido a cada tick no fim da faixa.
    autoplay_requested_for: Option<String>,
    autostart_enabled: bool,
    start_minimized: bool,
    seasons: Vec<Item>,
    episodes: Vec<Item>,
    season_index: usize,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    panel: Panel,
    downloads: Vec<DownloadEntry>,
    dl_controls: HashMap<String, Arc<AtomicU8>>,
    player: Option<PlayerState>,
    browse: Browse,
    browse_title: String,
    browse_items: Vec<Item>,
    browse_loading: bool,
    browse_error: bool,
    browse_seq: u64,
    browse_history: Vec<(Browse, String)>,
    queue: PlayQueue,
    photo_items: Vec<Item>,
    photo_index: usize,
    seek_hover: Option<f64>,
    player_focus: PlayerFocus,
    seek_preview: Option<f64>,
    seek_dragging: bool,
    seek_repeat: (Option<PlayerDir>, u32, Instant),
    subtitle_style: backend::SubtitleStyle,
    remote_subs: Vec<RemoteSubtitle>,
    remote_subs_loading: bool,
    remote_subs_searched: bool,
    subtitle_refresh_loading: bool,
    sessions: Vec<RemoteSession>,
    sync_groups: Vec<SyncPlayGroup>,
    devices_loading: bool,
    devices_error: bool,
    group_name: String,
    joined_group: Option<String>,
    pending_remote_item: Option<Item>,
    tailnet_enabled: bool,
    tailnet_manager: Option<TailnetManager>,
    tailnet_status: TailnetStatus,
    tailnet_sidecar_found: bool,
    tailnet_last_poll: Instant,
    player_controls_visible: bool,
    subtitle_off_explicit: bool,
    notice: Option<(String, Instant)>,
    update: UpdateState,
    images: HashMap<String, Arc<RenderImage>>,
    image_pending: HashSet<String>,
    scroll: ScrollHandle,
    scroll_lib: ScrollHandle,
    last_scroll_y: f32,
    viewport: (f32, f32),
    is_fullscreen: bool,
    pending_fullscreen: bool,
    pending_activate: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl RustFin {
    fn pal(&self) -> Palette {
        palette(self.theme)
    }
    fn t(&self, key: &str) -> &'static str {
        tr(self.lang, key)
    }
    /// Texto local nos três idiomas para o que o núcleo ainda não
    /// tem chave. Nada de texto solto num idioma só.
    fn x(&self, pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
        match self.lang {
            Lang::Pt => pt,
            Lang::En => en,
            Lang::Es => es,
        }
    }

    fn new(cx: &mut Context<Self>) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut prefs = backend::load_prefs();
        let demo = std::env::var("RUSTFIN_DEMO")
            .map(|v| v == "1")
            .unwrap_or(false);
        let lang = match std::env::var("RUSTFIN_LANG").ok().as_deref() {
            Some(code) => Lang::from_system(code),
            None if !prefs.lang.is_empty() => Lang::from_system(&prefs.lang),
            None => Lang::from_system(&std::env::var("LANG").unwrap_or_default()),
        };
        let theme = match std::env::var("RUSTFIN_THEME").ok().as_deref() {
            Some("light") | Some("claro") => Theme::Light,
            Some("oled") => Theme::Oled,
            Some("dark") | Some("escuro") => Theme::Dark,
            _ => Theme::from_pref(prefs.theme),
        };
        let session = if demo {
            Some(Session {
                server_url: "demo".into(),
                server_name: "Demonstração".into(),
                server_id: "demo".into(),
                user_id: "demo".into(),
                user_name: "Demo".into(),
                token: "demo".into(),
                device_id: "demo".into(),
                lang: lang.code().into(),
            })
        } else {
            backend::load_session()
        };
        let mut downloads = backend::load_downloads();
        if demo && downloads.is_empty() {
            downloads = vec![
                DownloadEntry {
                    item_id: "demo-mare".into(),
                    title: "Maré Alta".into(),
                    subtitle: "2024".into(),
                    file_name: "demo-mare.mkv".into(),
                    total_bytes: 2_400_000_000,
                    done_bytes: 2_400_000_000,
                    status: DownloadStatus::Done,
                    position_ms: 4_440_000,
                    duration_ms: 6_720_000,
                    ..Default::default()
                },
                DownloadEntry {
                    item_id: "demo-terra".into(),
                    title: "Terra Quente".into(),
                    subtitle: "2022".into(),
                    file_name: "demo-terra.mkv".into(),
                    total_bytes: 1_800_000_000,
                    done_bytes: 720_000_000,
                    status: DownloadStatus::Paused,
                    ..Default::default()
                },
            ];
        }
        // Download que estava no meio quando o app fechou volta pausado.
        for entry in downloads.iter_mut() {
            if entry.status == DownloadStatus::Downloading {
                entry.status = DownloadStatus::Paused;
            }
        }
        let known: Vec<ServerRow> = prefs
            .known_servers
            .iter()
            .map(|s| ServerRow {
                name: friendly_server_name(&s.name, &s.id, &s.url),
                url: s.url.clone(),
                id: s.id.clone(),
                on_network: false,
            })
            .collect();
        let (host, port) = session
            .as_ref()
            .filter(|_| !demo)
            .and_then(|s| split_server_input(&s.server_url, 8097))
            .unwrap_or_else(|| (String::new(), 8097));
        let page = if demo {
            match std::env::var("RUSTFIN_PAGE").ok().as_deref() {
                Some("library") => Page::Library,
                Some("details") => Page::Details,
                Some("player") => Page::Player,
                Some("search") => Page::Search,
                Some("downloads") => Page::Downloads,
                Some("settings") => Page::Settings,
                Some("connect") => Page::Connect,
                Some("favorites") => Page::Favorites,
                Some("music") => Page::Music,
                Some("photos") => Page::Photos,
                Some("collections") => Page::Collections,
                Some("playlists") => Page::Playlists,
                Some("queue") => Page::Queue,
                Some("devices") => Page::Devices,
                _ => Page::Home,
            }
        } else if session.is_some() && prefs.auto_connect {
            Page::Home
        } else {
            Page::Connect
        };
        if demo {
            prefs.auto_connect = true;
        }
        let tailnet_prefs = backend::load_tailnet_prefs();
        let tailnet_enabled = tailnet_prefs.enabled && !demo;
        let tailnet_sidecar = backend::tailnet_sidecar_path();
        let tailnet_sidecar_found = tailnet_sidecar.is_some();
        let mut tailnet_config = TailnetConfig::new(TailnetPlatform::Pc, backend::data_dir())
            .with_enabled(tailnet_enabled)
            .with_auth_key(std::env::var("RUSTFIN_TAILNET_AUTH_KEY").ok());
        if let Some(path) = tailnet_sidecar {
            tailnet_config = tailnet_config.with_sidecar_path(path);
        }
        let tailnet_manager = TailnetManager::new(tailnet_config);
        let tailnet_status = if tailnet_enabled {
            TailnetStatus::stopped("rustfin-pc")
        } else {
            TailnetStatus::disabled("rustfin-pc")
        };
        let (autostart_enabled, start_minimized) = platform::autostart_state();
        let mut app = RustFin {
            lang,
            theme,
            prefs,
            session,
            demo,
            page,
            stack: vec![page],
            page_seq: 0,
            focus: cx.focus_handle(),
            field: None,
            host,
            port: port.to_string(),
            user: String::new(),
            pass: String::new(),
            search_text: if demo && page == Page::Search {
                "maré".into()
            } else {
                String::new()
            },
            servers: known,
            discovering: false,
            connecting: None,
            connect_error: None,
            quick_code: None,
            generation: 0,
            home: HomeData::default(),
            library_title: String::new(),
            library_id: None,
            library_items: std::rc::Rc::new(Vec::new()),
            library_loading: false,
            library_error: false,
            favorites_items: std::rc::Rc::new(Vec::new()),
            favorites_loading: false,
            search_items: Vec::new(),
            searching: false,
            search_error: false,
            search_seq: 0,
            searched_text: String::new(),
            search_changed: Instant::now(),
            details: None,
            details_loading: false,
            details_error: false,
            similar_items: std::rc::Rc::new(Vec::new()),
            similar_for: String::new(),
            autoplay_requested_for: None,
            autostart_enabled,
            start_minimized,
            seasons: Vec::new(),
            episodes: Vec::new(),
            season_index: 0,
            audio_index: None,
            subtitle_index: None,
            panel: Panel::None,
            downloads,
            dl_controls: HashMap::new(),
            player: None,
            browse: Browse::Albums,
            browse_title: String::new(),
            browse_items: Vec::new(),
            browse_loading: false,
            browse_error: false,
            browse_seq: 0,
            browse_history: Vec::new(),
            queue: PlayQueue::default(),
            photo_items: Vec::new(),
            photo_index: 0,
            seek_hover: None,
            player_focus: PlayerFocus::Toggle,
            seek_preview: None,
            seek_dragging: false,
            seek_repeat: (None, 0, Instant::now()),
            subtitle_style: backend::load_subtitle_style(),
            remote_subs: Vec::new(),
            remote_subs_loading: false,
            remote_subs_searched: false,
            subtitle_refresh_loading: false,
            sessions: Vec::new(),
            sync_groups: Vec::new(),
            devices_loading: false,
            devices_error: false,
            group_name: String::new(),
            joined_group: None,
            pending_remote_item: None,
            tailnet_enabled,
            tailnet_manager: Some(tailnet_manager),
            tailnet_status,
            tailnet_sidecar_found,
            tailnet_last_poll: Instant::now(),
            player_controls_visible: true,
            subtitle_off_explicit: false,
            notice: None,
            update: UpdateState::Idle,
            images: HashMap::new(),
            image_pending: HashSet::new(),
            scroll: ScrollHandle::new(),
            scroll_lib: ScrollHandle::new(),
            last_scroll_y: 0.0,
            viewport: (1280.0, 800.0),
            is_fullscreen: false,
            pending_fullscreen: false,
            pending_activate: false,
            tx,
            rx,
        };
        // Laço do app: mensagens das threads, vigia da janela,
        // busca conforme digita e relógio do player.
        cx.spawn(async move |this, cx| loop {
            let delay = match this.update(cx, |app, cx| {
                if app.tick() {
                    cx.notify();
                }
                let playing = app
                    .player
                    .as_ref()
                    .map(|player| player.playing)
                    .unwrap_or(false);
                tick_interval_ms(playing, platform::window_active())
            }) {
                Ok(delay) => delay,
                Err(_) => break,
            };
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
        })
        .detach();
        app.startup();
        app
    }

    fn startup(&mut self) {
        if self.tailnet_enabled {
            self.tailnet_start();
        }
        if self.demo {
            self.load_home();
            match self.page {
                Page::Library => self.open_library(None, self.t("all_titles").to_string()),
                Page::Details => self.open_details("demo-mare".into()),
                Page::Player => {
                    self.details = Some(demo::details("demo-mare"));
                    self.start_demo_player(demo::details("demo-mare"));
                }
                Page::Search => {
                    self.search_items = demo::search("maré");
                    self.searched_text = "maré".into();
                }
                Page::Favorites => self.load_favorites(),
                Page::Music => {
                    self.open_browse(Page::Music, Browse::Albums, self.t("albums").to_string())
                }
                Page::Photos => {
                    self.open_browse(Page::Photos, Browse::Photos, self.t("photos").to_string())
                }
                Page::Collections => self.open_browse(
                    Page::Collections,
                    Browse::Collections,
                    self.t("collections").to_string(),
                ),
                Page::Playlists => self.open_browse(
                    Page::Playlists,
                    Browse::Playlists,
                    self.t("playlists").to_string(),
                ),
                Page::Queue => {
                    self.queue = PlayQueue::new(demo::extras("songs"), 0);
                }
                Page::Devices => self.load_devices(),
                _ => {}
            }
            return;
        }
        if self.page == Page::Home {
            if let Some(session) = self.session.clone() {
                self.auto_connect(session);
            } else {
                self.page = Page::Connect;
                self.discover_servers();
            }
        } else {
            self.discover_servers();
        }
    }

    fn go(&mut self, page: Page) {
        if page == Page::Player {
            self.player_controls_visible = true;
        }
        if self.page == page {
            return;
        }
        self.panel = Panel::None;
        self.field = None;
        self.page = page;
        self.page_seq += 1;
        self.stack.push(page);
        if self.stack.len() > 24 {
            self.stack.remove(1);
        }
    }

    fn back(&mut self) {
        if self.page == Page::Player && self.seek_preview.is_some() {
            // Voltar cancela a prévia de busca sem sair nem esconder.
            self.seek_preview = None;
            self.seek_dragging = false;
            self.player_controls_visible = true;
            self.player_focus = PlayerFocus::Seek;
            return;
        }
        if self.page == Page::Player {
            match player_back_stage(self.panel != Panel::None, self.player_controls_visible) {
                PlayerBackStage::ClosePanel => {
                    self.panel = Panel::None;
                    return;
                }
                PlayerBackStage::HideControls => {
                    // Fecha só a interface: não para, não retoma e
                    // não sai. Pausado continua pausado na posição.
                    self.player_controls_visible = false;
                    self.seek_hover = None;
                    self.seek_preview = None;
                    self.sync_video_child();
                    return;
                }
                PlayerBackStage::ExitPlayer => {}
            }
        } else if self.panel != Panel::None {
            self.panel = Panel::None;
            return;
        }
        // Dentro de álbum, playlist, coleção ou álbum de fotos, o
        // voltar sobe um nível antes de trocar de tela.
        if matches!(
            self.page,
            Page::Music | Page::Photos | Page::Collections | Page::Playlists
        ) {
            if let Some((browse, title)) = self.browse_history.pop() {
                let page = self.page;
                self.load_browse(page, browse, title, false);
                return;
            }
        }
        if self.page == Page::Player {
            self.stop_player(true);
        }
        if self.stack.len() > 1 {
            self.stack.pop();
            self.page = *self.stack.last().unwrap();
            self.page_seq += 1;
        }
    }

    fn tailnet_apply_route(&self) {
        let proxy = match route_for(self.tailnet_enabled, Some(&self.tailnet_status)) {
            TailnetRoute::Tailnet { proxy_url } => Some(proxy_url),
            TailnetRoute::Direct => None,
        };
        backend::set_tailnet_proxy(proxy);
    }

    fn tailnet_start(&mut self) {
        let result = match self.tailnet_manager.as_mut() {
            Some(manager) => manager.start(),
            None => return,
        };
        match result {
            Ok(status) => self.tailnet_status = status,
            Err(error) => {
                self.tailnet_status = TailnetStatus::error("rustfin-pc", error.to_string());
            }
        }
        self.tailnet_apply_route();
    }

    fn set_tailnet_enabled(&mut self, enabled: bool) {
        self.tailnet_enabled = enabled;
        if self.demo {
            // Demonstração mostra o login sem subir processo.
            self.tailnet_status = if enabled {
                let mut status = TailnetStatus::starting("rustfin-pc");
                status.state = TailnetState::NeedsLogin;
                status.auth_url = Some("https://login.tailscale.com/a/demo".into());
                status.login_code = Some("demo".into());
                status
            } else {
                TailnetStatus::disabled("rustfin-pc")
            };
            backend::set_tailnet_proxy(None);
            return;
        }
        backend::save_tailnet_prefs(&backend::TailnetPrefs { enabled });
        if !enabled {
            // Rota direta na hora, antes de encerrar o sidecar.
            backend::set_tailnet_proxy(None);
        }
        let result = match self.tailnet_manager.as_mut() {
            Some(manager) => manager.set_enabled(enabled),
            None => return,
        };
        match result {
            Ok(status) => self.tailnet_status = status,
            Err(error) => {
                self.tailnet_status = TailnetStatus::error("rustfin-pc", error.to_string());
                let text = self
                    .x(
                        "Tailscale não subiu. O acesso direto segue valendo.",
                        "Tailscale did not start. Direct access still works.",
                        "Tailscale no arrancó. El acceso directo sigue funcionando.",
                    )
                    .to_string();
                self.notice(text);
            }
        }
        self.tailnet_apply_route();
    }

    /// Drena o status do sidecar e troca a rota quando o nó entra
    /// ou sai do estado rodando. Devolve verdade se a tela precisa
    /// redesenhar.
    fn tailnet_poll(&mut self) -> bool {
        if !self.tailnet_enabled || self.demo {
            return false;
        }
        let status = match self.tailnet_manager.as_mut() {
            Some(manager) => {
                if matches!(
                    self.tailnet_status.state,
                    TailnetState::Starting | TailnetState::NeedsLogin
                ) && self.tailnet_last_poll.elapsed() > Duration::from_secs(2)
                {
                    self.tailnet_last_poll = Instant::now();
                    manager.request_status()
                } else {
                    manager.status()
                }
            }
            None => return false,
        };
        let changed = status.state != self.tailnet_status.state
            || status.auth_url != self.tailnet_status.auth_url
            || status.login_code != self.tailnet_status.login_code
            || status.tailscale_ips != self.tailnet_status.tailscale_ips
            || status.self_dns_name != self.tailnet_status.self_dns_name
            || status.error != self.tailnet_status.error
            || status.socks5_addr != self.tailnet_status.socks5_addr;
        if changed {
            let became_running = status.is_running() && !self.tailnet_status.is_running();
            self.tailnet_status = status;
            self.tailnet_apply_route();
            // Nó acabou de subir depois de a conexão automática ter
            // falhado no endereço de casa fora da rede local: tenta
            // de novo pela tailnet sem reabrir o app.
            if became_running && (self.connecting.is_some() || self.connect_error.is_some()) {
                if let Some(session) = self.session.clone() {
                    self.connect_error = None;
                    self.auto_connect(session);
                }
            }
        }
        changed
    }

    fn notice(&mut self, text: String) {
        self.notice = Some((text, Instant::now()));
    }

    // ------------------------------------------------------------ tick

    fn tick(&mut self) -> bool {
        let mut dirty = false;
        if MINIMIZE_REQUESTED.load(Ordering::SeqCst) {
            // Quem minimiza é o desenho; marca sujo para ele rodar.
            dirty = true;
        }
        if self.tailnet_poll() {
            dirty = true;
        }
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg);
            dirty = true;
        }
        if platform::watchdog_tick() {
            self.pending_activate = true;
            dirty = true;
        }
        // Tela cheia só no player.
        if self.is_fullscreen && self.page != Page::Player {
            self.pending_fullscreen = true;
            dirty = true;
        }
        // Busca conforme digita, espera curta de 350 ms.
        if self.page == Page::Search
            && self.search_text != self.searched_text
            && self.search_changed.elapsed() > Duration::from_millis(350)
        {
            self.run_search();
            dirty = true;
        }
        // Relógio do player.
        if self.page == Page::Player {
            if let Some(player) = self.player.as_mut() {
                if player.demo {
                    if player.playing && player.duration > 0.0 {
                        player.position = (player.position + 0.12).min(player.duration);
                        if player.position >= player.duration {
                            player.playing = false;
                        }
                    }
                } else if let Some(mpv) = player.mpv.as_ref() {
                    if let Some(pos) = mpv.get_f64("time-pos") {
                        player.position = pos;
                    }
                    if let Some(dur) = mpv.get_f64("duration") {
                        if dur > 0.0 {
                            player.duration = dur;
                        }
                    }
                    if let Some(paused) = mpv.get_bool("pause") {
                        player.playing = !paused;
                    }
                    // Erro transitório de renegociação ou legenda não
                    // fica sobre imagem tocando.
                    if player.playing {
                        player.error = None;
                    }
                    player.buffering = mpv.get_bool("paused-for-cache").unwrap_or(false);
                    if let Some(cache_end) = mpv.get_f64("demuxer-cache-time") {
                        player.buffered = cache_end.max(player.position);
                    }
                }
                dirty = true;
            }
            // Fim da faixa avança a fila, repetindo uma ou tudo
            // conforme o modo escolhido.
            let ended = self
                .player
                .as_ref()
                .map(|player| {
                    !player.demo
                        && player
                            .mpv
                            .as_ref()
                            .map(|m| m.eof_reached())
                            .unwrap_or(false)
                })
                .unwrap_or(false)
                || self
                    .player
                    .as_ref()
                    .map(|player| {
                        player.demo
                            && player.audio_only
                            && !player.playing
                            && player.duration > 0.0
                            && player.position >= player.duration
                    })
                    .unwrap_or(false);
            if ended {
                // Repetir uma da fila manda, depois o próximo da
                // fila, e só sem próximo na fila entra o próximo
                // episódio automático da série. Fila de outro item
                // não conta como próximo deste.
                let current_id = self
                    .player
                    .as_ref()
                    .map(|player| player.item_id.clone())
                    .unwrap_or_default();
                let queue_current = self
                    .queue
                    .current()
                    .map(|item| item.id == current_id)
                    .unwrap_or(false);
                let queue_has_next = queue_current
                    && (self.queue.repeat == RepeatMode::One
                        || self.queue.current_index() + 1 < self.queue.items().len()
                        || self.queue.repeat == RepeatMode::All);
                if queue_has_next {
                    self.queue_advance();
                } else if !self.request_next_episode() {
                    if let Some(player) = self.player.as_mut() {
                        player.playing = false;
                    }
                }
                dirty = true;
            }
            self.player_report_if_due();
            self.sync_video_child();
        }
        if let Some((_, at)) = &self.notice {
            if at.elapsed() > Duration::from_secs(4) {
                self.notice = None;
                dirty = true;
            }
        }
        let scroll_y = f32::from(self.scroll_lib.offset().y);
        if (scroll_y - self.last_scroll_y).abs() > 1.0 {
            self.last_scroll_y = scroll_y;
            dirty = true;
        }
        dirty
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Discovered(found) => {
                self.discovering = false;
                for server in found {
                    self.prefs
                        .remember_id(&server.name, &server.url, &server.id);
                    if let Some(row) = self.servers.iter_mut().find(|r| {
                        (!server.id.is_empty() && r.id == server.id) || r.url == server.url
                    }) {
                        row.on_network = true;
                        row.name = server.name;
                        row.url = server.url;
                        if row.id.is_empty() {
                            row.id = server.id;
                        }
                    } else {
                        self.servers.insert(0, server);
                    }
                }
                if !self.demo {
                    backend::save_prefs(&self.prefs);
                }
            }
            Msg::Connected(generation, result) => {
                if generation != self.generation {
                    return;
                }
                self.connecting = None;
                match result {
                    Ok((session, server_name)) => self.on_connected(session, server_name),
                    Err(key) => {
                        self.connect_error = Some(self.t(&key).to_string());
                        if self.page == Page::Home {
                            self.page = Page::Connect;
                            self.stack = vec![Page::Connect];
                            self.discover_servers();
                        }
                    }
                }
            }
            Msg::QuickCode(generation, result) => {
                if generation != self.generation {
                    return;
                }
                match result {
                    Ok((code, secret)) => {
                        self.quick_code = Some(code);
                        self.poll_quick_connect(generation, secret);
                    }
                    Err(key) => {
                        self.connecting = None;
                        self.connect_error = Some(self.t(&key).to_string());
                    }
                }
            }
            Msg::QuickDone(generation, result) => {
                if generation != self.generation {
                    return;
                }
                self.connecting = None;
                self.quick_code = None;
                match result {
                    Ok(session) => {
                        let name = session.server_name.clone();
                        self.on_connected(session, name);
                    }
                    Err(key) => self.connect_error = Some(self.t(&key).to_string()),
                }
            }
            Msg::HomeViews(result) => match result {
                Ok(views) => {
                    self.home.views = views.clone();
                    self.home.loading = false;
                    self.home.loaded = true;
                    // Recentes por biblioteca, em paralelo.
                    for view in views.iter().take(3) {
                        self.load_latest(view.id.clone(), view.name.clone());
                    }
                }
                Err(()) => {
                    self.home.loading = false;
                    self.home.error = true;
                }
            },
            Msg::HomeResume(result) => {
                if let Ok(items) = result {
                    self.home.resume = items;
                }
            }
            Msg::HomeNext(result) => {
                if let Ok(items) = result {
                    self.home.next_up = items;
                }
            }
            Msg::HomeLatest(title, result) => {
                if let Ok(items) = result {
                    if !items.is_empty() {
                        self.home.latest.retain(|(t, _)| t != &title);
                        self.home.latest.push((title, items));
                    }
                }
            }
            Msg::Library(result) => {
                self.library_loading = false;
                match result {
                    Ok(items) => self.library_items = std::rc::Rc::new(items),
                    Err(()) => self.library_error = true,
                }
            }
            Msg::Favorites(result) => {
                self.favorites_loading = false;
                if let Ok(items) = result {
                    self.favorites_items = std::rc::Rc::new(items);
                }
            }
            Msg::Similar(id, items) => {
                // Resultado velho de outro título não entra.
                if self.details.as_ref().map(|d| &d.id) == Some(&id) {
                    self.similar_for = id;
                    self.similar_items = std::rc::Rc::new(items);
                }
            }
            Msg::NextEpisode(current_id, next) => {
                let still_here = self.page == Page::Player
                    && self.prefs.autoplay_next
                    && self
                        .player
                        .as_ref()
                        .map(|player| player.item_id == current_id)
                        .unwrap_or(false);
                if still_here {
                    if let Some(next) = next {
                        let text = format!("{} · {}", self.t("next_episode"), next.name.clone());
                        self.notice(text);
                        self.play_item(next, true);
                    }
                }
            }
            Msg::Search(seq, result) => {
                if seq != self.search_seq {
                    return;
                }
                self.searching = false;
                match result {
                    Ok(items) => {
                        self.search_items = items;
                        self.search_error = false;
                    }
                    Err(()) => self.search_error = true,
                }
            }
            Msg::Details(id, result) => {
                self.details_loading = false;
                match result {
                    Ok(item) => {
                        if self.details.as_ref().map(|d| &d.id) == Some(&id)
                            || self.details.is_none()
                        {
                            self.apply_details(item);
                        }
                    }
                    Err(()) => self.details_error = true,
                }
            }
            Msg::Seasons(result) => {
                if let Ok(seasons) = result {
                    self.seasons = seasons;
                    if !self.seasons.is_empty() {
                        self.load_episodes();
                    }
                }
            }
            Msg::Episodes(result) => {
                if let Ok(episodes) = result {
                    self.episodes = episodes;
                }
            }
            Msg::Image(key, image) => {
                self.image_pending.remove(&key);
                self.images.insert(key, image);
            }
            Msg::PlaybackReady(ready) => self.on_playback_ready(*ready),
            Msg::PlaybackFailed(key) => {
                let message = self.t(&key).to_string();
                if let Some(player) = self.player.as_mut() {
                    player.buffering = false;
                    if !player.playing {
                        player.error = Some(message);
                    }
                }
            }
            Msg::DownloadProgress(id, done, total) => {
                if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == id) {
                    entry.done_bytes = done;
                    if total > 0 {
                        entry.total_bytes = total;
                    }
                    entry.status = DownloadStatus::Downloading;
                }
            }
            Msg::DownloadDone(id, outcome) => {
                if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == id) {
                    entry.status = match outcome.as_str() {
                        "done" => DownloadStatus::Done,
                        "paused" => DownloadStatus::Paused,
                        _ => DownloadStatus::Failed,
                    };
                    if entry.status == DownloadStatus::Done {
                        let title = entry.title.clone();
                        platform::notify(
                            "RustFin",
                            &format!("{} · {}", self.t("downloaded"), title),
                        );
                    }
                }
                self.dl_controls.remove(&id);
                if !self.demo {
                    backend::save_downloads(&self.downloads);
                }
            }
            Msg::Browse(seq, result) => {
                if seq != self.browse_seq {
                    return;
                }
                self.browse_loading = false;
                match result {
                    Ok(items) => {
                        self.browse_items = items;
                        self.browse_error = false;
                    }
                    Err(()) => self.browse_error = true,
                }
            }
            Msg::RemoteSubtitles(result) => {
                self.remote_subs_loading = false;
                self.remote_subs_searched = true;
                match result {
                    Ok(items) => self.remote_subs = items,
                    Err(()) => {
                        self.remote_subs.clear();
                        let text = self
                            .x(
                                "Não foi possível buscar legendas no servidor.",
                                "Could not search subtitles on the server.",
                                "No se pudieron buscar subtítulos en el servidor.",
                            )
                            .to_string();
                        self.notice(text);
                    }
                }
            }
            Msg::SubtitleTracksRefreshed(item_id, result) => {
                self.subtitle_refresh_loading = false;
                let outcome = match result {
                    Ok(sources) => {
                        // Só a lista de faixas muda: mpv, posição,
                        // pausa e painel ficam exatamente como estão,
                        // sem renegociar nem reiniciar o filme.
                        let mut outcome = None;
                        if let Some(player) = self.player.as_mut() {
                            if player.item_id == item_id && player.offline_file.is_none() {
                                if let Some(source) = player.source.as_mut() {
                                    outcome = merge_refreshed_subtitles(source, &sources);
                                }
                            }
                        }
                        if let Some(details) = self.details.as_mut() {
                            if details.id == item_id {
                                if let Some(source) = details.media_sources.first_mut() {
                                    let merged = merge_refreshed_subtitles(source, &sources);
                                    if outcome.is_none() {
                                        outcome = merged;
                                    }
                                }
                            }
                        }
                        outcome
                    }
                    Err(()) => None,
                };
                match outcome {
                    Some(outcome) => {
                        let text = subtitle_refresh_notice(self.lang, outcome);
                        self.notice(text);
                    }
                    None => {
                        let text = self
                            .x(
                                "Não foi possível atualizar os arquivos de legenda. A lista anterior foi mantida.",
                                "Could not refresh the subtitle files. The previous list was kept.",
                                "No se pudieron actualizar los archivos de subtítulos. Se mantuvo la lista anterior.",
                            )
                            .to_string();
                        self.notice(text);
                    }
                }
            }
            Msg::RemoteSubtitleDownloaded(item_id, result) => match result {
                Ok(()) => {
                    let text = self.t("subtitle_downloaded").to_string();
                    self.notice(text);
                    self.panel = Panel::None;
                    // Renegocia na posição para a legenda nova
                    // entrar na lista de faixas sem sair do player.
                    if self.page == Page::Player
                        && self
                            .player
                            .as_ref()
                            .map(|p| p.item_id == item_id)
                            .unwrap_or(false)
                    {
                        self.retry_player();
                    } else if self
                        .details
                        .as_ref()
                        .map(|d| d.id == item_id)
                        .unwrap_or(false)
                    {
                        self.open_details(item_id);
                    }
                }
                Err(()) => {
                    let text = self.x(
                        "O servidor recusou baixar a legenda. Confira a permissão de escrita na biblioteca.",
                        "The server refused the subtitle download. Check write permission on the library.",
                        "El servidor rechazó descargar el subtítulo. Revisa el permiso de escritura en la biblioteca.",
                    ).to_string();
                    self.notice(text);
                }
            },
            Msg::Devices(result) => {
                self.devices_loading = false;
                match result {
                    Ok((sessions, groups)) => {
                        self.sessions = sessions;
                        self.sync_groups = groups;
                        self.devices_error = false;
                    }
                    Err(()) => self.devices_error = true,
                }
            }
            Msg::DeviceAction(result) => match result {
                Ok(text) => {
                    self.notice(text);
                    if self.page == Page::Devices {
                        self.load_devices();
                    }
                }
                Err(()) => {
                    let text = self
                        .x(
                            "O aparelho não aceitou o comando.",
                            "The device did not accept the command.",
                            "El dispositivo no aceptó el comando.",
                        )
                        .to_string();
                    self.notice(text);
                }
            },
            Msg::SyncPlayJoined(result) => match result {
                Ok((group_id, text)) => {
                    self.joined_group = Some(group_id);
                    self.notice(text);
                    if self.page == Page::Devices {
                        self.load_devices();
                    }
                }
                Err(()) => {
                    let text = self
                        .x(
                            "Não foi possível entrar no grupo.",
                            "Could not join the group.",
                            "No se pudo unir al grupo.",
                        )
                        .to_string();
                    self.notice(text);
                }
            },
            Msg::UpdateChecked(check) => match check {
                backend::UpdateCheck::Store => self.update = UpdateState::Store,
                backend::UpdateCheck::UpToDate => self.update = UpdateState::UpToDate,
                backend::UpdateCheck::Failed => self.update = UpdateState::Failed,
                backend::UpdateCheck::NoAsset(version) => {
                    self.update = UpdateState::NoAsset(version)
                }
                backend::UpdateCheck::Available(info) => {
                    self.update =
                        UpdateState::Downloading(info.version.clone(), 0, info.asset_size);
                    self.download_update(info);
                }
            },
            Msg::UpdateProgress(done, total) => {
                if let UpdateState::Downloading(_, d, t) = &mut self.update {
                    *d = done;
                    if total > 0 {
                        *t = total;
                    }
                }
            }
            Msg::UpdateDone(result) => match result {
                Ok(version) => {
                    self.update = UpdateState::Ready(version);
                    platform::notify("RustFin", self.t("update_ready"));
                }
                Err(()) => self.update = UpdateState::Failed,
            },
        }
    }

    fn on_connected(&mut self, session: Session, server_name: String) {
        let friendly = friendly_server_name(&server_name, &session.server_id, &session.server_url);
        let mut session = session;
        session.server_name = friendly.clone();
        self.prefs
            .remember_id(&friendly, &session.server_url, &session.server_id);
        self.prefs.remember_profile(&session);
        backend::save_session(&session);
        backend::save_prefs(&self.prefs);
        self.session = Some(session);
        self.connect_error = None;
        self.pass.clear();
        self.home = HomeData::default();
        self.go(Page::Home);
        self.load_home();
    }

    // --------------------------------------------------------- conexão

    fn discover_servers(&mut self) {
        if self.demo || self.discovering {
            return;
        }
        self.discovering = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let found = discover(Duration::from_secs(3))
                .into_iter()
                .map(|s| ServerRow {
                    name: friendly_server_name(&s.name, &s.id, &s.address),
                    url: s.address,
                    id: s.id,
                    on_network: true,
                })
                .collect();
            let _ = tx.send(Msg::Discovered(found));
        });
    }

    fn auto_connect(&mut self, session: Session) {
        self.generation += 1;
        let generation = self.generation;
        self.connecting = Some(host_of(&session.server_url));
        let candidates = self.prefs.addresses_for(
            &session.server_url,
            &session.server_name,
            &session.server_id,
        );
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            // Queda entre endereços do mesmo servidor, timeout curto.
            let mut last_key = "error_auto_connect";
            for url in candidates {
                let mut client = backend::client_anon(&url, &session.device_id, 4);
                client.set_session(&session.user_id, &session.token);
                match client.public_info() {
                    Ok(info) => {
                        let mut next = session.clone();
                        next.server_url = url;
                        if next.server_id.is_empty() {
                            next.server_id = info.id.clone();
                        }
                        let _ = tx.send(Msg::Connected(generation, Ok((next, info.server_name))));
                        return;
                    }
                    Err(e) => last_key = backend::error_key(&e),
                }
            }
            let _ = last_key;
            let _ = tx.send(Msg::Connected(generation, Err("error_auto_connect".into())));
        });
        self.load_home();
    }

    fn login(&mut self) {
        if self.demo {
            self.exit_demo();
            return;
        }
        let Some(url) = compose_server_url(&self.host, &self.port) else {
            self.connect_error = Some(self.t("error_fill").to_string());
            return;
        };
        if self.user.trim().is_empty() {
            self.connect_error = Some(self.t("error_fill").to_string());
            return;
        }
        self.generation += 1;
        let generation = self.generation;
        self.connect_error = None;
        self.connecting = Some(host_of(&url));
        let candidates = self.prefs.addresses_for(&url, "", "");
        let user = self.user.trim().to_string();
        let pass = self.pass.clone();
        let device = backend::device_id(self.session.as_ref());
        let lang_code = self.lang.code().to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut last_key = "error_network";
            for candidate in candidates {
                let mut client = backend::client_anon(&candidate, &device, 8);
                match client.authenticate(&user, &pass) {
                    Ok(auth) => {
                        let info = client.public_info().ok();
                        let session = Session {
                            server_url: candidate,
                            server_name: info
                                .as_ref()
                                .map(|i| i.server_name.clone())
                                .unwrap_or_default(),
                            server_id: if auth.server_id.is_empty() {
                                info.map(|i| i.id).unwrap_or_default()
                            } else {
                                auth.server_id
                            },
                            user_id: auth.user.id,
                            user_name: auth.user.name,
                            token: auth.access_token,
                            device_id: device.clone(),
                            lang: lang_code.clone(),
                        };
                        let name = session.server_name.clone();
                        let _ = tx.send(Msg::Connected(generation, Ok((session, name))));
                        return;
                    }
                    Err(e) => {
                        last_key = backend::error_key(&e);
                        // Senha errada não cai para outro endereço.
                        if last_key == "error_login" {
                            break;
                        }
                    }
                }
            }
            let _ = tx.send(Msg::Connected(generation, Err(last_key.into())));
        });
    }

    fn quick_connect(&mut self) {
        let Some(url) = compose_server_url(&self.host, &self.port) else {
            self.connect_error = Some(self.t("error_fill").to_string());
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.connect_error = None;
        self.connecting = Some(host_of(&url));
        let device = backend::device_id(self.session.as_ref());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_anon(&url, &device, 8);
            let result = client
                .quick_connect_start()
                .map(|qc| (qc.code, qc.secret))
                .map_err(|e| backend::error_key(&e).to_string());
            // Guarda o endereço para a etapa de autorização.
            if result.is_ok() {
                let _ = std::fs::create_dir_all(backend::data_dir());
                let _ = std::fs::write(backend::data_dir().join("quick-url.txt"), &url);
            }
            let _ = tx.send(Msg::QuickCode(generation, result));
        });
    }

    fn poll_quick_connect(&mut self, generation: u64, secret: String) {
        let device = backend::device_id(self.session.as_ref());
        let lang_code = self.lang.code().to_string();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let url = std::fs::read_to_string(backend::data_dir().join("quick-url.txt"))
                .unwrap_or_default();
            for _ in 0..60 {
                std::thread::sleep(Duration::from_secs(2));
                let mut client = backend::client_anon(&url, &device, 8);
                match client.quick_connect_check(&secret) {
                    Ok(qc) if qc.authenticated => {
                        match client.quick_connect_authenticate(&secret) {
                            Ok(auth) => {
                                let info = client.public_info().ok();
                                let session = Session {
                                    server_url: url.clone(),
                                    server_name: info
                                        .as_ref()
                                        .map(|i| i.server_name.clone())
                                        .unwrap_or_default(),
                                    server_id: auth.server_id,
                                    user_id: auth.user.id,
                                    user_name: auth.user.name,
                                    token: auth.access_token,
                                    device_id: device.clone(),
                                    lang: lang_code.clone(),
                                };
                                let _ = tx.send(Msg::QuickDone(generation, Ok(session)));
                            }
                            Err(e) => {
                                let _ = tx.send(Msg::QuickDone(
                                    generation,
                                    Err(backend::error_key(&e).into()),
                                ));
                            }
                        }
                        return;
                    }
                    Ok(_) => continue,
                    Err(e) => {
                        let _ = tx.send(Msg::QuickDone(
                            generation,
                            Err(backend::error_key(&e).into()),
                        ));
                        return;
                    }
                }
            }
            let _ = tx.send(Msg::QuickDone(generation, Err("error_network".into())));
        });
    }

    fn cancel_connect(&mut self) {
        self.generation += 1;
        self.connecting = None;
        self.quick_code = None;
    }

    fn pick_server(&mut self, row: ServerRow) {
        if let Some((host, port)) = split_server_input(&row.url, 8097) {
            self.host = host;
            self.port = port.to_string();
        }
        // Sessão guardada deste servidor entra direto.
        if let Some(profile) = self
            .prefs
            .profiles
            .iter()
            .find(|p| {
                (!row.id.is_empty() && p.server_id == row.id)
                    || p.server_url.trim_end_matches('/') == row.url.trim_end_matches('/')
            })
            .cloned()
        {
            self.auto_connect(profile);
        }
    }

    fn exit_demo(&mut self) {
        self.demo = false;
        self.session = backend::load_session();
        self.home = HomeData::default();
        self.details = None;
        self.player = None;
        self.page = Page::Connect;
        self.stack = vec![Page::Connect];
        self.page_seq += 1;
        self.discover_servers();
    }

    fn sign_out(&mut self) {
        if let Some(session) = self.session.clone() {
            self.prefs
                .forget_profile(&session.user_id, &session.server_id);
        }
        backend::clear_session();
        backend::save_prefs(&self.prefs);
        self.session = None;
        self.home = HomeData::default();
        self.page = Page::Connect;
        self.stack = vec![Page::Connect];
        self.page_seq += 1;
        self.discover_servers();
    }

    fn switch_profile(&mut self, profile: Session) {
        self.panel = Panel::None;
        if self.demo {
            return;
        }
        self.auto_connect(profile);
        self.go(Page::Home);
    }

    // ------------------------------------------------------------ home

    fn load_home(&mut self) {
        if self.demo {
            self.home = HomeData {
                views: demo::libraries(),
                resume: demo::resume(),
                next_up: demo::next_up(),
                latest: vec![(tr(self.lang, "recently_added").to_string(), demo::latest())],
                loading: false,
                error: false,
                loaded: true,
            };
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.home.loading = true;
        self.home.error = false;
        for kind in 0..3 {
            let session = session.clone();
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let client = backend::client_for(&session);
                let msg = match kind {
                    0 => Msg::HomeViews(client.views().map_err(|_| ())),
                    1 => Msg::HomeResume(client.resume(12).map_err(|_| ())),
                    _ => Msg::HomeNext(client.next_up(12).map_err(|_| ())),
                };
                let _ = tx.send(msg);
            });
        }
    }

    fn load_latest(&mut self, parent_id: String, title: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::HomeLatest(
                title,
                client.latest(&parent_id, 12).map_err(|_| ()),
            ));
        });
    }

    fn open_library(&mut self, id: Option<String>, title: String) {
        self.library_title = title;
        self.library_id = id.clone();
        self.library_error = false;
        self.go(Page::Library);
        if self.demo {
            self.library_items = std::rc::Rc::new(demo::titles());
            self.library_loading = false;
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.library_loading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = match id {
                Some(parent) => client
                    .items(&parent, 0, 500)
                    .map(|r| r.items)
                    .map_err(|_| ()),
                None => client.all_titles(500).map_err(|_| ()),
            };
            let _ = tx.send(Msg::Library(result));
        });
    }

    fn load_favorites(&mut self) {
        self.go(Page::Favorites);
        if self.demo {
            self.favorites_items = std::rc::Rc::new(
                demo::titles()
                    .into_iter()
                    .filter(|i| i.user_data.as_ref().map(|d| d.is_favorite).unwrap_or(false))
                    .collect(),
            );
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.favorites_loading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = client.all_titles(500).map(|items| {
                items
                    .into_iter()
                    .filter(|i| i.user_data.as_ref().map(|d| d.is_favorite).unwrap_or(false))
                    .collect()
            });
            let _ = tx.send(Msg::Favorites(result.map_err(|_| ())));
        });
    }

    fn run_search(&mut self) {
        self.searched_text = self.search_text.clone();
        let term = self.search_text.trim().to_string();
        if term.is_empty() {
            self.search_items.clear();
            self.searching = false;
            return;
        }
        if self.demo {
            self.search_items = demo::search(&term);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.search_seq += 1;
        let seq = self.search_seq;
        self.searching = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::Search(seq, client.search(&term, 60).map_err(|_| ())));
        });
    }

    // ------------------------------------------- música, fotos e afins

    fn open_browse(&mut self, page: Page, browse: Browse, title: String) {
        self.browse_history.clear();
        self.load_browse(page, browse, title, false);
    }

    fn drill_browse(&mut self, browse: Browse, title: String) {
        self.browse_history
            .push((self.browse.clone(), self.browse_title.clone()));
        let page = self.page;
        self.load_browse(page, browse, title, true);
    }

    fn load_browse(&mut self, page: Page, browse: Browse, title: String, _drill: bool) {
        self.browse = browse.clone();
        self.browse_title = title;
        self.browse_error = false;
        self.go(page);
        if self.demo {
            self.browse_items = demo::extras(browse.demo_key());
            self.browse_loading = false;
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.browse_seq += 1;
        let seq = self.browse_seq;
        self.browse_loading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = match &browse {
                Browse::Albums => client.music_albums(None, 0, 500).map(|r| r.items),
                Browse::Artists => client.music_artists(None, 0, 500).map(|r| r.items),
                Browse::Songs => client.songs(None, 0, 500).map(|r| r.items),
                Browse::Photos => client.photos(None, 0, 500).map(|r| r.items),
                Browse::PhotoAlbums => client.photo_albums(None, 0, 500).map(|r| r.items),
                Browse::Collections => client.collections(None, 0, 500).map(|r| r.items),
                Browse::Playlists => client.playlists(None, 0, 500).map(|r| r.items),
                Browse::AlbumTracks(id) => client.album_tracks(id),
                Browse::ArtistMix(id) => client.instant_mix(id, 100),
                Browse::PlaylistItems(id) => client.playlist_items(id, 0, 500).map(|r| r.items),
                Browse::CollectionItems(id) => client.items(id, 0, 500).map(|r| r.items),
                Browse::PhotoAlbumItems(id) => client.photos(Some(id), 0, 500).map(|r| r.items),
            };
            let _ = tx.send(Msg::Browse(seq, result.map_err(|_| ())));
        });
    }

    fn playable_items(items: &[Item]) -> Vec<Item> {
        items
            .iter()
            .filter(|item| {
                matches!(
                    item.item_type.as_str(),
                    "Audio" | "Movie" | "Episode" | "MusicVideo" | "Video"
                )
            })
            .cloned()
            .collect()
    }

    /// Tocar tudo ou aleatório a partir da lista atual.
    fn play_all(&mut self, shuffled: bool) {
        let items = Self::playable_items(&self.browse_items);
        if items.is_empty() {
            let text = self
                .x(
                    "Nada tocável nesta lista.",
                    "Nothing playable in this list.",
                    "Nada reproducible en esta lista.",
                )
                .to_string();
            self.notice(text);
            return;
        }
        self.start_queue(items, 0, shuffled);
    }

    fn start_queue(&mut self, items: Vec<Item>, start: usize, shuffled: bool) {
        if items.is_empty() {
            return;
        }
        let repeat = self.queue.repeat;
        self.queue = PlayQueue::new(items, start);
        self.queue.repeat = repeat;
        if shuffled {
            self.queue.set_shuffle(true, seed_now());
        }
        if let Some(item) = self.queue.current().cloned() {
            self.play_queue_item(item);
        }
    }

    fn play_queue_item(&mut self, item: Item) {
        if item.item_type == "Audio" {
            self.play_audio(item);
        } else {
            self.play_item(item, false);
        }
    }

    fn queue_advance(&mut self) {
        if self.queue.repeat == RepeatMode::One {
            if let Some(player) = self.player.as_mut() {
                player.position = 0.0;
                player.playing = true;
                if let Some(engine) = player.mpv.as_ref() {
                    engine.seek_absolute(0.0);
                    engine.pause(false);
                }
            }
            return;
        }
        match self.queue.next().cloned() {
            Some(item) => self.play_queue_item(item),
            None => {
                if let Some(player) = self.player.as_mut() {
                    player.playing = false;
                }
            }
        }
    }

    /// Próximo episódio automático ao fim de um episódio sem
    /// próximo na fila. Devolve true quando o pedido saiu, uma
    /// vez só por episódio: a guarda segura os ticks seguintes e
    /// a resposta velha é descartada se a pessoa já saiu do
    /// player ou mudou de item.
    fn request_next_episode(&mut self) -> bool {
        if !self.prefs.autoplay_next || self.demo {
            return false;
        }
        let Some(player) = self.player.as_ref() else {
            return false;
        };
        if player.item_type != "Episode" || player.offline_file.is_some() {
            return false;
        }
        let Some(series_id) = player.series_id.clone().filter(|id| !id.is_empty()) else {
            return false;
        };
        let current_id = player.item_id.clone();
        if self.autoplay_requested_for.as_deref() == Some(current_id.as_str()) {
            if let Some(player) = self.player.as_mut() {
                player.playing = false;
            }
            return true;
        }
        let Some(session) = self.session.clone() else {
            return false;
        };
        self.autoplay_requested_for = Some(current_id.clone());
        if let Some(player) = self.player.as_mut() {
            player.playing = false;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let next = client.episodes(&series_id, None).ok().and_then(|episodes| {
                let current = episodes
                    .iter()
                    .find(|item| item.id == current_id)
                    .cloned()
                    .unwrap_or_else(|| Item {
                        id: current_id.clone(),
                        item_type: "Episode".into(),
                        ..Default::default()
                    });
                next_episode(&current, &episodes)
            });
            let _ = tx.send(Msg::NextEpisode(current_id, next));
        });
        true
    }

    fn queue_step(&mut self, forward: bool) {
        let item = if forward {
            // Passo manual ignora repetir uma, senão o botão de
            // próxima faixa nunca sai da faixa atual.
            let repeat = self.queue.repeat;
            if repeat == RepeatMode::One {
                self.queue.repeat = RepeatMode::Off;
            }
            let next = self.queue.next().cloned();
            self.queue.repeat = repeat;
            next
        } else {
            self.queue.previous().cloned()
        };
        if let Some(item) = item {
            self.play_queue_item(item);
        }
    }

    fn add_to_queue(&mut self, items: Vec<Item>) {
        let count = items.len();
        for item in items {
            self.queue.push(item);
        }
        let text = match self.lang {
            Lang::Pt => format!("{count} item(ns) na fila."),
            Lang::En => format!("{count} item(s) in the queue."),
            Lang::Es => format!("{count} elemento(s) en la cola."),
        };
        self.notice(text);
    }

    fn open_photo(&mut self, items: Vec<Item>, index: usize) {
        self.photo_items = items;
        self.photo_index = index.min(self.photo_items.len().saturating_sub(1));
        self.go(Page::Photo);
    }

    fn photo_step(&mut self, forward: bool) {
        if self.photo_items.is_empty() {
            return;
        }
        let len = self.photo_items.len();
        self.photo_index = if forward {
            (self.photo_index + 1) % len
        } else {
            (self.photo_index + len - 1) % len
        };
    }

    // ------------------------------------------------ aparelhos e SyncPlay

    fn load_devices(&mut self) {
        self.go(Page::Devices);
        if self.demo {
            self.sessions = vec![RemoteSession {
                id: "demo-session".into(),
                device_name: Some("TV da sala".into()),
                client: Some("RustFin".into()),
                is_active: true,
                supports_media_control: true,
                supports_remote_control: true,
                now_playing_item: demo::titles().into_iter().next(),
                play_state: Some(rustfin_core::PlayerState {
                    position_ticks: Some(18_000_000_000),
                    can_seek: true,
                    is_paused: false,
                    is_muted: false,
                    volume_level: Some(60),
                    ..Default::default()
                }),
                ..Default::default()
            }];
            self.sync_groups = vec![SyncPlayGroup {
                group_id: "demo-group".into(),
                group_name: "Cinema".into(),
                state: "Idle".into(),
                participants: vec!["Demo".into()],
                last_updated_at: None,
            }];
            self.devices_loading = false;
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.devices_loading = true;
        self.devices_error = false;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = match (client.remote_sessions(), client.syncplay_groups()) {
                (Ok(sessions), Ok(groups)) => Ok((sessions, groups)),
                (Ok(sessions), Err(_)) => Ok((sessions, Vec::new())),
                _ => Err(()),
            };
            let _ = tx.send(Msg::Devices(result));
        });
    }

    fn device_action(
        &mut self,
        done: String,
        action: impl FnOnce(&Client<HttpTransport>) -> rustfin_core::Result<()> + Send + 'static,
    ) {
        if self.demo {
            self.notice(done);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::DeviceAction(
                action(&client).map(|_| done).map_err(|_| ()),
            ));
        });
    }

    fn remote_command(&mut self, session_id: String, command: PlaystateCommand) {
        let done = self
            .x("Comando enviado.", "Command sent.", "Comando enviado.")
            .to_string();
        self.device_action(done, move |client| {
            client.remote_playstate(&session_id, command, None)
        });
    }

    fn play_on_device(&mut self, session_id: String) {
        let item = self
            .pending_remote_item
            .clone()
            .or_else(|| self.details.clone())
            .or_else(|| self.queue.current().cloned());
        let Some(item) = item else {
            let text = self
                .x(
                    "Abra um título ou monte uma fila antes de tocar em outro aparelho.",
                    "Open a title or build a queue before playing on another device.",
                    "Abre un título o arma una cola antes de reproducir en otro dispositivo.",
                )
                .to_string();
            self.notice(text);
            return;
        };
        let ids: Vec<String> = if self.pending_remote_item.is_none() && !self.queue.is_empty() {
            self.queue.items().iter().map(|i| i.id.clone()).collect()
        } else {
            vec![item.id.clone()]
        };
        let done = self
            .x(
                "Reprodução enviada ao aparelho.",
                "Playback sent to the device.",
                "Reproducción enviada al dispositivo.",
            )
            .to_string();
        self.device_action(done, move |client| {
            let refs: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
            client.remote_play(&session_id, &refs, RemotePlayCommand::PlayNow, None)
        });
    }

    // ------------------------------------------------ legendas remotas

    fn subtitle_language(&self) -> String {
        let pref = self.prefs.subtitle_lang.trim();
        if pref.len() == 3 && pref != "off" {
            return pref.to_string();
        }
        match self.lang {
            Lang::Pt => "por".into(),
            Lang::En => "eng".into(),
            Lang::Es => "spa".into(),
        }
    }

    /// Rebusca os arquivos de legenda no servidor e atualiza a
    /// lista do painel, para legenda que apareceu depois que o
    /// filme começou entrar sem sair do player. É só leitura do
    /// item: não renegocia a reprodução, não mexe no mpv e mantém
    /// posição e pausa, tocando ou pausado.
    fn refresh_subtitle_tracks(&mut self) {
        if self.subtitle_refresh_loading {
            return;
        }
        let item_id = self
            .player
            .as_ref()
            .filter(|p| p.offline_file.is_none())
            .map(|p| p.item_id.clone())
            .or_else(|| self.details.as_ref().map(|d| d.id.clone()));
        let Some(item_id) = item_id else {
            return;
        };
        if self.demo {
            let total = self
                .player
                .as_ref()
                .and_then(|p| p.source.as_ref())
                .or_else(|| self.details.as_ref().and_then(|d| d.media_sources.first()))
                .map(|source| source.streams_of("Subtitle").len())
                .unwrap_or(0);
            let text = subtitle_refresh_notice(
                self.lang,
                SubtitleRefreshOutcome {
                    total,
                    added: 0,
                    removed: 0,
                },
            );
            self.notice(text);
            return;
        }
        let Some(session) = self.session.clone() else {
            let text = self
                .x(
                    "Não foi possível atualizar os arquivos de legenda. A lista anterior foi mantida.",
                    "Could not refresh the subtitle files. The previous list was kept.",
                    "No se pudieron actualizar los archivos de subtítulos. Se mantuvo la lista anterior.",
                )
                .to_string();
            self.notice(text);
            return;
        };
        self.subtitle_refresh_loading = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = client
                .item(&item_id)
                .map(|item| item.media_sources)
                .map_err(|_| ());
            let _ = tx.send(Msg::SubtitleTracksRefreshed(item_id, result));
        });
    }

    fn search_remote_subtitles(&mut self) {
        let item_id = self
            .player
            .as_ref()
            .map(|p| p.item_id.clone())
            .or_else(|| self.details.as_ref().map(|d| d.id.clone()));
        let Some(item_id) = item_id else {
            return;
        };
        self.remote_subs_loading = true;
        self.remote_subs_searched = false;
        if self.demo {
            self.remote_subs = vec![RemoteSubtitle {
                id: Some("demo-sub".into()),
                name: Some("Maré Alta".into()),
                provider_name: Some("Demo".into()),
                language: Some(self.subtitle_language()),
                format: Some("srt".into()),
                is_hash_match: Some(true),
                ..Default::default()
            }];
            self.remote_subs_loading = false;
            self.remote_subs_searched = true;
            return;
        }
        let Some(session) = self.session.clone() else {
            self.remote_subs_loading = false;
            return;
        };
        let language = self.subtitle_language();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::RemoteSubtitles(
                client
                    .search_remote_subtitles(&item_id, &language)
                    .map_err(|_| ()),
            ));
        });
    }

    fn download_remote_subtitle(&mut self, subtitle_id: String) {
        let item_id = self
            .player
            .as_ref()
            .map(|p| p.item_id.clone())
            .or_else(|| self.details.as_ref().map(|d| d.id.clone()));
        let Some(item_id) = item_id else {
            return;
        };
        if self.demo {
            let _ = self.tx.send(Msg::RemoteSubtitleDownloaded(item_id, Ok(())));
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = client
                .download_remote_subtitle(&item_id, &subtitle_id)
                .map_err(|_| ());
            let _ = tx.send(Msg::RemoteSubtitleDownloaded(item_id, result));
        });
    }

    fn apply_subtitle_style(&mut self) {
        self.subtitle_style = self.subtitle_style.clone().sanitized();
        if !self.demo {
            backend::save_subtitle_style(&self.subtitle_style);
        }
        if let Some(player) = self.player.as_ref() {
            if let Some(engine) = player.mpv.as_ref() {
                engine.set_subtitle_style(
                    self.subtitle_style.scale,
                    &self.subtitle_style.color,
                    self.subtitle_style.delay_seconds,
                );
            }
        }
    }

    // -------------------------------------------------------- detalhes

    fn open_details(&mut self, id: String) {
        self.details_error = false;
        self.similar_items = std::rc::Rc::new(Vec::new());
        self.similar_for = id.clone();
        self.seasons.clear();
        self.episodes.clear();
        self.season_index = 0;
        self.go(Page::Details);
        if self.demo {
            let item = demo::details(&id);
            self.apply_details(item);
            return;
        }
        // Título do cartão aparece na hora; o resto chega por trás.
        if self.details.as_ref().map(|d| &d.id) != Some(&id) {
            self.details = Some(Item {
                id: id.clone(),
                ..Default::default()
            });
        }
        self.details_loading = true;
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::Details(id.clone(), client.item(&id).map_err(|_| ())));
        });
    }

    fn apply_details(&mut self, item: Item) {
        // Faixas padrão dos Ajustes e do servidor.
        let source = item.media_sources.first();
        self.audio_index = source.and_then(|s| s.default_audio_stream_index);
        self.subtitle_index = if self.prefs.subtitle_lang == "off" {
            None
        } else {
            source.and_then(|s| s.default_subtitle_stream_index)
        };
        if let Some(source) = source {
            let pick = |kind: &str, code: &str| -> Option<i64> {
                if code.is_empty() {
                    return None;
                }
                source
                    .media_streams
                    .iter()
                    .find(|s| {
                        s.stream_type.eq_ignore_ascii_case(kind)
                            && s.language
                                .as_deref()
                                .map(|l| l.eq_ignore_ascii_case(code))
                                .unwrap_or(false)
                    })
                    .map(|s| s.index)
            };
            if let Some(index) = pick("Audio", &self.prefs.audio_lang.clone()) {
                self.audio_index = Some(index);
            }
            if let Some(index) = pick("Subtitle", &self.prefs.subtitle_lang.clone()) {
                self.subtitle_index = Some(index);
            }
        }
        let is_series = item.item_type == "Series";
        let id = item.id.clone();
        // Títulos parecidos em thread, sem travar a tela: o
        // resultado só entra se os detalhes ainda forem deste
        // título quando ele chegar.
        if matches!(item.item_type.as_str(), "Movie" | "Series") {
            if self.similar_for != id {
                self.similar_items = std::rc::Rc::new(Vec::new());
                self.similar_for = id.clone();
            }
            if self.demo {
                self.similar_items = std::rc::Rc::new(similar_items(&item, &demo::titles(), 12));
            } else if let Some(session) = self.session.clone() {
                let target = item.clone();
                let target_id = id.clone();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let client = backend::client_for(&session);
                    let similar = client
                        .all_titles(500)
                        .map(|candidates| similar_items(&target, &candidates, 12))
                        .unwrap_or_default();
                    let _ = tx.send(Msg::Similar(target_id, similar));
                });
            }
        }
        self.details = Some(item);
        self.details_loading = false;
        if is_series {
            if self.demo {
                self.seasons = demo::seasons(&id);
                self.load_episodes();
            } else if let Some(session) = self.session.clone() {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let client = backend::client_for(&session);
                    let _ = tx.send(Msg::Seasons(client.seasons(&id).map_err(|_| ())));
                });
            }
        }
    }

    fn load_episodes(&mut self) {
        let Some(details) = self.details.clone() else {
            return;
        };
        let season = self.seasons.get(self.season_index).cloned();
        if self.demo {
            let number = season.as_ref().and_then(|s| s.index_number).unwrap_or(1);
            self.episodes = demo::episodes(&details.id, number);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ = tx.send(Msg::Episodes(
                client
                    .episodes(&details.id, season.as_ref().map(|s| s.id.as_str()))
                    .map_err(|_| ()),
            ));
        });
    }

    fn toggle_favorite(&mut self) {
        let Some(item) = self.details.clone() else {
            return;
        };
        let current = item
            .user_data
            .as_ref()
            .map(|d| d.is_favorite)
            .unwrap_or(false);
        if let Some(details) = self.details.as_mut() {
            let data = details.user_data.get_or_insert_with(Default::default);
            data.is_favorite = !current;
        }
        if !self.demo {
            if let Some(session) = self.session.clone() {
                std::thread::spawn(move || {
                    let client = backend::client_for(&session);
                    let _ = client.set_favorite(&item.id, !current);
                });
            }
        }
    }

    fn toggle_watched(&mut self) {
        let Some(item) = self.details.clone() else {
            return;
        };
        let current = item.user_data.as_ref().map(|d| d.played).unwrap_or(false);
        if let Some(details) = self.details.as_mut() {
            let data = details.user_data.get_or_insert_with(Default::default);
            data.played = !current;
        }
        if !self.demo {
            if let Some(session) = self.session.clone() {
                std::thread::spawn(move || {
                    let client = backend::client_for(&session);
                    let _ = client.set_played(&item.id, !current);
                });
            }
        }
    }
}

impl RustFin {
    // ---------------------------------------------------------- player

    fn start_demo_player(&mut self, item: Item) {
        let duration = item.run_time_ticks.unwrap_or(67_200_000_000) as f64 / 10_000_000.0;
        let position = item
            .user_data
            .as_ref()
            .map(|d| d.playback_position_ticks as f64 / 10_000_000.0)
            .unwrap_or(0.0);
        self.player = Some(PlayerState {
            item_id: item.id.clone(),
            item_type: item.item_type.clone(),
            series_id: item.series_id.clone(),
            title: item.name.clone(),
            subtitle: item
                .artist_label()
                .or_else(|| item.production_year.map(|y| y.to_string()))
                .unwrap_or_default(),
            demo: true,
            offline_file: None,
            mpv: None,
            position,
            duration,
            buffered: (position + duration * 0.18).min(duration),
            playing: true,
            muted: false,
            speed: 1.0,
            quality: self.prefs.quality.min(QUALITIES.len() - 1),
            audio_index: self.audio_index,
            subtitle_index: self.subtitle_index,
            source: item.media_sources.first().cloned(),
            play_session: String::new(),
            method: "DirectPlay".into(),
            error: None,
            buffering: false,
            segments: demo_segments(duration),
            dismissed_segment: None,
            trickplay: None,
            audio_only: item.item_type == "Audio",
            subtitle_off_explicit: self.subtitle_off_explicit,
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.player_controls_visible = true;
        self.page = Page::Player;
        if self.stack.last() != Some(&Page::Player) {
            self.stack.push(Page::Player);
        }
        self.page_seq += 1;
    }

    fn play_item(&mut self, item: Item, from_start: bool) {
        self.autoplay_requested_for = None;
        if item.item_type == "Series" {
            self.open_details(item.id.clone());
            return;
        }
        if self.demo {
            let mut item = demo::details(&item.id);
            if from_start {
                if let Some(data) = item.user_data.as_mut() {
                    data.playback_position_ticks = 0;
                }
            }
            self.details = Some(item.clone());
            self.start_demo_player(item);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let quality = self.prefs.quality.min(QUALITIES.len() - 1);
        self.player = Some(PlayerState {
            item_id: item.id.clone(),
            item_type: item.item_type.clone(),
            series_id: item.series_id.clone(),
            title: item.name.clone(),
            subtitle: String::new(),
            demo: false,
            offline_file: None,
            mpv: None,
            position: 0.0,
            duration: item.run_time_ticks.unwrap_or(0) as f64 / 10_000_000.0,
            buffered: 0.0,
            playing: false,
            muted: false,
            speed: 1.0,
            quality,
            audio_index: self.audio_index,
            subtitle_index: self.subtitle_index,
            source: None,
            play_session: String::new(),
            method: String::new(),
            error: None,
            buffering: true,
            segments: Vec::new(),
            dismissed_segment: None,
            trickplay: None,
            audio_only: item.item_type == "Audio",
            subtitle_off_explicit: self.subtitle_off_explicit,
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.go(Page::Player);
        self.negotiate(session, item.id.clone(), quality, from_start, None);
    }

    /// Música toca pelo endereço direto de áudio do núcleo, no
    /// mesmo player e na mesma fila das listas.
    fn play_audio(&mut self, item: Item) {
        if self.demo {
            let mut demo_item = item.clone();
            if demo_item.media_sources.is_empty() {
                demo_item.media_sources = demo::details("demo-mare").media_sources;
            }
            self.start_demo_player(demo_item);
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let client = backend::client_for(&session);
        let url = client.audio_stream_url(&item.id, None);
        let subtitle = item
            .artist_label()
            .or_else(|| item.album.clone())
            .unwrap_or_default();
        self.player = Some(PlayerState {
            item_id: item.id.clone(),
            item_type: item.item_type.clone(),
            series_id: item.series_id.clone(),
            title: item.name.clone(),
            subtitle,
            demo: false,
            offline_file: None,
            mpv: None,
            position: 0.0,
            duration: item.run_time_ticks.unwrap_or(0) as f64 / 10_000_000.0,
            buffered: 0.0,
            playing: false,
            muted: false,
            speed: 1.0,
            quality: self.prefs.quality.min(QUALITIES.len() - 1),
            audio_index: None,
            subtitle_index: None,
            source: None,
            play_session: String::new(),
            method: "DirectPlay".into(),
            error: None,
            buffering: true,
            segments: Vec::new(),
            dismissed_segment: None,
            trickplay: None,
            audio_only: true,
            subtitle_off_explicit: true,
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.go(Page::Player);
        self.launch_mpv(url, 0.0, None);
    }

    fn skip_segment(&mut self) {
        let target = self.player.as_ref().and_then(|player| {
            active_segment(&player.segments, (player.position * 10_000_000.0) as i64)
                .map(|segment| segment.skip_target_ticks() as f64 / 10_000_000.0)
        });
        if let Some(target) = target {
            if let Some(player) = self.player.as_mut() {
                player.position = target;
                player.dismissed_segment = None;
                if let Some(engine) = player.mpv.as_ref() {
                    engine.seek_absolute(target);
                }
            }
            self.player_report(true);
        }
    }

    /// Negocia PlaybackInfo com bitrate da qualidade e faixas
    /// escolhidas. Trocar qualidade no player renegocia daqui.
    fn negotiate(
        &mut self,
        session: Session,
        item_id: String,
        quality: usize,
        from_start: bool,
        resume_at: Option<f64>,
    ) {
        let audio_index = self.player.as_ref().and_then(|p| p.audio_index);
        let subtitle_index = self.player.as_ref().and_then(|p| p.subtitle_index);
        let subtitle_off_explicit = self
            .player
            .as_ref()
            .map(|p| p.subtitle_off_explicit)
            .unwrap_or(false);
        let audio_lang = self.prefs.audio_lang.clone();
        let subtitle_lang = self.prefs.subtitle_lang.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let item = client.item(&item_id).unwrap_or_default();
            let start_ticks = if from_start {
                0
            } else if let Some(at) = resume_at {
                (at * 10_000_000.0) as i64
            } else {
                item.user_data
                    .as_ref()
                    .map(|d| d.playback_position_ticks)
                    .unwrap_or(0)
            };
            let pick = |kind: &str, code: &str| -> Option<i64> {
                if code.is_empty() {
                    return None;
                }
                item.media_sources.first().and_then(|source| {
                    source
                        .media_streams
                        .iter()
                        .find(|s| {
                            s.stream_type.eq_ignore_ascii_case(kind)
                                && s.language
                                    .as_deref()
                                    .map(|l| l.eq_ignore_ascii_case(code))
                                    .unwrap_or(false)
                        })
                        .map(|s| s.index)
                })
            };
            let audio_index = audio_index.or_else(|| pick("Audio", &audio_lang));
            let subtitle_off = subtitle_lang == "off" || subtitle_off_explicit;
            let subtitle_index = if subtitle_off {
                None
            } else {
                subtitle_index.or_else(|| pick("Subtitle", &subtitle_lang))
            };
            // Fonte conhecida e legenda desligada explícita, igual
            // às outras telas: sem isso o servidor escolhe sozinho.
            let known_source_id = item
                .media_sources
                .first()
                .map(|source| source.id.clone())
                .filter(|id| !id.is_empty());
            let negotiated_subtitle = if subtitle_off {
                Some(-1)
            } else {
                subtitle_index
            };
            let bitrate = QUALITIES.get(quality).and_then(|q| q.0);
            match client.playback_info_source(
                &item_id,
                known_source_id.as_deref(),
                bitrate,
                audio_index,
                negotiated_subtitle,
                start_ticks,
            ) {
                Ok(info) => {
                    let Some(source) = info.media_sources.first().cloned() else {
                        let _ = tx.send(Msg::PlaybackFailed("error_playback".into()));
                        return;
                    };
                    let Some(url) = client.stream_url(&item_id, &source) else {
                        let _ = tx.send(Msg::PlaybackFailed("error_playback".into()));
                        return;
                    };
                    let method = if source.supports_direct_play {
                        "DirectPlay"
                    } else if source.supports_direct_stream {
                        "DirectStream"
                    } else {
                        "Transcode"
                    }
                    .to_string();
                    let subtitle_url = subtitle_index.and_then(|index| {
                        source
                            .media_streams
                            .iter()
                            .find(|s| s.index == index && s.is_external_delivery())
                            .map(|stream| client.subtitle_url_for_stream(&item_id, &source, stream))
                    });
                    // Segmentos e trickplay são opcionais no
                    // servidor: falha aqui não impede tocar.
                    let segments = client.media_segments(&item_id, &[]).unwrap_or_default();
                    let trickplay = item.trickplay_for(Some(&source.id), 320).cloned();
                    let _ = tx.send(Msg::PlaybackReady(Box::new(PlaybackReady {
                        item,
                        segments,
                        trickplay,
                        url,
                        source,
                        play_session: info.play_session_id,
                        method,
                        start_seconds: start_ticks as f64 / 10_000_000.0,
                        audio_index,
                        subtitle_index,
                        subtitle_url,
                    })));
                }
                Err(_) => {
                    let _ = tx.send(Msg::PlaybackFailed("error_playback".into()));
                }
            }
        });
    }

    fn on_playback_ready(&mut self, ready: PlaybackReady) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        player.title = if ready.item.name.is_empty() {
            player.title.clone()
        } else {
            ready.item.name.clone()
        };
        player.subtitle = match (
            &ready.item.series_name,
            ready.item.parent_index_number,
            ready.item.index_number,
        ) {
            (Some(series), Some(season), Some(episode)) => {
                format!("{series} · T{season}:E{episode}")
            }
            _ => ready
                .item
                .production_year
                .map(|y| y.to_string())
                .unwrap_or_default(),
        };
        if !ready.item.item_type.is_empty() {
            player.item_type = ready.item.item_type.clone();
        }
        if ready.item.series_id.is_some() {
            player.series_id = ready.item.series_id.clone();
        }
        player.source = Some(ready.source.clone());
        player.play_session = ready.play_session.clone();
        player.method = ready.method.clone();
        player.audio_index = ready.audio_index;
        player.subtitle_index = ready.subtitle_index;
        player.position = ready.start_seconds;
        player.duration = ready
            .source
            .run_time_ticks
            .or(ready.item.run_time_ticks)
            .map(|t| t as f64 / 10_000_000.0)
            .unwrap_or(0.0);
        player.buffering = false;
        player.error = None;
        player.segments = ready.segments.clone();
        player.trickplay = ready.trickplay.clone();
        player.dismissed_segment = None;
        // Relatório de início ao servidor.
        if let Some(session) = self.session.clone() {
            let (item_id, source_id, play_session, method, ticks) = (
                player.item_id.clone(),
                ready.source.id.clone(),
                ready.play_session.clone(),
                ready.method.clone(),
                (ready.start_seconds * 10_000_000.0) as i64,
            );
            std::thread::spawn(move || {
                let client = backend::client_for(&session);
                let _ = client.report_started(&item_id, &source_id, &play_session, ticks, &method);
            });
        }
        self.launch_mpv(ready.url, ready.start_seconds, ready.subtitle_url);
    }

    fn video_rect(&self) -> (i32, i32, i32, i32) {
        let (w, h) = self.viewport;
        let panel_w = if self.panel != Panel::None && self.page == Page::Player {
            320.0
        } else {
            0.0
        };
        if self.page == Page::Player && !self.player_controls_visible {
            return (0, 0, (w - panel_w).max(1.0) as i32, h.max(1.0) as i32);
        }
        (
            0,
            64,
            (w - panel_w).max(1.0) as i32,
            (h - 64.0 - 118.0).max(1.0) as i32,
        )
    }

    fn launch_mpv(&mut self, url: String, start_seconds: f64, subtitle_url: Option<String>) {
        let (x, y, w, h) = self.video_rect();
        let wid = platform::video_wid(x, y, w, h);
        let offline = self
            .player
            .as_ref()
            .map(|player| player.offline_file.is_some())
            .unwrap_or(false);
        let proxy = if offline {
            None
        } else {
            backend::player_proxy(&url)
        };
        match mpv::Mpv::new_with_proxy(wid, proxy.as_deref()) {
            Ok(engine) => {
                let load_error = engine.load(&url, start_seconds).err();
                let load_message = self.t("error_playback").to_string();
                if let Some(subtitle) = subtitle_url {
                    engine.add_subtitle(&subtitle);
                }
                if let Some(player) = self.player.as_mut() {
                    player.mpv = Some(engine);
                    player.playing = load_error.is_none();
                    player.buffering = load_error.is_none();
                    player.error = load_error.map(|_| load_message);
                    Self::apply_tracks(player);
                    if let Some(engine) = player.mpv.as_ref() {
                        engine.set_subtitle_style(
                            self.subtitle_style.scale,
                            &self.subtitle_style.color,
                            self.subtitle_style.delay_seconds,
                        );
                    }
                }
            }
            Err(_) => {
                platform::destroy_video();
                let message = format!("{}. {}", self.t("mpv_missing"), self.t("mpv_missing_hint"));
                if let Some(player) = self.player.as_mut() {
                    player.buffering = false;
                    player.error = Some(message);
                }
            }
        }
    }

    fn apply_tracks(player: &PlayerState) {
        let (Some(engine), Some(source)) = (player.mpv.as_ref(), player.source.as_ref()) else {
            return;
        };
        let order = |kind: &str, index: Option<i64>| -> Option<usize> {
            let index = index?;
            source
                .streams_of(kind)
                .iter()
                .position(|s| s.index == index)
        };
        engine.set_audio_track(order("Audio", player.audio_index));
        engine.set_subtitle_track(embedded_subtitle_order(source, player.subtitle_index));
        engine.set_speed(player.speed);
        engine.set_mute(player.muted);
    }

    fn sync_video_child(&self) {
        if self
            .player
            .as_ref()
            .map(|p| p.mpv.is_some())
            .unwrap_or(false)
        {
            let (x, y, w, h) = self.video_rect();
            platform::move_video(x, y, w, h, self.page == Page::Player);
        }
    }

    fn player_toggle(&mut self) {
        if let Some(player) = self.player.as_mut() {
            player.playing = !player.playing;
            if let Some(engine) = player.mpv.as_ref() {
                engine.pause(!player.playing);
            }
        }
        self.player_report(true);
    }

    fn player_seek(&mut self, delta: f64) {
        if let Some(player) = self.player.as_mut() {
            player.position = (player.position + delta).clamp(0.0, player.duration.max(0.0));
            if let Some(engine) = player.mpv.as_ref() {
                engine.seek_relative(delta);
            }
        }
    }

    fn player_seek_to(&mut self, fraction: f64) {
        if let Some(player) = self.player.as_mut() {
            if player.duration <= 0.0 {
                return;
            }
            player.position = player.duration * fraction.clamp(0.0, 1.0);
            let target = player.position;
            if let Some(engine) = player.mpv.as_ref() {
                engine.seek_absolute(target);
            }
        }
        self.player_report(true);
    }

    fn player_report_if_due(&mut self) {
        let due = self
            .player
            .as_ref()
            .map(|p| p.last_report.elapsed() > Duration::from_secs(10))
            .unwrap_or(false);
        if due {
            self.player_report(false);
        }
    }

    fn player_report(&mut self, force: bool) {
        let Some(player) = self.player.as_mut() else {
            return;
        };
        player.last_report = Instant::now();
        if player.demo {
            return;
        }
        // Posição do baixado fica guardada para continuar offline.
        if player.offline_file.is_some() {
            let (id, pos, dur) = (
                player.item_id.clone(),
                (player.position * 1000.0) as i64,
                (player.duration * 1000.0) as i64,
            );
            if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == id) {
                entry.position_ms = pos;
                entry.duration_ms = dur;
            }
            if force && !self.demo {
                backend::save_downloads(&self.downloads);
            }
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let (item_id, source_id, play_session, method, ticks, paused) = (
            player.item_id.clone(),
            player
                .source
                .as_ref()
                .map(|s| s.id.clone())
                .unwrap_or_default(),
            player.play_session.clone(),
            player.method.clone(),
            (player.position * 10_000_000.0) as i64,
            !player.playing,
        );
        if source_id.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let _ =
                client.report_playing(&item_id, &source_id, &play_session, ticks, paused, &method);
        });
    }

    fn stop_player(&mut self, report: bool) {
        self.panel = Panel::None;
        if self.is_fullscreen {
            self.pending_fullscreen = true;
        }
        if let Some(player) = self.player.take() {
            if report && !player.demo && player.offline_file.is_none() {
                if let Some(session) = self.session.clone() {
                    let source_id = player
                        .source
                        .as_ref()
                        .map(|s| s.id.clone())
                        .unwrap_or_default();
                    let ticks = (player.position * 10_000_000.0) as i64;
                    let (item_id, play_session) =
                        (player.item_id.clone(), player.play_session.clone());
                    if !source_id.is_empty() {
                        std::thread::spawn(move || {
                            let client = backend::client_for(&session);
                            let _ =
                                client.report_stopped(&item_id, &source_id, &play_session, ticks);
                        });
                    }
                }
            }
            if player.offline_file.is_some() {
                if let Some(entry) = self
                    .downloads
                    .iter_mut()
                    .find(|e| e.item_id == player.item_id)
                {
                    entry.position_ms = (player.position * 1000.0) as i64;
                    entry.duration_ms = (player.duration * 1000.0) as i64;
                }
                if !self.demo {
                    backend::save_downloads(&self.downloads);
                }
            }
            if let Some(engine) = player.mpv.as_ref() {
                engine.stop();
            }
            drop(player);
        }
        platform::destroy_video();
    }

    fn retry_player(&mut self) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        let item_id = player.item_id.clone();
        let quality = player.quality;
        let position = player.position;
        if let Some(player) = self.player.as_mut() {
            player.error = None;
            player.buffering = true;
        }
        if self.demo {
            return;
        }
        if let Some(session) = self.session.clone() {
            self.negotiate(session, item_id, quality, false, Some(position));
        }
    }

    fn set_quality(&mut self, index: usize) {
        self.panel = Panel::None;
        let Some(player) = self.player.as_mut() else {
            return;
        };
        player.quality = index;
        let (item_id, position) = (player.item_id.clone(), player.position);
        if player.demo {
            return;
        }
        player.buffering = true;
        if let Some(session) = self.session.clone() {
            // Renegocia PlaybackInfo com o bitrate novo, na posição.
            self.negotiate(session, item_id, index, false, Some(position));
        }
    }

    // ------------------------------------------------------- downloads

    fn start_download(&mut self, item: Item) {
        if self
            .downloads
            .iter()
            .any(|e| e.item_id == item.id && e.is_done())
        {
            self.notice(self.t("downloaded").to_string());
            return;
        }
        let subtitle = match (item.production_year, &item.series_name) {
            (_, Some(series)) => series.clone(),
            (Some(year), _) => year.to_string(),
            _ => String::new(),
        };
        if !self.downloads.iter().any(|e| e.item_id == item.id) {
            self.downloads.insert(
                0,
                DownloadEntry {
                    item_id: item.id.clone(),
                    title: item.name.clone(),
                    subtitle,
                    file_name: format!("{}.mkv", sanitize(&item.id)),
                    status: DownloadStatus::Queued,
                    duration_ms: item.run_time_ticks.unwrap_or(0) / 10_000,
                    ..Default::default()
                },
            );
        }
        if self.demo {
            if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == item.id) {
                entry.status = DownloadStatus::Downloading;
                entry.total_bytes = 2_000_000_000;
                entry.done_bytes = 400_000_000;
            }
            self.notice(self.t("downloading").to_string());
            return;
        }
        if !self.demo {
            backend::save_downloads(&self.downloads);
        }
        self.run_download(item.id.clone());
        self.notice(self.t("downloading").to_string());
    }

    fn run_download(&mut self, item_id: String) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let Some(entry) = self
            .downloads
            .iter()
            .find(|e| e.item_id == item_id)
            .cloned()
        else {
            return;
        };
        let control = Arc::new(AtomicU8::new(backend::DL_RUN));
        self.dl_controls.insert(item_id.clone(), control.clone());
        if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == item_id) {
            entry.status = DownloadStatus::Downloading;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            // Download honesto é arquivo direto; transcode HLS não
            // vira download, igual ao Android.
            let info = client.playback_info(&item_id, None, None, None, 0);
            let url = info.ok().and_then(|info| {
                let source = info.media_sources.first()?;
                if source.supports_direct_play || source.supports_direct_stream {
                    client.download_url(&item_id, source)
                } else {
                    None
                }
            });
            let Some(url) = url else {
                let _ = tx.send(Msg::DownloadDone(item_id, "failed".into()));
                return;
            };
            let path = backend::downloads_dir().join(&entry.file_name);
            let tx_progress = tx.clone();
            let id_progress = item_id.clone();
            let mut last = Instant::now() - Duration::from_secs(1);
            let outcome = backend::download_file(&url, &path, &control, true, |done, total| {
                if last.elapsed() > Duration::from_millis(400) {
                    last = Instant::now();
                    let _ =
                        tx_progress.send(Msg::DownloadProgress(id_progress.clone(), done, total));
                }
            });
            let label = match outcome {
                backend::DownloadOutcome::Done(done) => {
                    let _ = tx.send(Msg::DownloadProgress(item_id.clone(), done, done));
                    "done"
                }
                backend::DownloadOutcome::Paused(_) => "paused",
                backend::DownloadOutcome::Cancelled => "paused",
                backend::DownloadOutcome::Failed(_) => "failed",
            };
            let _ = tx.send(Msg::DownloadDone(item_id, label.into()));
        });
    }

    fn pause_download(&mut self, item_id: &str) {
        if let Some(control) = self.dl_controls.get(item_id) {
            control.store(backend::DL_PAUSE, Ordering::SeqCst);
        }
        if self.demo {
            if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == item_id) {
                entry.status = DownloadStatus::Paused;
            }
        }
    }

    fn resume_download(&mut self, item_id: String) {
        if self.demo {
            if let Some(entry) = self.downloads.iter_mut().find(|e| e.item_id == item_id) {
                entry.status = DownloadStatus::Downloading;
            }
            return;
        }
        self.run_download(item_id);
    }

    fn delete_download(&mut self, item_id: &str) {
        if let Some(control) = self.dl_controls.remove(item_id) {
            control.store(backend::DL_CANCEL, Ordering::SeqCst);
        }
        if let Some(pos) = self.downloads.iter().position(|e| e.item_id == item_id) {
            let entry = self.downloads.remove(pos);
            if !self.demo {
                let _ = std::fs::remove_file(backend::downloads_dir().join(&entry.file_name));
                if !entry.subtitle_file.is_empty() {
                    let _ =
                        std::fs::remove_file(backend::downloads_dir().join(&entry.subtitle_file));
                }
                backend::save_downloads(&self.downloads);
            }
        }
    }

    fn play_downloaded(&mut self, entry: DownloadEntry) {
        if self.demo {
            let item = demo::details(&entry.item_id);
            self.start_demo_player(item);
            if let Some(player) = self.player.as_mut() {
                player.offline_file = Some(entry.file_name.clone());
                player.position = entry.position_ms as f64 / 1000.0;
            }
            return;
        }
        let path = backend::downloads_dir().join(&entry.file_name);
        if !path.exists() {
            self.notice(self.t("file_missing").to_string());
            return;
        }
        self.player = Some(PlayerState {
            item_id: entry.item_id.clone(),
            item_type: String::new(),
            series_id: None,
            title: entry.title.clone(),
            subtitle: entry.subtitle.clone(),
            demo: false,
            offline_file: Some(entry.file_name.clone()),
            mpv: None,
            position: entry.position_ms as f64 / 1000.0,
            duration: entry.duration_ms as f64 / 1000.0,
            buffered: 0.0,
            playing: false,
            muted: false,
            speed: 1.0,
            quality: self.prefs.quality.min(QUALITIES.len() - 1),
            audio_index: None,
            subtitle_index: None,
            source: None,
            play_session: String::new(),
            method: "Offline".into(),
            error: None,
            buffering: true,
            segments: Vec::new(),
            dismissed_segment: None,
            trickplay: None,
            audio_only: false,
            subtitle_off_explicit: false,
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.go(Page::Player);
        let start = entry.position_ms as f64 / 1000.0;
        self.launch_mpv(path.to_string_lossy().into_owned(), start, None);
        if let Some(player) = self.player.as_mut() {
            player.buffering = false;
        }
    }

    /// Exporta os ajustes sem segredos para a pasta de dados,
    /// avisa com o caminho e abre a pasta.
    fn export_settings(&mut self) {
        let dir = backend::data_dir();
        let path = dir.join("rustfin-settings-export.json");
        let written = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&path, self.prefs.export_json()));
        match written {
            Ok(()) => {
                let text = format!("{} {}", self.t("export_done"), path.to_string_lossy());
                self.notice(text);
                backend::open_path(&dir);
            }
            Err(_) => {
                let text = self
                    .x(
                        "Não foi possível exportar os ajustes.",
                        "Could not export the settings.",
                        "No se pudieron exportar los ajustes.",
                    )
                    .to_string();
                self.notice(text);
            }
        }
    }

    // ------------------------------------------------------- atualização

    fn check_update(&mut self) {
        // Cópia da Microsoft Store: abre as atualizações da loja,
        // sem consultar o GitHub nem baixar instalador.
        if platform::is_store_package() {
            self.update = UpdateState::Store;
            platform::open_store_updates();
            return;
        }
        if matches!(
            self.update,
            UpdateState::Checking | UpdateState::Downloading(..)
        ) {
            return;
        }
        self.update = UpdateState::Checking;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::UpdateChecked(backend::check_update()));
        });
    }

    fn download_update(&mut self, info: backend::UpdateInfo) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            // Temporário único por processo e instante, só com o
            // nome final do asset: atualização anterior esquecida
            // na pasta temporária nunca é aberta por engano.
            let file_name = std::path::Path::new(&info.asset_name)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "rustfin-update.exe".to_string());
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dest = std::env::temp_dir().join(format!(
                "rustfin-update-{}-{stamp}-{file_name}",
                std::process::id()
            ));
            let control = Arc::new(AtomicU8::new(backend::DL_RUN));
            let tx_progress = tx.clone();
            let outcome =
                backend::download_file(&info.asset_url, &dest, &control, false, |done, total| {
                    let _ = tx_progress.send(Msg::UpdateProgress(done, total));
                });
            // Tamanho e SHA-256 conferidos antes de abrir o
            // instalador. Divergiu, apaga e falha sem abrir.
            let verified = matches!(outcome, backend::DownloadOutcome::Done(_))
                && backend::verify_update_file(
                    &dest,
                    info.asset_size,
                    info.asset_digest.as_deref(),
                );
            if verified {
                backend::open_path(&dest);
                let _ = tx.send(Msg::UpdateDone(Ok(info.version)));
            } else {
                let _ = std::fs::remove_file(&dest);
                let _ = tx.send(Msg::UpdateDone(Err(())));
            }
        });
    }

    // ---------------------------------------------------------- imagens

    /// Capa do cartão: real com cache em disco, gradiente desenhado
    /// no demo e como reserva enquanto a real não chega.
    fn cover(&mut self, item: &Item, kind: &str, width: f32, height: f32) -> gpui::Div {
        let key = format!("{}:{kind}:{width:.0}", item.id);
        if !self.images.contains_key(&key) {
            if self.demo || item.id.starts_with("demo") {
                let image = backend::gradient_image(
                    &format!("{}:{}", item.id, item.name),
                    (width * 2.0) as u32,
                    (height * 2.0) as u32,
                );
                self.images.insert(key.clone(), image);
            } else if let Some(session) = self.session.clone() {
                if self.image_pending.insert(key.clone()) {
                    let tag = item.image_tags.get(kind).cloned();
                    let client: Client<HttpTransport> = backend::client_for(&session);
                    let url =
                        client.image_url(&item.id, kind, (width * 2.0) as u32, tag.as_deref());
                    let tx = self.tx.clone();
                    let key_thread = key.clone();
                    std::thread::spawn(move || {
                        let transport = HttpTransport::new();
                        if let Some(image) = transport.image_cached(&url) {
                            let _ = tx.send(Msg::Image(key_thread, image));
                        }
                    });
                }
            }
        }
        let pal = self.pal();
        let base = div()
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .rounded(px(6.0))
            .overflow_hidden()
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x123a5c), 0.0),
                linear_color_stop(rgb(0x5b2a86), 1.0),
            ));
        match self.images.get(&key) {
            Some(image) => base.child(
                img(image.clone())
                    .w(px(width))
                    .h(px(height))
                    .object_fit(ObjectFit::Cover),
            ),
            None => base
                .flex()
                .items_end()
                .p(px(10.0))
                .child(text(item.name.clone(), 14.0, 0xffffff, true).line_clamp(2)),
        }
        .text_color(rgb(pal.text))
    }

    /// Foto do elenco no PC, paridade com Android e TV: baixa em
    /// paralelo pelo mesmo cache das capas, 128px para o círculo de
    /// 64, iniciais como reserva enquanto não chega.
    fn person_photo(&mut self, person: &Person) -> gpui::Div {
        let key = format!("person:{}:128", person.id);
        if !self.images.contains_key(&key) && !self.demo {
            if let (Some(session), Some(tag)) =
                (self.session.clone(), person.primary_image_tag.clone())
            {
                if self.image_pending.insert(key.clone()) {
                    let client: Client<HttpTransport> = backend::client_for(&session);
                    let url = client.image_url(&person.id, "Primary", 128, Some(&tag));
                    let tx = self.tx.clone();
                    let key_thread = key.clone();
                    std::thread::spawn(move || {
                        let transport = HttpTransport::new();
                        if let Some(image) = transport.image_cached(&url) {
                            let _ = tx.send(Msg::Image(key_thread, image));
                        }
                    });
                }
            }
        }
        let base = div()
            .w(px(64.0))
            .h(px(64.0))
            .rounded_full()
            .overflow_hidden()
            .flex_shrink_0()
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x3949ab), 0.0),
                linear_color_stop(rgb(0x00897b), 1.0),
            ));
        match self.images.get(&key) {
            Some(image) => base.child(
                img(image.clone())
                    .w(px(64.0))
                    .h(px(64.0))
                    .object_fit(ObjectFit::Cover),
            ),
            None => base.flex().items_center().justify_center().child(text(
                initials(&person.name),
                18.0,
                0xffffff,
                true,
            )),
        }
    }

    // ---------------------------------------------------------- teclado

    /// Enter no player confirma a zona focada: prévia de busca vira
    /// busca, centro age, ações abrem o painel delas.
    fn player_confirm(&mut self) {
        self.player_controls_visible = true;
        match self.player_focus {
            PlayerFocus::Back => self.back(),
            PlayerFocus::Back10 => self.player_seek(-10.0),
            PlayerFocus::Toggle => self.player_toggle(),
            PlayerFocus::Fwd10 => self.player_seek(10.0),
            PlayerFocus::Seek => {
                if let Some(target) = self.seek_preview.take() {
                    let duration = self
                        .player
                        .as_ref()
                        .map(|player| player.duration)
                        .unwrap_or(0.0);
                    if duration > 0.0 {
                        self.player_seek_to(target / duration);
                    }
                }
            }
            PlayerFocus::Action(0) => self.panel = Panel::Audio,
            PlayerFocus::Action(1) => self.panel = Panel::Subtitle,
            PlayerFocus::Action(2) => self.panel = Panel::Quality,
            PlayerFocus::Action(3) => self.panel = Panel::Speed,
            PlayerFocus::Action(4) => {
                if let Some(player) = self.player.as_mut() {
                    player.muted = !player.muted;
                    if let Some(engine) = player.mpv.as_ref() {
                        engine.set_mute(player.muted);
                    }
                }
            }
            PlayerFocus::Action(_) => self.pending_fullscreen = true,
            PlayerFocus::Extra(_) => {}
        }
    }

    /// Seta no player anda no grafo de foco; na barra, esquerda e
    /// direita montam a prévia com passo acelerando na repetição.
    /// Interface escondida acorda e já move na mesma tecla.
    fn player_arrow(&mut self, dir: PlayerDir) {
        self.player_controls_visible = true;
        self.sync_video_child();
        if self.player_focus == PlayerFocus::Seek
            && matches!(dir, PlayerDir::Left | PlayerDir::Right)
        {
            let now = Instant::now();
            if self.seek_repeat.0 == Some(dir)
                && now.duration_since(self.seek_repeat.2) < Duration::from_millis(700)
            {
                self.seek_repeat.1 += 1;
            } else {
                self.seek_repeat.1 = 0;
            }
            self.seek_repeat.0 = Some(dir);
            self.seek_repeat.2 = now;
            let (position, duration) = self
                .player
                .as_ref()
                .map(|player| (player.position, player.duration))
                .unwrap_or((0.0, 0.0));
            if duration > 0.0 {
                let step = seek_step_seconds(duration, self.seek_repeat.1);
                let base = self.seek_preview.unwrap_or(position);
                self.seek_preview = Some(seek_preview_target(
                    base,
                    duration,
                    if dir == PlayerDir::Right { step } else { -step },
                ));
            }
            return;
        }
        let next = self.player_focus.moved(dir, 6, 0);
        if self.player_focus == PlayerFocus::Seek && next != PlayerFocus::Seek {
            self.seek_preview = None;
        }
        self.player_focus = next;
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if let Some(field) = self.field {
            match key {
                "backspace" => {
                    self.field_text_mut(field).pop();
                }
                "delete" => {
                    self.field_text_mut(field).pop();
                }
                "enter" => match field {
                    Field::Search => {
                        self.search_changed = Instant::now() - Duration::from_secs(1);
                        self.run_search();
                    }
                    Field::GroupName => self.syncplay_create(),
                    _ => self.login(),
                },
                "tab" => {
                    self.field = Some(match field {
                        Field::Host => Field::Port,
                        Field::Port => Field::User,
                        Field::User => Field::Pass,
                        Field::Pass => Field::Host,
                        Field::Search => Field::Search,
                        Field::GroupName => Field::GroupName,
                    });
                }
                "escape" => self.field = None,
                "v" if modifiers.control || modifiers.platform => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        let clean = text.replace(['\n', '\r'], "");
                        self.field_text_mut(field).push_str(&clean);
                        if field == Field::Search {
                            self.search_changed = Instant::now();
                        }
                        if field == Field::Host {
                            // Colagem completa separa hospedeiro e porta.
                            if let Some((host, port)) = split_server_input(&self.host.clone(), 8097)
                            {
                                if self.host.contains(':') || self.host.contains("://") {
                                    self.host = host;
                                    self.port = port.to_string();
                                }
                            }
                        }
                    }
                }
                "a" if modifiers.control || modifiers.platform => {
                    self.field_text_mut(field).clear();
                    if field == Field::Search {
                        self.search_changed = Instant::now();
                    }
                }
                _ => {
                    if let Some(chars) = &event.keystroke.key_char {
                        if !modifiers.control && !modifiers.platform && !modifiers.alt {
                            let text = self.field_text_mut(field);
                            for ch in chars.chars() {
                                if !ch.is_control() {
                                    text.push(ch);
                                }
                            }
                            if field == Field::Search {
                                self.search_changed = Instant::now();
                            }
                        }
                    }
                }
            }
            cx.notify();
            return;
        }
        if self.page == Page::Player && self.panel == Panel::None {
            match key {
                "tab" => {
                    self.player_controls_visible = true;
                    self.sync_video_child();
                    self.player_focus = self.player_focus.tab(6, 0, modifiers.shift);
                    cx.notify();
                    return;
                }
                "left" => {
                    self.player_arrow(PlayerDir::Left);
                    cx.notify();
                    return;
                }
                "right" => {
                    self.player_arrow(PlayerDir::Right);
                    cx.notify();
                    return;
                }
                "up" => {
                    self.player_arrow(PlayerDir::Up);
                    cx.notify();
                    return;
                }
                "down" => {
                    self.player_arrow(PlayerDir::Down);
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.player_confirm();
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }
        match key {
            "escape" => self.back(),
            "space" if self.page == Page::Player => self.player_toggle(),
            "left" if self.page == Page::Photo => self.photo_step(false),
            "right" if self.page == Page::Photo => self.photo_step(true),
            "n" if self.page == Page::Player => self.queue_step(true),
            "p" if self.page == Page::Player => self.queue_step(false),
            "f" if self.page == Page::Player => {
                self.pending_fullscreen = true;
            }
            "m" if self.page == Page::Player => {
                if let Some(player) = self.player.as_mut() {
                    player.muted = !player.muted;
                    if let Some(engine) = player.mpv.as_ref() {
                        engine.set_mute(player.muted);
                    }
                }
            }
            "/" => {
                self.go(Page::Search);
                self.field = Some(Field::Search);
            }
            _ => {}
        }
        cx.notify();
    }

    fn field_text_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Host => &mut self.host,
            Field::Port => &mut self.port,
            Field::User => &mut self.user,
            Field::Pass => &mut self.pass,
            Field::Search => &mut self.search_text,
            Field::GroupName => &mut self.group_name,
        }
    }
    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Host => &self.host,
            Field::Port => &self.port,
            Field::User => &self.user,
            Field::Pass => &self.pass,
            Field::Search => &self.search_text,
            Field::GroupName => &self.group_name,
        }
    }

    fn syncplay_create(&mut self) {
        let name = self.group_name.trim().to_string();
        if name.is_empty() {
            let text = self
                .x(
                    "Dê um nome ao grupo antes de criar.",
                    "Name the group before creating it.",
                    "Ponle un nombre al grupo antes de crearlo.",
                )
                .to_string();
            self.notice(text);
            return;
        }
        self.field = None;
        if self.demo {
            let group_id = format!("demo-group-{}", self.sync_groups.len());
            self.joined_group = Some(group_id.clone());
            self.sync_groups.push(SyncPlayGroup {
                group_id,
                group_name: name,
                state: "Idle".into(),
                participants: vec!["Demo".into()],
                last_updated_at: None,
            });
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let tx = self.tx.clone();
        let done = self
            .x("Grupo criado.", "Group created.", "Grupo creado.")
            .to_string();
        std::thread::spawn(move || {
            let client = backend::client_for(&session);
            let result = client
                .syncplay_create_group(&name)
                .and_then(|group| {
                    client
                        .syncplay_join_group(&group.group_id)
                        .map(|_| (group.group_id, done))
                })
                .map_err(|_| ());
            let _ = tx.send(Msg::SyncPlayJoined(result));
        });
    }
}

/// Segmentos sintéticos só da demonstração, para o botão de pular
/// aparecer sem servidor. No uso real vêm da rota do servidor.
fn demo_segments(duration: f64) -> Vec<MediaSegment> {
    if duration < 600.0 {
        return Vec::new();
    }
    let seg = |id: &str, kind: &str, start: f64, end: f64| MediaSegment {
        id: id.into(),
        item_id: String::new(),
        segment_type: kind.into(),
        start_ticks: (start * 10_000_000.0) as i64,
        end_ticks: (end * 10_000_000.0) as i64,
    };
    vec![
        seg("demo-intro", "Intro", 30.0, 120.0),
        seg("demo-outro", "Outro", duration - 180.0, duration - 10.0),
    ]
}

fn seed_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9)
}

fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn fmt_time(seconds: f64) -> String {
    let total = seconds.max(0.0) as i64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn fmt_duration(ticks: Option<i64>) -> String {
    let Some(ticks) = ticks else {
        return String::new();
    };
    let minutes = ticks / 600_000_000;
    if minutes >= 60 {
        format!("{}h{:02}", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

fn quality_label(lang: Lang, index: usize) -> String {
    match index {
        0 => tr(lang, "quality_auto").to_string(),
        1 => format!(
            "{} · {}",
            tr(lang, "quality_original"),
            tr(lang, "direct_play")
        ),
        _ => QUALITIES[index].1.to_string(),
    }
}

fn speed_label(lang: Lang, speed: f32) -> String {
    let text = if speed == speed.trunc() {
        format!("{}x", speed as i32)
    } else {
        format!("{speed}x")
    };
    if lang == Lang::En {
        text
    } else {
        text.replace('.', ",")
    }
}

fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

fn text(content: impl Into<String>, size: f32, color: u32, bold: bool) -> gpui::Div {
    let mut el = div()
        .text_size(px(size))
        .text_color(rgb(color))
        .whitespace_normal()
        .child(content.into());
    if bold {
        el = el.font_weight(FontWeight::BOLD);
    }
    el
}

fn entrance(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(ease_out_quint())
}

impl RustFin {
    fn button(
        &self,
        id: impl Into<String>,
        label: impl Into<String>,
        primary: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut RustFin, &mut Context<RustFin>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let base = div()
            .id(SharedString::from(id.into()))
            .px(px(18.0))
            .py(px(9.0))
            .rounded_full()
            .text_size(px(14.0))
            .cursor_pointer()
            .flex_shrink_0()
            .child(label.into())
            .on_click(cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                action(app, cx);
                cx.notify();
            }));
        if primary {
            base.bg(rgb(pal.accent))
                .text_color(rgb(pal.accent_text))
                .font_weight(FontWeight::BOLD)
                .hover(|s| s.opacity(0.88))
        } else {
            base.bg(rgb(pal.chip))
                .text_color(rgb(pal.text))
                .hover(|s| s.bg(rgb(pal.card_hover)))
        }
    }

    fn chip(
        &self,
        id: impl Into<String>,
        label: impl Into<String>,
        active: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut RustFin, &mut Context<RustFin>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let base = div()
            .id(SharedString::from(id.into()))
            .px(px(14.0))
            .py(px(7.0))
            .rounded_full()
            .text_size(px(13.0))
            .cursor_pointer()
            .flex_shrink_0()
            .border_1()
            .child(label.into())
            .on_click(cx.listener(move |app, _, _, cx| {
                cx.stop_propagation();
                action(app, cx);
                cx.notify();
            }));
        if active {
            base.bg(rgb(pal.accent))
                .border_color(rgb(pal.accent))
                .text_color(rgb(pal.accent_text))
                .font_weight(FontWeight::BOLD)
        } else {
            base.bg(rgb(pal.chip))
                .border_color(rgb(pal.border))
                .text_color(rgb(pal.muted))
                .hover(|s| s.text_color(rgb(pal.text)))
        }
    }

    fn toggle(
        &self,
        id: impl Into<String>,
        label: String,
        hint: Option<String>,
        value: bool,
        cx: &mut Context<Self>,
        action: impl Fn(&mut RustFin, &mut Context<RustFin>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        div()
            .id(SharedString::from(id.into()))
            .flex()
            .items_center()
            .gap(px(12.0))
            .cursor_pointer()
            .child(
                div()
                    .w(px(46.0))
                    .h(px(26.0))
                    .rounded_full()
                    .flex_shrink_0()
                    .bg(rgb(if value { pal.accent } else { pal.chip }))
                    .border_1()
                    .border_color(rgb(pal.border))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(20.0))
                            .h(px(20.0))
                            .rounded_full()
                            .bg(rgb(0xffffff))
                            .ml(px(if value { 23.0 } else { 2.0 })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(text(label, 14.0, pal.text, false))
                    .children(hint.map(|h| text(h, 12.0, pal.muted, false))),
            )
            .on_click(cx.listener(move |app, _, _, cx| {
                action(app, cx);
                cx.notify();
            }))
    }

    fn input(
        &self,
        field: Field,
        placeholder: &str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let active = self.field == Some(field);
        let raw = self.field_text(field).to_string();
        let shown = if field == Field::Pass {
            "•".repeat(raw.chars().count())
        } else {
            raw.clone()
        };
        let (content, color) = if shown.is_empty() {
            (placeholder.to_string(), pal.faint)
        } else {
            (shown, pal.text)
        };
        div()
            .id(SharedString::from(format!("input-{field:?}")))
            .w(px(width))
            .h(px(42.0))
            .px(px(14.0))
            .rounded(px(8.0))
            .bg(rgb(pal.input))
            .border_1()
            .border_color(rgb(if active { pal.accent } else { pal.border }))
            .flex()
            .items_center()
            .cursor_text()
            .overflow_hidden()
            .child(
                text(
                    if active {
                        format!("{content}|")
                    } else {
                        content
                    },
                    14.0,
                    color,
                    false,
                )
                .whitespace_nowrap(),
            )
            .on_click(cx.listener(move |app, _, window, cx| {
                app.field = Some(field);
                window.focus(&app.focus);
                cx.notify();
            }))
    }

    fn logo(&self, size: f32) -> gpui::Div {
        div()
            .w(px(size))
            .h(px(size))
            .rounded_full()
            .flex_shrink_0()
            .bg(linear_gradient(
                135.0,
                linear_color_stop(rgb(0x00a4dc), 0.0),
                linear_color_stop(rgb(0x8b5cf6), 1.0),
            ))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(0xffffff))
            .text_size(px(size * 0.42))
            .child("▶")
    }

    fn topbar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let tab = |app: &RustFin, label: &str, page: Page, cx: &mut Context<RustFin>| {
            let active = app.page == page || (page == Page::Home && app.page == Page::Details);
            div()
                .id(SharedString::from(format!("tab-{label}")))
                .h(px(TOPBAR_H))
                .px(px(14.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .border_b_2()
                .border_color(rgb(if active { pal.accent } else { pal.topbar }))
                .child(text(
                    label.to_string(),
                    15.0,
                    if active { pal.text } else { pal.muted },
                    active,
                ))
                .hover(|s| s.text_color(rgb(pal.text)))
                .on_click(cx.listener(move |app, _, _, cx| {
                    if page == Page::Favorites {
                        app.load_favorites();
                    } else {
                        app.go(page);
                        if app.home.loaded == false {
                            app.load_home();
                        }
                    }
                    cx.notify();
                }))
        };
        let avatar_initial = self
            .session
            .as_ref()
            .map(|s| initials(&s.user_name))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "R".into());
        let mut bar = div()
            .h(px(TOPBAR_H))
            .w_full()
            .flex_shrink_0()
            .bg(rgb(pal.topbar))
            .border_b_1()
            .border_color(rgb(pal.border))
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(16.0))
            .child(self.logo(32.0))
            .child(text("RustFin", 19.0, pal.text, true))
            .child(div().w(px(18.0)));
        if self.session.is_some() && self.page != Page::Connect {
            bar = bar
                .child(tab(self, self.t("home"), Page::Home, cx))
                .child(tab(self, self.t("favorites"), Page::Favorites, cx));
        }
        bar = bar.child(div().flex_1().min_w(px(0.0)));
        if self.demo {
            bar = bar
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(5.0))
                        .rounded_full()
                        .bg(rgb(pal.chip))
                        .border_1()
                        .border_color(rgb(pal.accent))
                        .child(text(
                            format!("{} · {}", self.t("demo_mode"), self.t("demo_hint")),
                            12.0,
                            pal.text,
                            true,
                        )),
                )
                .child(self.button(
                    "exit-demo",
                    self.t("exit_demo").to_string(),
                    false,
                    cx,
                    |app, _| app.exit_demo(),
                ));
        }
        if self.session.is_some() && self.page != Page::Connect {
            bar = bar.child(
                div()
                    .id("top-search")
                    .w(px(300.0))
                    .h(px(38.0))
                    .px(px(16.0))
                    .rounded_full()
                    .bg(rgb(pal.input))
                    .border_1()
                    .border_color(rgb(pal.border))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_text()
                    .child(text("⌕", 17.0, pal.muted, false))
                    .child(text(
                        if self.search_text.is_empty() {
                            self.t("search").to_string()
                        } else {
                            self.search_text.clone()
                        },
                        14.0,
                        pal.muted,
                        false,
                    ))
                    .on_click(cx.listener(|app, _, window, cx| {
                        app.go(Page::Search);
                        app.field = Some(Field::Search);
                        window.focus(&app.focus);
                        cx.notify();
                    })),
            );
            bar = bar.child(
                div()
                    .id("avatar")
                    .w(px(36.0))
                    .h(px(36.0))
                    .rounded_full()
                    .bg(rgb(0x0e7c66))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(text(avatar_initial, 14.0, 0xffffff, true))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.panel = Panel::Profiles;
                        cx.notify();
                    })),
            );
        }
        bar
    }

    fn sidebar(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let items: [(&str, &str, Page); 11] = [
            ("⌂", "home", Page::Home),
            ("▦", "library", Page::Library),
            ("♪", "music", Page::Music),
            ("▣", "photos", Page::Photos),
            ("▤", "collections", Page::Collections),
            ("☰", "playlists", Page::Playlists),
            ("▶", "queue", Page::Queue),
            ("▭", "remote_sessions", Page::Devices),
            ("⌕", "search", Page::Search),
            ("⬇", "downloads", Page::Downloads),
            ("⚙", "settings", Page::Settings),
        ];
        let mut nav = div()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(pal.sidebar))
            .border_r_1()
            .border_color(rgb(pal.border))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(12.0));
        for (icon, key, page) in items {
            let active = self.page == page
                || (page == Page::Library && self.page == Page::Details)
                || (page == Page::Photos && self.page == Page::Photo)
                || (page == Page::Home && self.page == Page::Favorites);
            let label = self.t(key).to_string();
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("nav-{key}")))
                    .w_full()
                    .px(px(14.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .bg(rgb(if active { pal.card_hover } else { pal.sidebar }))
                    .border_l_2()
                    .border_color(rgb(if active { pal.accent } else { pal.sidebar }))
                    .child(text(
                        icon,
                        16.0,
                        if active { pal.accent } else { pal.muted },
                        true,
                    ))
                    .child(text(
                        label,
                        14.0,
                        if active { pal.text } else { pal.muted },
                        active,
                    ))
                    .hover(|s| s.bg(rgb(pal.card_hover)))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        match page {
                            Page::Library => {
                                let title = app.t("all_titles").to_string();
                                app.open_library(None, title);
                            }
                            Page::Search => {
                                app.go(Page::Search);
                                app.field = Some(Field::Search);
                            }
                            Page::Home => {
                                app.go(Page::Home);
                                if !app.home.loaded {
                                    app.load_home();
                                }
                            }
                            Page::Music => {
                                let title = app.t("albums").to_string();
                                app.open_browse(Page::Music, Browse::Albums, title);
                            }
                            Page::Photos => {
                                let title = app.t("photos").to_string();
                                app.open_browse(Page::Photos, Browse::Photos, title);
                            }
                            Page::Collections => {
                                let title = app.t("collections").to_string();
                                app.open_browse(Page::Collections, Browse::Collections, title);
                            }
                            Page::Playlists => {
                                let title = app.t("playlists").to_string();
                                app.open_browse(Page::Playlists, Browse::Playlists, title);
                            }
                            Page::Devices => app.load_devices(),
                            _ => app.go(page),
                        }
                        cx.notify();
                    })),
            );
        }
        nav = nav.child(div().flex_1());
        if let Some(session) = self.session.clone() {
            nav = nav.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(text(
                        if self.demo {
                            self.t("demo_mode").to_string()
                        } else {
                            friendly_server_name(
                                &session.server_name,
                                &session.server_id,
                                &session.server_url,
                            )
                        },
                        12.0,
                        pal.muted,
                        true,
                    ))
                    .child(text(
                        tr(self.lang, "connected_as").replace("{user}", &session.user_name),
                        12.0,
                        pal.faint,
                        false,
                    )),
            );
        }
        nav
    }

    /// Barra de progresso ancorada na esquerda: trilha relativa
    /// com largura exata do cartão e preenchimento absoluto em
    /// left 0. Auditoria: cartão largo já ancorava, pôster não
    /// tinha barra e downloads e atualização calculavam a largura
    /// pela janela com margem errada, sem ancoragem explícita.
    fn progress_bar(
        &self,
        width: f32,
        fraction: f32,
        height: f32,
        track: u32,
        fill: u32,
    ) -> gpui::Div {
        div()
            .relative()
            .w(px(width.max(0.0)))
            .h(px(height))
            .rounded_full()
            .overflow_hidden()
            .flex_shrink_0()
            .bg(rgb(track))
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(0.0))
                    .h(px(height))
                    .w(px(width.max(0.0) * fraction.clamp(0.0, 1.0)))
                    .bg(rgb(fill)),
            )
    }

    fn poster_card(
        &mut self,
        item: &Item,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let height = width * 1.5;
        let cover = self.cover(item, "Primary", width, height);
        let progress = item.progress().unwrap_or(0.0) as f32;
        let progress_bar =
            (progress > 0.0).then(|| self.progress_bar(width, progress, 4.0, 0x444444, pal.accent));
        let clicked = item.clone();
        let year = item
            .production_year
            .map(|y| y.to_string())
            .unwrap_or_default();
        div()
            .id(SharedString::from(format!("card-{}", item.id)))
            .w(px(width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .cursor_pointer()
            .rounded(px(8.0))
            .hover(|s| s.opacity(0.92))
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .child(cover)
                    .children(
                        progress_bar
                            .map(|bar| div().absolute().left(px(0.0)).bottom(px(0.0)).child(bar)),
                    ),
            )
            .child(text(item.name.clone(), 14.0, pal.text, false).line_clamp(1))
            .child(text(year, 12.0, pal.muted, false))
            .on_click(cx.listener(move |app, _, _, cx| {
                match clicked.item_type.as_str() {
                    "Audio" => app.start_queue(vec![clicked.clone()], 0, false),
                    "MusicAlbum" => {
                        app.open_browse(
                            Page::Music,
                            Browse::AlbumTracks(clicked.id.clone()),
                            clicked.name.clone(),
                        );
                    }
                    "MusicArtist" => {
                        app.open_browse(
                            Page::Music,
                            Browse::ArtistMix(clicked.id.clone()),
                            clicked.name.clone(),
                        );
                    }
                    "Photo" => app.open_photo(vec![clicked.clone()], 0),
                    "PhotoAlbum" => app.open_browse(
                        Page::Photos,
                        Browse::PhotoAlbumItems(clicked.id.clone()),
                        clicked.name.clone(),
                    ),
                    "BoxSet" => app.open_browse(
                        Page::Collections,
                        Browse::CollectionItems(clicked.id.clone()),
                        clicked.name.clone(),
                    ),
                    "Playlist" => app.open_browse(
                        Page::Playlists,
                        Browse::PlaylistItems(clicked.id.clone()),
                        clicked.name.clone(),
                    ),
                    _ => app.open_details(clicked.id.clone()),
                }
                cx.notify();
            }))
    }

    fn wide_card(
        &mut self,
        item: &Item,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let height = width * 9.0 / 16.0;
        let cover = self.cover(item, "Backdrop", width, height);
        let progress = item.progress().unwrap_or(0.0);
        let id = item.id.clone();
        let subtitle = match item.minutes_left() {
            Some(minutes) => tr_count(self.lang, "minutes_left", minutes.max(0) as u64)
                .replace("{minutes}", &minutes.to_string()),
            None => item
                .production_year
                .map(|y| y.to_string())
                .unwrap_or_default(),
        };
        let title = match (&item.series_name, item.index_number) {
            (Some(series), Some(episode)) if item.item_type == "Episode" => {
                format!("{series} · E{episode}")
            }
            _ => item.name.clone(),
        };
        div()
            .id(SharedString::from(format!("wide-{}", item.id)))
            .w(px(width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .cursor_pointer()
            .hover(|s| s.opacity(0.92))
            .child(
                div()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .child(cover)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(52.0))
                                    .h(px(52.0))
                                    .rounded_full()
                                    .bg(gpui::rgba(0x000000b3))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(text("▶", 20.0, 0xffffff, true)),
                            ),
                    )
                    .child(div().absolute().bottom(px(0.0)).left(px(0.0)).child(
                        self.progress_bar(
                            width,
                            progress.clamp(0.0, 1.0) as f32,
                            4.0,
                            0x444444,
                            pal.accent,
                        ),
                    )),
            )
            .child(text(title, 15.0, pal.text, false).line_clamp(1))
            .child(text(subtitle, 12.0, pal.muted, false))
            .on_click(cx.listener(move |app, _, _, cx| {
                app.open_details(id.clone());
                cx.notify();
            }))
    }

    fn section_title(&self, label: String) -> gpui::Div {
        text(label, 20.0, self.pal().text, true)
    }

    fn loading_row(&self, label: &str) -> gpui::Div {
        let pal = self.pal();
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .py(px(28.0))
            .child(
                div()
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(pal.accent))
                    .with_animation(
                        "loading-spin",
                        Animation::new(Duration::from_millis(900)).repeat(),
                        |el, delta| el.opacity(0.25 + 0.75 * delta),
                    ),
            )
            .child(text(label.to_string(), 14.0, pal.muted, false))
    }

    fn error_box(
        &self,
        label: String,
        cx: &mut Context<Self>,
        action: impl Fn(&mut RustFin, &mut Context<RustFin>) + 'static,
    ) -> gpui::Div {
        let pal = self.pal();
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .items_start()
            .py(px(24.0))
            .child(text(label, 15.0, pal.danger, false))
            .child(self.button("retry", self.t("retry").to_string(), true, cx, action))
    }
}

impl RustFin {
    fn connect_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut card = div()
            .w(px(560.0))
            .max_w(px(560.0))
            .bg(rgb(pal.card))
            .border_1()
            .border_color(rgb(pal.border))
            .rounded(px(16.0))
            .p(px(28.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(self.logo(44.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(text("RustFin", 24.0, pal.text, true))
                            .child(text(
                                self.t("connect_server").to_string(),
                                13.0,
                                pal.muted,
                                false,
                            )),
                    ),
            );
        if self.tailnet_status.is_running() {
            card = card.child(text(
                self.x(
                    "Tailscale rodando: use o nome MagicDNS ou o IP 100.x do servidor.",
                    "Tailscale running: use the server MagicDNS name or 100.x IP.",
                    "Tailscale en marcha: usa el nombre MagicDNS o la IP 100.x del servidor.",
                )
                .to_string(),
                13.0,
                pal.accent,
                true,
            ));
        }
        // Servidores disponíveis: descoberta e lembrados.
        card = card.child(text(
            self.t("available_servers").to_string(),
            13.0,
            pal.muted,
            true,
        ));
        if self.servers.is_empty() {
            card = card.child(text(
                if self.discovering {
                    self.t("searching_servers").to_string()
                } else {
                    self.t("no_servers_found").to_string()
                },
                13.0,
                pal.faint,
                false,
            ));
        }
        for server in self.servers.clone() {
            let row = server.clone();
            card = card.child(
                div()
                    .id(SharedString::from(format!("server-{}", server.url)))
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(rgb(pal.input))
                    .border_1()
                    .border_color(rgb(pal.border))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(pal.accent)))
                    .child(text("▦", 15.0, pal.accent, true))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(text(server.name.clone(), 14.0, pal.text, true))
                            .child(text(host_of(&server.url), 12.0, pal.muted, false)),
                    )
                    .child(
                        div()
                            .px(px(9.0))
                            .py(px(3.0))
                            .rounded_full()
                            .bg(rgb(pal.chip))
                            .child(text(
                                if server.on_network {
                                    self.t("on_network").to_string()
                                } else {
                                    self.t("remembered").to_string()
                                },
                                11.0,
                                pal.muted,
                                false,
                            )),
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.pick_server(row.clone());
                        cx.notify();
                    })),
            );
        }
        card = card
            .child(text(
                self.t("server_address").to_string(),
                13.0,
                pal.muted,
                true,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.input(Field::Host, self.t("server_address_hint"), 380.0, cx))
                    .child(div().flex().flex_col().gap(px(4.0)).child(self.input(
                        Field::Port,
                        "8097",
                        110.0,
                        cx,
                    ))),
            )
            .child(text(self.t("username").to_string(), 13.0, pal.muted, true))
            .child(self.input(Field::User, self.t("username"), 504.0, cx))
            .child(text(self.t("password").to_string(), 13.0, pal.muted, true))
            .child(self.input(Field::Pass, self.t("password"), 504.0, cx));
        let auto = self.prefs.auto_connect;
        card = card.child(self.toggle(
            "auto-connect",
            self.t("auto_connect").to_string(),
            Some(self.t("auto_connect_hint").to_string()),
            auto,
            cx,
            |app, _| {
                app.prefs.auto_connect = !app.prefs.auto_connect;
                if !app.demo {
                    backend::save_prefs(&app.prefs);
                }
            },
        ));
        if let Some(address) = self.connecting.clone() {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(self.loading_row(
                        &tr(self.lang, "connecting_to").replace("{address}", &address),
                    ))
                    .child(self.button(
                        "cancel-connect",
                        self.t("cancel").to_string(),
                        false,
                        cx,
                        |app, _| app.cancel_connect(),
                    )),
            );
        }
        if let Some(code) = self.quick_code.clone() {
            card = card.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .py(px(10.0))
                    .child(text(code, 40.0, pal.accent, true))
                    .child(text(
                        self.t("quick_code_hint").to_string(),
                        13.0,
                        pal.muted,
                        false,
                    ))
                    .child(text(
                        self.t("quick_connect_waiting").to_string(),
                        12.0,
                        pal.faint,
                        false,
                    )),
            );
        }
        if let Some(error) = self.connect_error.clone() {
            card = card.child(text(error, 14.0, pal.danger, false));
        }
        card = card.child(
            div()
                .flex()
                .gap(px(12.0))
                .child(self.button(
                    "sign-in",
                    self.t("sign_in").to_string(),
                    true,
                    cx,
                    |app, _| app.login(),
                ))
                .child(self.button(
                    "quick-connect",
                    self.t("quick_connect").to_string(),
                    false,
                    cx,
                    |app, _| app.quick_connect(),
                ))
                .child(self.button(
                    "rediscover",
                    self.t("searching_servers").to_string(),
                    false,
                    cx,
                    |app, _| app.discover_servers(),
                )),
        );
        div()
            .w_full()
            .flex()
            .justify_center()
            .py(px(36.0))
            .child(card)
    }

    fn home_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let content_w = (self.viewport.0 - SIDEBAR_W - 64.0).max(600.0);
        let mut page = div().w_full().flex().flex_col().gap(px(26.0)).p(px(28.0));
        if let Some(address) = self.connecting.clone() {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(self.loading_row(
                        &tr(self.lang, "connecting_to").replace("{address}", &address),
                    ))
                    .child(self.button(
                        "cancel-auto",
                        self.t("cancel").to_string(),
                        false,
                        cx,
                        |app, _| {
                            app.cancel_connect();
                            app.page = Page::Connect;
                            app.stack = vec![Page::Connect];
                            app.discover_servers();
                        },
                    )),
            );
        }
        if self.home.loading && !self.home.loaded {
            page = page.child(self.loading_row(self.t("loading")));
        }
        if self.home.error {
            page = page.child(
                self.error_box(self.t("error_home").to_string(), cx, |app, _| {
                    app.load_home()
                }),
            );
        }
        // Minhas mídias
        if !self.home.views.is_empty() {
            let card_w = ((content_w - 48.0) / 4.0).min(430.0);
            let mut row = div()
                .flex()
                .gap(px(16.0))
                .id("row-views")
                .overflow_x_scroll();
            for view in self.home.views.clone() {
                let cover = self.cover(&view, "Primary", card_w, card_w * 9.0 / 16.0);
                let (id, name, count, collection) = (
                    view.id.clone(),
                    view.name.clone(),
                    view.child_count.unwrap_or(0),
                    view.collection_type.clone().unwrap_or_default(),
                );
                row = row.child(
                    div()
                        .id(SharedString::from(format!("view-{}", view.id)))
                        .w(px(card_w))
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.92))
                        .child(cover)
                        .child(text(name.clone(), 16.0, pal.text, false))
                        .child(text(
                            tr_count(self.lang, "items_count", count.max(0) as u64),
                            13.0,
                            pal.muted,
                            false,
                        ))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            match collection.as_str() {
                                "music" => {
                                    let title = app.t("albums").to_string();
                                    app.open_browse(Page::Music, Browse::Albums, title);
                                }
                                "photos" => {
                                    let title = app.t("photos").to_string();
                                    app.open_browse(Page::Photos, Browse::Photos, title);
                                }
                                "boxsets" => {
                                    let title = app.t("collections").to_string();
                                    app.open_browse(Page::Collections, Browse::Collections, title);
                                }
                                "playlists" => {
                                    let title = app.t("playlists").to_string();
                                    app.open_browse(Page::Playlists, Browse::Playlists, title);
                                }
                                _ if name == app.t("favorites") => app.load_favorites(),
                                _ => app.open_library(Some(id.clone()), name.clone()),
                            }
                            cx.notify();
                        })),
                );
            }
            page = page
                .child(self.section_title(self.t("my_media").to_string()))
                .child(row);
        }
        // Continuar assistindo e próximos episódios
        for (key, items) in [
            ("continue_watching", self.home.resume.clone()),
            ("next_up", self.home.next_up.clone()),
        ] {
            if items.is_empty() {
                continue;
            }
            let card_w = ((content_w - 48.0) / 4.0).min(430.0);
            let mut row = div()
                .flex()
                .gap(px(16.0))
                .id(SharedString::from(format!("row-{key}")))
                .overflow_x_scroll();
            for item in &items {
                row = row.child(self.wide_card(item, card_w, cx));
            }
            page = page
                .child(self.section_title(self.t(key).to_string()))
                .child(row);
        }
        // Adicionados recentemente por biblioteca
        for (title, items) in self.home.latest.clone() {
            if items.is_empty() {
                continue;
            }
            let label = if title == self.t("recently_added") {
                title.clone()
            } else {
                format!("{} · {}", self.t("recently_added"), title)
            };
            let mut row = div()
                .flex()
                .gap(px(14.0))
                .id(SharedString::from(format!("row-latest-{title}")))
                .overflow_x_scroll();
            for item in &items {
                row = row.child(self.poster_card(item, 168.0, cx));
            }
            page = page.child(self.section_title(label)).child(row);
        }
        if self.home.loaded
            && self.home.views.is_empty()
            && self.home.resume.is_empty()
            && self.home.latest.is_empty()
            && !self.home.error
        {
            page = page.child(text(
                self.t("empty_home").to_string(),
                15.0,
                pal.muted,
                false,
            ));
        }
        page
    }

    /// Grade virtualizada por referência e índices: a lista
    /// inteira não é clonada a cada quadro, library_view devolve
    /// só os índices visíveis já ordenados e filtrados, e só as
    /// fileiras visíveis viram elementos, com espaçadores da
    /// altura das demais. Favoritos usa a mesma ordem salva, sem
    /// o filtro da biblioteca.
    fn grid_screen(
        &mut self,
        title: String,
        items: &[Item],
        filter: LibraryFilter,
        show_controls: bool,
        loading: bool,
        error: bool,
        empty_key: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let pal = self.pal();
        let sort = LibrarySort::from_u8(self.prefs.library_sort);
        let view = library_view(items, sort, filter);
        let content_w = (self.viewport.0 - SIDEBAR_W - 56.0).max(560.0);
        let cols = ((content_w / 192.0).floor() as usize).max(2);
        let card_w = ((content_w - (cols as f32 - 1.0) * 16.0) / cols as f32).min(204.0);
        let row_h = card_w * 1.5 + 58.0;
        let rows = view.len().div_ceil(cols);
        let scroll_y = (-f32::from(self.scroll_lib.offset().y)).max(0.0);
        let first_row = ((scroll_y / row_h) as usize).saturating_sub(1);
        let visible_rows = ((self.viewport.1 / row_h) as usize) + 3;
        let last_row = (first_row + visible_rows).min(rows);
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .px(px(28.0))
            .pt(px(24.0));
        page = page.child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(self.section_title(title))
                .child(text(
                    tr_count(self.lang, "items_count", view.len() as u64),
                    13.0,
                    pal.muted,
                    false,
                )),
        );
        if show_controls {
            // Ordenar e filtrar clicáveis, estado das preferências
            // salvo ao trocar. Cada clique avança um passo do
            // ciclo do núcleo.
            page = page.child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .flex_wrap()
                    .child(self.chip(
                        "library-sort",
                        format!("{}: {}", self.t("sort_by"), self.t(sort.label_key())),
                        sort != LibrarySort::Name,
                        cx,
                        |app, _| {
                            app.prefs.library_sort =
                                LibrarySort::from_u8(app.prefs.library_sort).next().as_u8();
                            if !app.demo {
                                backend::save_prefs(&app.prefs);
                            }
                        },
                    ))
                    .child(self.chip(
                        "library-filter",
                        format!("{}: {}", self.t("filter"), self.t(filter.label_key())),
                        filter != LibraryFilter::All,
                        cx,
                        |app, _| {
                            app.prefs.library_filter =
                                LibraryFilter::from_u8(app.prefs.library_filter)
                                    .next()
                                    .as_u8();
                            if !app.demo {
                                backend::save_prefs(&app.prefs);
                            }
                        },
                    )),
            );
        }
        if loading {
            page = page.child(self.loading_row(self.t("loading")));
        }
        if error {
            page = page.child(
                self.error_box(self.t("error_home").to_string(), cx, |app, _| {
                    let title = app.library_title.clone();
                    let id = app.library_id.clone();
                    app.open_library(id, title);
                }),
            );
        }
        if view.is_empty() && !loading && !error {
            page = page.child(text(self.t(empty_key).to_string(), 15.0, pal.muted, false));
        }
        if first_row > 0 {
            page = page.child(div().h(px(first_row as f32 * row_h)));
        }
        for row_index in first_row..last_row {
            let mut row = div().flex().gap(px(16.0)).h(px(row_h));
            for index in view.iter().skip(row_index * cols).take(cols) {
                row = row.child(self.poster_card(&items[*index], card_w, cx));
            }
            page = page.child(row);
        }
        if last_row < rows {
            page = page.child(div().h(px((rows - last_row) as f32 * row_h)));
        }
        page.child(div().h(px(28.0)))
    }

    fn browse_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let items = self.browse_items.clone();
        let playable = Self::playable_items(&items);
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(28.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .flex_wrap()
                    .child(self.section_title(self.browse_title.clone()))
                    .child(text(
                        tr_count(self.lang, "items_count", items.len() as u64),
                        13.0,
                        pal.muted,
                        false,
                    )),
            );
        // Abas de música e de fotos.
        let tabs: Vec<(Browse, String)> = match self.page {
            Page::Music => vec![
                (Browse::Albums, self.t("albums").to_string()),
                (Browse::Artists, self.t("artists").to_string()),
                (Browse::Songs, self.t("songs").to_string()),
            ],
            Page::Photos => vec![
                (Browse::Photos, self.t("photos").to_string()),
                (Browse::PhotoAlbums, self.t("photo_albums").to_string()),
            ],
            _ => Vec::new(),
        };
        if !tabs.is_empty() {
            let mut row = div().flex().gap(px(10.0)).flex_wrap();
            for (browse, label) in tabs {
                let active = self.browse == browse;
                let title = label.clone();
                let target_page = self.page;
                row = row.child(self.chip(
                    format!("browse-tab-{label}"),
                    label,
                    active,
                    cx,
                    move |app, _| app.open_browse(target_page, browse.clone(), title.clone()),
                ));
            }
            page = page.child(row);
        }
        if !playable.is_empty() {
            let add_items = playable.clone();
            page = page.child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .flex_wrap()
                    .child(self.button(
                        "play-all",
                        format!("▶ {}", self.x("Tocar tudo", "Play all", "Reproducir todo")),
                        true,
                        cx,
                        |app, _| app.play_all(false),
                    ))
                    .child(self.button(
                        "play-shuffled",
                        format!("⇄ {}", self.t("play_shuffled")),
                        false,
                        cx,
                        |app, _| app.play_all(true),
                    ))
                    .child(self.button(
                        "add-all-queue",
                        format!("＋ {}", self.t("add_to_queue")),
                        false,
                        cx,
                        move |app, _| app.add_to_queue(add_items.clone()),
                    )),
            );
        }
        if self.browse_loading {
            page = page.child(self.loading_row(self.t("loading")));
        }
        if self.browse_error {
            let page_kind = self.page;
            let browse = self.browse.clone();
            let title = self.browse_title.clone();
            page = page.child(self.error_box(
                self.t("error_home").to_string(),
                cx,
                move |app, _| app.load_browse(page_kind, browse.clone(), title.clone(), false),
            ));
        }
        if items.is_empty() && !self.browse_loading && !self.browse_error {
            page = page.child(text(
                self.x(
                    "Nada aqui ainda nesta biblioteca.",
                    "Nothing here in this library yet.",
                    "Todavía no hay nada aquí en esta biblioteca.",
                )
                .to_string(),
                15.0,
                pal.muted,
                false,
            ));
        }
        if self.browse.is_list() {
            let mut list = div().flex().flex_col().gap(px(8.0));
            for (index, item) in items.iter().enumerate() {
                let cover = self.cover(item, "Primary", 52.0, 52.0);
                let play_items = playable.clone();
                let position = playable
                    .iter()
                    .position(|candidate| candidate.id == item.id)
                    .unwrap_or(0);
                let add_item = item.clone();
                let subtitle = [
                    item.artist_label().unwrap_or_default(),
                    item.album.clone().unwrap_or_default(),
                ]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                list = list.child(
                    div()
                        .id(SharedString::from(format!(
                            "browse-row-{index}-{}",
                            item.id
                        )))
                        .w_full()
                        .bg(rgb(pal.card))
                        .border_1()
                        .border_color(rgb(pal.border))
                        .rounded(px(12.0))
                        .p(px(10.0))
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .cursor_pointer()
                        .hover(|s| s.border_color(rgb(pal.accent)))
                        .child(
                            text(
                                item.index_number
                                    .map(|n| n.to_string())
                                    .unwrap_or_else(|| (index + 1).to_string()),
                                13.0,
                                pal.muted,
                                false,
                            )
                            .w(px(28.0)),
                        )
                        .child(cover)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(text(item.name.clone(), 15.0, pal.text, true).line_clamp(1))
                                .child(text(subtitle, 12.0, pal.muted, false).line_clamp(1)),
                        )
                        .child(text(
                            fmt_duration(item.run_time_ticks),
                            12.0,
                            pal.muted,
                            false,
                        ))
                        .child(self.button(
                            format!("browse-add-{index}"),
                            format!("＋ {}", self.t("queue")),
                            false,
                            cx,
                            move |app, _| app.add_to_queue(vec![add_item.clone()]),
                        ))
                        .child(text("▶", 17.0, pal.accent, true))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.start_queue(play_items.clone(), position, false);
                            cx.notify();
                        })),
                );
            }
            page = page.child(list);
        } else {
            let content_w = (self.viewport.0 - SIDEBAR_W - 56.0).max(560.0);
            let cols = ((content_w / 196.0).floor() as usize).max(2);
            let card_w = ((content_w - (cols as f32 - 1.0) * 16.0) / cols as f32).min(210.0);
            for chunk in items.chunks(cols) {
                let mut row = div().flex().gap(px(16.0));
                for item in chunk {
                    let cover = self.cover(item, "Primary", card_w, card_w);
                    let progress = item.progress().unwrap_or(0.0) as f32;
                    let bar = (progress > 0.0)
                        .then(|| self.progress_bar(card_w, progress, 4.0, 0x444444, pal.accent));
                    let subtitle = item
                        .artist_label()
                        .or_else(|| {
                            item.child_count.map(|count| {
                                tr_count(self.lang, "items_count", count.max(0) as u64)
                            })
                        })
                        .or_else(|| item.production_year.map(|year| year.to_string()))
                        .unwrap_or_default();
                    let clicked = item.clone();
                    let all_items = items.clone();
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("browse-card-{}", item.id)))
                            .w(px(card_w))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.92))
                            .child(
                                div()
                                    .relative()
                                    .w(px(card_w))
                                    .h(px(card_w))
                                    .child(cover)
                                    .children(bar.map(|bar| {
                                        div().absolute().left(px(0.0)).bottom(px(0.0)).child(bar)
                                    })),
                            )
                            .child(text(item.name.clone(), 14.0, pal.text, false).line_clamp(1))
                            .child(text(subtitle, 12.0, pal.muted, false).line_clamp(1))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                match clicked.item_type.as_str() {
                                    "MusicAlbum" => app.drill_browse(
                                        Browse::AlbumTracks(clicked.id.clone()),
                                        clicked.name.clone(),
                                    ),
                                    "MusicArtist" => app.drill_browse(
                                        Browse::ArtistMix(clicked.id.clone()),
                                        clicked.name.clone(),
                                    ),
                                    "Photo" => {
                                        let photos: Vec<Item> = all_items
                                            .iter()
                                            .filter(|i| i.item_type == "Photo")
                                            .cloned()
                                            .collect();
                                        let index = photos
                                            .iter()
                                            .position(|i| i.id == clicked.id)
                                            .unwrap_or(0);
                                        app.open_photo(photos, index);
                                    }
                                    "PhotoAlbum" => app.drill_browse(
                                        Browse::PhotoAlbumItems(clicked.id.clone()),
                                        clicked.name.clone(),
                                    ),
                                    "BoxSet" => app.drill_browse(
                                        Browse::CollectionItems(clicked.id.clone()),
                                        clicked.name.clone(),
                                    ),
                                    "Playlist" => app.drill_browse(
                                        Browse::PlaylistItems(clicked.id.clone()),
                                        clicked.name.clone(),
                                    ),
                                    "Audio" => {
                                        let songs = Self::playable_items(&all_items);
                                        let index = songs
                                            .iter()
                                            .position(|i| i.id == clicked.id)
                                            .unwrap_or(0);
                                        app.start_queue(songs, index, false);
                                    }
                                    _ => app.open_details(clicked.id.clone()),
                                }
                                cx.notify();
                            })),
                    );
                }
                page = page.child(row);
            }
        }
        page.child(div().h(px(12.0)))
    }

    fn queue_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let items = self.queue.items().to_vec();
        let current = self.queue.current_index();
        let shuffle = self.queue.shuffle;
        let repeat_label = match self.queue.repeat {
            RepeatMode::Off => self.t("repeat_off").to_string(),
            RepeatMode::All => self.t("repeat_all").to_string(),
            RepeatMode::One => self.t("repeat_one").to_string(),
        };
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(28.0))
            .child(self.section_title(self.t("queue").to_string()));
        if items.is_empty() {
            return page.child(text(
                self.x(
                    "A fila está vazia. Toque tudo numa lista de música, playlist ou coleção para montar a fila.",
                    "The queue is empty. Play all from a music list, playlist or collection to build it.",
                    "La cola está vacía. Reproduce todo en una lista de música, playlist o colección para armarla.",
                )
                .to_string(),
                15.0,
                pal.muted,
                false,
            ));
        }
        page = page.child(
            div()
                .flex()
                .gap(px(10.0))
                .flex_wrap()
                .child(self.chip(
                    "queue-shuffle",
                    format!("⇄ {}", self.t("shuffle")),
                    shuffle,
                    cx,
                    |app, _| {
                        let next = !app.queue.shuffle;
                        app.queue.set_shuffle(next, seed_now());
                    },
                ))
                .child(self.chip(
                    "queue-repeat",
                    format!("↻ {repeat_label}"),
                    self.queue.repeat != RepeatMode::Off,
                    cx,
                    |app, _| {
                        app.queue.repeat = match app.queue.repeat {
                            RepeatMode::Off => RepeatMode::All,
                            RepeatMode::All => RepeatMode::One,
                            RepeatMode::One => RepeatMode::Off,
                        };
                    },
                ))
                .child(
                    self.button(
                        "queue-clear",
                        self.x("Limpar fila", "Clear queue", "Vaciar cola")
                            .to_string(),
                        false,
                        cx,
                        |app, _| app.queue = PlayQueue::default(),
                    ),
                ),
        );
        for (index, item) in items.iter().enumerate() {
            let cover = self.cover(item, "Primary", 52.0, 52.0);
            let active = index == current;
            let remove_index = index;
            page = page.child(
                div()
                    .id(SharedString::from(format!("queue-row-{index}")))
                    .w_full()
                    .bg(rgb(if active { pal.card_hover } else { pal.card }))
                    .border_1()
                    .border_color(rgb(if active { pal.accent } else { pal.border }))
                    .rounded(px(12.0))
                    .p(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .cursor_pointer()
                    .child(cover)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(text(item.name.clone(), 15.0, pal.text, active).line_clamp(1))
                            .child(
                                text(
                                    if active {
                                        self.t("now_playing").to_string()
                                    } else {
                                        item.artist_label().unwrap_or_default()
                                    },
                                    12.0,
                                    if active { pal.accent } else { pal.muted },
                                    active,
                                )
                                .line_clamp(1),
                            ),
                    )
                    .child(text(
                        fmt_duration(item.run_time_ticks),
                        12.0,
                        pal.muted,
                        false,
                    ))
                    .child(self.button(
                        format!("queue-remove-{index}"),
                        "×".to_string(),
                        false,
                        cx,
                        move |app, _| {
                            let mut kept = app.queue.items().to_vec();
                            if remove_index < kept.len() {
                                kept.remove(remove_index);
                            }
                            let at = app.queue.current_index().min(kept.len().saturating_sub(1));
                            let repeat = app.queue.repeat;
                            app.queue = PlayQueue::new(kept, at);
                            app.queue.repeat = repeat;
                        },
                    ))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(item) = app.queue.set_current(index).cloned() {
                            app.play_queue_item(item);
                        }
                        cx.notify();
                    })),
            );
        }
        page
    }

    fn photo_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let Some(item) = self.photo_items.get(self.photo_index).cloned() else {
            return div().p(px(28.0)).child(text(
                self.t("photos").to_string(),
                15.0,
                pal.muted,
                false,
            ));
        };
        let width = (self.viewport.0 - SIDEBAR_W - 120.0).clamp(480.0, 1200.0);
        let height = (self.viewport.1 - 280.0).clamp(320.0, 720.0);
        let image = self.cover(&item, "Primary", width, height);
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.0))
            .p(px(28.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(self.button(
                        "photo-back",
                        format!("‹ {}", self.t("back")),
                        false,
                        cx,
                        |app, _| app.back(),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(text(item.name.clone(), 20.0, pal.text, true).line_clamp(1))
                            .child(text(
                                format!("{} / {}", self.photo_index + 1, self.photo_items.len()),
                                12.0,
                                pal.muted,
                                false,
                            )),
                    ),
            )
            .child(image)
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(self.button(
                        "photo-prev",
                        format!("‹ {}", self.x("Anterior", "Previous", "Anterior")),
                        false,
                        cx,
                        |app, _| app.photo_step(false),
                    ))
                    .child(self.button(
                        "photo-next",
                        format!("{} ›", self.x("Próxima", "Next", "Siguiente")),
                        true,
                        cx,
                        |app, _| app.photo_step(true),
                    )),
            )
    }

    fn devices_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .p(px(28.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(self.section_title(self.t("remote_sessions").to_string()))
                    .child(self.button(
                        "devices-refresh",
                        self.x("Atualizar", "Refresh", "Actualizar").to_string(),
                        false,
                        cx,
                        |app, _| app.load_devices(),
                    )),
            );
        if self.devices_loading {
            page = page.child(self.loading_row(self.t("loading")));
        }
        if self.devices_error {
            page = page.child(
                self.error_box(self.t("error_network").to_string(), cx, |app, _| {
                    app.load_devices()
                }),
            );
        }
        if self.sessions.is_empty() && !self.devices_loading {
            page = page.child(text(
                self.x(
                    "Nenhum aparelho controlável agora. Abra o RustFin ou outro cliente Jellyfin no aparelho e atualize.",
                    "No controllable device right now. Open RustFin or another Jellyfin client on the device and refresh.",
                    "Ningún dispositivo controlable ahora. Abre RustFin u otro cliente Jellyfin en el dispositivo y actualiza.",
                )
                .to_string(),
                15.0,
                pal.muted,
                false,
            ));
        }
        for session in self.sessions.clone() {
            let id = session.id.clone();
            let id_play = id.clone();
            let id_pause = id.clone();
            let id_stop = id.clone();
            let id_next = id.clone();
            let id_prev = id.clone();
            let id_vol_down = id.clone();
            let id_vol_up = id.clone();
            let id_mute = id.clone();
            let state = session.play_state.clone().unwrap_or_default();
            let volume = state.volume_level.unwrap_or(50).clamp(0, 100);
            let now = session
                .now_playing_item
                .as_ref()
                .map(|item| item.name.clone())
                .unwrap_or_else(|| {
                    self.x("Nada tocando", "Nothing playing", "Nada en reproducción")
                        .to_string()
                });
            let mut card = self
                .settings_card(session.label())
                .child(text(now, 14.0, pal.text, false))
                .child(text(
                    format!(
                        "{} · {} {}%",
                        if state.is_paused {
                            self.x("Pausado", "Paused", "Pausado")
                        } else {
                            self.x("Tocando", "Playing", "Reproduciendo")
                        },
                        self.t("volume"),
                        volume
                    ),
                    12.0,
                    pal.muted,
                    false,
                ));
            if !session.controllable() {
                card = card.child(text(
                    self.x(
                        "Este aparelho não declara controle remoto, então os comandos podem ser ignorados.",
                        "This device does not declare remote control, so commands may be ignored.",
                        "Este dispositivo no declara control remoto, así que los comandos pueden ignorarse.",
                    )
                    .to_string(),
                    12.0,
                    pal.danger,
                    false,
                ));
            }
            card = card.child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(self.button(
                        format!("dev-play-{id}"),
                        format!("▶ {}", self.t("play_on_device")),
                        true,
                        cx,
                        move |app, _| app.play_on_device(id_play.clone()),
                    ))
                    .child(self.button(
                        format!("dev-pause-{id}"),
                        "❚❚ / ▶".to_string(),
                        false,
                        cx,
                        move |app, _| {
                            app.remote_command(id_pause.clone(), PlaystateCommand::PlayPause)
                        },
                    ))
                    .child(self.button(
                        format!("dev-prev-{id}"),
                        format!("⏮ {}", self.t("previous_track")),
                        false,
                        cx,
                        move |app, _| {
                            app.remote_command(id_prev.clone(), PlaystateCommand::PreviousTrack)
                        },
                    ))
                    .child(self.button(
                        format!("dev-next-{id}"),
                        format!("{} ⏭", self.t("next_track")),
                        false,
                        cx,
                        move |app, _| {
                            app.remote_command(id_next.clone(), PlaystateCommand::NextTrack)
                        },
                    ))
                    .child(self.button(
                        format!("dev-stop-{id}"),
                        self.x("Parar", "Stop", "Detener").to_string(),
                        false,
                        cx,
                        move |app, _| app.remote_command(id_stop.clone(), PlaystateCommand::Stop),
                    ))
                    .child(self.button(
                        format!("dev-voldown-{id}"),
                        format!("{} −", self.t("volume")),
                        false,
                        cx,
                        move |app, _| {
                            let done = app
                                .x("Volume enviado.", "Volume sent.", "Volumen enviado.")
                                .to_string();
                            let target = (volume - 10).max(0) as u8;
                            let sid = id_vol_down.clone();
                            app.device_action(done, move |client| {
                                client.remote_set_volume(&sid, target)
                            });
                        },
                    ))
                    .child(self.button(
                        format!("dev-volup-{id}"),
                        format!("{} ＋", self.t("volume")),
                        false,
                        cx,
                        move |app, _| {
                            let done = app
                                .x("Volume enviado.", "Volume sent.", "Volumen enviado.")
                                .to_string();
                            let target = (volume + 10).min(100) as u8;
                            let sid = id_vol_up.clone();
                            app.device_action(done, move |client| {
                                client.remote_set_volume(&sid, target)
                            });
                        },
                    ))
                    .child(self.button(
                        format!("dev-mute-{id}"),
                        self.t("mute").to_string(),
                        false,
                        cx,
                        move |app, _| {
                            let done = app
                                .x("Comando enviado.", "Command sent.", "Comando enviado.")
                                .to_string();
                            let sid = id_mute.clone();
                            let muted = !state.is_muted;
                            app.device_action(done, move |client| {
                                client.remote_set_muted(&sid, muted)
                            });
                        },
                    )),
            );
            page = page.child(card);
        }
        // Chromecast declarado, sem botão fingindo funcionar.
        page = page.child(
            self.settings_card("Chromecast".to_string()).child(text(
                self.x(
                    "Inviável neste cliente PC por enquanto: o protocolo Google Cast exige descoberta mDNS, canal TLS com o receptor e um aplicativo receptor registrado, e nada disso existe no binário GPUI em Rust. Use Aparelhos acima para tocar em outro cliente Jellyfin da rede.",
                    "Not feasible in this PC client yet: the Google Cast protocol needs mDNS discovery, a TLS channel to the receiver and a registered receiver app, and none of that exists in the Rust GPUI binary. Use Devices above to play on another Jellyfin client on the network.",
                    "No viable en este cliente PC por ahora: el protocolo Google Cast exige descubrimiento mDNS, canal TLS con el receptor y una aplicación receptora registrada, y nada de eso existe en el binario GPUI en Rust. Usa Dispositivos arriba para reproducir en otro cliente Jellyfin de la red.",
                )
                .to_string(),
                13.0,
                pal.muted,
                false,
            )),
        );
        // SyncPlay básico pelo REST do núcleo.
        let mut sync = self
            .settings_card(self.t("syncplay_groups").to_string())
            .child(text(
                self.x(
                    "SyncPlay básico: criar, entrar, sair e mandar pausar, retomar, parar e a fila atual. Sem escutar o WebSocket do servidor, o relógio da reprodução não sincroniza sozinho entre aparelhos.",
                    "Basic SyncPlay: create, join, leave and send pause, resume, stop and the current queue. Without listening to the server WebSocket, playback timing does not sync by itself across devices.",
                    "SyncPlay básico: crear, unirse, salir y enviar pausa, reanudar, detener y la cola actual. Sin escuchar el WebSocket del servidor, el tiempo de reproducción no se sincroniza solo entre dispositivos.",
                )
                .to_string(),
                13.0,
                pal.muted,
                false,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .flex_wrap()
                    .child(self.input(Field::GroupName, self.t("group_name"), 280.0, cx))
                    .child(self.button(
                        "sync-create",
                        self.t("create_group").to_string(),
                        true,
                        cx,
                        |app, _| app.syncplay_create(),
                    )),
            );
        if self.sync_groups.is_empty() && !self.devices_loading {
            sync = sync.child(text(
                self.t("no_syncplay_groups").to_string(),
                13.0,
                pal.muted,
                false,
            ));
        }
        for group in self.sync_groups.clone() {
            let gid = group.group_id.clone();
            let joined = self.joined_group.as_deref() == Some(group.group_id.as_str());
            sync = sync.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .flex_wrap()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .flex()
                            .flex_col()
                            .child(text(group.group_name.clone(), 15.0, pal.text, true))
                            .child(text(
                                format!(
                                    "{} · {}",
                                    group.state,
                                    tr_count(
                                        self.lang,
                                        "participants_count",
                                        group.participants.len() as u64
                                    )
                                ),
                                12.0,
                                pal.muted,
                                false,
                            )),
                    )
                    .child(self.button(
                        format!("sync-join-{gid}"),
                        if joined {
                            self.t("leave_group").to_string()
                        } else {
                            self.t("join_group").to_string()
                        },
                        joined,
                        cx,
                        move |app, _| {
                            if joined {
                                app.joined_group = None;
                                let done = app
                                    .x(
                                        "Você saiu do grupo.",
                                        "You left the group.",
                                        "Saliste del grupo.",
                                    )
                                    .to_string();
                                app.device_action(done, |client| client.syncplay_leave_group());
                            } else {
                                app.joined_group = Some(gid.clone());
                                let done = app
                                    .x(
                                        "Você entrou no grupo.",
                                        "You joined the group.",
                                        "Te uniste al grupo.",
                                    )
                                    .to_string();
                                let target = gid.clone();
                                app.device_action(done, move |client| {
                                    client.syncplay_join_group(&target)
                                });
                            }
                        },
                    )),
            );
        }
        if self.joined_group.is_some() {
            sync = sync.child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(
                        self.button(
                            "sync-pause",
                            self.x("Pausar grupo", "Pause group", "Pausar grupo")
                                .to_string(),
                            false,
                            cx,
                            |app, _| {
                                let done = app
                                    .x("Pausa enviada.", "Pause sent.", "Pausa enviada.")
                                    .to_string();
                                app.device_action(done, |client| client.syncplay_pause());
                            },
                        ),
                    )
                    .child(
                        self.button(
                            "sync-resume",
                            self.x("Retomar grupo", "Resume group", "Reanudar grupo")
                                .to_string(),
                            false,
                            cx,
                            |app, _| {
                                let done = app
                                    .x("Retomada enviada.", "Resume sent.", "Reanudación enviada.")
                                    .to_string();
                                app.device_action(done, |client| client.syncplay_unpause());
                            },
                        ),
                    )
                    .child(
                        self.button(
                            "sync-stop",
                            self.x("Parar grupo", "Stop group", "Detener grupo")
                                .to_string(),
                            false,
                            cx,
                            |app, _| {
                                let done = app
                                    .x("Parada enviada.", "Stop sent.", "Detención enviada.")
                                    .to_string();
                                app.device_action(done, |client| client.syncplay_stop());
                            },
                        ),
                    )
                    .child(
                        self.button(
                            "sync-queue",
                            self.x(
                                "Enviar fila atual ao grupo",
                                "Send current queue to the group",
                                "Enviar la cola actual al grupo",
                            )
                            .to_string(),
                            true,
                            cx,
                            |app, _| {
                                let ids: Vec<String> = app
                                    .queue
                                    .items()
                                    .iter()
                                    .map(|item| item.id.clone())
                                    .collect();
                                if ids.is_empty() {
                                    let text = app
                                        .x(
                                            "Monte uma fila antes de enviar ao grupo.",
                                            "Build a queue before sending it to the group.",
                                            "Arma una cola antes de enviarla al grupo.",
                                        )
                                        .to_string();
                                    app.notice(text);
                                    return;
                                }
                                let position = app.queue.current_index() as i64;
                                let ticks = app
                                    .player
                                    .as_ref()
                                    .map(|player| (player.position * 10_000_000.0) as i64)
                                    .unwrap_or(0);
                                let done = app
                                    .x(
                                        "Fila enviada ao grupo.",
                                        "Queue sent to the group.",
                                        "Cola enviada al grupo.",
                                    )
                                    .to_string();
                                app.device_action(done, move |client| {
                                    let refs: Vec<&str> =
                                        ids.iter().map(|id| id.as_str()).collect();
                                    client.syncplay_set_queue(&refs, position, ticks)
                                });
                            },
                        ),
                    ),
            );
        }
        page.child(sync)
    }

    fn search_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .p(px(28.0))
            .child(self.section_title(self.t("search").to_string()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(self.input(Field::Search, self.t("search_hint"), 560.0, cx))
                    .children(
                        self.searching
                            .then(|| text(self.t("searching").to_string(), 13.0, pal.muted, false)),
                    ),
            );
        if self.search_error {
            page = page.child(text(
                self.t("error_network").to_string(),
                14.0,
                pal.danger,
                false,
            ));
        }
        if self.search_items.is_empty() && !self.search_text.trim().is_empty() && !self.searching {
            page = page.child(text(
                self.t("no_results").to_string(),
                15.0,
                pal.muted,
                false,
            ));
        }
        let content_w = (self.viewport.0 - SIDEBAR_W - 56.0).max(560.0);
        let cols = ((content_w / 192.0).floor() as usize).max(2);
        let card_w = ((content_w - (cols as f32 - 1.0) * 16.0) / cols as f32).min(204.0);
        for chunk in self.search_items.clone().chunks(cols) {
            let mut row = div().flex().gap(px(16.0));
            for item in chunk {
                row = row.child(self.poster_card(item, card_w, cx));
            }
            page = page.child(row);
        }
        page
    }

    fn downloads_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(28.0))
            .child(self.section_title(self.t("downloads").to_string()));
        if self.downloads.is_empty() {
            page = page
                .child(text(
                    self.t("no_downloads").to_string(),
                    16.0,
                    pal.text,
                    true,
                ))
                .child(text(
                    self.t("no_downloads_hint").to_string(),
                    13.0,
                    pal.muted,
                    false,
                ));
            return page;
        }
        for entry in self.downloads.clone() {
            let status = match entry.status {
                DownloadStatus::Queued => self.t("loading").to_string(),
                DownloadStatus::Downloading => format!(
                    "{} · {} / {}",
                    self.t("downloading"),
                    fmt_bytes(entry.done_bytes),
                    fmt_bytes(entry.total_bytes)
                ),
                DownloadStatus::Paused => format!(
                    "{} · {} / {}",
                    self.t("paused"),
                    fmt_bytes(entry.done_bytes),
                    fmt_bytes(entry.total_bytes)
                ),
                DownloadStatus::Done => format!(
                    "{} · {}",
                    self.t("downloaded"),
                    fmt_bytes(entry.total_bytes.max(entry.done_bytes))
                ),
                DownloadStatus::Failed => self.t("download_failed").to_string(),
            };
            let progress = entry.progress();
            let id = entry.item_id.clone();
            let id2 = entry.item_id.clone();
            let id3 = entry.item_id.clone();
            let entry_play = entry.clone();
            let mut actions = div().flex().gap(px(10.0));
            if entry.is_done() {
                actions = actions.child(self.button(
                    format!("dl-play-{id}"),
                    self.t("play").to_string(),
                    true,
                    cx,
                    move |app, _| app.play_downloaded(entry_play.clone()),
                ));
            } else if entry.status == DownloadStatus::Downloading {
                actions = actions.child(self.button(
                    format!("dl-pause-{id}"),
                    self.t("pause_download").to_string(),
                    false,
                    cx,
                    move |app, _| app.pause_download(&id.clone()),
                ));
            } else {
                actions = actions.child(self.button(
                    format!("dl-resume-{id}"),
                    self.t("resume_download").to_string(),
                    true,
                    cx,
                    move |app, _| app.resume_download(id.clone()),
                ));
            }
            actions = actions.child(self.button(
                format!("dl-delete-{id2}"),
                self.t("delete_download").to_string(),
                false,
                cx,
                move |app, _| app.delete_download(&id2.clone()),
            ));
            let _ = id3;
            page = page.child(
                div()
                    .w_full()
                    .bg(rgb(pal.card))
                    .border_1()
                    .border_color(rgb(pal.border))
                    .rounded(px(14.0))
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.0))
                                    .child(text(entry.title.clone(), 16.0, pal.text, true))
                                    .child(text(
                                        format!("{} · {}", entry.subtitle, status),
                                        13.0,
                                        pal.muted,
                                        false,
                                    )),
                            )
                            .child(actions),
                    )
                    .child(self.progress_bar(
                        (self.viewport.0 - SIDEBAR_W - 94.0).max(120.0),
                        progress,
                        6.0,
                        pal.chip,
                        pal.accent,
                    )),
            );
        }
        page
    }
}

impl RustFin {
    fn settings_card(&self, title: String) -> gpui::Div {
        let pal = self.pal();
        div()
            .w_full()
            .bg(rgb(pal.card))
            .border_1()
            .border_color(rgb(pal.border))
            .rounded(px(14.0))
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(text(title, 16.0, pal.text, true))
    }

    fn tailnet_card(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let status = self.tailnet_status.clone();
        let state_label = match status.state {
            TailnetState::Disabled => self.x("Desligado", "Off", "Desactivado"),
            TailnetState::Starting => {
                self.x("Subindo o nó", "Starting the node", "Arrancando el nodo")
            }
            TailnetState::NeedsLogin => self.x(
                "Aguardando login",
                "Waiting for login",
                "Esperando inicio de sesión",
            ),
            TailnetState::Running => self.x("Rodando", "Running", "En marcha"),
            TailnetState::Stopped => self.x("Parado", "Stopped", "Detenido"),
            TailnetState::Error => self.x("Erro", "Error", "Error"),
            TailnetState::Unknown => {
                self.x("Estado desconhecido", "Unknown state", "Estado desconocido")
            }
        };
        let mut card = self
            .settings_card("Tailscale".to_string())
            .child(self.toggle(
                "settings-tailnet",
                self.x(
                    "Tailscale embutido",
                    "Built-in Tailscale",
                    "Tailscale integrado",
                )
                .to_string(),
                Some(
                    self.x(
                        "Opcional. Só o tráfego do servidor passa pelo nó rustfin-pc, sem VPN do sistema. Desligado ou sem login, o acesso segue direto.",
                        "Optional. Only server traffic goes through the rustfin-pc node, with no system VPN. Off or signed out, access stays direct.",
                        "Opcional. Solo el tráfico del servidor pasa por el nodo rustfin-pc, sin VPN del sistema. Desactivado o sin sesión, el acceso sigue directo.",
                    )
                    .to_string(),
                ),
                self.tailnet_enabled,
                cx,
                |app, _| {
                    let next = !app.tailnet_enabled;
                    app.set_tailnet_enabled(next);
                },
            ))
            .child(text(
                format!("{} · {state_label}", status.hostname),
                13.0,
                if status.is_running() {
                    pal.accent
                } else {
                    pal.muted
                },
                true,
            ));
        if self.tailnet_enabled && !self.tailnet_sidecar_found && !self.demo {
            card = card.child(text(
                self.x(
                    "Sidecar rustfin-tailnet não encontrado ao lado do executável nesta instalação. O acesso direto segue valendo.",
                    "The rustfin-tailnet sidecar was not found next to the executable in this install. Direct access still works.",
                    "No se encontró el sidecar rustfin-tailnet junto al ejecutable en esta instalación. El acceso directo sigue funcionando.",
                )
                .to_string(),
                13.0,
                pal.danger,
                false,
            ));
        }
        if let Some(error) = status.error.clone() {
            card = card.child(text(error, 13.0, pal.danger, false));
        }
        if !status.is_running() && !status.health.is_empty() {
            card = card.child(text(status.health.join(" · "), 13.0, pal.muted, false));
        }
        if status.needs_login() && status.auth_url.is_none() {
            card = card.child(text(
                self.x(
                    "Pedindo a URL de login, tentando de novo se demorar.",
                    "Requesting the login URL, retrying if it takes long.",
                    "Pidiendo la URL de inicio, reintentando si tarda.",
                )
                .to_string(),
                13.0,
                pal.muted,
                false,
            ));
        }
        if status.needs_login() {
            if let Some(code) = status.login_code.clone() {
                let copy_code = code.clone();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .flex_wrap()
                        .child(text(
                            format!(
                                "{}: {code}",
                                self.x("Código de login", "Login code", "Código de inicio")
                            ),
                            16.0,
                            pal.text,
                            true,
                        ))
                        .child(
                            self.button(
                                "tailnet-copy-code",
                                self.x("Copiar código", "Copy code", "Copiar código")
                                    .to_string(),
                                false,
                                cx,
                                move |app, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        copy_code.clone(),
                                    ));
                                    let text = app
                                        .x("Código copiado.", "Code copied.", "Código copiado.")
                                        .to_string();
                                    app.notice(text);
                                },
                            ),
                        ),
                );
            }
            if let Some(url) = status.auth_url.clone() {
                card = card.child(text(url.clone(), 12.0, pal.muted, false)).child(
                    self.button(
                        "tailnet-open-login",
                        self.x(
                            "Abrir login do Tailscale",
                            "Open Tailscale login",
                            "Abrir inicio de Tailscale",
                        )
                        .to_string(),
                        true,
                        cx,
                        move |_, _| backend::open_url(&url),
                    ),
                );
            }
        }
        if status.is_running() {
            let mut lines = Vec::new();
            if let Some(name) = status.self_dns_name.clone() {
                lines.push(name);
            }
            lines.extend(status.tailscale_ips.iter().cloned());
            if !lines.is_empty() {
                card = card.child(text(lines.join(" · "), 13.0, pal.muted, false));
            }
            card = card.child(text(
                self.x(
                    "Use o nome MagicDNS ou o IP 100.x do servidor no endereço. API, capas, player e downloads passam pelo nó; se ele cair, voltam ao direto.",
                    "Use the server MagicDNS name or 100.x IP as the address. API, covers, player and downloads go through the node; if it drops, they fall back to direct.",
                    "Usa el nombre MagicDNS o la IP 100.x del servidor como dirección. API, portadas, reproductor y descargas pasan por el nodo; si cae, vuelven a directo.",
                )
                .to_string(),
                13.0,
                pal.muted,
                false,
            ));
        }
        card
    }

    fn settings_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut page = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .p(px(28.0))
            .child(self.section_title(self.t("settings").to_string()));
        // Servidor e usuário
        let mut server_card = self.settings_card(self.t("server").to_string());
        if let Some(session) = self.session.clone() {
            server_card = server_card
                .child(text(
                    friendly_server_name(
                        &session.server_name,
                        &session.server_id,
                        &session.server_url,
                    ),
                    15.0,
                    pal.text,
                    true,
                ))
                .child(text(host_of(&session.server_url), 13.0, pal.muted, false))
                .child(text(
                    tr(self.lang, "connected_as").replace("{user}", &session.user_name),
                    13.0,
                    pal.muted,
                    false,
                ));
        }
        let auto = self.prefs.auto_connect;
        server_card = server_card
            .child(self.toggle(
                "settings-auto",
                self.t("auto_connect").to_string(),
                Some(self.t("auto_connect_hint").to_string()),
                auto,
                cx,
                |app, _| {
                    app.prefs.auto_connect = !app.prefs.auto_connect;
                    if !app.demo {
                        backend::save_prefs(&app.prefs);
                    }
                },
            ))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(self.button(
                        "change-server",
                        self.t("change_server").to_string(),
                        false,
                        cx,
                        |app, _| {
                            app.page = Page::Connect;
                            app.stack = vec![Page::Connect];
                            app.discover_servers();
                        },
                    ))
                    .child(self.button(
                        "sign-out",
                        self.t("sign_out").to_string(),
                        false,
                        cx,
                        |app, _| {
                            if app.demo {
                                app.exit_demo();
                            } else {
                                app.sign_out();
                            }
                        },
                    )),
            );
        page = page.child(server_card);
        let tailnet_card = self.tailnet_card(cx);
        page = page.child(tailnet_card);
        // Perfis
        let mut profiles_card = self.settings_card(self.t("profiles").to_string());
        if self.prefs.profiles.is_empty() && !self.demo {
            profiles_card = profiles_card.child(text(
                self.t("current_profile").to_string(),
                13.0,
                pal.muted,
                false,
            ));
        }
        for profile in self.prefs.profiles.clone() {
            let current = self
                .session
                .as_ref()
                .map(|s| s.user_id == profile.user_id && s.server_id == profile.server_id)
                .unwrap_or(false);
            let target = profile.clone();
            profiles_card = profiles_card.child(
                div()
                    .id(SharedString::from(format!(
                        "profile-{}-{}",
                        profile.server_id, profile.user_id
                    )))
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(rgb(pal.input))
                    .border_1()
                    .border_color(rgb(if current { pal.accent } else { pal.border }))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(pal.accent)))
                    .child(
                        div()
                            .w(px(36.0))
                            .h(px(36.0))
                            .rounded_full()
                            .bg(rgb(0x0e7c66))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(text(initials(&profile.user_name), 13.0, 0xffffff, true)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(text(profile.user_name.clone(), 14.0, pal.text, true))
                            .child(text(
                                friendly_server_name(
                                    &profile.server_name,
                                    &profile.server_id,
                                    &profile.server_url,
                                ),
                                12.0,
                                pal.muted,
                                false,
                            )),
                    )
                    .children(current.then(|| {
                        text(
                            self.t("current_profile").to_string(),
                            12.0,
                            pal.accent,
                            true,
                        )
                    }))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.switch_profile(target.clone());
                        cx.notify();
                    })),
            );
        }
        profiles_card = profiles_card.child(self.button(
            "add-profile",
            self.t("add_profile").to_string(),
            false,
            cx,
            |app, _| {
                app.page = Page::Connect;
                app.stack = vec![Page::Connect];
                app.discover_servers();
            },
        ));
        page = page.child(profiles_card);
        // Idioma e aparência
        let mut lang_row = div().flex().gap(px(10.0)).flex_wrap();
        for (code, label) in [
            ("", self.t("language_system").to_string()),
            ("pt", "Português".to_string()),
            ("en", "English".to_string()),
            ("es", "Español".to_string()),
        ] {
            let active = self.prefs.lang == code;
            lang_row = lang_row.child(self.chip(
                format!("lang-{code}"),
                label,
                active,
                cx,
                move |app, _| {
                    app.prefs.lang = code.to_string();
                    app.lang = if code.is_empty() {
                        Lang::from_system(&std::env::var("LANG").unwrap_or_default())
                    } else {
                        Lang::from_system(code)
                    };
                    if !app.demo {
                        backend::save_prefs(&app.prefs);
                    }
                },
            ));
        }
        let mut theme_row = div().flex().gap(px(10.0)).flex_wrap();
        for (theme, key) in [
            (Theme::Dark, "theme_dark"),
            (Theme::Light, "theme_light"),
            (Theme::Oled, "theme_oled"),
        ] {
            theme_row = theme_row.child(self.chip(
                format!("theme-{key}"),
                self.t(key).to_string(),
                self.theme == theme,
                cx,
                move |app, _| {
                    app.theme = theme;
                    app.prefs.theme = theme.to_pref();
                    if !app.demo {
                        backend::save_prefs(&app.prefs);
                    }
                },
            ));
        }
        page = page.child(
            self.settings_card(self.t("appearance").to_string())
                .child(text(self.t("language").to_string(), 13.0, pal.muted, true))
                .child(lang_row)
                .child(text(
                    self.t("appearance").to_string(),
                    13.0,
                    pal.muted,
                    true,
                ))
                .child(theme_row),
        );
        // Reprodução
        let mut quality_row = div().flex().gap(px(10.0)).flex_wrap();
        for index in QUALITY_ORDER {
            quality_row = quality_row.child(self.chip(
                format!("quality-{index}"),
                quality_label(self.lang, index),
                self.prefs.quality == index,
                cx,
                move |app, _| {
                    app.prefs.quality = index;
                    if !app.demo {
                        backend::save_prefs(&app.prefs);
                    }
                },
            ));
        }
        let lang_options = |app: &RustFin, current: &str, kind: &str, cx: &mut Context<RustFin>| {
            let mut row = div().flex().gap(px(10.0)).flex_wrap();
            let mut options: Vec<(&str, String)> = vec![("", app.t("lang_default").to_string())];
            if kind == "subtitle" {
                options.push(("off", app.t("subtitle_none").to_string()));
            }
            options.push(("por", "Português".into()));
            options.push(("eng", "English".into()));
            options.push(("spa", "Español".into()));
            for (code, label) in options {
                let kind = kind.to_string();
                row = row.child(app.chip(
                    format!("{kind}-lang-{code}"),
                    label,
                    current == code,
                    cx,
                    move |app, _| {
                        if kind == "audio" {
                            app.prefs.audio_lang = code.to_string();
                        } else {
                            app.prefs.subtitle_lang = code.to_string();
                        }
                        if !app.demo {
                            backend::save_prefs(&app.prefs);
                        }
                    },
                ));
            }
            row
        };
        let audio_row = lang_options(self, &self.prefs.audio_lang.clone(), "audio", cx);
        let subtitle_row = lang_options(self, &self.prefs.subtitle_lang.clone(), "subtitle", cx);
        page = page.child(
            self.settings_card(self.t("playback").to_string())
                .child(text(
                    self.t("default_quality").to_string(),
                    13.0,
                    pal.muted,
                    true,
                ))
                .child(quality_row)
                .child(text(
                    self.t("default_audio").to_string(),
                    13.0,
                    pal.muted,
                    true,
                ))
                .child(audio_row)
                .child(text(
                    self.t("default_subtitles").to_string(),
                    13.0,
                    pal.muted,
                    true,
                ))
                .child(subtitle_row)
                .child(self.toggle(
                    "settings-autoplay-next",
                    self.t("autoplay_next").to_string(),
                    None,
                    self.prefs.autoplay_next,
                    cx,
                    |app, _| {
                        app.prefs.autoplay_next = !app.prefs.autoplay_next;
                        if !app.demo {
                            backend::save_prefs(&app.prefs);
                        }
                    },
                )),
        );
        // Iniciar com o Windows, só no Windows e refletindo o
        // registro de verdade: gravação que falhar não muda o
        // interruptor, ele reverte sozinho no redesenho.
        if cfg!(windows) {
            page = page.child(
                self.settings_card(self.t("autostart").to_string())
                    .child(self.toggle(
                        "settings-autostart",
                        self.t("autostart").to_string(),
                        None,
                        self.autostart_enabled,
                        cx,
                        |app, _| {
                            let next = !app.autostart_enabled;
                            if platform::set_autostart(next, app.start_minimized) {
                                app.autostart_enabled = next;
                            } else {
                                let text = app
                                    .x(
                                        "Não foi possível gravar o início com o Windows.",
                                        "Could not save the Windows startup setting.",
                                        "No se pudo guardar el inicio con Windows.",
                                    )
                                    .to_string();
                                app.notice(text);
                            }
                        },
                    ))
                    .child(
                        self.toggle(
                            "settings-start-minimized",
                            self.t("start_minimized").to_string(),
                            Some(
                                self.x(
                                    "Ligar esta opção também liga o início com o Windows.",
                                    "Turning this on also turns on starting with Windows.",
                                    "Activar esta opción también activa el inicio con Windows.",
                                )
                                .to_string(),
                            ),
                            self.start_minimized,
                            cx,
                            |app, _| {
                                let next_minimized = !app.start_minimized;
                                let next_enabled = app.autostart_enabled || next_minimized;
                                if platform::set_autostart(next_enabled, next_minimized) {
                                    app.autostart_enabled = next_enabled;
                                    app.start_minimized = next_minimized;
                                } else {
                                    let text = app
                                        .x(
                                            "Não foi possível gravar o início com o Windows.",
                                            "Could not save the Windows startup setting.",
                                            "No se pudo guardar el inicio con Windows.",
                                        )
                                        .to_string();
                                    app.notice(text);
                                }
                            },
                        ),
                    ),
            );
        }
        // Exportar ajustes sem segredos, na pasta de dados.
        page = page.child(
            self.settings_card(self.t("export_settings").to_string())
                .child(text(
                    self.t("export_settings_hint").to_string(),
                    13.0,
                    pal.muted,
                    false,
                ))
                .child(self.button(
                    "export-settings",
                    self.t("export_settings").to_string(),
                    false,
                    cx,
                    |app, _| app.export_settings(),
                )),
        );
        let subtitle_controls = self.subtitle_style_controls(cx);
        page = page.child(
            self.settings_card(
                self.x(
                    "Legenda no player",
                    "Player subtitles",
                    "Subtítulos en el reproductor",
                )
                .to_string(),
            )
            .child(subtitle_controls),
        );
        // Atualização: nunca só aviso, baixa de verdade com progresso.
        let update_label = match &self.update {
            UpdateState::Idle if platform::is_store_package() => {
                format!(
                    "{} {} · {}",
                    self.t("version"),
                    backend::VERSION,
                    self.t("store_updates")
                )
            }
            UpdateState::Idle => format!("{} {}", self.t("version"), backend::VERSION),
            UpdateState::Store => self.t("store_updates").to_string(),
            UpdateState::Checking => self.t("loading").to_string(),
            UpdateState::UpToDate => self.t("up_to_date").to_string(),
            UpdateState::Downloading(version, done, total) => format!(
                "{} {} · {} / {}",
                self.t("downloading_update"),
                version,
                fmt_bytes(*done),
                fmt_bytes(*total)
            ),
            UpdateState::Ready(version) => {
                format!("{} {}", self.t("update_ready"), version)
            }
            UpdateState::NoAsset(version) => {
                format!("{} ({})", self.t("update_no_asset"), version)
            }
            UpdateState::Failed => self.t("update_failed").to_string(),
        };
        let update_progress = match &self.update {
            UpdateState::Downloading(_, done, total) if *total > 0 => {
                Some(*done as f32 / *total as f32)
            }
            _ => None,
        };
        let mut update_card = self
            .settings_card(self.t("check_updates").to_string())
            .child(text(update_label, 13.0, pal.muted, false));
        if let Some(progress) = update_progress {
            update_card = update_card.child(self.progress_bar(
                (self.viewport.0 - SIDEBAR_W - 98.0).max(120.0),
                progress,
                6.0,
                pal.chip,
                pal.accent,
            ));
        }
        update_card = update_card.child(
            div()
                .flex()
                .gap(px(10.0))
                .child(self.button(
                    "check-updates",
                    if platform::is_store_package() {
                        self.t("open_store_updates").to_string()
                    } else {
                        self.t("check_updates").to_string()
                    },
                    true,
                    cx,
                    |app, _| app.check_update(),
                ))
                .child(self.button(
                    "quit-app",
                    self.t("quit_app").to_string(),
                    false,
                    cx,
                    |app, _| {
                        app.stop_player(true);
                        if let Some(manager) = app.tailnet_manager.as_mut() {
                            let _ = manager.stop();
                        }
                        std::process::exit(0);
                    },
                )),
        );
        page.child(update_card)
    }

    fn track_label(&self, kind: &str, index: Option<i64>) -> String {
        let source = self
            .player
            .as_ref()
            .and_then(|p| p.source.clone())
            .or_else(|| {
                self.details
                    .as_ref()
                    .and_then(|d| d.media_sources.first().cloned())
            });
        match (source, index) {
            (Some(source), Some(index)) => source
                .media_streams
                .iter()
                .find(|s| s.index == index)
                .map(|s| s.label())
                .unwrap_or_else(|| self.t("lang_default").to_string()),
            _ => {
                if kind == "Subtitle" {
                    self.t("subtitle_none").to_string()
                } else {
                    self.t("lang_default").to_string()
                }
            }
        }
    }

    fn details_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let Some(item) = self.details.clone() else {
            return div().p(px(28.0)).child(self.loading_row(self.t("loading")));
        };
        let content_w = (self.viewport.0 - SIDEBAR_W).max(640.0);
        let backdrop = self.cover(&item, "Backdrop", content_w, 500.0);
        let poster = self.cover(&item, "Primary", 220.0, 330.0);
        let mut meta: Vec<String> = Vec::new();
        if let Some(year) = item.production_year {
            meta.push(year.to_string());
        }
        let duration = fmt_duration(item.run_time_ticks);
        if !duration.is_empty() {
            meta.push(duration);
        }
        if !item.genres.is_empty() {
            meta.push(item.genres.join(", "));
        }
        if let Some(rating) = item.community_rating {
            meta.push(tr(self.lang, "rating").replace(
                "{rating}",
                &format!("{rating:.1}").replace('.', if self.lang == Lang::En { "." } else { "," }),
            ));
        }
        if let Some(source) = item.media_sources.first() {
            let summary = source.video_summary();
            if !summary.is_empty() {
                meta.push(summary);
            }
        }
        let favorite = item
            .user_data
            .as_ref()
            .map(|d| d.is_favorite)
            .unwrap_or(false);
        let watched = item.user_data.as_ref().map(|d| d.played).unwrap_or(false);
        let play_item = item.clone();
        let download_item = item.clone();
        let queue_item = item.clone();
        let device_item = item.clone();
        let mut info = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(text(item.name.clone(), 44.0, 0xffffff, true))
            .child(text(meta.join(" · "), 15.0, 0xe8e8e8, false));
        if let Some(overview) = item.overview.clone() {
            info = info.child(
                text(overview, 15.0, 0xf2f2f2, false)
                    .max_w(px(820.0))
                    .line_clamp(4),
            );
        }
        if self.details_loading {
            info = info.child(self.loading_row(self.t("loading")));
        }
        if self.details_error {
            let id = item.id.clone();
            info = info.child(self.error_box(
                self.t("error_details").to_string(),
                cx,
                move |app, _| app.open_details(id.clone()),
            ));
        }
        info = info.child(
            div()
                .flex()
                .gap(px(12.0))
                .flex_wrap()
                .child(self.button(
                    "watch",
                    format!("▶ {}", self.t("watch")),
                    true,
                    cx,
                    move |app, _| app.play_item(play_item.clone(), false),
                ))
                .child(self.button(
                    "favorite",
                    format!(
                        "{} {}",
                        if favorite { "♥" } else { "♡" },
                        self.t("favorite")
                    ),
                    false,
                    cx,
                    |app, _| app.toggle_favorite(),
                ))
                .child(self.button(
                    "watched",
                    format!("{} {}", if watched { "✓" } else { "○" }, self.t("watched")),
                    false,
                    cx,
                    |app, _| app.toggle_watched(),
                ))
                .child(self.button(
                    "download",
                    format!("⬇ {}", self.t("download")),
                    false,
                    cx,
                    move |app, _| app.start_download(download_item.clone()),
                ))
                .child(self.button(
                    "add-queue-details",
                    format!("＋ {}", self.t("add_to_queue")),
                    false,
                    cx,
                    move |app, _| app.add_to_queue(vec![queue_item.clone()]),
                ))
                .child(self.button(
                    "play-device-details",
                    format!("▭ {}", self.t("play_on_device")),
                    false,
                    cx,
                    move |app, _| {
                        app.pending_remote_item = Some(device_item.clone());
                        app.load_devices();
                    },
                ))
                .child(
                    self.button("more", self.t("more").to_string(), false, cx, |app, _| {
                        app.panel = Panel::More
                    }),
                ),
        );
        // Seletores de áudio e legenda, como na prévia.
        for (kind, key, panel) in [
            ("Audio", "audio", Panel::Audio),
            ("Subtitle", "subtitle_track", Panel::Subtitle),
        ] {
            let index = if kind == "Audio" {
                self.audio_index
            } else {
                self.subtitle_index
            };
            let label = self.track_label(kind, index);
            info = info.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .child(text(self.t(key).to_string(), 14.0, 0xd8d8d8, false).w(px(90.0)))
                    .child(
                        div()
                            .id(SharedString::from(format!("selector-{kind}")))
                            .w(px(420.0))
                            .max_w(px(420.0))
                            .h(px(42.0))
                            .px(px(16.0))
                            .rounded(px(8.0))
                            .bg(gpui::rgba(0x1c1c1ce6))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.9))
                            .child(
                                text(label, 14.0, 0xffffff, false)
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .line_clamp(1),
                            )
                            .child(text("⌄", 16.0, 0xffffff, true))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.panel = panel;
                                cx.notify();
                            })),
                    ),
            );
        }
        let mut page = div().w_full().flex().flex_col().child(
            div()
                .relative()
                .w_full()
                .h(px(500.0))
                .flex_shrink_0()
                .overflow_hidden()
                .child(div().absolute().inset_0().child(backdrop))
                .child(div().absolute().inset_0().bg(linear_gradient(
                    90.0,
                    linear_color_stop(gpui::rgba(0x000000cc), 0.0),
                    linear_color_stop(gpui::rgba(0x00000033), 1.0),
                )))
                .child(
                    div()
                        .relative()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(36.0))
                        .px(px(40.0))
                        .py(px(32.0))
                        .child(poster)
                        .child(info),
                ),
        );
        // Temporadas e episódios
        if item.item_type == "Series" {
            let mut seasons_row = div().flex().gap(px(10.0)).flex_wrap();
            for (index, season) in self.seasons.clone().iter().enumerate() {
                let label = season
                    .index_number
                    .map(|n| tr_count(self.lang, "season", n.max(0) as u64))
                    .unwrap_or_else(|| season.name.clone());
                seasons_row = seasons_row.child(self.chip(
                    format!("season-{index}"),
                    label,
                    self.season_index == index,
                    cx,
                    move |app, _| {
                        app.season_index = index;
                        app.load_episodes();
                    },
                ));
            }
            page = page.child(
                div()
                    .p(px(28.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .flex_wrap()
                            .child(self.section_title(self.t("episodes").to_string()))
                            .child(self.button(
                                "episodes-play-all",
                                format!(
                                    "▶ {}",
                                    self.x("Tocar tudo", "Play all", "Reproducir todo")
                                ),
                                true,
                                cx,
                                |app, _| {
                                    let episodes = app.episodes.clone();
                                    app.start_queue(episodes, 0, false);
                                },
                            ))
                            .child(self.button(
                                "episodes-shuffled",
                                format!("⇄ {}", self.t("play_shuffled")),
                                false,
                                cx,
                                |app, _| {
                                    let episodes = app.episodes.clone();
                                    app.start_queue(episodes, 0, true);
                                },
                            )),
                    )
                    .child(seasons_row),
            );
            let mut episodes = div().px(px(28.0)).flex().flex_col().gap(px(10.0));
            for episode in self.episodes.clone() {
                let cover = self.cover(&episode, "Primary", 160.0, 90.0);
                let play_episode = episode.clone();
                episodes = episodes.child(
                    div()
                        .id(SharedString::from(format!("episode-{}", episode.id)))
                        .w_full()
                        .bg(rgb(pal.card))
                        .border_1()
                        .border_color(rgb(pal.border))
                        .rounded(px(12.0))
                        .p(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(16.0))
                        .cursor_pointer()
                        .hover(|s| s.border_color(rgb(pal.accent)))
                        .child(cover)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(text(
                                    format!(
                                        "{} · {}",
                                        tr_count(
                                            self.lang,
                                            "episode_label",
                                            episode.index_number.unwrap_or(0).max(0) as u64,
                                        ),
                                        episode.name
                                    ),
                                    15.0,
                                    pal.text,
                                    true,
                                ))
                                .child(text(
                                    fmt_duration(episode.run_time_ticks),
                                    12.0,
                                    pal.muted,
                                    false,
                                ))
                                .children(episode.overview.clone().map(|overview| {
                                    text(overview, 13.0, pal.muted, false).line_clamp(2)
                                })),
                        )
                        .child(text("▶", 18.0, pal.accent, true))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.play_item(play_episode.clone(), false);
                            cx.notify();
                        })),
                );
            }
            page = page.child(episodes);
        }
        // Títulos parecidos, calculados no aparelho.
        if self.similar_for == item.id && !self.similar_items.is_empty() {
            let similar = self.similar_items.clone();
            let mut row = div()
                .flex()
                .gap(px(14.0))
                .id("row-similar")
                .overflow_x_scroll();
            for title in similar.iter() {
                row = row.child(self.poster_card(title, 150.0, cx));
            }
            page = page.child(
                div()
                    .p(px(28.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(self.section_title(self.t("similar_titles").to_string()))
                    .child(row),
            );
        }
        // Elenco e equipe
        if !item.people.is_empty() {
            let mut cast = div()
                .flex()
                .gap(px(22.0))
                .id("row-cast")
                .overflow_x_scroll();
            for person in item.cast().to_vec() {
                cast = cast.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .flex_shrink_0()
                        .child(self.person_photo(&person))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(text(person.name.clone(), 14.0, pal.text, false))
                                .child(text(
                                    person.role.clone().unwrap_or_default(),
                                    12.0,
                                    pal.muted,
                                    false,
                                )),
                        ),
                );
            }
            page = page.child(
                div()
                    .p(px(28.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(self.section_title(self.t("cast").to_string()))
                    .child(cast),
            );
        }
        page.child(div().h(px(20.0)))
    }
}

impl RustFin {
    /// Miniatura do trickplay sobre a barra de progresso. A folha
    /// do servidor é recortada na miniatura da posição sob o
    /// cursor. Sem trickplay no servidor, mostra só o tempo.
    fn trickplay_preview(&mut self, fraction: f64, bar_w: f32) -> gpui::Div {
        let (item_id, duration, info) = match self.player.as_ref() {
            Some(player) => (
                player.item_id.clone(),
                player.duration,
                player.trickplay.clone(),
            ),
            None => (String::new(), 0.0, None),
        };
        let at = duration * fraction.clamp(0.0, 1.0);
        let thumb_w = 160.0_f32;
        let thumb_h = 90.0_f32;
        let left = (bar_w * fraction as f32 - thumb_w / 2.0).clamp(0.0, (bar_w - thumb_w).max(0.0));
        let mut image_box = div()
            .w(px(thumb_w))
            .h(px(thumb_h))
            .rounded(px(8.0))
            .overflow_hidden()
            .bg(rgb(0x1c1c1c))
            .flex()
            .items_center()
            .justify_center()
            .child(text(fmt_time(at), 14.0, 0xffffff, true));
        if let Some(info) = info {
            if let Some(thumb) = info.thumbnail_at_ms((at * 1000.0) as i64) {
                let key = format!("trickplay:{item_id}:{}:{}", thumb.tile_index, thumb.index);
                if !self.images.contains_key(&key) && !self.demo {
                    if let Some(session) = self.session.clone() {
                        if self.image_pending.insert(key.clone()) {
                            let client = backend::client_for(&session);
                            let url =
                                client.trickplay_tile_url(&item_id, info.width, thumb.tile_index);
                            let tx = self.tx.clone();
                            let key_thread = key.clone();
                            std::thread::spawn(move || {
                                let transport = HttpTransport::new();
                                if let Some(bytes) = transport.bytes(&url) {
                                    if let Some(image) = backend::decode_crop(
                                        &bytes,
                                        thumb.x.max(0) as u32,
                                        thumb.y.max(0) as u32,
                                        info.width.max(1) as u32,
                                        info.height.max(1) as u32,
                                    ) {
                                        let _ = tx.send(Msg::Image(key_thread, image));
                                    }
                                }
                            });
                        }
                    }
                }
                if let Some(image) = self.images.get(&key) {
                    image_box = div()
                        .w(px(thumb_w))
                        .h(px(thumb_h))
                        .rounded(px(8.0))
                        .overflow_hidden()
                        .child(
                            img(image.clone())
                                .w(px(thumb_w))
                                .h(px(thumb_h))
                                .object_fit(ObjectFit::Cover),
                        );
                }
            }
        }
        div()
            .absolute()
            .bottom(px(30.0))
            .left(px(left))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .child(image_box)
            .child(
                div()
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(gpui::rgba(0x000000d9))
                    .child(text(fmt_time(at), 12.0, 0xffffff, true)),
            )
    }

    fn player_screen(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let Some(player) = self.player.as_ref() else {
            return div()
                .size_full()
                .bg(rgb(0x000000))
                .flex()
                .items_center()
                .justify_center()
                .child(self.loading_row(self.t("loading")));
        };
        let (
            title,
            subtitle,
            position,
            duration,
            buffered,
            playing,
            buffering,
            error,
            demo,
            audio_only,
            segments,
            dismissed_segment,
        ) = (
            player.title.clone(),
            player.subtitle.clone(),
            player.position,
            player.duration,
            player.buffered,
            player.playing,
            player.buffering,
            player.error.clone(),
            player.demo,
            player.audio_only,
            player.segments.clone(),
            player.dismissed_segment.clone(),
        );
        let active = active_segment(&segments, (position * 10_000_000.0) as i64)
            .filter(|segment| dismissed_segment.as_deref() != Some(segment.id.as_str()))
            .cloned();
        let shown_position = self.seek_preview.unwrap_or(position);
        let (fraction, buffered_fraction) =
            seek_bar_fractions(position, self.seek_preview, buffered, duration);
        let remaining = (duration - position).max(0.0);
        // Erro sempre mostra a interface, com o tentar de novo.
        let controls_visible = self.player_controls_visible || error.is_some();
        let mut middle = div()
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .bg(rgb(0x000000))
            .overflow_hidden();
        if demo || audio_only {
            // Demo e música: capa no lugar do vídeo, controles
            // reais e progresso andando.
            let item = Item {
                id: player.item_id.clone(),
                name: title.clone(),
                ..Default::default()
            };
            let backdrop = self.cover(
                &item,
                if audio_only { "Primary" } else { "Backdrop" },
                self.viewport.0,
                self.viewport.1,
            );
            middle = middle.child(div().absolute().inset_0().child(backdrop));
            middle = middle.child(div().absolute().inset_0().bg(gpui::rgba(0x00000066)));
        }
        let player_focus = self.player_focus;
        let circle = |id: &str,
                      label: String,
                      size: f32,
                      focused: bool,
                      cx: &mut Context<RustFin>,
                      action: fn(&mut RustFin)| {
            div()
                .id(SharedString::from(id.to_string()))
                .w(px(size))
                .h(px(size))
                .rounded_full()
                .border_2()
                .border_color(if focused {
                    rgb(0xd8b4fe)
                } else {
                    gpui::rgba(0x00000000)
                })
                .bg(gpui::rgba(0x000000cc))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .child(text(
                    label,
                    if size > 80.0 { 26.0 } else { 16.0 },
                    0xffffff,
                    true,
                ))
                .on_click(cx.listener(move |app, _, _, cx| {
                    action(app);
                    cx.notify();
                }))
        };
        if controls_visible {
            middle = middle.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(44.0))
                    .child(circle(
                        "seek-back",
                        "-10".into(),
                        72.0,
                        player_focus == PlayerFocus::Back10,
                        cx,
                        |app| app.player_seek(-10.0),
                    ))
                    .child(circle(
                        "play-pause",
                        if playing {
                            "❚❚".into()
                        } else {
                            "▶".into()
                        },
                        96.0,
                        player_focus == PlayerFocus::Toggle,
                        cx,
                        |app| app.player_toggle(),
                    ))
                    .child(circle(
                        "seek-forward",
                        "+10".into(),
                        72.0,
                        player_focus == PlayerFocus::Fwd10,
                        cx,
                        |app| app.player_seek(10.0),
                    )),
            );
        } else {
            // Interface fechada: clicar no vídeo reabre a
            // interface sem retomar nem pausar.
            middle = middle.child(
                div()
                    .id("player-show-controls")
                    .absolute()
                    .inset_0()
                    .cursor_pointer()
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.player_controls_visible = true;
                        app.sync_video_child();
                        cx.notify();
                    })),
            );
        }
        if demo {
            middle = middle.child(
                div()
                    .absolute()
                    .bottom(px(24.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(16.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x000000d9))
                            .child(text(
                                "A maré leva, mas também devolve.".to_string(),
                                18.0 * self.subtitle_style.scale,
                                u32::from_str_radix(
                                    self.subtitle_style.color.trim_start_matches('#'),
                                    16,
                                )
                                .unwrap_or(0xffffff),
                                false,
                            )),
                    ),
            );
        }
        if let Some(segment) = active.filter(|_| controls_visible) {
            let label = match segment.kind() {
                Some(rustfin_core::MediaSegmentType::Intro) => self.t("skip_intro").to_string(),
                Some(rustfin_core::MediaSegmentType::Outro) => self.t("skip_credits").to_string(),
                Some(rustfin_core::MediaSegmentType::Recap) => self.t("skip_recap").to_string(),
                _ => self
                    .x("Pular trecho", "Skip segment", "Saltar segmento")
                    .to_string(),
            };
            let segment_id = segment.id.clone();
            middle = middle.child(
                div()
                    .absolute()
                    .bottom(px(28.0))
                    .right(px(28.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(self.button(
                        "skip-segment",
                        format!("{label} ⏭"),
                        true,
                        cx,
                        |app, _| app.skip_segment(),
                    ))
                    .child(
                        div()
                            .id("skip-dismiss")
                            .w(px(36.0))
                            .h(px(36.0))
                            .rounded_full()
                            .bg(gpui::rgba(0x000000cc))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(text("×", 18.0, 0xffffff, true))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                if let Some(player) = app.player.as_mut() {
                                    player.dismissed_segment = Some(segment_id.clone());
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        if buffering {
            middle = middle.child(
                div()
                    .absolute()
                    .top(px(20.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(16.0))
                            .py(px(8.0))
                            .rounded_full()
                            .bg(gpui::rgba(0x000000cc))
                            .child(text(self.t("buffering").to_string(), 13.0, 0xffffff, false)),
                    ),
            );
        }
        if let Some(error) = error {
            middle = middle.child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::rgba(0x000000e6))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(16.0))
                    .px(px(40.0))
                    .child(text(error, 16.0, 0xffffff, false).max_w(px(720.0)))
                    .child(self.button(
                        "player-retry",
                        self.t("retry").to_string(),
                        true,
                        cx,
                        |app, _| app.retry_player(),
                    )),
            );
        }
        let bar_w = (self.viewport.0 - 220.0).max(200.0);
        let control_button = |app: &RustFin,
                              id: &str,
                              label: String,
                              panel: Panel,
                              focused: bool,
                              cx: &mut Context<RustFin>| {
            div()
                .id(SharedString::from(id.to_string()))
                .px(px(18.0))
                .py(px(10.0))
                .rounded_full()
                .border_2()
                .border_color(if focused {
                    rgb(0xd8b4fe)
                } else {
                    gpui::rgba(0x00000000)
                })
                .cursor_pointer()
                .child(text(label, 14.0, 0xffffff, false))
                .hover(|s| s.bg(rgb(0x262626)))
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.panel = if app.panel == panel {
                        Panel::None
                    } else {
                        panel
                    };
                    cx.notify();
                }))
                .text_color(rgb(app.pal().text))
        };
        let top_bar = div()
            .h(px(64.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(16.0))
            .px(px(20.0))
            .child(
                div()
                    .id("player-back")
                    .w(px(42.0))
                    .h(px(42.0))
                    .rounded_full()
                    .border_2()
                    .border_color(if player_focus == PlayerFocus::Back {
                        rgb(0xd8b4fe)
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x262626)))
                    .child(text("‹", 30.0, 0xffffff, true))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.back();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(text(title, 20.0, 0xffffff, true))
                    .child(text(
                        format!(
                            "{} · {}",
                            subtitle,
                            tr_count(self.lang, "minutes_left", (remaining / 60.0) as u64)
                                .replace("{minutes}", &((remaining / 60.0) as u64).to_string(),)
                        ),
                        12.0,
                        0xb8b8b8,
                        false,
                    )),
            )
            .child(div().flex_1())
            .children(
                self.demo
                    .then(|| text(self.t("demo_mode").to_string(), 12.0, pal.accent, true)),
            );
        let bottom_bar = div()
            .h(px(118.0))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(14.0))
            .px(px(24.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .child(text(fmt_time(shown_position), 13.0, 0xffffff, false).w(px(64.0)))
                    .child(
                        div()
                            .relative()
                            .w(px(bar_w))
                            .h(px(22.0))
                            .children(
                                self.seek_hover
                                    .map(|hover| self.trickplay_preview(hover, bar_w)),
                            )
                            .child(
                                div()
                                    .id("progress")
                                    .w(px(bar_w))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .rounded(px(8.0))
                                    .border_2()
                                    .border_color(if player_focus == PlayerFocus::Seek {
                                        rgb(0xd8b4fe)
                                    } else {
                                        gpui::rgba(0x00000000)
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                                            let x = f32::from(event.position.x);
                                            let fraction =
                                                ((x - 104.0) / bar_w).clamp(0.0, 1.0) as f64;
                                            app.player_focus = PlayerFocus::Seek;
                                            app.seek_dragging = true;
                                            app.seek_hover = Some(fraction);
                                            if let Some(player) = app.player.as_ref() {
                                                if player.duration > 0.0 {
                                                    app.seek_preview =
                                                        Some(fraction * player.duration);
                                                }
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(
                                        move |app, event: &MouseMoveEvent, _, cx| {
                                            let x = f32::from(event.position.x);
                                            let fraction =
                                                ((x - 104.0) / bar_w).clamp(0.0, 1.0) as f64;
                                            app.seek_hover = Some(fraction);
                                            if app.seek_dragging {
                                                if let Some(player) = app.player.as_ref() {
                                                    if player.duration > 0.0 {
                                                        app.seek_preview =
                                                            Some(fraction * player.duration);
                                                    }
                                                }
                                            }
                                            cx.notify();
                                        },
                                    ))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |app, event: &MouseUpEvent, _, cx| {
                                            if app.seek_dragging {
                                                let x = f32::from(event.position.x);
                                                let fraction =
                                                    ((x - 104.0) / bar_w).clamp(0.0, 1.0) as f64;
                                                app.seek_dragging = false;
                                                app.seek_preview = None;
                                                app.player_seek_to(fraction);
                                            }
                                            cx.notify();
                                        }),
                                    )
                                    .on_hover(cx.listener(|app, hovered: &bool, _, cx| {
                                        if !hovered {
                                            app.seek_hover = None;
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(bar_w))
                                            .h(px(5.0))
                                            .rounded_full()
                                            .bg(rgb(0x555555))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(0.0))
                                                    .top(px(0.0))
                                                    .h(px(5.0))
                                                    .rounded_full()
                                                    .w(px(bar_w * buffered_fraction as f32))
                                                    .bg(rgb(0x6b5a7d)),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(px(0.0))
                                                    .top(px(0.0))
                                                    .h(px(5.0))
                                                    .rounded_full()
                                                    .w(px(bar_w * fraction as f32))
                                                    .bg(rgb(0xaa5cc3)),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .top(px(-6.0))
                                                    .left(px((bar_w * fraction as f32 - 8.0)
                                                        .clamp(0.0, bar_w - 17.0)))
                                                    .w(px(17.0))
                                                    .h(px(17.0))
                                                    .rounded_full()
                                                    .bg(rgb(0xaa5cc3))
                                                    .border_2()
                                                    .border_color(rgb(0xffffff)),
                                            )
                                            .children(segments.iter().filter_map(|segment| {
                                                if duration <= 0.0 {
                                                    return None;
                                                }
                                                let start =
                                                    segment.start_ticks as f64 / 10_000_000.0;
                                                let end = segment.end_ticks as f64 / 10_000_000.0;
                                                if end <= start {
                                                    return None;
                                                }
                                                Some(
                                                    div()
                                                        .absolute()
                                                        .top(px(0.0))
                                                        .left(px(bar_w * (start / duration) as f32))
                                                        .w(px((bar_w
                                                            * ((end - start) / duration) as f32)
                                                            .max(3.0)))
                                                        .h(px(5.0))
                                                        .bg(rgb(0xffd54f)),
                                                )
                                            })),
                                    ),
                            ),
                    )
                    .child(text(fmt_time(duration), 13.0, 0xffffff, false)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(10.0))
                    .flex_wrap()
                    .children((!self.queue.is_empty()).then(|| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("ctl-prev-track")
                                    .px(px(14.0))
                                    .py(px(10.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .child(text("⏮", 14.0, 0xffffff, false))
                                    .hover(|s| s.bg(rgb(0x262626)))
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.queue_step(false);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("ctl-next-track")
                                    .px(px(14.0))
                                    .py(px(10.0))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .child(text("⏭", 14.0, 0xffffff, false))
                                    .hover(|s| s.bg(rgb(0x262626)))
                                    .on_click(cx.listener(|app, _, _, cx| {
                                        app.queue_step(true);
                                        cx.notify();
                                    })),
                            )
                            .child(control_button(
                                self,
                                "ctl-queue",
                                format!(
                                    "{} ({}/{})",
                                    self.t("queue"),
                                    self.queue.current_index() + 1,
                                    self.queue.items().len()
                                ),
                                Panel::Queue,
                                false,
                                cx,
                            ))
                    }))
                    .child(control_button(
                        self,
                        "ctl-audio",
                        self.t("audio").to_string(),
                        Panel::Audio,
                        player_focus == PlayerFocus::Action(0),
                        cx,
                    ))
                    .child(control_button(
                        self,
                        "ctl-subtitle",
                        self.t("subtitle_track").to_string(),
                        Panel::Subtitle,
                        player_focus == PlayerFocus::Action(1),
                        cx,
                    ))
                    .child(control_button(
                        self,
                        "ctl-quality",
                        self.t("quality").to_string(),
                        Panel::Quality,
                        player_focus == PlayerFocus::Action(2),
                        cx,
                    ))
                    .child(control_button(
                        self,
                        "ctl-speed",
                        self.t("speed").to_string(),
                        Panel::Speed,
                        player_focus == PlayerFocus::Action(3),
                        cx,
                    ))
                    .child(
                        div()
                            .id("ctl-mute")
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded_full()
                            .border_2()
                            .border_color(if player_focus == PlayerFocus::Action(4) {
                                rgb(0xd8b4fe)
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .cursor_pointer()
                            .child(text(self.t("mute").to_string(), 14.0, 0xffffff, false))
                            .hover(|s| s.bg(rgb(0x262626)))
                            .on_click(cx.listener(|app, _, _, cx| {
                                if let Some(player) = app.player.as_mut() {
                                    player.muted = !player.muted;
                                    if let Some(engine) = player.mpv.as_ref() {
                                        engine.set_mute(player.muted);
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("ctl-fullscreen")
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded_full()
                            .border_2()
                            .border_color(if player_focus == PlayerFocus::Action(5) {
                                rgb(0xd8b4fe)
                            } else {
                                gpui::rgba(0x00000000)
                            })
                            .cursor_pointer()
                            .child(text(
                                self.t("fullscreen").to_string(),
                                14.0,
                                0xffffff,
                                false,
                            ))
                            .hover(|s| s.bg(rgb(0x262626)))
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.pending_fullscreen = true;
                                cx.notify();
                            })),
                    ),
            );
        div()
            .size_full()
            .bg(rgb(0x000000))
            .flex()
            .flex_col()
            .children(controls_visible.then_some(top_bar))
            .child(middle)
            .children(controls_visible.then_some(bottom_bar))
    }

    /// Tamanho, cor e atraso da legenda, usados no painel do
    /// player e nos Ajustes. Aplica no mpv na hora.
    fn subtitle_style_controls(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut sizes = div().flex().gap(px(8.0)).flex_wrap();
        for scale in [0.8_f32, 1.0, 1.2, 1.5] {
            sizes = sizes.child(self.chip(
                format!("sub-size-{scale}"),
                format!("{}%", (scale * 100.0) as i32),
                (self.subtitle_style.scale - scale).abs() < 0.01,
                cx,
                move |app, _| {
                    app.subtitle_style.scale = scale;
                    app.apply_subtitle_style();
                },
            ));
        }
        let colors: [(&str, String); 4] = [
            ("#FFFFFF", self.x("Branco", "White", "Blanco").to_string()),
            (
                "#FFE600",
                self.x("Amarelo", "Yellow", "Amarillo").to_string(),
            ),
            ("#00E5FF", self.x("Ciano", "Cyan", "Cian").to_string()),
            ("#69F0AE", self.x("Verde", "Green", "Verde").to_string()),
        ];
        let mut color_row = div().flex().gap(px(8.0)).flex_wrap();
        for (code, label) in colors {
            color_row = color_row.child(self.chip(
                format!("sub-color-{code}"),
                format!("● {label}"),
                self.subtitle_style.color == code,
                cx,
                move |app, _| {
                    app.subtitle_style.color = code.to_string();
                    app.apply_subtitle_style();
                },
            ));
        }
        let delay = self.subtitle_style.delay_seconds;
        let delay_text = {
            let raw = format!("{delay:+.1} s");
            if self.lang == Lang::En {
                raw
            } else {
                raw.replace('.', ",")
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(text(
                self.x(
                    "Tamanho da legenda",
                    "Subtitle size",
                    "Tamaño del subtítulo",
                )
                .to_string(),
                13.0,
                pal.muted,
                true,
            ))
            .child(sizes)
            .child(text(
                self.x("Cor da legenda", "Subtitle color", "Color del subtítulo")
                    .to_string(),
                13.0,
                pal.muted,
                true,
            ))
            .child(color_row)
            .child(text(
                format!(
                    "{} · {delay_text}",
                    self.x(
                        "Atraso da legenda",
                        "Subtitle delay",
                        "Retraso del subtítulo"
                    )
                ),
                13.0,
                pal.muted,
                true,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(self.button(
                        "sub-delay-minus",
                        "−0,5 s".to_string(),
                        false,
                        cx,
                        |app, _| {
                            app.subtitle_style.delay_seconds -= 0.5;
                            app.apply_subtitle_style();
                        },
                    ))
                    .child(self.button(
                        "sub-delay-plus",
                        "+0,5 s".to_string(),
                        false,
                        cx,
                        |app, _| {
                            app.subtitle_style.delay_seconds += 0.5;
                            app.apply_subtitle_style();
                        },
                    ))
                    .child(self.button(
                        "sub-delay-reset",
                        self.x("Zerar", "Reset", "Restablecer").to_string(),
                        false,
                        cx,
                        |app, _| {
                            app.subtitle_style.delay_seconds = 0.0;
                            app.apply_subtitle_style();
                        },
                    )),
            )
    }

    /// Busca e download de legenda remota dentro do painel de
    /// legendas, com o estilo logo abaixo.
    fn subtitle_tools(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let pal = self.pal();
        let mut tools = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .border_t_1()
            .border_color(rgb(pal.border))
            .child(self.button(
                "subtitle-files-refresh",
                if self.subtitle_refresh_loading {
                    self.x(
                        "Atualizando arquivos de legenda…",
                        "Refreshing subtitle files…",
                        "Actualizando archivos de subtítulos…",
                    )
                    .to_string()
                } else {
                    self.x(
                        "Atualizar arquivos de legenda",
                        "Refresh subtitle files",
                        "Actualizar archivos de subtítulos",
                    )
                    .to_string()
                },
                false,
                cx,
                |app, _| app.refresh_subtitle_tracks(),
            ))
            .child(text(
                self.x(
                    "Rebusca as faixas no servidor sem reiniciar o filme, mantendo posição e pausa.",
                    "Re-fetches the tracks from the server without restarting the movie, keeping position and pause.",
                    "Vuelve a buscar las pistas en el servidor sin reiniciar la película, manteniendo posición y pausa.",
                )
                .to_string(),
                12.0,
                pal.muted,
                false,
            ))
            .child(text(
                self.t("remote_subtitles").to_string(),
                14.0,
                pal.text,
                true,
            ))
            .child(self.button(
                "remote-sub-search",
                format!(
                    "{} ({})",
                    self.t("search_remote_subtitles"),
                    self.subtitle_language()
                ),
                true,
                cx,
                |app, _| app.search_remote_subtitles(),
            ));
        if self.remote_subs_loading {
            tools = tools.child(self.loading_row(self.t("loading")));
        } else if self.remote_subs_searched && self.remote_subs.is_empty() {
            tools = tools.child(text(
                self.t("no_remote_subtitles").to_string(),
                13.0,
                pal.muted,
                false,
            ));
        }
        for (index, subtitle) in self.remote_subs.clone().iter().enumerate() {
            let Some(id) = subtitle.id.clone() else {
                continue;
            };
            tools = tools.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        text(subtitle.label(), 13.0, pal.text, false)
                            .flex_1()
                            .min_w(px(0.0))
                            .line_clamp(2),
                    )
                    .child(self.button(
                        format!("remote-sub-download-{index}"),
                        self.t("download_subtitle").to_string(),
                        false,
                        cx,
                        move |app, _| app.download_remote_subtitle(id.clone()),
                    )),
            );
        }
        tools.child(self.subtitle_style_controls(cx))
    }

    /// Painel sobreposto com X visível, padrão de todos os apps dele.
    fn overlay_panel(&mut self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.panel == Panel::None {
            return None;
        }
        let pal = self.pal();
        let (title_key, mut options): (&str, Vec<(String, bool, PanelAction)>) = match self.panel {
            Panel::Audio | Panel::Subtitle => {
                let kind = if self.panel == Panel::Audio {
                    "Audio"
                } else {
                    "Subtitle"
                };
                let source = self
                    .player
                    .as_ref()
                    .and_then(|p| p.source.clone())
                    .or_else(|| {
                        self.details
                            .as_ref()
                            .and_then(|d| d.media_sources.first().cloned())
                    });
                let current = if kind == "Audio" {
                    self.player
                        .as_ref()
                        .and_then(|p| p.audio_index)
                        .or(self.audio_index)
                } else {
                    self.player
                        .as_ref()
                        .and_then(|p| p.subtitle_index)
                        .or(self.subtitle_index)
                };
                let mut options = Vec::new();
                if kind == "Subtitle" {
                    options.push((
                        self.t("subtitle_none").to_string(),
                        current.is_none(),
                        PanelAction::Track(kind.to_string(), None),
                    ));
                }
                if let Some(source) = source {
                    for stream in source.streams_of(kind) {
                        let mut label = stream.label();
                        if kind == "Subtitle" {
                            let codec = stream.codec.as_deref().unwrap_or("");
                            let tag = if stream.delivery_method.as_deref() == Some("Encode") {
                                Some(self.x(
                                    "burn-in (Encode, gravada no vídeo)",
                                    "burn-in (Encode, burned into the video)",
                                    "burn-in (Encode, grabada en el video)",
                                ))
                            } else if stream.is_external_delivery() {
                                Some(self.x("externa", "external", "externa"))
                            } else if matches!(
                                codec,
                                "pgssub" | "dvdsub" | "hdmv_pgs_subtitle" | "dvd_subtitle"
                            ) {
                                Some(self.x(
                                    "imagem embutida, troca imediata",
                                    "embedded image, instant switch",
                                    "imagen integrada, cambio inmediato",
                                ))
                            } else {
                                None
                            };
                            if let Some(tag) = tag {
                                label = format!("{label} · {tag}");
                            }
                        }
                        options.push((
                            label,
                            current == Some(stream.index),
                            PanelAction::Track(kind.to_string(), Some(stream.index)),
                        ));
                    }
                }
                if options.is_empty() {
                    options.push((self.t("no_tracks").to_string(), false, PanelAction::None));
                }
                (
                    if kind == "Audio" {
                        "audio"
                    } else {
                        "subtitle_track"
                    },
                    options,
                )
            }
            Panel::Quality => {
                let current = self
                    .player
                    .as_ref()
                    .map(|p| p.quality)
                    .unwrap_or(self.prefs.quality);
                (
                    "quality",
                    QUALITY_ORDER
                        .iter()
                        .copied()
                        .map(|index| {
                            (
                                quality_label(self.lang, index),
                                current == index,
                                PanelAction::Quality(index),
                            )
                        })
                        .collect(),
                )
            }
            Panel::Speed => {
                let current = self.player.as_ref().map(|p| p.speed).unwrap_or(1.0);
                (
                    "speed",
                    SPEEDS
                        .iter()
                        .map(|speed| {
                            (
                                speed_label(self.lang, *speed),
                                (current - speed).abs() < 0.01,
                                PanelAction::Speed(*speed),
                            )
                        })
                        .collect(),
                )
            }
            Panel::More => {
                let item = self.details.clone();
                let favorite = item
                    .as_ref()
                    .and_then(|i| i.user_data.as_ref())
                    .map(|d| d.is_favorite)
                    .unwrap_or(false);
                let watched = item
                    .as_ref()
                    .and_then(|i| i.user_data.as_ref())
                    .map(|d| d.played)
                    .unwrap_or(false);
                (
                    "more",
                    vec![
                        (
                            self.t("play_from_start").to_string(),
                            false,
                            PanelAction::PlayFromStart,
                        ),
                        (
                            if favorite {
                                self.t("remove_favorite").to_string()
                            } else {
                                self.t("add_favorite").to_string()
                            },
                            favorite,
                            PanelAction::Favorite,
                        ),
                        (
                            if watched {
                                self.t("mark_unwatched").to_string()
                            } else {
                                self.t("mark_watched").to_string()
                            },
                            watched,
                            PanelAction::Watched,
                        ),
                        (
                            self.t("download_offline").to_string(),
                            false,
                            PanelAction::Download,
                        ),
                    ],
                )
            }
            Panel::Profiles => {
                let mut options: Vec<(String, bool, PanelAction)> = self
                    .prefs
                    .profiles
                    .iter()
                    .map(|profile| {
                        let current = self
                            .session
                            .as_ref()
                            .map(|s| {
                                s.user_id == profile.user_id && s.server_id == profile.server_id
                            })
                            .unwrap_or(false);
                        (
                            format!(
                                "{} · {}",
                                profile.user_name,
                                friendly_server_name(
                                    &profile.server_name,
                                    &profile.server_id,
                                    &profile.server_url,
                                )
                            ),
                            current,
                            PanelAction::Profile(profile.clone()),
                        )
                    })
                    .collect();
                if let Some(session) = self.session.clone() {
                    if options.is_empty() {
                        options.push((
                            format!("{} · {}", session.user_name, self.t("current_profile")),
                            true,
                            PanelAction::None,
                        ));
                    }
                }
                options.push((
                    self.t("add_profile").to_string(),
                    false,
                    PanelAction::AddProfile,
                ));
                options.push((self.t("settings").to_string(), false, PanelAction::Settings));
                options.push((self.t("sign_out").to_string(), false, PanelAction::SignOut));
                ("profiles", options)
            }
            Panel::Queue => {
                let current = self.queue.current_index();
                let mut options: Vec<(String, bool, PanelAction)> = self
                    .queue
                    .items()
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        (
                            format!("{} · {}", index + 1, item.name),
                            index == current,
                            PanelAction::QueueIndex(index),
                        )
                    })
                    .collect();
                if options.is_empty() {
                    options.push((
                        self.x("Fila vazia", "Empty queue", "Cola vacía")
                            .to_string(),
                        false,
                        PanelAction::None,
                    ));
                }
                options.push((
                    format!(
                        "⇄ {} · {}",
                        self.t("shuffle"),
                        if self.queue.shuffle {
                            self.x("ligado", "on", "activado")
                        } else {
                            self.x("desligado", "off", "desactivado")
                        }
                    ),
                    self.queue.shuffle,
                    PanelAction::ShuffleToggle,
                ));
                options.push((
                    format!(
                        "↻ {} · {}",
                        self.t("repeat"),
                        match self.queue.repeat {
                            RepeatMode::Off => self.t("repeat_off"),
                            RepeatMode::All => self.t("repeat_all"),
                            RepeatMode::One => self.t("repeat_one"),
                        }
                    ),
                    self.queue.repeat != RepeatMode::Off,
                    PanelAction::RepeatCycle,
                ));
                ("queue", options)
            }
            Panel::None => return None,
        };
        let mut panel = div()
            .absolute()
            .top(px(0.0))
            .right(px(0.0))
            .w(px(320.0))
            .h_full()
            .bg(rgb(pal.card))
            .border_l_1()
            .border_color(rgb(pal.border))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(20.0))
                    .py(px(16.0))
                    .border_b_1()
                    .border_color(rgb(pal.border))
                    .child(text(self.t(title_key).to_string(), 16.0, pal.text, true))
                    .child(
                        div()
                            .id("panel-close")
                            .w(px(34.0))
                            .h(px(34.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(pal.card_hover)))
                            .child(text("×", 20.0, pal.text, true))
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.panel = Panel::None;
                                cx.notify();
                            })),
                    ),
            );
        let mut list = div()
            .id("panel-list")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p(px(10.0))
            .gap(px(4.0));
        for (index, (label, active, action)) in options.drain(..).enumerate() {
            list = list.child(
                div()
                    .id(SharedString::from(format!("panel-option-{index}")))
                    .w_full()
                    .px(px(14.0))
                    .py(px(11.0))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .bg(rgb(if active { pal.card_hover } else { pal.card }))
                    .hover(|s| s.bg(rgb(pal.card_hover)))
                    .child(
                        text(
                            if active { "✓" } else { "" }.to_string(),
                            14.0,
                            pal.accent,
                            true,
                        )
                        .w(px(18.0)),
                    )
                    .child(
                        text(
                            label,
                            14.0,
                            if active { pal.text } else { pal.muted },
                            active,
                        )
                        .flex_1()
                        .min_w(px(0.0)),
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.panel_action(action.clone());
                        cx.notify();
                    })),
            );
        }
        panel = panel.child(list);
        if self.page == Page::Player {
            // Diagnóstico de reprodução: método, fonte, faixas e
            // tempos, sem endereço nem token. Legenda desligada
            // mostra o rótulo de desligada.
            if let Some(player) = self.player.as_ref() {
                let item = Item {
                    id: player.item_id.clone(),
                    name: player.title.clone(),
                    item_type: player.item_type.clone(),
                    ..Default::default()
                };
                let lines = diagnostic_lines(
                    &item,
                    player.source.as_ref(),
                    &player.method,
                    player.audio_index,
                    player.subtitle_index,
                    player.position,
                    player.duration,
                    player.buffered,
                );
                let mut section = div()
                    .id("playback-diagnostic")
                    .max_h(px(300.0))
                    .overflow_y_scroll()
                    .border_t_1()
                    .border_color(rgb(pal.border))
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(text(
                        self.t("playback_diagnostic").to_string(),
                        14.0,
                        pal.text,
                        true,
                    ));
                for (key, value) in lines {
                    let shown = if key == "diagnostic_subtitle" && value.is_empty() {
                        self.t("subtitle_none").to_string()
                    } else {
                        value
                    };
                    if shown.is_empty() {
                        continue;
                    }
                    section = section.child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                text(self.t(key).to_string(), 12.0, pal.muted, false)
                                    .w(px(104.0))
                                    .flex_shrink_0(),
                            )
                            .child(text(shown, 12.0, pal.text, false).flex_1().min_w(px(0.0))),
                    );
                }
                panel = panel.child(section);
            }
        }
        if self.panel == Panel::Subtitle {
            let tools = self.subtitle_tools(cx);
            panel = panel.child(
                div()
                    .id("subtitle-tools-scroll")
                    .max_h(px(460.0))
                    .overflow_y_scroll()
                    .child(tools),
            );
        }
        Some(panel)
    }

    fn panel_action(&mut self, action: PanelAction) {
        match action {
            PanelAction::None => {}
            PanelAction::Track(kind, index) => {
                self.panel = Panel::None;
                if kind == "Audio" {
                    self.audio_index = index;
                    if let Some(player) = self.player.as_mut() {
                        player.audio_index = index;
                        // Só o aid, sem tocar velocidade, mudo nem stream.
                        if let (Some(engine), Some(source)) =
                            (player.mpv.as_ref(), player.source.as_ref())
                        {
                            let order = index.and_then(|wanted| {
                                source
                                    .streams_of("Audio")
                                    .iter()
                                    .position(|stream| stream.index == wanted)
                            });
                            engine.set_audio_track(order);
                        }
                    }
                } else {
                    self.subtitle_index = index;
                    self.subtitle_off_explicit = index.is_none();
                    let (switch, external_url, order, label) = match self.player.as_ref() {
                        Some(player) => {
                            let source = player.source.clone();
                            let target = source.as_ref().and_then(|source| {
                                index.and_then(|wanted| {
                                    source
                                        .media_streams
                                        .iter()
                                        .find(|stream| stream.index == wanted)
                                        .cloned()
                                })
                            });
                            let current_delivery = source.as_ref().and_then(|source| {
                                player.subtitle_index.and_then(|current| {
                                    source
                                        .media_streams
                                        .iter()
                                        .find(|stream| stream.index == current)
                                        .and_then(|stream| stream.delivery_method.clone())
                                })
                            });
                            let switch = subtitle_switch(
                                &player.method,
                                current_delivery.as_deref(),
                                target.as_ref(),
                            );
                            let external_url = match (&source, &target, switch) {
                                (Some(source), Some(stream), SubtitleSwitch::External) => {
                                    self.session.clone().map(|session| {
                                        backend::client_for(&session).subtitle_url_for_stream(
                                            &player.item_id,
                                            source,
                                            stream,
                                        )
                                    })
                                }
                                _ => None,
                            };
                            let order = source
                                .as_ref()
                                .and_then(|source| embedded_subtitle_order(source, index));
                            let label = target
                                .as_ref()
                                .map(|stream| stream.label())
                                .unwrap_or_else(|| self.t("subtitle_none").to_string());
                            (switch, external_url, order, label)
                        }
                        None => (
                            SubtitleSwitch::Sid,
                            None,
                            None,
                            self.t("subtitle_none").to_string(),
                        ),
                    };
                    let in_player = self.page == Page::Player && self.player.is_some();
                    if let Some(player) = self.player.as_mut() {
                        player.subtitle_index = index;
                        player.subtitle_off_explicit = index.is_none();
                        match switch {
                            SubtitleSwitch::Sid => {
                                // Direct play embutida: só o sid do
                                // mpv, na hora, sem renegociar stream,
                                // sem mexer em áudio, velocidade ou mudo.
                                if let Some(engine) = player.mpv.as_ref() {
                                    engine.set_subtitle_track(order);
                                }
                            }
                            SubtitleSwitch::External => {
                                if let (Some(engine), Some(url)) =
                                    (player.mpv.as_ref(), external_url)
                                {
                                    engine.add_subtitle(&url);
                                }
                            }
                            SubtitleSwitch::RenegotiateBurnIn => {}
                        }
                    }
                    if in_player {
                        // Retorno imediato na tela do player.
                        let text = match switch {
                            SubtitleSwitch::RenegotiateBurnIn => format!(
                                "{} · {}",
                                label,
                                self.x(
                                    "burn-in (Encode): renegociando o stream",
                                    "burn-in (Encode): renegotiating the stream",
                                    "burn-in (Encode): renegociando el stream",
                                )
                            ),
                            _ => format!("{} · {label}", self.t("subtitle_track")),
                        };
                        self.notice(text);
                        if switch == SubtitleSwitch::RenegotiateBurnIn && !self.demo {
                            self.retry_player();
                        }
                    }
                }
            }
            PanelAction::Quality(index) => self.set_quality(index),
            PanelAction::Speed(speed) => {
                self.panel = Panel::None;
                if let Some(player) = self.player.as_mut() {
                    player.speed = speed;
                    if let Some(engine) = player.mpv.as_ref() {
                        engine.set_speed(speed);
                    }
                }
            }
            PanelAction::PlayFromStart => {
                self.panel = Panel::None;
                if let Some(item) = self.details.clone() {
                    self.play_item(item, true);
                }
            }
            PanelAction::Favorite => {
                self.panel = Panel::None;
                self.toggle_favorite();
            }
            PanelAction::Watched => {
                self.panel = Panel::None;
                self.toggle_watched();
            }
            PanelAction::Download => {
                self.panel = Panel::None;
                if let Some(item) = self.details.clone() {
                    self.start_download(item);
                }
            }
            PanelAction::Profile(profile) => self.switch_profile(profile),
            PanelAction::QueueIndex(index) => {
                self.panel = Panel::None;
                if let Some(item) = self.queue.set_current(index).cloned() {
                    self.play_queue_item(item);
                }
            }
            PanelAction::ShuffleToggle => {
                let next = !self.queue.shuffle;
                self.queue.set_shuffle(next, seed_now());
            }
            PanelAction::RepeatCycle => {
                self.queue.repeat = match self.queue.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
            }
            PanelAction::AddProfile => {
                self.panel = Panel::None;
                self.page = Page::Connect;
                self.stack = vec![Page::Connect];
                self.discover_servers();
            }
            PanelAction::Settings => {
                self.panel = Panel::None;
                self.go(Page::Settings);
            }
            PanelAction::SignOut => {
                self.panel = Panel::None;
                if self.demo {
                    self.exit_demo();
                } else {
                    self.sign_out();
                }
            }
        }
    }
}

#[derive(Clone)]
enum PanelAction {
    None,
    Track(String, Option<i64>),
    Quality(usize),
    Speed(f32),
    PlayFromStart,
    Favorite,
    Watched,
    Download,
    Profile(Session),
    QueueIndex(usize),
    ShuffleToggle,
    RepeatCycle,
    AddProfile,
    Settings,
    SignOut,
}

impl Render for RustFin {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        self.viewport = (f32::from(viewport.width), f32::from(viewport.height));
        self.is_fullscreen = window.is_fullscreen();
        if self.pending_fullscreen {
            self.pending_fullscreen = false;
            // Tela cheia só no player; fora dele, só sai dela.
            if self.page == Page::Player || self.is_fullscreen {
                window.toggle_fullscreen();
            }
        }
        if self.pending_activate {
            self.pending_activate = false;
            window.activate_window();
            cx.activate(true);
        }
        if MINIMIZE_REQUESTED.swap(false, Ordering::SeqCst) {
            window.minimize_window();
        }
        let pal = self.pal();
        let content = match self.page {
            Page::Player => return self.player_root(window, cx),
            Page::Connect => self.connect_screen(cx),
            Page::Home => self.home_screen(cx),
            Page::Library => {
                let title = if self.library_title.is_empty() {
                    self.t("library").to_string()
                } else {
                    self.library_title.clone()
                };
                let items = self.library_items.clone();
                let (loading, error) = (self.library_loading, self.library_error);
                let filter = LibraryFilter::from_u8(self.prefs.library_filter);
                self.grid_screen(
                    title,
                    &items,
                    filter,
                    true,
                    loading,
                    error,
                    "empty_library",
                    cx,
                )
            }
            Page::Favorites => {
                let items = self.favorites_items.clone();
                let loading = self.favorites_loading;
                self.grid_screen(
                    self.t("favorites").to_string(),
                    &items,
                    LibraryFilter::All,
                    false,
                    loading,
                    false,
                    "empty_favorites",
                    cx,
                )
            }
            Page::Music | Page::Photos | Page::Collections | Page::Playlists => {
                self.browse_screen(cx)
            }
            Page::Queue => self.queue_screen(cx),
            Page::Devices => self.devices_screen(cx),
            Page::Photo => self.photo_screen(cx),
            Page::Search => self.search_screen(cx),
            Page::Downloads => self.downloads_screen(cx),
            Page::Settings => self.settings_screen(cx),
            Page::Details => self.details_screen(cx),
        };
        // Transição suave ao trocar de tela, sem atrasar a navegação.
        let content = std::rc::Rc::new(std::cell::RefCell::new(Some(content)));
        let animated = div().w_full().with_animation(
            ("page", self.page_seq as usize),
            entrance(320),
            move |el, delta| {
                let el = el.relative().top(px((1.0 - delta) * 10.0)).opacity(delta);
                match content.borrow_mut().take() {
                    Some(content) => el.child(content),
                    None => el,
                }
            },
        );
        let scroll_handle = if matches!(self.page, Page::Library | Page::Favorites) {
            self.scroll_lib.clone()
        } else {
            self.scroll.clone()
        };
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(pal.bg))
            .text_color(rgb(pal.text))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, _, cx| {
                app.on_key(event, cx);
            }))
            .child(self.topbar(cx));
        let mut body = div().flex_1().min_h(px(0.0)).flex();
        if self.session.is_some() && self.page != Page::Connect {
            body = body.child(self.sidebar(cx));
        }
        body = body.child(
            div()
                .id("content-scroll")
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .child(animated),
        );
        root = root.child(body);
        if let Some(panel) = self.overlay_panel(cx) {
            root = root.child(panel);
        }
        if let Some((notice, _)) = self.notice.clone() {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(24.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px((self.viewport.0 - 48.0).max(240.0)))
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded(px(16.0))
                            .bg(rgb(pal.card))
                            .border_1()
                            .border_color(rgb(pal.accent))
                            .child(text(notice, 13.0, pal.text, false)),
                    ),
            );
        }
        root
    }
}

impl RustFin {
    fn player_root(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let screen = self.player_screen(cx);
        let mut root = div()
            .relative()
            .size_full()
            .bg(rgb(0x000000))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, _, cx| {
                app.on_key(event, cx);
            }))
            .child(screen);
        if let Some(panel) = self.overlay_panel(cx) {
            root = root.child(panel);
        }
        if let Some((notice, _)) = self.notice.clone() {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(132.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px((self.viewport.0 - 48.0).max(240.0)))
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded(px(16.0))
                            .bg(gpui::rgba(0x000000d9))
                            .border_1()
                            .border_color(rgb(0xaa5cc3))
                            .child(text(notice, 13.0, 0xffffff, true)),
                    ),
            );
        }
        root
    }
}

fn main() {
    // Iniciar minimizado, do autostart: nasce escondido na
    // bandeja quando há bandeja, minimizado quando não há, sem
    // ressuscitar pela vigia.
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");
    platform::prepare();
    let prefs = backend::load_prefs();
    let lang = if prefs.lang.is_empty() {
        Lang::from_system(&std::env::var("LANG").unwrap_or_default())
    } else {
        Lang::from_system(&prefs.lang)
    };
    let open_label = tr(lang, "open_app").to_string();
    let quit_label = tr(lang, "quit_app").to_string();
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("RustFin".into()),
                        ..Default::default()
                    }),
                    // Redimensionar e minimizar, sem maximizar e sem
                    // nascer em tela cheia. O maximizar sai do estilo
                    // da janela no Windows e a tela cheia é só do
                    // player.
                    is_resizable: true,
                    is_minimizable: true,
                    show: !start_minimized,
                    focus: !start_minimized,
                    window_min_size: Some(size(px(960.0), px(600.0))),
                    app_id: Some("rustfin".into()),
                    ..Default::default()
                },
                |window, cx| {
                    platform::capture_window(window);
                    window.on_window_should_close(cx, |_, _| {
                        // Fechar só esconde com bandeja presente,
                        // em qualquer sistema. Sem bandeja,
                        // minimiza com saída visível, nunca
                        // processo invisível preso.
                        if platform::tray_present() {
                            platform::hide_window();
                        } else {
                            MINIMIZE_REQUESTED.store(true, Ordering::SeqCst);
                        }
                        false
                    });
                    cx.new(|cx| RustFin::new(cx))
                },
            )
            .expect("abrir a janela do RustFin");
        // Bandeja conferida na abertura, com nome e ícone próprios.
        let tray = platform::create_tray(&open_label, &quit_label);
        if start_minimized {
            if tray {
                platform::hide_window();
            } else {
                // Sem bandeja, mostra só para minimizar: a janela
                // fica na barra de tarefas, nunca invisível.
                platform::show_window();
                let _ = window.update(cx, |_, window, _cx| {
                    window.minimize_window();
                });
            }
            return;
        }
        let _ = window.update(cx, |app, window, _cx| {
            window.focus(&app.focus);
        });
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legenda_embutida_direct_play_so_sid_e_burn_in_declara() {
        let stream = |delivery: &str, external: bool| rustfin_core::MediaStream {
            index: 3,
            stream_type: "Subtitle".into(),
            codec: Some("pgssub".into()),
            delivery_method: Some(delivery.into()),
            is_external: external,
            ..Default::default()
        };
        assert_eq!(
            subtitle_switch("DirectPlay", None, Some(&stream("Embed", false))),
            SubtitleSwitch::Sid
        );
        assert_eq!(
            subtitle_switch("DirectStream", None, Some(&stream("Embed", false))),
            SubtitleSwitch::Sid
        );
        assert_eq!(
            subtitle_switch("Transcode", None, Some(&stream("External", true))),
            SubtitleSwitch::External
        );
        assert_eq!(
            subtitle_switch("Transcode", None, Some(&stream("Encode", false))),
            SubtitleSwitch::RenegotiateBurnIn
        );
        assert_eq!(
            subtitle_switch("Transcode", Some("Encode"), None),
            SubtitleSwitch::RenegotiateBurnIn
        );
        assert_eq!(
            subtitle_switch("DirectPlay", Some("Embed"), None),
            SubtitleSwitch::Sid
        );
    }

    fn fonte_com_legendas(
        id: &str,
        legendas: Vec<rustfin_core::MediaStream>,
    ) -> rustfin_core::MediaSource {
        let mut media_streams = vec![
            rustfin_core::MediaStream {
                index: 0,
                stream_type: "Video".into(),
                codec: Some("hevc".into()),
                ..Default::default()
            },
            rustfin_core::MediaStream {
                index: 1,
                stream_type: "Audio".into(),
                codec: Some("ac3".into()),
                ..Default::default()
            },
        ];
        media_streams.extend(legendas);
        rustfin_core::MediaSource {
            id: id.into(),
            transcoding_url: Some("/transcode.m3u8".into()),
            default_subtitle_stream_index: Some(2),
            media_streams,
            ..Default::default()
        }
    }

    fn faixa_legenda(
        index: i64,
        external: bool,
        delivery: Option<&str>,
    ) -> rustfin_core::MediaStream {
        rustfin_core::MediaStream {
            index,
            stream_type: "Subtitle".into(),
            codec: Some("srt".into()),
            language: Some("por".into()),
            is_external: external,
            delivery_method: delivery.map(|d| d.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn atualizar_legendas_traz_arquivo_novo_sem_tocar_no_resto_da_fonte() {
        // Filme tocando com burn-in Encode; no servidor apareceu um
        // arquivo externo novo e a busca do item veio sem o método
        // de entrega da faixa antiga.
        let mut current =
            fonte_com_legendas("fonte-1", vec![faixa_legenda(2, false, Some("Encode"))]);
        let fresh = vec![fonte_com_legendas(
            "fonte-1",
            vec![faixa_legenda(2, false, None), faixa_legenda(3, true, None)],
        )];
        let outcome = merge_refreshed_subtitles(&mut current, &fresh).unwrap();
        assert_eq!(
            outcome,
            SubtitleRefreshOutcome {
                total: 2,
                added: 1,
                removed: 0
            }
        );
        // Vídeo, áudio, id e transcode da reprodução intactos, e as
        // legendas no lugar de sempre para a ordem do sid não mudar.
        assert_eq!(current.id, "fonte-1");
        assert_eq!(current.transcoding_url.as_deref(), Some("/transcode.m3u8"));
        let kinds: Vec<&str> = current
            .media_streams
            .iter()
            .map(|s| s.stream_type.as_str())
            .collect();
        assert_eq!(kinds, ["Video", "Audio", "Subtitle", "Subtitle"]);
        let subtitles = current.streams_of("Subtitle");
        // Burn-in continua declarado e o arquivo novo entra como
        // externo, pronto para sub-add ao ser escolhido no painel.
        assert_eq!(subtitles[0].delivery_method.as_deref(), Some("Encode"));
        assert_eq!(
            subtitle_switch("Transcode", Some("Encode"), Some(subtitles[1])),
            SubtitleSwitch::External
        );
    }

    #[test]
    fn atualizar_legendas_conta_removidas_e_escolhe_a_fonte_certa() {
        let mut current = fonte_com_legendas(
            "fonte-2",
            vec![
                faixa_legenda(2, false, Some("Embed")),
                faixa_legenda(3, true, None),
            ],
        );
        // Outra fonte primeiro na resposta: vale a de mesmo id, e
        // nela a faixa externa sumiu do servidor.
        let fresh = vec![
            fonte_com_legendas("outra", vec![faixa_legenda(9, true, None)]),
            fonte_com_legendas("fonte-2", vec![faixa_legenda(2, false, Some("Embed"))]),
        ];
        let outcome = merge_refreshed_subtitles(&mut current, &fresh).unwrap();
        assert_eq!(
            outcome,
            SubtitleRefreshOutcome {
                total: 1,
                added: 0,
                removed: 1
            }
        );
        assert_eq!(current.streams_of("Subtitle")[0].index, 2);
        // Sem fonte fresca, nada muda e quem chama mantém a lista.
        assert_eq!(merge_refreshed_subtitles(&mut current, &[]), None);
        assert_eq!(current.streams_of("Subtitle").len(), 1);
    }

    #[test]
    fn atualizar_legendas_sem_faixa_antiga_acrescenta_no_fim() {
        let mut current = fonte_com_legendas("fonte-1", Vec::new());
        let fresh = vec![fonte_com_legendas(
            "fonte-1",
            vec![faixa_legenda(2, true, Some("External"))],
        )];
        let outcome = merge_refreshed_subtitles(&mut current, &fresh).unwrap();
        assert_eq!(outcome.added, 1);
        assert_eq!(current.media_streams.len(), 3);
        assert_eq!(current.media_streams[2].index, 2);
        // Método de entrega que veio do servidor vence o herdado.
        assert_eq!(
            current.streams_of("Subtitle")[0].delivery_method.as_deref(),
            Some("External")
        );
    }

    #[test]
    fn aviso_de_legenda_atualizada_nos_tres_idiomas() {
        let outcome = SubtitleRefreshOutcome {
            total: 1,
            added: 1,
            removed: 0,
        };
        assert_eq!(
            subtitle_refresh_notice(Lang::Pt, outcome),
            "Arquivos de legenda atualizados: 1 faixa, 1 nova."
        );
        assert_eq!(
            subtitle_refresh_notice(Lang::En, outcome),
            "Subtitle files refreshed: 1 track, 1 new."
        );
        assert_eq!(
            subtitle_refresh_notice(Lang::Es, outcome),
            "Archivos de subtítulos actualizados: 1 pista, 1 nueva."
        );
        let sem_nova = SubtitleRefreshOutcome {
            total: 3,
            added: 0,
            removed: 0,
        };
        assert_eq!(
            subtitle_refresh_notice(Lang::Pt, sem_nova),
            "Arquivos de legenda atualizados: 3 faixas, nenhuma nova."
        );
    }

    #[test]
    fn sid_conta_so_embutidas_em_ordem_mista() {
        // Externa, embutida entregue External, imagem Embed e texto
        // Embed misturados: o sid da última é 1, não 3.
        let source = fonte_com_legendas(
            "fonte-1",
            vec![
                faixa_legenda(2, true, Some("External")),
                faixa_legenda(3, false, Some("External")),
                faixa_legenda(4, false, Some("Embed")),
                faixa_legenda(5, false, Some("Embed")),
                faixa_legenda(6, false, Some("Encode")),
            ],
        );
        assert_eq!(embedded_subtitle_order(&source, Some(4)), Some(0));
        assert_eq!(embedded_subtitle_order(&source, Some(5)), Some(1));
        assert_eq!(embedded_subtitle_order(&source, Some(3)), None);
        assert_eq!(embedded_subtitle_order(&source, Some(6)), None);
        assert_eq!(embedded_subtitle_order(&source, None), None);
        // Embutida entregue External é sub-add, não sid.
        let stream = faixa_legenda(3, false, Some("External"));
        assert_eq!(
            subtitle_switch("DirectPlay", None, Some(&stream)),
            SubtitleSwitch::External
        );
    }

    #[test]
    fn vigia_adaptativa_desacelera_escondida() {
        assert_eq!(tick_interval_ms(true, false), 120);
        assert_eq!(tick_interval_ms(false, true), 120);
        assert_eq!(tick_interval_ms(true, true), 120);
        assert_eq!(tick_interval_ms(false, false), 1000);
    }

    #[test]
    fn esc_no_player_fecha_painel_interface_e_depois_sai() {
        assert_eq!(player_back_stage(true, true), PlayerBackStage::ClosePanel);
        assert_eq!(
            player_back_stage(false, true),
            PlayerBackStage::HideControls
        );
        assert_eq!(player_back_stage(false, false), PlayerBackStage::ExitPlayer);
    }
}
