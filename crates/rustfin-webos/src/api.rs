//! API JSON local que espelha o núcleo para a interface da TV.
//! A interface nunca vê token: sessão e perfis saem daqui sem o
//! segredo, que fica só no serviço e no arquivo de sessão.
//!
//! Downloads offline ficam fora na TV de propósito: o
//! armazenamento e o ciclo de vida do webOS não garantem arquivo
//! grande guardado entre sessões, e prometer download que some é
//! pior que não oferecer. A rota /api/downloads diz isso com o
//! motivo, para a interface mostrar a explicação certa.

use crate::cache::ImageCache;
use crate::extras;
use crate::store::Store;
use crate::transport::HttpTransport;
use crate::update;
use rustfin_core::client::{
    webos_device_profile, webos_encode_profile, WebOsCaps, WEBOS_ENCODE_MAX_BITRATE,
};
use rustfin_core::{
    compose_server_url, discover, similar_items, Client, Error as CoreError, Item, Prefs, Session,
    Transport,
};
use std::sync::Mutex;
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Qualidades iguais às de Android e PC: índice guardado nas prefs.
const QUALITY_BITRATES: [Option<i64>; 11] = [
    None,
    None,
    Some(20_000_000),
    Some(8_000_000),
    Some(3_000_000),
    Some(1_500_000),
    Some(60_000_000),
    Some(30_000_000),
    Some(4_500_000),
    Some(720_000),
    Some(420_000),
];

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn query_get(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    fn query_u32(&self, name: &str, default: u32) -> u32 {
        self.query_get(name)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(status: u16, value: serde_json::Value) -> Self {
        Self {
            status,
            content_type: "application/json; charset=utf-8".into(),
            body: value.to_string().into_bytes(),
        }
    }
    pub fn bytes(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            body,
        }
    }
    pub fn error(status: u16, code: &str, message: &str) -> Self {
        Self::json(
            status,
            serde_json::json!({ "error": { "code": code, "message": message } }),
        )
    }
}

fn core_error_reply(error: CoreError) -> Reply {
    match error {
        CoreError::NotAuthenticated => Reply::error(401, "not_authenticated", "sem login"),
        CoreError::Http(code, body) => {
            let status = if (400..600).contains(&code) {
                code
            } else {
                502
            };
            let message: String = body.chars().take(300).collect();
            Reply::error(status, "server_http", &message)
        }
        CoreError::Network(message) => Reply::error(502, "network", &message),
        CoreError::Decode(message) => Reply::error(502, "decode", &message),
    }
}

struct PendingQuickConnect {
    server_url: String,
    server_name: String,
    server_id: String,
    secret: String,
}

struct Inner {
    session: Option<Session>,
    prefs: Prefs,
    device_id: String,
    pending_quick_connect: Option<PendingQuickConnect>,
}

pub struct App {
    store: Store,
    cache: ImageCache,
    inner: Mutex<Inner>,
}

impl App {
    pub fn new(store: Store) -> Self {
        let session = store.load_session();
        let prefs = store.load_prefs();
        let device_id = session
            .as_ref()
            .map(|s| s.device_id.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| store.device_id());
        let cache = ImageCache::new(store.dir());
        Self {
            store,
            cache,
            inner: Mutex::new(Inner {
                session,
                prefs,
                device_id,
                pending_quick_connect: None,
            }),
        }
    }

    fn snapshot(&self) -> (Option<Session>, Prefs, String) {
        let inner = self.inner.lock().unwrap();
        (
            inner.session.clone(),
            inner.prefs.clone(),
            inner.device_id.clone(),
        )
    }

    fn require_session(&self) -> Result<Session, Reply> {
        self.snapshot()
            .0
            .ok_or_else(|| Reply::error(401, "not_authenticated", "sem login"))
    }

    fn client_for(&self, session: &Session, caps: WebOsCaps) -> Client<HttpTransport> {
        self.client_for_profile(session, caps, false)
    }

    /// Cliente com perfil de queima quando a legenda escolhida é de
    /// imagem: teto de bitrate e resolução que o servidor aguenta,
    /// em vez do transcode 4K sem teto que nem começava.
    fn client_for_profile(
        &self,
        session: &Session,
        caps: WebOsCaps,
        burn_in: bool,
    ) -> Client<HttpTransport> {
        let mut client = Client::new(
            HttpTransport::new(),
            &session.server_url,
            "webOS",
            &session.device_id,
        );
        client.set_device_profile(if burn_in {
            webos_encode_profile(caps)
        } else {
            webos_device_profile(caps)
        });
        client.set_session(&session.user_id, &session.token);
        client
    }

    fn anon_client(&self, url: &str, device_id: &str, timeout_secs: u64) -> Client<HttpTransport> {
        let mut client = Client::new(
            HttpTransport::with_timeout(timeout_secs),
            url,
            "webOS",
            device_id,
        );
        client.set_device_profile(webos_device_profile(WebOsCaps::default()));
        client
    }

    fn save_login(&self, session: Session) {
        let mut inner = self.inner.lock().unwrap();
        inner.prefs.remember_id(
            &session.server_name,
            &session.server_url,
            &session.server_id,
        );
        inner.prefs.remember_profile(&session);
        self.store.save_session(&session);
        self.store.save_prefs(&inner.prefs);
        inner.session = Some(session);
        inner.pending_quick_connect = None;
    }

    fn state_json(&self) -> serde_json::Value {
        let (session, prefs, _) = self.snapshot();
        serde_json::json!({
            "version": VERSION,
            "platform": "webos",
            "authenticated": session.is_some(),
            "session": session.as_ref().map(session_public),
            "prefs": prefs_public(&prefs),
            "known_servers": known_servers_json(&prefs),
            "profiles": prefs.profiles.iter().map(session_public).collect::<Vec<_>>(),
            "downloads": downloads_json(),
            "capabilities": extras::capabilities_json(),
            "chromecast": extras::capabilities_json()["chromecast"].clone(),
            "subtitle_prefs": self.store.load_subtitle_prefs(),
        })
    }

    pub fn handle(&self, request: &Request) -> Reply {
        let method = request.method.as_str();
        let path = request.path.as_str();
        let segments: Vec<&str> = path
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();

        // Interface embutida no binário.
        match (method, path) {
            ("GET", "/") | ("GET", "/index.html") | ("GET", "/ui/index.html") => {
                return Reply::bytes(
                    200,
                    "text/html; charset=utf-8",
                    include_str!("../ui/index.html").as_bytes().to_vec(),
                );
            }
            ("GET", "/app.css") | ("GET", "/ui/app.css") => {
                return Reply::bytes(
                    200,
                    "text/css; charset=utf-8",
                    include_str!("../ui/app.css").as_bytes().to_vec(),
                );
            }
            ("GET", "/app.js") | ("GET", "/ui/app.js") => {
                return Reply::bytes(
                    200,
                    "text/javascript; charset=utf-8",
                    include_str!("../ui/app.js").as_bytes().to_vec(),
                );
            }
            // hls.js leve 1.6.15, Apache 2.0, licença em
            // ui/LICENSE-hls.txt. Toca o HLS segmentado da queima
            // de legenda de imagem no Chromium 53 da TV.
            ("GET", "/hls.min.js") | ("GET", "/ui/hls.min.js") => {
                return Reply::bytes(
                    200,
                    "text/javascript; charset=utf-8",
                    include_str!("../ui/hls.min.js").as_bytes().to_vec(),
                );
            }
            _ => {}
        }

        if segments.first() == Some(&"img") {
            if method != "GET" || segments.len() != 3 {
                return Reply::error(404, "not_found", "rota não encontrada");
            }
            return self.image(segments[1], segments[2], request);
        }
        if segments.first() != Some(&"api") {
            return Reply::error(404, "not_found", "rota não encontrada");
        }

        if segments.len() > 2 {
            return self.handle_nested(method, &segments, request);
        }
        match (method, segments.get(1).copied().unwrap_or("")) {
            ("GET", "health") => Reply::json(
                200,
                serde_json::json!({ "ok": true, "version": VERSION, "platform": "webos" }),
            ),
            ("GET", "state") => Reply::json(200, self.state_json()),
            ("GET", "servers") => self.servers(request),
            ("POST", "connect") => self.connect(request),
            ("POST", "log") => self.client_log(request),
            ("POST", "logout") => self.logout(request),
            ("GET", "home") => self.home(request),
            ("GET", "library") => self.library(request),
            ("GET", "libraries") => self.libraries(),
            ("GET", "titles") => self.titles(request),
            ("GET", "search") => self.search(request),
            ("GET", "profiles") => {
                let (_, prefs, _) = self.snapshot();
                Reply::json(
                    200,
                    serde_json::json!({
                        "profiles": prefs.profiles.iter().map(session_public).collect::<Vec<_>>()
                    }),
                )
            }
            ("GET", "prefs") => {
                let (_, prefs, _) = self.snapshot();
                Reply::json(200, serde_json::json!({ "prefs": prefs_public(&prefs) }))
            }
            ("POST", "prefs") | ("PUT", "prefs") => self.update_prefs(request),
            ("GET", "update") => self.check_update(),
            ("GET", "downloads") | ("POST", "downloads") => Reply::json(200, downloads_json()),
            ("GET", "capabilities") => Reply::json(200, extras::capabilities_json()),
            ("GET", "browse") => self.browse(request),
            ("GET", "sessions") => self.sessions(),
            ("GET", "subtitle-prefs") => Reply::json(
                200,
                serde_json::json!({ "subtitle_prefs": self.store.load_subtitle_prefs() }),
            ),
            ("POST", "subtitle-prefs") | ("PUT", "subtitle-prefs") => {
                self.update_subtitle_prefs(request)
            }
            _ => self.handle_nested(method, &segments, request),
        }
    }

    /// Registro vindo da interface, por exemplo erro do elemento de
    /// vídeo. Cai no stderr do serviço, que o index.js guarda em
    /// service.log no diretório de dados. Sem URL nem token: só os
    /// campos curtos que a interface manda, truncados aqui.
    fn client_log(&self, request: &Request) -> Reply {
        let body = body_json(request).unwrap_or(serde_json::Value::Null);
        let campo = |nome: &str| -> String {
            let valor = match &body[nome] {
                serde_json::Value::String(texto) => texto.clone(),
                serde_json::Value::Number(numero) => numero.to_string(),
                serde_json::Value::Bool(sim) => sim.to_string(),
                _ => String::new(),
            };
            valor
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect()
        };
        eprintln!(
            "rustfin-webos cliente: evento={} item={} metodo={} codigo={} mensagem={} ready={} network={}",
            campo("event"),
            campo("item_id"),
            campo("play_method"),
            campo("code"),
            campo("message"),
            campo("ready_state"),
            campo("network_state"),
        );
        Reply::json(200, serde_json::json!({ "ok": true }))
    }

    fn handle_nested(&self, method: &str, segments: &[&str], request: &Request) -> Reply {
        // /api/connect/auto
        if method == "POST" && segments == ["api", "connect", "auto"] {
            return self.connect_auto();
        }
        // /api/servers/discover
        if method == "GET" && segments == ["api", "servers", "discover"] {
            return self.servers(request);
        }
        // /api/quick-connect/start|poll|cancel
        if method == "POST" && segments.len() == 3 && segments[1] == "quick-connect" {
            return match segments[2] {
                "start" => self.quick_connect_start(request),
                "poll" => self.quick_connect_poll(),
                "cancel" => {
                    self.inner.lock().unwrap().pending_quick_connect = None;
                    Reply::json(200, serde_json::json!({ "ok": true }))
                }
                _ => Reply::error(404, "not_found", "rota não encontrada"),
            };
        }
        // /api/prefs/export, ajustes em JSON sem segredo nenhum.
        if method == "GET" && segments == ["api", "prefs", "export"] {
            let (_, prefs, _) = self.snapshot();
            return Reply::bytes(
                200,
                "application/json; charset=utf-8",
                prefs.export_json().into_bytes(),
            );
        }
        // /api/profiles/switch|forget
        if method == "POST" && segments.len() == 3 && segments[1] == "profiles" {
            return match segments[2] {
                "switch" => self.profile_switch(request),
                "forget" => self.profile_forget(request),
                _ => Reply::error(404, "not_found", "rota não encontrada"),
            };
        }
        // /api/syncplay/groups|new|join|leave|pause|unpause|seek|set-new-queue
        if segments.len() == 3 && segments[1] == "syncplay" {
            return self.syncplay(method, segments[2], request);
        }
        // /api/subtitle/{item}/{fonte}/{indice}.vtt, proxy local da
        // legenda externa: mesma origem da interface, sem token na
        // tela e sem CORS contra o servidor.
        if method == "GET" && segments.len() == 5 && segments[1] == "subtitle" {
            return self.subtitle_proxy(segments[2], segments[3], segments[4]);
        }
        // /api/items/{id} e filhas
        if segments.len() >= 3 && segments[1] == "items" {
            let item_id = segments[2];
            if method == "GET" && segments.len() == 6 && segments[3] == "trickplay" {
                return self.trickplay_tile(item_id, segments[4], segments[5]);
            }
            if method == "POST"
                && segments.len() == 5
                && segments[3] == "subtitles"
                && segments[4] == "refresh"
            {
                return self.refresh_subtitles(item_id, request);
            }
            return match (method, segments.get(3).copied()) {
                ("GET", None) => self.item(item_id),
                ("GET", Some("seasons")) => self.seasons(item_id),
                ("GET", Some("episodes")) => self.episodes(item_id, request),
                ("GET", Some("similar")) => self.similar(item_id),
                ("GET", Some("segments")) => self.segments(item_id),
                ("GET", Some("trickplay")) => self.trickplay(item_id),
                ("POST", Some("favorite")) => self.set_favorite(item_id, request),
                ("POST", Some("played")) => self.set_played(item_id, request),
                _ => Reply::error(404, "not_found", "rota não encontrada"),
            };
        }
        // /api/playback-info e /api/playback/started|progress|stopped
        if method == "POST" && segments == ["api", "playback-info"] {
            return self.playback_info(request);
        }
        if method == "POST" && segments.len() == 3 && segments[1] == "playback" {
            return self.report_playback(segments[2], request);
        }
        Reply::error(404, "not_found", "rota não encontrada")
    }

    // ---------------------------------------------------------- conexão

    fn servers(&self, request: &Request) -> Reply {
        let (_, prefs, _) = self.snapshot();
        let discover_flag =
            request.path.ends_with("/discover") || request.query_get("discover") == Some("1");
        let discovered = if discover_flag {
            let timeout_ms = request.query_u32("timeout_ms", 2500).clamp(200, 8000);
            discover(Duration::from_millis(timeout_ms as u64))
                .into_iter()
                .map(|s| {
                    serde_json::json!({
                        "id": s.id,
                        "name": s.name,
                        "url": s.address,
                    })
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        Reply::json(
            200,
            serde_json::json!({
                "known_servers": known_servers_json(&prefs),
                "discovered_servers": discovered,
            }),
        )
    }

    fn connect(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let Some(url) = server_url_from_body(&body) else {
            return Reply::error(400, "bad_server", "endereço do servidor inválido");
        };
        let username = str_field(&body, "username");
        let password = str_field(&body, "password");
        if username.is_empty() {
            return Reply::error(400, "bad_request", "usuário vazio");
        }
        let (_, prefs, device_id) = self.snapshot();
        let candidates = prefs.addresses_for(&url, "", "");
        let mut last_error: Option<Reply> = None;
        for candidate in candidates {
            let mut client = self.anon_client(&candidate, &device_id, 10);
            let info = match client.public_info() {
                Ok(info) => info,
                Err(e) => {
                    last_error = Some(core_error_reply(e));
                    continue;
                }
            };
            match client.authenticate(&username, &password) {
                Ok(auth) => {
                    let session = Session {
                        server_url: candidate.clone(),
                        server_name: rustfin_core::friendly_server_name(
                            &info.server_name,
                            &info.id,
                            &candidate,
                        ),
                        server_id: if info.id.is_empty() {
                            auth.server_id.clone()
                        } else {
                            info.id.clone()
                        },
                        user_id: auth.user.id.clone(),
                        user_name: auth.user.name.clone(),
                        token: auth.access_token.clone(),
                        device_id: device_id.clone(),
                        lang: prefs.lang.clone(),
                    };
                    self.save_login(session);
                    return Reply::json(200, self.state_json());
                }
                Err(e @ CoreError::Network(_)) => {
                    last_error = Some(core_error_reply(e));
                    continue;
                }
                Err(e) => return core_error_reply(e),
            }
        }
        last_error.unwrap_or_else(|| Reply::error(502, "network", "servidor inalcançável"))
    }

    fn connect_auto(&self) -> Reply {
        let (session, prefs, device_id) = self.snapshot();
        let Some(mut session) = session.or_else(|| prefs.profiles.first().cloned()) else {
            return Reply::json(
                200,
                serde_json::json!({
                    "connected": false,
                    "reason": "no_session",
                    "state": self.state_json(),
                }),
            );
        };
        if session.device_id.is_empty() {
            session.device_id = device_id;
        }
        let candidates = prefs.addresses_for(
            &session.server_url,
            &session.server_name,
            &session.server_id,
        );
        let mut last_message = String::new();
        for candidate in candidates {
            let client = self.anon_client(&candidate, &session.device_id, 6);
            match client.public_info() {
                Ok(info) => {
                    session.server_url = candidate;
                    if !info.id.is_empty() {
                        session.server_id = info.id.clone();
                    }
                    session.server_name = rustfin_core::friendly_server_name(
                        &info.server_name,
                        &info.id,
                        &session.server_url,
                    );
                    self.save_login(session);
                    return Reply::json(
                        200,
                        serde_json::json!({ "connected": true, "state": self.state_json() }),
                    );
                }
                Err(e) => last_message = e.to_string(),
            }
        }
        Reply::json(
            200,
            serde_json::json!({
                "connected": false,
                "reason": "unreachable",
                "message": last_message,
                "state": self.state_json(),
            }),
        )
    }

    fn quick_connect_start(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let Some(url) = server_url_from_body(&body) else {
            return Reply::error(400, "bad_server", "endereço do servidor inválido");
        };
        let (_, _, device_id) = self.snapshot();
        let client = self.anon_client(&url, &device_id, 10);
        let info = match client.public_info() {
            Ok(info) => info,
            Err(e) => return core_error_reply(e),
        };
        match client.quick_connect_start() {
            Ok(qc) => {
                let server_name =
                    rustfin_core::friendly_server_name(&info.server_name, &info.id, &url);
                let code = qc.code.clone();
                self.inner.lock().unwrap().pending_quick_connect = Some(PendingQuickConnect {
                    server_url: url,
                    server_name: server_name.clone(),
                    server_id: info.id.clone(),
                    secret: qc.secret,
                });
                // O segredo fica no serviço; a interface só mostra o código.
                Reply::json(
                    200,
                    serde_json::json!({
                        "code": code,
                        "server_name": server_name,
                        "server_id": info.id,
                    }),
                )
            }
            Err(e) => core_error_reply(e),
        }
    }

    fn quick_connect_poll(&self) -> Reply {
        let pending = {
            let inner = self.inner.lock().unwrap();
            match &inner.pending_quick_connect {
                Some(p) => (
                    p.server_url.clone(),
                    p.server_name.clone(),
                    p.server_id.clone(),
                    p.secret.clone(),
                ),
                None => {
                    return Reply::error(400, "no_quick_connect", "nenhuma conexão rápida aberta")
                }
            }
        };
        let (url, server_name, server_id, secret) = pending;
        let (_, prefs, device_id) = self.snapshot();
        let mut client = self.anon_client(&url, &device_id, 10);
        match client.quick_connect_check(&secret) {
            Ok(qc) if !qc.authenticated => {
                Reply::json(200, serde_json::json!({ "authenticated": false }))
            }
            Ok(_) => match client.quick_connect_authenticate(&secret) {
                Ok(auth) => {
                    let session = Session {
                        server_url: url,
                        server_name,
                        server_id: if server_id.is_empty() {
                            auth.server_id.clone()
                        } else {
                            server_id
                        },
                        user_id: auth.user.id.clone(),
                        user_name: auth.user.name.clone(),
                        token: auth.access_token.clone(),
                        device_id,
                        lang: prefs.lang.clone(),
                    };
                    self.save_login(session);
                    Reply::json(
                        200,
                        serde_json::json!({
                            "authenticated": true,
                            "state": self.state_json(),
                        }),
                    )
                }
                Err(e) => core_error_reply(e),
            },
            Err(e) => core_error_reply(e),
        }
    }

    fn logout(&self, request: &Request) -> Reply {
        let forget = body_json(request)
            .map(|b| bool_field(&b, "forget_profile", false))
            .unwrap_or(false);
        let mut inner = self.inner.lock().unwrap();
        if forget {
            if let Some(session) = &inner.session {
                let (user_id, server_id) = (session.user_id.clone(), session.server_id.clone());
                inner.prefs.forget_profile(&user_id, &server_id);
                self.store.save_prefs(&inner.prefs);
            }
        }
        inner.session = None;
        inner.pending_quick_connect = None;
        drop(inner);
        self.store.clear_session();
        Reply::json(200, self.state_json())
    }

    // ---------------------------------------------------------- catálogo

    fn home(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let limit = request.query_u32("limit", 16).clamp(1, 60);
        let client = self.client_for(&session, WebOsCaps::default());
        let views = match client.views() {
            Ok(v) => v,
            Err(e) => return core_error_reply(e),
        };
        let resume = client.resume(limit).unwrap_or_default();
        let next_up = client.next_up(limit).unwrap_or_default();
        let mut latest_rows = Vec::new();
        let mut latest_flat: Vec<Item> = Vec::new();
        for view in views.iter().take(3) {
            if let Ok(items) = client.latest(&view.id, limit) {
                if !items.is_empty() {
                    latest_flat.extend(items.iter().cloned());
                    latest_rows.push(serde_json::json!({
                        "library_id": view.id,
                        "library_name": view.name,
                        "items": items.iter().map(item_json).collect::<Vec<_>>(),
                    }));
                }
            }
        }
        latest_flat.truncate(limit as usize);
        Reply::json(
            200,
            serde_json::json!({
                "views": views.iter().map(item_json).collect::<Vec<_>>(),
                "resume": resume.iter().map(item_json).collect::<Vec<_>>(),
                "next_up": next_up.iter().map(item_json).collect::<Vec<_>>(),
                "latest": latest_flat.iter().map(item_json).collect::<Vec<_>>(),
                "latest_rows": latest_rows,
            }),
        )
    }

    fn libraries(&self) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let client = self.client_for(&session, WebOsCaps::default());
        match client.views() {
            Ok(views) => Reply::json(
                200,
                serde_json::json!({
                    "items": views.iter().map(item_json).collect::<Vec<_>>(),
                    "total": views.len(),
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn library(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let parent_id = request.query_get("parent_id").unwrap_or("").to_string();
        if parent_id.is_empty() {
            return self.libraries();
        }
        let start = request.query_u32("start", 0);
        // Teto alto de propósito: a grade ordena e filtra no
        // cliente com a regra do núcleo, então precisa da
        // biblioteca inteira numa resposta só, sem página parcial
        // fingindo ordem global.
        let limit = request.query_u32("limit", 60).clamp(1, 2000);
        let client = self.client_for(&session, WebOsCaps::default());
        match client.items(&parent_id, start, limit) {
            Ok(result) => Reply::json(
                200,
                serde_json::json!({
                    "items": result.items.iter().map(item_json).collect::<Vec<_>>(),
                    "total": result.total_record_count,
                    "start": result.start_index,
                    "limit": limit,
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn titles(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let limit = request.query_u32("limit", 120).clamp(1, 300);
        let client = self.client_for(&session, WebOsCaps::default());
        match client.all_titles(limit) {
            Ok(items) => Reply::json(
                200,
                serde_json::json!({
                    "items": items.iter().map(item_json).collect::<Vec<_>>(),
                    "total": items.len(),
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn search(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let term = request
            .query_get("q")
            .or_else(|| request.query_get("term"))
            .unwrap_or("")
            .trim()
            .to_string();
        if term.is_empty() {
            return Reply::json(200, serde_json::json!({ "items": [], "total": 0 }));
        }
        let limit = request.query_u32("limit", 60).clamp(1, 200);
        // Busca da TV inclui música, foto, coleção e playlist, tipos
        // que a busca do núcleo ainda não pede. Direto no servidor,
        // com reserva para a busca do núcleo se algo falhar.
        let path = format!(
            "/Users/{}/Items?SearchTerm={}&Limit={limit}&Recursive=true&IncludeItemTypes=Movie,Series,Episode,Audio,MusicAlbum,MusicArtist,Photo,PhotoAlbum,BoxSet,Playlist&Fields=PrimaryImageAspectRatio,BasicSyncInfo,Overview",
            session.user_id,
            rustfin_core::client::percent_encode(&term)
        );
        if let Ok(raw) = self.server_json(&session, "GET", &path, None) {
            return Reply::json(200, extras::browse_list_json(&raw));
        }
        let client = self.client_for(&session, WebOsCaps::default());
        match client.search(&term, limit) {
            Ok(items) => Reply::json(
                200,
                serde_json::json!({
                    "items": items.iter().map(item_json).collect::<Vec<_>>(),
                    "total": items.len(),
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn item(&self, item_id: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let client = self.client_for(&session, WebOsCaps::default());
        match client.item(item_id) {
            Ok(item) => Reply::json(200, serde_json::json!({ "item": item_json(&item) })),
            Err(e) => core_error_reply(e),
        }
    }

    fn seasons(&self, series_id: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let client = self.client_for(&session, WebOsCaps::default());
        match client.seasons(series_id) {
            Ok(items) => Reply::json(
                200,
                serde_json::json!({
                    "items": items.iter().map(item_json).collect::<Vec<_>>(),
                    "total": items.len(),
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn episodes(&self, series_id: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let season_id = request.query_get("season_id").filter(|s| !s.is_empty());
        let client = self.client_for(&session, WebOsCaps::default());
        match client.episodes(series_id, season_id) {
            Ok(items) => Reply::json(
                200,
                serde_json::json!({
                    "items": items.iter().map(item_json).collect::<Vec<_>>(),
                    "total": items.len(),
                }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    /// Títulos parecidos calculados aqui, com a regra única do
    /// núcleo sobre os títulos da biblioteca. Sem rota nova no
    /// servidor e sem o próprio título na fileira.
    fn similar(&self, item_id: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let client = self.client_for(&session, WebOsCaps::default());
        let target = match client.item(item_id) {
            Ok(item) => item,
            Err(e) => return core_error_reply(e),
        };
        match client.all_titles(300) {
            Ok(candidates) => {
                let items = similar_items(&target, &candidates, 12);
                Reply::json(
                    200,
                    serde_json::json!({
                        "items": items.iter().map(item_json).collect::<Vec<_>>(),
                        "total": items.len(),
                    }),
                )
            }
            Err(e) => core_error_reply(e),
        }
    }

    fn set_favorite(&self, item_id: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let favorite = body_json(request)
            .map(|b| bool_field(&b, "favorite", true))
            .unwrap_or(true);
        let client = self.client_for(&session, WebOsCaps::default());
        match client.set_favorite(item_id, favorite) {
            Ok(()) => Reply::json(
                200,
                serde_json::json!({ "ok": true, "is_favorite": favorite }),
            ),
            Err(e) => core_error_reply(e),
        }
    }

    fn set_played(&self, item_id: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let played = body_json(request)
            .map(|b| bool_field(&b, "played", true))
            .unwrap_or(true);
        let client = self.client_for(&session, WebOsCaps::default());
        match client.set_played(item_id, played) {
            Ok(()) => Reply::json(200, serde_json::json!({ "ok": true, "played": played })),
            Err(e) => core_error_reply(e),
        }
    }

    // ---------------------------------------------------------- reprodução

    fn playback_info(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let item_id = str_field(&body, "item_id");
        if item_id.is_empty() {
            return Reply::error(400, "bad_request", "item_id vazio");
        }
        let caps = caps_from_body(&body);
        let (_, prefs, _) = self.snapshot();
        let quality = body["quality"]
            .as_u64()
            .map(|q| q as usize)
            .unwrap_or(prefs.quality);
        let max_bitrate = body["max_bitrate"]
            .as_i64()
            .or_else(|| QUALITY_BITRATES.get(quality).copied().flatten());
        let audio_index = body["audio_index"].as_i64();
        // Legenda desligada vai -1 explícito. Omitir fazia o
        // servidor manter a faixa padrão, DVDSUB no Lawrence, e
        // queimar em transcode mesmo com a legenda desligada.
        let subtitle_index = Some(body["subtitle_index"].as_i64().unwrap_or(-1));
        let media_source_id = str_field(&body, "media_source_id");
        let subtitle_codec = str_field(&body, "subtitle_codec").to_ascii_lowercase();
        let burn_in = subtitle_index.map(|i| i >= 0).unwrap_or(false)
            && matches!(
                subtitle_codec.as_str(),
                "pgssub"
                    | "pgs"
                    | "hdmv_pgs_subtitle"
                    | "dvdsub"
                    | "vobsub"
                    | "dvd_subtitle"
                    | "xsub"
            );
        let max_bitrate = if burn_in {
            Some(
                max_bitrate
                    .unwrap_or(WEBOS_ENCODE_MAX_BITRATE)
                    .min(WEBOS_ENCODE_MAX_BITRATE),
            )
        } else {
            max_bitrate
        };
        let start_ticks = body["start_ticks"].as_i64().unwrap_or(0);
        let client = self.client_for_profile(&session, caps, burn_in);
        match client.playback_info_source(
            &item_id,
            (!media_source_id.is_empty()).then_some(media_source_id.as_str()),
            max_bitrate,
            audio_index,
            subtitle_index,
            start_ticks,
        ) {
            Ok(info) => {
                let sources = info
                    .media_sources
                    .iter()
                    .map(|source| {
                        let play_method = if burn_in
                            && source.transcoding_url.is_some()
                        {
                            "Transcode"
                        } else if source.supports_direct_play {
                            "DirectPlay"
                        } else if source.supports_direct_stream {
                            "DirectStream"
                        } else {
                            "Transcode"
                        };
                        let subtitles = source
                            .streams_of("Subtitle")
                            .into_iter()
                            .map(|stream| {
                                subtitle_json(
                                    stream,
                                    subtitle_proxy_path(&item_id, &source.id, stream),
                                )
                            })
                            .collect::<Vec<_>>();
                        serde_json::json!({
                            "id": source.id,
                            "name": source.name,
                            "container": source.container,
                            "run_time_ticks": source.run_time_ticks,
                            "supports_direct_play": source.supports_direct_play,
                            "supports_direct_stream": source.supports_direct_stream,
                            "supports_transcoding": source.supports_transcoding,
                            "play_method": play_method,
                            "burn_in": burn_in,
                            "stream_url": stream_url_for(&client, &item_id, source, &body, burn_in),
                            "default_audio_stream_index": source.default_audio_stream_index,
                            "default_subtitle_stream_index": source.default_subtitle_stream_index,
                            "video_summary": source.video_summary(),
                            "streams": source.media_streams.iter().map(stream_json).collect::<Vec<_>>(),
                            "subtitles": subtitles,
                        })
                    })
                    .collect::<Vec<_>>();
                Reply::json(
                    200,
                    serde_json::json!({
                        "item_id": item_id,
                        "play_session_id": info.play_session_id,
                        "media_sources": sources,
                    }),
                )
            }
            Err(e) => core_error_reply(e),
        }
    }

    /// Proxy da legenda externa: busca o VTT no servidor com a
    /// sessão guardada, respeitando o DeliveryUrl da faixa, e
    /// entrega na mesma origem da interface como text/vtt. O token
    /// nunca chega à tela.
    fn subtitle_proxy(&self, item_id: &str, source_id: &str, file: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let Some(index) = file
            .strip_suffix(".vtt")
            .and_then(|value| value.parse::<i64>().ok())
        else {
            return Reply::error(400, "bad_subtitle", "índice de legenda inválido");
        };
        let client = self.client_for(&session, WebOsCaps::default());
        let item = match client.item(item_id) {
            Ok(item) => item,
            Err(e) => return core_error_reply(e),
        };
        let source = item
            .media_sources
            .iter()
            .find(|source| source.id == source_id)
            .or_else(|| item.media_sources.first());
        let Some(source) = source else {
            return Reply::error(404, "subtitle_not_found", "fonte não encontrada");
        };
        let Some(stream) = source
            .media_streams
            .iter()
            .find(|stream| stream.index == index)
        else {
            return Reply::error(404, "subtitle_not_found", "legenda não encontrada");
        };
        let url = client.subtitle_url_for_stream(item_id, source, stream);
        let transport = HttpTransport::with_timeout(15);
        let token = session.token.clone();
        match transport.bytes(&url, &[("X-Emby-Token", token.as_str())]) {
            Some((bytes, _)) if valid_vtt(&bytes) => {
                Reply::bytes(200, "text/vtt; charset=utf-8", bytes)
            }
            Some(_) => Reply::error(502, "subtitle_invalid", "legenda inválida do servidor"),
            None => Reply::error(502, "subtitle_fetch_failed", "sem legenda do servidor"),
        }
    }

    /// Atualizar arquivos de legenda sem tocar na reprodução: pede ao
    /// servidor para reler os arquivos do item, o que descobre legenda
    /// externa nova na pasta, e rebusca as faixas. O refresh do
    /// Jellyfin pede conta administradora e entra numa fila, então a
    /// rebusca espera um pouco por faixa nova e, se o servidor negar,
    /// devolve as faixas atuais declarando a negativa. A interface não
    /// reinicia o vídeo, então posição e pausa ficam como estão.
    fn refresh_subtitles(&self, item_id: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let known: Vec<i64> = body["known_indices"]
            .as_array()
            .map(|list| list.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        let refresh = subtitle_refresh_status(&self.server_json(
            &session,
            "POST",
            &subtitle_refresh_path(item_id),
            None,
        ));
        let client = self.client_for(&session, WebOsCaps::default());
        let attempts = if refresh == "queued" { 8 } else { 1 };
        let mut last_error = None;
        for attempt in 0..attempts {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(700));
            }
            match client.item(item_id) {
                Ok(item) => {
                    let subtitles = refreshed_subtitles_json(&item, &client);
                    let changed = subtitle_indices_changed(&known, &subtitles);
                    if changed || attempt + 1 == attempts {
                        return Reply::json(
                            200,
                            serde_json::json!({
                                "ok": true,
                                "refresh": refresh,
                                "subtitles": subtitles,
                            }),
                        );
                    }
                }
                Err(e) => last_error = Some(e),
            }
        }
        match last_error {
            Some(e) => core_error_reply(e),
            None => Reply::error(502, "subtitle_refresh_failed", "sem resposta do servidor"),
        }
    }

    fn report_playback(&self, kind: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let item_id = str_field(&body, "item_id");
        let media_source_id = str_field(&body, "media_source_id");
        let play_session_id = str_field(&body, "play_session_id");
        let position_ticks = body["position_ticks"].as_i64().unwrap_or(0);
        let paused = bool_field(&body, "paused", false);
        let play_method = {
            let value = str_field(&body, "play_method");
            if value.is_empty() {
                "DirectPlay".to_string()
            } else {
                value
            }
        };
        if item_id.is_empty() {
            return Reply::error(400, "bad_request", "item_id vazio");
        }
        let client = self.client_for(&session, WebOsCaps::default());
        let result = match kind {
            "started" => client.report_started(
                &item_id,
                &media_source_id,
                &play_session_id,
                position_ticks,
                &play_method,
            ),
            "progress" => client.report_playing(
                &item_id,
                &media_source_id,
                &play_session_id,
                position_ticks,
                paused,
                &play_method,
            ),
            "stopped" => {
                client.report_stopped(&item_id, &media_source_id, &play_session_id, position_ticks)
            }
            _ => return Reply::error(404, "not_found", "rota não encontrada"),
        };
        match result {
            Ok(()) => Reply::json(200, serde_json::json!({ "ok": true })),
            Err(e) => core_error_reply(e),
        }
    }

    // ---------------------------------------------------------- extras da TV

    /// Chamada direta ao servidor com a sessão guardada. Só para os
    /// extras que o núcleo ainda não expõe. Token nunca sai daqui.
    fn server_json(
        &self,
        session: &Session,
        method: &str,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<serde_json::Value, (u16, String)> {
        let url = format!("{}{}", session.server_url.trim_end_matches('/'), path);
        let auth = format!(
            "MediaBrowser Client=\"RustFin\", Device=\"webOS\", DeviceId=\"{}\", Version=\"{}\", Token=\"{}\"",
            session.device_id, VERSION, session.token
        );
        let mut headers: Vec<(&str, &str)> = vec![("Authorization", &auth)];
        let body_text = body.map(|b| b.to_string());
        if body_text.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let transport = HttpTransport::with_timeout(15);
        let response = transport
            .request(method, &url, &headers, body_text.as_deref())
            .map_err(|e| (502, e.to_string()))?;
        if !(200..300).contains(&response.status) {
            return Err((response.status, response.body.chars().take(300).collect()));
        }
        if response.body.trim().is_empty() {
            return Ok(serde_json::json!({ "ok": true }));
        }
        serde_json::from_str(&response.body).map_err(|e| (502, e.to_string()))
    }

    fn segments(&self, item_id: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let path = format!(
            "/MediaSegments/{}",
            rustfin_core::client::percent_encode(item_id)
        );
        match self.server_json(&session, "GET", &path, None) {
            Ok(raw) => Reply::json(200, extras::segments_json(&raw)),
            // Servidor sem segmentos ou sem provedor: botão some, sem erro.
            Err(_) => Reply::json(
                200,
                serde_json::json!({ "available": false, "segments": [] }),
            ),
        }
    }

    fn trickplay(&self, item_id: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let path = format!(
            "/Users/{}/Items/{}?Fields=Trickplay",
            session.user_id,
            rustfin_core::client::percent_encode(item_id)
        );
        match self.server_json(&session, "GET", &path, None) {
            Ok(raw) => Reply::json(200, extras::trickplay_json(item_id, &raw)),
            Err(_) => Reply::json(200, serde_json::json!({ "available": false })),
        }
    }

    fn trickplay_tile(&self, item_id: &str, width: &str, index_file: &str) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let index = index_file.strip_suffix(".jpg").unwrap_or("");
        let (Ok(width_num), Ok(index_num)) = (width.parse::<u32>(), index.parse::<u32>()) else {
            return Reply::error(400, "bad_trickplay", "largura ou folha inválida");
        };
        if width_num == 0 || width_num > 1920 || index_num > 10000 {
            return Reply::error(400, "bad_trickplay", "largura ou folha fora do limite");
        }
        let key = format!(
            "trickplay|{}|{item_id}|{width_num}|{index_num}",
            session.server_url
        );
        if let Some(bytes) = self.cache.get(&key) {
            return Reply::bytes(200, "image/jpeg", bytes);
        }
        let url = format!(
            "{}/Videos/{}/Trickplay/{width_num}/{index_num}.jpg",
            session.server_url.trim_end_matches('/'),
            rustfin_core::client::percent_encode(item_id)
        );
        let transport = HttpTransport::with_timeout(15);
        let token = session.token.clone();
        match transport.bytes(&url, &[("X-Emby-Token", token.as_str())]) {
            Some((bytes, content_type)) => {
                self.cache.put(&key, &bytes);
                Reply::bytes(200, &content_type, bytes)
            }
            None => Reply::error(404, "trickplay_not_found", "miniatura não encontrada"),
        }
    }

    fn browse(&self, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let kind = request.query_get("kind").unwrap_or("");
        let Some((collection_type, include_types)) = extras::browse_kind(kind) else {
            return Reply::error(400, "bad_kind", "tipo de biblioteca inválido");
        };
        let start = request.query_u32("start", 0);
        let limit = request.query_u32("limit", 60).clamp(1, 200);
        let parent_id = request.query_get("parent_id").unwrap_or("").to_string();
        let fields = "PrimaryImageAspectRatio,BasicSyncInfo,Overview,Genres";
        let path = if !parent_id.is_empty() {
            let sort = if kind == "music" {
                "ParentIndexNumber,IndexNumber,SortName"
            } else {
                "SortName"
            };
            format!(
                "/Users/{}/Items?ParentId={}&StartIndex={start}&Limit={limit}&SortBy={sort}&SortOrder=Ascending&Recursive=false&Fields={fields}",
                session.user_id,
                rustfin_core::client::percent_encode(&parent_id)
            )
        } else {
            // Biblioteca do tipo pedido, quando existe. Sem ela, busca
            // recursiva pelo tipo do item, que cobre coleção e playlist
            // mesmo sem biblioteca própria na tela inicial do servidor.
            let client = self.client_for(&session, WebOsCaps::default());
            let view_id = client.views().ok().and_then(|views| {
                views
                    .into_iter()
                    .find(|v| v.collection_type.as_deref() == Some(collection_type))
                    .map(|v| v.id)
            });
            match view_id {
                Some(view_id) => format!(
                    "/Users/{}/Items?ParentId={}&StartIndex={start}&Limit={limit}&SortBy=SortName&SortOrder=Ascending&Recursive=false&Fields={fields}",
                    session.user_id,
                    rustfin_core::client::percent_encode(&view_id)
                ),
                None => format!(
                    "/Users/{}/Items?StartIndex={start}&Limit={limit}&SortBy=SortName&SortOrder=Ascending&Recursive=true&IncludeItemTypes={include_types}&Fields={fields}",
                    session.user_id
                ),
            }
        };
        match self.server_json(&session, "GET", &path, None) {
            Ok(raw) => {
                let mut out = extras::browse_list_json(&raw);
                out["kind"] = serde_json::json!(kind);
                Reply::json(200, out)
            }
            Err((status, message)) => Reply::error(status, "server_http", &message),
        }
    }

    fn sessions(&self) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        match self.server_json(&session, "GET", "/Sessions", None) {
            Ok(raw) => Reply::json(200, extras::sessions_json(&raw)),
            Err((status, _)) => Reply::json(
                200,
                serde_json::json!({
                    "available": false,
                    "reason_code": if status == 403 { "forbidden" } else { "unavailable" },
                    "sessions": []
                }),
            ),
        }
    }

    fn syncplay(&self, method: &str, action: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        if method == "GET" && action == "groups" {
            return match self.server_json(&session, "GET", "/SyncPlay/List", None) {
                Ok(raw) => Reply::json(200, extras::syncplay_list_json(&raw)),
                Err(_) => Reply::json(
                    200,
                    serde_json::json!({
                        "available": false, "mode": "basic_polling", "groups": []
                    }),
                ),
            };
        }
        if method != "POST" {
            return Reply::error(404, "not_found", "rota não encontrada");
        }
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let (path, payload) = match action {
            "new" => {
                let name = str_field(&body, "group_name");
                let name = if name.is_empty() {
                    "RustFin".to_string()
                } else {
                    name
                };
                ("/SyncPlay/New", serde_json::json!({ "GroupName": name }))
            }
            "join" => {
                let group_id = str_field(&body, "group_id");
                if group_id.is_empty() {
                    return Reply::error(400, "bad_request", "group_id vazio");
                }
                ("/SyncPlay/Join", serde_json::json!({ "GroupId": group_id }))
            }
            "leave" => ("/SyncPlay/Leave", serde_json::json!({})),
            "pause" => ("/SyncPlay/Pause", serde_json::json!({})),
            "unpause" => ("/SyncPlay/Unpause", serde_json::json!({})),
            "ready" => (
                "/SyncPlay/Ready",
                serde_json::json!({
                    "When": body["when"].as_str().unwrap_or(""),
                    "PositionTicks": body["position_ticks"].as_i64().unwrap_or(0),
                    "IsPlaying": bool_field(&body, "is_playing", true),
                    "PlaylistItemId": str_field(&body, "playlist_item_id"),
                }),
            ),
            "seek" => (
                "/SyncPlay/Seek",
                serde_json::json!({
                    "PositionTicks": body["position_ticks"].as_i64().unwrap_or(0).max(0)
                }),
            ),
            "set-ignore-wait" => (
                "/SyncPlay/SetIgnoreWait",
                serde_json::json!({ "IgnoreWait": bool_field(&body, "ignore_wait", true) }),
            ),
            "set-new-queue" => {
                let ids: Vec<String> = body["item_ids"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .take(100)
                            .collect()
                    })
                    .unwrap_or_default();
                if ids.is_empty() {
                    return Reply::error(400, "bad_request", "item_ids vazio");
                }
                (
                    "/SyncPlay/SetNewQueue",
                    serde_json::json!({
                        "PlayingQueue": ids,
                        "PlayingItemPosition": body["playing_item_position"].as_i64().unwrap_or(0).max(0),
                        "StartPositionTicks": body["start_position_ticks"].as_i64().unwrap_or(0).max(0),
                    }),
                )
            }
            _ => return Reply::error(404, "not_found", "rota não encontrada"),
        };
        match self.server_json(&session, "POST", path, Some(payload)) {
            Ok(raw) => {
                if raw["GroupId"].is_string() || raw["Id"].is_string() {
                    Reply::json(
                        200,
                        serde_json::json!({
                            "ok": true,
                            "group": extras::syncplay_group_json(&raw),
                        }),
                    )
                } else {
                    Reply::json(200, serde_json::json!({ "ok": true }))
                }
            }
            Err((status, message)) => Reply::error(status, "server_http", &message),
        }
    }

    fn update_subtitle_prefs(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let current = self.store.load_subtitle_prefs();
        match extras::subtitle_prefs_normalize(&body, &current) {
            Ok(prefs) => {
                self.store.save_subtitle_prefs(&prefs);
                Reply::json(200, serde_json::json!({ "subtitle_prefs": prefs }))
            }
            Err(message) => Reply::error(400, "bad_subtitle_prefs", message),
        }
    }

    // ---------------------------------------------------------- perfis e prefs

    fn profile_switch(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let user_id = str_field(&body, "user_id");
        let server_id = str_field(&body, "server_id");
        let index = body["index"].as_u64().map(|i| i as usize);
        let (_, prefs, _) = self.snapshot();
        let profile = match index {
            Some(i) => prefs.profiles.get(i).cloned(),
            None => prefs
                .profiles
                .iter()
                .find(|p| {
                    p.user_id == user_id && (server_id.is_empty() || p.server_id == server_id)
                })
                .cloned(),
        };
        match profile {
            Some(session) => {
                self.save_login(session);
                Reply::json(200, self.state_json())
            }
            None => Reply::error(404, "profile_not_found", "perfil não encontrado"),
        }
    }

    fn profile_forget(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let user_id = str_field(&body, "user_id");
        let server_id = str_field(&body, "server_id");
        let mut inner = self.inner.lock().unwrap();
        inner.prefs.forget_profile(&user_id, &server_id);
        let current_gone = inner
            .session
            .as_ref()
            .map(|s| s.user_id == user_id && s.server_id == server_id)
            .unwrap_or(false);
        if current_gone {
            inner.session = None;
            self.store.clear_session();
        }
        self.store.save_prefs(&inner.prefs);
        drop(inner);
        Reply::json(200, self.state_json())
    }

    fn update_prefs(&self, request: &Request) -> Reply {
        let body = match body_json(request) {
            Ok(v) => v,
            Err(reply) => return reply,
        };
        let mut inner = self.inner.lock().unwrap();
        if let Some(lang) = body["lang"].as_str() {
            if !matches!(lang, "" | "pt" | "en" | "es") {
                return Reply::error(400, "bad_lang", "idioma fora de pt, en e es");
            }
            inner.prefs.lang = lang.to_string();
            if let Some(session) = &mut inner.session {
                session.lang = lang.to_string();
                let session = session.clone();
                self.store.save_session(&session);
            }
        }
        if let Some(theme) = body["theme"].as_i64() {
            if !(0..=2).contains(&theme) {
                return Reply::error(400, "bad_theme", "tema fora de 0 a 2");
            }
            inner.prefs.theme = theme as i32;
        }
        if let Some(quality) = body["quality"].as_u64() {
            if quality as usize >= QUALITY_BITRATES.len() {
                return Reply::error(400, "bad_quality", "qualidade fora da lista");
            }
            inner.prefs.quality = quality as usize;
        }
        if let Some(auto) = body["auto_connect"].as_bool() {
            inner.prefs.auto_connect = auto;
        }
        if let Some(audio) = body["audio_lang"].as_str() {
            inner.prefs.audio_lang = audio.to_string();
        }
        if let Some(subtitle) = body["subtitle_lang"].as_str() {
            inner.prefs.subtitle_lang = subtitle.to_string();
        }
        if let Some(autoplay) = body["autoplay_next"].as_bool() {
            inner.prefs.autoplay_next = autoplay;
        }
        if let Some(sort) = body["library_sort"].as_u64() {
            if sort > 4 {
                return Reply::error(400, "bad_library_sort", "ordem fora de 0 a 4");
            }
            inner.prefs.library_sort = sort as u8;
        }
        if let Some(filter) = body["library_filter"].as_u64() {
            if filter > 4 {
                return Reply::error(400, "bad_library_filter", "filtro fora de 0 a 4");
            }
            inner.prefs.library_filter = filter as u8;
        }
        self.store.save_prefs(&inner.prefs);
        let prefs = prefs_public(&inner.prefs);
        drop(inner);
        Reply::json(200, serde_json::json!({ "prefs": prefs }))
    }

    fn check_update(&self) -> Reply {
        let transport = HttpTransport::with_timeout(15);
        let url = format!(
            "https://api.github.com/repos/{}/releases/latest",
            update::REPO
        );
        let text = transport.text(
            &url,
            &[
                ("User-Agent", "RustFin"),
                ("Accept", "application/vnd.github+json"),
            ],
        );
        match text.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            Some(json) => Reply::json(200, update::parse_release(&json, VERSION)),
            None => Reply::error(
                502,
                "update_check_failed",
                "não deu para consultar o GitHub",
            ),
        }
    }

    // ---------------------------------------------------------- capas

    fn image(&self, item_id: &str, kind: &str, request: &Request) -> Reply {
        let session = match self.require_session() {
            Ok(s) => s,
            Err(r) => return r,
        };
        if !kind.chars().all(|c| c.is_ascii_alphanumeric()) || kind.is_empty() {
            return Reply::error(400, "bad_kind", "tipo de imagem inválido");
        }
        let width = request.query_u32("w", 400).clamp(80, 1920);
        let height = request.query_u32("h", 0).clamp(0, 1920);
        let height = if height == 0 { None } else { Some(height) };
        let tag = request.query_get("tag").filter(|t| !t.is_empty());
        // Chave sem endereço do servidor: mesma capa reaproveita
        // cache se o servidor responder por outro endereço.
        let key = format!(
            "{}|{}|{}x{}|{}",
            item_id,
            kind,
            width,
            height.unwrap_or(0),
            tag.unwrap_or("")
        );
        if let Some(bytes) = self.cache.get(&key) {
            let content_type = sniff_image_type(&bytes);
            return Reply::bytes(200, content_type, bytes);
        }
        let client = self.client_for(&session, WebOsCaps::default());
        let url = client.image_url_sized(item_id, kind, width, height, tag);
        let transport = HttpTransport::with_timeout(15);
        let token = session.token.clone();
        match transport.bytes(&url, &[("X-Emby-Token", token.as_str())]) {
            Some((bytes, content_type)) => {
                self.cache.put(&key, &bytes);
                Reply::bytes(200, &content_type, bytes)
            }
            None => Reply::error(404, "image_not_found", "capa não encontrada"),
        }
    }
}

// -------------------------------------------------------------- JSON local

fn session_public(session: &Session) -> serde_json::Value {
    serde_json::json!({
        "server_url": session.server_url,
        "server_name": session.server_name,
        "server_id": session.server_id,
        "user_id": session.user_id,
        "user_name": session.user_name,
        "lang": session.lang,
    })
}

fn prefs_public(prefs: &Prefs) -> serde_json::Value {
    serde_json::json!({
        "auto_connect": prefs.auto_connect,
        "lang": prefs.lang,
        "theme": prefs.theme,
        "quality": prefs.quality,
        "audio_lang": prefs.audio_lang,
        "subtitle_lang": prefs.subtitle_lang,
        "autoplay_next": prefs.autoplay_next,
        "library_sort": prefs.library_sort,
        "library_filter": prefs.library_filter,
    })
}

fn known_servers_json(prefs: &Prefs) -> Vec<serde_json::Value> {
    prefs
        .known_servers
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": s.id,
                "name": s.name,
                "url": s.url,
                "alt_urls": s.alt_urls,
            })
        })
        .collect()
}

fn downloads_json() -> serde_json::Value {
    serde_json::json!({
        "available": false,
        "reason_code": "webos_storage_lifecycle",
        "reason": "Downloads offline não estão disponíveis na TV: o armazenamento e o ciclo de vida do webOS não garantem arquivo grande guardado entre sessões.",
    })
}

fn image_path(item: &Item, kind: &str, width: u32, height: u32) -> Option<String> {
    let tag = item.image_tags.get(kind)?;
    Some(format!(
        "/img/{}/{}?w={}&h={}&tag={}",
        item.id,
        kind,
        width,
        height,
        rustfin_core::client::percent_encode(tag)
    ))
}

/// Arte larga do cartão Continuar assistindo, 472x266 na prévia aprovada,
/// pedida com folga de um quarto já recortada pelo servidor. Thumb é 16:9 no Jellyfin;
/// sem Thumb cai para Backdrop e depois para o pôster Primary, sempre
/// com altura de preenchimento para nada achatar.
fn thumb_path(item: &Item) -> Option<String> {
    image_path(item, "Thumb", 590, 333)
        .or_else(|| image_path(item, "Backdrop", 590, 333))
        .or_else(|| image_path(item, "Primary", 590, 333))
}

pub fn item_json(item: &Item) -> serde_json::Value {
    let data = item.user_data.as_ref();
    serde_json::json!({
        "id": item.id,
        "name": item.name,
        "type": item.item_type,
        "collection_type": item.collection_type,
        "year": item.production_year,
        "run_time_ticks": item.run_time_ticks,
        "overview": item.overview,
        "genres": item.genres,
        "rating": item.community_rating,
        "series_name": item.series_name,
        "season_name": item.season_name,
        "parent_index_number": item.parent_index_number,
        "index_number": item.index_number,
        "child_count": item.child_count,
        "series_id": item.series_id,
        "season_id": item.season_id,
        "date_created": item.date_created,
        "progress": item.progress(),
        "minutes_left": item.minutes_left(),
        "playback_position_ticks": data.map(|d| d.playback_position_ticks).unwrap_or(0),
        "played": data.map(|d| d.played).unwrap_or(false),
        "is_favorite": data.map(|d| d.is_favorite).unwrap_or(false),
        "unplayed_item_count": data.and_then(|d| d.unplayed_item_count),
        "image": image_path(item, "Primary", 280, 420),
        "thumb": thumb_path(item),
        "backdrop": image_path(item, "Backdrop", 1215, 323),
        "people": item.cast().iter().map(|p| serde_json::json!({
            "id": p.id,
            "name": p.name,
            "role": p.role,
            "type": p.person_type,
            "image": p.primary_image_tag.as_ref().map(|tag| format!(
                "/img/{}/Primary?w=140&h=140&tag={}",
                p.id,
                rustfin_core::client::percent_encode(tag)
            )),
        })).collect::<Vec<_>>(),
        "media_sources": item.media_sources.iter().map(|s| serde_json::json!({
            "id": s.id,
            "container": s.container,
            "video_summary": s.video_summary(),
            "streams": s.media_streams.iter().map(stream_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn stream_json(stream: &rustfin_core::MediaStream) -> serde_json::Value {
    serde_json::json!({
        "index": stream.index,
        "type": stream.stream_type,
        "codec": stream.codec,
        "language": stream.language,
        "title": stream.label(),
        "channels": stream.channels,
        "width": stream.width,
        "height": stream.height,
        "is_default": stream.is_default,
        "is_external": stream.is_external,
        "delivery_method": stream.delivery_method,
    })
}

/// Legenda do playback-info com a entrega decidida pelo servidor:
/// External vira track na interface, Embed segue dentro do arquivo em
/// direct play e Encode é queima no servidor, que demora. Sem esse
/// campo a interface reiniciava o vídeo em toda troca de faixa.
fn subtitle_json(stream: &rustfin_core::MediaStream, url: String) -> serde_json::Value {
    serde_json::json!({
        "index": stream.index,
        "codec": stream.codec,
        "language": stream.language,
        "title": stream.label(),
        "is_external": stream.is_external,
        "is_default": stream.is_default,
        "delivery_method": stream.delivery_method,
        "url": url,
    })
}

/// Rota oficial de refresh do item. Sem metadataRefreshMode=Default o
/// servidor responde sem reler os arquivos e a legenda externa nova
/// na pasta não aparece. Imagem e metadado completo ficam de fora.
fn subtitle_refresh_path(item_id: &str) -> String {
    format!(
        "/Items/{}/Refresh?metadataRefreshMode=Default&imageRefreshMode=None&replaceAllMetadata=false&replaceAllImages=false&regenerateTrickplay=false",
        rustfin_core::client::percent_encode(item_id)
    )
}

fn subtitle_refresh_status(result: &Result<serde_json::Value, (u16, String)>) -> &'static str {
    match result {
        Ok(_) => "queued",
        Err((403, _)) => "forbidden",
        Err(_) => "unavailable",
    }
}

fn subtitle_indices_changed(known: &[i64], subtitles: &[serde_json::Value]) -> bool {
    let mut current: Vec<i64> = subtitles
        .iter()
        .filter_map(|entry| entry["index"].as_i64())
        .collect();
    let mut known_sorted = known.to_vec();
    current.sort_unstable();
    known_sorted.sort_unstable();
    current != known_sorted
}

/// Faixas de legenda do item rebuscado, com a URL externa pronta para
/// a interface trocar no lugar quando a faixa nova é de texto.
fn refreshed_subtitles_json(
    item: &Item,
    _client: &Client<HttpTransport>,
) -> Vec<serde_json::Value> {
    let Some(source) = item.media_sources.first() else {
        return Vec::new();
    };
    source
        .streams_of("Subtitle")
        .into_iter()
        .map(|stream| subtitle_json(stream, subtitle_proxy_path(&item.id, &source.id, stream)))
        .collect()
}

/// Caminho local da legenda externa. A interface só vê a rota do
/// serviço, na mesma origem, sem token e sem endereço do servidor:
/// era a faixa VTT de outra origem, sem crossorigin, que o Chromium
/// da TV recusava em silêncio. Faixa que não é externa não tem
/// arquivo lateral e devolve vazio.
fn subtitle_proxy_path(
    item_id: &str,
    source_id: &str,
    stream: &rustfin_core::MediaStream,
) -> String {
    if !stream.is_external_delivery() {
        return String::new();
    }
    format!(
        "/api/subtitle/{}/{}/{}.vtt",
        rustfin_core::client::percent_encode(item_id),
        rustfin_core::client::percent_encode(source_id),
        stream.index
    )
}

/// Corpo VTT válido começa com WEBVTT, com ou sem BOM. Qualquer
/// outra coisa é erro do servidor e vira 502 para a interface
/// declarar a falha em vez de anunciar legenda aplicada.
fn valid_vtt(bytes: &[u8]) -> bool {
    let text = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };
    text.starts_with(b"WEBVTT")
}

fn sniff_image_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(b"GIF") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

/// Música toca pela rota de áudio do servidor. O núcleo monta a rota
/// de vídeo, que serve para filme e episódio; a interface avisa o
/// tipo no corpo e a troca acontece aqui, sem mexer no núcleo.
fn stream_url_for(
    client: &Client<HttpTransport>,
    item_id: &str,
    source: &rustfin_core::MediaSource,
    body: &serde_json::Value,
    burn_in: bool,
) -> Option<String> {
    let url = if burn_in {
        client.burn_in_stream_url(source)?
    } else {
        client.stream_url(item_id, source)?
    };
    if body["media_type"].as_str() == Some("audio") {
        Some(url.replacen("/Videos/", "/Audio/", 1))
    } else {
        Some(url)
    }
}

// -------------------------------------------------------------- corpo

fn body_json(request: &Request) -> Result<serde_json::Value, Reply> {
    if request.body.is_empty() {
        return Ok(serde_json::json!({}));
    }
    serde_json::from_slice(&request.body)
        .map_err(|_| Reply::error(400, "bad_json", "corpo JSON inválido"))
}

fn str_field(body: &serde_json::Value, name: &str) -> String {
    body[name].as_str().unwrap_or("").trim().to_string()
}

fn bool_field(body: &serde_json::Value, name: &str, default: bool) -> bool {
    body[name].as_bool().unwrap_or(default)
}

/// Aceita endereço completo em url ou server_url, ou os dois campos
/// host e porta da tela de conexão, igual às outras plataformas.
fn server_url_from_body(body: &serde_json::Value) -> Option<String> {
    for name in ["server_url", "url", "address"] {
        let value = str_field(body, name);
        if !value.is_empty() {
            return rustfin_core::normalize_server_url(&value);
        }
    }
    let host = str_field(body, "host");
    if host.is_empty() {
        return None;
    }
    let port = match &body["port"] {
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s.clone(),
        _ => "8097".to_string(),
    };
    compose_server_url(&host, &port)
}

/// Capacidades declaradas pela interface, em caps ou no corpo.
/// Sem declaração vale o perfil conservador do núcleo.
fn caps_from_body(body: &serde_json::Value) -> WebOsCaps {
    let caps = if body["caps"].is_object() {
        &body["caps"]
    } else {
        body
    };
    let default = WebOsCaps::default();
    WebOsCaps {
        hevc: caps["hevc"].as_bool().unwrap_or(default.hevc),
        vp9: caps["vp9"].as_bool().unwrap_or(default.vp9),
        ac3: caps["ac3"].as_bool().unwrap_or(default.ac3),
        eac3: caps["eac3"].as_bool().unwrap_or(default.eac3),
        max_width: caps["max_width"].as_i64(),
        max_height: caps["max_height"].as_i64(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app(tag: &str) -> App {
        let dir =
            std::env::temp_dir().join(format!("rustfin-webos-api-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        App::new(Store::new(dir))
    }

    fn request(method: &str, path: &str, body: &str) -> Request {
        Request {
            method: method.into(),
            path: path.into(),
            query: Vec::new(),
            body: body.as_bytes().to_vec(),
        }
    }

    fn reply_json(reply: &Reply) -> serde_json::Value {
        serde_json::from_slice(&reply.body).unwrap()
    }

    #[test]
    fn rotas_estaticas_e_estado_sem_login() {
        let app = test_app("estado");
        let reply = app.handle(&request("GET", "/", ""));
        assert_eq!(reply.status, 200);
        assert!(reply.content_type.starts_with("text/html"));
        assert_eq!(app.handle(&request("GET", "/app.css", "")).status, 200);
        assert_eq!(app.handle(&request("GET", "/app.js", "")).status, 200);

        let state = reply_json(&app.handle(&request("GET", "/api/state", "")));
        assert_eq!(state["authenticated"], false);
        assert_eq!(state["downloads"]["available"], false);
        assert_eq!(app.handle(&request("GET", "/api/home", "")).status, 401);
        assert_eq!(app.handle(&request("GET", "/nada", "")).status, 404);
        assert_eq!(app.handle(&request("GET", "/api/nada", "")).status, 404);
    }

    #[test]
    fn prefs_validam_e_persistem() {
        let app = test_app("prefs");
        let reply = app.handle(&request(
            "POST",
            "/api/prefs",
            r#"{"lang":"es","theme":2,"quality":3,"auto_connect":false,"autoplay_next":false,"library_sort":3,"library_filter":4}"#,
        ));
        assert_eq!(reply.status, 200);
        let prefs = reply_json(&app.handle(&request("GET", "/api/prefs", "")));
        assert_eq!(prefs["prefs"]["lang"], "es");
        assert_eq!(prefs["prefs"]["theme"], 2);
        assert_eq!(prefs["prefs"]["auto_connect"], false);
        assert_eq!(prefs["prefs"]["autoplay_next"], false);
        assert_eq!(prefs["prefs"]["library_sort"], 3);
        assert_eq!(prefs["prefs"]["library_filter"], 4);
        assert_eq!(
            app.handle(&request("POST", "/api/prefs", r#"{"library_sort":9}"#))
                .status,
            400
        );
        assert_eq!(
            app.handle(&request("POST", "/api/prefs", r#"{"library_filter":9}"#))
                .status,
            400
        );
        // Exportar devolve só ajustes, sem segredo nem endereço.
        let exported = app.handle(&request("GET", "/api/prefs/export", ""));
        assert_eq!(exported.status, 200);
        let exported_json = reply_json(&exported);
        assert_eq!(exported_json["autoplay_next"], false);
        assert_eq!(exported_json["library_sort"], 3);
        assert_eq!(exported_json["library_filter"], 4);
        let exported_text = String::from_utf8(exported.body).unwrap();
        assert!(!exported_text.contains("token"));
        assert!(!exported_text.contains("server"));
        // Parecidos pede login, igual ao resto da biblioteca.
        assert_eq!(
            app.handle(&request("GET", "/api/items/abc/similar", ""))
                .status,
            401
        );
        assert_eq!(
            app.handle(&request("POST", "/api/prefs", r#"{"lang":"fr"}"#))
                .status,
            400
        );
        assert_eq!(
            app.handle(&request("POST", "/api/prefs", r#"{"theme":9}"#))
                .status,
            400
        );
    }

    #[test]
    fn conectar_com_endereco_invalido_e_400() {
        let app = test_app("conectar");
        assert_eq!(
            app.handle(&request("POST", "/api/connect", r#"{"username":"ana"}"#))
                .status,
            400
        );
        assert_eq!(
            app.handle(&request(
                "POST",
                "/api/connect",
                r#"{"host":"192.168.0.10","port":8097}"#
            ))
            .status,
            400
        );
        let auto = reply_json(&app.handle(&request("POST", "/api/connect/auto", "")));
        assert_eq!(auto["connected"], false);
        assert_eq!(auto["reason"], "no_session");
    }

    #[test]
    fn item_vira_json_local_com_capa_reduzida() {
        let item: Item = serde_json::from_str(
            r#"{"Id":"abc","Name":"Filme","Type":"Movie","ProductionYear":2024,
                "DateCreated":"2026-01-02T03:04:05.0000000Z",
                "ImageTags":{"Primary":"tag1"},
                "UserData":{"PlaybackPositionTicks":10,"Played":false,"IsFavorite":true}}"#,
        )
        .unwrap();
        let json = item_json(&item);
        assert_eq!(json["name"], "Filme");
        assert_eq!(json["image"], "/img/abc/Primary?w=280&h=420&tag=tag1");
        assert_eq!(json["thumb"], "/img/abc/Primary?w=590&h=333&tag=tag1");
        assert_eq!(json["is_favorite"], true);
        assert_eq!(json["date_created"], "2026-01-02T03:04:05.0000000Z");
    }

    #[test]
    fn caps_da_interface_montam_perfil() {
        let body = serde_json::json!({
            "item_id": "x",
            "caps": { "hevc": true, "eac3": true, "max_height": 2160 }
        });
        let caps = caps_from_body(&body);
        assert!(caps.hevc);
        assert!(caps.ac3);
        assert_eq!(caps.max_height, Some(2160));
        let profile = webos_device_profile(caps);
        assert!(profile["DirectPlayProfiles"][0]["VideoCodec"]
            .as_str()
            .unwrap()
            .contains("hevc"));
        let sem_caps = caps_from_body(&serde_json::json!({ "item_id": "x" }));
        assert!(!sem_caps.hevc);
    }

    #[test]
    fn legenda_expoe_entrega_embed_e_encode() {
        let embed = rustfin_core::MediaStream {
            index: 5,
            stream_type: "Subtitle".into(),
            codec: Some("pgssub".into()),
            language: Some("por".into()),
            delivery_method: Some("Embed".into()),
            ..Default::default()
        };
        let json = subtitle_json(&embed, "http://servidor/legenda.vtt".into());
        assert_eq!(json["index"], 5);
        assert_eq!(json["codec"], "pgssub");
        assert_eq!(json["delivery_method"], "Embed");
        assert_eq!(stream_json(&embed)["delivery_method"], "Embed");

        let encode = rustfin_core::MediaStream {
            delivery_method: Some("Encode".into()),
            ..embed
        };
        assert_eq!(
            subtitle_json(&encode, String::new())["delivery_method"],
            "Encode"
        );
    }

    #[test]
    fn atualizar_legenda_rebusca_sem_tocar_na_reproducao() {
        assert_eq!(
            subtitle_refresh_path("abc 123"),
            "/Items/abc%20123/Refresh?metadataRefreshMode=Default&imageRefreshMode=None&replaceAllMetadata=false&replaceAllImages=false&regenerateTrickplay=false"
        );
        assert_eq!(
            subtitle_refresh_status(&Ok(serde_json::json!({ "ok": true }))),
            "queued"
        );
        assert_eq!(
            subtitle_refresh_status(&Err((403, "forbidden".into()))),
            "forbidden"
        );
        assert_eq!(
            subtitle_refresh_status(&Err((500, "erro".into()))),
            "unavailable"
        );
        let subtitles = vec![
            serde_json::json!({ "index": 3 }),
            serde_json::json!({ "index": 8 }),
        ];
        assert!(subtitle_indices_changed(&[3], &subtitles));
        assert!(!subtitle_indices_changed(&[8, 3], &subtitles));

        let app = test_app("legenda-refresh");
        let session = Session {
            server_url: "http://192.168.0.10:8096".into(),
            server_name: "Casa".into(),
            server_id: "srv1".into(),
            user_id: "u1".into(),
            user_name: "Convidado".into(),
            token: "token-de-teste".into(),
            device_id: "tv1".into(),
            lang: "pt".into(),
        };
        let client = app.client_for(&session, WebOsCaps::default());
        let item: Item = serde_json::from_value(serde_json::json!({
            "Id": "filme1",
            "Name": "Filme",
            "Type": "Movie",
            "MediaSources": [{
                "Id": "src1",
                "MediaStreams": [
                    { "Index": 0, "Type": "Video", "Codec": "hevc" },
                    { "Index": 8, "Type": "Subtitle", "Codec": "srt",
                      "Language": "spa", "IsExternal": true }
                ]
            }]
        }))
        .unwrap();
        let refreshed = refreshed_subtitles_json(&item, &client);
        assert_eq!(refreshed.len(), 1);
        assert_eq!(refreshed[0]["index"], 8);
        assert_eq!(refreshed[0]["is_external"], true);
        assert_eq!(refreshed[0]["url"], "/api/subtitle/filme1/src1/8.vtt");

        // Sem login a rota nova responde 401, sem chamar o servidor.
        let reply = app.handle(&request(
            "POST",
            "/api/items/filme1/subtitles/refresh",
            r#"{"known_indices":[3]}"#,
        ));
        assert_eq!(reply.status, 401);
    }

    #[test]
    fn capacidades_e_legenda_sem_login() {
        let app = test_app("capacidades");
        let caps = reply_json(&app.handle(&request("GET", "/api/capabilities", "")));
        assert_eq!(caps["chromecast"]["available"], false);
        assert_eq!(caps["chromecast"]["reason_code"], "tv_is_receiver");
        assert_eq!(caps["syncplay"]["mode"], "basic_polling");
        let state = reply_json(&app.handle(&request("GET", "/api/state", "")));
        assert_eq!(state["subtitle_prefs"]["size_percent"], 100);
        let reply = app.handle(&request(
            "POST",
            "/api/subtitle-prefs",
            r#"{"size_percent":125,"color":"cyan","delay_ms":250}"#,
        ));
        assert_eq!(reply.status, 200);
        let prefs = reply_json(&app.handle(&request("GET", "/api/subtitle-prefs", "")));
        assert_eq!(prefs["subtitle_prefs"]["color"], "cyan");
        assert_eq!(prefs["subtitle_prefs"]["delay_ms"], 250);
        assert_eq!(
            app.handle(&request(
                "POST",
                "/api/subtitle-prefs",
                r#"{"color":"pink"}"#
            ))
            .status,
            400
        );
        // Extras que falam com o servidor pedem login, sem vazar rota.
        assert_eq!(app.handle(&request("GET", "/api/browse", "")).status, 401);
        assert_eq!(app.handle(&request("GET", "/api/sessions", "")).status, 401);
        assert_eq!(
            app.handle(&request("GET", "/api/syncplay/groups", ""))
                .status,
            401
        );
        assert_eq!(
            app.handle(&request("GET", "/api/items/abc/segments", ""))
                .status,
            401
        );
    }

    #[test]
    fn proxy_de_legenda_mesma_origem_sem_token() {
        let external = rustfin_core::MediaStream {
            index: 3,
            stream_type: "Subtitle".into(),
            codec: Some("srt".into()),
            is_external: false,
            delivery_method: Some("External".into()),
            ..Default::default()
        };
        // Embutida entregue External também entra no proxy.
        assert_eq!(
            subtitle_proxy_path("filme 1", "src/1", &external),
            "/api/subtitle/filme%201/src%2F1/3.vtt"
        );
        let embed = rustfin_core::MediaStream {
            delivery_method: Some("Embed".into()),
            ..external.clone()
        };
        assert_eq!(subtitle_proxy_path("filme1", "src1", &embed), "");
        assert!(valid_vtt(b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nOla\n"));
        assert!(valid_vtt(&[
            0xEF, 0xBB, 0xBF, b'W', b'E', b'B', b'V', b'T', b'T'
        ]));
        assert!(!valid_vtt(b"1\n00:00:01,000 --> 00:00:02,000\nOla\n"));
        assert!(!valid_vtt(b""));
        // Sem login o proxy responde 401 sem chamar o servidor.
        let app = test_app("proxy-legenda");
        assert_eq!(
            app.handle(&request("GET", "/api/subtitle/filme1/src1/3.vtt", ""))
                .status,
            401
        );
    }

    #[test]
    fn endereco_dos_dois_campos_e_completo() {
        assert_eq!(
            server_url_from_body(&serde_json::json!({"host":"192.168.0.10","port":8097}))
                .as_deref(),
            Some("http://192.168.0.10:8097")
        );
        assert_eq!(
            server_url_from_body(&serde_json::json!({"url":"https://midia.exemplo.com"}))
                .as_deref(),
            Some("https://midia.exemplo.com")
        );
        assert_eq!(server_url_from_body(&serde_json::json!({})), None);
    }
}
