//! Transporte HTTP, arquivos locais, capas, downloads, atualização e
//! dados de demonstração. Nenhuma tela mora aqui.

use gpui::RenderImage;
use rustfin_core::{Client, DownloadEntry, Error, Prefs, Response, Session, Transport};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO: &str = "harleybong/rustfin";

/// Qualidades iguais às do Android: índice guardado nas preferências.
pub const QUALITIES: [(Option<i64>, &str); 11] = [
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
pub const QUALITY_ORDER: [usize; 11] = [0, 1, 6, 7, 2, 3, 8, 4, 5, 9, 10];
pub const SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

// ---------------------------------------------------------------- HTTP

pub struct HttpTransport {
    agent: ureq::Agent,
}

impl HttpTransport {
    pub fn new() -> Self {
        Self::with_timeout(12)
    }
    /// Timeout curto por pedido, igual ao Android: conectar em 3
    /// segundos e o pedido inteiro no limite dado. Endereço
    /// inalcançável falha rápido em vez de prender a tela.
    pub fn with_timeout(global_secs: u64) -> Self {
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
    pub fn bytes(&self, url: &str) -> Option<Vec<u8>> {
        let mut resp = self.agent.get(url).call().ok()?;
        if resp.status().as_u16() >= 300 {
            return None;
        }
        resp.body_mut().read_to_vec().ok()
    }
    /// Capa com cache em disco: lê do disco antes da rede.
    pub fn image_cached(&self, url: &str) -> Option<Arc<RenderImage>> {
        let mut hasher = DefaultHasher::new();
        url.hash(&mut hasher);
        let path = data_dir()
            .join("covers")
            .join(format!("{:016x}.img", hasher.finish()));
        if let Ok(bytes) = std::fs::read(&path) {
            if let Some(image) = decode_image(&bytes) {
                return Some(image);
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

pub fn client_for(session: &Session) -> Client<HttpTransport> {
    let mut client = Client::new(
        HttpTransport::new(),
        &session.server_url,
        "PC",
        &session.device_id,
    );
    client.set_device_profile(rustfin_core::client::pc_device_profile());
    client.set_session(&session.user_id, &session.token);
    client
}

pub fn client_anon(url: &str, device_id: &str, timeout_secs: u64) -> Client<HttpTransport> {
    Client::new(
        HttpTransport::with_timeout(timeout_secs),
        url,
        "PC",
        device_id,
    )
}

/// Chave de erro amigável a partir do erro do núcleo.
pub fn error_key(error: &Error) -> &'static str {
    match error {
        Error::Http(401, _) | Error::Http(403, _) => "error_login",
        Error::Http(404, _) => "error_server",
        Error::Network(_) => "error_network",
        _ => "error_network",
    }
}

// ------------------------------------------------------------ arquivos

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RUSTFIN_DATA_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("RustFin");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("rustfin");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/rustfin")
}

pub fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

fn read_json<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    let text = std::fs::read_to_string(data_dir().join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_json<T: serde::Serialize>(name: &str, value: &T) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(text) = serde_json::to_string(value) {
        let _ = std::fs::write(data_dir().join(name), text);
    }
}

pub fn load_session() -> Option<Session> {
    read_json::<Session>("session.json").filter(|s| s.is_valid())
}
pub fn save_session(session: &Session) {
    write_json("session.json", session);
}
pub fn clear_session() {
    let _ = std::fs::remove_file(data_dir().join("session.json"));
}
pub fn load_prefs() -> Prefs {
    read_json("prefs.json").unwrap_or_default()
}
pub fn save_prefs(prefs: &Prefs) {
    write_json("prefs.json", prefs);
}
pub fn load_downloads() -> Vec<DownloadEntry> {
    read_json("downloads.json").unwrap_or_default()
}
pub fn save_downloads(entries: &[DownloadEntry]) {
    write_json("downloads.json", &entries);
}

pub fn device_id(session: Option<&Session>) -> String {
    if let Some(s) = session {
        if !s.device_id.is_empty() {
            return s.device_id.clone();
        }
    }
    let path = data_dir().join("device-id.txt");
    if let Ok(id) = std::fs::read_to_string(&path) {
        let id = id.trim().to_string();
        if !id.is_empty() {
            return id;
        }
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let id = format!("rustfin-pc-{nanos:x}");
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(&path, &id);
    id
}

// -------------------------------------------------------------- imagens

pub fn decode_image(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let image = image::load_from_memory(bytes).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(rgba_to_render(width, height, rgba.into_raw()))
}

pub fn rgba_to_render(width: u32, height: u32, mut rgba: Vec<u8>) -> Arc<RenderImage> {
    // GPUI espera BGRA.
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let buffer =
        image::ImageBuffer::from_raw(width, height, rgba).expect("buffer RGBA do tamanho certo");
    Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
}

const GRADIENTS: [(u32, u32); 8] = [
    (0x3b0d0c, 0xff7a59),
    (0x1b1040, 0xb388ff),
    (0x03272b, 0x26c6da),
    (0x3a2403, 0xffd54f),
    (0x06283d, 0x29b6f6),
    (0x0d331f, 0x66bb6a),
    (0x263238, 0x90a4ae),
    (0x311b4d, 0x7e57c2),
];

fn mix(a: u32, b: u32, t: f32) -> (u8, u8, u8) {
    let ch = |shift: u32| {
        let x = ((a >> shift) & 0xff) as f32;
        let y = ((b >> shift) & 0xff) as f32;
        (x + (y - x) * t) as u8
    };
    (ch(16), ch(8), ch(0))
}

/// Capa desenhada em gradiente com montanhas e círculo, como nas
/// prévias. Usada no modo demonstração e como reserva sem capa real.
pub fn gradient_image(seed: &str, width: u32, height: u32) -> Arc<RenderImage> {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    let hash = hasher.finish();
    let (from, to) = GRADIENTS[(hash % GRADIENTS.len() as u64) as usize];
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let fx = x as f32 / width as f32;
            let fy = y as f32 / height as f32;
            let t = (fx * 0.75 + fy * 0.25).clamp(0.0, 1.0);
            let (mut r, mut g, mut b) = mix(from, to, t);
            // Círculo claro no canto superior direito.
            let dc = ((fx - 0.82).powi(2) + (fy - 0.18).powi(2)).sqrt();
            if dc < 0.34 {
                let k = 0.22 * (1.0 - dc / 0.34);
                r = (r as f32 + (255.0 - r as f32) * k) as u8;
                g = (g as f32 + (255.0 - g as f32) * k) as u8;
                b = (b as f32 + (255.0 - b as f32) * k) as u8;
            }
            // Duas montanhas escuras embaixo.
            let ridge1 = 1.02 - (fx - 0.30).abs() * 1.15;
            let ridge2 = 1.05 - (fx - 0.72).abs() * 1.30;
            if fy > ridge1.min(1.0) && fy > 0.45 {
                let k = 0.42;
                r = (r as f32 * (1.0 - k)) as u8;
                g = (g as f32 * (1.0 - k)) as u8;
                b = (b as f32 * (1.0 - k)) as u8;
            }
            if fy > ridge2.min(1.0) && fy > 0.55 {
                let k = 0.30;
                r = (r as f32 * (1.0 - k)) as u8;
                g = (g as f32 * (1.0 - k)) as u8;
                b = (b as f32 * (1.0 - k)) as u8;
            }
            let i = ((y * width + x) * 4) as usize;
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = 255;
        }
    }
    rgba_to_render(width, height, rgba)
}

// ------------------------------------------------------------- downloads

pub const DL_RUN: u8 = 0;
pub const DL_PAUSE: u8 = 1;
pub const DL_CANCEL: u8 = 2;

#[allow(dead_code)]
pub enum DownloadOutcome {
    Done(u64),
    Paused(u64),
    Cancelled,
    Failed(String),
}

/// Baixa com retomada por Range a partir do byte já gravado, pausa e
/// cancelamento pelo controle compartilhado e progresso por retorno.
pub fn download_file(
    url: &str,
    path: &PathBuf,
    control: &Arc<AtomicU8>,
    mut progress: impl FnMut(u64, u64),
) -> DownloadOutcome {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let already = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(5)))
        .timeout_resolve(Some(std::time::Duration::from_secs(5)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut request = agent.get(url);
    if let Some(range) = rustfin_core::range_header(already) {
        request = request.header("Range", &range);
    }
    let mut resp = match request.call() {
        Ok(resp) => resp,
        Err(e) => return DownloadOutcome::Failed(e.to_string()),
    };
    let status = resp.status().as_u16();
    if status >= 300 {
        return DownloadOutcome::Failed(format!("HTTP {status}"));
    }
    let content_length = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let content_range = resp
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_string());
    let total =
        rustfin_core::total_from_headers(status, content_length, content_range.as_deref(), already);
    // Servidor ignorou o Range: recomeça do zero, sem duplicar byte.
    let append = status == 206 && already > 0;
    let mut done = if append { already } else { 0 };
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(path)
    {
        Ok(file) => file,
        Err(e) => return DownloadOutcome::Failed(e.to_string()),
    };
    let mut reader = resp.body_mut().as_reader();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match control.load(Ordering::SeqCst) {
            DL_CANCEL => return DownloadOutcome::Cancelled,
            DL_PAUSE => {
                let _ = file.flush();
                return DownloadOutcome::Paused(done);
            }
            _ => {}
        }
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if file.write_all(&buffer[..n]).is_err() {
                    return DownloadOutcome::Failed("disco".into());
                }
                done += n as u64;
                progress(done, total);
            }
            Err(e) => {
                let _ = file.flush();
                return DownloadOutcome::Failed(e.to_string());
            }
        }
    }
    let _ = file.flush();
    progress(done, if total > 0 { total } else { done });
    DownloadOutcome::Done(done)
}

// ------------------------------------------------------------ atualização

pub struct UpdateInfo {
    pub version: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
}

pub enum UpdateCheck {
    /// Cópia da Microsoft Store: quem atualiza é a loja, sem
    /// consultar o GitHub nem baixar instalador.
    Store,
    UpToDate,
    Available(UpdateInfo),
    NoAsset(String),
    Failed,
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| p.trim().parse().unwrap_or(0))
            .collect()
    };
    parse(candidate) > parse(current)
}

/// Consulta a release mais nova e escolhe o pacote deste sistema:
/// no Windows, asset com windows ou pc em zip ou exe; no Linux, com
/// linux. Sem pacote, devolve NoAsset com a versão, nunca só aviso.
pub fn check_update() -> UpdateCheck {
    if crate::platform::is_store_package() {
        return UpdateCheck::Store;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut resp = match agent
        .get(&url)
        .header("User-Agent", "RustFin")
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(resp) => resp,
        Err(_) => return UpdateCheck::Failed,
    };
    if resp.status().as_u16() >= 300 {
        return UpdateCheck::Failed;
    }
    let Ok(text) = resp.body_mut().read_to_string() else {
        return UpdateCheck::Failed;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return UpdateCheck::Failed;
    };
    let tag = json["tag_name"].as_str().unwrap_or("").to_string();
    if tag.is_empty() {
        return UpdateCheck::Failed;
    }
    if !is_newer(&tag, VERSION) {
        return UpdateCheck::UpToDate;
    }
    let want: &[&str] = if cfg!(windows) {
        &["windows", "win64", "-pc"]
    } else {
        &["linux", "-pc"]
    };
    let asset = json["assets"].as_array().and_then(|assets| {
        assets.iter().find(|a| {
            let name = a["name"].as_str().unwrap_or("").to_lowercase();
            want.iter().any(|w| name.contains(w))
                && (name.ends_with(".zip") || name.ends_with(".exe") || name.ends_with(".tar.gz"))
        })
    });
    match asset {
        Some(asset) => UpdateCheck::Available(UpdateInfo {
            version: tag.trim_start_matches('v').to_string(),
            asset_name: asset["name"].as_str().unwrap_or("rustfin.zip").to_string(),
            asset_url: asset["browser_download_url"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            asset_size: asset["size"].as_u64().unwrap_or(0),
        }),
        None => UpdateCheck::NoAsset(tag.trim_start_matches('v').to_string()),
    }
}

pub fn open_path(path: &PathBuf) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", &path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

// ----------------------------------------------------------------- demo

pub mod demo {
    use rustfin_core::model::{MediaSource, MediaStream, Person, UserData};
    use rustfin_core::Item;

    fn item(id: &str, name: &str, kind: &str, year: i64) -> Item {
        Item {
            id: id.into(),
            name: name.into(),
            item_type: kind.into(),
            production_year: Some(year),
            run_time_ticks: Some(67_200_000_000), // 1h52
            overview: Some(
                "Um pescador aposentado volta à vila onde nasceu para vender a casa da família e encontra o mar, os vizinhos e uma dívida antiga esperando por ele. Uma história sobre o que a maré devolve."
                    .into(),
            ),
            genres: vec!["Drama".into()],
            community_rating: Some(8.4),
            people: people(),
            media_sources: vec![source()],
            user_data: Some(UserData {
                playback_position_ticks: 44_400_000_000,
                played_percentage: Some(66.0),
                played: false,
                is_favorite: id == "demo-mare",
                unplayed_item_count: None,
            }),
            ..Default::default()
        }
    }

    fn people() -> Vec<Person> {
        [
            ("Ana Ribeiro", "Marina"),
            ("João Prado", "Tomás"),
            ("Lia Santos", "Dona Cida"),
            ("Marco Vale", "Direção"),
            ("Rita Nunes", "Roteiro"),
            ("Paulo Reis", "Fotografia"),
        ]
        .iter()
        .enumerate()
        .map(|(i, (name, role))| Person {
            id: format!("demo-p{i}"),
            name: name.to_string(),
            role: Some(role.to_string()),
            person_type: "Actor".into(),
            primary_image_tag: None,
        })
        .collect()
    }

    fn stream(index: i64, kind: &str, title: &str, lang: &str, codec: &str) -> MediaStream {
        MediaStream {
            index,
            stream_type: kind.into(),
            codec: Some(codec.into()),
            language: Some(lang.into()),
            display_title: Some(title.into()),
            title: None,
            channels: if kind == "Audio" { Some(6) } else { None },
            width: if kind == "Video" { Some(1920) } else { None },
            height: if kind == "Video" { Some(1080) } else { None },
            is_default: index <= 1,
            is_external: false,
            delivery_method: None,
            delivery_url: None,
        }
    }

    fn source() -> MediaSource {
        MediaSource {
            id: "demo-source".into(),
            name: Some("demo.mkv".into()),
            container: Some("mkv".into()),
            run_time_ticks: Some(67_200_000_000),
            supports_direct_play: true,
            supports_direct_stream: true,
            supports_transcoding: true,
            transcoding_url: None,
            transcoding_sub_protocol: None,
            e_tag: None,
            default_audio_stream_index: Some(1),
            default_subtitle_stream_index: Some(3),
            media_streams: vec![
                stream(0, "Video", "1080p HEVC", "", "hevc"),
                stream(1, "Audio", "Português · 5.1", "por", "ac3"),
                stream(2, "Audio", "English · 5.1", "eng", "ac3"),
                stream(3, "Subtitle", "Português", "por", "srt"),
                stream(4, "Subtitle", "English", "eng", "srt"),
                stream(5, "Subtitle", "Español", "spa", "srt"),
            ],
        }
    }

    pub fn libraries() -> Vec<Item> {
        [
            ("demo-lib-filmes", "Filmes", "movies", 248),
            ("demo-lib-series", "Séries", "tvshows", 86),
            ("demo-lib-colecoes", "Coleções", "boxsets", 12),
            ("demo-lib-favoritos", "Favoritos", "movies", 31),
        ]
        .iter()
        .map(|(id, name, collection, count)| Item {
            id: id.to_string(),
            name: name.to_string(),
            item_type: "CollectionFolder".into(),
            collection_type: Some(collection.to_string()),
            child_count: Some(*count),
            ..Default::default()
        })
        .collect()
    }

    pub fn titles() -> Vec<Item> {
        let names = [
            ("demo-mare", "Maré Alta", "Movie", 2024),
            ("demo-noite", "Noite Sem Lua", "Movie", 2023),
            ("demo-terra", "Terra Quente", "Movie", 2022),
            ("demo-ceu", "Céu de Papel", "Series", 2024),
            ("demo-trem", "O Último Trem", "Movie", 2021),
            ("demo-rio", "Rio de Vidro", "Series", 2023),
            ("demo-ponte", "A Ponte", "Movie", 2020),
            ("demo-sinal", "Sinal Perdido", "Series", 2024),
            ("demo-vale", "Vale Azul", "Movie", 2019),
            ("demo-farol", "Farol do Sul", "Movie", 2024),
            ("demo-cidade", "Cidade Submersa", "Series", 2022),
            ("demo-vento", "Vento Norte", "Movie", 2023),
        ];
        names
            .iter()
            .enumerate()
            .map(|(i, (id, name, kind, year))| {
                let mut it = item(id, name, kind, *year);
                if let Some(data) = it.user_data.as_mut() {
                    let pct = [66.0, 30.0, 80.0, 52.0][i % 4];
                    data.played_percentage = Some(pct);
                    data.playback_position_ticks = (67_200_000_000f64 * pct / 100.0) as i64;
                }
                it
            })
            .collect()
    }

    pub fn resume() -> Vec<Item> {
        titles().into_iter().take(4).collect()
    }
    pub fn next_up() -> Vec<Item> {
        titles()
            .into_iter()
            .filter(|i| i.item_type == "Series")
            .map(|mut i| {
                i.series_name = Some(i.name.clone());
                i.parent_index_number = Some(1);
                i.index_number = Some(3);
                i.name = "A maré sobe".into();
                i
            })
            .collect()
    }
    pub fn latest() -> Vec<Item> {
        titles().into_iter().skip(4).take(7).collect()
    }
    pub fn details(id: &str) -> Item {
        titles()
            .into_iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| item("demo-mare", "Maré Alta", "Movie", 2024))
    }
    pub fn seasons(series_id: &str) -> Vec<Item> {
        (1..=2)
            .map(|n| Item {
                id: format!("{series_id}-t{n}"),
                name: format!("Temporada {n}"),
                item_type: "Season".into(),
                index_number: Some(n),
                series_id: Some(series_id.into()),
                ..Default::default()
            })
            .collect()
    }
    pub fn episodes(series_id: &str, season: i64) -> Vec<Item> {
        [
            "A chegada",
            "Águas rasas",
            "A maré sobe",
            "Rede vazia",
            "O farol apaga",
        ]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut it = item(
                &format!("{series_id}-t{season}e{}", i + 1),
                name,
                "Episode",
                2024,
            );
            it.series_name = Some(details(series_id).name);
            it.parent_index_number = Some(season);
            it.index_number = Some(i as i64 + 1);
            it.run_time_ticks = Some(27_000_000_000);
            it
        })
        .collect()
    }
    pub fn search(term: &str) -> Vec<Item> {
        let term = term.to_lowercase();
        titles()
            .into_iter()
            .filter(|i| i.name.to_lowercase().contains(&term))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versao_nova_comparada() {
        assert!(is_newer("v1.1.0", "1.0.0"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
    }

    #[test]
    fn demo_tem_biblioteca_e_detalhes_completos() {
        assert_eq!(demo::libraries().len(), 4);
        let details = demo::details("demo-mare");
        assert_eq!(details.name, "Maré Alta");
        assert_eq!(details.people.len(), 6);
        let source = &details.media_sources[0];
        assert_eq!(source.streams_of("Audio").len(), 2);
        assert_eq!(source.streams_of("Subtitle").len(), 3);
        assert_eq!(demo::episodes("demo-ceu", 1).len(), 5);
        assert!(!demo::search("maré").is_empty());
    }

    #[test]
    fn gradiente_gera_imagem() {
        let image = gradient_image("Maré Alta", 64, 96);
        assert_eq!(image.size(0).width.0, 64);
        assert_eq!(image.size(0).height.0, 96);
    }
}
