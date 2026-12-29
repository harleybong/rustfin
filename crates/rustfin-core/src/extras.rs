//! Segmentos, trickplay, música, fotos, coleções, playlists, fila,
//! legendas remotas, sessões remotas e SyncPlay básico.
//!
//! Rotas conferidas na API pública do Jellyfin. Limites honestos:
//! segmento só existe em servidor 10.10 ou mais novo e só quando um
//! provedor gerou o dado, senão a lista volta vazia ou a rota falha.
//! Trickplay só existe quando o servidor gerou as miniaturas.
//! Legenda remota depende de provedor configurado no servidor e de
//! permissão para gravar na biblioteca. SyncPlay aqui é só o REST:
//! os comandos de sincronia chegam por WebSocket, que mora fora do
//! núcleo, então criar grupo sem escutar o socket não sincroniza
//! reprodução nenhuma. Pronto, carregando e ping do SyncPlay ficam
//! de fora porque dependem do relógio e do item da fila do grupo,
//! que só quem toca sabe informar.

use crate::client::{percent_encode, Client, Result, Transport};
use crate::model::{null_as_default, Item, ItemsResult};
use serde::{Deserialize, Serialize};

/// Tipos de item que as telas novas usam, com o nome exato que o
/// servidor espera em IncludeItemTypes e devolve em Type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemKind {
    Movie,
    Series,
    Season,
    Episode,
    Audio,
    MusicAlbum,
    MusicArtist,
    MusicGenre,
    MusicVideo,
    Photo,
    PhotoAlbum,
    Playlist,
    BoxSet,
    Folder,
    CollectionFolder,
    Other(String),
}

impl ItemKind {
    pub fn from_server(text: &str) -> Self {
        match text {
            "Movie" => Self::Movie,
            "Series" => Self::Series,
            "Season" => Self::Season,
            "Episode" => Self::Episode,
            "Audio" => Self::Audio,
            "MusicAlbum" => Self::MusicAlbum,
            "MusicArtist" => Self::MusicArtist,
            "MusicGenre" => Self::MusicGenre,
            "MusicVideo" => Self::MusicVideo,
            "Photo" => Self::Photo,
            "PhotoAlbum" => Self::PhotoAlbum,
            "Playlist" => Self::Playlist,
            "BoxSet" => Self::BoxSet,
            "Folder" => Self::Folder,
            "CollectionFolder" => Self::CollectionFolder,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Movie => "Movie",
            Self::Series => "Series",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::Audio => "Audio",
            Self::MusicAlbum => "MusicAlbum",
            Self::MusicArtist => "MusicArtist",
            Self::MusicGenre => "MusicGenre",
            Self::MusicVideo => "MusicVideo",
            Self::Photo => "Photo",
            Self::PhotoAlbum => "PhotoAlbum",
            Self::Playlist => "Playlist",
            Self::BoxSet => "BoxSet",
            Self::Folder => "Folder",
            Self::CollectionFolder => "CollectionFolder",
            Self::Other(text) => text,
        }
    }
}

/// Tipo de segmento de mídia. Créditos finais vêm como Outro no
/// servidor, não existe tipo Credits na API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSegmentType {
    Unknown,
    Commercial,
    Preview,
    Recap,
    Outro,
    Intro,
}

impl MediaSegmentType {
    pub fn from_server(text: &str) -> Option<Self> {
        match text {
            "Unknown" => Some(Self::Unknown),
            "Commercial" => Some(Self::Commercial),
            "Preview" => Some(Self::Preview),
            "Recap" => Some(Self::Recap),
            "Outro" => Some(Self::Outro),
            "Intro" => Some(Self::Intro),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Commercial => "Commercial",
            Self::Preview => "Preview",
            Self::Recap => "Recap",
            Self::Outro => "Outro",
            Self::Intro => "Intro",
        }
    }
}

/// Segmento de abertura, recapitulação, créditos e afins.
/// Tempos em ticks do servidor, 10 milhões por segundo.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSegment {
    pub id: String,
    pub item_id: String,
    #[serde(rename = "Type")]
    pub segment_type: String,
    pub start_ticks: i64,
    pub end_ticks: i64,
}

impl MediaSegment {
    pub fn kind(&self) -> Option<MediaSegmentType> {
        MediaSegmentType::from_server(&self.segment_type)
    }

    pub fn is_intro(&self) -> bool {
        self.kind() == Some(MediaSegmentType::Intro)
    }

    /// Créditos finais são o Outro do servidor.
    pub fn is_credits(&self) -> bool {
        self.kind() == Some(MediaSegmentType::Outro)
    }

    pub fn contains(&self, position_ticks: i64) -> bool {
        self.end_ticks > self.start_ticks
            && position_ticks >= self.start_ticks
            && position_ticks < self.end_ticks
    }

    /// Para onde pular ao aceitar pular o segmento.
    pub fn skip_target_ticks(&self) -> i64 {
        self.end_ticks
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSegmentsResult {
    #[serde(deserialize_with = "null_as_default")]
    pub items: Vec<MediaSegment>,
    pub total_record_count: i64,
    pub start_index: i64,
}

/// Segmento ativo numa posição, o primeiro que contém a posição.
pub fn active_segment(segments: &[MediaSegment], position_ticks: i64) -> Option<&MediaSegment> {
    segments
        .iter()
        .find(|segment| segment.contains(position_ticks))
}

/// Folha de miniaturas do trickplay de um item. TileWidth e
/// TileHeight são quantas miniaturas cabem por linha e por coluna
/// de cada folha, Interval é o passo em milissegundos.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct TrickplayInfo {
    pub width: i64,
    pub height: i64,
    pub tile_width: i64,
    pub tile_height: i64,
    pub thumbnail_count: i64,
    pub interval: i64,
    pub bandwidth: i64,
}

/// Miniatura calculada para uma posição: folha, coluna, linha e o
/// canto em pixels dentro da folha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrickplayThumbnail {
    pub index: i64,
    pub tile_index: i64,
    pub column: i64,
    pub row: i64,
    pub x: i64,
    pub y: i64,
}

impl TrickplayInfo {
    fn per_tile(&self) -> Option<i64> {
        let per_tile = self.tile_width.checked_mul(self.tile_height)?;
        (per_tile > 0 && self.thumbnail_count > 0 && self.interval > 0).then_some(per_tile)
    }

    pub fn tile_count(&self) -> i64 {
        match self.per_tile() {
            Some(per_tile) => (self.thumbnail_count + per_tile - 1) / per_tile,
            None => 0,
        }
    }

    pub fn thumbnail_at_ms(&self, position_ms: i64) -> Option<TrickplayThumbnail> {
        let per_tile = self.per_tile()?;
        if self.width <= 0 || self.height <= 0 {
            return None;
        }
        let index = (position_ms.max(0) / self.interval).min(self.thumbnail_count - 1);
        let inside = index % per_tile;
        let column = inside % self.tile_width;
        let row = inside / self.tile_width;
        Some(TrickplayThumbnail {
            index,
            tile_index: index / per_tile,
            column,
            row,
            x: column * self.width,
            y: row * self.height,
        })
    }

    pub fn thumbnail_at_ticks(&self, position_ticks: i64) -> Option<TrickplayThumbnail> {
        self.thumbnail_at_ms(position_ticks / 10_000)
    }
}

/// Modo de repetição da fila local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    /// Nome que o servidor usa em PlayState e nos comandos.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "RepeatNone",
            Self::All => "RepeatAll",
            Self::One => "RepeatOne",
        }
    }

    pub fn from_server(text: &str) -> Self {
        match text {
            "RepeatAll" => Self::All,
            "RepeatOne" => Self::One,
            _ => Self::Off,
        }
    }
}

/// Fila de reprodução local, para música e para qualquer lista.
/// Aleatório guarda a ordem original para desligar sem perder a
/// fila, e a semente entra de fora para o teste ser repetível e
/// para a tela poder usar o relógio como semente.
#[derive(Debug, Clone, Default)]
pub struct PlayQueue {
    items: Vec<Item>,
    original: Vec<Item>,
    current: usize,
    pub shuffle: bool,
    pub repeat: RepeatMode,
}

impl PlayQueue {
    pub fn new(items: Vec<Item>, start: usize) -> Self {
        let current = if items.is_empty() {
            0
        } else {
            start.min(items.len() - 1)
        };
        Self {
            original: items.clone(),
            items,
            current,
            shuffle: false,
            repeat: RepeatMode::Off,
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.current)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn set_current(&mut self, index: usize) -> Option<&Item> {
        if index < self.items.len() {
            self.current = index;
        }
        self.current()
    }

    /// Avança respeitando repetição. Repetir um devolve o mesmo
    /// item sem mover o índice, quem toca decide reiniciar.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&Item> {
        if self.items.is_empty() {
            return None;
        }
        if self.repeat == RepeatMode::One {
            return self.current();
        }
        if self.current + 1 < self.items.len() {
            self.current += 1;
        } else if self.repeat == RepeatMode::All {
            self.current = 0;
        } else {
            return None;
        }
        self.current()
    }

    pub fn previous(&mut self) -> Option<&Item> {
        if self.items.is_empty() {
            return None;
        }
        if self.current > 0 {
            self.current -= 1;
        } else if self.repeat == RepeatMode::All {
            self.current = self.items.len() - 1;
        } else {
            return self.current();
        }
        self.current()
    }

    pub fn push(&mut self, item: Item) {
        self.original.push(item.clone());
        self.items.push(item);
    }

    /// Liga ou desliga o aleatório mantendo o item atual tocando.
    /// Ligado, o atual vai para a frente e o resto embaralha.
    /// Desligado, a ordem original volta com o atual no lugar dele.
    pub fn set_shuffle(&mut self, shuffle: bool, seed: u64) {
        if shuffle == self.shuffle || self.items.len() < 2 {
            self.shuffle = shuffle;
            return;
        }
        let current_id = self.current().map(|item| item.id.clone());
        if shuffle {
            self.original = self.items.clone();
            let current = self.items.remove(self.current);
            shuffle_items(&mut self.items, seed);
            self.items.insert(0, current);
            self.current = 0;
        } else {
            self.items = self.original.clone();
            self.current = current_id
                .and_then(|id| self.items.iter().position(|item| item.id == id))
                .unwrap_or(0);
        }
        self.shuffle = shuffle;
    }
}

/// Embaralha com gerador simples de semente fixa, sem depender de
/// relógio nem de caixa externa. Não serve para sorteio sério.
pub fn shuffle_items<T>(items: &mut [T], seed: u64) {
    let mut state = if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    };
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for index in (1..items.len()).rev() {
        let swap = (next() % (index as u64 + 1)) as usize;
        items.swap(index, swap);
    }
}

/// Legenda que um provedor do servidor oferece para baixar.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct RemoteSubtitle {
    pub id: Option<String>,
    pub name: Option<String>,
    pub provider_name: Option<String>,
    #[serde(rename = "ThreeLetterISOLanguageName")]
    pub language: Option<String>,
    pub format: Option<String>,
    pub author: Option<String>,
    pub comment: Option<String>,
    pub date_created: Option<String>,
    pub community_rating: Option<f64>,
    pub frame_rate: Option<f64>,
    pub download_count: Option<i64>,
    pub is_hash_match: Option<bool>,
    pub ai_translated: Option<bool>,
    pub machine_translated: Option<bool>,
    pub forced: Option<bool>,
    pub hearing_impaired: Option<bool>,
}

impl RemoteSubtitle {
    /// Rótulo curto para a lista de escolha.
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = self.name.as_deref().filter(|text| !text.is_empty()) {
            parts.push(name.to_string());
        }
        if let Some(provider) = self
            .provider_name
            .as_deref()
            .filter(|text| !text.is_empty())
        {
            parts.push(provider.to_string());
        }
        if let Some(format) = self.format.as_deref().filter(|text| !text.is_empty()) {
            parts.push(format.to_uppercase());
        }
        if self.is_hash_match == Some(true) {
            parts.push("hash".to_string());
        }
        if parts.is_empty() {
            self.id.clone().unwrap_or_default()
        } else {
            parts.join(" · ")
        }
    }
}

/// Estado de reprodução que uma sessão remota declara.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct PlayerState {
    pub position_ticks: Option<i64>,
    pub can_seek: bool,
    pub is_paused: bool,
    pub is_muted: bool,
    pub volume_level: Option<i64>,
    pub audio_stream_index: Option<i64>,
    pub subtitle_stream_index: Option<i64>,
    pub media_source_id: Option<String>,
    pub play_method: Option<String>,
    pub repeat_mode: Option<String>,
    pub playback_order: Option<String>,
}

/// Entrada da fila que a sessão remota declara.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct QueueItem {
    pub id: String,
    pub playlist_item_id: Option<String>,
}

/// Sessão de outro aparelho, para controle remoto. Só recebe
/// comando de verdade quem declara suporte e está com o socket
/// aberto no servidor, o REST sozinho não garante entrega.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct RemoteSession {
    pub id: String,
    pub user_id: Option<String>,
    pub user_name: Option<String>,
    pub client: Option<String>,
    pub device_name: Option<String>,
    pub device_id: Option<String>,
    pub application_version: Option<String>,
    pub is_active: bool,
    pub supports_media_control: bool,
    pub supports_remote_control: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub supported_commands: Vec<String>,
    pub now_playing_item: Option<Item>,
    #[serde(deserialize_with = "null_as_default")]
    pub now_playing_queue: Vec<QueueItem>,
    pub play_state: Option<PlayerState>,
    pub last_activity_date: Option<String>,
}

impl RemoteSession {
    pub fn controllable(&self) -> bool {
        self.supports_remote_control && self.supports_media_control
    }

    pub fn label(&self) -> String {
        let device = self
            .device_name
            .as_deref()
            .filter(|text| !text.is_empty())
            .unwrap_or("");
        let client = self
            .client
            .as_deref()
            .filter(|text| !text.is_empty())
            .unwrap_or("");
        match (device.is_empty(), client.is_empty()) {
            (false, false) => format!("{device} · {client}"),
            (false, true) => device.to_string(),
            (true, false) => client.to_string(),
            (true, true) => self.id.clone(),
        }
    }
}

/// Como mandar tocar numa sessão remota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemotePlayCommand {
    PlayNow,
    PlayNext,
    PlayLast,
}

impl RemotePlayCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PlayNow => "PlayNow",
            Self::PlayNext => "PlayNext",
            Self::PlayLast => "PlayLast",
        }
    }
}

/// Comando de estado para sessão remota, nomes exatos da API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaystateCommand {
    Stop,
    Pause,
    Unpause,
    NextTrack,
    PreviousTrack,
    Seek,
    Rewind,
    FastForward,
    PlayPause,
}

impl PlaystateCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::Pause => "Pause",
            Self::Unpause => "Unpause",
            Self::NextTrack => "NextTrack",
            Self::PreviousTrack => "PreviousTrack",
            Self::Seek => "Seek",
            Self::Rewind => "Rewind",
            Self::FastForward => "FastForward",
            Self::PlayPause => "PlayPause",
        }
    }
}

/// Grupo do SyncPlay como o servidor devolve.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct SyncPlayGroup {
    pub group_id: String,
    pub group_name: String,
    pub state: String,
    #[serde(deserialize_with = "null_as_default")]
    pub participants: Vec<String>,
    pub last_updated_at: Option<String>,
}

impl SyncPlayGroup {
    /// Idle, Waiting, Paused ou Playing, texto cru do servidor.
    pub fn is_playing(&self) -> bool {
        self.state == "Playing"
    }
}

impl<T: Transport> Client<T> {
    fn void(&self, method: &str, path: &str, body: Option<String>) -> Result<()> {
        let _: serde_json::Value = self.call(method, path, body)?;
        Ok(())
    }

    /// Segmentos do item. Sem tipos, pede todos. Servidor antigo
    /// ou sem provedor de segmento devolve erro ou lista vazia,
    /// quem chama trata como sem segmento.
    pub fn media_segments(
        &self,
        item_id: &str,
        include: &[MediaSegmentType],
    ) -> Result<Vec<MediaSegment>> {
        let mut path = format!("/MediaSegments/{}", percent_encode(item_id));
        if !include.is_empty() {
            let types: Vec<String> = include
                .iter()
                .map(|kind| format!("includeSegmentTypes={}", kind.as_str()))
                .collect();
            path.push('?');
            path.push_str(&types.join("&"));
        }
        let result: MediaSegmentsResult = self.call("GET", &path, None)?;
        Ok(result.items)
    }

    /// Folha de miniaturas do trickplay, pronta para carregar como
    /// imagem. O token vai na URL porque carregador de imagem nem
    /// sempre manda o cabeçalho de autorização.
    pub fn trickplay_tile_url(&self, item_id: &str, width: i64, tile_index: i64) -> String {
        format!(
            "{}/Videos/{}/Trickplay/{width}/{tile_index}.jpg?ApiKey={}",
            self.base_url(),
            percent_encode(item_id),
            self.token().unwrap_or("")
        )
    }

    /// Playlist HLS das folhas de trickplay, para quem prefere
    /// deixar o motor de vídeo cuidar das miniaturas.
    pub fn trickplay_playlist_url(&self, item_id: &str, width: i64) -> String {
        format!(
            "{}/Videos/{}/Trickplay/{width}/tiles.m3u8?ApiKey={}",
            self.base_url(),
            percent_encode(item_id),
            self.token().unwrap_or("")
        )
    }

    /// Itens por tipo, com pai opcional. Base de música, fotos,
    /// coleções e playlists, sem cada tela montar a rota.
    pub fn items_by_kind(
        &self,
        parent_id: Option<&str>,
        kinds: &[ItemKind],
        start: u32,
        limit: u32,
        sort_by: &str,
    ) -> Result<ItemsResult> {
        let user = self.user()?;
        let types: Vec<&str> = kinds.iter().map(|kind| kind.as_str()).collect();
        let parent = parent_id
            .map(|id| format!("&ParentId={}", percent_encode(id)))
            .unwrap_or_default();
        self.call(
            "GET",
            &format!(
                "/Users/{user}/Items?Recursive=true{parent}&IncludeItemTypes={}&StartIndex={start}&Limit={limit}&SortBy={sort_by}&SortOrder=Ascending&Fields=PrimaryImageAspectRatio,BasicSyncInfo,ChildCount",
                types.join(",")
            ),
            None,
        )
    }

    pub fn music_albums(
        &self,
        parent_id: Option<&str>,
        start: u32,
        limit: u32,
    ) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::MusicAlbum], start, limit, "SortName")
    }

    pub fn music_artists(
        &self,
        parent_id: Option<&str>,
        start: u32,
        limit: u32,
    ) -> Result<ItemsResult> {
        self.items_by_kind(
            parent_id,
            &[ItemKind::MusicArtist],
            start,
            limit,
            "SortName",
        )
    }

    pub fn songs(&self, parent_id: Option<&str>, start: u32, limit: u32) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::Audio], start, limit, "SortName")
    }

    /// Faixas de um álbum na ordem do disco e da faixa. O servidor
    /// ordena pelos números quando os dois vão no SortBy.
    pub fn album_tracks(&self, album_id: &str) -> Result<Vec<Item>> {
        let result = self.items_by_kind(
            Some(album_id),
            &[ItemKind::Audio],
            0,
            500,
            "ParentIndexNumber,IndexNumber,SortName",
        )?;
        Ok(result.items)
    }

    pub fn photos(&self, parent_id: Option<&str>, start: u32, limit: u32) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::Photo], start, limit, "DateCreated")
    }

    pub fn photo_albums(
        &self,
        parent_id: Option<&str>,
        start: u32,
        limit: u32,
    ) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::PhotoAlbum], start, limit, "SortName")
    }

    /// Coleções são BoxSet no servidor.
    pub fn collections(
        &self,
        parent_id: Option<&str>,
        start: u32,
        limit: u32,
    ) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::BoxSet], start, limit, "SortName")
    }

    pub fn playlists(
        &self,
        parent_id: Option<&str>,
        start: u32,
        limit: u32,
    ) -> Result<ItemsResult> {
        self.items_by_kind(parent_id, &[ItemKind::Playlist], start, limit, "SortName")
    }

    /// Itens de uma playlist na ordem dela, rota própria do
    /// servidor. Não mandar SortBy aqui, a ordem é a da playlist.
    pub fn playlist_items(&self, playlist_id: &str, start: u32, limit: u32) -> Result<ItemsResult> {
        let user = self.user()?;
        self.call(
            "GET",
            &format!(
                "/Playlists/{}/Items?UserId={user}&StartIndex={start}&Limit={limit}&Fields=PrimaryImageAspectRatio,BasicSyncInfo",
                percent_encode(playlist_id)
            ),
            None,
        )
    }

    /// Itens em ordem aleatória do servidor, para fila aleatória
    /// sem baixar a biblioteca inteira.
    pub fn random_items(
        &self,
        parent_id: Option<&str>,
        kinds: &[ItemKind],
        limit: u32,
    ) -> Result<Vec<Item>> {
        let result = self.items_by_kind(parent_id, kinds, 0, limit, "Random")?;
        Ok(result.items)
    }

    /// Mistura instantânea a partir de um item, álbum, artista,
    /// playlist ou gênero. Volta faixas de áudio.
    pub fn instant_mix(&self, item_id: &str, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call(
            "GET",
            &format!(
                "/Items/{}/InstantMix?UserId={user}&Limit={limit}&Fields=PrimaryImageAspectRatio,BasicSyncInfo",
                percent_encode(item_id)
            ),
            None,
        )?;
        Ok(result.items)
    }

    /// Endereço direto do áudio para o motor tocar.
    pub fn audio_stream_url(&self, item_id: &str, media_source_id: Option<&str>) -> String {
        let mut url = format!(
            "{}/Audio/{}/stream?Static=true&ApiKey={}",
            self.base_url(),
            percent_encode(item_id),
            self.token().unwrap_or("")
        );
        if let Some(source) = media_source_id {
            url.push_str(&format!("&MediaSourceId={}", percent_encode(source)));
        }
        url
    }

    /// Busca legenda em provedor do servidor. Idioma no formato
    /// que o servidor espera, por exemplo por ou eng. Sem
    /// provedor configurado, a lista volta vazia.
    pub fn search_remote_subtitles(
        &self,
        item_id: &str,
        language: &str,
    ) -> Result<Vec<RemoteSubtitle>> {
        self.call(
            "GET",
            &format!(
                "/Items/{}/RemoteSearch/Subtitles/{}",
                percent_encode(item_id),
                percent_encode(language)
            ),
            None,
        )
    }

    /// Manda o servidor baixar a legenda escolhida para a
    /// biblioteca. Precisa de permissão de escrita no servidor,
    /// sem ela a resposta é erro e nada é gravado. O parâmetro
    /// opcional de casamento perfeito não é enviado porque a
    /// forma dele varia entre versões e o padrão do servidor
    /// já resolve o caso comum.
    pub fn download_remote_subtitle(&self, item_id: &str, subtitle_id: &str) -> Result<()> {
        self.void(
            "POST",
            &format!(
                "/Items/{}/RemoteSearch/Subtitles/{}",
                percent_encode(item_id),
                percent_encode(subtitle_id)
            ),
            None,
        )
    }

    /// Sessões que este usuário pode controlar.
    pub fn remote_sessions(&self) -> Result<Vec<RemoteSession>> {
        let user = self.user()?;
        self.call(
            "GET",
            &format!("/Sessions?ControllableByUserId={user}"),
            None,
        )
    }

    /// Manda uma sessão tocar itens agora, em seguida ou no fim
    /// da fila dela.
    pub fn remote_play(
        &self,
        session_id: &str,
        item_ids: &[&str],
        command: RemotePlayCommand,
        start_ticks: Option<i64>,
    ) -> Result<()> {
        let mut path = format!(
            "/Sessions/{}/Playing?PlayCommand={}&ItemIds={}",
            percent_encode(session_id),
            command.as_str(),
            item_ids.join(",")
        );
        if let Some(ticks) = start_ticks {
            path.push_str(&format!("&StartPositionTicks={ticks}"));
        }
        self.void("POST", &path, None)
    }

    /// Pausar, retomar, parar, faixa seguinte e afins numa sessão.
    /// Seek leva a posição em ticks.
    pub fn remote_playstate(
        &self,
        session_id: &str,
        command: PlaystateCommand,
        seek_ticks: Option<i64>,
    ) -> Result<()> {
        let mut path = format!(
            "/Sessions/{}/Playing/{}",
            percent_encode(session_id),
            command.as_str()
        );
        if let Some(ticks) = seek_ticks {
            path.push_str(&format!("?SeekPositionTicks={ticks}"));
        }
        self.void("POST", &path, None)
    }

    /// Comando geral numa sessão, por exemplo volume e mudo.
    /// Argumentos vão como texto, que é o formato do servidor.
    /// Só funciona se o aparelho declarar o comando em
    /// SupportedCommands, senão ele ignora em silêncio.
    pub fn remote_general_command(
        &self,
        session_id: &str,
        name: &str,
        arguments: &[(&str, &str)],
    ) -> Result<()> {
        let args: serde_json::Map<String, serde_json::Value> = arguments
            .iter()
            .map(|(key, value)| {
                (
                    key.to_string(),
                    serde_json::Value::String(value.to_string()),
                )
            })
            .collect();
        let body = serde_json::json!({ "Name": name, "Arguments": args }).to_string();
        self.void(
            "POST",
            &format!("/Sessions/{}/Command", percent_encode(session_id)),
            Some(body),
        )
    }

    pub fn remote_set_volume(&self, session_id: &str, volume: u8) -> Result<()> {
        let volume = volume.min(100).to_string();
        self.remote_general_command(session_id, "SetVolume", &[("Volume", &volume)])
    }

    pub fn remote_set_muted(&self, session_id: &str, muted: bool) -> Result<()> {
        self.remote_general_command(session_id, if muted { "Mute" } else { "Unmute" }, &[])
    }

    pub fn syncplay_groups(&self) -> Result<Vec<SyncPlayGroup>> {
        self.call("GET", "/SyncPlay/List", None)
    }

    pub fn syncplay_group(&self, group_id: &str) -> Result<SyncPlayGroup> {
        self.call(
            "GET",
            &format!("/SyncPlay/{}", percent_encode(group_id)),
            None,
        )
    }

    pub fn syncplay_create_group(&self, name: &str) -> Result<SyncPlayGroup> {
        let body = serde_json::json!({ "GroupName": name }).to_string();
        self.call("POST", "/SyncPlay/New", Some(body))
    }

    pub fn syncplay_join_group(&self, group_id: &str) -> Result<()> {
        let body = serde_json::json!({ "GroupId": group_id }).to_string();
        self.void("POST", "/SyncPlay/Join", Some(body))
    }

    pub fn syncplay_leave_group(&self) -> Result<()> {
        self.void("POST", "/SyncPlay/Leave", None)
    }

    /// Troca a fila do grupo inteiro e começa na posição pedida.
    pub fn syncplay_set_queue(
        &self,
        item_ids: &[&str],
        playing_position: i64,
        start_ticks: i64,
    ) -> Result<()> {
        let body = serde_json::json!({
            "PlayingQueue": item_ids,
            "PlayingItemPosition": playing_position,
            "StartPositionTicks": start_ticks,
        })
        .to_string();
        self.void("POST", "/SyncPlay/SetNewQueue", Some(body))
    }

    pub fn syncplay_pause(&self) -> Result<()> {
        self.void("POST", "/SyncPlay/Pause", None)
    }

    pub fn syncplay_unpause(&self) -> Result<()> {
        self.void("POST", "/SyncPlay/Unpause", None)
    }

    pub fn syncplay_stop(&self) -> Result<()> {
        self.void("POST", "/SyncPlay/Stop", None)
    }

    pub fn syncplay_seek(&self, position_ticks: i64) -> Result<()> {
        let body = serde_json::json!({ "PositionTicks": position_ticks }).to_string();
        self.void("POST", "/SyncPlay/Seek", Some(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(kind: &str, start: i64, end: i64) -> MediaSegment {
        MediaSegment {
            segment_type: kind.to_string(),
            start_ticks: start,
            end_ticks: end,
            ..Default::default()
        }
    }

    #[test]
    fn segmento_ativo_e_pulo() {
        let segments = vec![
            segment("Intro", 100, 900),
            segment("Outro", 5000, 6000),
            segment("Inventado", 0, 10),
        ];
        assert!(segments[0].is_intro());
        assert!(segments[1].is_credits());
        assert_eq!(segments[2].kind(), None);
        assert_eq!(
            active_segment(&segments, 500).unwrap().skip_target_ticks(),
            900
        );
        assert!(active_segment(&segments, 900).is_none());
        assert!(active_segment(&segments, 5500).unwrap().is_credits());
    }

    #[test]
    fn trickplay_calcula_folha_e_canto() {
        let info = TrickplayInfo {
            width: 320,
            height: 180,
            tile_width: 10,
            tile_height: 10,
            thumbnail_count: 250,
            interval: 10_000,
            bandwidth: 1,
        };
        assert_eq!(info.tile_count(), 3);
        let thumb = info.thumbnail_at_ms(0).unwrap();
        assert_eq!((thumb.tile_index, thumb.column, thumb.row), (0, 0, 0));
        let thumb = info.thumbnail_at_ms(1_050_000).unwrap();
        assert_eq!(thumb.index, 105);
        assert_eq!((thumb.tile_index, thumb.column, thumb.row), (1, 5, 0));
        assert_eq!((thumb.x, thumb.y), (1600, 0));
        let thumb = info.thumbnail_at_ticks(99_990_000_000).unwrap();
        assert_eq!(thumb.index, 249);
        assert!(TrickplayInfo::default().thumbnail_at_ms(0).is_none());
    }

    fn item(id: &str) -> Item {
        Item {
            id: id.to_string(),
            name: id.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn fila_avanca_repete_e_aleatorio_preserva_atual() {
        let items: Vec<Item> = (0..8).map(|i| item(&i.to_string())).collect();
        let mut queue = PlayQueue::new(items, 2);
        assert_eq!(queue.current().unwrap().id, "2");
        assert_eq!(queue.next().unwrap().id, "3");
        queue.set_shuffle(true, 42);
        assert_eq!(queue.current().unwrap().id, "3");
        assert_eq!(queue.current_index(), 0);
        let mut ids: Vec<&str> = queue.items().iter().map(|i| i.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["0", "1", "2", "3", "4", "5", "6", "7"]);
        queue.set_shuffle(false, 42);
        assert_eq!(queue.current().unwrap().id, "3");
        assert_eq!(queue.current_index(), 3);
        queue.set_current(7);
        assert!(queue.next().is_none());
        queue.repeat = RepeatMode::All;
        assert_eq!(queue.next().unwrap().id, "0");
        queue.repeat = RepeatMode::One;
        assert_eq!(queue.next().unwrap().id, "0");
        assert_eq!(queue.current_index(), 0);
    }

    #[test]
    fn embaralho_com_mesma_semente_repete() {
        let mut a: Vec<i32> = (0..20).collect();
        let mut b = a.clone();
        shuffle_items(&mut a, 7);
        shuffle_items(&mut b, 7);
        assert_eq!(a, b);
        assert_ne!(a, (0..20).collect::<Vec<i32>>());
    }

    #[test]
    fn tipo_desconhecido_nao_se_perde() {
        assert_eq!(ItemKind::from_server("BoxSet"), ItemKind::BoxSet);
        assert_eq!(ItemKind::from_server("Novo").as_str(), "Novo");
        assert_eq!(RepeatMode::from_server("RepeatOne"), RepeatMode::One);
    }
}
