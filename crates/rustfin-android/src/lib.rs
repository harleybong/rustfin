//! Interface Android do RustFin em Slint, toda em Rust.
//!
//! Versão 0.2.1: home que não prende em endereço inalcançável, queda automática entre rede local e Tailscale, fileiras em paralelo com fileiras em paralelo e capas em
//! cache, tela de conexão com porta separada, servidores disponíveis
//! por descoberta na rede local e lembrados, conexão automática,
//! detalhes idênticos à prévia aprovada e player com Media3 como
//! motor controlado pelo Rust. Nenhuma tela fora do Rust além da
//! superfície de vídeo; transporte HTTP é o ureq com rustls.

use rustfin_core::{
    cache_evictions, compose_server_url, diagnostic_lines, discover, filter_candidates,
    first_reachable, fmt_bytes, friendly_server_name, host_of, image_cache_key, library_view,
    next_episode, route_order, seek_preview_target, seek_step_seconds, should_fallback_route,
    similar_items, split_server_input, tr, tr_count, Client, DownloadEntry, DownloadStatus, Error,
    Item, Lang, LibraryFilter, LibrarySort, MediaSegment, MediaSource, MediaStream, NavStack,
    PlayQueue, PlayerDir, PlayerFocus, Prefs, RepeatMode, Response, Screen, Session, Transport,
    TrickplayInfo, COVER_CACHE_CAP_BYTES,
};

mod extras_ui;
mod tailnet_ui;
use slint::{Color, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::io::Read as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

slint::include_modules!();

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------------------------------------------------------- HTTP

#[derive(Clone)]
struct HttpTransport {
    /// Agente pelo SOCKS5 da tailnet, quando o nó está rodando.
    proxied_agent: Option<Arc<ureq::Agent>>,
    direct: Arc<ureq::Agent>,
    #[allow(dead_code)]
    timeout_secs: u64,
}

impl HttpTransport {
    fn new() -> Self {
        Self::with_timeout(12)
    }

    /// Timeout curto por pedido: conectar em 2 segundos, resolver em
    /// 2 e o pedido inteiro no limite dado. Endereço inalcançável
    /// falha rápido em vez de prender a tela no Conectando, e a
    /// outra rota ainda entra dentro da mesma prova.
    ///
    /// Ordem de rota, provada no loop da 1.1.6: rede local e
    /// endereço público tentam direto primeiro sempre, mesmo com a
    /// tailnet rodando, e o SOCKS5 fica só de reserva. Só endereço
    /// que só existe na tailnet, faixa 100.64 e nome MagicDNS,
    /// tenta o SOCKS5 primeiro. Antes tudo passava pelo SOCKS5
    /// quando o nó estava rodando, inclusive o IP de casa no
    /// Wi-Fi, e a reserva direta só entrava em erro de rede de
    /// leitura, nunca em resposta de erro HTTP.
    fn with_timeout(global_secs: u64) -> Self {
        // Agentes compartilhados por timeout e proxy: capas em
        // paralelo reaproveitam o mesmo pool e keepalive, em vez de
        // cada fileira abrir conexões do zero.
        static AGENTS: Mutex<Vec<(u64, Option<String>, Arc<ureq::Agent>)>> = Mutex::new(Vec::new());
        let build = |proxy_url: Option<String>| -> Arc<ureq::Agent> {
            if let Ok(cache) = AGENTS.lock() {
                if let Some((_, _, agent)) = cache
                    .iter()
                    .find(|(secs, url, _)| *secs == global_secs && *url == proxy_url)
                {
                    return agent.clone();
                }
            }
            let proxy = proxy_url
                .as_deref()
                .and_then(|url| ureq::Proxy::new(url).ok());
            let config = ureq::Agent::config_builder()
                .timeout_connect(Some(std::time::Duration::from_secs(2)))
                .timeout_resolve(Some(std::time::Duration::from_secs(2)))
                .timeout_global(Some(std::time::Duration::from_secs(global_secs)))
                .http_status_as_error(false)
                .proxy(proxy)
                .build();
            let agent = Arc::new(ureq::Agent::from(config));
            if let Ok(mut cache) = AGENTS.lock() {
                cache.retain(|(secs, url, _)| !(*secs == global_secs && *url == proxy_url));
                cache.push((global_secs, proxy_url, agent.clone()));
                if cache.len() > 12 {
                    cache.remove(0);
                }
            }
            agent
        };
        let proxied_agent = tailnet_ui::proxy_url().map(|url| build(Some(url)));
        Self {
            proxied_agent,
            direct: build(None),
            timeout_secs: global_secs,
        }
    }

    fn direct_with_timeout(global_secs: u64) -> Self {
        let mut transport = Self::with_timeout(global_secs);
        transport.proxied_agent = None;
        transport
    }

    /// Agentes na ordem da rota desse endereço, com a marca de qual
    /// é o do SOCKS5. Sem nó rodando sobra só o direto.
    fn route_agents(&self, url: &str) -> Vec<(&ureq::Agent, bool)> {
        match &self.proxied_agent {
            None => vec![(&self.direct, false)],
            Some(proxied) => route_order(url, tailnet_ui::proven_route())
                .into_iter()
                .map(|via_proxy| {
                    if via_proxy {
                        (proxied.as_ref(), true)
                    } else {
                        (self.direct.as_ref(), false)
                    }
                })
                .collect(),
        }
    }

    fn bytes(&self, url: &str) -> Option<Vec<u8>> {
        let read = |agent: &ureq::Agent| -> Option<Vec<u8>> {
            let mut resp = agent.get(url).call().ok()?;
            if resp.status().as_u16() >= 300 {
                return None;
            }
            resp.body_mut().read_to_vec().ok()
        };
        for (agent, via_proxy) in self.route_agents(url) {
            if let Some(bytes) = read(agent) {
                tailnet_ui::note_route(via_proxy);
                return Some(bytes);
            }
        }
        None
    }

    /// Capa com cache no aparelho: lê do disco antes da rede e grava
    /// depois de baixar, para a home não depender da rede a cada vez.
    fn image_cached(&self, url: &str) -> Option<Pixels> {
        let mut hasher = DefaultHasher::new();
        image_cache_key(url).hash(&mut hasher);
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
            if std::fs::write(&path, &bytes).is_ok() {
                maybe_prune_cover_cache(parent, bytes.len() as u64);
            }
        }
        decode_image(&bytes)
    }
}

/// Poda da pasta de capas até o teto do núcleo, mais velhas
/// primeiro. Devolve quantos arquivos saíram.
fn prune_cover_cache_at(dir: &std::path::Path, cap_bytes: u64) -> usize {
    let Ok(read) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(PathBuf, u64, u64)> = Vec::new();
    for entry in read.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|age| age.as_millis() as u64)
            .unwrap_or(0);
        files.push((entry.path(), meta.len(), modified));
    }
    let entries: Vec<(u64, u64)> = files
        .iter()
        .map(|(_, size, modified)| (*size, *modified))
        .collect();
    let mut removed = 0;
    for index in cache_evictions(&entries, cap_bytes) {
        if std::fs::remove_file(&files[index].0).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Depois de gravar uma capa, confere o teto sem varrer a pasta a
/// cada capa: a primeira gravação da sessão poda, e depois só quando
/// já entraram alguns MiB desde a última poda. Uma poda por vez,
/// quem chegar durante pula e a próxima gravação confere de novo.
fn maybe_prune_cover_cache(dir: &std::path::Path, written_bytes: u64) {
    use std::sync::atomic::AtomicU64;
    static WRITTEN_SINCE_PRUNE: AtomicU64 = AtomicU64::new(u64::MAX / 2);
    static PRUNING: AtomicBool = AtomicBool::new(false);
    let written = WRITTEN_SINCE_PRUNE.fetch_add(written_bytes, Ordering::SeqCst);
    if written < 4 * 1024 * 1024 {
        return;
    }
    if PRUNING.swap(true, Ordering::SeqCst) {
        return;
    }
    WRITTEN_SINCE_PRUNE.store(0, Ordering::SeqCst);
    prune_cover_cache_at(dir, COVER_CACHE_CAP_BYTES);
    PRUNING.store(false, Ordering::SeqCst);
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
        let send = |agent: &ureq::Agent| match method {
            "POST" => send_with!(body agent.post(url)),
            "DELETE" => send_with!(plain agent.delete(url)),
            _ => send_with!(plain agent.get(url)),
        };
        // Primeira rota conforme o endereço, outra rota de reserva
        // em leitura que falhar na rede ou responder erro HTTP.
        // Escrita não repete, para não duplicar ação no servidor.
        let agents = self.route_agents(url);
        let mut last_error: Option<Error> = None;
        for (index, (agent, via_proxy)) in agents.iter().enumerate() {
            let has_reserve = index + 1 < agents.len();
            match send(agent) {
                Ok(mut resp) => {
                    let status = resp.status().as_u16();
                    if has_reserve && should_fallback_route(method, Some(status)) {
                        last_error = Some(Error::Http(status, String::new()));
                        continue;
                    }
                    let body = resp
                        .body_mut()
                        .read_to_string()
                        .map_err(|e| Error::Network(e.to_string()))?;
                    if status < 400 {
                        tailnet_ui::note_route(*via_proxy);
                    }
                    return Ok(Response { status, body });
                }
                Err(error) => {
                    if has_reserve && should_fallback_route(method, None) {
                        last_error = Some(Error::Network(error.to_string()));
                        continue;
                    }
                    return Err(Error::Network(error.to_string()));
                }
            }
        }
        Err(last_error.unwrap_or_else(|| Error::Network("sem rota".into())))
    }
}

fn client_for_direct(session: &Session) -> Client<HttpTransport> {
    let mut client = Client::new(
        HttpTransport::direct_with_timeout(12),
        &session.server_url,
        "Android",
        &session.device_id,
    );
    client.set_session(&session.user_id, &session.token);
    client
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
/// Pasta externa do app, Android/data/app.rustfin/files, visível no
/// gerenciador de arquivos sem permissão extra. É para lá que a
/// exportação de ajustes vai, na subpasta Download.
static ANDROID_EXTERNAL_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
static ANDROID_VM: AtomicUsize = AtomicUsize::new(0);
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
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
    to_rows_indexed(cards, &(0..cards.len()).collect::<Vec<_>>())
}

/// Grade a partir de índices sobre os cartões guardados, sem clonar
/// cartão nem item: ordenar e filtrar a biblioteca só muda a ordem
/// dos índices que entram aqui.
fn to_rows_indexed(cards: &[CardData], indices: &[usize]) -> Vec<GridRow> {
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
    indices
        .chunks(3)
        .map(|chunk| {
            let get = |i: usize| {
                chunk
                    .get(i)
                    .and_then(|index| cards.get(*index))
                    .unwrap_or(&empty)
            };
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
                a_progress: a.progress,
                a_has_progress: a.progress > 0.0,
                b_progress: b.progress,
                b_has_progress: b.progress > 0.0,
                c_progress: c.progress,
                c_has_progress: c.progress > 0.0,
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
    if let Some(artist) = item.artist_label() {
        return match &item.album {
            Some(album) if !album.is_empty() && album != &artist => {
                format!("{artist} · {album}")
            }
            _ => artist,
        };
    }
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
    fill_images_apply(client, transport, items, cards, image_kind, width, |_| {});
}

/// Capas em paralelo com teto de oito pedidos, aplicadas em lotes
/// conforme chegam. Antes cada fileira baixava uma capa por vez e só
/// aparecia depois da última, o que na tailnet virava espera em série.
fn fill_images_apply(
    client: &Client<HttpTransport>,
    transport: &HttpTransport,
    items: &[Item],
    cards: &mut [CardData],
    image_kind: &str,
    width: u32,
    mut apply: impl FnMut(&[CardData]),
) {
    let urls: Vec<String> = items
        .iter()
        .map(|item| {
            let tag = item.image_tags.get(image_kind).map(|s| s.as_str());
            client.image_url(&item.id, image_kind, width, tag)
        })
        .collect();
    let total = urls.len().min(cards.len());
    if total == 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Option<Pixels>)>();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..total.min(8) {
            let tx = tx.clone();
            let next = &next;
            let urls = &urls;
            scope.spawn(move || loop {
                let index = next.fetch_add(1, Ordering::SeqCst);
                if index >= total {
                    break;
                }
                let _ = tx.send((index, transport.image_cached(&urls[index])));
            });
        }
        drop(tx);
        let mut received = 0;
        while received < total {
            let Ok((index, image)) = rx.recv() else { break };
            cards[index].image = image;
            received += 1;
            // Junta o que já chegou no mesmo lote antes de redesenhar.
            while received < total {
                match rx.try_recv() {
                    Ok((index, image)) => {
                        cards[index].image = image;
                        received += 1;
                    }
                    Err(_) => break,
                }
            }
            apply(cards);
        }
    });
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
    /// Cartões de títulos parecidos já com capa, guardados para a
    /// tela redesenhar sem buscar de novo ao trocar de idioma.
    similar_cards: Vec<CardData>,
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
    audio_only: bool,
    segments: Vec<MediaSegment>,
    dismissed_segment: Option<String>,
    trickplay: Option<TrickplayInfo>,
    /// Faixas pré-carregadas do PlaybackInfo, para o painel abrir na
    /// hora sem esperar o motor enumerar as faixas do arquivo.
    audio_streams: Vec<MediaStream>,
    subtitle_streams: Vec<MediaStream>,
    /// Arquivos locais das legendas externas pré-carregadas, por
    /// índice da faixa, para trocar sem baixar de novo.
    subtitle_files: HashMap<i64, String>,
    stream_url: String,
    subtitle_url: String,
    subtitle_mime: String,
    ended_handled: bool,
    /// Item e fonte da negociação, para o diagnóstico de reprodução
    /// mostrar método, formato e faixas sem guardar URL nem token.
    diagnostic_item: Item,
    diagnostic_source: Option<MediaSource>,
    buffered_ms: i64,
    /// Próximo episódio automático já disparado para este fim, para
    /// o relógio do player não disparar duas vezes.
    autoplay_started: bool,
    proxy_fallback_tried: bool,
    /// Grupo de legenda do motor aguardando confirmação da troca.
    pending_subtitle_group: Option<i32>,
    pending_subtitle_since: Option<std::time::Instant>,
    pending_audio_group: Option<i32>,
    pending_audio_since: Option<std::time::Instant>,
    cue_image_version: i64,
    last_raw_cue: String,
    last_raw_cue_image_version: i64,
    delayed_cues: VecDeque<(i64, String, Option<Pixels>)>,
    subtitle_refreshing: bool,
    sidecar_index: Option<i64>,
}

impl PlayerState {
    fn blank() -> Self {
        Self {
            item_id: String::new(),
            title: String::new(),
            subtitle: String::new(),
            media_source_id: String::new(),
            play_session_id: String::new(),
            play_method: String::new(),
            audio_index: None,
            subtitle_index: None,
            quality: 0,
            speed: 1.0,
            duration_ms: 0,
            position_ms: 0,
            playing: false,
            fullscreen: false,
            controls_until: std::time::Instant::now(),
            last_report: std::time::Instant::now(),
            demo: false,
            offline: false,
            audio_only: false,
            segments: Vec::new(),
            dismissed_segment: None,
            trickplay: None,
            audio_streams: Vec::new(),
            subtitle_streams: Vec::new(),
            subtitle_files: HashMap::new(),
            stream_url: String::new(),
            subtitle_url: String::new(),
            subtitle_mime: String::new(),
            ended_handled: false,
            diagnostic_item: Item::default(),
            diagnostic_source: None,
            buffered_ms: 0,
            autoplay_started: false,
            proxy_fallback_tried: false,
            pending_subtitle_group: None,
            pending_subtitle_since: None,
            pending_audio_group: None,
            pending_audio_since: None,
            cue_image_version: 0,
            last_raw_cue: String::new(),
            last_raw_cue_image_version: 0,
            delayed_cues: VecDeque::new(),
            subtitle_refreshing: false,
            sidecar_index: None,
        }
    }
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
    /// Conexão ainda querida: verdade durante a prova e depois de
    /// falhar esperando a tailnet subir, falso ao cancelar pelo
    /// voltar ou pelo botão. É o que impede o nó subindo depois de
    /// arrastar a pessoa de volta para o Conectando cancelado.
    home_retry_wanted: bool,
    details_generation: usize,
    details_request: Option<(String, String)>,
    downloads: Vec<DownloadEntry>,
    download_pause: HashMap<String, Arc<AtomicBool>>,
    update_apk: Option<PathBuf>,
    browse: Option<extras_ui::BrowseState>,
    browse_generation: usize,
    /// Itens e cartões da grade da biblioteca, na mesma ordem. A
    /// grade visível sai de library_view por índices sobre eles.
    library_items: Vec<Item>,
    library_cards: Vec<CardData>,
    library_generation: usize,
    queue: PlayQueue,
    photo: Option<extras_ui::PhotoState>,
    devices: extras_ui::DevicesState,
    remote_subs: Vec<rustfin_core::RemoteSubtitle>,
    remote_sub_item: String,
    subtitle_style: extras_ui::SubtitleStyle,
    tailnet: tailnet_ui::TailnetUi,
    notice_generation: usize,
    thumb_cache: HashMap<String, Pixels>,
    subtitle_refresh_generation: usize,
    seek_repeat: (i32, u32, std::time::Instant),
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
    app.set_t_play(tr(lang, "play").into());
    app.set_t_pause(tr(lang, "pause").into());
    app.set_t_music(tr(lang, "music").into());
    app.set_t_photos(tr(lang, "photos").into());
    app.set_t_collections(tr(lang, "collections").into());
    app.set_t_playlists(tr(lang, "playlists").into());
    app.set_t_albums(tr(lang, "albums").into());
    app.set_t_artists(tr(lang, "artists").into());
    app.set_t_songs(tr(lang, "songs").into());
    app.set_t_photo_albums(tr(lang, "photo_albums").into());
    app.set_t_queue(tr(lang, "queue").into());
    app.set_t_shuffle(tr(lang, "shuffle").into());
    app.set_t_repeat(tr(lang, "repeat").into());
    app.set_t_now_playing(tr(lang, "now_playing").into());
    app.set_t_next_track(tr(lang, "next_track").into());
    app.set_t_previous_track(tr(lang, "previous_track").into());
    app.set_t_instant_mix(tr(lang, "instant_mix").into());
    app.set_t_play_shuffled(tr(lang, "play_shuffled").into());
    app.set_t_play_all(extras_ui::tr3(lang, "Tocar tudo", "Play all", "Reproducir todo").into());
    app.set_t_add_to_queue(tr(lang, "add_to_queue").into());
    app.set_t_remote_subtitles(tr(lang, "remote_subtitles").into());
    app.set_t_search_remote_subtitles(tr(lang, "search_remote_subtitles").into());
    app.set_t_remote_sessions(tr(lang, "remote_sessions").into());
    app.set_t_play_on_device(tr(lang, "play_on_device").into());
    app.set_t_syncplay(tr(lang, "syncplay").into());
    app.set_t_syncplay_groups(tr(lang, "syncplay_groups").into());
    app.set_t_create_group(tr(lang, "create_group").into());
    app.set_t_join_group(tr(lang, "join_group").into());
    app.set_t_leave_group(tr(lang, "leave_group").into());
    app.set_t_group_name(tr(lang, "group_name").into());
    app.set_t_volume(tr(lang, "volume").into());
    app.set_t_mute(tr(lang, "mute").into());
    app.set_t_subtitle_size(
        extras_ui::tr3(
            lang,
            "Tamanho da legenda",
            "Subtitle size",
            "Tamaño del subtítulo",
        )
        .into(),
    );
    app.set_t_subtitle_color(
        extras_ui::tr3(
            lang,
            "Cor da legenda",
            "Subtitle color",
            "Color del subtítulo",
        )
        .into(),
    );
    app.set_t_similar(tr(lang, "similar_titles").into());
    app.set_t_autoplay_next(tr(lang, "autoplay_next").into());
    app.set_t_export_settings(tr(lang, "export_settings").into());
    app.set_t_export_settings_hint(tr(lang, "export_settings_hint").into());
    app.set_t_playback_diagnostic(tr(lang, "playback_diagnostic").into());
    app.set_t_diagnostic(extras_ui::tr3(lang, "Diagnóstico", "Diagnostic", "Diagnóstico").into());
    app.set_t_subtitle_delay(
        extras_ui::tr3(
            lang,
            "Atraso da legenda",
            "Subtitle delay",
            "Retraso del subtítulo",
        )
        .into(),
    );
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
pub(crate) fn refresh_home(weak: slint::Weak<AppWindow>, state: Shared, _from_auto: bool) {
    let (lang, session, candidates, generation, library_generation) = {
        let Ok(mut s) = state.lock() else { return };
        s.home_generation += 1;
        s.library_generation += 1;
        let Some(session) = s.session.clone() else {
            return;
        };
        s.home_retry_wanted = true;
        let mut candidates = s.prefs.addresses_for(
            &session.server_url,
            &session.server_name,
            &session.server_id,
        );
        for extra in tailnet_ui::fallback_candidates(&candidates) {
            if !candidates.contains(&extra) {
                candidates.push(extra);
            }
        }
        (
            s.lang,
            session,
            filter_candidates(candidates),
            s.home_generation,
            s.library_generation,
        )
    };
    if let Some(app) = weak.upgrade() {
        // Foco no escopo do voltar antes de conectar: gesto durante
        // o Conectando cancela e fica no app, nunca sai dele.
        app.invoke_focus_keys();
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
                HttpTransport::with_timeout(4),
                url,
                "Android",
                &probe_session.device_id,
            );
            client.set_session(&probe_session.user_id, &probe_session.token);
            client.views().map(|views| (probe_session, views))
        });

        // Fora de casa o endereço local só responde pela tailnet.
        // Se a prova direta falhou e o nó ainda está subindo, espera
        // ele ficar rodando com teto e prova de novo pela rota dele,
        // em vez de cair na tela de erro e prender o usuário no loop
        // de fechar e reabrir.
        let mut wait_outcome = None;
        let reached = match reached {
            Ok(pair) => Ok(pair),
            Err(first_error) => {
                if tailnet_ui::enabled()
                    && tailnet_ui::proxy_url().is_none()
                    && home_current(&state, generation)
                {
                    let weak_ui = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak_ui.upgrade() {
                            app.set_t_connecting_to(
                                match lang {
                                    Lang::Pt => "Subindo a tailnet para conectar",
                                    Lang::En => "Starting the tailnet to connect",
                                    Lang::Es => "Iniciando la tailnet para conectar",
                                }
                                .into(),
                            );
                        }
                    });
                    let outcome =
                        tailnet_ui::wait_running(std::time::Duration::from_secs(30), || {
                            !home_current(&state, generation)
                        });
                    wait_outcome = Some(outcome);
                    if outcome == tailnet_ui::WaitOutcome::Running
                        && home_current(&state, generation)
                    {
                        let mut candidates = candidates.clone();
                        for extra in tailnet_ui::fallback_candidates(&candidates) {
                            if !candidates.contains(&extra) {
                                candidates.push(extra);
                            }
                        }
                        let candidates = filter_candidates(candidates);
                        let session_probe = session.clone();
                        first_reachable(&candidates, |url| {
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
                        })
                    } else {
                        Err(first_error)
                    }
                } else {
                    Err(first_error)
                }
            }
        };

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
                let auth_failed = matches!(
                    error.as_ref(),
                    Some(Error::Http(401, _)) | Some(Error::Http(403, _))
                );
                let node_state = tailnet_ui::node_state();
                let message = if auth_failed {
                    match lang {
                        Lang::Pt => "A sessão guardada não foi aceita pelo servidor. Entre de novo com a senha.".to_string(),
                        Lang::En => "The saved session was not accepted by the server. Sign in again with your password.".to_string(),
                        Lang::Es => "La sesión guardada no fue aceptada por el servidor. Inicia sesión de nuevo con tu contraseña.".to_string(),
                    }
                } else if tailnet_ui::enabled()
                    && (wait_outcome == Some(tailnet_ui::WaitOutcome::NeedsLogin)
                        || node_state == Some(rustfin_tailnet::State::NeedsLogin))
                {
                    match lang {
                        Lang::Pt => "Sessão guardada. A tailnet aguarda login. Toque em Abrir login, aprove o aparelho e volte. A conexão retoma sozinha, sem pedir usuário e senha do servidor.".to_string(),
                        Lang::En => "Session saved. The tailnet is waiting for login. Tap Open login, approve this device and come back. The connection resumes by itself, without asking for the server username and password.".to_string(),
                        Lang::Es => "Sesión guardada. La tailnet espera inicio de sesión. Toca Abrir inicio de sesión, aprueba el dispositivo y vuelve. La conexión se reanuda sola, sin pedir usuario y contraseña del servidor.".to_string(),
                    }
                } else if tailnet_ui::enabled()
                    && (wait_outcome == Some(tailnet_ui::WaitOutcome::Error)
                        || node_state == Some(rustfin_tailnet::State::Error))
                {
                    let detail = tailnet_ui::node_error().unwrap_or_default();
                    match lang {
                        Lang::Pt => format!("Sessão guardada. O nó da tailnet falhou: {detail}. Confira em Ajustes e tente de novo."),
                        Lang::En => format!("Session saved. The tailnet node failed: {detail}. Check Settings and try again."),
                        Lang::Es => format!("Sesión guardada. El nodo de la tailnet falló: {detail}. Revisa Ajustes e inténtalo de nuevo."),
                    }
                } else if tailnet_ui::enabled()
                    && matches!(
                        wait_outcome,
                        Some(tailnet_ui::WaitOutcome::Timeout)
                            | Some(tailnet_ui::WaitOutcome::Cancelled)
                    )
                {
                    match lang {
                        Lang::Pt => "Sessão guardada. A tailnet ainda está subindo. A conexão retoma sozinha quando o nó ficar pronto.".to_string(),
                        Lang::En => "Session saved. The tailnet is still starting. The connection resumes by itself when the node is ready.".to_string(),
                        Lang::Es => "Sesión guardada. La tailnet todavía está arrancando. La conexión se reanuda sola cuando el nodo esté listo.".to_string(),
                    }
                } else {
                    let reason = error
                        .as_ref()
                        .map(|e| error_text(lang, e))
                        .unwrap_or_else(|| tr(lang, "error_network").into());
                    format!(
                        "{} ({reason}). {}",
                        tr(lang, "error_no_address").replace("{address}", &tried),
                        tailnet_ui::node_diagnostic()
                    )
                };
                let session_for_form = session.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        app.set_home_loading(false);
                        app.set_connecting_address("".into());
                        app.set_username_input(session_for_form.user_name.clone().into());
                        if let Some((host, port)) =
                            split_server_input(&session_for_form.server_url, 8097)
                        {
                            app.set_host_input(host.into());
                            app.set_port_input(port.to_string().into());
                        }
                        if auth_failed {
                            // Só token recusado volta ao formulário, e
                            // mesmo assim com servidor e usuário já
                            // preenchidos. Falha de rede ou login da
                            // tailnet nunca apaga a sessão da tela.
                            app.set_connected(false);
                            app.set_home_error("".into());
                            app.set_status_text(message.into());
                            apply_servers(&app, &state);
                            start_discovery(app.as_weak(), state.clone());
                        } else {
                            app.set_connected(true);
                            app.set_tab(0);
                            app.set_status_text("".into());
                            app.set_home_error(message.into());
                            tailnet_ui::apply_tailnet(&app, &state);
                        }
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
            s.home_retry_wanted = false;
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
                        app.set_connected(true);
                        app.set_tab(0);
                        app.set_home_error("".into());
                        app.set_status_text("".into());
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
                    let mut library_items_stored = false;
                    let mut apply = |cards: &[CardData]| {
                        if !home_current(&state, load.generation) {
                            return;
                        }
                        if row == 4 {
                            // Grade da biblioteca: guarda itens uma vez
                            // e cartões a cada lote de capas, e desenha
                            // ordenado e filtrado por índices. Biblioteca
                            // aberta depois invalida esta geração.
                            let Ok(mut s) = state.lock() else { return };
                            if s.library_generation != library_generation {
                                return;
                            }
                            if !library_items_stored {
                                s.library_items = items.clone();
                                library_items_stored = true;
                            }
                            s.library_cards = cards.to_vec();
                            drop(s);
                            let weak = weak.clone();
                            let state_ui = state.clone();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Some(app) = weak.upgrade() {
                                    apply_library(&app, &state_ui);
                                }
                            });
                            return;
                        }
                        let cards = cards.to_vec();
                        let weak = weak.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(app) = weak.upgrade() {
                                match row {
                                    1 => app.set_resume(model_cards(&cards)),
                                    2 => app.set_next_up(model_cards(&cards)),
                                    _ => app.set_latest(model_cards(&cards)),
                                }
                            }
                        });
                    };
                    apply(&cards);
                    // Capas em paralelo, aplicadas em lotes ao chegar.
                    fill_images_apply(
                        &client,
                        &transport,
                        &items,
                        &mut cards,
                        image_kind,
                        width,
                        |cards| apply(cards),
                    );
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

/// Cancelar a prova de conexão preserva a sessão na tela. Voltar ao
/// formulário com usuário e senha vazios fazia parecer que a sessão
/// tinha sumido, quando só a rota ainda não respondeu.
fn cancel_home_ui(app: &AppWindow, state: &Shared, stage: &str) {
    let (lang, session) = state
        .lock()
        .map(|mut s| {
            s.home_generation += 1;
            s.home_retry_wanted = false;
            (s.lang, s.session.clone())
        })
        .unwrap_or((Lang::Pt, None));
    mark_home_stage(stage);
    app.set_home_loading(false);
    app.set_connecting_address("".into());
    if let Some(session) = session {
        app.set_connected(true);
        app.set_tab(0);
        app.set_status_text("".into());
        app.set_username_input(session.user_name.into());
        app.set_home_error(
            match lang {
                Lang::Pt => {
                    "Conexão cancelada. Sessão guardada, toque em Tentar de novo quando quiser."
                }
                Lang::En => "Connection cancelled. Session saved, tap Try again whenever you want.",
                Lang::Es => {
                    "Conexión cancelada. Sesión guardada, toca Intentar de nuevo cuando quieras."
                }
            }
            .into(),
        );
        tailnet_ui::apply_tailnet(app, state);
    } else {
        app.set_connected(false);
        apply_servers(app, state);
        start_discovery(app.as_weak(), state.clone());
    }
}

fn enter_home(app: &AppWindow, state: &Shared, session: &Session, from_auto: bool) {
    let lang = lang_of(state);
    app.set_connected(true);
    app.set_tab(0);
    app.set_status_text("".into());
    app.set_username_input(session.user_name.clone().into());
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

        pub fn play_labeled(
            url: &str,
            subtitle_url: &str,
            subtitle_mime: &str,
            start_ms: i64,
            subtitle_label: &str,
            subtitle_language: &str,
        ) {
            let values = (
                url.to_string(),
                subtitle_url.to_string(),
                subtitle_mime.to_string(),
                subtitle_label.to_string(),
                subtitle_language.to_string(),
            );
            with_env(|env, class| {
                let jurl = env.new_string(&values.0).ok()?;
                let jsub = env.new_string(&values.1).ok()?;
                let jmime = env.new_string(&values.2).ok()?;
                let jlabel = env.new_string(&values.3).ok()?;
                let jlang = env.new_string(&values.4).ok()?;
                let _ = env.call_static_method(
                    class,
                    "play",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JLjava/lang/String;Ljava/lang/String;)V",
                    &[
                        JValue::Object(&jurl),
                        JValue::Object(&jsub),
                        JValue::Object(&jmime),
                        JValue::Long(start_ms),
                        JValue::Object(&jlabel),
                        JValue::Object(&jlang),
                    ],
                );
                Some(())
            });
        }

        pub fn play_audio(url: &str, start_ms: i64) {
            let url = url.to_string();
            with_env(|env, class| {
                let jurl = env.new_string(&url).ok()?;
                let _ = env.call_static_method(
                    class,
                    "playAudio",
                    "(Ljava/lang/String;J)V",
                    &[JValue::Object(&jurl), JValue::Long(start_ms)],
                );
                Some(())
            });
        }

        fn call_strings(name: &str, values: &[&str]) {
            let name = name.to_string();
            let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
            let sig = format!("({})V", "Ljava/lang/String;".repeat(values.len()));
            with_env(|env, class| {
                let mut strings = Vec::new();
                for value in &values {
                    strings.push(env.new_string(value).ok()?);
                }
                let args: Vec<JValue> = strings.iter().map(|value| JValue::Object(value)).collect();
                let _ = env.call_static_method(class, &name, &sig, &args);
                Some(())
            });
        }

        pub fn set_proxy(addr: &str, user: &str, pass: &str) {
            call_strings("setProxy", &[addr, user, pass]);
        }
        pub fn open_url(url: &str) {
            call_strings("openUrl", &[url]);
        }
        pub fn copy_text(text: &str) {
            call_strings("copyText", &[text]);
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
        fn call_bool(name: &str) -> bool {
            let name = name.to_string();
            with_env(|env, class| {
                env.call_static_method(class, &name, "()Z", &[])
                    .ok()?
                    .z()
                    .ok()
            })
            .unwrap_or(false)
        }
        pub fn is_playing() -> bool {
            call_bool("isPlaying")
        }
        pub fn ended() -> bool {
            call_bool("ended")
        }
        pub fn error() -> String {
            call_string("error")
        }
        pub fn cue_text() -> String {
            call_string("cueText")
        }
        pub fn cue_image_version() -> i64 {
            call_long("cueImageVersion")
        }
        pub fn cue_image_path() -> String {
            call_string("cueImagePath")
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
        pub fn play_labeled(
            _url: &str,
            _sub: &str,
            _mime: &str,
            start_ms: i64,
            _label: &str,
            _language: &str,
        ) {
            play(_url, _sub, _mime, start_ms);
        }
        pub fn play_audio(_url: &str, start_ms: i64) {
            play(_url, "", "", start_ms);
        }
        pub fn set_proxy(_addr: &str, _user: &str, _pass: &str) {}
        pub fn open_url(_url: &str) {}
        pub fn copy_text(_text: &str) {}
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
        pub fn ended() -> bool {
            false
        }
        pub fn error() -> String {
            String::new()
        }
        pub fn cue_text() -> String {
            String::new()
        }
        pub fn cue_image_version() -> i64 {
            0
        }
        pub fn cue_image_path() -> String {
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
        1 => format!(
            "{} · {}",
            tr(lang, "quality_original"),
            tr(lang, "direct_play")
        ),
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

// ------------------------------------------------------ faixas e legenda

fn stream_is_external(stream: &MediaStream) -> bool {
    stream.is_external_delivery()
}

fn stream_is_encode(stream: &MediaStream) -> bool {
    stream.is_encode_delivery()
}

fn burn_in_label(lang: Lang) -> &'static str {
    extras_ui::tr3(
        lang,
        "queimada no vídeo (burn-in)",
        "burned into the video (burn-in)",
        "quemado en el video (burn-in)",
    )
}

fn subtitle_stream_label(lang: Lang, stream: &MediaStream) -> String {
    if stream_is_encode(stream) {
        format!("{} · {}", stream.label(), burn_in_label(lang))
    } else {
        stream.label()
    }
}

fn refresh_subtitles_label(lang: Lang) -> &'static str {
    extras_ui::tr3(
        lang,
        "Atualizar arquivos de legenda",
        "Refresh subtitle files",
        "Actualizar archivos de subtítulos",
    )
}

fn engine_groups(kind: &str) -> Vec<serde_json::Value> {
    let tracks: serde_json::Value =
        serde_json::from_str(&bridge::tracks_json()).unwrap_or_default();
    tracks[kind].as_array().cloned().unwrap_or_default()
}

/// Grupo do Media3 de uma faixa embutida do servidor. A ordem entre
/// embutidas é a mesma nos dois lados. A legenda externa carregada
/// como arquivo lateral entra como grupo extra, identificado pelo
/// rótulo e idioma que a cola Java grava, ou como último grupo quando
/// o motor ainda não devolveu o rótulo.
fn embedded_group_from(
    streams: &[MediaStream],
    selected_index: i64,
    sidecar: Option<&MediaStream>,
    groups: &[serde_json::Value],
) -> Option<i32> {
    let embedded: Vec<&MediaStream> = streams
        .iter()
        .filter(|stream| !stream_is_external(stream) && !stream_is_encode(stream))
        .collect();
    let position = embedded
        .iter()
        .position(|stream| stream.index == selected_index)?;
    if groups.is_empty() {
        return None;
    }
    let mut sidecar_group: Option<usize> = None;
    if let Some(sidecar) = sidecar {
        sidecar_group = groups.iter().position(|group| {
            group["label"].as_str() == Some(sidecar.label().as_str())
                && sidecar
                    .language
                    .as_deref()
                    .map(|language| {
                        group["language"]
                            .as_str()
                            .map(|value| value.eq_ignore_ascii_case(language))
                            .unwrap_or(false)
                    })
                    .unwrap_or(true)
        });
        if sidecar_group.is_none() && groups.len() == embedded.len() + 1 {
            sidecar_group = Some(groups.len() - 1);
        }
    }
    let mut engine_index = position;
    if let Some(sidecar_index) = sidecar_group {
        if sidecar_index <= engine_index {
            engine_index += 1;
        }
    }
    (engine_index < groups.len()).then_some(engine_index as i32)
}

fn embedded_group_for(
    streams: &[MediaStream],
    selected_index: i64,
    sidecar: Option<&MediaStream>,
) -> Option<i32> {
    embedded_group_from(streams, selected_index, sidecar, &engine_groups("subtitle"))
}

fn audio_group_for(streams: &[MediaStream], selected_index: i64) -> Option<i32> {
    let position = streams
        .iter()
        .position(|stream| stream.index == selected_index)?;
    let groups = engine_groups("audio");
    if groups.is_empty() {
        return None;
    }
    // Transcode pode entregar uma faixa só, já selecionada pelo motor.
    if groups.len() == 1 {
        return Some(0);
    }
    (position < groups.len()).then_some(position as i32)
}

fn subtitle_file_path(item_id: &str, stream_index: i64, delay_ms: i64) -> PathBuf {
    let safe: String = item_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    data_dir()
        .join("subtitles")
        .join(format!("{safe}-{stream_index}-{delay_ms}.vtt"))
}

fn download_subtitle_file(
    client: &Client<HttpTransport>,
    transport: &HttpTransport,
    item_id: &str,
    source: &MediaSource,
    stream: &MediaStream,
    delay_ms: i64,
) -> Option<String> {
    let bytes = transport.bytes(&client.subtitle_url_for_stream(item_id, source, stream))?;
    let text = String::from_utf8_lossy(&bytes);
    let shifted = extras_ui::shift_vtt(&text, delay_ms);
    let path = subtitle_file_path(item_id, stream.index, delay_ms);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&path, shifted).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// Pré-carrega os arquivos externos de legenda, poucos e pequenos,
/// para trocar de faixa sem baixar na hora do toque.
fn preload_subtitle_files(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    session: Session,
    item_id: String,
    source: MediaSource,
    delay_ms: i64,
) {
    let external: Vec<MediaStream> = source
        .streams_of("Subtitle")
        .into_iter()
        .filter(|stream| stream_is_external(stream))
        .take(6)
        .cloned()
        .collect();
    if external.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let transport = HttpTransport::with_timeout(10);
        let mut files = HashMap::new();
        for stream in &external {
            if let Some(path) =
                download_subtitle_file(&client, &transport, &item_id, &source, stream, delay_ms)
            {
                files.insert(stream.index, path);
            }
        }
        if files.is_empty() {
            return;
        }
        let _ = slint::invoke_from_event_loop(move || {
            let _ = weak;
            if let Ok(mut s) = state.lock() {
                if let Some(player) = &mut s.player {
                    if player.item_id == item_id && player.media_source_id == source.id {
                        player.subtitle_files.extend(files);
                    }
                }
            }
        });
    });
}

fn apply_segment_marks(app: &AppWindow, state: &Shared) {
    let marks: Vec<SegmentMark> = state
        .lock()
        .map(|s| {
            let Some(player) = &s.player else {
                return Vec::new();
            };
            if player.duration_ms <= 0 {
                return Vec::new();
            }
            let duration_ticks = player.duration_ms * 10_000;
            player
                .segments
                .iter()
                .filter(|segment| extras_ui::segment_skip_label(s.lang, segment).is_some())
                .map(|segment| SegmentMark {
                    start: (segment.start_ticks as f64 / duration_ticks as f64).clamp(0.0, 1.0)
                        as f32,
                    end: (segment.end_ticks as f64 / duration_ticks as f64).clamp(0.0, 1.0) as f32,
                })
                .collect()
        })
        .unwrap_or_default();
    app.set_segment_marks(ModelRc::new(VecModel::from(marks)));
}

fn set_subtitle_loading(app: &AppWindow, label: Option<String>) {
    match label {
        Some(label) => {
            app.set_subtitle_loading_label(label.into());
            app.set_subtitle_loading(true);
        }
        None => {
            app.set_subtitle_loading(false);
            app.set_subtitle_loading_label("".into());
        }
    }
}

fn subtitle_loading_text(lang: Lang, stream: &MediaStream) -> String {
    match lang {
        Lang::Pt => format!("Legenda selecionada, carregando: {}", stream.label()),
        Lang::En => format!("Subtitle selected, loading: {}", stream.label()),
        Lang::Es => format!("Subtítulo seleccionado, cargando: {}", stream.label()),
    }
}

/// Rebusca as faixas de legenda no servidor e pré-carrega os arquivos
/// externos novos, sem tocar no stream que está tocando. Serve depois
/// de baixar uma legenda remota com o filme aberto. O painel reabre
/// atualizado quando pedido.
pub(crate) fn refresh_subtitle_tracks(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    in_player: bool,
    reopen_sheet: bool,
) {
    let (lang, session, item_id, source_id, old_streams, delay_ms, generation) = {
        let Ok(mut s) = state.lock() else { return };
        s.subtitle_refresh_generation += 1;
        let generation = s.subtitle_refresh_generation;
        let (item_id, source_id, old_streams) = if in_player {
            match &mut s.player {
                Some(player) => {
                    player.subtitle_refreshing = true;
                    (
                        player.item_id.clone(),
                        player.media_source_id.clone(),
                        player.subtitle_streams.clone(),
                    )
                }
                None => (String::new(), String::new(), Vec::new()),
            }
        } else {
            match &s.details {
                Some(details) => {
                    let source = details.item.media_sources.first();
                    (
                        details.item.id.clone(),
                        source.map(|source| source.id.clone()).unwrap_or_default(),
                        source
                            .map(|source| {
                                source.streams_of("Subtitle").into_iter().cloned().collect()
                            })
                            .unwrap_or_default(),
                    )
                }
                None => (String::new(), String::new(), Vec::new()),
            }
        };
        (
            s.lang,
            s.session.clone(),
            item_id,
            source_id,
            old_streams,
            s.subtitle_style.delay_ms,
            generation,
        )
    };
    let Some(session) = session else { return };
    if item_id.is_empty() {
        return;
    }
    if let Some(app) = weak.upgrade() {
        let text = extras_ui::tr3(
            lang,
            "Atualizando arquivos de legenda, o filme continua.",
            "Refreshing subtitle files, playback continues.",
            "Actualizando archivos de subtítulos, la reproducción continúa.",
        );
        if in_player {
            set_subtitle_loading(&app, Some(text.into()));
        }
        extras_ui::notice(&app, &state, text.into());
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let result = client.item(&item_id).or_else(|error| {
            if tailnet_ui::proxy_url().is_some() {
                client_for_direct(&session).item(&item_id)
            } else {
                Err(error)
            }
        });
        let outcome = result.and_then(|item| {
            let source = item
                .media_sources
                .iter()
                .find(|source| source.id == source_id)
                .or_else(|| item.media_sources.first())
                .cloned()
                .ok_or_else(|| Error::Network("sem fonte de mídia".into()))?;
            let mut streams: Vec<MediaStream> =
                source.streams_of("Subtitle").into_iter().cloned().collect();
            // O item nem sempre traz o método de entrega. O que o
            // PlaybackInfo já provou para o mesmo índice fica.
            for stream in &mut streams {
                if stream.delivery_method.is_none() {
                    if let Some(old) = old_streams.iter().find(|old| old.index == stream.index) {
                        stream.delivery_method = old.delivery_method.clone();
                        stream.delivery_url = old.delivery_url.clone();
                        if old.is_external {
                            stream.is_external = true;
                        }
                    }
                }
            }
            let mut files = HashMap::new();
            if in_player {
                let transport = HttpTransport::with_timeout(10);
                for stream in streams
                    .iter()
                    .filter(|stream| stream_is_external(stream))
                    .take(6)
                {
                    if let Some(path) = download_subtitle_file(
                        &client, &transport, &item_id, &source, stream, delay_ms,
                    ) {
                        files.insert(stream.index, path);
                    }
                }
            }
            Ok((source, streams, files))
        });
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let current = state
                .lock()
                .map(|s| s.subtitle_refresh_generation)
                .unwrap_or(0);
            if current != generation {
                return;
            }
            match outcome {
                Ok((source, streams, files)) => {
                    let count = streams.len();
                    let mut selected_missing = false;
                    if let Ok(mut s) = state.lock() {
                        if in_player {
                            if let Some(player) = &mut s.player {
                                if player.item_id == item_id {
                                    selected_missing = player
                                        .subtitle_index
                                        .map(|index| {
                                            !streams.iter().any(|stream| stream.index == index)
                                        })
                                        .unwrap_or(false);
                                    player.subtitle_streams = streams;
                                    player.subtitle_files.extend(files);
                                    player.subtitle_refreshing = false;
                                }
                            }
                        } else if let Some(details) = &mut s.details {
                            if details.item.id == item_id {
                                let target_index = details
                                    .item
                                    .media_sources
                                    .iter()
                                    .position(|candidate| candidate.id == source.id)
                                    .or_else(|| {
                                        (!details.item.media_sources.is_empty()).then_some(0)
                                    });
                                if let Some(target) = target_index
                                    .and_then(|index| details.item.media_sources.get_mut(index))
                                {
                                    target.media_streams.retain(|stream| {
                                        !stream.stream_type.eq_ignore_ascii_case("Subtitle")
                                    });
                                    target.media_streams.extend(streams);
                                    target.media_streams.sort_by_key(|stream| stream.index);
                                }
                            }
                        }
                    }
                    set_subtitle_loading(&app, None);
                    if !in_player {
                        apply_details(&app, &state);
                    }
                    let text = if selected_missing {
                        extras_ui::tr3(
                            lang,
                            "Arquivos de legenda atualizados. A faixa atual não está mais no servidor, escolha outra se quiser trocar.",
                            "Subtitle files refreshed. The current track is no longer on the server, choose another if you want to switch.",
                            "Archivos de subtítulos actualizados. La pista actual ya no está en el servidor, elige otra si quieres cambiar.",
                        )
                        .to_string()
                    } else {
                        match lang {
                            Lang::Pt => format!(
                                "Arquivos de legenda atualizados: {count} faixa(s), sem reiniciar."
                            ),
                            Lang::En => format!(
                                "Subtitle files refreshed: {count} track(s), without restarting."
                            ),
                            Lang::Es => format!(
                                "Archivos de subtítulos actualizados: {count} pista(s), sin reiniciar."
                            ),
                        }
                    };
                    extras_ui::notice(&app, &state, text);
                    if reopen_sheet
                        && ((in_player && app.get_show_player())
                            || (!in_player && app.get_show_details()))
                    {
                        open_sheet(&app, &state, 2);
                    }
                }
                Err(error) => {
                    if let Ok(mut s) = state.lock() {
                        if let Some(player) = &mut s.player {
                            player.subtitle_refreshing = false;
                        }
                    }
                    set_subtitle_loading(&app, None);
                    extras_ui::notice(&app, &state, error_text(lang, &error));
                    if reopen_sheet
                        && ((in_player && app.get_show_player())
                            || (!in_player && app.get_show_details()))
                    {
                        open_sheet(&app, &state, 2);
                    }
                }
            }
        });
    });
}

#[derive(Default)]
struct PlaybackRequest {
    start_ms: Option<i64>,
    audio_choice: Option<Option<i64>>,
    subtitle_choice: Option<Option<i64>>,
    quality: Option<usize>,
    from_queue: bool,
    start_paused: bool,
}

/// Abre o player para um item: negocia com o servidor pelo
/// PlaybackInfo oficial, continua de onde parou e reporta o início.
/// Faixas de áudio e legenda vêm pré-carregadas da negociação para o
/// painel abrir na hora. Segmentos e capas entram por trás, sem
/// prender o começo.
fn start_playback_request(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    item_id: String,
    request: PlaybackRequest,
) {
    let snapshot = state.lock().map(|s| {
        let details = s
            .details
            .as_ref()
            .filter(|details| details.item.id == item_id && !request.from_queue);
        let queue_item = s.queue.current().filter(|item| item.id == item_id).cloned();
        let current = s
            .player
            .as_ref()
            .filter(|player| player.item_id == item_id)
            .cloned();
        (
            s.lang,
            s.session.clone(),
            s.prefs.clone(),
            s.subtitle_style,
            details.map(|details| {
                (
                    details.item.clone(),
                    details.audio_index,
                    details.subtitle_index,
                )
            }),
            queue_item,
            current,
        )
    });
    let Some((lang, session, prefs, subtitle_style, details, queue_item, current)) = snapshot.ok()
    else {
        return;
    };
    let Some(session) = session else { return };
    let quality = request
        .quality
        .or_else(|| current.as_ref().map(|player| player.quality))
        .unwrap_or(prefs.quality);
    let speed = current.as_ref().map(|player| player.speed).unwrap_or(1.0);
    let known_item = details
        .as_ref()
        .map(|(item, _, _)| item.clone())
        .or(queue_item);
    if let Some(app) = weak.upgrade() {
        app.set_show_player(true);
        app.set_player_buffering(true);
        app.set_player_error("".into());
        app.set_player_controls(true);
        app.set_player_cue("".into());
        app.set_player_has_cue_image(false);
        app.set_show_skip(false);
        app.set_show_thumb(false);
        app.set_thumb_has_image(false);
        set_subtitle_loading(&app, None);
        if let Some(item) = &known_item {
            app.set_player_title(item.name.clone().into());
            app.set_player_subtitle(subtitle_for(lang, item).into());
            app.set_player_audio(item.item_type.eq_ignore_ascii_case("Audio"));
        }
        if current.is_none() {
            app.set_player_has_art(false);
            app.set_segment_marks(ModelRc::new(VecModel::from(Vec::<SegmentMark>::new())));
        }
    }
    tailnet_ui::sync_bridge_proxy();
    std::thread::spawn(move || {
        let mut client = client_for(&session);
        let item = client
            .item(&item_id)
            .unwrap_or_else(|_| known_item.clone().unwrap_or_default());
        let audio_only = item.item_type.eq_ignore_ascii_case("Audio")
            || item
                .media_type
                .as_deref()
                .map(|kind| kind.eq_ignore_ascii_case("Audio"))
                .unwrap_or(false);
        let start_ticks = match request.start_ms {
            Some(ms) => ms.max(0) * 10_000,
            None if audio_only => 0,
            None => item
                .user_data
                .as_ref()
                .map(|data| data.playback_position_ticks)
                .unwrap_or(0),
        };
        let pick = |kind: &str, code: &str| -> Option<i64> {
            if code.is_empty() || code == "off" {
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
                                .map(|language| language.eq_ignore_ascii_case(code))
                                .unwrap_or(false)
                    })
                    .map(|stream| stream.index)
            })
        };
        let audio_index = match request.audio_choice {
            Some(choice) => choice,
            None => details
                .as_ref()
                .and_then(|(_, audio, _)| *audio)
                .or_else(|| pick("Audio", &prefs.audio_lang))
                .or_else(|| {
                    item.media_sources
                        .first()
                        .and_then(|source| source.default_audio_stream_index)
                }),
        };
        let mut force_subtitle_off = false;
        let subtitle_index = match request.subtitle_choice {
            Some(choice) => {
                force_subtitle_off = choice.is_none();
                choice
            }
            None if prefs.subtitle_lang == "off" => {
                force_subtitle_off = true;
                None
            }
            None => match details.as_ref() {
                Some((_, _, subtitle)) => {
                    force_subtitle_off = subtitle.is_none();
                    *subtitle
                }
                None => pick("Subtitle", &prefs.subtitle_lang).or_else(|| {
                    item.media_sources
                        .first()
                        .and_then(|source| source.default_subtitle_stream_index)
                }),
            },
        };
        let bitrate = if audio_only {
            None
        } else {
            QUALITIES.get(quality).and_then(|entry| entry.0)
        };
        // Fonte conhecida e legenda desligada explícita: sem
        // MediaSourceId e sem SubtitleStreamIndex -1 o servidor
        // escolhe fonte e faixa padrão sozinho.
        let known_source_id = current
            .as_ref()
            .map(|player| player.media_source_id.clone())
            .filter(|id| !id.is_empty())
            .or_else(|| {
                item.media_sources
                    .first()
                    .map(|source| source.id.clone())
                    .filter(|id| !id.is_empty())
            });
        let negotiated_subtitle = if force_subtitle_off {
            Some(-1)
        } else {
            subtitle_index
        };
        let mut result = client.playback_info_source(
            &item_id,
            known_source_id.as_deref(),
            bitrate,
            audio_index,
            negotiated_subtitle,
            start_ticks,
        );
        if result.is_err() && tailnet_ui::proxy_url().is_some() {
            // Escrita não repete pela rota comum, mas esta negociação
            // é a abertura do filme: uma tentativa direta declarada
            // vale mais que prender a tela num proxy quebrado.
            client = client_for_direct(&session);
            result = client.playback_info_source(
                &item_id,
                known_source_id.as_deref(),
                bitrate,
                audio_index,
                negotiated_subtitle,
                start_ticks,
            );
        }
        // Legenda externa escolhida baixa antes de tocar, já com o
        // atraso aplicado, para o arquivo local entrar de primeira.
        let prepared = result.as_ref().ok().and_then(|info| {
            let source = info.media_sources.first()?;
            let stream = subtitle_index.and_then(|index| {
                source
                    .media_streams
                    .iter()
                    .find(|stream| stream.index == index)
            })?;
            if !stream_is_external(stream) {
                return None;
            }
            let transport = HttpTransport::with_timeout(10);
            download_subtitle_file(
                &client,
                &transport,
                &item_id,
                source,
                stream,
                subtitle_style.delay_ms,
            )
            .map(|path| (stream.index, path))
        });
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match result {
                Ok(info) => {
                    let Some(source) = info.media_sources.first().cloned() else {
                        app.set_player_buffering(false);
                        app.set_player_error(tr(lang, "error_playback").into());
                        return;
                    };
                    let url = if audio_only
                        && (source.supports_direct_play || source.supports_direct_stream)
                    {
                        Some(client.audio_stream_url(&item_id, Some(&source.id)))
                    } else {
                        client.stream_url(&item_id, &source)
                    };
                    let Some(url) = url else {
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
                    let audio_streams: Vec<MediaStream> =
                        source.streams_of("Audio").into_iter().cloned().collect();
                    let subtitle_streams: Vec<MediaStream> =
                        source.streams_of("Subtitle").into_iter().cloned().collect();
                    let selected_subtitle = subtitle_index.and_then(|index| {
                        subtitle_streams
                            .iter()
                            .find(|stream| stream.index == index)
                            .cloned()
                    });
                    let (subtitle_url, subtitle_mime, subtitle_label, subtitle_language) =
                        match &selected_subtitle {
                            Some(stream) if stream_is_external(stream) => {
                                let local = prepared
                                    .as_ref()
                                    .filter(|(index, _)| *index == stream.index)
                                    .map(|(_, path)| format!("file://{path}"));
                                (
                                    local.unwrap_or_else(|| {
                                        client.subtitle_url_for_stream(&item_id, &source, stream)
                                    }),
                                    "text/vtt".to_string(),
                                    stream.label(),
                                    stream.language.clone().unwrap_or_default(),
                                )
                            }
                            _ => (String::new(), String::new(), String::new(), String::new()),
                        };
                    let title = if item.name.is_empty() {
                        app.get_player_title().to_string()
                    } else {
                        item.name.clone()
                    };
                    let subtitle = if audio_only {
                        subtitle_for(lang, &item)
                    } else {
                        match (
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
                        }
                    };
                    app.set_player_title(title.clone().into());
                    app.set_player_subtitle(subtitle.clone().into());
                    app.set_player_audio(audio_only);
                    let mut subtitle_files = current
                        .as_ref()
                        .map(|player| player.subtitle_files.clone())
                        .unwrap_or_default();
                    if let Some((index, path)) = prepared {
                        subtitle_files.insert(index, path);
                    }
                    let pending_subtitle_since = if force_subtitle_off
                        || selected_subtitle
                            .as_ref()
                            .map(|stream| !stream_is_external(stream) && !stream_is_encode(stream))
                            .unwrap_or(false)
                    {
                        Some(std::time::Instant::now())
                    } else {
                        None
                    };
                    // Fonte guardada só para o diagnóstico, sem URL
                    // de transcode nem de entrega de faixa.
                    let mut diagnostic_source = source.clone();
                    diagnostic_source.transcoding_url = None;
                    for stream in &mut diagnostic_source.media_streams {
                        stream.delivery_url = None;
                    }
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
                        speed,
                        duration_ms: source
                            .run_time_ticks
                            .or(item.run_time_ticks)
                            .map(|ticks| ticks / 10_000)
                            .unwrap_or(0),
                        position_ms: start_ticks / 10_000,
                        playing: !request.start_paused,
                        fullscreen: current
                            .as_ref()
                            .map(|player| player.fullscreen)
                            .unwrap_or(false),
                        controls_until: std::time::Instant::now()
                            + std::time::Duration::from_secs(4),
                        last_report: std::time::Instant::now(),
                        demo: false,
                        offline: false,
                        audio_only,
                        segments: current
                            .as_ref()
                            .map(|player| player.segments.clone())
                            .unwrap_or_default(),
                        dismissed_segment: current
                            .as_ref()
                            .and_then(|player| player.dismissed_segment.clone()),
                        trickplay: item.trickplay_for(Some(&source.id), 320).cloned().or_else(
                            || current.as_ref().and_then(|player| player.trickplay.clone()),
                        ),
                        audio_streams,
                        subtitle_streams,
                        subtitle_files,
                        stream_url: url.clone(),
                        subtitle_url: subtitle_url.clone(),
                        subtitle_mime: subtitle_mime.clone(),
                        ended_handled: false,
                        diagnostic_item: item.clone(),
                        diagnostic_source: Some(diagnostic_source),
                        buffered_ms: 0,
                        autoplay_started: false,
                        proxy_fallback_tried: false,
                        pending_subtitle_group: if force_subtitle_off { Some(-1) } else { None },
                        pending_subtitle_since,
                        pending_audio_group: None,
                        pending_audio_since: if !audio_only && audio_index.is_some() {
                            Some(std::time::Instant::now())
                        } else {
                            None
                        },
                        sidecar_index: selected_subtitle
                            .as_ref()
                            .filter(|stream| stream_is_external(stream))
                            .map(|stream| stream.index),
                        ..PlayerState::blank()
                    };
                    if let Ok(mut s) = state.lock() {
                        s.player = Some(player);
                    }
                    tailnet_ui::sync_bridge_proxy();
                    if audio_only {
                        bridge::play_audio(&url, start_ticks / 10_000);
                    } else {
                        bridge::play_labeled(
                            &url,
                            &subtitle_url,
                            &subtitle_mime,
                            start_ticks / 10_000,
                            &subtitle_label,
                            &subtitle_language,
                        );
                    }
                    if (speed - 1.0).abs() > 0.01 {
                        bridge::set_speed(speed);
                    }
                    if request.start_paused {
                        bridge::pause();
                    }
                    app.set_player_playing(!request.start_paused);
                    app.set_player_buffering(false);
                    apply_segment_marks(&app, &state);
                    extras_ui::apply_queue(&app, &state);
                    if let Some(stream) = &selected_subtitle {
                        if stream_is_encode(stream) {
                            extras_ui::notice(
                                &app,
                                &state,
                                format!("{} · {}", stream.label(), burn_in_label(lang)),
                            );
                        } else if pending_subtitle_since.is_some() {
                            set_subtitle_loading(&app, Some(subtitle_loading_text(lang, stream)));
                        }
                    }
                    // Pré-carrega as outras legendas externas.
                    preload_subtitle_files(
                        weak.clone(),
                        state.clone(),
                        session.clone(),
                        item_id.clone(),
                        source.clone(),
                        subtitle_style.delay_ms,
                    );
                    // Segmentos por trás, sem prender o começo.
                    if !audio_only {
                        let weak_segments = weak.clone();
                        let state_segments = state.clone();
                        let session_segments = session.clone();
                        let item_segments = item_id.clone();
                        std::thread::spawn(move || {
                            let client = client_for(&session_segments);
                            let segments = client
                                .media_segments(&item_segments, &[])
                                .unwrap_or_default();
                            let _ = slint::invoke_from_event_loop(move || {
                                if let Ok(mut s) = state_segments.lock() {
                                    if let Some(player) = &mut s.player {
                                        if player.item_id == item_segments {
                                            player.segments = segments;
                                        }
                                    }
                                }
                                if let Some(app) = weak_segments.upgrade() {
                                    apply_segment_marks(&app, &state_segments);
                                    extras_ui::update_skip_button(&app, &state_segments);
                                }
                            });
                        });
                    }
                    // Capa da música por trás.
                    if audio_only {
                        let weak_art = weak.clone();
                        let state_art = state.clone();
                        let session_art = session.clone();
                        let item_art = item.clone();
                        std::thread::spawn(move || {
                            let client = client_for(&session_art);
                            let transport = HttpTransport::with_timeout(10);
                            let tag = item_art
                                .image_tags
                                .get("Primary")
                                .map(|value| value.as_str());
                            let url = client.image_url(&item_art.id, "Primary", 600, tag);
                            let pixels = transport.image_cached(&url);
                            let _ = slint::invoke_from_event_loop(move || {
                                let current = state_art.lock().ok().and_then(|s| {
                                    s.player.as_ref().map(|player| player.item_id.clone())
                                });
                                if current.as_deref() == Some(item_art.id.as_str()) {
                                    if let (Some(app), Some(pixels)) = (weak_art.upgrade(), pixels)
                                    {
                                        app.set_player_art(Image::from_rgba8(pixels));
                                        app.set_player_has_art(true);
                                    }
                                }
                            });
                        });
                    }
                    if request.start_ms.is_none() {
                        let session_report = session.clone();
                        let item_report = item_id.clone();
                        let source_report = source.id.clone();
                        let play_session_report = info.play_session_id.clone();
                        let method_report = method.to_string();
                        std::thread::spawn(move || {
                            let client = client_for(&session_report);
                            let _ = client.report_started(
                                &item_report,
                                &source_report,
                                &play_session_report,
                                start_ticks,
                                &method_report,
                            );
                        });
                    }
                }
                Err(error) => {
                    app.set_player_buffering(false);
                    app.set_player_error(
                        format!(
                            "{}: {}",
                            tr(lang, "error_playback"),
                            error_text(lang, &error)
                        )
                        .into(),
                    );
                }
            }
        });
    });
}

fn start_playback_opts(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    item_id: String,
    start_ms: Option<i64>,
    subtitle_choice: Option<Option<i64>>,
    from_queue: bool,
) {
    start_playback_request(
        weak,
        state,
        item_id,
        PlaybackRequest {
            start_ms,
            subtitle_choice,
            from_queue,
            ..PlaybackRequest::default()
        },
    );
}

fn start_playback(weak: slint::Weak<AppWindow>, state: Shared, item_id: String) {
    start_playback_opts(weak, state, item_id, None, None, false);
}

/// Próximo episódio automático: busca os episódios da série em
/// thread e toca o seguinte do começo pelo caminho normal de play.
/// Só entra se a pessoa continuar no player, no mesmo episódio já
/// terminado e com o ajuste ainda ligado.
fn autoplay_next_episode(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    current_id: String,
    session: Session,
    lang: Lang,
) {
    std::thread::spawn(move || {
        let client = client_for(&session);
        let Ok(current) = client.item(&current_id) else {
            return;
        };
        let Some(series_id) = current.series_id.clone() else {
            return;
        };
        let Ok(episodes) = client.episodes(&series_id, None) else {
            return;
        };
        let Some(next) = next_episode(&current, &episodes) else {
            return;
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_show_player() {
                return;
            }
            let still_current = state
                .lock()
                .map(|s| {
                    s.prefs.autoplay_next
                        && s.player
                            .as_ref()
                            .map(|player| {
                                player.item_id == current_id
                                    && player.ended_handled
                                    && player.autoplay_started
                            })
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            if !still_current {
                return;
            }
            extras_ui::notice(
                &app,
                &state,
                format!("{}: {}", tr(lang, "next_episode"), next.name),
            );
            start_playback_opts(weak, state, next.id.clone(), Some(0), None, false);
        });
    });
}

fn stop_playback(app: &AppWindow, state: &Shared) {
    extras_ui::syncplay_mirror(state, 3, 0);
    let (session, player) = state
        .lock()
        .map(|mut s| (s.session.clone(), s.player.take()))
        .unwrap_or((None, None));
    bridge::set_fullscreen(false);
    bridge::stop();
    app.set_show_player(false);
    app.set_show_diagnostic(false);
    app.set_player_fullscreen(false);
    app.set_player_error("".into());
    app.set_player_cue("".into());
    app.set_player_has_cue_image(false);
    app.set_show_skip(false);
    app.set_show_thumb(false);
    app.set_thumb_has_image(false);
    app.set_show_mini(false);
    set_subtitle_loading(app, None);
    if let (Some(session), Some(player)) = (session, player) {
        if player.offline {
            if let Ok(mut s) = state.lock() {
                if let Some(entry) = s
                    .downloads
                    .iter_mut()
                    .find(|entry| entry.item_id == player.item_id)
                {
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

/// Música minimiza para o mini player. Vídeo sai do player.
fn minimize_or_stop_player(app: &AppWindow, state: &Shared) {
    let audio = state
        .lock()
        .ok()
        .and_then(|s| s.player.as_ref().map(|player| player.audio_only))
        .unwrap_or(false);
    if audio {
        bridge::set_fullscreen(false);
        app.set_player_fullscreen(false);
        app.set_show_diagnostic(false);
        app.set_show_player(false);
        extras_ui::apply_queue(app, state);
    } else {
        stop_playback(app, state);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BackAction {
    CloseSheet,
    CloseDevices,
    CloseQueue,
    ClosePhoto,
    CloseBrowse,
    HidePlayerControls,
    ExitPlayer,
    CloseDetails,
    Navigate,
}

/// Ordem do voltar do Android. Com o player pausado e a interface
/// aberta, o primeiro voltar fecha só a interface e a reprodução
/// continua pausada. O voltar seguinte sai do player, minimizando
/// música e parando vídeo.
fn back_action(
    sheet_open: bool,
    diagnostic_open: bool,
    devices_open: bool,
    queue_open: bool,
    photo_open: bool,
    browse_open: bool,
    player_open: bool,
    player_controls_visible: bool,
    details_open: bool,
) -> BackAction {
    if sheet_open {
        BackAction::CloseSheet
    } else if diagnostic_open {
        BackAction::CloseSheet
    } else if devices_open {
        BackAction::CloseDevices
    } else if queue_open {
        BackAction::CloseQueue
    } else if photo_open {
        BackAction::ClosePhoto
    } else if browse_open {
        BackAction::CloseBrowse
    } else if player_open && player_controls_visible {
        BackAction::HidePlayerControls
    } else if player_open {
        BackAction::ExitPlayer
    } else if details_open {
        BackAction::CloseDetails
    } else {
        BackAction::Navigate
    }
}

/// Polling do motor e das telas vivas: posição, buffer, legenda de
/// texto e imagem, troca de faixa pendente, segmento, fim de faixa,
/// mini player, foto automática, tailnet, SyncPlay e relatório.
fn player_tick(app: &AppWindow, state: &Shared, weak: &slint::Weak<AppWindow>) {
    tailnet_ui::poll_tailnet(weak, state, false);
    extras_ui::syncplay_poll(app, state);
    let photo_due = app.get_show_photo()
        && state
            .lock()
            .ok()
            .and_then(|s| {
                s.photo.as_ref().map(|photo| {
                    photo.playing && photo.last_step.elapsed() >= std::time::Duration::from_secs(4)
                })
            })
            .unwrap_or(false);
    if photo_due {
        extras_ui::photo_step(weak.clone(), state.clone(), 1);
    }

    let (lang, session, style, mut player) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.subtitle_style,
                s.player.clone(),
            )
        })
        .unwrap_or((Lang::Pt, None, extras_ui::SubtitleStyle::default(), None));
    let Some(player_ref) = player.as_mut() else {
        return;
    };

    if player_ref.demo {
        if player_ref.playing {
            player_ref.position_ms += 500;
        }
    } else {
        let position = bridge::position_ms();
        if position > 0 || bridge::ended() {
            player_ref.position_ms = position;
        }
        let duration = bridge::duration_ms();
        if duration > 0 {
            player_ref.duration_ms = duration;
        }
        player_ref.playing = bridge::is_playing();
        let error = bridge::error();
        if !error.is_empty()
            && !player_ref.proxy_fallback_tried
            && !player_ref.offline
            && !player_ref.stream_url.is_empty()
            && tailnet_ui::proxy_url().is_some()
        {
            // Player pela tailnet falhou: uma tentativa direta na
            // mesma posição, declarada na tela.
            player_ref.proxy_fallback_tried = true;
            let snapshot = Some(player_ref.clone());
            let snapshot_item_id = player_ref.item_id.clone();
            if let Ok(mut s) = state.lock() {
                if s.player
                    .as_ref()
                    .map(|current| current.item_id == snapshot_item_id)
                    .unwrap_or(false)
                {
                    s.player = snapshot;
                }
            }
            bridge::set_proxy("", "", "");
            let selected = player_ref.subtitle_index.and_then(|index| {
                player_ref
                    .subtitle_streams
                    .iter()
                    .find(|stream| stream.index == index)
            });
            if player_ref.audio_only {
                bridge::play_audio(&player_ref.stream_url, player_ref.position_ms);
            } else {
                bridge::play_labeled(
                    &player_ref.stream_url,
                    &player_ref.subtitle_url,
                    &player_ref.subtitle_mime,
                    player_ref.position_ms,
                    selected
                        .map(|stream| stream.label())
                        .as_deref()
                        .unwrap_or(""),
                    selected
                        .and_then(|stream| stream.language.as_deref())
                        .unwrap_or(""),
                );
            }
            if (player_ref.speed - 1.0).abs() > 0.01 {
                bridge::set_speed(player_ref.speed);
            }
            if !player_ref.playing {
                bridge::pause();
            }
            app.set_player_error("".into());
            extras_ui::notice(
                app,
                state,
                extras_ui::tr3(
                    lang,
                    "A rota pela tailnet falhou no player, tentando direto.",
                    "The tailnet route failed in the player, trying direct.",
                    "La ruta por la tailnet falló en el reproductor, probando directo.",
                )
                .into(),
            );
            return;
        }
        if player_ref.playing {
            app.set_player_error("".into());
        } else if !error.is_empty() {
            app.set_player_error(format!("{}: {}", tr(lang, "error_playback"), error).into());
        }

        // Legenda atual, texto e imagem. Atraso positivo de faixa
        // embutida segura a cue pelo tempo pedido. Externa já vem
        // deslocada no arquivo local. Burn-in não tem cue separada.
        let raw_text = bridge::cue_text();
        let raw_version = bridge::cue_image_version();
        let image_changed = raw_version != player_ref.last_raw_cue_image_version;
        let raw_image = if image_changed {
            let path = bridge::cue_image_path();
            if path.is_empty() {
                None
            } else {
                std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| decode_image(&bytes))
            }
        } else {
            None
        };
        let cue_changed = raw_text != player_ref.last_raw_cue || image_changed;
        if cue_changed {
            player_ref.last_raw_cue = raw_text.clone();
            player_ref.last_raw_cue_image_version = raw_version;
            player_ref.cue_image_version = raw_version;
        }
        let selected_stream = player_ref.subtitle_index.and_then(|index| {
            player_ref
                .subtitle_streams
                .iter()
                .find(|stream| stream.index == index)
        });
        let embedded = selected_stream
            .map(|stream| !stream_is_external(stream) && !stream_is_encode(stream))
            .unwrap_or(false);
        if embedded && style.delay_ms > 0 {
            if cue_changed {
                player_ref.delayed_cues.push_back((
                    player_ref.position_ms + style.delay_ms,
                    raw_text,
                    raw_image,
                ));
                while player_ref.delayed_cues.len() > 24 {
                    player_ref.delayed_cues.pop_front();
                }
            }
            let mut due: Option<(String, Option<Pixels>)> = None;
            while player_ref
                .delayed_cues
                .front()
                .map(|(at, _, _)| *at <= player_ref.position_ms)
                .unwrap_or(false)
            {
                if let Some((_, text, image)) = player_ref.delayed_cues.pop_front() {
                    due = Some((text, image));
                }
            }
            if let Some((text, image)) = due {
                app.set_player_cue(text.into());
                match image {
                    Some(pixels) => {
                        app.set_player_cue_image(Image::from_rgba8(pixels));
                        app.set_player_has_cue_image(true);
                    }
                    None => app.set_player_has_cue_image(false),
                }
            }
        } else if cue_changed {
            player_ref.delayed_cues.clear();
            app.set_player_cue(raw_text.into());
            match raw_image {
                Some(pixels) => {
                    app.set_player_cue_image(Image::from_rgba8(pixels));
                    app.set_player_has_cue_image(true);
                }
                None => app.set_player_has_cue_image(false),
            }
        }

        // Troca de faixa embutida pendente: aplica só pelo
        // TrackSelection quando o grupo aparece e confirma pela
        // lista de faixas do motor, sem renegociar o stream.
        if let Some(since) = player_ref.pending_audio_since {
            let group = player_ref.pending_audio_group.or_else(|| {
                player_ref
                    .audio_index
                    .and_then(|index| audio_group_for(&player_ref.audio_streams, index))
            });
            let confirmed = group
                .and_then(|group| {
                    engine_groups("audio")
                        .get(group as usize)
                        .map(|entry| entry["selected"].as_bool().unwrap_or(false))
                })
                .unwrap_or(false);
            if confirmed || since.elapsed() > std::time::Duration::from_secs(8) {
                player_ref.pending_audio_group = None;
                player_ref.pending_audio_since = None;
            } else if let Some(group) = group {
                player_ref.pending_audio_group = Some(group);
                bridge::select_audio(group);
            }
        }
        if let Some(since) = player_ref.pending_subtitle_since {
            let sidecar = player_ref.sidecar_index.and_then(|index| {
                player_ref
                    .subtitle_streams
                    .iter()
                    .find(|stream| stream.index == index)
            });
            let group = player_ref.pending_subtitle_group.or_else(|| {
                player_ref.subtitle_index.and_then(|index| {
                    embedded_group_for(&player_ref.subtitle_streams, index, sidecar)
                })
            });
            let groups = engine_groups("subtitle");
            let confirmed = match group {
                Some(-1) => {
                    !groups.is_empty()
                        && !groups
                            .iter()
                            .any(|entry| entry["selected"].as_bool().unwrap_or(false))
                }
                Some(group) => groups
                    .get(group as usize)
                    .map(|entry| entry["selected"].as_bool().unwrap_or(false))
                    .unwrap_or(false),
                None => false,
            };
            if confirmed || since.elapsed() > std::time::Duration::from_secs(8) {
                player_ref.pending_subtitle_group = None;
                player_ref.pending_subtitle_since = None;
                set_subtitle_loading(app, None);
            } else if let Some(group) = group {
                player_ref.pending_subtitle_group = Some(group);
                bridge::select_subtitle(group);
            }
        }

        let buffered = bridge::buffered_ms();
        player_ref.buffered_ms = buffered;
        if player_ref.duration_ms > 0 {
            app.set_player_buffered(
                (buffered as f32 / player_ref.duration_ms as f32).clamp(0.0, 1.0),
            );
        }
        app.set_player_buffering(
            !player_ref.playing
                && error.is_empty()
                && player_ref.position_ms == 0
                && !bridge::ended(),
        );

        if bridge::ended() && !player_ref.ended_handled {
            player_ref.ended_handled = true;
            player_ref.playing = false;
            let snapshot_item_id = player_ref.item_id.clone();
            let is_episode = player_ref
                .diagnostic_item
                .item_type
                .eq_ignore_ascii_case("Episode");
            let (queue_matches, queue_advances, autoplay) = state
                .lock()
                .map(|mut s| {
                    let queue_matches = !s.queue.is_empty()
                        && s.queue
                            .current()
                            .map(|item| item.id == snapshot_item_id)
                            .unwrap_or(false);
                    let queue_has_next = s.queue.current_index() + 1 < s.queue.items().len();
                    // Repetir uma ou tudo continua mandando pela fila.
                    let queue_advances =
                        queue_matches && (queue_has_next || s.queue.repeat != RepeatMode::Off);
                    let autoplay = s.prefs.autoplay_next
                        && is_episode
                        && !player_ref.offline
                        && !player_ref.demo
                        && !player_ref.audio_only
                        && !player_ref.autoplay_started
                        && !queue_advances;
                    if autoplay {
                        player_ref.autoplay_started = true;
                    }
                    if s.player
                        .as_ref()
                        .map(|current| current.item_id == snapshot_item_id)
                        .unwrap_or(false)
                    {
                        s.player = Some(player_ref.clone());
                    }
                    (queue_matches, queue_advances, autoplay)
                })
                .unwrap_or((false, false, false));
            app.set_player_playing(false);
            app.set_player_controls(true);
            if app.get_show_diagnostic() {
                apply_diagnostic(app, state);
            }
            if queue_advances {
                extras_ui::queue_advance_ended(weak.clone(), state.clone());
            } else if autoplay {
                if let Some(session) = session.clone() {
                    autoplay_next_episode(
                        weak.clone(),
                        state.clone(),
                        snapshot_item_id,
                        session,
                        lang,
                    );
                }
            } else if queue_matches {
                extras_ui::queue_advance_ended(weak.clone(), state.clone());
            }
            return;
        }
    }

    if player_ref.duration_ms > 0 {
        app.set_player_progress(
            (player_ref.position_ms as f32 / player_ref.duration_ms as f32).clamp(0.0, 1.0),
        );
    }
    app.set_player_position(fmt_time(player_ref.position_ms).into());
    app.set_player_duration(fmt_time(player_ref.duration_ms).into());
    app.set_player_playing(player_ref.playing);
    if std::time::Instant::now() > player_ref.controls_until
        && player_ref.playing
        && app.get_player_focus() != 4
        && app.get_player_seek_preview() < 0.0
    {
        app.set_player_controls(false);
        app.set_show_thumb(false);
    }
    extras_ui::update_skip_button(app, state);

    // Mini player acompanha sem reconstruir a fila a cada relógio.
    let show_mini = player_ref.audio_only && !app.get_show_player();
    app.set_show_mini(show_mini);
    if show_mini {
        app.set_mini_title(player_ref.title.clone().into());
        app.set_mini_subtitle(player_ref.subtitle.clone().into());
        app.set_mini_playing(player_ref.playing);
        app.set_mini_progress(if player_ref.duration_ms > 0 {
            (player_ref.position_ms as f32 / player_ref.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        });
    }

    let report_due = player_ref.last_report.elapsed() > std::time::Duration::from_secs(10);
    if report_due {
        player_ref.last_report = std::time::Instant::now();
    }
    let snapshot = Some(player_ref.clone());
    let snapshot_item_id = player_ref.item_id.clone();
    if let Ok(mut s) = state.lock() {
        if s.player
            .as_ref()
            .map(|current| current.item_id == snapshot_item_id)
            .unwrap_or(false)
        {
            s.player = snapshot.clone();
        }
    }
    if app.get_show_diagnostic() {
        apply_diagnostic(app, state);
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
        Some(index) => item
            .media_sources
            .first()
            .and_then(|source| {
                source
                    .media_streams
                    .iter()
                    .find(|stream| stream.index == index)
            })
            .map(|stream| subtitle_stream_label(lang, stream))
            .or_else(|| {
                subtitles
                    .iter()
                    .find(|(i, _)| *i == index)
                    .map(|(_, label)| label.clone())
            })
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
        .cast()
        .iter()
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
    app.set_similar(model_cards(&details.similar_cards));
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
        similar_cards: Vec::new(),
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
        app.set_similar(ModelRc::new(VecModel::from(Vec::<Card>::new())));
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
                let similar_target = item.clone();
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
                            if previous.item.id == next.item.id {
                                next.similar_cards = previous.similar_cards;
                            }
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
                // Fotos do elenco em paralelo de verdade: uma thread
                // por pessoa e cada foto entra quando chega. Antes era
                // uma thread só baixando até 20 em sequência e a tela
                // só recebia foto depois da última, a demora relatada.
                for (index, person) in people
                    .iter()
                    .take(rustfin_core::model::CAST_LIMIT)
                    .enumerate()
                {
                    let Some(tag) = person.primary_image_tag.clone() else {
                        continue;
                    };
                    let weak_cast = weak_item.clone();
                    let state_cast = state_item.clone();
                    let session_cast = session_item.clone();
                    let person_id = person.id.clone();
                    std::thread::spawn(move || {
                        let client = client_for(&session_cast);
                        let transport = HttpTransport::with_timeout(8);
                        let url = client.image_url(&person_id, "Primary", 160, Some(&tag));
                        let Some(image) = transport.image_cached(&url) else {
                            return;
                        };
                        let _ = slint::invoke_from_event_loop(move || {
                            if !details_current(&state_cast, generation) {
                                return;
                            }
                            if let Some(app) = weak_cast.upgrade() {
                                let model = app.get_cast();
                                if let Some(mut card) = model.row_data(index) {
                                    card.image = Image::from_rgba8(image);
                                    card.has_image = true;
                                    model.set_row_data(index, card);
                                }
                            }
                        });
                    });
                }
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
                // Títulos parecidos por trás, sem prender os detalhes:
                // candidatos de filmes e séries, regra do núcleo e
                // capas em paralelo. Resultado de outro item, aberto
                // depois, é descartado pela geração e pelo id.
                if similar_target.item_type.eq_ignore_ascii_case("Movie")
                    || similar_target.item_type.eq_ignore_ascii_case("Series")
                {
                    let weak_similar = weak_item.clone();
                    let state_similar = state_item.clone();
                    let session_similar = session_item.clone();
                    std::thread::spawn(move || {
                        let mut client = client_for(&session_similar);
                        client.set_transport(HttpTransport::with_timeout(8));
                        let Ok(candidates) = client.all_titles(300) else {
                            return;
                        };
                        let similar = similar_items(&similar_target, &candidates, 12);
                        if similar.is_empty() || !details_current(&state_similar, generation) {
                            return;
                        }
                        let transport = HttpTransport::with_timeout(8);
                        let mut cards = cards_without_images(lang, &similar, false, 5);
                        fill_images(&client, &transport, &similar, &mut cards, "Primary", 300);
                        let target_id = similar_target.id.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if !details_current(&state_similar, generation) {
                                return;
                            }
                            if let Ok(mut s) = state_similar.lock() {
                                match &mut s.details {
                                    Some(details) if details.item.id == target_id => {
                                        details.similar_cards = cards.clone();
                                    }
                                    _ => return,
                                }
                            }
                            if let Some(app) = weak_similar.upgrade() {
                                app.set_similar(model_cards(&cards));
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
        1 => tr(lang, "audio").to_string(),
        2 => tr(lang, "subtitles").to_string(),
        3 | 10 => tr(lang, "quality").to_string(),
        5 => tr(lang, "remote_subtitles").to_string(),
        6 => extras_ui::tr3(
            lang,
            "Tamanho da legenda",
            "Subtitle size",
            "Tamaño del subtítulo",
        )
        .to_string(),
        7 => extras_ui::tr3(
            lang,
            "Cor da legenda",
            "Subtitle color",
            "Color del subtítulo",
        )
        .to_string(),
        8 => extras_ui::tr3(
            lang,
            "Atraso da legenda",
            "Subtitle delay",
            "Retraso del subtítulo",
        )
        .to_string(),
        11 => tr(lang, "default_audio").to_string(),
        12 => tr(lang, "default_subtitles").to_string(),
        _ => tr(lang, "speed").to_string(),
    };

    if kind == 5 {
        if let Ok(s) = state.lock() {
            for subtitle in &s.remote_subs {
                options.push(OptionRow {
                    label: subtitle.label().into(),
                    selected: false,
                });
            }
        }
    } else if kind == 6 || kind == 7 || kind == 8 {
        let style = state.lock().map(|s| s.subtitle_style).unwrap_or_default();
        if kind == 6 {
            for scale in extras_ui::SUBTITLE_SCALES {
                options.push(OptionRow {
                    label: format!("{}%", (scale * 100.0).round() as i64).into(),
                    selected: (scale - style.scale).abs() < 0.01,
                });
            }
        } else if kind == 7 {
            for color in 0..extras_ui::SUBTITLE_COLORS.len() {
                let candidate = extras_ui::SubtitleStyle { color, ..style };
                options.push(OptionRow {
                    label: candidate.color_label(lang).into(),
                    selected: color == style.color,
                });
            }
        } else {
            for delay_ms in extras_ui::SUBTITLE_DELAYS_MS {
                let candidate = extras_ui::SubtitleStyle { delay_ms, ..style };
                options.push(OptionRow {
                    label: candidate.delay_label(lang).into(),
                    selected: delay_ms == style.delay_ms,
                });
            }
        }
    } else if in_player && (kind == 1 || kind == 2) {
        // Faixas pré-carregadas do PlaybackInfo: o painel abre na
        // hora, sem esperar o motor enumerar o arquivo. Offline sem
        // negociação cai para os grupos reais do motor.
        let player = state.lock().ok().and_then(|s| s.player.clone());
        if let Some(player) = player {
            if kind == 1 {
                if player.audio_streams.is_empty() {
                    for group in engine_groups("audio") {
                        options.push(OptionRow {
                            label: group["label"].as_str().unwrap_or("").into(),
                            selected: group["selected"].as_bool().unwrap_or(false),
                        });
                    }
                } else {
                    for stream in &player.audio_streams {
                        options.push(OptionRow {
                            label: stream.label().into(),
                            selected: player.audio_index == Some(stream.index),
                        });
                    }
                }
            } else {
                options.push(OptionRow {
                    label: tr(lang, "subtitle_none").into(),
                    selected: player.subtitle_index.is_none(),
                });
                if player.subtitle_streams.is_empty() {
                    for group in engine_groups("subtitle") {
                        options.push(OptionRow {
                            label: group["label"].as_str().unwrap_or("").into(),
                            selected: group["selected"].as_bool().unwrap_or(false),
                        });
                    }
                } else {
                    for stream in &player.subtitle_streams {
                        options.push(OptionRow {
                            label: subtitle_stream_label(lang, stream).into(),
                            selected: player.subtitle_index == Some(stream.index),
                        });
                    }
                }
                if !player.offline {
                    options.push(OptionRow {
                        label: tr(lang, "search_remote_subtitles").into(),
                        selected: false,
                    });
                    options.push(OptionRow {
                        label: if player.subtitle_refreshing {
                            extras_ui::tr3(
                                lang,
                                "Atualizando arquivos de legenda...",
                                "Refreshing subtitle files...",
                                "Actualizando archivos de subtítulos...",
                            )
                            .to_string()
                            .into()
                        } else {
                            refresh_subtitles_label(lang).into()
                        },
                        selected: player.subtitle_refreshing,
                    });
                }
                options.push(OptionRow {
                    label: extras_ui::tr3(
                        lang,
                        "Tamanho da legenda",
                        "Subtitle size",
                        "Tamaño del subtítulo",
                    )
                    .into(),
                    selected: false,
                });
                options.push(OptionRow {
                    label: extras_ui::tr3(
                        lang,
                        "Cor da legenda",
                        "Subtitle color",
                        "Color del subtítulo",
                    )
                    .into(),
                    selected: false,
                });
                options.push(OptionRow {
                    label: extras_ui::tr3(
                        lang,
                        "Atraso da legenda",
                        "Subtitle delay",
                        "Retraso del subtítulo",
                    )
                    .into(),
                    selected: false,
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
                if let Some(source) = details.item.media_sources.first() {
                    for stream in source.streams_of("Subtitle") {
                        options.push(OptionRow {
                            label: subtitle_stream_label(lang, stream).into(),
                            selected: details.subtitle_index == Some(stream.index),
                        });
                    }
                }
                options.push(OptionRow {
                    label: tr(lang, "search_remote_subtitles").into(),
                    selected: false,
                });
                options.push(OptionRow {
                    label: refresh_subtitles_label(lang).into(),
                    selected: false,
                });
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
                .and_then(|s| s.player.as_ref().map(|player| player.quality))
                .unwrap_or(0)
        };
        for index in QUALITY_ORDER {
            options.push(OptionRow {
                label: quality_label(lang, index).into(),
                selected: index == selected,
            });
        }
    } else {
        let selected = state
            .lock()
            .ok()
            .and_then(|s| s.player.as_ref().map(|player| player.speed))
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

/// Troca a legenda externa pelo arquivo local pré-carregado, na
/// mesma URL de stream e na mesma posição. Não renegocia com o
/// servidor, só o motor recarrega o item com o arquivo lateral novo.
fn swap_external_subtitle(
    app: &AppWindow,
    state: &Shared,
    stream: &MediaStream,
    subtitle_url: String,
) {
    let (lang, player) = state
        .lock()
        .map(|s| (s.lang, s.player.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(player) = player else { return };
    let position = bridge::position_ms().max(player.position_ms);
    if let Ok(mut s) = state.lock() {
        if let Some(current) = &mut s.player {
            current.subtitle_index = Some(stream.index);
            current.subtitle_url = subtitle_url.clone();
            current.subtitle_mime = "text/vtt".into();
            current.sidecar_index = Some(stream.index);
            current.pending_subtitle_group = None;
            current.pending_subtitle_since = None;
            current.position_ms = position;
            current.delayed_cues.clear();
            current.last_raw_cue.clear();
        }
    }
    app.set_player_cue("".into());
    app.set_player_has_cue_image(false);
    bridge::play_labeled(
        &player.stream_url,
        &subtitle_url,
        "text/vtt",
        position,
        &stream.label(),
        stream.language.as_deref().unwrap_or(""),
    );
    if (player.speed - 1.0).abs() > 0.01 {
        bridge::set_speed(player.speed);
    }
    if !player.playing {
        bridge::pause();
    }
    set_subtitle_loading(app, None);
    extras_ui::notice(
        app,
        state,
        match lang {
            Lang::Pt => format!("Legenda selecionada: {}", stream.label()),
            Lang::En => format!("Subtitle selected: {}", stream.label()),
            Lang::Es => format!("Subtítulo seleccionado: {}", stream.label()),
        },
    );
}

fn switch_player_subtitle(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    choice: Option<MediaStream>,
) {
    let Some(app) = weak.upgrade() else { return };
    let (lang, session, player, style) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.player.clone(),
                s.subtitle_style,
            )
        })
        .unwrap_or((Lang::Pt, None, None, extras_ui::SubtitleStyle::default()));
    let Some(player) = player else { return };
    let Some(stream) = choice else {
        if let Ok(mut s) = state.lock() {
            if let Some(current) = &mut s.player {
                current.subtitle_index = None;
                current.pending_subtitle_group = Some(-1);
                current.pending_subtitle_since = Some(std::time::Instant::now());
                current.delayed_cues.clear();
                current.last_raw_cue.clear();
            }
        }
        bridge::select_subtitle(-1);
        app.set_player_cue("".into());
        app.set_player_has_cue_image(false);
        set_subtitle_loading(&app, None);
        extras_ui::notice(&app, &state, tr(lang, "subtitle_none").into());
        return;
    };

    if stream_is_encode(&stream) {
        extras_ui::notice(
            &app,
            &state,
            format!("{} · {}", stream.label(), burn_in_label(lang)),
        );
        start_playback_request(
            weak,
            state,
            player.item_id.clone(),
            PlaybackRequest {
                start_ms: Some(bridge::position_ms().max(player.position_ms)),
                audio_choice: Some(player.audio_index),
                subtitle_choice: Some(Some(stream.index)),
                quality: Some(player.quality),
                from_queue: false,
                start_paused: !player.playing,
            },
        );
        return;
    }

    if stream_is_external(&stream) {
        set_subtitle_loading(&app, Some(subtitle_loading_text(lang, &stream)));
        if let Some(path) = player.subtitle_files.get(&stream.index).cloned() {
            // Arquivo pré-carregado pode ser de outro atraso. O nome
            // guarda o atraso, então só usa se bater com o atual.
            if path.ends_with(&format!("-{}-{}.vtt", stream.index, style.delay_ms)) {
                swap_external_subtitle(&app, &state, &stream, format!("file://{path}"));
                return;
            }
        }
        let Some(session) = session else { return };
        let generation = state
            .lock()
            .map(|mut s| {
                s.subtitle_refresh_generation += 1;
                if let Some(current) = &mut s.player {
                    current.subtitle_index = Some(stream.index);
                }
                s.subtitle_refresh_generation
            })
            .unwrap_or(0);
        let item_id = player.item_id.clone();
        let source = MediaSource {
            id: player.media_source_id.clone(),
            ..Default::default()
        };
        std::thread::spawn(move || {
            let client = client_for(&session);
            let transport = HttpTransport::with_timeout(10);
            let local = download_subtitle_file(
                &client,
                &transport,
                &item_id,
                &source,
                &stream,
                style.delay_ms,
            );
            let subtitle_url = match &local {
                Some(path) => format!("file://{path}"),
                None => client.subtitle_url_for_stream(&item_id, &source, &stream),
            };
            let _ = slint::invoke_from_event_loop(move || {
                let current_generation = state
                    .lock()
                    .map(|s| s.subtitle_refresh_generation)
                    .unwrap_or(0);
                if current_generation != generation {
                    return;
                }
                if let Some(path) = local {
                    if let Ok(mut s) = state.lock() {
                        if let Some(current) = &mut s.player {
                            if current.item_id == item_id {
                                current.subtitle_files.insert(stream.index, path);
                            }
                        }
                    }
                }
                if let Some(app) = weak.upgrade() {
                    swap_external_subtitle(&app, &state, &stream, subtitle_url);
                }
            });
        });
        return;
    }

    // Embutida em direct play: só TrackSelection do Media3, sem
    // renegociar stream, sem reiniciar o filme. A seleção entra na
    // tela na hora e o relógio confirma o grupo no motor.
    let sidecar = player.sidecar_index.and_then(|index| {
        player
            .subtitle_streams
            .iter()
            .find(|candidate| candidate.index == index)
    });
    let group = embedded_group_for(&player.subtitle_streams, stream.index, sidecar);
    if let Ok(mut s) = state.lock() {
        if let Some(current) = &mut s.player {
            current.subtitle_index = Some(stream.index);
            current.pending_subtitle_group = group;
            current.pending_subtitle_since = Some(std::time::Instant::now());
            current.delayed_cues.clear();
            current.last_raw_cue.clear();
        }
    }
    app.set_player_cue("".into());
    app.set_player_has_cue_image(false);
    set_subtitle_loading(&app, Some(subtitle_loading_text(lang, &stream)));
    if let Some(group) = group {
        bridge::select_subtitle(group);
    }
}

fn switch_player_audio(app: &AppWindow, state: &Shared, stream: &MediaStream) {
    let lang = lang_of(state);
    let player = state.lock().ok().and_then(|s| s.player.clone());
    let Some(player) = player else { return };
    let group = audio_group_for(&player.audio_streams, stream.index);
    if let Ok(mut s) = state.lock() {
        if let Some(current) = &mut s.player {
            current.audio_index = Some(stream.index);
            current.pending_audio_group = group;
            current.pending_audio_since = Some(std::time::Instant::now());
        }
    }
    if let Some(group) = group {
        bridge::select_audio(group);
    }
    extras_ui::notice(
        app,
        state,
        match lang {
            Lang::Pt => format!("Áudio selecionado: {}", stream.label()),
            Lang::En => format!("Audio selected: {}", stream.label()),
            Lang::Es => format!("Audio seleccionado: {}", stream.label()),
        },
    );
}

fn apply_subtitle_style_change(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    kind: i32,
    index: usize,
) {
    let Some(app) = weak.upgrade() else { return };
    let (lang, session, player, mut style) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.player.clone(),
                s.subtitle_style,
            )
        })
        .unwrap_or((Lang::Pt, None, None, extras_ui::SubtitleStyle::default()));
    match kind {
        6 => {
            if let Some(scale) = extras_ui::SUBTITLE_SCALES.get(index) {
                style.scale = *scale;
            }
        }
        7 => style.color = index.min(extras_ui::SUBTITLE_COLORS.len() - 1),
        _ => {
            if let Some(delay) = extras_ui::SUBTITLE_DELAYS_MS.get(index) {
                style.delay_ms = *delay;
            }
        }
    }
    style = style.sanitized();
    if let Ok(mut s) = state.lock() {
        s.subtitle_style = style;
    }
    extras_ui::save_subtitle_style(&style);
    extras_ui::apply_subtitle_style(&app, &state);
    if kind != 8 {
        return;
    }
    let Some(player) = player else { return };
    let Some(stream) = player.subtitle_index.and_then(|index| {
        player
            .subtitle_streams
            .iter()
            .find(|stream| stream.index == index)
            .cloned()
    }) else {
        return;
    };
    if stream_is_encode(&stream) {
        extras_ui::notice(
            &app,
            &state,
            extras_ui::tr3(
                lang,
                "Legenda queimada no vídeo não aceita atraso separado.",
                "Burned in subtitles cannot be delayed separately.",
                "Los subtítulos quemados no aceptan retraso separado.",
            )
            .into(),
        );
        return;
    }
    if stream_is_external(&stream) {
        // Arquivo local deslocado de novo, mesma URL de stream.
        set_subtitle_loading(&app, Some(subtitle_loading_text(lang, &stream)));
        let Some(session) = session else { return };
        let item_id = player.item_id.clone();
        let source = MediaSource {
            id: player.media_source_id.clone(),
            ..Default::default()
        };
        std::thread::spawn(move || {
            let client = client_for(&session);
            let transport = HttpTransport::with_timeout(10);
            let local = download_subtitle_file(
                &client,
                &transport,
                &item_id,
                &source,
                &stream,
                style.delay_ms,
            );
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak.upgrade() {
                    match local {
                        Some(path) => {
                            if let Ok(mut s) = state.lock() {
                                if let Some(current) = &mut s.player {
                                    if current.item_id == item_id {
                                        current.subtitle_files.insert(stream.index, path.clone());
                                    }
                                }
                            }
                            swap_external_subtitle(&app, &state, &stream, format!("file://{path}"));
                        }
                        None => set_subtitle_loading(&app, None),
                    }
                }
            });
        });
    } else if style.delay_ms < 0 {
        extras_ui::notice(
            &app,
            &state,
            extras_ui::tr3(
                lang,
                "Atraso negativo de legenda embutida não é possível sem renegociar o stream. O valor fica guardado para legenda externa.",
                "Negative delay for embedded subtitles is not possible without renegotiating the stream. The value stays saved for external subtitles.",
                "El retraso negativo en subtítulos incrustados no es posible sin renegociar el stream. El valor queda guardado para subtítulos externos.",
            )
            .into(),
        );
    }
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
        5 => extras_ui::download_remote_subtitle(weak, state, index),
        6 | 7 | 8 => apply_subtitle_style_change(weak, state, kind, index),
        1 if in_player => {
            let player = state.lock().ok().and_then(|s| s.player.clone());
            if let Some(player) = player {
                if player.audio_streams.is_empty() {
                    bridge::select_audio(index as i32);
                } else if let Some(stream) = player.audio_streams.get(index).cloned() {
                    switch_player_audio(&app, &state, &stream);
                }
            }
        }
        2 if in_player => {
            let player = state.lock().ok().and_then(|s| s.player.clone());
            let Some(player) = player else { return };
            if player.subtitle_streams.is_empty() {
                // Offline: grupos do motor e estilo no fim da lista.
                let groups = engine_groups("subtitle").len();
                if index == 0 {
                    bridge::select_subtitle(-1);
                    app.set_player_cue("".into());
                    app.set_player_has_cue_image(false);
                } else if index <= groups {
                    bridge::select_subtitle((index - 1) as i32);
                    set_subtitle_loading(
                        &app,
                        Some(
                            extras_ui::tr3(
                                lang_of(&state),
                                "Legenda selecionada, carregando.",
                                "Subtitle selected, loading.",
                                "Subtítulo seleccionado, cargando.",
                            )
                            .into(),
                        ),
                    );
                    if let Ok(mut s) = state.lock() {
                        if let Some(current) = &mut s.player {
                            current.pending_subtitle_group = Some((index - 1) as i32);
                            current.pending_subtitle_since = Some(std::time::Instant::now());
                        }
                    }
                } else {
                    let style_kind = 6 + (index - groups - 1) as i32;
                    if (6..=8).contains(&style_kind) {
                        open_sheet(&app, &state, style_kind);
                    }
                }
                return;
            }
            let track_count = player.subtitle_streams.len();
            if index == 0 {
                switch_player_subtitle(weak, state, None);
            } else if index <= track_count {
                let stream = player.subtitle_streams[index - 1].clone();
                switch_player_subtitle(weak, state, Some(stream));
            } else {
                match index - track_count - 1 {
                    0 => extras_ui::search_remote_subtitles(weak, state, player.item_id.clone()),
                    1 => refresh_subtitle_tracks(weak, state, true, true),
                    action => {
                        let style_kind = 4 + action as i32;
                        if (6..=8).contains(&style_kind) {
                            open_sheet(&app, &state, style_kind);
                        }
                    }
                }
            }
        }
        1 | 2 => {
            let details = state.lock().ok().and_then(|s| s.details.clone());
            let Some(details) = details else { return };
            if kind == 2 {
                let track_count = details
                    .item
                    .media_sources
                    .first()
                    .map(|source| source.streams_of("Subtitle").len())
                    .unwrap_or(0);
                if index == track_count + 1 {
                    extras_ui::search_remote_subtitles(weak, state, details.item.id.clone());
                    return;
                }
                if index == track_count + 2 {
                    refresh_subtitle_tracks(weak, state, false, true);
                    return;
                }
            }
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
            let quality = QUALITY_ORDER[index.min(QUALITY_ORDER.len() - 1)];
            let player = state.lock().ok().and_then(|s| s.player.clone());
            if let Some(player) = player {
                // Qualidade renegocia, mas preserva áudio, legenda,
                // posição e pausa. Legenda externa volta pelo arquivo
                // local pré-carregado, embutida pelo TrackSelection.
                start_playback_request(
                    weak,
                    state,
                    player.item_id.clone(),
                    PlaybackRequest {
                        start_ms: Some(bridge::position_ms().max(player.position_ms)),
                        audio_choice: Some(player.audio_index),
                        subtitle_choice: Some(player.subtitle_index),
                        quality: Some(quality),
                        from_queue: false,
                        start_paused: !player.playing,
                    },
                );
            }
        }
        4 => {
            if let Some(speed) = SPEEDS.get(index) {
                bridge::set_speed(*speed);
                if let Ok(mut s) = state.lock() {
                    if let Some(player) = &mut s.player {
                        player.speed = *speed;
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
    app.set_autoplay_next(prefs.autoplay_next);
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
        let Some(url) = client.download_url(&item_id, source) else {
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
            if let Some(stream) = source
                .media_streams
                .iter()
                .find(|s| s.index == index && s.is_external_delivery())
            {
                let transport = HttpTransport::with_timeout(15);
                if let Some(bytes) =
                    transport.bytes(&client.subtitle_url_for_stream(&item_id, source, stream))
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
        tailnet_ui::sync_bridge_proxy();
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
            stream_url: format!("file://{}", path.display()),
            subtitle_url: subtitle_url.clone(),
            subtitle_mime: if subtitle_url.is_empty() {
                String::new()
            } else {
                "text/vtt".into()
            },
            sidecar_index: None,
            ..PlayerState::blank()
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
            .proxy(None)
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
            .proxy(None)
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
        similar_cards: vec![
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
            fake_card(
                "serie-2",
                "series",
                "Terra Quente",
                "2025".into(),
                3,
                0.0,
                false,
            ),
        ],
    }
}

fn fake_media_item(
    id: &str,
    name: &str,
    item_type: &str,
    artist: Option<&str>,
    album: Option<&str>,
    minutes: i64,
) -> Item {
    Item {
        id: id.into(),
        name: name.into(),
        item_type: item_type.into(),
        album: album.map(|value| value.to_string()),
        album_artist: artist.map(|value| value.to_string()),
        artists: artist
            .map(|value| vec![value.to_string()])
            .unwrap_or_default(),
        run_time_ticks: Some(minutes * 600_000_000),
        production_year: Some(2026),
        child_count: Some(12),
        ..Default::default()
    }
}

fn fake_audio_items() -> Vec<Item> {
    vec![
        fake_media_item(
            "faixa-1",
            "Maré de Agosto",
            "Audio",
            Some("Ana Ribeiro"),
            Some("Costa Norte"),
            4,
        ),
        fake_media_item(
            "faixa-2",
            "Rua de Pedra",
            "Audio",
            Some("Ana Ribeiro"),
            Some("Costa Norte"),
            3,
        ),
        fake_media_item(
            "faixa-3",
            "Noite Clara",
            "Audio",
            Some("João Prado"),
            Some("Sinal Aberto"),
            5,
        ),
        fake_media_item(
            "faixa-4",
            "Vento Sul",
            "Audio",
            Some("Marta Luz"),
            Some("Horizonte"),
            4,
        ),
    ]
}

fn apply_demo_browse(
    app: &AppWindow,
    state: &Shared,
    lang: Lang,
    kind: extras_ui::BrowseKind,
    items: Vec<Item>,
) {
    app.set_connected(true);
    let cards = cards_without_images(lang, &items, false, 1);
    if let Ok(mut s) = state.lock() {
        s.browse = Some(extras_ui::BrowseState {
            kind,
            parent_id: None,
            root_parent: None,
            title: String::new(),
            items,
            can_mix: false,
        });
        if let Some(browse) = &mut s.browse {
            browse.title = match kind {
                extras_ui::BrowseKind::Albums => tr(lang, "albums").into(),
                extras_ui::BrowseKind::Photos => tr(lang, "photos").into(),
                extras_ui::BrowseKind::Collections => tr(lang, "collections").into(),
                extras_ui::BrowseKind::Playlists => tr(lang, "playlists").into(),
                _ => tr(lang, "music").into(),
            };
        }
    }
    app.set_show_browse(true);
    app.set_browse_loading(false);
    app.set_browse_status("".into());
    app.set_browse_rows(ModelRc::new(VecModel::from(to_rows(&cards))));
    extras_ui::apply_browse(app, state);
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
        "player" | "player-connect" | "player-diagnostic" => {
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
                    diagnostic_item: fake_item(false),
                    diagnostic_source: Some(MediaSource {
                        container: Some("mkv".into()),
                        media_streams: vec![
                            MediaStream {
                                index: 0,
                                stream_type: "Video".into(),
                                codec: Some("hevc".into()),
                                height: Some(1080),
                                ..Default::default()
                            },
                            MediaStream {
                                index: 1,
                                stream_type: "Audio".into(),
                                codec: Some("eac3".into()),
                                language: Some("por".into()),
                                display_title: Some("Português · 5.1".into()),
                                ..Default::default()
                            },
                            MediaStream {
                                index: 2,
                                stream_type: "Subtitle".into(),
                                codec: Some("pgssub".into()),
                                language: Some("por".into()),
                                display_title: Some("Português · imagem".into()),
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    }),
                    buffered_ms: 4_620_000,
                    ..PlayerState::blank()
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
            if screen == "player" {
                if let Ok(mut s) = state.lock() {
                    if let Some(player) = &mut s.player {
                        player.position_ms = 62_000;
                        player.segments = vec![
                            MediaSegment {
                                id: "segmento-abertura".into(),
                                item_id: "filme-1".into(),
                                segment_type: "Intro".into(),
                                start_ticks: 300_000_000,
                                end_ticks: 1_050_000_000,
                            },
                            MediaSegment {
                                id: "segmento-creditos".into(),
                                item_id: "filme-1".into(),
                                segment_type: "Outro".into(),
                                start_ticks: 62_000_000_000,
                                end_ticks: 67_200_000_000,
                            },
                        ];
                        player.subtitle_streams = vec![
                            MediaStream {
                                index: 2,
                                stream_type: "Subtitle".into(),
                                codec: Some("pgssub".into()),
                                language: Some("por".into()),
                                display_title: Some("Português · imagem".into()),
                                delivery_method: Some("Embed".into()),
                                ..Default::default()
                            },
                            MediaStream {
                                index: 3,
                                stream_type: "Subtitle".into(),
                                codec: Some("subrip".into()),
                                language: Some("eng".into()),
                                display_title: Some("English".into()),
                                is_external: true,
                                delivery_method: Some("External".into()),
                                ..Default::default()
                            },
                            MediaStream {
                                index: 4,
                                stream_type: "Subtitle".into(),
                                codec: Some("dvdsub".into()),
                                language: Some("spa".into()),
                                display_title: Some("Español · imagem".into()),
                                delivery_method: Some("Encode".into()),
                                ..Default::default()
                            },
                        ];
                        player.audio_streams = vec![MediaStream {
                            index: 1,
                            stream_type: "Audio".into(),
                            codec: Some("eac3".into()),
                            language: Some("por".into()),
                            display_title: Some("Português · 5.1".into()),
                            ..Default::default()
                        }];
                    }
                }
                app.set_player_progress(62_000.0 / 6_720_000.0);
                app.set_player_position("1:02".into());
                app.set_show_skip(true);
                app.set_skip_label(tr(lang, "skip_intro").into());
                app.set_show_thumb(true);
                app.set_thumb_fraction(0.42);
                app.set_thumb_label("47:02".into());
                app.set_thumb_has_image(false);
                set_subtitle_loading(
                    app,
                    Some(subtitle_loading_text(
                        lang,
                        &MediaStream {
                            display_title: Some("Português · imagem".into()),
                            ..Default::default()
                        },
                    )),
                );
                apply_segment_marks(app, state);
            }
            if screen == "player-diagnostic" {
                apply_diagnostic(app, state);
                app.set_show_diagnostic(true);
            }
        }
        "music" => {
            let items = vec![
                fake_media_item(
                    "album-1",
                    "Costa Norte",
                    "MusicAlbum",
                    Some("Ana Ribeiro"),
                    None,
                    42,
                ),
                fake_media_item(
                    "album-2",
                    "Sinal Aberto",
                    "MusicAlbum",
                    Some("João Prado"),
                    None,
                    38,
                ),
                fake_media_item(
                    "album-3",
                    "Horizonte",
                    "MusicAlbum",
                    Some("Marta Luz"),
                    None,
                    45,
                ),
                fake_media_item(
                    "album-4",
                    "Cidade Baixa",
                    "MusicAlbum",
                    Some("Rui Costa"),
                    None,
                    36,
                ),
                fake_media_item(
                    "album-5",
                    "Maré de Agosto",
                    "MusicAlbum",
                    Some("Ana Ribeiro"),
                    None,
                    40,
                ),
                fake_media_item(
                    "album-6",
                    "Noite Clara",
                    "MusicAlbum",
                    Some("João Prado"),
                    None,
                    39,
                ),
            ];
            apply_demo_browse(app, state, lang, extras_ui::BrowseKind::Albums, items);
        }
        "photos" => {
            let items = (1..=12)
                .map(|index| {
                    fake_media_item(
                        &format!("foto-{index}"),
                        &format!("Foto {index}"),
                        "Photo",
                        None,
                        None,
                        0,
                    )
                })
                .collect();
            apply_demo_browse(app, state, lang, extras_ui::BrowseKind::Photos, items);
        }
        "collections" => {
            let items = vec![
                fake_media_item("colecao-1", "Marés do Cinema", "BoxSet", None, None, 0),
                fake_media_item("colecao-2", "Noites da Cidade", "BoxSet", None, None, 0),
                fake_media_item("colecao-3", "Estradas do Sul", "BoxSet", None, None, 0),
            ];
            apply_demo_browse(app, state, lang, extras_ui::BrowseKind::Collections, items);
        }
        "playlists" => {
            let items = vec![
                fake_media_item("playlist-1", "Para dirigir", "Playlist", None, None, 0),
                fake_media_item("playlist-2", "Fim de tarde", "Playlist", None, None, 0),
                fake_media_item("playlist-3", "Treino leve", "Playlist", None, None, 0),
            ];
            apply_demo_browse(app, state, lang, extras_ui::BrowseKind::Playlists, items);
        }
        "queue" | "music-player" => {
            app.set_connected(true);
            let items = fake_audio_items();
            if let Ok(mut s) = state.lock() {
                s.queue = PlayQueue::new(items, 0);
                s.player = Some(PlayerState {
                    item_id: "faixa-1".into(),
                    title: "Maré de Agosto".into(),
                    subtitle: "Ana Ribeiro · Costa Norte".into(),
                    duration_ms: 240_000,
                    position_ms: 72_000,
                    playing: false,
                    demo: true,
                    audio_only: true,
                    controls_until: std::time::Instant::now()
                        + std::time::Duration::from_secs(3600),
                    ..PlayerState::blank()
                });
            }
            if screen == "queue" {
                app.set_show_queue(true);
            } else {
                app.set_show_player(true);
                app.set_player_audio(true);
                app.set_player_title("Maré de Agosto".into());
                app.set_player_subtitle("Ana Ribeiro · Costa Norte".into());
                app.set_player_playing(false);
                app.set_player_progress(0.3);
                app.set_player_buffered(0.55);
                app.set_player_position("1:12".into());
                app.set_player_duration("4:00".into());
                app.set_player_controls(true);
            }
            extras_ui::apply_queue(app, state);
            if screen == "music-player" {
                app.set_show_mini(false);
            }
        }
        "devices" | "syncplay" => {
            app.set_connected(true);
            if let Ok(mut s) = state.lock() {
                s.devices.section = if screen == "syncplay" { 1 } else { 0 };
                s.devices.pending_item = Some(fake_item(false));
                s.devices.sessions = vec![
                    rustfin_core::RemoteSession {
                        id: "sessao-tv".into(),
                        client: Some("RustFin TV".into()),
                        device_name: Some("TV da sala".into()),
                        device_id: Some("tv-sala".into()),
                        supports_media_control: true,
                        supports_remote_control: true,
                        now_playing_item: Some(fake_item(false)),
                        play_state: Some(rustfin_core::PlayerState {
                            is_paused: false,
                            volume_level: Some(45),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    rustfin_core::RemoteSession {
                        id: "sessao-pc".into(),
                        client: Some("RustFin PC".into()),
                        device_name: Some("Computador".into()),
                        device_id: Some("pc".into()),
                        supports_media_control: true,
                        supports_remote_control: true,
                        ..Default::default()
                    },
                ];
                s.devices.groups = vec![
                    rustfin_core::SyncPlayGroup {
                        group_id: "grupo-1".into(),
                        group_name: "Cinema em casa".into(),
                        state: "Paused".into(),
                        participants: vec!["Convidado".into(), "Visita".into()],
                        ..Default::default()
                    },
                    rustfin_core::SyncPlayGroup {
                        group_id: "grupo-2".into(),
                        group_name: "Maratona".into(),
                        state: "Waiting".into(),
                        participants: vec!["Convidado".into()],
                        ..Default::default()
                    },
                ];
                s.devices.joined_group = Some("grupo-1".into());
            }
            app.set_show_devices(true);
            app.set_devices_status("".into());
            extras_ui::apply_devices(app, state);
        }
        "photo" => {
            app.set_connected(true);
            let items = (1..=8)
                .map(|index| {
                    fake_media_item(
                        &format!("foto-{index}"),
                        &format!("Foto {index}"),
                        "Photo",
                        None,
                        None,
                        0,
                    )
                })
                .collect::<Vec<_>>();
            if let Ok(mut s) = state.lock() {
                s.photo = Some(extras_ui::PhotoState {
                    items,
                    index: 2,
                    playing: false,
                    last_step: std::time::Instant::now(),
                });
            }
            app.set_show_photo(true);
            app.set_photo_title("Foto 3".into());
            app.set_photo_counter("3 / 8".into());
            app.set_photo_has_image(false);
        }
        "settings-tailnet" => {
            app.set_connected(true);
            app.set_tab(4);
            if let Ok(mut s) = state.lock() {
                s.session = Some(Session {
                    server_url: "http://192.168.0.10:8097".into(),
                    server_name: "Servidor da sala".into(),
                    server_id: "demo".into(),
                    user_id: "u1".into(),
                    user_name: "Convidado".into(),
                    ..Default::default()
                });
                s.tailnet.enabled = true;
                s.tailnet.status = Some(rustfin_tailnet::Status {
                    state: rustfin_tailnet::State::NeedsLogin,
                    enabled: true,
                    hostname: "rustfin-android".into(),
                    auth_url: Some("https://login.tailscale.com/a/demo".into()),
                    login_code: Some("demo".into()),
                    ..Default::default()
                });
            }
            apply_settings(app, state);
            extras_ui::apply_subtitle_style(app, state);
            tailnet_ui::apply_tailnet(app, state);
            app.set_server_label("Servidor da sala".into());
            app.set_user_label(
                tr(lang, "connected_as")
                    .replace("{user}", "Convidado")
                    .into(),
            );
        }
        "subtitle-sheet" => {
            app.set_connected(true);
            if let Ok(mut s) = state.lock() {
                s.player = Some(PlayerState {
                    item_id: "filme-1".into(),
                    title: "Maré Alta".into(),
                    subtitle: "2024".into(),
                    duration_ms: 6_720_000,
                    position_ms: 62_000,
                    playing: false,
                    demo: true,
                    subtitle_index: Some(2),
                    subtitle_streams: vec![
                        MediaStream {
                            index: 2,
                            stream_type: "Subtitle".into(),
                            codec: Some("pgssub".into()),
                            language: Some("por".into()),
                            display_title: Some("Português · imagem".into()),
                            delivery_method: Some("Embed".into()),
                            ..Default::default()
                        },
                        MediaStream {
                            index: 3,
                            stream_type: "Subtitle".into(),
                            codec: Some("subrip".into()),
                            language: Some("eng".into()),
                            display_title: Some("English".into()),
                            is_external: true,
                            delivery_method: Some("External".into()),
                            ..Default::default()
                        },
                        MediaStream {
                            index: 4,
                            stream_type: "Subtitle".into(),
                            codec: Some("dvdsub".into()),
                            language: Some("spa".into()),
                            display_title: Some("Español · imagem".into()),
                            delivery_method: Some("Encode".into()),
                            ..Default::default()
                        },
                    ],
                    controls_until: std::time::Instant::now()
                        + std::time::Duration::from_secs(3600),
                    ..PlayerState::blank()
                });
            }
            app.set_show_player(true);
            app.set_player_title("Maré Alta".into());
            app.set_player_controls(true);
            open_sheet(app, state, 2);
        }
        _ => {
            app.set_connected(true);
            app.set_libraries(model_cards(&libraries));
            app.set_resume(model_cards(&resume));
            app.set_next_up(model_cards(&next_up));
            app.set_latest(model_cards(&latest));
            if let Ok(mut s) = state.lock() {
                s.library_items = grid
                    .iter()
                    .map(|card| Item {
                        id: card.id.clone(),
                        name: card.title.clone(),
                        item_type: "Movie".into(),
                        production_year: card.subtitle.parse().ok(),
                        ..Default::default()
                    })
                    .collect();
                s.library_cards = grid.clone();
            }
            apply_library(app, state);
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
        home_retry_wanted: false,
        details_generation: 0,
        details_request: None,
        downloads: if demo { Vec::new() } else { load_downloads() },
        download_pause: HashMap::new(),
        update_apk: None,
        browse: None,
        browse_generation: 0,
        library_items: Vec::new(),
        library_cards: Vec::new(),
        library_generation: 0,
        queue: PlayQueue::default(),
        photo: None,
        devices: extras_ui::DevicesState::default(),
        remote_subs: Vec::new(),
        remote_sub_item: String::new(),
        subtitle_style: if demo {
            extras_ui::SubtitleStyle::default()
        } else {
            extras_ui::load_subtitle_style()
        },
        tailnet: tailnet_ui::TailnetUi::default(),
        notice_generation: 0,
        seek_repeat: (-1, 0, std::time::Instant::now()),
        thumb_cache: HashMap::new(),
        subtitle_refresh_generation: 0,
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
    apply_library(&app, &state);
    extras_ui::apply_subtitle_style(&app, &state);
    tailnet_ui::apply_tailnet(&app, &state);
    if !demo {
        tailnet_ui::restore_tailnet(app.as_weak(), state.clone());
    }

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
        app.set_username_input(session.user_name.clone().into());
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
                player_tick(&app, &st, &weak);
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
        // Voltar enquanto conecta cancela a conexão e fica no app,
        // com a sessão preservada. Fechar aqui criava o loop de reabrir
        // e cair no mesmo Conectando fora de casa.
        if app.get_home_loading()
            && app.get_sheet_kind() == 0
            && !app.get_show_player()
            && !app.get_show_details()
        {
            cancel_home_ui(&app, &st, "cancelado pelo voltar");
            return;
        }
        match back_action(
            app.get_sheet_kind() != 0,
            app.get_show_diagnostic(),
            app.get_show_devices(),
            app.get_show_queue(),
            app.get_show_photo(),
            app.get_show_browse(),
            app.get_show_player(),
            app.get_player_controls(),
            app.get_show_details(),
        ) {
            BackAction::CloseSheet => {
                close_sheet(&app, &st);
                app.set_show_diagnostic(false);
            }
            BackAction::CloseDevices => app.set_show_devices(false),
            BackAction::CloseQueue => {
                app.set_show_queue(false);
                extras_ui::apply_queue(&app, &st);
            }
            BackAction::ClosePhoto => {
                app.set_show_photo(false);
                app.set_photo_playing(false);
                if let Ok(mut s) = st.lock() {
                    if let Some(photo) = &mut s.photo {
                        photo.playing = false;
                    }
                }
            }
            BackAction::CloseBrowse => {
                app.set_show_browse(false);
                if let Ok(mut s) = st.lock() {
                    s.browse_generation += 1;
                }
            }
            BackAction::HidePlayerControls => {
                // Player pausado com interface aberta: fecha só a
                // interface, continua pausado. O próximo voltar sai.
                app.set_player_controls(false);
                app.set_show_thumb(false);
            }
            BackAction::ExitPlayer => minimize_or_stop_player(&app, &st),
            BackAction::CloseDetails => {
                app.set_show_details(false);
                let _ = nav_back.borrow_mut().back();
            }
            BackAction::Navigate => match nav_back.borrow_mut().back().cloned() {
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
            },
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

    // Biblioteca: ordenar e filtrar ciclam e guardam nas prefs.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_library_sort_cycle(move || {
        if let Some(app) = weak.upgrade() {
            cycle_library(&app, &st, true);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_library_filter_cycle(move || {
        if let Some(app) = weak.upgrade() {
            cycle_library(&app, &st, false);
        }
    });
    let st = state.clone();
    app.on_autoplay_next_toggled(move |on| {
        if let Ok(mut s) = st.lock() {
            s.prefs.autoplay_next = on;
            save_prefs(&s.prefs);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_export_settings(move || {
        if let Some(app) = weak.upgrade() {
            export_settings(&app, &st);
        }
    });
    let weak = app.as_weak();
    app.on_diagnostic_close(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_diagnostic(false);
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_retry_home(move || {
        refresh_home(weak.clone(), st.clone(), false);
    });

    // Cancelar o carregamento: invalida a geração, o que estiver em
    // voo é descartado e a sessão continua na tela, sem prender.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_cancel_home(move || {
        if let Some(app) = weak.upgrade() {
            cancel_home_ui(&app, &st, "cancelado");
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
        if extras_ui::card_route(
            app.as_weak(),
            st.clone(),
            id.as_str(),
            kind.as_str(),
            title.as_str(),
        ) {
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
        extras_ui::syncplay_mirror(&st, if playing { 0 } else { 1 }, 0);
        app.set_player_playing(!playing);
        app.set_player_controls(true);
    });

    let weak = app.as_weak();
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
                    player.delayed_cues.clear();
                }
            }
            if let Some(app) = weak.upgrade() {
                app.set_show_thumb(false);
                extras_ui::update_skip_button(&app, &st);
            }
            extras_ui::syncplay_mirror(&st, 2, target * 10_000);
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
            minimize_or_stop_player(&app, &st);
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

    // Setas no player: grafo de foco do núcleo, primeira seta
    // acorda a interface e já move, barra com prévia acelerando,
    // Enter confirma e voltar cancela a prévia sem sair.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_arrow(move |dir_code| {
        let Some(app) = weak.upgrade() else { return };
        let dir = match dir_code {
            0 => PlayerDir::Left,
            1 => PlayerDir::Right,
            2 => PlayerDir::Up,
            _ => PlayerDir::Down,
        };
        app.set_player_controls(true);
        let focus = match app.get_player_focus() {
            0 => PlayerFocus::Back,
            1 => PlayerFocus::Back10,
            3 => PlayerFocus::Fwd10,
            4 => PlayerFocus::Seek,
            i @ 5..=9 => PlayerFocus::Action((i - 5) as usize),
            i @ 10..=12 => PlayerFocus::Extra((i - 10) as usize),
            _ => PlayerFocus::Toggle,
        };
        if focus == PlayerFocus::Seek && matches!(dir, PlayerDir::Left | PlayerDir::Right) {
            let (position_ms, duration_ms, repeats) = st
                .lock()
                .map(|mut s| {
                    let now = std::time::Instant::now();
                    if s.seek_repeat.0 == dir_code
                        && now.duration_since(s.seek_repeat.2)
                            < std::time::Duration::from_millis(700)
                    {
                        s.seek_repeat.1 += 1;
                    } else {
                        s.seek_repeat.1 = 0;
                    }
                    s.seek_repeat.0 = dir_code;
                    s.seek_repeat.2 = now;
                    if let Some(player) = &mut s.player {
                        player.controls_until = now + std::time::Duration::from_secs(4);
                    }
                    let player = s.player.as_ref();
                    (
                        player.map(|p| p.position_ms).unwrap_or(0),
                        player.map(|p| p.duration_ms).unwrap_or(0),
                        s.seek_repeat.1,
                    )
                })
                .unwrap_or((0, 0, 0));
            if duration_ms > 0 {
                let preview = app.get_player_seek_preview();
                let base = if preview >= 0.0 {
                    preview as f64 * duration_ms as f64 / 1000.0
                } else {
                    position_ms as f64 / 1000.0
                };
                let step = seek_step_seconds(duration_ms as f64 / 1000.0, repeats);
                let target = seek_preview_target(
                    base,
                    duration_ms as f64 / 1000.0,
                    if dir == PlayerDir::Right { step } else { -step },
                );
                let fraction = (target * 1000.0 / duration_ms as f64) as f32;
                app.set_player_seek_preview(fraction);
                app.set_show_thumb(true);
                app.set_thumb_fraction(fraction);
                app.set_thumb_label(fmt_time((target * 1000.0) as i64).into());
            }
            return;
        }
        let next = focus.moved(dir, 5, 3);
        if focus == PlayerFocus::Seek && next != PlayerFocus::Seek {
            app.set_player_seek_preview(-1.0);
            app.set_show_thumb(false);
        }
        app.set_player_focus(match next {
            PlayerFocus::Back => 0,
            PlayerFocus::Back10 => 1,
            PlayerFocus::Toggle => 2,
            PlayerFocus::Fwd10 => 3,
            PlayerFocus::Seek => 4,
            PlayerFocus::Action(i) => 5 + i as i32,
            PlayerFocus::Extra(i) => 10 + i as i32,
        });
        if let Ok(mut s) = st.lock() {
            if let Some(player) = &mut s.player {
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_cancel_preview(move || {
        if let Some(app) = weak.upgrade() {
            app.set_player_seek_preview(-1.0);
            app.set_show_thumb(false);
            app.set_player_controls(true);
            app.set_player_focus(4);
        }
        let _ = &st;
    });

    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_confirm(move || {
        let Some(app) = weak.upgrade() else { return };
        app.set_player_controls(true);
        match app.get_player_focus() {
            0 => minimize_or_stop_player(&app, &st),
            1 => {
                let target = (bridge::position_ms() - 10_000).max(0);
                bridge::seek_to(target);
            }
            3 => {
                let target = bridge::position_ms() + 10_000;
                bridge::seek_to(target);
            }
            4 => {
                let preview = app.get_player_seek_preview();
                if preview >= 0.0 {
                    let duration = st
                        .lock()
                        .ok()
                        .and_then(|s| s.player.as_ref().map(|p| p.duration_ms))
                        .unwrap_or(0);
                    if duration > 0 {
                        let target = (preview.clamp(0.0, 1.0) as f64 * duration as f64) as i64;
                        bridge::seek_to(target);
                        if let Ok(mut s) = st.lock() {
                            if let Some(player) = &mut s.player {
                                player.position_ms = target;
                                player.delayed_cues.clear();
                            }
                        }
                    }
                    app.set_player_seek_preview(-1.0);
                    app.set_show_thumb(false);
                }
            }
            i @ 5..=8 => open_sheet(&app, &st, i - 4),
            9 => {
                let next = !app.get_player_fullscreen();
                bridge::set_fullscreen(next);
                app.set_player_fullscreen(next);
            }
            10 => {
                app.set_show_queue(true);
                extras_ui::apply_queue(&app, &st);
            }
            11 => extras_ui::open_devices(weak.clone(), st.clone(), 0, None),
            12 => extras_ui::open_devices(weak.clone(), st.clone(), 1, None),
            _ => {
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
                    }
                }
                app.set_player_playing(!playing);
            }
        }
    });

    // Sair: apaga a sessão, mantém preferências e servidores lembrados.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sign_out(move || {
        // Para e reporta ao servidor antes de apagar a sessão.
        if let Some(app) = weak.upgrade() {
            stop_playback(&app, &st);
        }
        clear_session();
        if let Ok(mut s) = st.lock() {
            if let Some(session) = s.session.take() {
                s.prefs.forget_profile(&session.user_id, &session.server_id);
                save_prefs(&s.prefs);
            }
            s.details = None;
            s.browse = None;
            s.queue = PlayQueue::default();
            s.photo = None;
            s.devices = extras_ui::DevicesState::default();
            s.remote_subs.clear();
            s.remote_sub_item.clear();
            s.thumb_cache.clear();
        }
        seed_servers(&st);
        if let Some(app) = weak.upgrade() {
            app.set_connected(false);
            app.set_show_details(false);
            app.set_show_browse(false);
            app.set_show_photo(false);
            app.set_show_queue(false);
            app.set_show_devices(false);
            app.set_show_mini(false);
            close_sheet(&app, &st);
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
            apply_library(&app, &st);
            if app.get_show_diagnostic() {
                apply_diagnostic(&app, &st);
            }
            apply_details(&app, &st);
            apply_settings(&app, &st);
            extras_ui::apply_subtitle_style(&app, &st);
            extras_ui::apply_browse(&app, &st);
            extras_ui::apply_queue(&app, &st);
            extras_ui::apply_devices(&app, &st);
            tailnet_ui::apply_tailnet(&app, &st);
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
            stop_playback(&app, &st);
            if let Ok(mut s) = st.lock() {
                s.queue = PlayQueue::default();
                s.browse = None;
                s.photo = None;
                s.devices = extras_ui::DevicesState::default();
            }
            app.set_show_browse(false);
            app.set_show_photo(false);
            app.set_show_queue(false);
            app.set_show_devices(false);
            app.set_show_mini(false);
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
            stop_playback(&app, &st);
            app.set_show_browse(false);
            app.set_show_photo(false);
            app.set_show_queue(false);
            app.set_show_devices(false);
            app.set_show_mini(false);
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

    // Paridade: música, fotos, coleções, playlists, fila, aparelhos,
    // SyncPlay, segmentos, miniatura e Tailscale embutido.
    let weak = app.as_weak();
    let st = state.clone();
    app.on_home_shortcut(move |index| {
        extras_ui::home_shortcut(weak.clone(), st.clone(), index);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_browse_close(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_browse(false);
        }
        if let Ok(mut s) = st.lock() {
            s.browse_generation += 1;
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_browse_chip(move |index| {
        extras_ui::browse_chip(weak.clone(), st.clone(), index as usize);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_browse_action(move |action| {
        extras_ui::browse_action(weak.clone(), st.clone(), action);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_browse_track(move |index| {
        extras_ui::browse_track(weak.clone(), st.clone(), index as usize);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_browse_add(move |index| {
        if let Some(app) = weak.upgrade() {
            extras_ui::browse_add(&app, &st, index as usize);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_photo_close(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_photo(false);
            app.set_photo_playing(false);
        }
        if let Ok(mut s) = st.lock() {
            if let Some(photo) = &mut s.photo {
                photo.playing = false;
            }
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_photo_step(move |step| {
        extras_ui::photo_step(weak.clone(), st.clone(), step);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_photo_slideshow(move || {
        let playing = st
            .lock()
            .map(|mut s| {
                if let Some(photo) = &mut s.photo {
                    photo.playing = !photo.playing;
                    photo.last_step = std::time::Instant::now();
                    photo.playing
                } else {
                    false
                }
            })
            .unwrap_or(false);
        if let Some(app) = weak.upgrade() {
            app.set_photo_playing(playing);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_queue_close(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_queue(false);
            extras_ui::apply_queue(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_queue_item(move |index| {
        if let Ok(mut s) = st.lock() {
            s.queue.set_current(index as usize);
        }
        extras_ui::play_queue_current(weak.clone(), st.clone());
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_queue_remove(move |index| {
        if let Some(app) = weak.upgrade() {
            extras_ui::queue_remove(&app, &st, index as usize);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_queue_shuffle(move || {
        if let Some(app) = weak.upgrade() {
            extras_ui::queue_toggle_shuffle(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_queue_repeat(move || {
        if let Some(app) = weak.upgrade() {
            extras_ui::queue_cycle_repeat(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_devices_open(move |section| {
        extras_ui::open_devices(weak.clone(), st.clone(), section, None);
    });
    let weak = app.as_weak();
    app.on_devices_close(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_devices(false);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_devices_refresh(move || {
        extras_ui::refresh_devices(weak.clone(), st.clone());
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_session_action(move |index, action| {
        extras_ui::session_action(weak.clone(), st.clone(), index as usize, action);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sync_action(move |index| {
        extras_ui::sync_action(weak.clone(), st.clone(), index as usize);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sync_create(move || {
        let name = weak
            .upgrade()
            .map(|app| app.get_group_name_input().to_string())
            .unwrap_or_default();
        extras_ui::sync_create(weak.clone(), st.clone(), name);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_sync_command(move |action| {
        extras_ui::sync_command(weak.clone(), st.clone(), action);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_details_action(move |action| {
        extras_ui::details_action(weak.clone(), st.clone(), action);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_skip_segment(move || {
        if let Some(app) = weak.upgrade() {
            extras_ui::skip_segment(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_skip_dismiss(move || {
        if let Some(app) = weak.upgrade() {
            extras_ui::dismiss_segment(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_scrub(move |fraction| {
        extras_ui::player_scrub(weak.clone(), st.clone(), fraction);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_extra(move |action| {
        let Some(app) = weak.upgrade() else { return };
        match action {
            0 => {
                app.set_show_queue(true);
                extras_ui::apply_queue(&app, &st);
            }
            1 => extras_ui::open_devices(weak.clone(), st.clone(), 0, None),
            3 => {
                apply_diagnostic(&app, &st);
                app.set_show_diagnostic(true);
            }
            _ => extras_ui::open_devices(weak.clone(), st.clone(), 1, None),
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_player_queue_action(move |action| {
        let Some(app) = weak.upgrade() else { return };
        match action {
            0 => extras_ui::queue_previous(weak.clone(), st.clone()),
            1 => extras_ui::queue_step(weak.clone(), st.clone(), true, false),
            2 => extras_ui::queue_toggle_shuffle(&app, &st),
            3 => extras_ui::queue_cycle_repeat(&app, &st),
            _ => {
                app.set_show_queue(true);
                extras_ui::apply_queue(&app, &st);
            }
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_mini_open(move || {
        if let Some(app) = weak.upgrade() {
            app.set_show_player(true);
            app.set_show_mini(false);
            app.set_player_controls(true);
            if let Ok(mut s) = st.lock() {
                if let Some(player) = &mut s.player {
                    player.controls_until =
                        std::time::Instant::now() + std::time::Duration::from_secs(4);
                }
            }
            extras_ui::apply_queue(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_mini_toggle(move || {
        let playing = st
            .lock()
            .ok()
            .and_then(|s| s.player.as_ref().map(|player| player.playing))
            .unwrap_or(false);
        if playing {
            bridge::pause();
        } else {
            bridge::resume();
        }
        extras_ui::syncplay_mirror(&st, if playing { 0 } else { 1 }, 0);
        if let Ok(mut s) = st.lock() {
            if let Some(player) = &mut s.player {
                player.playing = !playing;
            }
        }
        if let Some(app) = weak.upgrade() {
            app.set_mini_playing(!playing);
            app.set_player_playing(!playing);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_mini_next(move || {
        extras_ui::queue_step(weak.clone(), st.clone(), true, false);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_mini_stop(move || {
        if let Some(app) = weak.upgrade() {
            stop_playback(&app, &st);
            if let Ok(mut s) = st.lock() {
                s.queue = PlayQueue::default();
            }
            extras_ui::apply_queue(&app, &st);
        }
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_tailnet_toggled(move |enabled| {
        tailnet_ui::set_tailnet_enabled(weak.clone(), st.clone(), enabled);
    });
    let st = state.clone();
    app.on_tailnet_open_login(move || {
        tailnet_ui::open_login(&st);
    });
    let weak = app.as_weak();
    let st = state.clone();
    app.on_tailnet_copy_code(move || {
        tailnet_ui::copy_login_code(&st);
        if let Some(app) = weak.upgrade() {
            let lang = lang_of(&st);
            extras_ui::notice(
                &app,
                &st,
                extras_ui::tr3(lang, "Código copiado.", "Code copied.", "Código copiado.").into(),
            );
        }
    });

    Ok(app)
}

/// Grade da biblioteca a partir dos itens guardados, ordenada e
/// filtrada pelas prefs por índices, sem clonar item nenhum.
fn apply_library(app: &AppWindow, state: &Shared) {
    let (sort_label, filter_label, rows) = state
        .lock()
        .map(|s| {
            let sort = LibrarySort::from_u8(s.prefs.library_sort);
            let filter = LibraryFilter::from_u8(s.prefs.library_filter);
            let view = library_view(&s.library_items, sort, filter);
            (
                format!(
                    "{}: {}",
                    tr(s.lang, "sort_by"),
                    tr(s.lang, sort.label_key())
                ),
                format!(
                    "{}: {}",
                    tr(s.lang, "filter"),
                    tr(s.lang, filter.label_key())
                ),
                to_rows_indexed(&s.library_cards, &view),
            )
        })
        .unwrap_or_default();
    app.set_library_sort_label(sort_label.into());
    app.set_library_filter_label(filter_label.into());
    app.set_grid_rows(ModelRc::new(VecModel::from(rows)));
}

/// Toque no chip avança a ordem ou o filtro, guarda nas prefs e
/// redesenha a grade na hora, com as capas que já estão no aparelho.
fn cycle_library(app: &AppWindow, state: &Shared, sort: bool) {
    if let Ok(mut s) = state.lock() {
        if sort {
            s.prefs.library_sort = LibrarySort::from_u8(s.prefs.library_sort).next().as_u8();
        } else {
            s.prefs.library_filter = LibraryFilter::from_u8(s.prefs.library_filter)
                .next()
                .as_u8();
        }
        save_prefs(&s.prefs);
    }
    apply_library(app, state);
}

/// Exporta os ajustes sem segredos para a pasta Download externa do
/// app, visível no gerenciador de arquivos. Sem pasta externa, cai
/// para a pasta de downloads interna e avisa o caminho do mesmo jeito.
fn export_settings(app: &AppWindow, state: &Shared) {
    let (lang, prefs) = state
        .lock()
        .map(|s| (s.lang, s.prefs.clone()))
        .unwrap_or((Lang::Pt, Prefs::default()));
    let dir = ANDROID_EXTERNAL_DIR
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .map(|external| external.join("Download"))
        .unwrap_or_else(downloads_dir);
    let path = dir.join("rustfin-settings.json");
    let result =
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, prefs.export_json()));
    let status = match result {
        Ok(()) => format!("{} {}", tr(lang, "export_done"), path.display()),
        Err(error) => format!(
            "{}: {error}",
            extras_ui::tr3(
                lang,
                "Não deu para exportar os ajustes",
                "Could not export settings",
                "No se pudieron exportar los ajustes",
            )
        ),
    };
    app.set_export_status(status.clone().into());
    extras_ui::notice(app, state, status);
}

/// Linhas do diagnóstico de reprodução, traduzidas e sem URL nem
/// token: método, formato, vídeo, faixas escolhidas e tempos.
fn apply_diagnostic(app: &AppWindow, state: &Shared) {
    let rows: Vec<OptionRow> = state
        .lock()
        .map(|s| {
            let Some(player) = &s.player else {
                return Vec::new();
            };
            diagnostic_lines(
                &player.diagnostic_item,
                player.diagnostic_source.as_ref(),
                &player.play_method,
                player.audio_index,
                player.subtitle_index,
                player.position_ms as f64 / 1000.0,
                player.duration_ms as f64 / 1000.0,
                player.buffered_ms as f64 / 1000.0,
            )
            .into_iter()
            .filter_map(|(key, value)| {
                let value = if value.is_empty() {
                    if key == "diagnostic_subtitle" {
                        tr(s.lang, "subtitle_none").to_string()
                    } else {
                        return None;
                    }
                } else {
                    value
                };
                Some(OptionRow {
                    label: format!("{}: {}", tr(s.lang, key), value).into(),
                    selected: false,
                })
            })
            .collect()
        })
        .unwrap_or_default();
    app.set_diagnostic_rows(ModelRc::new(VecModel::from(rows)));
}

fn load_library(weak: slint::Weak<AppWindow>, state: Shared, library_id: String) {
    let (lang, session, generation) = state
        .lock()
        .map(|mut s| {
            s.library_generation += 1;
            (s.lang, s.session.clone(), s.library_generation)
        })
        .unwrap_or((Lang::Pt, None, 0));
    let Some(session) = session else { return };
    if let Some(app) = weak.upgrade() {
        app.set_home_loading(true);
    }
    std::thread::spawn(move || {
        let current = |state: &Shared| {
            state
                .lock()
                .map(|s| s.library_generation == generation)
                .unwrap_or(false)
        };
        let client = client_for(&session);
        let transport = HttpTransport::new();
        let view = client
            .views()
            .ok()
            .and_then(|views| views.into_iter().find(|view| view.id == library_id));
        let title = view
            .as_ref()
            .map(|view| view.name.clone())
            .unwrap_or_default();
        let collection_type = view
            .as_ref()
            .and_then(|view| view.collection_type.clone())
            .unwrap_or_default()
            .to_lowercase();
        let browse_kind = match collection_type.as_str() {
            "music" => Some(extras_ui::BrowseKind::Albums),
            "photos" => Some(extras_ui::BrowseKind::Photos),
            "playlists" => Some(extras_ui::BrowseKind::Playlists),
            "boxsets" => Some(extras_ui::BrowseKind::Collections),
            "musicvideos" => Some(extras_ui::BrowseKind::MusicVideos),
            _ => None,
        };
        if let Some(kind) = browse_kind {
            if !current(&state) {
                return;
            }
            let weak_ui = weak.clone();
            let state_ui = state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = weak_ui.upgrade() {
                    app.set_home_loading(false);
                    app.set_library_title(title.clone().into());
                }
                extras_ui::open_browse(
                    weak_ui,
                    state_ui,
                    kind,
                    None,
                    Some(library_id.clone()),
                    title,
                    false,
                );
            });
            return;
        }
        let items = client
            .items(&library_id, 0, 300)
            .map(|result| result.items)
            .unwrap_or_default();
        if !current(&state) {
            return;
        }
        let mut cards = cards_without_images(lang, &items, false, 0);
        if let Ok(mut s) = state.lock() {
            if s.library_generation != generation {
                return;
            }
            s.library_items = items.clone();
            s.library_cards = cards.clone();
        }
        let weak2 = weak.clone();
        let state2 = state.clone();
        let title2 = title.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak2.upgrade() {
                app.set_library_title(title2.into());
                apply_library(&app, &state2);
            }
        });
        fill_images(&client, &transport, &items, &mut cards, "Primary", 300);
        if let Ok(mut s) = state.lock() {
            if s.library_generation != generation {
                return;
            }
            s.library_cards = cards;
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                app.set_home_loading(false);
                app.set_library_title(title.into());
                apply_library(&app, &state);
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
    if let Some(path) = app.external_data_path() {
        if let Ok(mut guard) = ANDROID_EXTERNAL_DIR.lock() {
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
        Ok(Err(error)) => mark_stage(&format!("janela-falhou: {error}")),
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|text| text.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "sem mensagem".into());
            eprintln!("rustfin panico: {message}");
            mark_stage(&format!("panico: {message}"));
        }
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

    #[test]
    fn voltar_player_pausado_fecha_interface_antes_de_sair() {
        // Interface aberta: primeiro voltar fecha só a interface.
        assert_eq!(
            back_action(false, false, false, false, false, false, true, true, false),
            BackAction::HidePlayerControls
        );
        // Interface fechada: voltar seguinte sai do player.
        assert_eq!(
            back_action(false, false, false, false, false, false, true, false, false),
            BackAction::ExitPlayer
        );
        // Painel e sobreposições fecham antes do player.
        assert_eq!(
            back_action(true, true, true, true, true, true, true, true, true),
            BackAction::CloseSheet
        );
        assert_eq!(
            back_action(false, false, true, true, true, true, true, true, true),
            BackAction::CloseDevices
        );
        assert_eq!(
            back_action(false, false, false, false, false, false, false, false, false),
            BackAction::Navigate
        );
    }

    #[test]
    fn legenda_embutida_mapeia_grupo_sem_contar_externa() {
        let streams = vec![
            MediaStream {
                index: 2,
                stream_type: "Subtitle".into(),
                codec: Some("pgssub".into()),
                language: Some("por".into()),
                display_title: Some("Português imagem".into()),
                delivery_method: Some("Embed".into()),
                ..Default::default()
            },
            MediaStream {
                index: 3,
                stream_type: "Subtitle".into(),
                codec: Some("subrip".into()),
                language: Some("eng".into()),
                display_title: Some("English".into()),
                is_external: true,
                delivery_method: Some("External".into()),
                ..Default::default()
            },
            MediaStream {
                index: 4,
                stream_type: "Subtitle".into(),
                codec: Some("dvdsub".into()),
                language: Some("spa".into()),
                display_title: Some("Español imagem".into()),
                delivery_method: Some("Embed".into()),
                ..Default::default()
            },
            MediaStream {
                index: 5,
                stream_type: "Subtitle".into(),
                codec: Some("pgssub".into()),
                language: Some("fra".into()),
                display_title: Some("Français".into()),
                delivery_method: Some("Encode".into()),
                ..Default::default()
            },
        ];
        assert!(!stream_is_external(&streams[0]));
        assert!(stream_is_external(&streams[1]));
        assert!(stream_is_encode(&streams[3]));
        assert!(subtitle_stream_label(Lang::Pt, &streams[3]).contains("burn-in"));
        let groups = vec![
            serde_json::json!({"label":"Português imagem","language":"por","selected":false}),
            serde_json::json!({"label":"Español imagem","language":"spa","selected":false}),
            serde_json::json!({"label":"English","language":"eng","selected":true}),
        ];
        assert_eq!(
            embedded_group_from(&streams, 2, Some(&streams[1]), &groups),
            Some(0)
        );
        assert_eq!(
            embedded_group_from(&streams, 4, Some(&streams[1]), &groups),
            Some(1)
        );
        assert_eq!(
            embedded_group_from(&streams, 5, Some(&streams[1]), &groups),
            None
        );
    }

    #[test]
    fn progresso_da_grade_chega_na_linha() {
        let cards = vec![CardData {
            id: "filme-1".into(),
            kind: "movie".into(),
            title: "Maré Alta".into(),
            subtitle: String::new(),
            progress: 0.62,
            playable: true,
            image: None,
            seed: 0,
        }];
        let rows = to_rows(&cards);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].a_has_progress);
        assert!((rows[0].a_progress - 0.62).abs() < 0.001);
        assert!(!rows[0].b_has_progress);
    }

    #[test]
    fn poda_de_capas_apaga_mais_velhas_ate_o_teto() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rustfin-capas-{unique}"));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, size) in [("a.img", 100usize), ("b.img", 100), ("c.img", 100)] {
            std::fs::write(dir.join(name), vec![7u8; size]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        // Teto de 150: saem as duas mais velhas, fica a mais nova.
        assert_eq!(prune_cover_cache_at(&dir, 150), 2);
        assert!(!dir.join("a.img").exists());
        assert!(!dir.join("b.img").exists());
        assert!(dir.join("c.img").exists());
        // Dentro do teto nada sai.
        assert_eq!(prune_cover_cache_at(&dir, 150), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn capas_paralelas_chegam_em_lotes_sem_espera_em_serie() {
        use std::io::Write as _;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut png = Vec::new();
        image::DynamicImage::new_rgba8(2, 3)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(16) {
                let png = png.clone();
                std::thread::spawn(move || {
                    if let Ok(mut stream) = stream {
                        let mut buffer = [0u8; 2048];
                        let _ = stream.read(&mut buffer);
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            png.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&png);
                    }
                });
            }
        });
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let items: Vec<Item> = (0..16)
            .map(|i| Item {
                id: format!("capa-{unique}-{i}"),
                name: format!("Filme {i}"),
                ..Default::default()
            })
            .collect();
        let mut cards = cards_without_images(Lang::Pt, &items, false, 0);
        let client = Client::new(
            HttpTransport::with_timeout(5),
            &format!("http://127.0.0.1:{port}"),
            "Android",
            "teste",
        );
        let transport = HttpTransport::with_timeout(5);
        let mut batches = 0;
        let started = std::time::Instant::now();
        fill_images_apply(
            &client,
            &transport,
            &items,
            &mut cards,
            "Primary",
            300,
            |_| {
                batches += 1;
            },
        );
        let elapsed = started.elapsed();
        eprintln!("capas paralelas host: 16 capas de 200 ms em {elapsed:?}, lotes {batches}");
        assert!(cards.iter().all(|card| card.image.is_some()));
        assert!(batches > 1);
        // Em série seriam 3,2 s só de atraso do servidor.
        assert!(
            elapsed < std::time::Duration::from_millis(1500),
            "demorou {elapsed:?}"
        );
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
