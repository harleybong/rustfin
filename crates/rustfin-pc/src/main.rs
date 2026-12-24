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
    KeyDownEvent, ObjectFit, RenderImage, ScrollHandle, SharedString, StyledImage, TitlebarOptions,
    Window, WindowBounds, WindowOptions,
};
use rustfin_core::{
    compose_server_url, discover, fmt_bytes, friendly_server_name, host_of, split_server_input, tr,
    tr_count, Client, DownloadEntry, DownloadStatus, Item, Lang, Person, Prefs, Session,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Connect,
    Home,
    Library,
    Favorites,
    Search,
    Downloads,
    Settings,
    Details,
    Player,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Host,
    Port,
    User,
    Pass,
    Search,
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
    UpdateChecked(backend::UpdateCheck),
    UpdateProgress(u64, u64),
    UpdateDone(Result<String, ()>),
}

struct PlaybackReady {
    item: Item,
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
    library_items: Vec<Item>,
    library_loading: bool,
    library_error: bool,
    favorites_items: Vec<Item>,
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
    seasons: Vec<Item>,
    episodes: Vec<Item>,
    season_index: usize,
    audio_index: Option<i64>,
    subtitle_index: Option<i64>,
    panel: Panel,
    downloads: Vec<DownloadEntry>,
    dl_controls: HashMap<String, Arc<AtomicU8>>,
    player: Option<PlayerState>,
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
            library_items: Vec::new(),
            library_loading: false,
            library_error: false,
            favorites_items: Vec::new(),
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
            seasons: Vec::new(),
            episodes: Vec::new(),
            season_index: 0,
            audio_index: None,
            subtitle_index: None,
            panel: Panel::None,
            downloads,
            dl_controls: HashMap::new(),
            player: None,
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
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            if this
                .update(cx, |app, cx| {
                    if app.tick() {
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        app.startup();
        app
    }

    fn startup(&mut self) {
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
        if self.panel != Panel::None {
            self.panel = Panel::None;
            return;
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

    fn notice(&mut self, text: String) {
        self.notice = Some((text, Instant::now()));
    }

    // ------------------------------------------------------------ tick

    fn tick(&mut self) -> bool {
        let mut dirty = false;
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
                    player.buffering = mpv.get_bool("paused-for-cache").unwrap_or(false);
                    if let Some(cache_end) = mpv.get_f64("demuxer-cache-time") {
                        player.buffered = cache_end.max(player.position);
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
                    Ok(items) => self.library_items = items,
                    Err(()) => self.library_error = true,
                }
            }
            Msg::Favorites(result) => {
                self.favorites_loading = false;
                if let Ok(items) = result {
                    self.favorites_items = items;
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
                    player.error = Some(message);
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
            self.library_items = demo::titles();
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
            self.favorites_items = demo::titles()
                .into_iter()
                .filter(|i| i.user_data.as_ref().map(|d| d.is_favorite).unwrap_or(false))
                .collect();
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

    // -------------------------------------------------------- detalhes

    fn open_details(&mut self, id: String) {
        self.details_error = false;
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
            title: item.name.clone(),
            subtitle: item
                .production_year
                .map(|y| y.to_string())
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
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.page = Page::Player;
        if self.stack.last() != Some(&Page::Player) {
            self.stack.push(Page::Player);
        }
        self.page_seq += 1;
    }

    fn play_item(&mut self, item: Item, from_start: bool) {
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
            last_report: Instant::now(),
            fullscreen: false,
        });
        self.go(Page::Player);
        self.negotiate(session, item.id.clone(), quality, from_start, None);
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
            let subtitle_index = if subtitle_lang == "off" {
                None
            } else {
                subtitle_index.or_else(|| pick("Subtitle", &subtitle_lang))
            };
            let bitrate = QUALITIES.get(quality).and_then(|q| q.0);
            match client.playback_info(&item_id, bitrate, audio_index, subtitle_index, start_ticks)
            {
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
                    let subtitle_url = match subtitle_index {
                        Some(index)
                            if source
                                .media_streams
                                .iter()
                                .any(|s| s.index == index && s.is_external) =>
                        {
                            Some(client.subtitle_url(&item_id, &source, index))
                        }
                        _ => None,
                    };
                    let _ = tx.send(Msg::PlaybackReady(Box::new(PlaybackReady {
                        item,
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
        match mpv::Mpv::new(wid) {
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
        engine.set_subtitle_track(order("Subtitle", player.subtitle_index));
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
                    client.stream_url(&item_id, source)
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
            let outcome = backend::download_file(&url, &path, &control, |done, total| {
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
            let dest = std::env::temp_dir().join(&info.asset_name);
            let control = Arc::new(AtomicU8::new(backend::DL_RUN));
            let tx_progress = tx.clone();
            let outcome =
                backend::download_file(&info.asset_url, &dest, &control, |done, total| {
                    let _ = tx_progress.send(Msg::UpdateProgress(done, total));
                });
            match outcome {
                backend::DownloadOutcome::Done(done)
                    if info.asset_size == 0 || done == info.asset_size =>
                {
                    backend::open_path(&dest);
                    let _ = tx.send(Msg::UpdateDone(Ok(info.version)));
                }
                _ => {
                    let _ = tx.send(Msg::UpdateDone(Err(())));
                }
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
                    _ => self.login(),
                },
                "tab" => {
                    self.field = Some(match field {
                        Field::Host => Field::Port,
                        Field::Port => Field::User,
                        Field::User => Field::Pass,
                        Field::Pass => Field::Host,
                        Field::Search => Field::Search,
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
        match key {
            "escape" => {
                if self.page == Page::Player && self.is_fullscreen {
                    self.pending_fullscreen = true;
                } else {
                    self.back();
                }
            }
            "space" if self.page == Page::Player => self.player_toggle(),
            "left" if self.page == Page::Player => self.player_seek(-10.0),
            "right" if self.page == Page::Player => self.player_seek(10.0),
            "up" if self.page == Page::Player => self.player_seek(60.0),
            "down" if self.page == Page::Player => self.player_seek(-60.0),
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
        }
    }
    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Host => &self.host,
            Field::Port => &self.port,
            Field::User => &self.user,
            Field::Pass => &self.pass,
            Field::Search => &self.search_text,
        }
    }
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
        let items: [(&str, &str, Page); 5] = [
            ("⌂", "home", Page::Home),
            ("▦", "library", Page::Library),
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
                || (page == Page::Home && self.page == Page::Favorites);
            let label = self.t(key).to_string();
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("nav-{key}")))
                    .w_full()
                    .px(px(14.0))
                    .py(px(11.0))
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

    fn poster_card(
        &mut self,
        item: &Item,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let pal = self.pal();
        let height = width * 1.5;
        let cover = self.cover(item, "Primary", width, height);
        let id = item.id.clone();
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
            .child(cover)
            .child(text(item.name.clone(), 14.0, pal.text, false).line_clamp(1))
            .child(text(year, 12.0, pal.muted, false))
            .on_click(cx.listener(move |app, _, _, cx| {
                app.open_details(id.clone());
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
                    .child(
                        div()
                            .absolute()
                            .bottom(px(0.0))
                            .left(px(0.0))
                            .w(px(width))
                            .h(px(4.0))
                            .bg(rgb(0x444444))
                            .child(
                                div()
                                    .h(px(4.0))
                                    .w(px(width * progress as f32))
                                    .bg(rgb(pal.accent)),
                            ),
                    ),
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
                let (id, name, count) = (
                    view.id.clone(),
                    view.name.clone(),
                    view.child_count.unwrap_or(0),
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
                            if name == app.t("favorites") {
                                app.load_favorites();
                            } else {
                                app.open_library(Some(id.clone()), name.clone());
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

    /// Grade virtualizada: só as fileiras visíveis viram elementos,
    /// com espaçadores da altura das demais.
    fn grid_screen(
        &mut self,
        title: String,
        items: Vec<Item>,
        loading: bool,
        error: bool,
        empty_key: &str,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let pal = self.pal();
        let content_w = (self.viewport.0 - SIDEBAR_W - 56.0).max(560.0);
        let cols = ((content_w / 192.0).floor() as usize).max(2);
        let card_w = ((content_w - (cols as f32 - 1.0) * 16.0) / cols as f32).min(204.0);
        let row_h = card_w * 1.5 + 58.0;
        let rows = items.len().div_ceil(cols);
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
                    tr_count(self.lang, "items_count", items.len() as u64),
                    13.0,
                    pal.muted,
                    false,
                )),
        );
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
        if items.is_empty() && !loading && !error {
            page = page.child(text(self.t(empty_key).to_string(), 15.0, pal.muted, false));
        }
        if first_row > 0 {
            page = page.child(div().h(px(first_row as f32 * row_h)));
        }
        for row_index in first_row..last_row {
            let mut row = div().flex().gap(px(16.0)).h(px(row_h));
            for item in items.iter().skip(row_index * cols).take(cols) {
                row = row.child(self.poster_card(item, card_w, cx));
            }
            page = page.child(row);
        }
        if last_row < rows {
            page = page.child(div().h(px((rows - last_row) as f32 * row_h)));
        }
        page.child(div().h(px(28.0)))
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
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(rgb(pal.chip))
                            .child(
                                div()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .w(px(
                                        (self.viewport.0 - SIDEBAR_W - 120.0).max(200.0) * progress
                                    ))
                                    .bg(rgb(pal.accent)),
                            ),
                    ),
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
                .child(subtitle_row),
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
            update_card = update_card.child(
                div()
                    .w_full()
                    .h(px(6.0))
                    .rounded_full()
                    .bg(rgb(pal.chip))
                    .child(
                        div()
                            .h(px(6.0))
                            .rounded_full()
                            .w(px(
                                (self.viewport.0 - SIDEBAR_W - 120.0).max(200.0) * progress
                            ))
                            .bg(rgb(pal.accent)),
                    ),
            );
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
                    .child(self.section_title(self.t("episodes").to_string()))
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
        let (title, subtitle, position, duration, buffered, playing, buffering, error, demo) = (
            player.title.clone(),
            player.subtitle.clone(),
            player.position,
            player.duration,
            player.buffered,
            player.playing,
            player.buffering,
            player.error.clone(),
            player.demo,
        );
        let fraction = if duration > 0.0 {
            (position / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let buffered_fraction = if duration > 0.0 {
            (buffered / duration).clamp(fraction, 1.0)
        } else {
            0.0
        };
        let remaining = (duration - position).max(0.0);
        let mut middle = div()
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .bg(rgb(0x000000))
            .overflow_hidden();
        if demo {
            // Demo: capa em gradiente no lugar do vídeo, controles
            // reais e progresso andando.
            let item = Item {
                id: player.item_id.clone(),
                name: title.clone(),
                ..Default::default()
            };
            let backdrop = self.cover(&item, "Backdrop", self.viewport.0, self.viewport.1);
            middle = middle.child(div().absolute().inset_0().child(backdrop));
        }
        let circle = |id: &str,
                      label: String,
                      size: f32,
                      cx: &mut Context<RustFin>,
                      action: fn(&mut RustFin)| {
            div()
                .id(SharedString::from(id.to_string()))
                .w(px(size))
                .h(px(size))
                .rounded_full()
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
        middle = middle.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(44.0))
                .child(circle("seek-back", "-10".into(), 72.0, cx, |app| {
                    app.player_seek(-10.0)
                }))
                .child(circle(
                    "play-pause",
                    if playing {
                        "❚❚".into()
                    } else {
                        "▶".into()
                    },
                    96.0,
                    cx,
                    |app| app.player_toggle(),
                ))
                .child(circle("seek-forward", "+10".into(), 72.0, cx, |app| {
                    app.player_seek(10.0)
                })),
        );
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
                                18.0,
                                0xffffff,
                                false,
                            )),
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
        let control_button =
            |app: &RustFin, id: &str, label: String, panel: Panel, cx: &mut Context<RustFin>| {
                div()
                    .id(SharedString::from(id.to_string()))
                    .px(px(18.0))
                    .py(px(10.0))
                    .rounded_full()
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
        div()
            .size_full()
            .bg(rgb(0x000000))
            .flex()
            .flex_col()
            .child(
                div()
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
                                        .replace(
                                            "{minutes}",
                                            &((remaining / 60.0) as u64).to_string(),
                                        )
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
                    ),
            )
            .child(middle)
            .child(
                div()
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
                            .child(text(fmt_time(position), 13.0, 0xffffff, false).w(px(64.0)))
                            .child(
                                div()
                                    .id("progress")
                                    .w(px(bar_w))
                                    .h(px(22.0))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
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
                                                    .bg(rgb(0xd8b4fe)),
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
                                            ),
                                    )
                                    .on_click(cx.listener(
                                        move |app, event: &gpui::ClickEvent, _, cx| {
                                            let x = f32::from(event.position().x);
                                            let fraction =
                                                ((x - 104.0) / bar_w).clamp(0.0, 1.0) as f64;
                                            app.player_seek_to(fraction);
                                            cx.notify();
                                        },
                                    )),
                            )
                            .child(text(fmt_time(duration), 13.0, 0xffffff, false)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(10.0))
                            .child(control_button(
                                self,
                                "ctl-audio",
                                self.t("audio").to_string(),
                                Panel::Audio,
                                cx,
                            ))
                            .child(control_button(
                                self,
                                "ctl-subtitle",
                                self.t("subtitle_track").to_string(),
                                Panel::Subtitle,
                                cx,
                            ))
                            .child(control_button(
                                self,
                                "ctl-quality",
                                self.t("quality").to_string(),
                                Panel::Quality,
                                cx,
                            ))
                            .child(control_button(
                                self,
                                "ctl-speed",
                                self.t("speed").to_string(),
                                Panel::Speed,
                                cx,
                            ))
                            .child(
                                div()
                                    .id("ctl-mute")
                                    .px(px(18.0))
                                    .py(px(10.0))
                                    .rounded_full()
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
                    ),
            )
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
                        options.push((
                            stream.label(),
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
                        Self::apply_tracks(player);
                    }
                } else {
                    self.subtitle_index = index;
                    let external_url = self.player.as_ref().and_then(|player| {
                        let source = player.source.as_ref()?;
                        let index = index?;
                        let external = source
                            .media_streams
                            .iter()
                            .any(|s| s.index == index && s.is_external);
                        if external {
                            let session = self.session.clone()?;
                            let client = backend::client_for(&session);
                            Some(client.subtitle_url(&player.item_id, source, index))
                        } else {
                            None
                        }
                    });
                    if let Some(player) = self.player.as_mut() {
                        player.subtitle_index = index;
                        if let (Some(engine), Some(url)) = (player.mpv.as_ref(), external_url) {
                            engine.add_subtitle(&url);
                        } else {
                            Self::apply_tracks(player);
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
                self.grid_screen(title, items, loading, error, "empty_library", cx)
            }
            Page::Favorites => {
                let items = self.favorites_items.clone();
                let loading = self.favorites_loading;
                self.grid_screen(
                    self.t("favorites").to_string(),
                    items,
                    loading,
                    false,
                    "empty_favorites",
                    cx,
                )
            }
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
                            .px(px(18.0))
                            .py(px(10.0))
                            .rounded_full()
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
        root
    }
}

fn main() {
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
                    window_min_size: Some(size(px(960.0), px(600.0))),
                    app_id: Some("rustfin".into()),
                    ..Default::default()
                },
                |window, cx| {
                    platform::capture_window(window);
                    window.on_window_should_close(cx, |_, _| {
                        // Fechar para a bandeja de verdade quando há
                        // bandeja; sem bandeja, minimiza com saída
                        // visível pela segunda abertura, nunca
                        // processo invisível preso.
                        platform::hide_window();
                        if !platform::tray_present() && !cfg!(windows) {
                            MINIMIZE_REQUESTED.store(true, Ordering::SeqCst);
                        }
                        false
                    });
                    cx.new(|cx| RustFin::new(cx))
                },
            )
            .expect("abrir a janela do RustFin");
        // Bandeja conferida na abertura, com nome e ícone próprios.
        let _ = platform::create_tray(&open_label, &quit_label);
        let _ = window.update(cx, |app, window, _cx| {
            window.focus(&app.focus);
        });
        cx.activate(true);
    });
}
