//! Paridade de recursos no Android: música, fotos, coleções,
//! playlists, fila, legendas remotas, aparelhos, SyncPlay básico,
//! segmentos e miniaturas do player.
//!
//! Textos da interface vêm do núcleo nos três idiomas. As poucas
//! frases que o núcleo ainda não tem usam `tr3` local, listadas no
//! relatório da rodada para entrarem na tabela do núcleo depois.

use crate::*;
use rustfin_core::{
    active_segment, ItemKind, MediaSegment, PlayQueue, PlaystateCommand,
    RemotePlayCommand, RemoteSession, RepeatMode, SyncPlayGroup,
};

/// Frase nos três idiomas que ainda não existe na tabela do núcleo.
pub fn tr3(lang: Lang, pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
    match lang {
        Lang::Pt => pt,
        Lang::En => en,
        Lang::Es => es,
    }
}

pub fn seed_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9)
}

/// Aviso passageiro na tela, some sozinho.
pub fn notice(app: &AppWindow, state: &Shared, text: String) {
    let generation = state
        .lock()
        .map(|mut s| {
            s.notice_generation += 1;
            s.notice_generation
        })
        .unwrap_or(0);
    app.set_notice_text(text.into());
    let weak = app.as_weak();
    let state = state.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(4200),
        move || {
            let current = state.lock().map(|s| s.notice_generation).unwrap_or(0);
            if current == generation {
                if let Some(app) = weak.upgrade() {
                    app.set_notice_text("".into());
                }
            }
        },
    );
    std::mem::forget(timer);
}

// ---------------------------------------------------------- legenda estilo

/// Tamanho, cor e atraso da legenda, guardados no aparelho. O núcleo
/// não tem esses campos nas preferências, então moram em arquivo
/// próprio desta tela.
#[derive(Clone, Copy)]
pub struct SubtitleStyle {
    pub scale: f32,
    pub color: usize,
    pub delay_ms: i64,
}

impl Default for SubtitleStyle {
    fn default() -> Self {
        Self {
            scale: 1.0,
            color: 0,
            delay_ms: 0,
        }
    }
}

pub const SUBTITLE_SCALES: [f32; 5] = [0.75, 0.9, 1.0, 1.25, 1.5];
pub const SUBTITLE_COLORS: [(u8, u8, u8); 5] = [
    (255, 255, 255),
    (255, 235, 59),
    (128, 222, 234),
    (165, 214, 167),
    (255, 171, 145),
];
pub const SUBTITLE_DELAYS_MS: [i64; 9] = [-2000, -1000, -500, -250, 0, 250, 500, 1000, 2000];

impl SubtitleStyle {
    pub fn sanitized(mut self) -> Self {
        if !SUBTITLE_SCALES.iter().any(|s| (s - self.scale).abs() < 0.01) {
            self.scale = 1.0;
        }
        self.color = self.color.min(SUBTITLE_COLORS.len() - 1);
        self.delay_ms = self.delay_ms.clamp(-5000, 5000);
        self
    }

    pub fn size_label(&self) -> String {
        format!("{}%", (self.scale * 100.0).round() as i64)
    }

    pub fn color_label(&self, lang: Lang) -> &'static str {
        match self.color {
            1 => tr3(lang, "Amarela", "Yellow", "Amarilla"),
            2 => tr3(lang, "Azul clara", "Light blue", "Azul claro"),
            3 => tr3(lang, "Verde clara", "Light green", "Verde claro"),
            4 => tr3(lang, "Laranja clara", "Light orange", "Naranja claro"),
            _ => tr3(lang, "Branca", "White", "Blanca"),
        }
    }

    pub fn delay_label(&self, lang: Lang) -> String {
        if self.delay_ms == 0 {
            return "0 s".into();
        }
        let seconds = self.delay_ms as f32 / 1000.0;
        let text = format!("{seconds:+.2} s");
        if lang == Lang::En {
            text
        } else {
            text.replace('.', ",")
        }
    }

    pub fn cue_color(&self) -> Color {
        let (r, g, b) = SUBTITLE_COLORS[self.color.min(SUBTITLE_COLORS.len() - 1)];
        Color::from_rgb_u8(r, g, b)
    }
}

fn subtitle_style_path() -> PathBuf {
    data_dir().join("subtitle-style.json")
}

pub fn load_subtitle_style() -> SubtitleStyle {
    let Ok(text) = std::fs::read_to_string(subtitle_style_path()) else {
        return SubtitleStyle::default();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return SubtitleStyle::default();
    };
    SubtitleStyle {
        scale: value["scale"].as_f64().unwrap_or(1.0) as f32,
        color: value["color"].as_u64().unwrap_or(0) as usize,
        delay_ms: value["delay_ms"].as_i64().unwrap_or(0),
    }
    .sanitized()
}

pub fn save_subtitle_style(style: &SubtitleStyle) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(
        subtitle_style_path(),
        serde_json::json!({
            "scale": style.scale,
            "color": style.color,
            "delay_ms": style.delay_ms,
        })
        .to_string(),
    );
}

pub fn apply_subtitle_style(app: &AppWindow, state: &Shared) {
    let (lang, style) = state
        .lock()
        .map(|s| (s.lang, s.subtitle_style))
        .unwrap_or((Lang::Pt, SubtitleStyle::default()));
    app.set_cue_font_size(17.0 * style.scale);
    app.set_cue_color(style.cue_color());
    app.set_subtitle_size_label(style.size_label().into());
    app.set_subtitle_color_label(style.color_label(lang).into());
    app.set_subtitle_delay_label(style.delay_label(lang).into());
}

/// Desloca os tempos de um VTT pelo atraso escolhido. Serve para a
/// legenda externa, nos dois sentidos, sem renegociar o stream: o
/// arquivo deslocado é local e o motor só troca a faixa.
pub fn shift_vtt(text: &str, delay_ms: i64) -> String {
    if delay_ms == 0 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if line.contains("-->") {
            let shifted: Vec<String> = line
                .split("-->")
                .map(|part| shift_vtt_time(part.trim(), delay_ms))
                .collect();
            out.push_str(&shifted.join(" --> "));
            // Ajustes depois do tempo final, como position, ficam.
            if let Some(rest) = line.split("-->").nth(1) {
                let rest = rest.trim();
                if let Some(space) = rest.find(char::is_whitespace) {
                    out.push_str(&rest[space..]);
                }
            }
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn shift_vtt_time(text: &str, delay_ms: i64) -> String {
    let token = text.split_whitespace().next().unwrap_or(text);
    let parts: Vec<&str> = token.split(':').collect();
    let (hours, minutes, seconds) = match parts.as_slice() {
        [h, m, s] => (
            h.parse::<i64>().unwrap_or(0),
            m.parse::<i64>().unwrap_or(0),
            *s,
        ),
        [m, s] => (0, m.parse::<i64>().unwrap_or(0), *s),
        _ => return token.to_string(),
    };
    let (secs, millis) = match seconds.split_once('.') {
        Some((s, ms)) => (
            s.parse::<i64>().unwrap_or(0),
            ms.parse::<i64>().unwrap_or(0),
        ),
        None => (seconds.parse::<i64>().unwrap_or(0), 0),
    };
    let total = (((hours * 60 + minutes) * 60 + secs) * 1000 + millis + delay_ms).max(0);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        total / 3_600_000,
        (total / 60_000) % 60,
        (total / 1000) % 60,
        total % 1000
    )
}

// ------------------------------------------------------------------ lista

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrowseKind {
    Albums,
    Artists,
    Songs,
    MusicVideos,
    Photos,
    PhotoAlbums,
    Collections,
    Playlists,
    AlbumTracks,
    ArtistAlbums,
    PlaylistItems,
    CollectionItems,
    PhotoAlbumItems,
}

impl BrowseKind {
    pub fn list_mode(self) -> bool {
        matches!(
            self,
            BrowseKind::Songs
                | BrowseKind::MusicVideos
                | BrowseKind::AlbumTracks
                | BrowseKind::PlaylistItems
        )
    }

    pub fn square(self) -> bool {
        matches!(
            self,
            BrowseKind::Albums
                | BrowseKind::Artists
                | BrowseKind::ArtistAlbums
                | BrowseKind::Photos
                | BrowseKind::PhotoAlbums
                | BrowseKind::PhotoAlbumItems
                | BrowseKind::Playlists
        )
    }

    fn title_key(self) -> &'static str {
        match self {
            BrowseKind::Albums | BrowseKind::ArtistAlbums => "albums",
            BrowseKind::Artists => "artists",
            BrowseKind::Songs | BrowseKind::AlbumTracks => "songs",
            BrowseKind::MusicVideos => "music",
            BrowseKind::Photos | BrowseKind::PhotoAlbumItems => "photos",
            BrowseKind::PhotoAlbums => "photo_albums",
            BrowseKind::Collections | BrowseKind::CollectionItems => "collections",
            BrowseKind::Playlists | BrowseKind::PlaylistItems => "playlists",
        }
    }

    fn chips(self) -> &'static [BrowseKind] {
        match self {
            BrowseKind::Albums | BrowseKind::Artists | BrowseKind::Songs => &[
                BrowseKind::Albums,
                BrowseKind::Artists,
                BrowseKind::Songs,
            ],
            BrowseKind::Photos | BrowseKind::PhotoAlbums => {
                &[BrowseKind::Photos, BrowseKind::PhotoAlbums]
            }
            _ => &[],
        }
    }
}

#[derive(Clone)]
pub struct BrowseState {
    pub kind: BrowseKind,
    pub parent_id: Option<String>,
    pub root_parent: Option<String>,
    pub title: String,
    pub items: Vec<Item>,
    pub can_mix: bool,
}

fn track_subtitle(item: &Item) -> String {
    let mut parts = Vec::new();
    if let Some(artist) = item.artist_label() {
        parts.push(artist);
    }
    if let Some(album) = &item.album {
        if !album.is_empty() && !parts.iter().any(|part| part == album) {
            parts.push(album.clone());
        }
    }
    if parts.is_empty() {
        if let Some(year) = item.production_year {
            parts.push(year.to_string());
        }
    }
    parts.join(" · ")
}

fn track_row(item: &Item, current: bool, playing: bool) -> TrackRow {
    TrackRow {
        id: item.id.clone().into(),
        title: item.name.clone().into(),
        subtitle: track_subtitle(item).into(),
        duration: item
            .run_time_ticks
            .filter(|ticks| *ticks > 0)
            .map(|ticks| fmt_time(ticks / 10_000))
            .unwrap_or_default()
            .into(),
        current,
        playing,
    }
}

pub fn apply_browse(app: &AppWindow, state: &Shared) {
    let (lang, browse, queue_current, playing) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.browse.clone(),
                s.queue.current().map(|item| item.id.clone()),
                s.player.as_ref().map(|p| p.playing).unwrap_or(false),
            )
        })
        .unwrap_or((Lang::Pt, None, None, false));
    let Some(browse) = browse else { return };
    app.set_browse_title(browse.title.clone().into());
    app.set_browse_count(
        if browse.items.is_empty() {
            String::new()
        } else {
            tr_count(lang, "items_count", browse.items.len() as u64)
        }
        .into(),
    );
    let chips: Vec<OptionRow> = browse
        .kind
        .chips()
        .iter()
        .map(|kind| OptionRow {
            label: tr(lang, kind.title_key()).into(),
            selected: *kind == browse.kind,
        })
        .collect();
    app.set_browse_chips(ModelRc::new(VecModel::from(chips)));
    app.set_browse_can_play(!browse.items.is_empty());
    app.set_browse_can_mix(browse.can_mix && browse.parent_id.is_some());
    app.set_browse_list_mode(browse.kind.list_mode());
    app.set_browse_square(browse.kind.square());
    if browse.kind.list_mode() {
        let rows: Vec<TrackRow> = browse
            .items
            .iter()
            .map(|item| {
                track_row(
                    item,
                    queue_current.as_deref() == Some(item.id.as_str()),
                    playing,
                )
            })
            .collect();
        app.set_browse_tracks(ModelRc::new(VecModel::from(rows)));
    }
}

fn fetch_browse(
    client: &Client<HttpTransport>,
    kind: BrowseKind,
    parent_id: Option<&str>,
    root_parent: Option<&str>,
) -> Result<Vec<Item>, Error> {
    let root = root_parent;
    let result = match kind {
        BrowseKind::Albums => client.music_albums(root, 0, 300)?,
        BrowseKind::Artists => client.music_artists(root, 0, 300)?,
        BrowseKind::Songs => client.songs(root, 0, 500)?,
        BrowseKind::MusicVideos => {
            client.items_by_kind(root, &[ItemKind::MusicVideo], 0, 300, "SortName")?
        }
        BrowseKind::Photos => client.photos(root, 0, 300)?,
        BrowseKind::PhotoAlbums => client.photo_albums(root, 0, 300)?,
        BrowseKind::Collections => client.collections(root, 0, 300)?,
        BrowseKind::Playlists => client.playlists(root, 0, 300)?,
        BrowseKind::AlbumTracks => {
            return client.album_tracks(parent_id.unwrap_or_default());
        }
        BrowseKind::ArtistAlbums => client.music_albums(parent_id, 0, 300)?,
        BrowseKind::PlaylistItems => client.playlist_items(parent_id.unwrap_or_default(), 0, 500)?,
        BrowseKind::CollectionItems => client.items(parent_id.unwrap_or_default(), 0, 300)?,
        BrowseKind::PhotoAlbumItems => client.photos(parent_id, 0, 300)?,
    };
    Ok(result.items)
}

pub fn open_browse(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    kind: BrowseKind,
    parent_id: Option<String>,
    root_parent: Option<String>,
    title: String,
    can_mix: bool,
) {
    let (lang, session, generation) = {
        let Ok(mut s) = state.lock() else { return };
        s.browse_generation += 1;
        s.browse = Some(BrowseState {
            kind,
            parent_id: parent_id.clone(),
            root_parent: root_parent.clone(),
            title: if title.is_empty() {
                tr(s.lang, kind.title_key()).into()
            } else {
                title
            },
            items: Vec::new(),
            can_mix,
        });
        (s.lang, s.session.clone(), s.browse_generation)
    };
    let Some(session) = session else { return };
    if let Some(app) = weak.upgrade() {
        app.set_show_browse(true);
        app.set_browse_loading(true);
        app.set_browse_status("".into());
        app.set_browse_rows(ModelRc::new(VecModel::from(Vec::<GridRow>::new())));
        app.set_browse_tracks(ModelRc::new(VecModel::from(Vec::<TrackRow>::new())));
        apply_browse(&app, &state);
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let transport = HttpTransport::with_timeout(10);
        let result = fetch_browse(
            &client,
            kind,
            parent_id.as_deref(),
            root_parent.as_deref(),
        );
        match result {
            Ok(items) => {
                let mut cards = cards_without_images(lang, &items, false, 1);
                // Subtítulo de música e foto na grade.
                for (item, card) in items.iter().zip(cards.iter_mut()) {
                    let subtitle = track_subtitle(item);
                    if !subtitle.is_empty() {
                        card.subtitle = subtitle;
                    }
                }
                let apply = |cards: &[CardData],
                             items: &[Item],
                             weak: &slint::Weak<AppWindow>,
                             state: &Shared| {
                    let cards = cards.to_vec();
                    let items = items.to_vec();
                    let weak = weak.clone();
                    let state = state.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        let current = state.lock().map(|s| s.browse_generation).unwrap_or(0);
                        if current != generation {
                            return;
                        }
                        if let Ok(mut s) = state.lock() {
                            if let Some(browse) = &mut s.browse {
                                browse.items = items;
                            }
                        }
                        if let Some(app) = weak.upgrade() {
                            app.set_browse_loading(false);
                            app.set_browse_rows(ModelRc::new(VecModel::from(to_rows(&cards))));
                            let empty = cards.is_empty();
                            app.set_browse_status(
                                if empty {
                                    tr3(
                                        lang,
                                        "Nada por aqui ainda.",
                                        "Nothing here yet.",
                                        "Nada por aquí todavía.",
                                    )
                                } else {
                                    ""
                                }
                                .into(),
                            );
                            apply_browse(&app, &state);
                        }
                    });
                };
                apply(&cards, &items, &weak, &state);
                if !kind.list_mode() {
                    fill_images(&client, &transport, &items, &mut cards, "Primary", 300);
                    apply(&cards, &items, &weak, &state);
                }
            }
            Err(error) => {
                let _ = slint::invoke_from_event_loop(move || {
                    let current = state.lock().map(|s| s.browse_generation).unwrap_or(0);
                    if current != generation {
                        return;
                    }
                    if let Some(app) = weak.upgrade() {
                        app.set_browse_loading(false);
                        app.set_browse_status(error_text(lang, &error).into());
                    }
                });
            }
        }
    });
}

pub fn browse_chip(weak: slint::Weak<AppWindow>, state: Shared, index: usize) {
    let (kind, root_parent) = state
        .lock()
        .ok()
        .and_then(|s| {
            let browse = s.browse.as_ref()?;
            let kind = browse.kind.chips().get(index).copied()?;
            Some((kind, browse.root_parent.clone()))
        })
        .unwrap_or((BrowseKind::Albums, None));
    open_browse(weak, state, kind, None, root_parent, String::new(), false);
}

/// Itens tocáveis da lista atual, buscando dentro dos recipientes
/// quando a grade é de álbuns, playlists ou coleções.
fn playable_for_browse(
    client: &Client<HttpTransport>,
    browse: &BrowseState,
) -> Vec<Item> {
    match browse.kind {
        BrowseKind::Songs
        | BrowseKind::MusicVideos
        | BrowseKind::AlbumTracks
        | BrowseKind::PlaylistItems
        | BrowseKind::CollectionItems => browse
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item.kind(),
                    ItemKind::Audio
                        | ItemKind::MusicVideo
                        | ItemKind::Movie
                        | ItemKind::Episode
                )
            })
            .cloned()
            .collect(),
        BrowseKind::Albums | BrowseKind::Artists => client
            .songs(browse.root_parent.as_deref(), 0, 500)
            .map(|result| result.items)
            .unwrap_or_default(),
        BrowseKind::ArtistAlbums => browse
            .parent_id
            .as_deref()
            .and_then(|id| client.songs(Some(id), 0, 500).ok())
            .map(|result| result.items)
            .unwrap_or_default(),
        BrowseKind::Playlists => {
            let mut items = Vec::new();
            for playlist in browse.items.iter().take(20) {
                if let Ok(result) = client.playlist_items(&playlist.id, 0, 200) {
                    items.extend(result.items);
                }
            }
            items
        }
        BrowseKind::Collections => {
            let mut items = Vec::new();
            for collection in browse.items.iter().take(20) {
                if let Ok(result) = client.items(&collection.id, 0, 200) {
                    items.extend(result.items);
                }
            }
            items
        }
        BrowseKind::Photos | BrowseKind::PhotoAlbums | BrowseKind::PhotoAlbumItems => Vec::new(),
    }
}

pub fn browse_action(weak: slint::Weak<AppWindow>, state: Shared, action: i32) {
    let (lang, session, browse) = state
        .lock()
        .map(|s| (s.lang, s.session.clone(), s.browse.clone()))
        .unwrap_or((Lang::Pt, None, None));
    let (Some(session), Some(browse)) = (session, browse) else {
        return;
    };
    // Fotos: tocar tudo é apresentação.
    if matches!(
        browse.kind,
        BrowseKind::Photos | BrowseKind::PhotoAlbumItems
    ) && action != 2
    {
        open_photo(weak, state, browse.items.clone(), 0, true);
        return;
    }
    if browse.kind == BrowseKind::PhotoAlbums && action != 2 {
        let weak2 = weak.clone();
        let state2 = state.clone();
        std::thread::spawn(move || {
            let client = client_for(&session);
            let photos = client
                .photos(browse.root_parent.as_deref(), 0, 300)
                .map(|result| result.items)
                .unwrap_or_default();
            let _ = slint::invoke_from_event_loop(move || {
                open_photo(weak2, state2, photos, 0, true);
            });
        });
        return;
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let items = if action == 3 {
            match browse.parent_id.as_deref() {
                Some(id) => client.instant_mix(id, 100).unwrap_or_default(),
                None => Vec::new(),
            }
        } else {
            playable_for_browse(&client, &browse)
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            if items.is_empty() {
                notice(
                    &app,
                    &state,
                    tr3(
                        lang,
                        "Nada tocável nesta lista.",
                        "Nothing playable in this list.",
                        "Nada reproducible en esta lista.",
                    )
                    .into(),
                );
                return;
            }
            match action {
                0 => start_queue(weak.clone(), state.clone(), items, 0, false),
                1 => start_queue(weak.clone(), state.clone(), items, 0, true),
                2 => add_to_queue(&app, &state, items),
                _ => start_queue(weak.clone(), state.clone(), items, 0, false),
            }
        });
    });
}

pub fn browse_track(weak: slint::Weak<AppWindow>, state: Shared, index: usize) {
    let items = state
        .lock()
        .ok()
        .and_then(|s| s.browse.as_ref().map(|browse| browse.items.clone()))
        .unwrap_or_default();
    if index < items.len() {
        start_queue(weak, state, items, index, false);
    }
}

pub fn browse_add(app: &AppWindow, state: &Shared, index: usize) {
    let item = state.lock().ok().and_then(|s| {
        s.browse
            .as_ref()
            .and_then(|browse| browse.items.get(index).cloned())
    });
    if let Some(item) = item {
        add_to_queue(app, state, vec![item]);
    }
}

// ------------------------------------------------------------------- fila

pub fn apply_queue(app: &AppWindow, state: &Shared) {
    let (lang, queue, playing) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.queue.clone(),
                s.player.as_ref().map(|p| p.playing).unwrap_or(false),
            )
        })
        .unwrap_or((Lang::Pt, PlayQueue::default(), false));
    let rows: Vec<TrackRow> = queue
        .items()
        .iter()
        .enumerate()
        .map(|(index, item)| {
            track_row(item, index == queue.current_index(), playing)
        })
        .collect();
    app.set_queue_rows(ModelRc::new(VecModel::from(rows)));
    app.set_queue_shuffle_on(queue.shuffle);
    let repeat_label = match queue.repeat {
        RepeatMode::Off => tr(lang, "repeat_off"),
        RepeatMode::All => tr(lang, "repeat_all"),
        RepeatMode::One => tr(lang, "repeat_one"),
    };
    app.set_queue_repeat_label(repeat_label.into());
    // Mini player acompanha a fila quando a música está minimizada.
    let (show_mini, title, subtitle, progress) = state
        .lock()
        .map(|s| {
            let player = s.player.as_ref();
            let audio = player.map(|p| p.audio_only).unwrap_or(false);
            let show = audio && !app.get_show_player() && !s.queue.is_empty();
            (
                show,
                player.map(|p| p.title.clone()).unwrap_or_default(),
                player.map(|p| p.subtitle.clone()).unwrap_or_default(),
                player
                    .filter(|p| p.duration_ms > 0)
                    .map(|p| (p.position_ms as f32 / p.duration_ms as f32).clamp(0.0, 1.0))
                    .unwrap_or(0.0),
            )
        })
        .unwrap_or((false, String::new(), String::new(), 0.0));
    app.set_show_mini(show_mini);
    app.set_mini_title(title.into());
    app.set_mini_subtitle(subtitle.into());
    app.set_mini_playing(playing);
    app.set_mini_progress(progress);
}

pub fn start_queue(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    items: Vec<Item>,
    start: usize,
    shuffled: bool,
) {
    if items.is_empty() {
        return;
    }
    if let Ok(mut s) = state.lock() {
        let repeat = s.queue.repeat;
        s.queue = PlayQueue::new(items, start);
        s.queue.repeat = repeat;
        if shuffled {
            s.queue.set_shuffle(true, seed_now());
        }
    }
    play_queue_current(weak, state);
}

pub fn play_queue_current(weak: slint::Weak<AppWindow>, state: Shared) {
    let item = state
        .lock()
        .ok()
        .and_then(|s| s.queue.current().cloned());
    let Some(item) = item else { return };
    if let Some(app) = weak.upgrade() {
        app.set_show_queue(false);
        apply_queue(&app, &state);
        apply_browse(&app, &state);
    }
    start_playback_opts(weak, state, item.id.clone(), None, None, true);
}

pub fn add_to_queue(app: &AppWindow, state: &Shared, items: Vec<Item>) {
    let lang = lang_of(state);
    let count = items.len();
    if let Ok(mut s) = state.lock() {
        for item in items {
            s.queue.push(item);
        }
    }
    apply_queue(app, state);
    notice(
        app,
        state,
        match lang {
            Lang::Pt => format!("{count} item(ns) na fila."),
            Lang::En => format!("{count} item(s) in the queue."),
            Lang::Es => format!("{count} elemento(s) en la cola."),
        },
    );
}

/// Avanço por fim de faixa. Repetir uma reinicia a mesma.
pub fn queue_advance_ended(weak: slint::Weak<AppWindow>, state: Shared) {
    let repeat_one = state
        .lock()
        .map(|s| s.queue.repeat == RepeatMode::One)
        .unwrap_or(false);
    if repeat_one {
        bridge::seek_to(0);
        bridge::resume();
        if let Ok(mut s) = state.lock() {
            if let Some(player) = &mut s.player {
                player.position_ms = 0;
                player.playing = true;
                player.ended_handled = false;
            }
        }
        return;
    }
    queue_step(weak, state, true, true);
}

/// Passo manual ou por fim de faixa. Manual ignora repetir uma.
pub fn queue_step(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    forward: bool,
    from_ended: bool,
) {
    let next = {
        let Ok(mut s) = state.lock() else { return };
        if forward {
            let repeat = s.queue.repeat;
            if repeat == RepeatMode::One {
                s.queue.repeat = RepeatMode::Off;
            }
            let next = s.queue.next().cloned();
            s.queue.repeat = repeat;
            next
        } else {
            s.queue.previous().cloned()
        }
    };
    match next {
        Some(_) => play_queue_current(weak, state),
        None => {
            if let Some(app) = weak.upgrade() {
                if from_ended {
                    app.set_player_playing(false);
                    app.set_show_mini(false);
                }
                apply_queue(&app, &state);
            }
            if let Ok(mut s) = state.lock() {
                if let Some(player) = &mut s.player {
                    player.playing = false;
                }
            }
        }
    }
}

pub fn queue_previous(weak: slint::Weak<AppWindow>, state: Shared) {
    let position = state
        .lock()
        .ok()
        .and_then(|s| s.player.as_ref().map(|p| p.position_ms))
        .unwrap_or(0);
    if position > 3000 {
        bridge::seek_to(0);
        if let Ok(mut s) = state.lock() {
            if let Some(player) = &mut s.player {
                player.position_ms = 0;
            }
        }
        return;
    }
    queue_step(weak, state, false, false);
}

pub fn queue_remove(app: &AppWindow, state: &Shared, index: usize) {
    if let Ok(mut s) = state.lock() {
        let mut items: Vec<Item> = s.queue.items().to_vec();
        if index >= items.len() {
            return;
        }
        let current = s.queue.current_index();
        let shuffle = s.queue.shuffle;
        let repeat = s.queue.repeat;
        items.remove(index);
        let next_current = if items.is_empty() {
            0
        } else if index < current {
            current - 1
        } else {
            current.min(items.len() - 1)
        };
        s.queue = PlayQueue::new(items, next_current);
        s.queue.shuffle = shuffle;
        s.queue.repeat = repeat;
    }
    apply_queue(app, state);
}

pub fn queue_toggle_shuffle(app: &AppWindow, state: &Shared) {
    if let Ok(mut s) = state.lock() {
        let next = !s.queue.shuffle;
        s.queue.set_shuffle(next, seed_now());
    }
    apply_queue(app, state);
}

pub fn queue_cycle_repeat(app: &AppWindow, state: &Shared) {
    if let Ok(mut s) = state.lock() {
        s.queue.repeat = match s.queue.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
    }
    apply_queue(app, state);
}

// ------------------------------------------------------------------- foto

#[derive(Clone)]
pub struct PhotoState {
    pub items: Vec<Item>,
    pub index: usize,
    pub playing: bool,
    pub last_step: std::time::Instant,
}

pub fn open_photo(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    items: Vec<Item>,
    index: usize,
    playing: bool,
) {
    if items.is_empty() {
        return;
    }
    let index = index.min(items.len() - 1);
    if let Ok(mut s) = state.lock() {
        s.photo = Some(PhotoState {
            items,
            index,
            playing,
            last_step: std::time::Instant::now(),
        });
    }
    if let Some(app) = weak.upgrade() {
        app.set_show_photo(true);
        app.set_photo_playing(playing);
    }
    load_photo(weak, state);
}

pub fn load_photo(weak: slint::Weak<AppWindow>, state: Shared) {
    let (session, item, index, total) = state
        .lock()
        .map(|s| {
            let photo = s.photo.as_ref();
            (
                s.session.clone(),
                photo.and_then(|p| p.items.get(p.index).cloned()),
                photo.map(|p| p.index).unwrap_or(0),
                photo.map(|p| p.items.len()).unwrap_or(0),
            )
        })
        .unwrap_or((None, None, 0, 0));
    let (Some(session), Some(item)) = (session, item) else {
        return;
    };
    if let Some(app) = weak.upgrade() {
        app.set_photo_title(item.name.clone().into());
        app.set_photo_counter(format!("{} / {}", index + 1, total).into());
        app.set_photo_has_image(false);
    }
    let item_id = item.id.clone();
    std::thread::spawn(move || {
        let client = client_for(&session);
        let transport = HttpTransport::with_timeout(12);
        let tag = item.image_tags.get("Primary").map(|s| s.as_str());
        let url = client.image_url(&item_id, "Primary", 1600, tag);
        let pixels = transport.image_cached(&url);
        let _ = slint::invoke_from_event_loop(move || {
            let current = state.lock().ok().and_then(|s| {
                s.photo
                    .as_ref()
                    .and_then(|p| p.items.get(p.index).map(|item| item.id.clone()))
            });
            if current.as_deref() != Some(item_id.as_str()) {
                return;
            }
            if let Some(app) = weak.upgrade() {
                if let Some(pixels) = pixels {
                    app.set_photo_image(Image::from_rgba8(pixels));
                    app.set_photo_has_image(true);
                }
            }
        });
    });
}

pub fn photo_step(weak: slint::Weak<AppWindow>, state: Shared, step: i32) {
    if let Ok(mut s) = state.lock() {
        if let Some(photo) = &mut s.photo {
            if photo.items.is_empty() {
                return;
            }
            let len = photo.items.len() as i32;
            photo.index = (photo.index as i32 + step).rem_euclid(len) as usize;
            photo.last_step = std::time::Instant::now();
        }
    }
    load_photo(weak, state);
}

// ------------------------------------------------- aparelhos e SyncPlay

#[derive(Clone, Default)]
pub struct DevicesState {
    pub sessions: Vec<RemoteSession>,
    pub groups: Vec<SyncPlayGroup>,
    pub joined_group: Option<String>,
    pub pending_item: Option<Item>,
    pub section: i32,
    pub last_sync_poll: Option<std::time::Instant>,
}

pub fn apply_devices(app: &AppWindow, state: &Shared) {
    let (lang, devices) = state
        .lock()
        .map(|s| (s.lang, s.devices.clone()))
        .unwrap_or((Lang::Pt, DevicesState::default()));
    app.set_devices_section(devices.section);
    app.set_pending_item_title(
        devices
            .pending_item
            .as_ref()
            .map(|item| item.name.clone())
            .unwrap_or_default()
            .into(),
    );
    let sessions: Vec<SessionRow> = devices
        .sessions
        .iter()
        .map(|session| {
            let now = session
                .now_playing_item
                .as_ref()
                .map(|item| {
                    format!(
                        "{}: {}",
                        tr(lang, "now_playing"),
                        item.name
                    )
                })
                .unwrap_or_default();
            let state_label = match &session.play_state {
                Some(play) if session.now_playing_item.is_some() => {
                    let mut parts = vec![if play.is_paused {
                        tr(lang, "paused").to_string()
                    } else {
                        tr(lang, "now_playing").to_string()
                    }];
                    if let Some(volume) = play.volume_level {
                        parts.push(format!("{} {volume}%", tr(lang, "volume")));
                    }
                    if play.is_muted {
                        parts.push(tr(lang, "mute").to_string());
                    }
                    parts.join(" · ")
                }
                _ => String::new(),
            };
            SessionRow {
                label: session.label().into(),
                subtitle: now.into(),
                state_label: state_label.into(),
                controllable: session.controllable(),
            }
        })
        .collect();
    app.set_session_rows(ModelRc::new(VecModel::from(sessions)));
    let groups: Vec<SyncRow> = devices
        .groups
        .iter()
        .map(|group| SyncRow {
            label: if group.group_name.is_empty() {
                tr(lang, "syncplay").to_string()
            } else {
                group.group_name.clone()
            }
            .into(),
            subtitle: format!(
                "{} · {}",
                tr_count(lang, "participants_count", group.participants.len() as u64),
                group.state
            )
            .into(),
            joined: devices.joined_group.as_deref() == Some(group.group_id.as_str()),
        })
        .collect();
    app.set_sync_rows(ModelRc::new(VecModel::from(groups)));
    app.set_syncplay_joined(devices.joined_group.is_some());
    app.set_chromecast_note(
        tr3(
            lang,
            "Inviável sem o SDK pesado do Google Cast neste pacote: descoberta, canal com o receptor e aplicativo receptor registrado não entram aqui. Use os aparelhos Jellyfin acima para tocar em outro cliente da rede.",
            "Not feasible without the heavy Google Cast SDK in this package: discovery, the receiver channel and a registered receiver app are not included. Use the Jellyfin devices above to play on another client on the network.",
            "No viable sin el SDK pesado de Google Cast en este paquete: descubrimiento, canal con el receptor y aplicación receptora registrada no entran aquí. Usa los dispositivos Jellyfin de arriba para reproducir en otro cliente de la red.",
        )
        .into(),
    );
    app.set_syncplay_note(
        tr3(
            lang,
            "SyncPlay básico pelo REST: criar, entrar, sair, fila, pausar, retomar e parar. A sincronia fina de relógio chega por WebSocket no cliente oficial e não está nesta tela, então pode haver diferença de segundos entre aparelhos.",
            "Basic SyncPlay over REST: create, join, leave, queue, pause, resume and stop. Fine clock sync arrives over WebSocket in the official client and is not in this screen, so devices may drift by seconds.",
            "SyncPlay básico por REST: crear, unirse, salir, cola, pausar, reanudar y detener. La sincronía fina de reloj llega por WebSocket en el cliente oficial y no está en esta pantalla, así que puede haber segundos de diferencia.",
        )
        .into(),
    );
}

pub fn open_devices(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    section: i32,
    pending_item: Option<Item>,
) {
    if let Ok(mut s) = state.lock() {
        s.devices.section = section;
        if pending_item.is_some() {
            s.devices.pending_item = pending_item;
        }
    }
    if let Some(app) = weak.upgrade() {
        app.set_show_devices(true);
        apply_devices(&app, &state);
    }
    refresh_devices(weak, state);
}

pub fn refresh_devices(weak: slint::Weak<AppWindow>, state: Shared) {
    let (lang, session) = state
        .lock()
        .map(|s| (s.lang, s.session.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(session) = session else { return };
    if let Some(app) = weak.upgrade() {
        app.set_devices_status(tr(lang, "loading").into());
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let own_device = session.device_id.clone();
        let sessions = client.remote_sessions().map(|list| {
            list.into_iter()
                .filter(|remote| remote.device_id.as_deref() != Some(own_device.as_str()))
                .collect::<Vec<_>>()
        });
        let groups = client.syncplay_groups();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut status = String::new();
            if let Ok(mut s) = state.lock() {
                match sessions {
                    Ok(list) => {
                        if list.is_empty() {
                            status = tr3(
                                lang,
                                "Nenhum outro aparelho controlável na rede.",
                                "No other controllable device on the network.",
                                "Ningún otro dispositivo controlable en la red.",
                            )
                            .into();
                        }
                        s.devices.sessions = list;
                    }
                    Err(error) => status = error_text(lang, &error),
                }
                match groups {
                    Ok(list) => {
                        if list.is_empty() && s.devices.section == 1 {
                            status = tr(lang, "no_syncplay_groups").into();
                        }
                        s.devices.groups = list;
                    }
                    Err(error) => {
                        if status.is_empty() {
                            status = error_text(lang, &error);
                        }
                    }
                }
            }
            app.set_devices_status(status.into());
            apply_devices(&app, &state);
        });
    });
}

fn device_thread<F>(weak: slint::Weak<AppWindow>, state: Shared, action: F)
where
    F: FnOnce(&Client<HttpTransport>) -> Result<(), Error> + Send + 'static,
{
    let (lang, session) = state
        .lock()
        .map(|s| (s.lang, s.session.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(session) = session else { return };
    std::thread::spawn(move || {
        let client = client_for(&session);
        let result = action(&client);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                if let Err(error) = result {
                    notice(&app, &state, error_text(lang, &error));
                }
            }
            refresh_devices(weak, state);
        });
    });
}

pub fn session_action(weak: slint::Weak<AppWindow>, state: Shared, index: usize, action: i32) {
    let (lang, session_row, pending) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.devices.sessions.get(index).cloned(),
                s.devices.pending_item.clone(),
            )
        })
        .unwrap_or((Lang::Pt, None, None));
    let Some(remote) = session_row else { return };
    let session_id = remote.id.clone();
    let volume = remote
        .play_state
        .as_ref()
        .and_then(|play| play.volume_level)
        .unwrap_or(50);
    let muted = remote
        .play_state
        .as_ref()
        .map(|play| play.is_muted)
        .unwrap_or(false);
    if let Some(app) = weak.upgrade() {
        let text = match action {
            7 | 8 => format!("{}: {}", tr(lang, "play_on_device"), remote.label()),
            _ => format!("{}: {}", tr(lang, "remote_control"), remote.label()),
        };
        notice(&app, &state, text);
    }
    device_thread(weak, state, move |client| match action {
        0 => client.remote_playstate(&session_id, PlaystateCommand::PlayPause, None),
        1 => client.remote_playstate(&session_id, PlaystateCommand::Stop, None),
        2 => client.remote_playstate(&session_id, PlaystateCommand::NextTrack, None),
        3 => client.remote_playstate(&session_id, PlaystateCommand::PreviousTrack, None),
        4 => client.remote_set_volume(&session_id, (volume - 10).clamp(0, 100) as u8),
        5 => client.remote_set_volume(&session_id, (volume + 10).clamp(0, 100) as u8),
        6 => client.remote_set_muted(&session_id, !muted),
        7 | 8 => match pending {
            Some(item) => client.remote_play(
                &session_id,
                &[item.id.as_str()],
                if action == 7 {
                    RemotePlayCommand::PlayNow
                } else {
                    RemotePlayCommand::PlayLast
                },
                None,
            ),
            None => Ok(()),
        },
        _ => Ok(()),
    });
}

pub fn sync_action(weak: slint::Weak<AppWindow>, state: Shared, index: usize) {
    let (group, joined) = state
        .lock()
        .map(|s| {
            (
                s.devices.groups.get(index).cloned(),
                s.devices.joined_group.clone(),
            )
        })
        .unwrap_or((None, None));
    let Some(group) = group else { return };
    let group_id = group.group_id.clone();
    let leaving = joined.as_deref() == Some(group_id.as_str());
    if let Ok(mut s) = state.lock() {
        s.devices.joined_group = if leaving {
            None
        } else {
            Some(group_id.clone())
        };
    }
    if let Some(app) = weak.upgrade() {
        apply_devices(&app, &state);
    }
    device_thread(weak, state, move |client| {
        if leaving {
            client.syncplay_leave_group()
        } else {
            client.syncplay_join_group(&group_id)
        }
    });
}

pub fn sync_create(weak: slint::Weak<AppWindow>, state: Shared, name: String) {
    let (lang, session, user_name) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.session
                    .as_ref()
                    .map(|session| session.user_name.clone())
                    .unwrap_or_default(),
            )
        })
        .unwrap_or((Lang::Pt, None, String::new()));
    let Some(session) = session else { return };
    let name = if name.trim().is_empty() {
        if user_name.is_empty() {
            "RustFin".to_string()
        } else {
            format!("RustFin · {user_name}")
        }
    } else {
        name.trim().to_string()
    };
    std::thread::spawn(move || {
        let client = client_for(&session);
        let result = client.syncplay_create_group(&name);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                match result {
                    Ok(group) => {
                        if let Ok(mut s) = state.lock() {
                            s.devices.joined_group = Some(group.group_id.clone());
                        }
                        notice(
                            &app,
                            &state,
                            format!("{}: {}", tr(lang, "syncplay"), group.group_name),
                        );
                    }
                    Err(error) => notice(&app, &state, error_text(lang, &error)),
                }
                apply_devices(&app, &state);
            }
            refresh_devices(weak, state);
        });
    });
}

/// Comandos do grupo: 0 pausar, 1 retomar, 2 parar, 4 mandar a fila.
pub fn sync_command(weak: slint::Weak<AppWindow>, state: Shared, action: i32) {
    let (queue_ids, queue_index, player_item, position_ticks) = state
        .lock()
        .map(|s| {
            (
                s.queue
                    .items()
                    .iter()
                    .map(|item| item.id.clone())
                    .collect::<Vec<_>>(),
                s.queue.current_index() as i64,
                s.player.as_ref().map(|p| p.item_id.clone()),
                s.player
                    .as_ref()
                    .map(|p| p.position_ms * 10_000)
                    .unwrap_or(0),
            )
        })
        .unwrap_or((Vec::new(), 0, None, 0));
    device_thread(weak, state, move |client| match action {
        0 => client.syncplay_pause(),
        1 => client.syncplay_unpause(),
        2 => client.syncplay_stop(),
        4 => {
            let from_queue = !queue_ids.is_empty();
            let ids: Vec<String> = if from_queue {
                queue_ids
            } else if let Some(item) = player_item {
                vec![item]
            } else {
                Vec::new()
            };
            if ids.is_empty() {
                return Ok(());
            }
            let refs: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
            let position = if from_queue { queue_index } else { 0 };
            client.syncplay_set_queue(&refs, position, position_ticks)
        }
        _ => Ok(()),
    });
}

/// Espelha pausa, retomada e busca locais no grupo, quando entrou em
/// um. É o básico pelo REST, sem relógio fino.
pub fn syncplay_mirror(state: &Shared, action: i32, position_ticks: i64) {
    let (joined, session) = state
        .lock()
        .map(|s| (s.devices.joined_group.clone(), s.session.clone()))
        .unwrap_or((None, None));
    if joined.is_none() {
        return;
    }
    let Some(session) = session else { return };
    std::thread::spawn(move || {
        let client = client_for(&session);
        let _ = match action {
            0 => client.syncplay_pause(),
            1 => client.syncplay_unpause(),
            2 => client.syncplay_seek(position_ticks),
            3 => client.syncplay_stop(),
            _ => Ok(()),
        };
    });
}

/// Polling leve do grupo: se o grupo pausou e aqui toca, pausa; se o
/// grupo retomou e aqui está pausado, retoma. Sem WebSocket é
/// aproximação declarada na tela.
pub fn syncplay_poll(app: &AppWindow, state: &Shared) {
    let (joined, session, due) = state
        .lock()
        .map(|mut s| {
            let due = s
                .devices
                .last_sync_poll
                .map(|last| last.elapsed() >= std::time::Duration::from_secs(5))
                .unwrap_or(true);
            if due {
                s.devices.last_sync_poll = Some(std::time::Instant::now());
            }
            (
                s.devices.joined_group.clone(),
                s.session.clone(),
                due,
            )
        })
        .unwrap_or((None, None, false));
    let (Some(group_id), Some(session)) = (joined, session) else {
        return;
    };
    if !due || !app.get_show_player() {
        return;
    }
    let weak = app.as_weak();
    let state = state.clone();
    std::thread::spawn(move || {
        let client = client_for(&session);
        let Ok(group) = client.syncplay_group(&group_id) else {
            return;
        };
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            let playing = state
                .lock()
                .ok()
                .and_then(|s| s.player.as_ref().map(|p| p.playing))
                .unwrap_or(false);
            if group.state == "Paused" && playing {
                bridge::pause();
                app.set_player_playing(false);
                if let Ok(mut s) = state.lock() {
                    if let Some(player) = &mut s.player {
                        player.playing = false;
                    }
                }
            } else if group.is_playing() && !playing {
                bridge::resume();
                app.set_player_playing(true);
                if let Ok(mut s) = state.lock() {
                    if let Some(player) = &mut s.player {
                        player.playing = true;
                    }
                }
            }
        });
    });
}

// -------------------------------------------------------- legendas remotas

pub fn remote_subtitle_language(state: &Shared) -> String {
    state
        .lock()
        .map(|s| {
            if s.prefs.subtitle_lang.len() == 3 && s.prefs.subtitle_lang != "off" {
                s.prefs.subtitle_lang.clone()
            } else {
                match s.lang {
                    Lang::Pt => "por".into(),
                    Lang::En => "eng".into(),
                    Lang::Es => "spa".into(),
                }
            }
        })
        .unwrap_or_else(|_| "por".into())
}

pub fn search_remote_subtitles(weak: slint::Weak<AppWindow>, state: Shared, item_id: String) {
    let (lang, session) = state
        .lock()
        .map(|s| (s.lang, s.session.clone()))
        .unwrap_or((Lang::Pt, None));
    let Some(session) = session else { return };
    let language = remote_subtitle_language(&state);
    if let Some(app) = weak.upgrade() {
        notice(
            &app,
            &state,
            format!(
                "{} ({})",
                tr(lang, "search_remote_subtitles"),
                language.to_uppercase()
            ),
        );
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let result = client.search_remote_subtitles(&item_id, &language);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match result {
                Ok(list) if !list.is_empty() => {
                    if let Ok(mut s) = state.lock() {
                        s.remote_subs = list;
                        s.remote_sub_item = item_id;
                    }
                    open_sheet(&app, &state, 5);
                }
                Ok(_) => notice(&app, &state, tr(lang, "no_remote_subtitles").into()),
                Err(error) => notice(&app, &state, error_text(lang, &error)),
            }
        });
    });
}

pub fn download_remote_subtitle(weak: slint::Weak<AppWindow>, state: Shared, index: usize) {
    let (lang, session, item_id, subtitle) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.remote_sub_item.clone(),
                s.remote_subs.get(index).cloned(),
            )
        })
        .unwrap_or((Lang::Pt, None, String::new(), None));
    let (Some(session), Some(subtitle)) = (session, subtitle) else {
        return;
    };
    let Some(subtitle_id) = subtitle.id.clone() else {
        return;
    };
    if let Some(app) = weak.upgrade() {
        notice(
            &app,
            &state,
            format!("{}: {}", tr(lang, "download_subtitle"), subtitle.label()),
        );
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let result = client.download_remote_subtitle(&item_id, &subtitle_id);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = weak.upgrade() else { return };
            match result {
                Ok(()) => {
                    notice(&app, &state, tr(lang, "subtitle_downloaded").into());
                    // Player aberto rebusca só as faixas de legenda,
                    // sem reiniciar o filme. Detalhes abertos
                    // recarregam para a faixa nova aparecer.
                    if app.get_show_player() {
                        crate::refresh_subtitle_tracks(weak.clone(), state.clone(), true, false);
                    } else if app.get_show_details() {
                        let title = app.get_details_title().to_string();
                        open_details(weak.clone(), state.clone(), item_id, title);
                    }
                }
                Err(error) => notice(&app, &state, error_text(lang, &error)),
            }
        });
    });
}

// ------------------------------------------- segmentos e miniatura player

pub fn segment_skip_label(lang: Lang, segment: &MediaSegment) -> Option<&'static str> {
    if segment.is_intro() {
        Some(tr(lang, "skip_intro"))
    } else if segment.is_credits() {
        Some(tr(lang, "skip_credits"))
    } else if segment.kind() == Some(rustfin_core::MediaSegmentType::Recap) {
        Some(tr(lang, "skip_recap"))
    } else {
        None
    }
}

/// Atualiza o botão de pular conforme a posição. Chamado no relógio
/// do player, meio segundo.
pub fn update_skip_button(app: &AppWindow, state: &Shared) {
    let (lang, active) = state
        .lock()
        .map(|s| {
            let active = s.player.as_ref().and_then(|player| {
                active_segment(&player.segments, player.position_ms * 10_000)
                    .filter(|segment| {
                        player.dismissed_segment.as_deref() != Some(segment.id.as_str())
                    })
                    .and_then(|segment| segment_skip_label(s.lang, segment))
                    .map(|label| label.to_string())
            });
            (s.lang, active)
        })
        .unwrap_or((Lang::Pt, None));
    let _ = lang;
    match active {
        Some(label) => {
            app.set_skip_label(label.into());
            app.set_show_skip(true);
        }
        None => app.set_show_skip(false),
    }
}

pub fn skip_segment(app: &AppWindow, state: &Shared) {
    let target = state.lock().ok().and_then(|s| {
        let player = s.player.as_ref()?;
        active_segment(&player.segments, player.position_ms * 10_000)
            .map(|segment| segment.skip_target_ticks() / 10_000)
    });
    if let Some(target) = target {
        bridge::seek_to(target);
        if let Ok(mut s) = state.lock() {
            if let Some(player) = &mut s.player {
                player.position_ms = target;
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
        app.set_show_skip(false);
        syncplay_mirror(state, 2, target * 10_000);
    }
}

pub fn dismiss_segment(app: &AppWindow, state: &Shared) {
    if let Ok(mut s) = state.lock() {
        if let Some(player) = &mut s.player {
            player.dismissed_segment = active_segment(
                &player.segments,
                player.position_ms * 10_000,
            )
            .map(|segment| segment.id.clone());
        }
    }
    app.set_show_skip(false);
}

/// Recorta a miniatura da folha do trickplay.
pub fn crop_pixels(source: &Pixels, x: i64, y: i64, width: i64, height: i64) -> Option<Pixels> {
    let (source_width, source_height) = (source.width() as i64, source.height() as i64);
    if x < 0 || y < 0 || width <= 0 || height <= 0 {
        return None;
    }
    let width = width.min(source_width - x);
    let height = height.min(source_height - y);
    if width <= 0 || height <= 0 {
        return None;
    }
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, height as u32);
    let source_bytes = source.as_bytes();
    let out_bytes = out.make_mut_bytes();
    let row_bytes = (width * 4) as usize;
    for row in 0..height {
        let source_offset = (((y + row) * source_width + x) * 4) as usize;
        let out_offset = (row * width * 4) as usize;
        out_bytes[out_offset..out_offset + row_bytes]
            .copy_from_slice(&source_bytes[source_offset..source_offset + row_bytes]);
    }
    Some(out)
}

/// Arrastar a barra: mostra horário e miniatura sem buscar ainda.
/// A busca acontece ao soltar, no clique da área.
pub fn player_scrub(weak: slint::Weak<AppWindow>, state: Shared, fraction: f32) {
    let fraction = fraction.clamp(0.0, 1.0);
    let (session, item_id, duration_ms, trickplay) = state
        .lock()
        .map(|s| {
            let player = s.player.as_ref();
            (
                s.session.clone(),
                player.map(|p| p.item_id.clone()).unwrap_or_default(),
                player.map(|p| p.duration_ms).unwrap_or(0),
                player.and_then(|p| p.trickplay.clone()),
            )
        })
        .unwrap_or((None, String::new(), 0, None));
    if duration_ms <= 0 {
        return;
    }
    let position_ms = (fraction as f64 * duration_ms as f64) as i64;
    if let Some(app) = weak.upgrade() {
        app.set_show_thumb(true);
        app.set_thumb_fraction(fraction);
        app.set_thumb_label(fmt_time(position_ms).into());
        if let Ok(mut s) = state.lock() {
            if let Some(player) = &mut s.player {
                player.controls_until =
                    std::time::Instant::now() + std::time::Duration::from_secs(4);
            }
        }
    }
    let (Some(session), Some(info)) = (session, trickplay) else {
        if let Some(app) = weak.upgrade() {
            app.set_thumb_has_image(false);
        }
        return;
    };
    let Some(thumb) = info.thumbnail_at_ms(position_ms) else {
        return;
    };
    // Folha já em cache: recorta na hora, sem rede.
    let cache_key = format!("{item_id}-{}-{}", info.width, thumb.tile_index);
    let cached = state
        .lock()
        .ok()
        .and_then(|s| s.thumb_cache.get(&cache_key).cloned());
    if let Some(sheet) = cached {
        if let Some(crop) = crop_pixels(&sheet, thumb.x, thumb.y, info.width, info.height) {
            if let Some(app) = weak.upgrade() {
                app.set_thumb_image(Image::from_rgba8(crop));
                app.set_thumb_has_image(true);
            }
        }
        return;
    }
    std::thread::spawn(move || {
        let client = client_for(&session);
        let transport = HttpTransport::with_timeout(8);
        let url = client.trickplay_tile_url(&item_id, info.width, thumb.tile_index);
        let Some(bytes) = transport.bytes(&url) else {
            return;
        };
        let Some(sheet) = decode_image(&bytes) else {
            return;
        };
        if let Ok(mut s) = state.lock() {
            // Cache pequeno de folhas, as últimas da arrastada.
            if s.thumb_cache.len() > 12 {
                s.thumb_cache.clear();
            }
            s.thumb_cache.insert(cache_key, sheet.clone());
        }
        let crop = crop_pixels(&sheet, thumb.x, thumb.y, info.width, info.height);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                if app.get_show_thumb() {
                    if let Some(crop) = crop {
                        app.set_thumb_image(Image::from_rgba8(crop));
                        app.set_thumb_has_image(true);
                    }
                }
            }
        });
    });
}

// ------------------------------------------------------------- roteamento

/// Cartão tocado das telas novas. Verdadeiro quando tratou aqui,
/// falso para o caminho de sempre, biblioteca e detalhes.
pub fn card_route(
    weak: slint::Weak<AppWindow>,
    state: Shared,
    id: &str,
    kind: &str,
    title: &str,
) -> bool {
    match kind {
        "musicalbum" => open_browse(
            weak,
            state,
            BrowseKind::AlbumTracks,
            Some(id.to_string()),
            None,
            title.to_string(),
            true,
        ),
        "musicartist" => open_browse(
            weak,
            state,
            BrowseKind::ArtistAlbums,
            Some(id.to_string()),
            None,
            title.to_string(),
            true,
        ),
        "playlist" => open_browse(
            weak,
            state,
            BrowseKind::PlaylistItems,
            Some(id.to_string()),
            None,
            title.to_string(),
            true,
        ),
        "boxset" | "folder" => open_browse(
            weak,
            state,
            BrowseKind::CollectionItems,
            Some(id.to_string()),
            None,
            title.to_string(),
            true,
        ),
        "photoalbum" => open_browse(
            weak,
            state,
            BrowseKind::PhotoAlbumItems,
            Some(id.to_string()),
            None,
            title.to_string(),
            false,
        ),
        "photo" => {
            let items = state
                .lock()
                .ok()
                .and_then(|s| s.browse.as_ref().map(|browse| browse.items.clone()))
                .filter(|items| items.iter().any(|item| item.id == id))
                .unwrap_or_else(|| {
                    vec![Item {
                        id: id.to_string(),
                        name: title.to_string(),
                        item_type: "Photo".into(),
                        ..Default::default()
                    }]
                });
            let index = items.iter().position(|item| item.id == id).unwrap_or(0);
            open_photo(weak, state, items, index, false);
        }
        "audio" | "musicvideo" => {
            let items = state
                .lock()
                .ok()
                .and_then(|s| s.browse.as_ref().map(|browse| browse.items.clone()))
                .filter(|items| items.iter().any(|item| item.id == id))
                .unwrap_or_else(|| {
                    vec![Item {
                        id: id.to_string(),
                        name: title.to_string(),
                        item_type: if kind == "audio" {
                            "Audio".into()
                        } else {
                            "MusicVideo".into()
                        },
                        ..Default::default()
                    }]
                });
            let index = items.iter().position(|item| item.id == id).unwrap_or(0);
            start_queue(weak, state, items, index, false);
        }
        _ => return false,
    }
    true
}

pub fn home_shortcut(weak: slint::Weak<AppWindow>, state: Shared, index: i32) {
    match index {
        0 => open_browse(weak, state, BrowseKind::Albums, None, None, String::new(), false),
        1 => open_browse(weak, state, BrowseKind::Photos, None, None, String::new(), false),
        2 => open_browse(
            weak,
            state,
            BrowseKind::Collections,
            None,
            None,
            String::new(),
            false,
        ),
        3 => open_browse(
            weak,
            state,
            BrowseKind::Playlists,
            None,
            None,
            String::new(),
            false,
        ),
        4 => open_devices(weak, state, 0, None),
        _ => open_devices(weak, state, 1, None),
    }
}

/// Ações dos detalhes: 0 fila, 1 outro aparelho, 2 legenda remota,
/// 3 mistura instantânea.
pub fn details_action(weak: slint::Weak<AppWindow>, state: Shared, action: i32) {
    let (lang, session, item) = state
        .lock()
        .map(|s| {
            (
                s.lang,
                s.session.clone(),
                s.details.as_ref().map(|d| d.item.clone()),
            )
        })
        .unwrap_or((Lang::Pt, None, None));
    let Some(item) = item else { return };
    match action {
        0 => {
            if let Some(app) = weak.upgrade() {
                add_to_queue(&app, &state, vec![item]);
            }
        }
        1 => open_devices(weak, state, 0, Some(item)),
        2 => search_remote_subtitles(weak, state, item.id.clone()),
        _ => {
            let Some(session) = session else { return };
            std::thread::spawn(move || {
                let client = client_for(&session);
                let items = client.instant_mix(&item.id, 100).unwrap_or_default();
                let _ = slint::invoke_from_event_loop(move || {
                    if items.is_empty() {
                        if let Some(app) = weak.upgrade() {
                            notice(
                                &app,
                                &state,
                                tr3(
                                    lang,
                                    "Mistura vazia para este título.",
                                    "Empty mix for this title.",
                                    "Mezcla vacía para este título.",
                                )
                                .into(),
                            );
                        }
                    } else {
                        start_queue(weak, state, items, 0, false);
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtt_desloca_nos_dois_sentidos() {
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:03.500 position:50%\nOlá\n\n00:01:00.000 --> 00:01:02.000\nMundo\n";
        let later = shift_vtt(vtt, 500);
        assert!(later.contains("00:00:01.500 --> 00:00:04.000 position:50%"));
        assert!(later.contains("00:01:00.500 --> 00:01:02.500"));
        let earlier = shift_vtt(vtt, -1500);
        assert!(earlier.contains("00:00:00.000 --> 00:00:02.000"));
        assert_eq!(shift_vtt(vtt, 0), vtt);
    }

    #[test]
    fn estilo_legenda_saneado_e_rotulos() {
        let style = SubtitleStyle {
            scale: 3.0,
            color: 99,
            delay_ms: 99999,
        }
        .sanitized();
        assert_eq!(style.scale, 1.0);
        assert_eq!(style.color, SUBTITLE_COLORS.len() - 1);
        assert_eq!(style.delay_ms, 5000);
        assert_eq!(SubtitleStyle::default().size_label(), "100%");
        assert_eq!(
            SubtitleStyle {
                delay_ms: -500,
                ..Default::default()
            }
            .delay_label(Lang::Pt),
            "-0,50 s"
        );
    }

    #[test]
    fn recorte_miniatura_respeita_folha() {
        let mut sheet = SharedPixelBuffer::<Rgba8Pixel>::new(4, 4);
        for (index, byte) in sheet.make_mut_bytes().iter_mut().enumerate() {
            *byte = index as u8;
        }
        let crop = crop_pixels(&sheet, 2, 1, 2, 2).unwrap();
        assert_eq!((crop.width(), crop.height()), (2, 2));
        assert_eq!(crop.as_bytes()[0], ((1 * 4 + 2) * 4) as u8);
        assert!(crop_pixels(&sheet, 9, 0, 2, 2).is_none());
    }

    #[test]
    fn rotulo_pular_so_segmento_conhecido() {
        let intro = MediaSegment {
            segment_type: "Intro".into(),
            ..Default::default()
        };
        assert_eq!(segment_skip_label(Lang::Pt, &intro), Some("Pular abertura"));
        let commercial = MediaSegment {
            segment_type: "Commercial".into(),
            ..Default::default()
        };
        assert_eq!(segment_skip_label(Lang::Pt, &commercial), None);
    }
}
