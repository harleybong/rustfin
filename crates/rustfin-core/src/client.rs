//! Cliente da API do servidor. O transporte HTTP entra por trait, então
//! os testes rodam com respostas fictícias gravadas e cada plataforma
//! liga o seu transporte sem mudar regra nenhuma.

use crate::model::{
    AuthResult, Item, ItemsResult, MediaSource, PlaybackInfo, QuickConnect, ServerInfo,
};
use serde::de::DeserializeOwned;
use std::fmt;

#[derive(Debug)]
pub enum Error {
    Network(String),
    Http(u16, String),
    Decode(String),
    NotAuthenticated,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Network(m) => write!(f, "rede: {m}"),
            Error::Http(code, body) => write!(f, "servidor respondeu {code}: {body}"),
            Error::Decode(m) => write!(f, "resposta ilegível: {m}"),
            Error::NotAuthenticated => write!(f, "sem login"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Response {
    pub status: u16,
    pub body: String,
}

/// Transporte HTTP mínimo. Implementações reais entram por plataforma.
pub trait Transport {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Response>;
}

pub struct Client<T: Transport> {
    transport: T,
    base_url: String,
    device_name: String,
    device_id: String,
    version: String,
    token: Option<String>,
    user_id: Option<String>,
    device_profile: serde_json::Value,
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T, base_url: &str, device_name: &str, device_id: &str) -> Self {
        Self {
            transport,
            base_url: base_url.trim_end_matches('/').to_string(),
            device_name: device_name.to_string(),
            device_id: device_id.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            token: None,
            user_id: None,
            device_profile: android_device_profile(),
        }
    }

    /// Troca o transporte, para timeout curto numa tela específica.
    pub fn set_transport(&mut self, transport: T) {
        self.transport = transport;
    }

    /// Perfil de aparelho da plataforma, PC usa o do mpv.
    pub fn set_device_profile(&mut self, profile: serde_json::Value) {
        self.device_profile = profile;
    }

    pub fn set_session(&mut self, user_id: &str, token: &str) {
        self.user_id = Some(user_id.to_string());
        self.token = Some(token.to_string());
    }

    pub fn user_id(&self) -> Option<&str> {
        self.user_id.as_deref()
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    fn auth_header(&self) -> String {
        let mut value = format!(
            "MediaBrowser Client=\"RustFin\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            self.device_name, self.device_id, self.version
        );
        if let Some(token) = &self.token {
            value.push_str(&format!(", Token=\"{token}\""));
        }
        value
    }

    pub(crate) fn call<R: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: Option<String>,
    ) -> Result<R> {
        let url = format!("{}{}", self.base_url, path);
        let auth = self.auth_header();
        let mut headers: Vec<(&str, &str)> = vec![("Authorization", &auth)];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let response = self
            .transport
            .request(method, &url, &headers, body.as_deref())?;
        if !(200..300).contains(&response.status) {
            return Err(Error::Http(response.status, response.body));
        }
        if response.body.trim().is_empty() {
            // Respostas vazias de sucesso viram null, que os modelos aceitam.
            return serde_json::from_str("null").map_err(|e| Error::Decode(e.to_string()));
        }
        serde_json::from_str(&response.body).map_err(|e| Error::Decode(e.to_string()))
    }

    pub(crate) fn user(&self) -> Result<&str> {
        self.user_id.as_deref().ok_or(Error::NotAuthenticated)
    }

    /// Informação pública, sem login. Serve para conferir o servidor.
    pub fn public_info(&self) -> Result<ServerInfo> {
        self.call("GET", "/System/Info/Public", None)
    }

    pub fn authenticate(&mut self, username: &str, password: &str) -> Result<AuthResult> {
        let body = serde_json::json!({ "Username": username, "Pw": password }).to_string();
        let auth: AuthResult = self.call("POST", "/Users/AuthenticateByName", Some(body))?;
        self.set_session(&auth.user.id.clone(), &auth.access_token.clone());
        Ok(auth)
    }

    pub fn quick_connect_start(&self) -> Result<QuickConnect> {
        self.call("GET", "/QuickConnect/Initiate", None)
    }

    pub fn quick_connect_check(&self, secret: &str) -> Result<QuickConnect> {
        self.call(
            "GET",
            &format!("/QuickConnect/Connect?secret={secret}"),
            None,
        )
    }

    pub fn quick_connect_authenticate(&mut self, secret: &str) -> Result<AuthResult> {
        let body = serde_json::json!({ "Secret": secret }).to_string();
        let auth: AuthResult =
            self.call("POST", "/Users/AuthenticateWithQuickConnect", Some(body))?;
        self.set_session(&auth.user.id.clone(), &auth.access_token.clone());
        Ok(auth)
    }

    /// Bibliotecas do usuário, a fileira Minhas mídias.
    pub fn views(&self) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call("GET", &format!("/Users/{user}/Views"), None)?;
        Ok(result.items)
    }

    pub fn resume(&self, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Users/{user}/Items/Resume?Limit={limit}&MediaTypes=Video&Fields=PrimaryImageAspectRatio,BasicSyncInfo"),
            None,
        )?;
        Ok(result.items)
    }

    pub fn next_up(&self, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Shows/NextUp?UserId={user}&Limit={limit}&Fields=PrimaryImageAspectRatio"),
            None,
        )?;
        Ok(result.items)
    }

    pub fn latest(&self, parent_id: &str, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        self.call(
            "GET",
            &format!("/Users/{user}/Items/Latest?ParentId={parent_id}&Limit={limit}&Fields=PrimaryImageAspectRatio"),
            None,
        )
    }

    pub fn items(&self, parent_id: &str, start: u32, limit: u32) -> Result<ItemsResult> {
        let user = self.user()?;
        self.call(
            "GET",
            &format!("/Users/{user}/Items?ParentId={parent_id}&StartIndex={start}&Limit={limit}&SortBy=SortName&SortOrder=Ascending&Recursive=false&Fields=PrimaryImageAspectRatio,BasicSyncInfo"),
            None,
        )
    }

    /// Filmes e séries de todas as bibliotecas, para a grade.
    pub fn all_titles(&self, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Users/{user}/Items?Recursive=true&IncludeItemTypes=Movie,Series&SortBy=SortName&SortOrder=Ascending&Limit={limit}&Fields=PrimaryImageAspectRatio,BasicSyncInfo"),
            None,
        )?;
        Ok(result.items)
    }

    pub fn search(&self, term: &str, limit: u32) -> Result<Vec<Item>> {
        let user = self.user()?;
        let encoded = percent_encode(term);
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Users/{user}/Items?SearchTerm={encoded}&Limit={limit}&Recursive=true&IncludeItemTypes=Movie,Series,Episode&Fields=PrimaryImageAspectRatio"),
            None,
        )?;
        Ok(result.items)
    }

    pub fn item(&self, item_id: &str) -> Result<Item> {
        let user = self.user()?;
        self.call("GET", &format!("/Users/{user}/Items/{item_id}"), None)
    }

    /// URL da capa já no tamanho do cartão, para não baixar imagem grande.
    pub fn image_url(&self, item_id: &str, kind: &str, width: u32, tag: Option<&str>) -> String {
        self.image_url_sized(item_id, kind, width, None, tag)
    }

    /// URL da capa preenchendo largura e altura do cartão. O servidor
    /// recorta na proporção pedida, então pôster em pé num cartão deitado
    /// não achata na tela. Provado necessário na TV em 2026-12-24.
    pub fn image_url_sized(
        &self,
        item_id: &str,
        kind: &str,
        width: u32,
        height: Option<u32>,
        tag: Option<&str>,
    ) -> String {
        let mut url = format!(
            "{}/Items/{item_id}/Images/{kind}?fillWidth={width}&quality=90",
            self.base_url
        );
        if let Some(height) = height {
            url.push_str(&format!("&fillHeight={height}"));
        }
        if let Some(tag) = tag {
            url.push_str(&format!("&tag={tag}"));
        }
        url
    }

    pub fn set_favorite(&self, item_id: &str, favorite: bool) -> Result<()> {
        let user = self.user()?;
        let method = if favorite { "POST" } else { "DELETE" };
        let _: serde_json::Value = self.call(
            method,
            &format!("/Users/{user}/FavoriteItems/{item_id}"),
            None,
        )?;
        Ok(())
    }

    pub fn set_played(&self, item_id: &str, played: bool) -> Result<()> {
        let user = self.user()?;
        let method = if played { "POST" } else { "DELETE" };
        let _: serde_json::Value = self.call(
            method,
            &format!("/Users/{user}/PlayedItems/{item_id}"),
            None,
        )?;
        Ok(())
    }

    /// Temporadas de uma série.
    pub fn seasons(&self, series_id: &str) -> Result<Vec<Item>> {
        let user = self.user()?;
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Shows/{series_id}/Seasons?UserId={user}&Fields=PrimaryImageAspectRatio,BasicSyncInfo"),
            None,
        )?;
        Ok(result.items)
    }

    /// Episódios de uma temporada, ou da série inteira sem temporada.
    pub fn episodes(&self, series_id: &str, season_id: Option<&str>) -> Result<Vec<Item>> {
        let user = self.user()?;
        let season = season_id
            .map(|id| format!("&SeasonId={id}"))
            .unwrap_or_default();
        let result: ItemsResult = self.call(
            "GET",
            &format!("/Shows/{series_id}/Episodes?UserId={user}{season}&Fields=PrimaryImageAspectRatio,BasicSyncInfo,Overview"),
            None,
        )?;
        Ok(result.items)
    }

    /// Negociação de reprodução oficial: manda o perfil do aparelho e
    /// o servidor decide direct play, direct stream ou transcode.
    pub fn playback_info(
        &self,
        item_id: &str,
        max_bitrate: Option<i64>,
        audio_index: Option<i64>,
        subtitle_index: Option<i64>,
        start_ticks: i64,
    ) -> Result<PlaybackInfo> {
        self.playback_info_source(
            item_id,
            None,
            max_bitrate,
            audio_index,
            subtitle_index,
            start_ticks,
        )
    }

    /// PlaybackInfo dizendo a fonte exata. Sem MediaSourceId o
    /// servidor pode negociar outra fonte do item e o índice de
    /// legenda escolhido apontar para a faixa errada. Legenda
    /// desligada vai como Some(-1) explícito: omitir o campo faz o
    /// servidor manter a faixa padrão, que no Lawrence era DVDSUB e
    /// forçava queima em transcode mesmo com a legenda desligada.
    pub fn playback_info_source(
        &self,
        item_id: &str,
        media_source_id: Option<&str>,
        max_bitrate: Option<i64>,
        audio_index: Option<i64>,
        subtitle_index: Option<i64>,
        start_ticks: i64,
    ) -> Result<PlaybackInfo> {
        let user = self.user()?;
        let mut body = serde_json::json!({
            "UserId": user,
            "DeviceProfile": self.device_profile.clone(),
            "StartTimeTicks": start_ticks,
            "EnableDirectPlay": true,
            "EnableDirectStream": true,
            "EnableTranscoding": true,
            "AllowVideoStreamCopy": true,
            "AllowAudioStreamCopy": true,
            "AutoOpenLiveStream": true,
        });
        if let Some(bitrate) = max_bitrate {
            body["MaxStreamingBitrate"] = bitrate.into();
        }
        if let Some(index) = audio_index {
            body["AudioStreamIndex"] = index.into();
        }
        if let Some(index) = subtitle_index {
            body["SubtitleStreamIndex"] = index.into();
        }
        if let Some(source_id) = media_source_id.filter(|id| !id.is_empty()) {
            body["MediaSourceId"] = source_id.into();
        }
        self.call(
            "POST",
            &format!("/Items/{item_id}/PlaybackInfo?UserId={user}"),
            Some(body.to_string()),
        )
    }

    fn static_stream_url(&self, item_id: &str, source: &MediaSource) -> String {
        let token = self.token.as_deref().unwrap_or("");
        let container = source.container.as_deref().unwrap_or("mp4");
        format!(
            "{}/Videos/{item_id}/stream.{container}?Static=true&MediaSourceId={}&ApiKey={token}",
            self.base_url, source.id
        )
    }

    /// Endereço para o motor tocar. Só DirectPlay usa o arquivo
    /// estático. DirectStream e Transcode usam o endereço que o
    /// servidor preparou no PlaybackInfo, porque é nele que moram
    /// remux, queima de legenda Encode e StartTimeTicks. Usar o
    /// estático em DirectStream tocava o original sem legenda
    /// queimada e sem o deslocamento da busca.
    pub fn stream_url(&self, item_id: &str, source: &MediaSource) -> Option<String> {
        if source.supports_direct_play {
            return Some(self.static_stream_url(item_id, source));
        }
        if let Some(transcoding) = source.transcoding_url.as_ref() {
            if transcoding.starts_with("http") {
                return Some(transcoding.clone());
            }
            return Some(format!("{}{}", self.base_url, transcoding));
        }
        if source.supports_direct_stream {
            return Some(self.static_stream_url(item_id, source));
        }
        None
    }

    /// Endereço de queima Encode: sempre o que o servidor preparou,
    /// mesmo se a fonte também aceita DirectPlay. Sem ele não há
    /// legenda queimada e quem chama declara a falha pausado.
    pub fn burn_in_stream_url(&self, source: &MediaSource) -> Option<String> {
        let transcoding = source.transcoding_url.as_ref()?;
        if transcoding.starts_with("http") {
            Some(transcoding.clone())
        } else {
            Some(format!("{}{}", self.base_url, transcoding))
        }
    }

    /// Endereço de download: arquivo original quando o servidor
    /// confirma DirectPlay ou DirectStream. Download nunca recebe
    /// endereço de transcode nem de queima.
    pub fn download_url(&self, item_id: &str, source: &MediaSource) -> Option<String> {
        if source.supports_direct_play || source.supports_direct_stream {
            Some(self.static_stream_url(item_id, source))
        } else {
            None
        }
    }

    /// Legenda externa entregue pelo servidor, quando houver.
    pub fn subtitle_url(&self, item_id: &str, source: &MediaSource, stream_index: i64) -> String {
        let token = self.token.as_deref().unwrap_or("");
        format!(
            "{}/Videos/{item_id}/{}/Subtitles/{stream_index}/0/Stream.vtt?ApiKey={token}",
            self.base_url, source.id
        )
    }

    /// Endereço da faixa respeitando o DeliveryUrl que o servidor
    /// decidiu no PlaybackInfo. Montar a rota na mão ignorava a
    /// entrega real e quebrava quando o servidor apontava outro
    /// caminho ou formato. DeliveryUrl relativo junta na base,
    /// absoluto vai como veio, e o token só entra se ainda não houver
    /// ApiKey no endereço.
    pub fn subtitle_url_for_stream(
        &self,
        item_id: &str,
        source: &MediaSource,
        stream: &crate::model::MediaStream,
    ) -> String {
        let Some(delivery) = stream
            .delivery_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        else {
            return self.subtitle_url(item_id, source, stream.index);
        };
        let mut url = if delivery.starts_with("http://") || delivery.starts_with("https://") {
            delivery.to_string()
        } else if let Some(path) = delivery.strip_prefix('/') {
            format!("{}/{path}", self.base_url)
        } else {
            format!("{}/{delivery}", self.base_url)
        };
        if !url.to_ascii_lowercase().contains("apikey=") {
            if let Some(token) = self.token.as_deref().filter(|t| !t.is_empty()) {
                url.push(if url.contains('?') { '&' } else { '?' });
                url.push_str(&format!("ApiKey={token}"));
            }
        }
        url
    }

    /// Relatório de reprodução, igual ao cliente oficial, para o
    /// histórico e o Continuar assistindo baterem em qualquer cliente.
    pub fn report_playing(
        &self,
        item_id: &str,
        media_source_id: &str,
        play_session_id: &str,
        position_ticks: i64,
        paused: bool,
        play_method: &str,
    ) -> Result<()> {
        let body = serde_json::json!({
            "ItemId": item_id,
            "MediaSourceId": media_source_id,
            "PlaySessionId": play_session_id,
            "PositionTicks": position_ticks,
            "IsPaused": paused,
            "PlayMethod": play_method,
        })
        .to_string();
        let _: serde_json::Value = self.call("POST", "/Sessions/Playing/Progress", Some(body))?;
        Ok(())
    }

    pub fn report_started(
        &self,
        item_id: &str,
        media_source_id: &str,
        play_session_id: &str,
        position_ticks: i64,
        play_method: &str,
    ) -> Result<()> {
        let body = serde_json::json!({
            "ItemId": item_id,
            "MediaSourceId": media_source_id,
            "PlaySessionId": play_session_id,
            "PositionTicks": position_ticks,
            "IsPaused": false,
            "PlayMethod": play_method,
        })
        .to_string();
        let _: serde_json::Value = self.call("POST", "/Sessions/Playing", Some(body))?;
        Ok(())
    }

    pub fn report_stopped(
        &self,
        item_id: &str,
        media_source_id: &str,
        play_session_id: &str,
        position_ticks: i64,
    ) -> Result<()> {
        let body = serde_json::json!({
            "ItemId": item_id,
            "MediaSourceId": media_source_id,
            "PlaySessionId": play_session_id,
            "PositionTicks": position_ticks,
        })
        .to_string();
        let _: serde_json::Value = self.call("POST", "/Sessions/Playing/Stopped", Some(body))?;
        Ok(())
    }
}

pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Perfil do aparelho Android para o PlaybackInfo: o que o ExoPlayer
/// do Media3 decodifica direto num celular atual, conservador para o
/// servidor não mandar arquivo que o aparelho não toca. Legenda vai
/// externa em VTT ou embutida, nunca queimada sem pedir.
pub fn android_device_profile() -> serde_json::Value {
    serde_json::json!({
        "Name": "RustFin Android",
        "MaxStreamingBitrate": 120_000_000,
        "MaxStaticBitrate": 120_000_000,
        "MusicStreamingTranscodingBitrate": 384_000,
        "DirectPlayProfiles": [
            {
                "Container": "mp4,m4v,mov,mkv,webm,ts,m2ts,avi",
                "Type": "Video",
                "VideoCodec": "h264,hevc,vp9,av1,mpeg4",
                "AudioCodec": "aac,mp3,ac3,eac3,opus,flac,vorbis,pcm"
            },
            {
                "Container": "mp3,aac,m4a,flac,ogg,opus,wav",
                "Type": "Audio"
            }
        ],
        "TranscodingProfiles": [
            {
                "Container": "mp4",
                "Type": "Video",
                "AudioCodec": "aac,ac3",
                "VideoCodec": "h264",
                "Protocol": "http",
                "Context": "Streaming",
                "MaxAudioChannels": "6"
            },
            {
                "Container": "ts",
                "Type": "Video",
                "AudioCodec": "aac",
                "VideoCodec": "h264",
                "Protocol": "hls",
                "Context": "Streaming",
                "MaxAudioChannels": "6",
                "MinSegments": 1,
                "BreakOnNonKeyFrames": true
            }
        ],
        "ContainerProfiles": [],
        "CodecProfiles": [
            {
                "Type": "Video",
                "Codec": "h264",
                "Conditions": [
                    { "Condition": "LessThanEqual", "Property": "VideoLevel", "Value": "52", "IsRequired": false }
                ]
            },
            {
                "Type": "VideoAudio",
                "Conditions": [
                    { "Condition": "LessThanEqual", "Property": "AudioChannels", "Value": "8", "IsRequired": false }
                ]
            }
        ],
        "SubtitleProfiles": [
            { "Format": "vtt", "Method": "External" },
            { "Format": "srt", "Method": "External" },
            { "Format": "ass", "Method": "External" },
            { "Format": "ssa", "Method": "External" },
            { "Format": "pgssub", "Method": "Embed" },
            { "Format": "dvdsub", "Method": "Embed" }
        ]
    })
}

/// Perfil do PC com libmpv: decodifica praticamente tudo direto,
/// legenda externa em qualquer formato de texto e embutida nas de imagem.
pub fn pc_device_profile() -> serde_json::Value {
    let mut profile = android_device_profile();
    profile["Name"] = "RustFin PC".into();
    profile["DirectPlayProfiles"][0]["VideoCodec"] =
        "h264,hevc,vp8,vp9,av1,mpeg2video,mpeg4,vc1,wmv3,theora".into();
    profile["DirectPlayProfiles"][0]["AudioCodec"] =
        "aac,mp3,ac3,eac3,dts,truehd,opus,flac,vorbis,pcm,alac".into();
    profile["DirectPlayProfiles"][0]["Container"] =
        "mp4,m4v,mov,mkv,webm,ts,m2ts,avi,wmv,flv,mpg,mpeg,ogv".into();
    profile
}

/// Capacidades declaradas pela interface webOS no pedido de
/// reprodução. A TV antiga e a nova não decodificam a mesma coisa,
/// então quem sabe é a interface, que lê a plataforma, e o perfil
/// nasce conservador: sem declaração, só H.264 e AAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebOsCaps {
    pub hevc: bool,
    pub vp9: bool,
    pub ac3: bool,
    pub eac3: bool,
    pub max_width: Option<i64>,
    pub max_height: Option<i64>,
}

impl Default for WebOsCaps {
    fn default() -> Self {
        Self {
            hevc: false,
            vp9: false,
            ac3: true,
            eac3: false,
            max_width: None,
            max_height: None,
        }
    }
}

/// Perfil do aparelho webOS para o PlaybackInfo. Quem decodifica
/// não é o Chromium da interface, é o pipeline de mídia da TV por
/// trás do elemento de vídeo, o mesmo que o Litefin usa na mesma
/// TV: HEVC, DTS e contêiner MKV diretos, sem transcode. O
/// canPlayType do Chromium 53 mente para HEVC e DTS, por isso o
/// perfil declara o que a TV faz e não o que a interface detecta.
/// Transcode vai HLS em TS segmentado, tocado pelo hls.js embutido
/// na interface. Causa provada na TV real em 2027-01-01, versão
/// 1.2.8: o MP4 progressivo da queima de DVDSUB iniciava o encode
/// no servidor e a TV não consumia o fluxo, o servidor matava o
/// job sem consumidor em cerca de 22 segundos e a legenda declarava
/// erro depois de um minuto. Segmento HLS é pedido um a um pelo
/// hls.js, então há consumidor desde o primeiro segmento, igual ao
/// caminho do Litefin no webOS abaixo do 5. Áudio do transcode só
/// AAC, porque AC3 em TS o hls.js rejeita no MSE. Legenda de texto
/// vai externa em VTT. Legenda de
/// imagem, DVDSUB e PGS, vai Encode declarado: declarar Embed
/// mantinha o direct play, mas o pipeline da TV não expunha a faixa
/// em textTracks e a legenda simplesmente não aparecia, falha
/// silenciosa provada na 1.2.3. Com Encode, legenda desligada ou de
/// texto segue direct play e só a escolha manual de imagem
/// renegocia com queima, com o teto de webos_encode_profile. O que
/// forçava queima com legenda desligada era omitir o
/// SubtitleStreamIndex, corrigido mandando -1 explícito.
pub fn webos_device_profile(caps: WebOsCaps) -> serde_json::Value {
    let _ = caps.hevc;
    let _ = caps.ac3;
    let _ = caps.eac3;
    let mut video_codecs = vec!["h264", "hevc", "mpeg2video", "mpeg4", "vc1"];
    if caps.vp9 {
        video_codecs.push("vp9");
    }
    let audio_codecs = vec![
        "aac", "mp3", "ac3", "eac3", "dts", "dtshd", "truehd", "flac", "opus", "vorbis",
    ];
    let mut conditions = vec![serde_json::json!({
        "Condition": "LessThanEqual",
        "Property": "VideoLevel",
        "Value": "51",
        "IsRequired": false
    })];
    if let Some(width) = caps.max_width.filter(|w| *w > 0) {
        conditions.push(serde_json::json!({
            "Condition": "LessThanEqual",
            "Property": "Width",
            "Value": width.to_string(),
            "IsRequired": false
        }));
    }
    if let Some(height) = caps.max_height.filter(|h| *h > 0) {
        conditions.push(serde_json::json!({
            "Condition": "LessThanEqual",
            "Property": "Height",
            "Value": height.to_string(),
            "IsRequired": false
        }));
    }
    serde_json::json!({
        "Name": "RustFin webOS",
        "MaxStreamingBitrate": 120_000_000,
        "MaxStaticBitrate": 120_000_000,
        "MusicStreamingTranscodingBitrate": 384_000,
        "DirectPlayProfiles": [
            {
                "Container": "mp4,m4v,mov,mkv,ts,m2ts,avi,mpg,mpeg,webm,wmv,asf,vob,ogv",
                "Type": "Video",
                "VideoCodec": video_codecs.join(","),
                "AudioCodec": audio_codecs.join(",")
            },
            {
                "Container": "mp3,aac,m4a,flac,ogg,opus,wav",
                "Type": "Audio"
            }
        ],
        "TranscodingProfiles": [
            {
                "Container": "ts",
                "Type": "Video",
                "AudioCodec": "aac",
                "VideoCodec": "h264",
                "Protocol": "hls",
                "Context": "Streaming",
                "MaxAudioChannels": 6,
                "MinSegments": 1,
                "SegmentLength": 2,
                "BreakOnNonKeyFrames": true
            },
            {
                "Container": "mp4",
                "Type": "Video",
                "AudioCodec": "aac,ac3",
                "VideoCodec": "h264",
                "Protocol": "http",
                "Context": "Streaming",
                "MaxAudioChannels": 8
            }
        ],
        "ContainerProfiles": [],
        "CodecProfiles": [
            {
                "Type": "Video",
                "Codec": "h264",
                "Conditions": conditions
            },
            {
                "Type": "VideoAudio",
                "Conditions": [
                    { "Condition": "LessThanEqual", "Property": "AudioChannels", "Value": "8", "IsRequired": false }
                ]
            }
        ],
        "SubtitleProfiles": [
            { "Format": "vtt", "Method": "External" },
            { "Format": "srt", "Method": "External" },
            { "Format": "ass", "Method": "External" },
            { "Format": "ssa", "Method": "External" },
            { "Format": "dvdsub", "Method": "Encode" },
            { "Format": "pgssub", "Method": "Encode" }
        ]
    })
}

/// Teto da queima de legenda de imagem na TV, em bits por segundo.
/// O servidor de casa tem 1 CPU: queimar DVDSUB em 4K a 119 Mbps,
/// como o PlaybackInfo do Lawrence montava, nem o começo entregava.
/// 12 Mbps com largura e altura presas em 1080p é o que ele aguenta
/// entregando o começo, e a interface avisa a queima antes.
pub const WEBOS_ENCODE_MAX_BITRATE: i64 = 12_000_000;

/// Perfil da renegociação com queima: mesmo perfil da TV, com teto
/// de bitrate e de resolução para o transcode caber no servidor.
pub fn webos_encode_profile(caps: WebOsCaps) -> serde_json::Value {
    let mut profile = webos_device_profile(caps);
    profile["MaxStreamingBitrate"] = WEBOS_ENCODE_MAX_BITRATE.into();
    profile["MaxStaticBitrate"] = WEBOS_ENCODE_MAX_BITRATE.into();
    // Queima só HLS segmentado. MP4 progressivo foi o caminho que a
    // TV não consumiu e o servidor matou sem consumidor.
    if let Some(transcoding) = profile["TranscodingProfiles"].as_array_mut() {
        transcoding.retain(|p| p["Protocol"] == "hls");
    }
    if let Some(conditions) = profile["CodecProfiles"][0]["Conditions"].as_array_mut() {
        conditions.retain(|c| c["Property"] != "Width" && c["Property"] != "Height");
        conditions.push(serde_json::json!({
            "Condition": "LessThanEqual",
            "Property": "Width",
            "Value": "1920",
            "IsRequired": false
        }));
        conditions.push(serde_json::json!({
            "Condition": "LessThanEqual",
            "Property": "Height",
            "Value": "1080",
            "IsRequired": false
        }));
    }
    profile
}

#[cfg(test)]
mod webos_profile_tests {
    use super::*;

    #[test]
    fn perfil_webos_declara_pipeline_da_tv() {
        let profile = webos_device_profile(WebOsCaps::default());
        let direct = &profile["DirectPlayProfiles"][0];
        assert!(direct["VideoCodec"].as_str().unwrap().contains("hevc"));
        assert!(direct["AudioCodec"].as_str().unwrap().contains("dts"));
        assert!(direct["Container"].as_str().unwrap().contains("mkv"));
        assert_eq!(profile["TranscodingProfiles"][0]["Protocol"], "hls");
        assert_eq!(profile["TranscodingProfiles"][0]["Container"], "ts");
        assert_eq!(profile["TranscodingProfiles"][0]["AudioCodec"], "aac");
        assert_eq!(profile["TranscodingProfiles"][0]["VideoCodec"], "h264");
        assert_eq!(profile["TranscodingProfiles"][0]["SegmentLength"], 2);
        assert_eq!(profile["MaxStreamingBitrate"], 120_000_000);
        assert_eq!(profile["TranscodingProfiles"][0]["MaxAudioChannels"], 6);
        let subs = profile["SubtitleProfiles"].as_array().unwrap();
        for format in ["dvdsub", "pgssub"] {
            assert!(subs
                .iter()
                .any(|sub| { sub["Format"] == format && sub["Method"] == "Encode" }));
            assert!(!subs
                .iter()
                .any(|sub| { sub["Format"] == format && sub["Method"] == "Embed" }));
        }
        for format in ["vtt", "srt", "ass", "ssa"] {
            assert!(subs
                .iter()
                .any(|sub| { sub["Format"] == format && sub["Method"] == "External" }));
        }
    }

    #[test]
    fn perfil_encode_tem_teto_que_o_servidor_aguenta() {
        let profile = webos_encode_profile(WebOsCaps {
            max_width: Some(3840),
            max_height: Some(2160),
            ..Default::default()
        });
        assert_eq!(profile["MaxStreamingBitrate"], WEBOS_ENCODE_MAX_BITRATE);
        let transcoding = profile["TranscodingProfiles"].as_array().unwrap();
        assert_eq!(transcoding.len(), 1);
        assert_eq!(transcoding[0]["Protocol"], "hls");
        let conditions = profile["CodecProfiles"][0]["Conditions"]
            .as_array()
            .unwrap();
        assert!(conditions
            .iter()
            .any(|c| c["Property"] == "Width" && c["Value"] == "1920"));
        assert!(conditions
            .iter()
            .any(|c| c["Property"] == "Height" && c["Value"] == "1080"));
        assert!(!conditions.iter().any(|c| c["Value"] == "3840"));
    }

    #[test]
    fn perfil_webos_com_hevc_e_limite_declarados() {
        let caps = WebOsCaps {
            hevc: true,
            eac3: true,
            max_width: Some(3840),
            max_height: Some(2160),
            ..Default::default()
        };
        let profile = webos_device_profile(caps);
        let direct = &profile["DirectPlayProfiles"][0];
        assert!(direct["VideoCodec"].as_str().unwrap().contains("hevc"));
        assert!(direct["AudioCodec"].as_str().unwrap().contains("eac3"));
        let conditions = profile["CodecProfiles"][0]["Conditions"]
            .as_array()
            .unwrap();
        assert!(conditions
            .iter()
            .any(|c| c["Property"] == "Width" && c["Value"] == "3840"));
        assert!(conditions
            .iter()
            .any(|c| c["Property"] == "Height" && c["Value"] == "2160"));
    }
}
