//! Interface Android do RustFin em Slint, toda em Rust.
//!
//! Versão 0.2.1: home que não prende em endereço inalcançável, queda automática entre rede local e Tailscale, fileiras em paralelo com fileiras em paralelo e capas em
//! cache, tela de conexão com porta separada, servidores disponíveis
//! por descoberta na rede local e lembrados, conexão automática,
//! detalhes idênticos à prévia aprovada e player com Media3 como
//! motor controlado pelo Rust. Nenhuma tela fora do Rust além da
//! superfície de vídeo; transporte HTTP é o ureq com rustls.

use rustfin_core::{
    compose_server_url, discover, first_reachable, fmt_bytes, friendly_server_name, host_of,
    split_server_input, tr, tr_count, Client, DownloadEntry, DownloadStatus, Error, Item, Lang,
    NavStack, Prefs, Response, Screen, Session, Transport,
};
use slint::{Color, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::Read as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

slint::include_modules!();

pub const VERSION: &str = "1.0.0";

// ---------------------------------------------------------------- HTTP

struct HttpTransport {
    agent: ureq::Agent,
}

impl HttpTransport {
    fn new() -> Self {
        Self::with_timeout(12)
    }

    /// Timeout curto por pedido: conectar em 3 segundos, resolver em
    /// 3 e o pedido inteiro no limite dado. Endereço inalcançável,
    /// como um IP do Tailscale fora do ar, falha rápido em vez de
    /// prender a tela no Carregando.
    fn with_timeout(global_secs: u64) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(3)))
            .timeout_resolve(Some(std::time::Duration::from_secs(3)))
            .timeout_global(Some(std::time::Duration::from_secs(global_secs)))
            .http_status_as_error(false)
            .build();
        Self {
            agent: config.into(),
        }
    }

    fn bytes(&self, url: &str) -> Option<Vec<u8>> {
        let mut resp = self.agent.get(url).call().ok()?;
        if resp.status().as_u16() >= 300 {
            return None;
        }
        resp.body_mut().read_to_vec().ok()
    }

    /// Capa com cache no aparelho: lê do disco antes da rede e grava
    /// depois de baixar, para a home não depender da rede a cada vez.
    fn image_cached(&self, url: &str) -> Option<Pixels> {
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        let path = data_dir()
            .join("covers")
            .join(format!("{:016x}.img", hasher.finish()));
        if let Ok(bytes) = std::fs::read(&path) {
            if let Some(pixels) = decode_image(&bytes) {
                return Some(pixels);
            }
        }
        let bytes = self.bytes(url)?;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, &bytes);
        decode_image(&bytes)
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

fn client_for(session: &Session) -> Client<HttpTransport> {
    let mut client = Client::new(
        HttpTransport::new(),
        &session.server_url,
        "Android",
        &session.device_id,
    );
    client.set_session(&session.user_id, &session.token);
    client
}

// ------------------------------------------------- sessão e preferências

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RUSTFIN_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = ANDROID_DATA_DIR.lock().ok().and_then(|g| g.clone()) {
        return dir;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/rustfin")
}

static ANDROID_DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static ANDROID_VM: AtomicUsize = AtomicUsize::new(0);
static ANDROID_ACTIVITY: AtomicUsize = AtomicUsize::new(0);
// Aba pedida pelo atalho do launcher, rustfin://tab/N, menos um sem pedido.
static INITIAL_TAB: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

fn session_path() -> PathBuf {
    data_dir().join("session.json")
}

fn prefs_path() -> PathBuf {
    data_dir().join("prefs.json")
}

fn load_session() -> Option<Session> {
    let text = std::fs::read_to_string(session_path()).ok()?;
    let session: Session = serde_json::from_str(&text).ok()?;
    session.is_valid().then_some(session)
}

fn save_session(session: &Session) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(text) = serde_json::to_string(session) {
        let _ = std::fs::write(session_path(), text);
    }
}

fn clear_session() {
    let _ = std::fs::remove_file(session_path());
}

fn load_prefs() -> Prefs {
    std::fs::read_to_string(prefs_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_prefs(prefs: &Prefs) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(text) = serde_json::to_string(prefs) {
        let _ = std::fs::write(prefs_path(), text);
    }
}

fn device_id(session: Option<&Session>) -> String {
    if let Some(s) = session {
        if !s.device_id.is_empty() {
            return s.device_id.clone();
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("rustfin-{nanos:x}")
}

// ------------------------------------------------- abertura por etapa

fn stage_path() -> PathBuf {
    data_dir().join("startup-stage.txt")
}

fn mark_stage(stage: &str) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(stage_path(), stage);
}

fn mark_home_stage(stage: &str) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(data_dir().join("home-stage.txt"), stage);
}

fn previous_home_stage() -> Option<String> {
    let text = std::fs::read_to_string(data_dir().join("home-stage.txt")).ok()?;
    let stage = text.trim().to_string();
    (!stage.is_empty() && stage != "ok" && stage != "vazia").then_some(stage)
}

fn previous_stage() -> Option<String> {
    let text = std::fs::read_to_string(stage_path()).ok()?;
    let stage = text.trim().to_string();
    (!stage.is_empty() && stage != "ok").then_some(stage)
}

// --------------------------------------------------------------- capas

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

fn decode_image(bytes: &[u8]) -> Option<Pixels> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    buffer.make_mut_bytes().copy_from_slice(img.as_raw());
    Some(buffer)
}

#[derive(Clone)]
struct CardData {
    id: String,
    kind: String,
    title: String,
    subtitle: String,
    progress: f32,
    playable: bool,
    image: Option<Pixels>,
    seed: usize,
}

const PALETTE: [((u8, u8, u8), (u8, u8, u8)); 6] = [
    ((30, 90, 200), (110, 190, 250)),
    ((80, 40, 180), (190, 120, 240)),
    ((10, 120, 95), (90, 220, 180)),
    ((150, 50, 30), (250, 140, 80)),
    ((20, 60, 120), (60, 180, 230)),
    ((110, 30, 90), (230, 110, 180)),
];

fn palette(seed: usize) -> (Color, Color) {
    let (a, b) = PALETTE[seed % PALETTE.len()];
    (
        Color::from_rgb_u8(a.0, a.1, a.2),
        Color::from_rgb_u8(b.0, b.1, b.2),
    )
}

fn to_card(data: &CardData) -> Card {
    let (a, b) = palette(data.seed);
    Card {
        id: data.id.clone().into(),
        kind: data.kind.clone().into(),
        title: data.title.clone().into(),
        subtitle: data.subtitle.clone().into(),
        color_a: a,
        color_b: b,
        progress: data.progress,
        has_progress: data.progress > 0.0,
        playable: data.playable,
        image: data
            .image
            .clone()
            .map(Image::from_rgba8)
            .unwrap_or_default(),
        has_image: data.image.is_some(),
    }
}

fn to_rows(cards: &[CardData]) -> Vec<GridRow> {
    let empty = CardData {
        id: String::new(),
        kind: String::new(),
        title: String::new(),
        subtitle: String::new(),
        progress: 0.0,
        playable: false,
        image: None,
        seed: 0,
    };
    cards
        .chunks(3)
        .map(|chunk| {
            let get = |i: usize| chunk.get(i).unwrap_or(&empty);
            let (a, b, c) = (get(0), get(1), get(2));
            let (aa, ab) = palette(a.seed);
            let (ba, bb) = palette(b.seed);
            let (ca, cb) = palette(c.seed);
            GridRow {
                a_id: a.id.clone().into(),
                a_kind: a.kind.clone().into(),
                a_title: a.title.clone().into(),
                a_subtitle: a.subtitle.clone().into(),
                a_a: aa,
                a_b: ab,
                b_id: b.id.clone().into(),
                b_kind: b.kind.clone().into(),
                b_title: b.title.clone().into(),
                b_subtitle: b.subtitle.clone().into(),
                b_a: ba,
                b_b: bb,
                c_id: c.id.clone().into(),
                c_kind: c.kind.clone().into(),
                c_title: c.title.clone().into(),
                c_subtitle: c.subtitle.clone().into(),
                c_a: ca,
                c_b: cb,
                a_image: a.image.clone().map(Image::from_rgba8).unwrap_or_default(),
                a_has_image: a.image.is_some(),
                b_image: b.image.clone().map(Image::from_rgba8).unwrap_or_default(),
                b_has_image: b.image.is_some(),
                c_image: c.image.clone().map(Image::from_rgba8).unwrap_or_default(),
                c_has_image: c.image.is_some(),
            }
        })
        .collect()
}

fn model_cards(cards: &[CardData]) -> ModelRc<Card> {
    ModelRc::new(VecModel::from(
        cards.iter().map(to_card).collect::<Vec<_>>(),
    ))
}

fn subtitle_for(lang: Lang, item: &Item) -> String {
    if let Some(series) = &item.series_name {
        let season = item.parent_index_number.unwrap_or(0);
        let episode = item.index_number.unwrap_or(0);
        if season > 0 && episode > 0 {
            return format!("{series} · T{season}:E{episode}");
        }
        return series.clone();
    }
    if item.progress().is_some() {
        if let Some(left) = item.minutes_left() {
            return tr(lang, "minutes_left").replace("{minutes}", &left.to_string());
        }
    }
    if let Some(year) = item.production_year {
        return year.to_string();
    }
    if let Some(count) = item.child_count {
        return tr_count(lang, "items_count", count.max(0) as u64);
    }
    String::new()
}

fn kind_of(item: &Item) -> String {
    if item.is_library() {
        "library".into()
    } else {
        item.item_type.to_lowercase()
    }
}

fn cards_without_images(lang: Lang, items: &[Item], playable: bool, seed0: usize) -> Vec<CardData> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| CardData {
            id: item.id.clone(),
            kind: kind_of(item),
            title: item.name.clone(),
            subtitle: subtitle_for(lang, item),
            progress: item.progress().unwrap_or(0.0) as f32,
            playable,
            image: None,
            seed: seed0 + i,
        })
        .collect()
}

fn fill_images(
    client: &Client<HttpTransport>,
    transport: &HttpTransport,
    items: &[Item],
    cards: &mut [CardData],
    image_kind: &str,
    width: u32,
) {
    for (item, card) in items.iter().zip(cards.iter_mut()) {
        let tag = item.image_tags.get(image_kind).map(|s| s.as_str());
        let url = client.image_url(&item.id, image_kind, width, tag);
        card.image = transport.image_cached(&url);
    }
}

// ---------------------------------------------------------------- estado

#[derive(Clone)]
struct ServerEntry {
    name: String,
    url: String,
    on_network: bool,
}

#[derive(Clone)]
struct DetailsState {
    item: Item,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    seasons: Vec<Item>,
    season_selected: usize,
    episodes: Vec<Item>,
}

#[derive(Clone)]
struct PlayerState {
    item_id: String,
    title: String,
    subtitle: String,
    media_source_id: String,
    play_session_id: String,
    play_method: String,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    quality: usize,
    speed: f32,
    duration_ms: i64,
    position_ms: i64,
    playing: bool,
    fullscreen: bool,
    controls_until: std::time::Instant,
    last_report: std::time::Instant,
    demo: bool,
    offline: bool,
}

struct State {
    lang: Lang,
    session: Option<Session>,
    prefs: Prefs,
    servers: Vec<ServerEntry>,
    details: Option<DetailsState>,
    player: Option<PlayerState>,
    sheet_kind: i32,
    search_generation: usize,
    discovery_generation: usize,
    home_generation: usize,
    details_generation: usize,
    details_request: Option<(String, String)>,
    downloads: Vec<DownloadEntry>,
    download_pause: HashMap<String, Arc<AtomicBool>>,
    update_apk: Option<PathBuf>,
}

type Shared = Arc<Mutex<State>>;

fn lang_of(state: &Shared) -> Lang {
    state.lock().map(|s| s.lang).unwrap_or(Lang::Pt)
}

fn apply_language(lang: Lang, app: &AppWindow) {
    app.set_t_home(tr(lang, "home").into());
    app.set_t_library(tr(lang, "library").into());
    app.set_t_search(tr(lang, "search").into());
    app.set_t_settings(tr(lang, "settings").into());
    app.set_t_my_media(tr(lang, "my_media").into());
    app.set_t_continue(tr(lang, "continue_watching").into());
    app.set_t_next_up(tr(lang, "next_up").into());
    app.set_t_recent(tr(lang, "recently_added").into());
    app.set_t_connect(tr(lang, "connect_server").into());
    app.set_t_server(tr(lang, "server_address").into());
    app.set_t_server_hint(tr(lang, "server_address_hint").into());
    app.set_t_port(tr(lang, "port").into());
    app.set_t_available(tr(lang, "available_servers").into());
    app.set_t_searching(tr(lang, "searching_servers").into());
    app.set_t_no_servers(tr(lang, "no_servers_found").into());
    app.set_t_auto_connect(tr(lang, "auto_connect").into());
    app.set_t_auto_hint(tr(lang, "auto_connect_hint").into());
    app.set_t_username(tr(lang, "username").into());
    app.set_t_password(tr(lang, "password").into());
    app.set_t_sign_in(tr(lang, "sign_in").into());
    app.set_t_quick(tr(lang, "quick_connect").into());
    app.set_t_quick_hint(tr(lang, "quick_code_hint").into());
    app.set_t_connecting(tr(lang, "connecting").into());
    app.set_t_sign_out(tr(lang, "sign_out").into());
    app.set_t_language(tr(lang, "language").into());
    app.set_t_search_hint(tr(lang, "search_hint").into());
    app.set_t_version(tr(lang, "version").into());
    app.set_t_loading(tr(lang, "loading").into());
    app.set_t_retry(tr(lang, "retry").into());
    app.set_t_empty_home(tr(lang, "empty_home").into());
    app.set_t_close(tr(lang, "close").into());
    app.set_t_cancel(tr(lang, "cancel").into());
    app.set_t_connecting_to(tr(lang, "connecting_to").into());
    app.set_t_watch(tr(lang, "watch").into());
    app.set_t_favorite(tr(lang, "favorite").into());
    app.set_t_watched(tr(lang, "watched").into());
    app.set_t_more(tr(lang, "more").into());
    app.set_t_cast(tr(lang, "cast").into());
    app.set_t_episodes(tr(lang, "episodes").into());
    app.set_t_audio(tr(lang, "audio").into());
    app.set_t_subtitles(tr(lang, "subtitles").into());
    app.set_t_quality(tr(lang, "quality").into());
    app.set_t_speed(tr(lang, "speed").into());
    app.set_t_fullscreen(tr(lang, "fullscreen").into());
    app.set_t_downloads(tr(lang, "downloads").into());
    app.set_t_no_downloads(tr(lang, "no_downloads").into());
    app.set_t_no_downloads_hint(in_hint(lang));
    app.set_t_profiles(tr(lang, "profiles").into());
    app.set_t_add_profile(tr(lang, "add_profile").into());
    app.set_t_appearance(tr(lang, "appearance").into());
    app.set_t_theme_dark(tr(lang, "theme_dark").into());
    app.set_t_theme_light(tr(lang, "theme_light").into());
    app.set_t_theme_oled(tr(lang, "theme_oled").into());
    app.set_t_playback(tr(lang, "playback").into());
    app.set_t_default_quality(tr(lang, "default_quality").into());
    app.set_t_default_audio(tr(lang, "default_audio").into());
    app.set_t_default_subtitles(tr(lang, "default_subtitles").into());
    app.set_t_check_updates(tr(lang, "check_updates").into());
    app.set_t_install_update(tr(lang, "install_update").into());
    app.set_app_version(VERSION.into());
}

fn in_hint(lang: Lang) -> slint::SharedString {
    tr(lang, "no_downloads_hint").into()
}

fn error_text(lang: Lang, error: &Error) -> String {
    match error {
        Error::Http(401, _) | Error::Http(403, _) => tr(lang, "error_login").into(),
        Error::Http(code, _) => format!("{} ({code})", tr(lang, "error_server")),
        Error::Network(_) => tr(lang, "error_network").into(),
        _ => tr(lang, "error_server").into(),
    }
}

fn fmt_time(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn fmt_duration_ticks(ticks: i64) -> String {
    let minutes = ticks / 600_000_000;
    if minutes >= 60 {
        format!("{}h{:02}", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

// ------------------------------------------------------------- servidores

fn apply_servers(app: &AppWindow, state: &Shared) {
    let (lang, servers) = state
        .lock()
        .map(|s| (s.lang, s.servers.clone()))
        .unwrap_or((Lang::Pt, Vec::new()));
    let rows: Vec<ServerRow> = servers
        .iter()
        .map(|server| ServerRow {
            name: friendly_server_name(&server.name, "", &server.url).into(),
            address: host_of(&server.url).into(),
            badge: tr(
                lang,
                if server.on_network {
                    "on_network"
                } else {
                    "remembered"
                },
            )
            .into(),
        })
        .collect();
    app.set_servers(ModelRc::new(VecModel::from(rows)));
}

/// Lista inicial: só lembrados, na hora. A descoberta entra depois,
/// sem apagar o que já está na tela.
fn seed_servers(state: &Shared) {
    if let Ok(mut s) = state.lock() {
        s.servers = s
            .prefs
            .known_servers
            .iter()
            .map(|known| ServerEntry {
                name: known.name.clone(),
                url: known.url.clone(),
                on_network: false,
            })
            .collect();
    }
}

fn start_discovery(weak: slint::Weak<AppWindow>, state: Shared) {
    let generation = state
        .lock()
        .map(|mut s| {
            s.discovery_generation += 1;
            s.discovery_generation
        })
        .unwrap_or(0);
    if let Some(app) = weak.upgrade() {
        app.set_searching_servers(true);
        apply_servers(&app, &state);
    }
    std::thread::spawn(move || {
        let found = discover(std::time::Duration::from_secs(3));
        let state2 = state.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let current = state2.lock().map(|s| s.discovery_generation).unwrap_or(0);
            if current != generation {
                return;
            }
            if let Ok(mut s) = state2.lock() {
                // Endereço da rede local guardado junto dos outros do
                // mesmo servidor, pelo Id da descoberta.
                for server in &found {
                    s.prefs
                        .remember_id(&server.name, &server.address, &server.id);
                }
                save_prefs(&s.prefs);
                let mut merged: Vec<ServerEntry> = found
                    .iter()
                    .map(|server| ServerEntry {
                        name: server.name.clone(),
                        url: server.address.clone(),
                        on_network: true,
                    })
                    .collect();
                for known in &s.prefs.known_servers {
                    if !merged.iter().any(|m| m.url == known.url) {
                        merged.push(ServerEntry {
                            name: known.name.clone(),
                            url: known.url.clone(),
                            on_network: false,
                        });
                    }
                }
                s.servers = merged;
            }
            if let Some(app) = weak.upgrade() {
                app.set_searching_servers(false);
                apply_servers(&app, &state2);
            }
        });
    });
}

fn remember_server(state: &Shared, name: &str, url: &str) {
    remember_server_id(state, name, url, "");
}

fn remember_server_id(state: &Shared, name: &str, url: &str, id: &str) {
    if let Ok(mut s) = state.lock() {
        s.prefs.remember_id(name, url, id);
        save_prefs(&s.prefs);
    }
    seed_servers(state);
}

// ------------------------------------------------------------------- home

struct HomeLoad {
    remaining: AtomicUsize,
    any_content: AtomicBool,
    generation: usize,
}

fn home_current(state: &Shared, generation: usize) -> bool {
    state
        .lock()
        .map(|s| s.home_generation == generation)
        .unwrap_or(false)
}

/// Home que nunca fica presa no Carregando. Cada endereço conhecido
/// do mesmo servidor é provado com timeout curto, na ordem da sessão
/// e depois os outros, rede local e Tailscale. O primeiro que
/// responde vira o endereço da sessão e as fileiras carregam dele.
/// Erro só quando nenhum endereço responde, caindo para a tela de
/// conexão com o motivo. Cancelar invalida a geração e o que estiver
/// em voo é descartado ao voltar.
fn refresh_home(weak: slint::Weak<AppWindow>, state: Shared, _from_auto: bool) {
    let (lang, session, candidates, generation) = {
        let Ok(mut s) = state.lock() else { return };
        s.home_generation += 1;
        let Some(session) = s.session.clone() else {
            return;
        };
        let candidates = s.prefs.addresses_for(
            &session.server_url,
            &session.server_name,
            &session.server_id,
        );
        (s.lang, session, candidates, s.home_generation)
    };
    if let Some(app) = weak.upgrade() {
        app.set_home_loading(true);
        app.set_home_error("".into());
        app.set_home_empty(false);
        app.set_connecting_address(host_of(&candidates[0]).into());
        app.set_t_connecting_to(
            tr(lang, "connecting_to")
                .replace("{address}", &host_of(&candidates[0]))
                .into(),
        );
    }
    mark_home_stage(&format!("tentando {}", host_of(&candidates[0])));

    std::thread::spawn(move || {
        // Prova curta por endereço: conectar em 3 segundos e pedido
        // inteiro em 6. Inalcançável cai para o próximo sem prender.
        let weak_probe = weak.clone();
        let state_probe = state.clone();
        let session_probe = session.clone();
        let mut first = true;
        let reached = first_reachable(&candidates, |url| {
            if !home_current(&state_probe, generation) {
                return Err(Error::Network("cancelado".into()));
            }
            if !first {
                mark_home_stage(&format!("tentando {}", host_of(url)));
                let weak_ui = weak_probe.clone();
                let address = host_of(url);
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak_ui.upgrade() {
                        app.set_t_connecting_to(
                            tr(lang, "connecting_to")
                                .replace("{address}", &address)
                                .into(),
                        );
                        app.set_connecting_address(address.into());
                    }
                });
            }
            first = false;
            let mut probe_session = session_probe.clone();
            probe_session.server_url = url.to_string();
            let mut client = Client::new(
                HttpTransport::with_timeout(6),
                url,
                "Android",
                &probe_session.device_id,
            );
            client.set_session(&probe_session.user_id, &probe_session.token);
            client.views().map(|views| (probe_session, views))
        });

        let (url, (session, views)) = match reached {
            Ok(pair) => pair,
            Err(error) => {
                if !home_current(&state, generation) {
                    return;
                }
                mark_home_stage("nenhum endereco respondeu");
                let tried = candidates
                    .iter()
                    .map(|url| host_of(url))
                    .collect::<Vec<_>>()
                    .join(", ");
                let reason = error
                    .as_ref()
                    .map(|e| error_text(lang, e))
                    .unwrap_or_else(|| tr(lang, "error_network").into());
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_home_loading(false);
                        app.set_connected(false);
                        app.set_status_text(
                            format!(
                                "{} ({reason})",
                                tr(lang, "error_no_address").replace("{address}", &tried)
                            )
                            .into(),
                        );
                        apply_servers(&app, &state);
                        start_discovery(app.as_weak(), state.clone());
                    }
                });
                return;
            }
        };

        if !home_current(&state, generation) {
            return;
        }
        mark_home_stage(&format!("respondeu {}", host_of(&url)));
        // O endereço que respondeu vira o da sessão e fica guardado
        // junto dos outros do mesmo servidor.
        if let Ok(mut s) = state.lock() {
            s.session = Some(session.clone());
            s.prefs
                .remember_id(&session.server_name, &url, &session.server_id);
            save_prefs(&s.prefs);
        }
        save_session(&session);
        seed_servers(&state);

        // Bibliotecas já provadas entram na tela e o Carregando sai
        // aqui, sem esperar capa nem as outras fileiras.
        let load = Arc::new(HomeLoad {
            remaining: AtomicUsize::new(4),
            any_content: AtomicBool::new(!views.is_empty()),
            generation,
        });
        {
            let cards = cards_without_images(lang, &views, false, 0);
            let cards_ui = cards.clone();
            let weak_ui = weak.clone();
            let state_ui = state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if home_current(&state_ui, generation) {
                    if let Some(app) = weak_ui.upgrade() {
                        app.set_libraries(model_cards(&cards_ui));
                        app.set_home_loading(false);
                        app.set_connecting_address("".into());
                    }
                }
            });
            // Capas das bibliotecas em segundo plano, sem segurar nada.
            let weak_img = weak.clone();
            let state_img = state.clone();
            let session_img = session.clone();
            std::thread::spawn(move || {
                let client = client_for(&session_img);
                let transport = HttpTransport::with_timeout(8);
                let mut cards = cards;
                fill_images(&client, &transport, &views, &mut cards, "Primary", 480);
                if home_current(&state_img, generation) {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak_img.upgrade() {
                            app.set_libraries(model_cards(&cards));
                        }
                    });
                }
            });
        }

        // Demais fileiras em paralelo, cada uma aplicada assim que
        // chega. O modelo nunca é limpo antes de dado novo.
        for row in 1..5 {
            let weak = weak.clone();
            let state = state.clone();
            let session = session.clone();
            let load = load.clone();
            std::thread::spawn(move || {
                let client = client_for(&session);
                let transport = HttpTransport::with_timeout(8);
                let result: Result<Vec<Item>, Error> = match row {
                    1 => client.resume(12),
                    2 => client.next_up(12),
                    3 => {
                        let mut latest = Vec::new();
                        match client.views() {
                            Ok(views) => {
                                for view in views.iter().take(3) {
                                    if let Ok(items) = client.latest(&view.id, 12) {
                                        latest.extend(items);
                                    }
                                }
                                latest.truncate(12);
                                Ok(latest)
                            }
                            Err(e) => Err(e),
                        }
                    }
                    _ => client.all_titles(90),
                };

                if let Ok(items) = result {
                    if !items.is_empty() {
                        load.any_content.store(true, Ordering::SeqCst);
                    }
                    let (image_kind, width, playable, seed0) = match row {
                        1 => ("Backdrop", 480, true, 1),
                        2 => ("Backdrop", 480, true, 2),
                        3 => ("Primary", 300, false, 3),
                        _ => ("Primary", 300, false, 4),
                    };
                    let mut cards = cards_without_images(lang, &items, playable, seed0);
                    let apply = |cards: &[CardData]| {
                        if !home_current(&state, load.generation) {
                            return;
                        }
                        let cards = cards.to_vec();
                        let weak = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(app) = weak.upgrade() {
                                match row {
                                    1 => app.set_resume(model_cards(&cards)),
                                    2 => app.set_next_up(model_cards(&cards)),
                                    3 => app.set_latest(model_cards(&cards)),
                                    _ => app.set_grid_rows(ModelRc::new(VecModel::from(to_rows(
                                        &cards,
                                    )))),
                                }
                            }
                        });
                    };
                    apply(&cards);
                    // Capas depois dos cartões, sem segurar a fileira.
                    fill_images(&client, &transport, &items, &mut cards, image_kind, width);
                    apply(&cards);
                }

                if load.remaining.fetch_sub(1, Ordering::SeqCst) == 1
                    && home_current(&state, load.generation)
                {
                    let any = load.any_content.load(Ordering::SeqCst);
                    mark_home_stage(if any { "ok" } else { "vazia" });
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak.upgrade() {
                            app.set_home_loading(false);
                            if !any {
                                app.set_home_empty(true);
                            }
                        }
                    });
                }
            });
        }
    });
}

fn enter_home(app: &AppWindow, state: &Shared, session: &Session, from_auto: bool) {
    let lang = lang_of(state);
    app.set_connected(true);
    app.set_tab(0);
    app.set_status_text("".into());
    app.set_server_label(
        friendly_server_name(
            &session.server_name,
            &session.server_id,
            &session.server_url,
        )
        .into(),
    );
    app.set_user_label(
        tr(lang, "connected_as")
            .replace("{user}", &session.user_name)
            .into(),
    );
    apply_settings(app, state);
    refresh_home(app.as_weak(), state.clone(), from_auto);
}

// ----------------------------------------------------------------- player
// Motor Media3 controlado pelo Rust pela cola Java mínima
// PlayerBridge, só primitivas. Fora do Android, um motor fictício
// serve para a auditoria visual.

mod bridge {
    #[cfg(target_os = "android")]
    mod imp {
        use jni::objects::{JClass, JObject, JValue};
        use jni::JavaVM;
        use std::sync::Mutex;

        static CLASS: Mutex<usize> = Mutex::new(0);

        fn with_env<R>(f: impl FnOnce(&mut jni::JNIEnv, &JClass) -> Option<R>) -> Option<R> {
            let vm_ptr = super::super::ANDROID_VM.load(std::sync::atomic::Ordering::SeqCst);
            let activity_ptr =
                super::super::ANDROID_ACTIVITY.load(std::sync::atomic::Ordering::SeqCst);
            if vm_ptr == 0 || activity_ptr == 0 {
                return None;
            }
            let vm = unsafe { JavaVM::from_raw(vm_ptr as *mut _) }.ok()?;
            let mut env = vm.attach_current_thread().ok()?;
            // A classe do app só aparece pelo carregador da Activity.
            let mut class_global = CLASS.lock().ok()?;
            if *class_global == 0 {
                let activity = unsafe { JObject::from_raw(activity_ptr as jni::sys::jobject) };
                let loader = env
                    .call_method(
                        &activity,
                        "getClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        &[],
                    )
                    .ok()?
                    .l()
                    .ok()?;
                let name = env.new_string("app.rustfin.PlayerBridge").ok()?;
                let class = env
                    .call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )
                    .ok()?
                    .l()
                    .ok()?;
                let global = env.new_global_ref(&class).ok()?;
                *class_global = global.as_obj().as_raw() as usize;
                std::mem::forget(global);
                // init(Activity) uma vez, com a Activity real.
                let class_obj: JClass =
                    unsafe { JObject::from_raw(*class_global as jni::sys::jobject) }.into();
                let _ = env.call_static_method(
                    &class_obj,
                    "init",
                    "(Landroid/app/Activity;)V",
                    &[JValue::Object(&activity)],
                );
                let _ = env.exception_clear();
            }
            let class_obj: JClass =
                unsafe { JObject::from_raw(*class_global as jni::sys::jobject) }.into();
            let result = f(&mut env, &class_obj);
            let _ = env.exception_clear();
            result
        }

        #[derive(Clone, Copy)]
        enum Arg {
            None,
            Long(i64),
            Float(f32),
            Int(i32),
            Bool(bool),
        }

        fn call_void(name: &str, sig: &str, arg: Arg) {
            let name = name.to_string();
            let sig = sig.to_string();
            with_env(|env, class| {
                let values: Vec<JValue> = match arg {
                    Arg::None => Vec::new(),
                    Arg::Long(v) => vec![JValue::Long(v)],
                    Arg::Float(v) => vec![JValue::Float(v)],
                    Arg::Int(v) => vec![JValue::Int(v)],
                    Arg::Bool(v) => vec![JValue::Bool(v as jni::sys::jboolean)],
                };
                let _ = env.call_static_method(class, &name, &sig, &values);
                Some(())
            });
        }

        pub fn play(url: &str, subtitle_url: &str, subtitle_mime: &str, start_ms: i64) {
            let (url, sub, mime) = (
                url.to_string(),
                subtitle_url.to_string(),
                subtitle_mime.to_string(),
            );
            with_env(|env, class| {
                let jurl = env.new_string(&url).ok()?;
                let jsub = env.new_string(&sub).ok()?;
                let jmime = env.new_string(&mime).ok()?;
                let _ = env.call_static_method(
                    class,
                    "play",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V",
                    &[
                        JValue::Object(&jurl),
                        JValue::Object(&jsub),
                        JValue::Object(&jmime),
                        JValue::Long(start_ms),
                    ],
                );
                Some(())
            });
        }

        pub fn pause() {
            call_void("pause", "()V", Arg::None);
        }
        pub fn resume() {
            call_void("resume", "()V", Arg::None);
        }
        pub fn stop() {
            call_void("stop", "()V", Arg::None);
        }
        pub fn seek_to(ms: i64) {
            call_void("seekTo", "(J)V", Arg::Long(ms));
        }
        pub fn set_speed(speed: f32) {
            call_void("setSpeed", "(F)V", Arg::Float(speed));
        }
        pub fn select_audio(group: i32) {
            call_void("selectAudio", "(I)V", Arg::Int(group));
        }
        pub fn select_subtitle(group: i32) {
            call_void("selectSubtitle", "(I)V", Arg::Int(group));
        }
        pub fn set_fullscreen(on: bool) {
            call_void("setFullscreen", "(Z)V", Arg::Bool(on));
        }

        pub fn start_download(url: &str, path: &str, title: &str, id: &str) {
            let (url, path, title, id) = (
                url.to_string(),
                path.to_string(),
                title.to_string(),
                id.to_string(),
            );
            with_env(|env, class| {
                let jurl = env.new_string(&url).ok()?;
                let jpath = env.new_string(&path).ok()?;
                let jtitle = env.new_string(&title).ok()?;
                let jid = env.new_string(&id).ok()?;
                let _ = env.call_static_method(
                    class,
                    "startDownload",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    &[
                        JValue::Object(&jurl),
                        JValue::Object(&jpath),
                        JValue::Object(&jtitle),
                        JValue::Object(&jid),
                    ],
                );
                Some(())
            });
        }

        pub fn pause_download(id: &str) {
            let id = id.to_string();
            with_env(|env, class| {
                let jid = env.new_string(&id).ok()?;
                let _ = env.call_static_method(
                    class,
                    "pauseDownload",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&jid)],
                );
                Some(())
            });
        }

        pub fn cancel_download(id: &str) {
            let id = id.to_string();
            with_env(|env, class| {
                let jid = env.new_string(&id).ok()?;
                let _ = env.call_static_method(
                    class,
                    "cancelDownload",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&jid)],
                );
                Some(())
            });
        }

        pub fn install_apk(path: &str) {
            let path = path.to_string();
            with_env(|env, class| {
                let jpath = env.new_string(&path).ok()?;
                let _ = env.call_static_method(
                    class,
                    "installApk",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&jpath)],
                );
                Some(())
            });
        }

        fn call_long(name: &str) -> i64 {
            let name = name.to_string();
            with_env(|env, class| {
                env.call_static_method(class, &name, "()J", &[])
                    .ok()?
                    .j()
                    .ok()
            })
            .unwrap_or(0)
        }

        fn call_string(name: &str) -> String {
            let name = name.to_string();
            with_env(|env, class| {
                let value = env
                    .call_static_method(class, &name, "()Ljava/lang/String;", &[])
                    .ok()?
                    .l()
                    .ok()?;
                if value.is_null() {
                    return Some(String::new());
                }
                let jstring = jni::objects::JString::from(value);
                let text = env.get_string(&jstring).ok()?;
                Some(text.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
        }

        pub fn position_ms() -> i64 {
            call_long("positionMs")
        }
        pub fn duration_ms() -> i64 {
            call_long("durationMs")
        }
        pub fn buffered_ms() -> i64 {
            call_long("bufferedMs")
        }
        pub fn is_playing() -> bool {
            with_env(|env, class| {
                env.call_static_method(class, "isPlaying", "()Z", &[])
                    .ok()?
                    .z()
                    .ok()
            })
            .unwrap_or(false)
        }
        pub fn error() -> String {
            call_string("error")
        }
        pub fn cue_text() -> String {
            call_string("cueText")
        }
        pub fn tracks_json() -> String {
            call_string("tracksJson")
        }
    }

    #[cfg(not(target_os = "android"))]
    mod imp {
        use std::sync::Mutex;
        static DEMO: Mutex<(i64, i64, bool)> = Mutex::new((0, 6_720_000, false));
        pub fn play(_url: &str, _sub: &str, _mime: &str, start_ms: i64) {
            if let Ok(mut d) = DEMO.lock() {
                d.0 = start_ms;
                d.2 = true;
            }
        }
        pub fn pause() {
            if let Ok(mut d) = DEMO.lock() {
                d.2 = false;
            }
        }
        pub fn resume() {
            if let Ok(mut d) = DEMO.lock() {
                d.2 = true;
            }
        }
        pub fn stop() {
            if let Ok(mut d) = DEMO.lock() {
                d.2 = false;
            }
        }
        pub fn seek_to(ms: i64) {
            if let Ok(mut d) = DEMO.lock() {
                d.0 = ms;
            }
        }
        pub fn set_speed(_speed: f32) {}
        pub fn select_audio(_group: i32) {}
        pub fn select_subtitle(_group: i32) {}
        pub fn set_fullscreen(_on: bool) {}
        pub fn start_download(_url: &str, _path: &str, _title: &str, _id: &str) {}
        pub fn pause_download(_id: &str) {}
        pub fn cancel_download(_id: &str) {}
        pub fn install_apk(_path: &str) {}
        pub fn position_ms() -> i64 {
            DEMO.lock().map(|d| d.0).unwrap_or(0)
        }
        pub fn duration_ms() -> i64 {
            DEMO.lock().map(|d| d.1).unwrap_or(0)
        }
        pub fn buffered_ms() -> i64 {
            position_ms() + 120_000
        }
        pub fn is_playing() -> bool {
            DEMO.lock().map(|d| d.2).unwrap_or(false)
        }
        pub fn error() -> String {
            String::new()
        }
        pub fn cue_text() -> String {
            String::new()
        }
        pub fn tracks_json() -> String {
            "{\"audio\":[],\"subtitle\":[]}".into()
        }
    }

    pub use imp::*;
}

const QUALITIES: [(Option<i64>, &str); 11] = [
    (None, ""),
    (None, ""),
    (Some(20_000_000), "1080p · 20 Mbps"),
    (Some(8_000_000), "720p · 8 Mbps"),
    (Some(3_000_000), "480p · 3 Mbps"),
    (Some(1_500_000), "360p · 1.5 Mbps"),
    (Some(60_000_000), "2160p · 60 Mbps"),
    (Some(30_000_000), "1440p · 30 Mbps"),
    (Some(4_500_000), "576p · 4.5 Mbps"),
    (Some(720_000), "240p · 0.7 Mbps"),
    (Some(420_000), "144p · 0.4 Mbps"),
];
/// Ordem de exibicao da escada, indices antigos preservados nas prefs.
const QUALITY_ORDER: [usize; 11] = [0, 1, 6, 7, 2, 3, 8, 4, 5, 9, 10];

const SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

fn quality_label(lang: Lang, index: usize) -> String {
    match index {
        0 => tr(lang, "quality_auto").into(),
        1 => format!("{} · {}", tr(lang, "quality_original"), tr(lang, "direct_play")),
        _ => QUALITIES[index].1.into(),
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

/// Abre o player para um item: negocia com o servidor pelo
/// PlaybackInfo oficial, continua de onde parou e reporta o início.
fn start_playback(weak: slint::Weak<AppWindow>, state: Shared, item_id: String) {
    let (lang, session, audio_index, subtitle_index, quality, audio_lang, subtitle_lang) = state
        .lock()
        .map(|s| {
            let (audio, subtitle) = s
                .details
                .as_ref()
                .map(|d| (d.audio_index, d.subtitle_index))
                .unwrap_or((None, None));
            (
                s.lang,
                s.session.clone(),
                audio,
                subtitle,
                s.prefs.quality,
                s.prefs.audio_lang.clone(),
                s.prefs.subtitle_lang.clone(),
            )
        })
        .unwrap_or((Lang::Pt, None, None, None, 0, String::new(), String::new()));
    let Some(session) = session else { return };
    if let Some(app) = weak.upgrade() {
        app.set_show_player(true);
        app.set_player_buffering(true);
        app.set_player_error("".into());
        app.set_player_controls(true);
        app.set_player_cue("".into());
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let item = client.item(&item_id).unwrap_or_default();
        let start_ticks = item
            .user_data
            .as_ref()
            .map(|d| d.playback_position_ticks)
            .unwrap_or(0);
        // Padrões dos Ajustes: qualidade vira limite de bitrate e
        // idioma padrão escolhe a faixa quando os detalhes não
        // escolheram uma à mão.
        let pick = |kind: &str, code: &str| -> Option<i64> {
            if code.is_empty() {
                return None;
            }
            item.media_sources.first().and_then(|source| {
                source
                    .media_streams
                    .iter()
                    .find(|stream| {
                        stream.stream_type.eq_ignore_ascii_case(kind)
                            && stream
                                .language
                                .as_deref()
                                .map(|lang| lang.eq_ignore_ascii_case(code))
                                .unwrap_or(false)
                    })
                    .map(|stream| stream.index)
            })
        };
        let audio_index = audio_index.or_else(|| pick("Audio", &audio_lang));
        let subtitle_index = if subtitle_lang == "off" {
            None
        } else {
            subtitle_index.or_else(|| pick("Subtitle", &subtitle_lang))
        };
        let bitrate = QUALITIES.get(quality).and_then(|q| q.0);
        let result =
            client.playback_info(&item_id, bitrate, audio_index, subtitle_index, start_ticks);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match result {
                Ok(info) => {
                    let Some(source) = info.media_sources.first() else {
                        app.set_player_buffering(false);
                        app.set_player_error(tr(lang, "error_playback").into());
                        return;
                    };
                    let Some(url) = client.stream_url(&item_id, source) else {
                        app.set_player_buffering(false);
                        app.set_player_error(tr(lang, "error_playback").into());
                        return;
                    };
                    let method = if source.supports_direct_play {
                        "DirectPlay"
                    } else if source.supports_direct_stream {
                        "DirectStream"
                    } else {
                        "Transcode"
                    };
                    // Legenda externa escolhida vai junto em VTT.
                    let (subtitle_url, subtitle_mime) = match subtitle_index {
                        Some(index)
                            if source
                                .media_streams
                                .iter()
                                .any(|s| s.index == index && s.is_external) =>
                        {
                            (
                                client.subtitle_url(&item_id, source, index),
                                "text/vtt".to_string(),
                            )
                        }
                        _ => (String::new(), String::new()),
                    };
                    let title = if item.name.is_empty() {
                        app.get_player_title().to_string()
                    } else {
                        item.name.clone()
                    };
                    let subtitle = match (
                        &item.series_name,
                        item.parent_index_number,
                        item.index_number,
                    ) {
                        (Some(series), Some(season), Some(episode)) => {
                            format!("{series} · T{season}:E{episode}")
                        }
                        _ => item
                            .production_year
                            .map(|year| year.to_string())
                            .unwrap_or_default(),
                    };
                    app.set_player_title(title.clone().into());
                    app.set_player_subtitle(subtitle.clone().into());
                    let player = PlayerState {
                        item_id: item_id.clone(),
                        title,
                        subtitle,
                        media_source_id: source.id.clone(),
                        play_session_id: info.play_session_id.clone(),
                        play_method: method.into(),
                        audio_index,
                        subtitle_index,
                        quality,
                        speed: 1.0,
                        duration_ms: source
                            .run_time_ticks
                            .or(item.run_time_ticks)
                            .map(|t| t / 10_000)
                            .unwrap_or(0),
                        position_ms: start_ticks / 10_000,
                        playing: true,
                        fullscreen: false,
                        controls_until: std::time::Instant::now()
                            + std::time::Duration::from_secs(4),
                        last_report: std::time::Instant::now(),
                        demo: false,
                        offline: false,
                    };
                    if let Ok(mut s) = state.lock() {
                        s.player = Some(player);
                    }
                    bridge::play(&url, &subtitle_url, &subtitle_mime, start_ticks / 10_000);
                    app.set_player_playing(true);
                    // Relatório de início fora da thread da tela.
                    let session2 = session.clone();
                    let (item2, source2, play_session2, method2) = (
                        item_id.clone(),
                        source.id.clone(),
                        info.play_session_id.clone(),
                        method.to_string(),
                    );
                    std::thread::spawn(move || {
                        let client = client_for(&session2);
                        let _ = client.report_started(
                            &item2,
                            &source2,
                            &play_session2,
                            start_ticks,
                            &method2,
                        );
                    });
                }
                Err(e) => {
                    app.set_player_buffering(false);
                    app.set_player_error(
                        format!("{}: {}", tr(lang, "error_playback"), error_text(lang, &e)).into(),
                    );
                }
            }
        });
    });
}

fn stop_playback(app: &AppWindow, state: &Shared) {
    let (session, player) = state
        .lock()
        .map(|mut s| (s.session.clone(), s.player.take()))
        .unwrap_or((None, None));
    bridge::set_fullscreen(false);
    bridge::stop();
    app.set_show_player(false);
    app.set_player_fullscreen(false);
    app.set_player_error("".into());
    app.set_player_cue("".into());
    if let (Some(session), Some(player)) = (session, player) {
        if player.offline {
            if let Ok(mut s) = state.lock() {
                if let Some(entry) = s.downloads.iter_mut().find(|d| d.item_id == player.item_id) {
                    entry.position_ms = player.position_ms;
                    entry.duration_ms = player.duration_ms;
                }
                save_downloads(&s.downloads);
            }
        } else if !player.demo {
            let position_ticks = player.position_ms * 10_000;
            std::thread::spawn(move || {
                let client = client_for(&session);
                let _ = client.report_stopped(
                    &player.item_id,
                    &player.media_source_id,
                    &player.play_session_id,
                    position_ticks,
                );
            });
        }
    }
}

/// Polling do motor: posição, buffer, legenda atual, erro, controles
/// que somem sozinhos e relatório de progresso periódico ao servidor.
fn player_tick(app: &AppWindow, state: &Shared) {
    let (session, mut player) = state
        .lock()
        .map(|s| (s.session.clone(), s.player.clone()))
        .unwrap_or((None, None));
    let Some(player_ref) = player.as_mut() else {
        return;
    };
    if player_ref.demo {
        // Demonstração para auditoria: tempo anda sozinho.
        if player_ref.playing {
            player_ref.position_ms += 500;
        }
    } else {
        let position = bridge::position_ms();
        if position > 0 {
            player_ref.position_ms = position;
        }
        let duration = bridge::duration_ms();
        if duration > 0 {
            player_ref.duration_ms = duration;
        }
        player_ref.playing = bridge::is_playing();
        let error = bridge::error();
        if !error.is_empty() {
            app.set_player_error(
                format!("{}: {}", tr(lang_of(state), "error_playback"), error).into(),
            );
        }
        app.set_player_cue(bridge::cue_text().into());
        let buffered = bridge::buffered_ms();
        if player_ref.duration_ms > 0 {
            app.set_player_buffered(
                (buffered as f32 / player_ref.duration_ms as f32).clamp(0.0, 1.0),
            );
        }
        app.set_player_buffering(
            !player_ref.playing && error.is_empty() && player_ref.position_ms == 0,
        );
    }
    if player_ref.duration_ms > 0 {
        app.set_player_progress(
            (player_ref.position_ms as f32 / player_ref.duration_ms as f32).clamp(0.0, 1.0),
        );
    }
    app.set_player_position(fmt_time(player_ref.position_ms).into());
    app.set_player_duration(fmt_time(player_ref.duration_ms).into());
    app.set_player_playing(player_ref.playing);
    if std::time::Instant::now() > player_ref.controls_until && player_ref.playing {
        app.set_player_controls(false);
    }
    let report_due = player_ref.last_report.elapsed() > std::time::Duration::from_secs(10);
    if report_due {
        player_ref.last_report = std::time::Instant::now();
    }
    let snapshot = player.clone();
    if let Ok(mut s) = state.lock() {
        if s.player.is_some() {
            s.player = snapshot.clone();
        }
    }
    if report_due {
        if let (Some(session), Some(player)) = (session, snapshot) {
            if !player.demo && !player.offline {
                std::thread::spawn(move || {
                    let client = client_for(&session);
                    let _ = client.report_playing(
                        &player.item_id,
                        &player.media_source_id,
                        &player.play_session_id,
                        player.position_ms * 10_000,
                        !player.playing,
                        &player.play_method,
                    );
                });
            }
        }
    }
}

// --------------------------------------------------------------- detalhes

fn details_meta(lang: Lang, item: &Item) -> (String, String) {
    let mut meta = Vec::new();
    if let Some(year) = item.production_year {
        meta.push(year.to_string());
    }
    if let Some(ticks) = item.run_time_ticks {
        if ticks > 0 {
            meta.push(fmt_duration_ticks(ticks));
        }
    }
    if !item.genres.is_empty() {
        meta.push(item.genres.join(", "));
    }
    let mut rating = Vec::new();
    if let Some(score) = item.community_rating {
        let text = format!("{score:.1}");
        let text = if lang == Lang::En {
            text
        } else {
            text.replace('.', ",")
        };
        rating.push(tr(lang, "rating").replace("{rating}", &text));
    }
    if let Some(source) = item.media_sources.first() {
        let summary = source.video_summary();
        if !summary.is_empty() {
            rating.push(summary);
        }
    }
    (meta.join(" · "), rating.join("  "))
}

fn track_labels(item: &Item, kind: &str) -> Vec<(i64, String)> {
    item.media_sources
        .first()
        .map(|source| {
            source
                .streams_of(kind)
                .iter()
                .map(|stream| (stream.index, stream.label()))
                .collect()
        })
        .unwrap_or_default()
}

fn apply_details(app: &AppWindow, state: &Shared) {
    let (lang, details) = state
        .lock()
        .map(|s| (s.lang, s.details.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(details) = details else { return };
    let item = &details.item;
    let (meta, rating) = details_meta(lang, item);
    app.set_details_title(item.name.clone().into());
    app.set_details_meta(meta.into());
    app.set_details_rating(rating.into());
    app.set_details_overview(item.overview.clone().unwrap_or_default().into());
    let (a, b) = palette(item.name.len());
    app.set_details_color_a(a);
    app.set_details_color_b(b);
    if let Some(data) = &item.user_data {
        app.set_details_favorite(data.is_favorite);
        app.set_details_watched(data.played);
    }
    let is_series = item.item_type.eq_ignore_ascii_case("Series");
    app.set_details_is_series(is_series);
    app.set_details_playable(!item.media_sources.is_empty() || is_series);
    let audio = track_labels(item, "Audio");
    let audio_label = details
        .audio_index
        .and_then(|index| audio.iter().find(|(i, _)| *i == index))
        .or_else(|| audio.first())
        .map(|(_, label)| label.clone())
        .unwrap_or_default();
    app.set_details_audio_label(audio_label.into());
    let subtitles = track_labels(item, "Subtitle");
    let subtitle_label = match details.subtitle_index {
        Some(index) => subtitles
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| tr(lang, "subtitle_none").into()),
        None => tr(lang, "subtitle_none").into(),
    };
    app.set_details_subtitle_label(subtitle_label.into());

    let seasons: Vec<OptionRow> = details
        .seasons
        .iter()
        .enumerate()
        .map(|(i, season)| OptionRow {
            label: if season.name.is_empty() {
                tr_count(lang, "season", (i + 1) as u64)
            } else {
                season.name.clone()
            }
            .into(),
            selected: i == details.season_selected,
        })
        .collect();
    app.set_seasons(ModelRc::new(VecModel::from(seasons)));

    let episodes: Vec<EpisodeRow> = details
        .episodes
        .iter()
        .enumerate()
        .map(|(i, episode)| {
            let (a, b) = palette(i + 2);
            let number = episode.index_number.unwrap_or((i + 1) as i64);
            EpisodeRow {
                id: episode.id.clone().into(),
                title: format!("{number}. {}", episode.name).into(),
                subtitle: episode
                    .run_time_ticks
                    .map(fmt_duration_ticks)
                    .unwrap_or_default()
                    .into(),
                overview: episode.overview.clone().unwrap_or_default().into(),
                color_a: a,
                color_b: b,
                image: Image::default(),
                has_image: false,
                progress: episode.progress().unwrap_or(0.0) as f32,
                has_progress: episode.progress().is_some(),
            }
        })
        .collect();
    app.set_episodes(ModelRc::new(VecModel::from(episodes)));

    let cast: Vec<Card> = item
        .people
        .iter()
        .take(20)
        .enumerate()
        .map(|(i, person)| {
            let (a, b) = palette(i + 1);
            Card {
                id: person.id.clone().into(),
                // Iniciais para o círculo sem foto.
                kind: person
                    .name
                    .split_whitespace()
                    .filter_map(|part| part.chars().next())
                    .take(2)
                    .collect::<String>()
                    .into(),
                title: person.name.clone().into(),
                subtitle: person
                    .role
                    .clone()
                    .unwrap_or_else(|| person.person_type.clone())
                    .into(),
                color_a: a,
                color_b: b,
                progress: 0.0,
                has_progress: false,
                playable: false,
                image: Image::default(),
                has_image: false,
            }
        })
        .collect();
    app.set_cast(ModelRc::new(VecModel::from(cast)));
}

// Cache de detalhes no aparelho: reabrir o mesmo filme mostra tudo na
// hora e atualiza por trás, sem prender a tela na rede.
fn details_cache_path(server_url: &str, id: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    server_url.hash(&mut hasher);
    id.hash(&mut hasher);
    data_dir()
        .join("details")
        .join(format!("{:016x}.json", hasher.finish()))
}

fn load_details_cache(server_url: &str, id: &str) -> Option<Item> {
    let text = std::fs::read_to_string(details_cache_path(server_url, id)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_details_cache(server_url: &str, item: &Item) {
    let path = details_cache_path(server_url, &item.id);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(item) {
        let _ = std::fs::write(path, text);
    }
}

fn details_state_from(item: Item) -> DetailsState {
    let source = item.media_sources.first();
    let audio_index = source.and_then(|s| {
        s.default_audio_stream_index
            .or_else(|| s.streams_of("Audio").first().map(|stream| stream.index))
    });
    let subtitle_index = source.and_then(|s| s.default_subtitle_stream_index);
    DetailsState {
        item,
        audio_index,
        subtitle_index,
        seasons: Vec::new(),
        season_selected: 0,
        episodes: Vec::new(),
    }
}

fn details_current(state: &Shared, generation: usize) -> bool {
    state
        .lock()
        .map(|s| s.details_generation == generation)
        .unwrap_or(false)
}

// Detalhes abrindo na hora. Antes, uma thread só baixava item,
// temporadas, episódios, capa, fundo, todas as capas de episódio e até
// 20 fotos do elenco antes de mostrar qualquer coisa além do título, e
// era aí que a espera morava no relato dele. Agora o título vem do
// cartão, o cache entra na hora quando existe, o item aparece assim
// que chega e capa, fundo, temporadas, episódios e elenco carregam em
// paralelo, cada um entrando quando fica pronto.
fn open_details(weak: slint::Weak<AppWindow>, state: Shared, id: String, title: String) {
    let (lang, session, generation) = {
        let Ok(mut s) = state.lock() else { return };
        s.details_generation += 1;
        s.details_request = Some((id.clone(), title.clone()));
        (s.lang, s.session.clone(), s.details_generation)
    };
    let Some(session) = session else { return };
    let cached = load_details_cache(&session.server_url, &id);
    if let Some(app) = weak.upgrade() {
        app.set_show_details(true);
        app.set_details_error("".into());
        app.set_details_title(
            cached
                .as_ref()
                .map(|item| item.name.clone())
                .unwrap_or_else(|| title.clone())
                .into(),
        );
        app.set_episodes(ModelRc::new(VecModel::from(Vec::<EpisodeRow>::new())));
        app.set_seasons(ModelRc::new(VecModel::from(Vec::<OptionRow>::new())));
        app.set_cast(ModelRc::new(VecModel::from(Vec::<Card>::new())));
        app.set_details_has_poster(false);
        app.set_details_has_backdrop(false);
        if let Some(item) = cached.clone() {
            if let Ok(mut s) = state.lock() {
                s.details = Some(details_state_from(item));
            }
            apply_details(&app, &state);
            app.set_details_loading(true);
        } else {
            app.set_details_meta("".into());
            app.set_details_rating("".into());
            app.set_details_overview("".into());
            app.set_details_loading(true);
        }
    }
    // Capa e fundo do cache de imagens, em paralelo com o item.
    for (kind, width, poster) in [("Primary", 400, true), ("Backdrop", 960, false)] {
        let weak_img = weak.clone();
        let state_img = state.clone();
        let session_img = session.clone();
        let id_img = id.clone();
        let tag = cached
            .as_ref()
            .and_then(|item| item.image_tags.get(kind).cloned());
        std::thread::spawn(move || {
            let client = client_for(&session_img);
            let transport = HttpTransport::with_timeout(8);
            let url = client.image_url(&id_img, kind, width, tag.as_deref());
            if let Some(pixels) = transport.image_cached(&url) {
                let _ = slint::invoke_from_event_loop(move || {
                    if !details_current(&state_img, generation) {
                        return;
                    }
                    if let Some(app) = weak_img.upgrade() {
                        if poster {
                            app.set_details_poster(Image::from_rgba8(pixels));
                            app.set_details_has_poster(true);
                        } else {
                            app.set_details_backdrop(Image::from_rgba8(pixels));
                            app.set_details_has_backdrop(true);
                        }
                    }
                });
            }
        });
    }
    let weak_item = weak.clone();
    let state_item = state.clone();
    let session_item = session.clone();
    let id_item = id.clone();
    std::thread::spawn(move || {
        let client = client_for(&session_item);
        // Timeout curto: erro com tentar de novo, sem prender a tela.
        let mut client = client;
        client.set_transport(HttpTransport::with_timeout(8));
        match client.item(&id_item) {
            Ok(item) => {
                save_details_cache(&session_item.server_url, &item);
                let is_series = item.item_type.eq_ignore_ascii_case("Series");
                let people = item.people.clone();
                let weak_ui = weak_item.clone();
                let state_ui = state_item.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if !details_current(&state_ui, generation) {
                        return;
                    }
                    if let Ok(mut s) = state_ui.lock() {
                        let previous = s.details.take();
                        let mut next = details_state_from(item);
                        if let Some(previous) = previous {
                            next.seasons = previous.seasons;
                            next.episodes = previous.episodes;
                            next.season_selected = previous.season_selected;
                        }
                        s.details = Some(next);
                    }
                    if let Some(app) = weak_ui.upgrade() {
                        app.set_details_loading(false);
                        app.set_details_error("".into());
                        apply_details(&app, &state_ui);
                    }
                });
                // Fotos do elenco em paralelo, entrando quando prontas.
                let weak_cast = weak_item.clone();
                let state_cast = state_item.clone();
                let session_cast = session_item.clone();
                std::thread::spawn(move || {
                    let client = client_for(&session_cast);
                    let transport = HttpTransport::with_timeout(8);
                    let images: Vec<Option<Pixels>> = people
                        .iter()
                        .take(20)
                        .map(|person| {
                            person.primary_image_tag.as_ref().and_then(|tag| {
                                transport.image_cached(&client.image_url(
                                    &person.id,
                                    "Primary",
                                    160,
                                    Some(tag),
                                ))
                            })
                        })
                        .collect();
                    let _ = slint::invoke_from_event_loop(move || {
                        if !details_current(&state_cast, generation) {
                            return;
                        }
                        if let Some(app) = weak_cast.upgrade() {
                            let model = app.get_cast();
                            let cards: Vec<Card> = (0..model.row_count())
                                .filter_map(|i| model.row_data(i))
                                .enumerate()
                                .map(|(i, mut card)| {
                                    if let Some(Some(image)) = images.get(i) {
                                        card.image = Image::from_rgba8(image.clone());
                                        card.has_image = true;
                                    }
                                    card
                                })
                                .collect();
                            app.set_cast(ModelRc::new(VecModel::from(cards)));
                        }
                    });
                });
                if is_series {
                    let weak_series = weak_item.clone();
                    let state_series = state_item.clone();
                    let session_series = session_item.clone();
                    let id_series = id_item.clone();
                    std::thread::spawn(move || {
                        let mut client = client_for(&session_series);
                        client.set_transport(HttpTransport::with_timeout(8));
                        let seasons = client.seasons(&id_series).unwrap_or_default();
                        let first = seasons.first().map(|s| s.id.clone());
                        let episodes = client
                            .episodes(&id_series, first.as_deref())
                            .unwrap_or_default();
                        let transport = HttpTransport::with_timeout(8);
                        let images: Vec<Option<Pixels>> = episodes
                            .iter()
                            .map(|episode| {
                                transport.image_cached(&client.image_url(
                                    &episode.id,
                                    "Primary",
                                    480,
                                    episode.image_tags.get("Primary").map(|s| s.as_str()),
                                ))
                            })
                            .collect();
                        let _ = slint::invoke_from_event_loop(move || {
                            if !details_current(&state_series, generation) {
                                return;
                            }
                            if let Ok(mut s) = state_series.lock() {
                                if let Some(details) = &mut s.details {
                                    details.seasons = seasons;
                                    details.episodes = episodes;
                                    details.season_selected = 0;
                                }
                            }
                            if let Some(app) = weak_series.upgrade() {
                                apply_details(&app, &state_series);
                                let model = app.get_episodes();
                                let rows: Vec<EpisodeRow> = (0..model.row_count())
                                    .filter_map(|i| model.row_data(i))
                                    .enumerate()
                                    .map(|(i, mut row)| {
                                        if let Some(Some(image)) = images.get(i) {
                                            row.image = Image::from_rgba8(image.clone());
                                            row.has_image = true;
                                        }
                                        row
                                    })
                                    .collect();
                                app.set_episodes(ModelRc::new(VecModel::from(rows)));
                            }
                        });
                    });
                }
            }
            Err(_) => {
                let _ = slint::invoke_from_event_loop(move || {
                    if !details_current(&state_item, generation) {
                        return;
                    }
                    if let Some(app) = weak_item.upgrade() {
                        app.set_details_loading(false);
                        // Com cache na tela, falha de atualização não
                        // apaga o que já está visível.
                        let has_content = state_item
                            .lock()
                            .map(|s| s.details.is_some())
                            .unwrap_or(false);
                        if !has_content {
                            app.set_details_error(tr(lang, "error_details").into());
                        }
                    }
                });
            }
        }
    });
}

fn load_episodes(weak: slint::Weak<AppWindow>, state: Shared, season_index: usize) {
    let (session, series_id, season_id) = state
        .lock()
        .map(|s| {
            let details = s.details.as_ref();
            (
                s.session.clone(),
                details.map(|d| d.item.id.clone()).unwrap_or_default(),
                details
                    .and_then(|d| d.seasons.get(season_index))
                    .map(|season| season.id.clone()),
            )
        })
        .unwrap_or((None, String::new(), None));
    let Some(session) = session else { return };
    std::thread::spawn(move || {
        let client = client_for(&session);
        let episodes = client
            .episodes(&series_id, season_id.as_deref())
            .unwrap_or_default();
        let _ = slint::invoke_from_event_loop(move || {
            if let Ok(mut s) = state.lock() {
                if let Some(details) = &mut s.details {
                    details.season_selected = season_index;
                    details.episodes = episodes;
                }
            }
            if let Some(app) = weak.upgrade() {
                apply_details(&app, &state);
            }
        });
    });
}

// ---------------------------------------------------------------- painéis
// Folha inferior com X: 1 áudio, 2 legenda, 3 qualidade, 4 velocidade.

fn open_sheet(app: &AppWindow, state: &Shared, kind: i32) {
    let lang = lang_of(state);
    let in_player = app.get_show_player();
    let mut options: Vec<OptionRow> = Vec::new();
    let title = match kind {
        1 => tr(lang, "audio"),
        2 => tr(lang, "subtitles"),
        3 | 10 => tr(lang, "quality"),
        11 => tr(lang, "default_audio"),
        12 => tr(lang, "default_subtitles"),
        _ => tr(lang, "speed"),
    };
    if in_player && (kind == 1 || kind == 2) {
        // Faixas reais do motor, pelo tracksJson da cola.
        let tracks: serde_json::Value =
            serde_json::from_str(&bridge::tracks_json()).unwrap_or_default();
        let key = if kind == 1 { "audio" } else { "subtitle" };
        if kind == 2 {
            let any_selected = tracks[key]
                .as_array()
                .map(|list| {
                    list.iter()
                        .any(|t| t["selected"].as_bool().unwrap_or(false))
                })
                .unwrap_or(false);
            options.push(OptionRow {
                label: tr(lang, "subtitle_none").into(),
                selected: !any_selected,
            });
        }
        if let Some(list) = tracks[key].as_array() {
            for track in list {
                options.push(OptionRow {
                    label: track["label"].as_str().unwrap_or("").into(),
                    selected: track["selected"].as_bool().unwrap_or(false),
                });
            }
        }
    } else if kind == 1 || kind == 2 {
        let details = state.lock().ok().and_then(|s| s.details.clone());
        if let Some(details) = details {
            if kind == 1 {
                for (index, label) in track_labels(&details.item, "Audio") {
                    options.push(OptionRow {
                        label: label.into(),
                        selected: details.audio_index == Some(index),
                    });
                }
            } else {
                options.push(OptionRow {
                    label: tr(lang, "subtitle_none").into(),
                    selected: details.subtitle_index.is_none(),
                });
                for (index, label) in track_labels(&details.item, "Subtitle") {
                    options.push(OptionRow {
                        label: label.into(),
                        selected: details.subtitle_index == Some(index),
                    });
                }
            }
        }
    } else if kind == 11 || kind == 12 {
        let current = state
            .lock()
            .map(|s| {
                if kind == 11 {
                    s.prefs.audio_lang.clone()
                } else {
                    s.prefs.subtitle_lang.clone()
                }
            })
            .unwrap_or_default();
        for (code, _) in LANG_OPTIONS {
            if kind == 11 && code == "off" {
                continue;
            }
            options.push(OptionRow {
                label: lang_option_label(lang, code).into(),
                selected: code == current,
            });
        }
    } else if kind == 3 || kind == 10 {
        let selected = if kind == 10 {
            state.lock().map(|s| s.prefs.quality).unwrap_or(0)
        } else {
            state
                .lock()
                .ok()
                .and_then(|s| s.player.as_ref().map(|p| p.quality))
                .unwrap_or(0)
        };
        for i in QUALITY_ORDER {
            options.push(OptionRow {
                label: quality_label(lang, i).into(),
                selected: i == selected,
            });
        }
    } else {
        let selected = state
            .lock()
            .ok()
            .and_then(|s| s.player.as_ref().map(|p| p.speed))
            .unwrap_or(1.0);
        for speed in SPEEDS {
            options.push(OptionRow {
                label: speed_label(lang, speed).into(),
                selected: (speed - selected).abs() < 0.01,
            });
        }
    }
    if let Ok(mut s) = state.lock() {
        s.sheet_kind = kind;
    }
    app.set_sheet_title(title.into());
    app.set_sheet_options(ModelRc::new(VecModel::from(options)));
    app.set_sheet_kind(kind);
}

fn close_sheet(app: &AppWindow, state: &Shared) {
    if let Ok(mut s) = state.lock() {
        s.sheet_kind = 0;
    }
    app.set_sheet_kind(0);
}

fn sheet_select(weak: slint::Weak<AppWindow>, state: Shared, index: usize) {
    let Some(app) = weak.upgrade() else { return };
    let kind = state.lock().map(|s| s.sheet_kind).unwrap_or(0);
    let in_player = app.get_show_player();
    close_sheet(&app, &state);
    if kind == 10 || kind == 11 || kind == 12 {
        if let Ok(mut s) = state.lock() {
            match kind {
                10 => s.prefs.quality = QUALITY_ORDER[index.min(QUALITY_ORDER.len() - 1)],
                11 => {
                    let options: Vec<&str> = LANG_OPTIONS
                        .iter()
                        .map(|(code, _)| *code)
                        .filter(|code| *code != "off")
                        .collect();
                    if let Some(code) = options.get(index) {
                        s.prefs.audio_lang = code.to_string();
                    }
                }
                _ => {
                    if let Some((code, _)) = LANG_OPTIONS.get(index) {
                        s.prefs.subtitle_lang = code.to_string();
                    }
                }
            }
            save_prefs(&s.prefs);
        }
        apply_settings(&app, &state);
        return;
    }
    match kind {
        1 if in_player => bridge::select_audio(index as i32),
        2 if in_player => {
            if index == 0 {
                bridge::select_subtitle(-1);
            } else {
                bridge::select_subtitle((index - 1) as i32);
            }
        }
        1 | 2 => {
            if let Ok(mut s) = state.lock() {
                if let Some(details) = &mut s.details {
                    if kind == 1 {
                        let tracks = track_labels(&details.item, "Audio");
                        details.audio_index = tracks.get(index).map(|(i, _)| *i);
                    } else if index == 0 {
                        details.subtitle_index = None;
                    } else {
                        let tracks = track_labels(&details.item, "Subtitle");
                        details.subtitle_index = tracks.get(index - 1).map(|(i, _)| *i);
                    }
                }
            }
            apply_details(&app, &state);
        }
        3 => {
            let index = QUALITY_ORDER[index.min(QUALITY_ORDER.len() - 1)];
            // Qualidade: negocia de novo com limite e retoma na posição.
            let (session, player) = state
                .lock()
                .map(|s| (s.session.clone(), s.player.clone()))
                .unwrap_or((None, None));
            if let (Some(session), Some(player)) = (session, player) {
                if let Ok(mut s) = state.lock() {
                    if let Some(p) = &mut s.player {
                        p.quality = index;
                    }
                }
                let position_ms = bridge::position_ms().max(player.position_ms);
                app.set_player_buffering(true);
                let weak2 = weak.clone();
                let state2 = state.clone();
                std::thread::spawn(move || {
                    let client = client_for(&session);
                    let bitrate = QUALITIES.get(index).and_then(|q| q.0);
                    let result = client.playback_info(
                        &player.item_id,
                        bitrate,
                        player.audio_index,
                        player.subtitle_index,
                        position_ms * 10_000,
                    );
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak2.upgrade() {
                            app.set_player_buffering(false);
                            if let Ok(info) = result {
                                if let Some(source) = info.media_sources.first() {
                                    if let Some(url) = client.stream_url(&player.item_id, source) {
                                        bridge::play(&url, "", "", position_ms);
                                        if let Ok(mut s) = state2.lock() {
                                            if let Some(p) = &mut s.player {
                                                p.media_source_id = source.id.clone();
                                                p.play_session_id = info.play_session_id.clone();
                                                p.play_method = if source.supports_direct_play {
                                                    "DirectPlay".into()
                                                } else if source.supports_direct_stream {
                                                    "DirectStream".into()
                                                } else {
                                                    "Transcode".into()
                                                };
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    });
                });
            }
        }
        4 => {
            if let Some(speed) = SPEEDS.get(index) {
                bridge::set_speed(*speed);
                if let Ok(mut s) = state.lock() {
                    if let Some(p) = &mut s.player {
                        p.speed = *speed;
                    }
                }
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------ ajustes e temas

const LANG_OPTIONS: [(&str, &str); 6] = [
    ("", "lang_default"),
    ("por", "Português"),
    ("eng", "English"),
    ("spa", "Español"),
    ("jpn", "日本語"),
    ("off", "subtitle_none"),
];

fn lang_option_label(lang: Lang, code: &str) -> String {
    for (value, label) in LANG_OPTIONS {
        if value == code {
            return if label.contains('_') {
                tr(lang, label).into()
            } else {
                label.into()
            };
        }
    }
    code.to_string()
}

fn apply_settings(app: &AppWindow, state: &Shared) {
    let (lang, prefs, session) = state
        .lock()
        .map(|s| (s.lang, s.prefs.clone(), s.session.clone()))
        .unwrap_or((Lang::Pt, Prefs::default(), None));
    app.set_theme(prefs.theme);
    app.global::<Palette>().set_theme(prefs.theme);
    app.set_quality_label(quality_label(lang, prefs.quality.min(QUALITIES.len() - 1)).into());
    app.set_audio_lang_label(lang_option_label(lang, &prefs.audio_lang).into());
    app.set_subtitle_lang_label(lang_option_label(lang, &prefs.subtitle_lang).into());
    let mut profiles = prefs.profiles.clone();
    if let Some(current) = &session {
        if !profiles
            .iter()
            .any(|p| p.user_id == current.user_id && p.server_id == current.server_id)
        {
            profiles.insert(0, current.clone());
        }
    }
    let rows: Vec<ProfileRow> = profiles
        .iter()
        .map(|profile| ProfileRow {
            name: profile.user_name.clone().into(),
            server: friendly_server_name(
                &profile.server_name,
                &profile.server_id,
                &profile.server_url,
            )
            .into(),
            current: session
                .as_ref()
                .map(|s| s.user_id == profile.user_id && s.server_id == profile.server_id)
                .unwrap_or(false),
        })
        .collect();
    app.set_profiles(ModelRc::new(VecModel::from(rows)));
    apply_downloads(app, state);
}

// ------------------------------------------------------------ downloads

fn downloads_path() -> PathBuf {
    data_dir().join("downloads.json")
}

fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

fn load_downloads() -> Vec<DownloadEntry> {
    std::fs::read_to_string(downloads_path())
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<DownloadEntry>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|mut entry| {
            // Download que estava no meio quando o app fechou volta
            // pausado, pronto para retomar do byte gravado.
            if entry.status == DownloadStatus::Downloading || entry.status == DownloadStatus::Queued
            {
                entry.status = DownloadStatus::Paused;
            }
            let path = downloads_dir().join(&entry.file_name);
            if let Ok(meta) = std::fs::metadata(&path) {
                entry.done_bytes = meta.len();
            }
            entry
        })
        .collect()
}

fn save_downloads(entries: &[DownloadEntry]) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(text) = serde_json::to_string(entries) {
        let _ = std::fs::write(downloads_path(), text);
    }
}

fn apply_downloads(app: &AppWindow, state: &Shared) {
    let (lang, entries) = state
        .lock()
        .map(|s| (s.lang, s.downloads.clone()))
        .unwrap_or((Lang::Pt, Vec::new()));
    let rows: Vec<DownloadRow> = entries
        .iter()
        .map(|entry| {
            let status = match entry.status {
                DownloadStatus::Done => format!(
                    "{} · {}",
                    tr(lang, "downloaded"),
                    fmt_bytes(entry.done_bytes)
                ),
                DownloadStatus::Downloading => format!(
                    "{} · {} de {} · {}%",
                    tr(lang, "downloading"),
                    fmt_bytes(entry.done_bytes),
                    fmt_bytes(entry.total_bytes),
                    (entry.progress() * 100.0) as i32
                ),
                DownloadStatus::Paused => format!(
                    "{} · {} de {}",
                    tr(lang, "paused"),
                    fmt_bytes(entry.done_bytes),
                    fmt_bytes(entry.total_bytes)
                ),
                DownloadStatus::Failed => tr(lang, "download_failed").into(),
                DownloadStatus::Queued => tr(lang, "loading").into(),
            };
            DownloadRow {
                id: entry.item_id.clone().into(),
                title: entry.title.clone().into(),
                subtitle: entry.subtitle.clone().into(),
                status: status.into(),
                progress: entry.progress(),
                done: entry.is_done(),
                active: entry.status == DownloadStatus::Downloading,
            }
        })
        .collect();
    app.set_downloads(ModelRc::new(VecModel::from(rows)));
    // Rótulo do botão nos detalhes acompanha o estado do título aberto.
    if let Ok(s) = state.lock() {
        if let Some(details) = &s.details {
            let label = match s.downloads.iter().find(|d| d.item_id == details.item.id) {
                Some(entry) if entry.is_done() => tr(lang, "downloaded"),
                Some(entry) if entry.status == DownloadStatus::Downloading => {
                    tr(lang, "downloading")
                }
                _ => tr(lang, "download"),
            };
            app.set_details_download_label(label.into());
        }
    }
}

fn update_download(state: &Shared, entry: &DownloadEntry) {
    if let Ok(mut s) = state.lock() {
        if let Some(existing) = s.downloads.iter_mut().find(|d| d.item_id == entry.item_id) {
            *existing = entry.clone();
        } else {
            s.downloads.insert(0, entry.clone());
        }
        save_downloads(&s.downloads);
    }
}

/// Baixa o arquivo direto do servidor com retomada por Range. Pausar
/// levanta a bandeira e a thread para no próximo bloco, guardando o
/// que já gravou. Legenda externa escolhida baixa junto em VTT.
fn start_download(weak: slint::Weak<AppWindow>, state: Shared, item_id: String) {
    let (lang, session) = state
        .lock()
        .map(|s| (s.lang, s.session.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(session) = session else { return };
    let pause = Arc::new(AtomicBool::new(false));
    if let Ok(mut s) = state.lock() {
        s.download_pause.insert(item_id.clone(), pause.clone());
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let item = client.item(&item_id).unwrap_or_default();
        let title = if item.name.is_empty() {
            item_id.clone()
        } else {
            item.name.clone()
        };
        let subtitle = match (
            &item.series_name,
            item.parent_index_number,
            item.index_number,
        ) {
            (Some(series), Some(season), Some(episode)) => {
                format!("{series} · T{season}:E{episode}")
            }
            _ => item
                .production_year
                .map(|year| year.to_string())
                .unwrap_or_default(),
        };
        let mut entry = state
            .lock()
            .ok()
            .and_then(|s| s.downloads.iter().find(|d| d.item_id == item_id).cloned())
            .unwrap_or_else(|| DownloadEntry {
                item_id: item_id.clone(),
                title: title.clone(),
                subtitle: subtitle.clone(),
                file_name: format!("{item_id}.bin"),
                ..Default::default()
            });
        entry.title = title;
        entry.subtitle = subtitle;
        entry.status = DownloadStatus::Downloading;
        update_download(&state, &entry);
        let weak_ui = weak.clone();
        let state_ui = state.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak_ui.upgrade() {
                apply_downloads(&app, &state_ui);
            }
        });

        let fail = |entry: &mut DownloadEntry, state: &Shared, weak: &slint::Weak<AppWindow>| {
            entry.status = DownloadStatus::Failed;
            update_download(state, entry);
            let weak_ui = weak.clone();
            let state_ui = state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak_ui.upgrade() {
                    apply_downloads(&app, &state_ui);
                }
            });
        };

        let info = match client.playback_info(&item_id, None, None, None, 0) {
            Ok(info) => info,
            Err(_) => {
                fail(&mut entry, &state, &weak);
                return;
            }
        };
        let Some(source) = info.media_sources.first() else {
            fail(&mut entry, &state, &weak);
            return;
        };
        if !(source.supports_direct_play || source.supports_direct_stream) {
            // Transcode HLS não vira arquivo offline honesto.
            fail(&mut entry, &state, &weak);
            return;
        }
        let Some(url) = client.stream_url(&item_id, source) else {
            fail(&mut entry, &state, &weak);
            return;
        };
        entry.duration_ms = source
            .run_time_ticks
            .or(item.run_time_ticks)
            .map(|t| t / 10_000)
            .unwrap_or(0);

        let _ = std::fs::create_dir_all(downloads_dir());
        let path = downloads_dir().join(&entry.file_name);
        entry.done_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        entry.status = DownloadStatus::Downloading;
        update_download(&state, &entry);
        // Legenda externa padrão baixa junto, antes de delegar.
        let subtitle_index = source.default_subtitle_stream_index;
        if let Some(index) = subtitle_index {
            if source
                .media_streams
                .iter()
                .any(|s| s.index == index && s.is_external)
            {
                let transport = HttpTransport::with_timeout(15);
                if let Some(bytes) = transport.bytes(&client.subtitle_url(&item_id, source, index))
                {
                    let name = format!("{item_id}.vtt");
                    if std::fs::write(downloads_dir().join(&name), bytes).is_ok() {
                        entry.subtitle_file = name;
                        update_download(&state, &entry);
                    }
                }
            }
        }
        // Quem baixa é o serviço em primeiro plano, com notificação
        // própria, progresso e pausar e cancelar. Continua com o app
        // fechado ou em outra tela, que era o defeito relatado dele:
        // antes uma thread do app morria junto com o processo.
        bridge::start_download(&url, &path.to_string_lossy(), &entry.title, &item_id);
        let _ = lang;
        let weak_ui = weak.clone();
        let state_ui = state.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak_ui.upgrade() {
                apply_downloads(&app, &state_ui);
            }
        });
    });
}

// Lê o progresso que o serviço grava ao lado do arquivo e sincroniza a
// tela. Sem polling rápido: roda no mesmo ritmo de meio segundo do
// player e só grava quando algo mudou.
fn sync_downloads(app: &AppWindow, state: &Shared) {
    let mut changed = false;
    if let Ok(mut s) = state.lock() {
        let mut remove = Vec::new();
        for entry in s.downloads.iter_mut() {
            if entry.status == DownloadStatus::Done {
                continue;
            }
            let status_path = downloads_dir().join(format!("{}.status", entry.file_name));
            let Ok(text) = std::fs::read_to_string(&status_path) else {
                continue;
            };
            let mut lines = text.lines();
            let status = lines.next().unwrap_or("");
            let done: u64 = lines.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let total: u64 = lines.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            let new_status = match status {
                "downloading" => DownloadStatus::Downloading,
                "paused" => DownloadStatus::Paused,
                "done" => DownloadStatus::Done,
                "failed" => DownloadStatus::Failed,
                "cancelled" => {
                    remove.push(entry.item_id.clone());
                    continue;
                }
                _ => continue,
            };
            if entry.status != new_status || entry.done_bytes != done || entry.total_bytes != total
            {
                entry.status = new_status;
                entry.done_bytes = done;
                if total > 0 {
                    entry.total_bytes = total;
                }
                if new_status == DownloadStatus::Done {
                    entry.total_bytes = entry.done_bytes;
                }
                changed = true;
            }
        }
        if !remove.is_empty() {
            s.downloads.retain(|d| !remove.contains(&d.item_id));
            changed = true;
        }
        if changed {
            save_downloads(&s.downloads);
        }
    }
    if changed {
        apply_downloads(app, state);
    }
}

fn play_download(weak: slint::Weak<AppWindow>, state: Shared, item_id: String) {
    let entry = state
        .lock()
        .ok()
        .and_then(|s| s.downloads.iter().find(|d| d.item_id == item_id).cloned());
    let Some(entry) = entry else { return };
    let path = downloads_dir().join(&entry.file_name);
    if !path.exists() {
        return;
    }
    let subtitle_url = if entry.subtitle_file.is_empty() {
        String::new()
    } else {
        format!(
            "file://{}",
            downloads_dir().join(&entry.subtitle_file).display()
        )
    };
    if let Some(app) = weak.upgrade() {
        app.set_show_player(true);
        app.set_player_title(entry.title.clone().into());
        app.set_player_subtitle(entry.subtitle.clone().into());
        app.set_player_error("".into());
        app.set_player_controls(true);
        app.set_player_buffering(false);
        app.set_player_playing(true);
    }
    if let Ok(mut s) = state.lock() {
        s.player = Some(PlayerState {
            item_id: entry.item_id.clone(),
            title: entry.title.clone(),
            subtitle: entry.subtitle.clone(),
            media_source_id: String::new(),
            play_session_id: String::new(),
            play_method: "Offline".into(),
            audio_index: None,
            subtitle_index: None,
            quality: 0,
            speed: 1.0,
            duration_ms: entry.duration_ms,
            position_ms: entry.position_ms,
            playing: true,
            fullscreen: false,
            controls_until: std::time::Instant::now() + std::time::Duration::from_secs(4),
            last_report: std::time::Instant::now(),
            demo: false,
            offline: true,
        });
    }
    bridge::play(
        &format!("file://{}", path.display()),
        &subtitle_url,
        if subtitle_url.is_empty() {
            ""
        } else {
            "text/vtt"
        },
        entry.position_ms,
    );
}

// ------------------------------------------------------------- atualização

fn version_newer(candidate: &str, current: &str) -> bool {
    let parse = |text: &str| -> Vec<u64> {
        text.trim_start_matches('v')
            .split(['.', '-'])
            .filter_map(|part| part.parse().ok())
            .collect()
    };
    let (a, b) = (parse(candidate), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

/// Extrai o primeiro .apk de um zip em memória, método guardado ou
/// deflate, sem depender de ferramenta externa.
fn extract_apk_from_zip(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut offset = 0usize;
    while offset + 30 <= bytes.len() {
        if &bytes[offset..offset + 4] != b"PK\x03\x04" {
            break;
        }
        let method = u16::from_le_bytes([bytes[offset + 8], bytes[offset + 9]]);
        let compressed_size =
            u32::from_le_bytes(bytes[offset + 18..offset + 22].try_into().ok()?) as usize;
        let name_len = u16::from_le_bytes([bytes[offset + 26], bytes[offset + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
        let name_start = offset + 30;
        let data_start = name_start + name_len + extra_len;
        let name = String::from_utf8_lossy(&bytes[name_start..name_start + name_len]).to_string();
        if compressed_size == 0 {
            // Tamanhos no descritor depois dos dados: procura a
            // próxima assinatura local ou central.
            let mut next = data_start;
            while next + 4 <= bytes.len()
                && &bytes[next..next + 4] != b"PK\x03\x04"
                && &bytes[next..next + 4] != b"PK\x01\x02"
            {
                next += 1;
            }
            if name.ends_with(".apk") {
                return inflate_entry(method, &bytes[data_start..next]);
            }
            offset = next;
            continue;
        }
        let data_end = data_start + compressed_size;
        if data_end > bytes.len() {
            return None;
        }
        if name.ends_with(".apk") {
            return inflate_entry(method, &bytes[data_start..data_end]);
        }
        offset = data_end;
    }
    None
}

fn inflate_entry(method: u16, data: &[u8]) -> Option<Vec<u8>> {
    match method {
        0 => Some(data.to_vec()),
        8 => {
            let mut decoder = flate2::read::DeflateDecoder::new(data);
            let mut out = Vec::new();
            decoder.read_to_end(&mut out).ok()?;
            Some(out)
        }
        _ => None,
    }
}

/// Verifica a release mais nova no GitHub e, havendo versão nova,
/// baixa de verdade com progresso. Erro com motivo e tentar de novo
/// é o mesmo botão. Instalar abre o instalador do sistema.
fn check_updates(weak: slint::Weak<AppWindow>, state: Shared) {
    let lang = lang_of(&state);
    if let Some(app) = weak.upgrade() {
        app.set_update_status(tr(lang, "loading").into());
        app.set_update_progress(-1.0);
        app.set_update_ready(false);
    }
    std::thread::spawn(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(6)))
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .http_status_as_error(false)
            .build()
            .into();
        let release = agent
            .get("https://api.github.com/repos/harleybong/rustfin/releases/latest")
            .header("User-Agent", "RustFin")
            .header("Accept", "application/vnd.github+json")
            .call()
            .ok()
            .filter(|resp| resp.status().as_u16() == 200)
            .and_then(|mut resp| resp.body_mut().read_to_string().ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        let Some(release) = release else {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_update_status(tr(lang, "update_failed").into());
                }
            });
            return;
        };
        let tag = release["tag_name"].as_str().unwrap_or("").to_string();
        if !version_newer(&tag, VERSION) {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_update_status(tr(lang, "up_to_date").into());
                }
            });
            return;
        }
        let asset = release["assets"].as_array().and_then(|assets| {
            assets.iter().find(|asset| {
                let name = asset["name"].as_str().unwrap_or("");
                name.ends_with(".apk") || name.ends_with(".zip")
            })
        });
        let Some(asset) = asset else {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_update_status(tr(lang, "update_failed").into());
                }
            });
            return;
        };
        let url = asset["browser_download_url"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let total = asset["size"].as_u64().unwrap_or(0);
        let weak_ui = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak_ui.upgrade() {
                app.set_update_status(format!("{} {tag}", tr(lang, "downloading_update")).into());
                app.set_update_progress(0.0);
            }
        });
        let download_agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(6)))
            .http_status_as_error(false)
            .build()
            .into();
        let mut resp = match download_agent
            .get(&url)
            .header("User-Agent", "RustFin")
            .call()
        {
            Ok(resp) if resp.status().as_u16() < 300 => resp,
            _ => {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_update_progress(-1.0);
                        app.set_update_status(tr(lang, "update_failed").into());
                    }
                });
                return;
            }
        };
        let mut bytes = Vec::new();
        let mut reader = resp.body_mut().as_reader();
        let mut buffer = [0u8; 64 * 1024];
        let mut last_ui = std::time::Instant::now();
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    bytes.extend_from_slice(&buffer[..read]);
                    if total > 0 && last_ui.elapsed() > std::time::Duration::from_millis(400) {
                        last_ui = std::time::Instant::now();
                        let progress = bytes.len() as f32 / total as f32;
                        let weak_ui = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(app) = weak_ui.upgrade() {
                                app.set_update_progress(progress.clamp(0.0, 1.0));
                            }
                        });
                    }
                }
                Err(_) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak.upgrade() {
                            app.set_update_progress(-1.0);
                            app.set_update_status(tr(lang, "update_failed").into());
                        }
                    });
                    return;
                }
            }
        }
        let apk = if url.ends_with(".zip") {
            extract_apk_from_zip(&bytes)
        } else {
            Some(bytes)
        };
        let Some(apk) = apk else {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_update_progress(-1.0);
                    app.set_update_status(tr(lang, "update_failed").into());
                }
            });
            return;
        };
        let dir = data_dir().join("updates");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("rustfin-update.apk");
        if std::fs::write(&path, &apk).is_err() {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    app.set_update_progress(-1.0);
                    app.set_update_status(tr(lang, "update_failed").into());
                }
            });
            return;
        }
        if let Ok(mut s) = state.lock() {
            s.update_apk = Some(path);
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                app.set_update_progress(1.0);
                app.set_update_ready(true);
                app.set_update_status(tr(lang, "update_available").into());
            }
        });
    });
}

// ------------------------------------------------------------- fictício
// Dados de demonstração para auditoria visual, sem dado pessoal.

fn fake_card(
    id: &str,
    kind: &str,
    title: &str,
    subtitle: String,
    seed: usize,
    progress: f32,
    playable: bool,
) -> CardData {
    CardData {
        id: id.into(),
        kind: kind.into(),
        title: title.into(),
        subtitle,
        progress,
        playable,
        image: None,
        seed,
    }
}

fn fake_home(
    lang: Lang,
) -> (
    Vec<CardData>,
    Vec<CardData>,
    Vec<CardData>,
    Vec<CardData>,
    Vec<CardData>,
) {
    let items = |n: u64| tr_count(lang, "items_count", n);
    let left = |m: u64| tr(lang, "minutes_left").replace("{minutes}", &m.to_string());
    (
        vec![
            fake_card(
                "lib-filmes",
                "library",
                tr(lang, "movies"),
                items(248),
                3,
                0.0,
                false,
            ),
            fake_card(
                "lib-series",
                "library",
                tr(lang, "shows"),
                items(86),
                1,
                0.0,
                false,
            ),
            fake_card(
                "lib-colecoes",
                "library",
                tr(lang, "collections"),
                items(12),
                2,
                0.0,
                false,
            ),
        ],
        vec![
            fake_card("filme-1", "movie", "Maré Alta", left(38), 0, 0.62, true),
            fake_card("filme-2", "movie", "Noite Sem Lua", left(78), 1, 0.24, true),
        ],
        vec![
            fake_card(
                "ep-1",
                "episode",
                "Terra Quente",
                "T2:E5 · Rio seco".into(),
                3,
                0.0,
                true,
            ),
            fake_card(
                "ep-2",
                "episode",
                "A Ponte",
                "T1:E9 · Travessia".into(),
                2,
                0.0,
                true,
            ),
        ],
        vec![
            fake_card(
                "filme-3",
                "movie",
                "Rio de Vidro",
                "2026".into(),
                0,
                0.0,
                false,
            ),
            fake_card(
                "filme-4",
                "movie",
                "Céu de Papel",
                "2026".into(),
                1,
                0.0,
                false,
            ),
            fake_card("filme-5", "movie", "A Ponte", "2026".into(), 2, 0.0, false),
        ],
        (0..60)
            .map(|i| {
                fake_card(
                    &format!("filme-g{i}"),
                    "movie",
                    &format!("Filme fictício {}", i + 1),
                    format!("{}", 1998 + (i % 29)),
                    i,
                    0.0,
                    false,
                )
            })
            .collect(),
    )
}

fn fake_item(series: bool) -> Item {
    let mut item = Item {
        id: "filme-1".into(),
        name: if series { "Terra Quente".into() } else { "Maré Alta".into() },
        item_type: if series { "Series".into() } else { "Movie".into() },
        production_year: Some(2024),
        run_time_ticks: Some(6_720_000_0000),
        overview: Some(
            "Uma pescadora volta à vila onde nasceu e encontra o mar mudado, a família dividida e uma carta que nunca foi entregue. Entre a maré que sobe e o que ficou por dizer, ela precisa decidir o que guardar e o que deixar a água levar."
                .into(),
        ),
        genres: vec!["Drama".into()],
        community_rating: Some(8.4),
        ..Default::default()
    };
    item.user_data = Some(rustfin_core::model::UserData {
        playback_position_ticks: 2_500_000_0000,
        played_percentage: Some(62.0),
        played: false,
        is_favorite: true,
        unplayed_item_count: None,
    });
    item.media_sources = vec![rustfin_core::MediaSource {
        id: "fonte-1".into(),
        container: Some("mkv".into()),
        supports_direct_play: true,
        default_audio_stream_index: Some(1),
        default_subtitle_stream_index: Some(2),
        media_streams: vec![
            rustfin_core::MediaStream {
                index: 0,
                stream_type: "Video".into(),
                codec: Some("hevc".into()),
                width: Some(1920),
                height: Some(1080),
                ..Default::default()
            },
            rustfin_core::MediaStream {
                index: 1,
                stream_type: "Audio".into(),
                codec: Some("eac3".into()),
                language: Some("por".into()),
                display_title: Some("Português · 5.1".into()),
                channels: Some(6),
                is_default: true,
                ..Default::default()
            },
            rustfin_core::MediaStream {
                index: 2,
                stream_type: "Subtitle".into(),
                codec: Some("subrip".into()),
                language: Some("por".into()),
                display_title: Some("Português".into()),
                is_external: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    }];
    item.people = ["Ana Ribeiro", "João Prado", "Marta Luz", "Rui Costa"]
        .iter()
        .enumerate()
        .map(|(i, name)| rustfin_core::Person {
            id: format!("pessoa-{i}"),
            name: name.to_string(),
            role: Some(if i == 3 {
                "Direção".into()
            } else {
                format!("Personagem {}", i + 1)
            }),
            person_type: "Actor".into(),
            primary_image_tag: None,
        })
        .collect();
    item
}

fn fake_details(series: bool) -> DetailsState {
    let seasons = if series {
        (1..=3)
            .map(|n| Item {
                id: format!("temporada-{n}"),
                name: format!("Temporada {n}"),
                item_type: "Season".into(),
                ..Default::default()
            })
            .collect()
    } else {
        Vec::new()
    };
    let episodes = if series {
        ["Rio seco", "A margem", "Poeira", "O poço", "Travessia"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut episode = Item {
                    id: format!("ep-{}", i + 1),
                    name: name.to_string(),
                    item_type: "Episode".into(),
                    index_number: Some((i + 1) as i64),
                    run_time_ticks: Some(3_000_000_0000),
                    overview: Some(
                        "A vila acorda com o rio mais baixo e uma decisão antiga volta à mesa."
                            .into(),
                    ),
                    ..Default::default()
                };
                if i == 0 {
                    episode.user_data = Some(rustfin_core::model::UserData {
                        playback_position_ticks: 1_200_000_0000,
                        played_percentage: Some(40.0),
                        played: false,
                        is_favorite: false,
                        unplayed_item_count: None,
                    });
                }
                episode
            })
            .collect()
    } else {
        Vec::new()
    };
    DetailsState {
        item: fake_item(series),
        audio_index: Some(1),
        subtitle_index: Some(2),
        seasons,
        season_selected: 0,
        episodes,
    }
}

fn apply_demo(app: &AppWindow, state: &Shared, lang: Lang) {
    let screen = std::env::var("RUSTFIN_SCREEN").unwrap_or_else(|_| "home".into());
    app.set_demo_safe_top(34.0);
    app.set_demo_safe_bottom(20.0);
    app.set_auto_connect(true);
    let (libraries, resume, next_up, latest, grid) = fake_home(lang);
    match screen.as_str() {
        "connect" => {
            app.set_connected(false);
            if let Ok(mut s) = state.lock() {
                s.servers = vec![
                    ServerEntry {
                        name: "Servidor da sala".into(),
                        url: "http://192.168.0.10:8097".into(),
                        on_network: true,
                    },
                    ServerEntry {
                        name: "Casa pelo Tailscale".into(),
                        url: "http://100.64.0.10:8097".into(),
                        on_network: false,
                    },
                ];
            }
            apply_servers(app, state);
            app.set_host_input("192.168.0.10".into());
            app.set_port_input("8097".into());
        }
        "home-loading" => {
            app.set_connected(true);
            app.set_home_loading(true);
            app.set_connecting_address("100.64.0.10:8097".into());
            app.set_t_connecting_to(
                tr(lang, "connecting_to")
                    .replace("{address}", "100.64.0.10:8097")
                    .into(),
            );
        }
        "home-error" => {
            app.set_connected(true);
            app.set_home_error(
                format!("{}: {}", tr(lang, "error_home"), tr(lang, "error_network")).into(),
            );
        }
        "home-empty" => {
            app.set_connected(true);
            app.set_home_empty(true);
        }
        "details" | "details-series" | "sheet" | "details-error" => {
            app.set_connected(true);
            app.set_libraries(model_cards(&libraries));
            app.set_resume(model_cards(&resume));
            if let Ok(mut s) = state.lock() {
                s.details = Some(fake_details(screen == "details-series"));
            }
            app.set_show_details(true);
            apply_details(app, state);
            if screen == "details-error" {
                app.set_details_error(tr(lang, "error_details").into());
            }
            if screen == "sheet" {
                open_sheet(app, state, 1);
            }
        }
        "player" | "player-connect" => {
            app.set_connected(screen != "player-connect");
            if let Ok(mut s) = state.lock() {
                s.player = Some(PlayerState {
                    item_id: "filme-1".into(),
                    title: "Maré Alta".into(),
                    subtitle: "2024".into(),
                    media_source_id: "fonte-1".into(),
                    play_session_id: "sessao-demo".into(),
                    play_method: "DirectPlay".into(),
                    audio_index: Some(1),
                    subtitle_index: Some(2),
                    quality: 0,
                    speed: 1.0,
                    duration_ms: 6_720_000,
                    position_ms: 4_440_000,
                    playing: false,
                    fullscreen: false,
                    controls_until: std::time::Instant::now()
                        + std::time::Duration::from_secs(3600),
                    last_report: std::time::Instant::now(),
                    demo: true,
                    offline: false,
                });
            }
            app.set_show_player(true);
            app.set_player_title("Maré Alta".into());
            app.set_player_subtitle(
                format!(
                    "2024 · {}",
                    tr(lang, "minutes_left").replace("{minutes}", "38")
                )
                .into(),
            );
            app.set_player_playing(false);
            app.set_player_progress(0.66);
            app.set_player_buffered(0.78);
            app.set_player_position("1:14:00".into());
            app.set_player_duration("1:52:00".into());
            app.set_player_cue("A maré não espera ninguém.".into());
            app.set_player_controls(true);
        }
        _ => {
            app.set_connected(true);
            app.set_libraries(model_cards(&libraries));
            app.set_resume(model_cards(&resume));
            app.set_next_up(model_cards(&next_up));
            app.set_latest(model_cards(&latest));
            app.set_grid_rows(ModelRc::new(VecModel::from(to_rows(&grid))));
            let search: Vec<CardData> = grid.iter().take(9).cloned().collect();
            app.set_search_rows(ModelRc::new(VecModel::from(to_rows(&search))));
            if let Ok(mut s) = state.lock() {
                s.downloads = vec![
                    DownloadEntry {
                        item_id: "filme-3".into(),
                        title: "Rio de Vidro".into(),
                        subtitle: "2026".into(),
                        file_name: "filme-3.bin".into(),
                        total_bytes: 1_400_000_000,
                        done_bytes: 1_400_000_000,
                        status: DownloadStatus::Done,
                        ..Default::default()
                    },
                    DownloadEntry {
                        item_id: "filme-4".into(),
                        title: "Céu de Papel".into(),
                        subtitle: "2026".into(),
                        file_name: "filme-4.bin".into(),
                        total_bytes: 900_000_000,
                        done_bytes: 410_000_000,
                        status: DownloadStatus::Downloading,
                        ..Default::default()
                    },
                    DownloadEntry {
                        item_id: "filme-5".into(),
                        title: "A Ponte".into(),
                        subtitle: "2026".into(),
                        file_name: "filme-5.bin".into(),
                        total_bytes: 800_000_000,
                        done_bytes: 200_000_000,
                        status: DownloadStatus::Paused,
                        ..Default::default()
                    },
                ];
                s.session = Some(Session {
                    server_url: "http://192.168.0.10:8097".into(),
                    server_name: "Servidor da sala".into(),
                    server_id: "demo".into(),
                    user_id: "u1".into(),
                    user_name: "Convidado".into(),
                    ..Default::default()
                });
                s.prefs.profiles = vec![
                    s.session.clone().unwrap(),
                    Session {
                        server_url: "http://192.168.0.10:8097".into(),
                        server_name: "Servidor da sala".into(),
                        server_id: "demo".into(),
                        user_id: "u2".into(),
                        user_name: "Visita".into(),
                        ..Default::default()
                    },
                ];
            }
            apply_settings(app, state);
            app.set_server_label("Servidor da sala".into());
            app.set_user_label(
                tr(lang, "connected_as")
                    .replace("{user}", "Convidado")
                    .into(),
            );
        }
    }
    if let Ok(tab) = std::env::var("RUSTFIN_TAB") {
        if let Ok(tab) = tab.parse::<i32>() {
            app.set_tab(tab);
        }
    }
}

// ------------------------------------------------------------------- app

pub fn build_app() -> Result<AppWindow, slint::PlatformError> {
    let demo = std::env::var("RUSTFIN_DEMO").is_ok();
    let stopped_at = if demo { None } else { previous_stage() };
    mark_stage("sessao");
    let saved = if demo {
        None
    } else {
        std::panic::catch_unwind(load_session).unwrap_or(None)
    };
    let prefs = if demo {
        Prefs::default()
    } else {
        std::panic::catch_unwind(load_prefs).unwrap_or_default()
    };
    let lang = std::env::var("RUSTFIN_LANG")
        .map(|code| Lang::from_system(&code))
        .unwrap_or_else(|_| {
            if !prefs.lang.is_empty() {
                Lang::from_system(&prefs.lang)
            } else {
                saved
                    .as_ref()
                    .map(|s| Lang::from_system(&s.lang))
                    .unwrap_or(Lang::Pt)
            }
        });

    mark_stage("janela");
    let app = AppWindow::new()?;
    apply_language(lang, &app);
    app.set_auto_connect(prefs.auto_connect);
    if let Some(stage) = &stopped_at {
        app.set_status_text(tr(lang, "error_startup").replace("{stage}", stage).into());
    } else if let Some(stage) = previous_home_stage() {
        app.set_status_text(tr(lang, "error_startup").replace("{stage}", &stage).into());
    }
    mark_stage("tela");
    let ok_timer = slint::Timer::default();
    ok_timer.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(900),
        || mark_stage("ok"),
    );
    std::mem::forget(ok_timer);

    let state: Shared = Arc::new(Mutex::new(State {
        lang,
        session: saved.clone(),
        prefs: prefs.clone(),
        servers: Vec::new(),
        details: None,
        player: None,
        sheet_kind: 0,
        search_generation: 0,
        discovery_generation: 0,
        home_generation: 0,
        details_generation: 0,
        details_request: None,
        downloads: if demo { Vec::new() } else { load_downloads() },
        download_pause: HashMap::new(),
        update_apk: None,
    }));
    seed_servers(&state);
    if demo {
        if let Ok(theme) = std::env::var("RUSTFIN_THEME") {
            if let Ok(mut s) = state.lock() {
                s.prefs.theme = theme.parse().unwrap_or(0);
            }
        }
    }
    apply_settings(&app, &state);

    if std::env::var("RUSTFIN_TABLET").is_ok() {
        app.set_tablet(true);
        app.window()
            .set_size(slint::LogicalSize::new(1024.0, 700.0));
    }

    if demo {
        apply_demo(&app, &state, lang);
    } else if let Some(session) = &saved {
        // Último servidor lembrado e campos preenchidos, sempre.
        remember_server_id(
            &state,
            &session.server_name,
            &session.server_url,
            &session.server_id,
        );
        if let Some((host, port)) = split_server_input(&session.server_url, 8097) {
            app.set_host_input(host.into());
            app.set_port_input(port.to_string().into());
        }
        if prefs.auto_connect {
            enter_home(&app, &state, session, true);
        } else {
            app.set_connected(false);
            apply_servers(&app, &state);
            start_discovery(app.as_weak(), state.clone());
        }
    } else {
        app.set_connected(false);
        if let Some(known) = prefs.known_servers.first() {
            if let Some((host, port)) = split_server_input(&known.url, 8097) {
                app.set_host_input(host.into());
                app.set_port_input(port.to_string().into());
            }
        }
        apply_servers(&app, &state);
        start_discovery(app.as_weak(), state.clone());
    }

    // Download que estava no meio quando o processo morreu retoma ao
    // abrir, resolvendo o endereço de novo com a sessão guardada.
    if !demo && saved.is_some() {
        let pending: Vec<String> = state
            .lock()
            .map(|s| {
                s.downloads
                    .iter()
                    .filter(|d| d.status == DownloadStatus::Downloading)
                    .map(|d| d.item_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for item_id in pending {
            start_download(app.as_weak(), state.clone(), item_id);
        }
    }

    let initial_tab = INITIAL_TAB.load(std::sync::atomic::Ordering::SeqCst);
    if (0..=4).contains(&initial_tab) {
        app.set_tab(initial_tab);
    }

    // Polling do player, meio segundo, sem travar a tela.
    let weak = app.as_weak();
    let st = state.clone();
    let player_timer = slint::Timer::default();
    player_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(500),
        move || {
            if let Some(app) = weak.upgrade() {
                if app.get_show_player() {
                    player_tick(&app, &st);
                }
                sync_downloads(&app, &st);
            }
        },
    );
    std::mem::forget(player_timer);

    // Navegação: voltar dentro do app, fecha só no fim da pilha.
    let nav = Rc::new(RefCell::new(NavStack::default()));
    let nav_tab = nav.clone();
    app.on_tab_changed(move |tab| {
        let screen = match tab {
            1 => Screen::Library {
                id: String::new(),
                title: String::new(),
            },
            2 => Screen::Search,
            3 => Screen::Downloads,
            4 => Screen::Settings,
            _ => Screen::Home,
        };
        nav_tab.borrow_mut().switch_tab(screen);
    });

    let weak = app.as_weak();
    let st = state.clone();
    let nav_back = nav.clone();
    app.on_back_requested(move || {
        let Some(app) = weak.upgrade() else { return };
        // Painel aberto fecha primeiro, depois player, depois detalhes.
        if app.get_sheet_kind() != 0 {
            close_sheet(&app, &st);
            return;
        }
        if app.get_show_player() {
            stop_playback(&app, &st);
            return;
        }
        if app.get_show_details() {
            app.set_show_details(false);
            let _ = nav_back.borrow_mut().back();
            return;
        }
        match nav_back.borrow_mut().back().cloned() {
            None => {
                let _ = app.window().hide();
            }
            Some(screen) => {
                app.set_tab(NavStack::tab_index(&screen));
                if let Screen::Library { id, .. } = &screen {
                    if !id.is_empty() {
                        load_library(app.as_weak(), st.clone(), id.clone());
                    }
                }
            }
        }
    });

    // Login com usuário e senha digitados no aparelho.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_login(move |host, port, user, password| {
        let lang = lang_of(&st);
        let Some(url) = compose_server_url(&host, &port) else {
            if let Some(app) = weak.upgrade() {
                app.set_status_text(tr(lang, "error_fill").into());
            }
            return;
        };
        if user.trim().is_empty() || password.is_empty() {
            if let Some(app) = weak.upgrade() {
                app.set_status_text(tr(lang, "error_fill").into());
            }
            return;
        }
        if let Some(app) = weak.upgrade() {
            app.set_busy(true);
            app.set_status_text("".into());
        }
        let weak2 = weak.clone();
        let st2 = st.clone();
        let user = user.trim().to_string();
        std::thread::spawn(move || {
            let result = do_login(&url, &user, &password, lang);
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak2.upgrade() {
                    app.set_busy(false);
                    match result {
                        Ok(session) => {
                            save_session(&session);
                            remember_server_id(
                                &st2,
                                &session.server_name,
                                &session.server_url,
                                &session.server_id,
                            );
                            if let Ok(mut s) = st2.lock() {
                                s.prefs.remember_profile(&session);
                                save_prefs(&s.prefs);
                            }
                            if let Ok(mut s) = st2.lock() {
                                s.session = Some(session.clone());
                            }
                            enter_home(&app, &st2, &session, false);
                        }
                        Err(e) => app.set_status_text(error_text(lang, &e).into()),
                    }
                }
            });
        });
    });

    // Conexão rápida: código na tela, autorização no servidor.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_quick_connect(move |host, port| {
        let lang = lang_of(&st);
        let Some(url) = compose_server_url(&host, &port) else {
            if let Some(app) = weak.upgrade() {
                app.set_status_text(tr(lang, "error_fill").into());
            }
            return;
        };
        if let Some(app) = weak.upgrade() {
            app.set_busy(true);
            app.set_status_text("".into());
            app.set_quick_code("".into());
        }
        let weak2 = weak.clone();
        let st2 = st.clone();
        std::thread::spawn(move || {
            let dev = device_id(None);
            let mut client = Client::new(HttpTransport::new(), &url, "Android", &dev);
            let info = client.public_info().unwrap_or_default();
            match client.quick_connect_start() {
                Err(e) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak2.upgrade() {
                            app.set_busy(false);
                            app.set_status_text(error_text(lang, &e).into());
                        }
                    });
                }
                Ok(qc) => {
                    let code = qc.code.clone();
                    let weak3 = weak2.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak3.upgrade() {
                            app.set_busy(false);
                            app.set_quick_code(code.into());
                        }
                    });
                    let mut done = None;
                    for _ in 0..60 {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        if let Ok(check) = client.quick_connect_check(&qc.secret) {
                            if check.authenticated {
                                done = client.quick_connect_authenticate(&qc.secret).ok();
                                break;
                            }
                        }
                    }
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak2.upgrade() {
                            app.set_quick_code("".into());
                            match done {
                                Some(auth) => {
                                    let session = Session {
                                        server_url: url.clone(),
                                        server_name: info.server_name.clone(),
                                        server_id: info.id.clone(),
                                        user_id: auth.user.id.clone(),
                                        user_name: auth.user.name.clone(),
                                        token: auth.access_token.clone(),
                                        device_id: dev.clone(),
                                        lang: lang.code().into(),
                                    };
                                    save_session(&session);
                                    remember_server_id(
                                        &st2,
                                        &session.server_name,
                                        &session.server_url,
                                        &session.server_id,
                                    );
                                    if let Ok(mut s) = st2.lock() {
                                        s.prefs.remember_profile(&session);
                                        save_prefs(&s.prefs);
                                    }
                                    if let Ok(mut s) = st2.lock() {
                                        s.session = Some(session.clone());
                                    }
                                    enter_home(&app, &st2, &session, false);
                                }
                                None => app.set_status_text(tr(lang, "error_network").into()),
                            }
                        }
                    });
                }
            }
        });
    });

    // Servidor da lista: preenche hospedeiro e porta e conecta quando
    // já há sessão daquele servidor.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_server_clicked(move |index| {
        let Some(app) = weak.upgrade() else { return };
        let entry = st
            .lock()
            .ok()
            .and_then(|s| s.servers.get(index as usize).cloned());
        let Some(entry) = entry else { return };
        if let Some((host, port)) = split_server_input(&entry.url, 8097) {
            app.set_host_input(host.into());
            app.set_port_input(port.to_string().into());
        }
        let session = st.lock().ok().and_then(|s| s.session.clone());
        if let Some(session) = session {
            if session.server_url.trim_end_matches('/') == entry.url.trim_end_matches('/') {
                enter_home(&app, &st, &session, false);
            }
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_refresh_servers(move || {
        start_discovery(weak.clone(), st.clone());
    });

    let st = state.clone();
    app.on_auto_connect_toggled(move |on| {
        if let Ok(mut s) = st.lock() {
            s.prefs.auto_connect = on;
            save_prefs(&s.prefs);
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_retry_home(move || {
        refresh_home(weak.clone(), st.clone(), false);
    });

    // Cancelar o carregamento: invalida a geração, o que estiver em
    // voo é descartado e a tela de conexão assume, sem prender.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_cancel_home(move || {
        if let Ok(mut s) = st.lock() {
            s.home_generation += 1;
        }
        mark_home_stage("cancelado");
        if let Some(app) = weak.upgrade() {
            app.set_home_loading(false);
            app.set_connecting_address("".into());
            app.set_connected(false);
            apply_servers(&app, &st);
            start_discovery(app.as_weak(), st.clone());
        }
    });

    // Cartão tocado: biblioteca abre a grade dela, título abre detalhes.
    let weak = app.as_weak();
    let st = state.clone();
    let nav_card = nav.clone();
    app.on_card_clicked(move |id, kind, title| {
        let Some(app) = weak.upgrade() else { return };
        if id.is_empty() {
            return;
        }
        if kind.as_str() == "library" {
            app.set_tab(1);
            app.set_library_title("".into());
            nav_card.borrow_mut().push(Screen::Library {
                id: id.to_string(),
                title: String::new(),
            });
            load_library(app.as_weak(), st.clone(), id.to_string());
        } else if kind.as_str() != "person" {
            nav_card
                .borrow_mut()
                .push(Screen::Details { id: id.to_string() });
            open_details(app.as_weak(), st.clone(), id.to_string(), title.to_string());
        }
    });

    let weak = app.as_weak();
    let nav_details = nav.clone();
    let weak_retry = app.as_weak();
    let st_retry = state.clone();
    app.on_details_retry(move || {
        let request = st_retry.lock().ok().and_then(|s| s.details_request.clone());
        if let Some((id, title)) = request {
            open_details(weak_retry.clone(), st_retry.clone(), id, title);
        }
    });

    app.on_details_back(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_details(false);
            let _ = nav_details.borrow_mut().back();
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    let nav_episode = nav.clone();
    app.on_episode_clicked(move |id| {
        nav_episode
            .borrow_mut()
            .push(Screen::Details { id: id.to_string() });
        open_details(weak.clone(), st.clone(), id.to_string(), String::new());
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_season_selected(move |index| {
        load_episodes(weak.clone(), st.clone(), index as usize);
    });

    // Favorito e assistido alternam no servidor e na tela.
    for favorite in [true, false] {
        let weak = app.as_weak();
        let st = state.clone();
        let toggle = move || {
            let Some(app) = weak.upgrade() else { return };
            let (session, item_id, current) = st
                .lock()
                .map(|s| {
                    let details = s.details.as_ref();
                    (
                        s.session.clone(),
                        details.map(|d| d.item.id.clone()).unwrap_or_default(),
                        details
                            .and_then(|d| d.item.user_data.as_ref())
                            .map(|d| if favorite { d.is_favorite } else { d.played })
                            .unwrap_or(false),
                    )
                })
                .unwrap_or((None, String::new(), false));
            let next = !current;
            if favorite {
                app.set_details_favorite(next);
            } else {
                app.set_details_watched(next);
            }
            if let Ok(mut s) = st.lock() {
                if let Some(details) = &mut s.details {
                    if let Some(data) = &mut details.item.user_data {
                        if favorite {
                            data.is_favorite = next;
                        } else {
                            data.played = next;
                        }
                    }
                }
            }
            if let Some(session) = session {
                std::thread::spawn(move || {
                    let client = client_for(&session);
                    if favorite {
                        let _ = client.set_favorite(&item_id, next);
                    } else {
                        let _ = client.set_played(&item_id, next);
                    }
                });
            }
        };
        if favorite {
            app.on_toggle_favorite(toggle);
        } else {
            app.on_toggle_watched(toggle);
        }
    }

    // Assistir: filme toca direto, série toca o episódio em andamento
    // ou o primeiro da temporada aberta.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_play_clicked(move || {
        let item_id = st
            .lock()
            .ok()
            .and_then(|s| {
                let details = s.details.as_ref()?;
                if details.item.item_type.eq_ignore_ascii_case("Series") {
                    details
                        .episodes
                        .iter()
                        .find(|e| e.progress().is_some())
                        .or_else(|| details.episodes.first())
                        .map(|e| e.id.clone())
                        .or_else(|| Some(details.item.id.clone()))
                } else {
                    Some(details.item.id.clone())
                }
            })
            .unwrap_or_default();
        if !item_id.is_empty() {
            start_playback(weak.clone(), st.clone(), item_id);
        }
    });

    // Painéis sobrepostos com X.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sheet_open(move |kind| {
        if let Some(app) = weak.upgrade() {
            open_sheet(&app, &st, kind);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sheet_select(move |index| {
        sheet_select(weak.clone(), st.clone(), index as usize);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sheet_close(move || {
        if let Some(app) = weak.upgrade() {
            close_sheet(&app, &st);
        }
    });

    // Controles do player.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_toggle(move || {
        let Some(app) = weak.upgrade() else { return };
        let playing = st
            .lock()
            .ok()
            .and_then(|s| s.player.as_ref().map(|p| p.playing))
            .unwrap_or(false);
        if playing {
            bridge::pause();
        } else {
            bridge::resume();
        }
        if let Ok(mut s) = st.lock() {
            if let Some(player) = &mut s.player {
                player.playing = !playing;
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
        app.set_player_playing(!playing);
        app.set_player_controls(true);
    });

    let st = state.clone();
    app.on_player_seek(move |fraction| {
        let duration = st
            .lock()
            .ok()
            .and_then(|s| s.player.as_ref().map(|p| p.duration_ms))
            .unwrap_or(0);
        if duration > 0 {
            let target = (fraction.clamp(0.0, 1.0) as f64 * duration as f64) as i64;
            bridge::seek_to(target);
            if let Ok(mut s) = st.lock() {
                if let Some(player) = &mut s.player {
                    player.position_ms = target;
                    player.controls_until =
                        std::time::Instant::now() + std::time::Duration::from_secs(4);
                }
            }
        }
    });

    let st = state.clone();
    app.on_player_skip(move |seconds| {
        let position = bridge::position_ms();
        let target = (position + seconds as i64 * 1000).max(0);
        bridge::seek_to(target);
        if let Ok(mut s) = st.lock() {
            if let Some(player) = &mut s.player {
                player.position_ms = target;
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_back(move || {
        if let Some(app) = weak.upgrade() {
            stop_playback(&app, &st);
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_fullscreen_toggle(move || {
        let Some(app) = weak.upgrade() else { return };
        let next = !app.get_player_fullscreen();
        bridge::set_fullscreen(next);
        app.set_player_fullscreen(next);
        if let Ok(mut s) = st.lock() {
            if let Some(player) = &mut s.player {
                player.fullscreen = next;
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_tap(move || {
        let Some(app) = weak.upgrade() else { return };
        let show = !app.get_player_controls();
        app.set_player_controls(show);
        if show {
            if let Ok(mut s) = st.lock() {
                if let Some(player) = &mut s.player {
                    player.controls_until =
                        std::time::Instant::now() + std::time::Duration::from_secs(4);
                }
            }
        }
    });

    // Sair: apaga a sessão, mantém preferências e servidores lembrados.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sign_out(move || {
        clear_session();
        if let Ok(mut s) = st.lock() {
            if let Some(session) = s.session.take() {
                s.prefs.forget_profile(&session.user_id, &session.server_id);
                save_prefs(&s.prefs);
            }
            s.details = None;
        }
        seed_servers(&st);
        if let Some(app) = weak.upgrade() {
            app.set_connected(false);
            app.set_show_details(false);
            app.set_tab(0);
            app.set_status_text("".into());
            apply_servers(&app, &st);
            start_discovery(app.as_weak(), st.clone());
        }
    });

    // Busca conforme digita, espera curta entre teclas, resultado
    // anterior mantido enquanto busca e erro com motivo na tela.
    let weak = app.as_weak();
    let st = state.clone();
    let do_search = move |weak: slint::Weak<AppWindow>,
                          st: Shared,
                          term: String,
                          immediate: bool| {
        let generation = st
            .lock()
            .map(|mut s| {
                s.search_generation += 1;
                s.search_generation
            })
            .unwrap_or(0);
        let (lang, session) = st
            .lock()
            .map(|s| (s.lang, s.session.clone()))
            .unwrap_or((Lang::Pt, None));
        let Some(session) = session else { return };
        if term.trim().is_empty() {
            if let Some(app) = weak.upgrade() {
                app.set_status_text("".into());
                app.set_search_rows(ModelRc::new(VecModel::from(Vec::<GridRow>::new())));
            }
            return;
        }
        if let Some(app) = weak.upgrade() {
            app.set_status_text(tr(lang, "searching").into());
        }
        std::thread::spawn(move || {
            if !immediate {
                std::thread::sleep(std::time::Duration::from_millis(350));
                let current = st.lock().map(|s| s.search_generation).unwrap_or(0);
                if current != generation {
                    return;
                }
            }
            let client = client_for(&session);
            let transport = HttpTransport::new();
            let result = client.search(term.trim(), 60);
            match result {
                Ok(found) => {
                    let mut cards = cards_without_images(lang, &found, false, 0);
                    let cards_first = cards.clone();
                    let weak_ui = weak.clone();
                    let st_ui = st.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let current = st_ui.lock().map(|s| s.search_generation).unwrap_or(0);
                        if current == generation {
                            if let Some(app) = weak_ui.upgrade() {
                                app.set_search_rows(ModelRc::new(VecModel::from(to_rows(
                                    &cards_first,
                                ))));
                                app.set_status_text(
                                    if cards_first.is_empty() {
                                        tr(lang, "no_results")
                                    } else {
                                        ""
                                    }
                                    .into(),
                                );
                            }
                        }
                    });
                    fill_images(&client, &transport, &found, &mut cards, "Primary", 300);
                    let _ = slint::invoke_from_event_loop(move || {
                        let current = st.lock().map(|s| s.search_generation).unwrap_or(0);
                        if current == generation {
                            if let Some(app) = weak.upgrade() {
                                app.set_search_rows(ModelRc::new(VecModel::from(to_rows(&cards))));
                            }
                        }
                    });
                }
                Err(e) => {
                    let _ = slint::invoke_from_event_loop(move || {
                        let current = st.lock().map(|s| s.search_generation).unwrap_or(0);
                        if current == generation {
                            if let Some(app) = weak.upgrade() {
                                app.set_status_text(error_text(lang, &e).into());
                            }
                        }
                    });
                }
            }
        });
    };
    let search_now = do_search.clone();
    let weak_search = weak.clone();
    let st_search = st.clone();
    app.on_search(move |term| {
        search_now(
            weak_search.clone(),
            st_search.clone(),
            term.to_string(),
            true,
        );
    });
    app.on_search_edited(move |term| {
        do_search(weak.clone(), st.clone(), term.to_string(), false);
    });

    // Idioma manual nos Ajustes, guardado nas preferências.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_language(move |index| {
        let lang = match index {
            1 => Lang::En,
            2 => Lang::Es,
            _ => Lang::Pt,
        };
        if let Ok(mut s) = st.lock() {
            s.lang = lang;
            s.prefs.lang = lang.code().into();
            save_prefs(&s.prefs);
            if let Some(session) = &mut s.session {
                session.lang = lang.code().into();
                save_session(session);
            }
        }
        if let Some(app) = weak.upgrade() {
            apply_language(lang, &app);
            apply_servers(&app, &st);
            apply_details(&app, &st);
            apply_settings(&app, &st);
        }
    });

    // Downloads offline.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_download_clicked(move || {
        let item_id = st
            .lock()
            .ok()
            .and_then(|s| {
                let details = s.details.as_ref()?;
                if details.item.item_type.eq_ignore_ascii_case("Series") {
                    details
                        .episodes
                        .iter()
                        .find(|e| e.progress().is_some())
                        .or_else(|| details.episodes.first())
                        .map(|e| e.id.clone())
                        .or_else(|| Some(details.item.id.clone()))
                } else {
                    Some(details.item.id.clone())
                }
            })
            .unwrap_or_default();
        if !item_id.is_empty() {
            start_download(weak.clone(), st.clone(), item_id);
            if let Some(app) = weak.upgrade() {
                app.set_tab(3);
            }
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_download_toggle(move |id| {
        let id = id.to_string();
        let active = st
            .lock()
            .ok()
            .and_then(|s| {
                s.downloads
                    .iter()
                    .find(|d| d.item_id == id)
                    .map(|d| d.status == DownloadStatus::Downloading)
            })
            .unwrap_or(false);
        if active {
            bridge::pause_download(&id);
        } else {
            start_download(weak.clone(), st.clone(), id);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_download_delete(move |id| {
        let id = id.to_string();
        bridge::cancel_download(&id);
        if let Ok(mut s) = st.lock() {
            if let Some(entry) = s.downloads.iter().find(|d| d.item_id == id).cloned() {
                let _ = std::fs::remove_file(downloads_dir().join(&entry.file_name));
                if !entry.subtitle_file.is_empty() {
                    let _ = std::fs::remove_file(downloads_dir().join(&entry.subtitle_file));
                }
            }
            s.downloads.retain(|d| d.item_id != id);
            save_downloads(&s.downloads);
        }
        if let Some(app) = weak.upgrade() {
            apply_downloads(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    let nav_download = nav.clone();
    app.on_download_play(move |id| {
        nav_download
            .borrow_mut()
            .push(Screen::Player { id: id.to_string() });
        play_download(weak.clone(), st.clone(), id.to_string());
    });

    // Perfis: trocar sem sair do servidor, adicionar volta à conexão
    // mantendo o servidor preenchido.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_profile_clicked(move |index| {
        let profile = st.lock().ok().and_then(|s| {
            let mut profiles = s.prefs.profiles.clone();
            if let Some(current) = &s.session {
                if !profiles
                    .iter()
                    .any(|p| p.user_id == current.user_id && p.server_id == current.server_id)
                {
                    profiles.insert(0, current.clone());
                }
            }
            profiles.get(index as usize).cloned()
        });
        if let (Some(app), Some(profile)) = (weak.upgrade(), profile) {
            save_session(&profile);
            if let Ok(mut s) = st.lock() {
                s.session = Some(profile.clone());
                s.prefs.remember_profile(&profile);
                save_prefs(&s.prefs);
            }
            app.set_show_details(false);
            enter_home(&app, &st, &profile, false);
            apply_settings(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_add_profile(move || {
        if let Some(app) = weak.upgrade() {
            app.set_connected(false);
            app.set_show_details(false);
            app.set_status_text("".into());
            apply_servers(&app, &st);
            start_discovery(app.as_weak(), st.clone());
        }
    });

    // Tema e ajustes de reprodução.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_theme_selected(move |theme| {
        if let Ok(mut s) = st.lock() {
            s.prefs.theme = theme;
            save_prefs(&s.prefs);
        }
        if let Some(app) = weak.upgrade() {
            apply_settings(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_setting_sheet(move |index| {
        if let Some(app) = weak.upgrade() {
            open_sheet(&app, &st, 10 + index);
        }
    });

    // Atualização dentro do app.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_check_updates(move || {
        check_updates(weak.clone(), st.clone());
    });
    let st = state.clone();
    app.on_install_update(move || {
        let path = st.lock().ok().and_then(|s| s.update_apk.clone());
        if let Some(path) = path {
            bridge::install_apk(&path.to_string_lossy());
        }
    });

    Ok(app)
}

fn load_library(weak: slint::Weak<AppWindow>, state: Shared, library_id: String) {
    let (lang, session) = state
        .lock()
        .map(|s| (s.lang, s.session.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(session) = session else { return };
    if let Some(app) = weak.upgrade() {
        app.set_home_loading(true);
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let transport = HttpTransport::new();
        // Nome da biblioteca para o título da grade.
        let title = client
            .views()
            .ok()
            .and_then(|views| {
                views
                    .into_iter()
                    .find(|view| view.id == library_id)
                    .map(|view| view.name)
            })
            .unwrap_or_default();
        let items = client
            .items(&library_id, 0, 300)
            .map(|result| result.items)
            .unwrap_or_default();
        let mut cards = cards_without_images(lang, &items, false, 0);
        let cards_first = cards.clone();
        let weak2 = weak.clone();
        let title2 = title.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak2.upgrade() {
                app.set_library_title(title2.into());
                app.set_grid_rows(ModelRc::new(VecModel::from(to_rows(&cards_first))));
            }
        });
        fill_images(&client, &transport, &items, &mut cards, "Primary", 300);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                app.set_home_loading(false);
                app.set_library_title(title.into());
                app.set_grid_rows(ModelRc::new(VecModel::from(to_rows(&cards))));
            }
        });
    });
}

fn do_login(url: &str, user: &str, password: &str, lang: Lang) -> Result<Session, Error> {
    let dev = device_id(load_session().as_ref());
    let mut client = Client::new(HttpTransport::new(), url, "Android", &dev);
    let info = client.public_info()?;
    let auth = client.authenticate(user, password)?;
    Ok(Session {
        server_url: url.to_string(),
        server_name: info.server_name,
        server_id: info.id,
        user_id: auth.user.id,
        user_name: auth.user.name,
        token: auth.access_token,
        device_id: dev,
        lang: lang.code().into(),
    })
}

pub fn run() -> Result<(), slint::PlatformError> {
    mark_stage("inicio");
    let app = build_app()?;
    mark_stage("loop");
    app.run()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    if let Some(path) = app.internal_data_path() {
        if let Ok(mut guard) = ANDROID_DATA_DIR.lock() {
            *guard = Some(path);
        }
    }
    ANDROID_VM.store(app.vm_as_ptr() as usize, Ordering::SeqCst);
    ANDROID_ACTIVITY.store(app.activity_as_ptr() as usize, Ordering::SeqCst);
    read_initial_tab();
    mark_stage("init");
    if slint::android::init(app).is_err() {
        mark_stage("init-falhou");
        return;
    }
    match std::panic::catch_unwind(run) {
        Ok(Ok(())) => mark_stage("ok"),
        Ok(Err(_)) => mark_stage("janela-falhou"),
        Err(_) => mark_stage("panico"),
    }
}

// Atalho do launcher chega como intent rustfin://tab/N na Activity.
// Leitura defensiva: qualquer falha deixa a aba inicial normal.
#[cfg(target_os = "android")]
fn read_initial_tab() {
    use jni::objects::{JObject, JString};
    let vm_ptr = ANDROID_VM.load(Ordering::SeqCst);
    let activity_ptr = ANDROID_ACTIVITY.load(Ordering::SeqCst);
    if vm_ptr == 0 || activity_ptr == 0 {
        return;
    }
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm_ptr as *mut _) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let activity = unsafe { JObject::from_raw(activity_ptr as jni::sys::jobject) };
    let tab = (|| -> Option<i32> {
        let intent = env
            .call_method(&activity, "getIntent", "()Landroid/content/Intent;", &[])
            .ok()?
            .l()
            .ok()?;
        let data = env
            .call_method(&intent, "getDataString", "()Ljava/lang/String;", &[])
            .ok()?
            .l()
            .ok()?;
        if data.is_null() {
            return None;
        }
        let text: String = env.get_string(&JString::from(data)).ok()?.into();
        text.strip_prefix("rustfin://tab/")?.parse().ok()
    })();
    let _ = env.exception_clear();
    if let Some(tab) = tab {
        if (0..=4).contains(&tab) {
            INITIAL_TAB.store(tab, Ordering::SeqCst);
        }
    }
}

// O Skia precompilado do Slint referencia std::__ndk1::__hash_memory,
// simbolo do libc++ de NDK mais novo que o r27c local, e o dlopen
// falhava ao abrir sem ele, provado no emulador em 2026-12-23.
// Definir o simbolo aqui resolve dentro da propria biblioteca; a
// qualidade do hash so afeta baldes de unordered_map no processo.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn _ZNSt6__ndk113__hash_memoryEPKvm(ptr: *const u8, len: usize) -> usize {
    // FNV-1a de 64 bits com avalanche final.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..len {
        let byte = unsafe { *ptr.add(i) };
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash ^= hash >> 33;
    hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
    hash ^= hash >> 33;
    hash as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    #[test]
    fn versao_nova_e_zip_da_atualizacao() {
        assert!(version_newer("v0.3.1", "0.3.0"));
        assert!(version_newer("1.0.0", "0.3.0"));
        assert!(!version_newer("v0.3.0", "0.3.0"));
        assert!(!version_newer("v0.2.9", "0.3.0"));
        // Zip guardado com um apk dentro, montado à mão.
        let name = b"rustfin.apk";
        let data = b"APKDEMO";
        let mut zip = Vec::new();
        zip.extend_from_slice(b"PK\x03\x04");
        zip.extend_from_slice(&[0u8; 4]);
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&[0u8; 4]);
        zip.extend_from_slice(&0u32.to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(data.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(name);
        zip.extend_from_slice(data);
        assert_eq!(extract_apk_from_zip(&zip).as_deref(), Some(&data[..]));
    }

    /// Endereço que aceita e nunca responde, como um caminho morto:
    /// o pedido tem que sair pelo timeout curto, sem prender a tela.
    #[test]
    fn pedido_sem_resposta_sai_pelo_timeout_curto() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer);
                std::thread::sleep(std::time::Duration::from_secs(30));
            }
        });
        let transport = HttpTransport::with_timeout(2);
        let started = std::time::Instant::now();
        let result = transport.request(
            "GET",
            &format!("http://127.0.0.1:{port}/Users/x/Views"),
            &[],
            None,
        );
        assert!(result.is_err());
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "demorou {:?}",
            started.elapsed()
        );
    }
}
