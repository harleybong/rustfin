//! Modelos da API do servidor, Jellyfin e Ferrofin falam o mesmo formato.
//! Campos desconhecidos são ignorados, campo que falta não derruba a tela.

use crate::extras::TrickplayInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Mapa de trickplay do item: fonte de mídia, depois largura da
/// miniatura em texto, como o servidor manda no BaseItemDto.
/// A chave externa nem sempre é o id da fonte em servidores antigos,
/// por isso quem consome usa `Item::trickplay_for`, que aceita
/// qualquer fonte quando a pedida não existe.
pub type TrickplayMap = HashMap<String, HashMap<String, TrickplayInfo>>;

/// Campo de lista ou mapa que o servidor pode mandar nulo.
pub(crate) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ServerInfo {
    pub id: String,
    pub server_name: String,
    pub version: String,
    pub product_name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct User {
    pub id: String,
    pub name: String,
    pub has_password: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct AuthResult {
    pub user: User,
    pub access_token: String,
    pub server_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct QuickConnect {
    pub code: String,
    pub secret: String,
    pub authenticated: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct UserData {
    pub playback_position_ticks: i64,
    pub played_percentage: Option<f64>,
    pub played: bool,
    pub is_favorite: bool,
    pub unplayed_item_count: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(rename = "Type")]
    pub item_type: String,
    pub collection_type: Option<String>,
    pub production_year: Option<i64>,
    pub run_time_ticks: Option<i64>,
    pub overview: Option<String>,
    pub genres: Vec<String>,
    pub community_rating: Option<f64>,
    pub series_name: Option<String>,
    pub season_name: Option<String>,
    pub parent_index_number: Option<i64>,
    pub index_number: Option<i64>,
    pub child_count: Option<i64>,
    pub series_id: Option<String>,
    pub season_id: Option<String>,
    pub people: Vec<Person>,
    pub media_sources: Vec<MediaSource>,
    pub user_data: Option<UserData>,
    pub image_tags: std::collections::HashMap<String, String>,
    pub parent_id: Option<String>,
    pub media_type: Option<String>,
    /// Id da entrada dentro de uma playlist, diferente do id do item.
    /// Remover ou mover entrada usa este valor, não o id do item.
    pub playlist_item_id: Option<String>,
    pub date_created: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub album_artist: Option<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub artists: Vec<String>,
    #[serde(deserialize_with = "null_as_default")]
    pub artist_items: Vec<NameIdPair>,
    /// Dimensões da foto, quando o item é foto.
    pub width: Option<i64>,
    pub height: Option<i64>,
    #[serde(deserialize_with = "null_as_default")]
    pub trickplay: TrickplayMap,
}

/// Par nome e id, usado em artistas, gêneros e estúdios do item.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct NameIdPair {
    pub name: String,
    pub id: String,
}

/// Teto do elenco exibido nas três telas. Sem teto, filme com
/// centenas de pessoas fazia a TV baixar todas as fotos e o
/// Android baixar 20 em sequência antes de mostrar qualquer uma.
pub const CAST_LIMIT: usize = 20;

impl Item {
    /// Elenco exibido, limitado igual nas três telas.
    pub fn cast(&self) -> &[Person] {
        &self.people[..self.people.len().min(CAST_LIMIT)]
    }

    /// Progresso de 0 a 1 para a barra do cartão, quando houver.
    pub fn progress(&self) -> Option<f64> {
        let data = self.user_data.as_ref()?;
        if let Some(pct) = data.played_percentage {
            return Some((pct / 100.0).clamp(0.0, 1.0));
        }
        let total = self.run_time_ticks?;
        if total <= 0 || data.playback_position_ticks <= 0 {
            return None;
        }
        Some((data.playback_position_ticks as f64 / total as f64).clamp(0.0, 1.0))
    }

    /// Minutos que faltam para acabar, para o texto do cartão.
    pub fn minutes_left(&self) -> Option<i64> {
        let data = self.user_data.as_ref()?;
        let total = self.run_time_ticks?;
        let left_ticks = total - data.playback_position_ticks;
        if left_ticks <= 0 {
            return None;
        }
        // 10 milhões de ticks por segundo no formato do servidor.
        Some(left_ticks / 600_000_000)
    }

    pub fn is_library(&self) -> bool {
        self.item_type == "CollectionFolder" || self.collection_type.is_some()
    }

    /// Tipo conhecido do item. Tipo novo do servidor volta em
    /// `ItemKind::Other`, sem perder o texto original.
    pub fn kind(&self) -> crate::extras::ItemKind {
        crate::extras::ItemKind::from_server(&self.item_type)
    }

    /// Artista para a tela de música: lista de artistas, senão o
    /// artista do álbum.
    pub fn artist_label(&self) -> Option<String> {
        if !self.artists.is_empty() {
            return Some(self.artists.join(", "));
        }
        self.album_artist.clone().filter(|name| !name.is_empty())
    }

    /// Trickplay da fonte pedida na largura mais perto da desejada.
    /// Sem a fonte pedida, usa qualquer fonte com miniatura, porque
    /// servidor antigo nem sempre usa o id da fonte como chave.
    pub fn trickplay_for(
        &self,
        media_source_id: Option<&str>,
        preferred_width: i64,
    ) -> Option<&TrickplayInfo> {
        let by_width = media_source_id
            .and_then(|id| self.trickplay.get(id))
            .filter(|map| !map.is_empty())
            .or_else(|| self.trickplay.values().find(|map| !map.is_empty()))?;
        let mut infos: Vec<&TrickplayInfo> = by_width.values().collect();
        infos.sort_by_key(|info| info.width);
        infos
            .iter()
            .find(|info| info.width >= preferred_width)
            .copied()
            .or_else(|| infos.last().copied())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct ItemsResult {
    pub items: Vec<Item>,
    pub total_record_count: i64,
    pub start_index: i64,
}

/// Pessoa do elenco e da equipe, para a fileira da tela de detalhes.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    #[serde(rename = "Type")]
    pub person_type: String,
    pub primary_image_tag: Option<String>,
}

/// Faixa de mídia dentro de uma fonte: vídeo, áudio ou legenda.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaStream {
    pub index: i64,
    #[serde(rename = "Type")]
    pub stream_type: String,
    pub codec: Option<String>,
    pub language: Option<String>,
    pub display_title: Option<String>,
    pub title: Option<String>,
    pub channels: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub is_default: bool,
    pub is_external: bool,
    pub delivery_method: Option<String>,
    pub delivery_url: Option<String>,
}

impl MediaStream {
    /// Entrega externa decidida pelo servidor. IsExternal sozinho não
    /// basta: faixa embutida entregue como External também é arquivo
    /// lateral, e o PC contava ela no sid do mpv por olhar só o campo.
    pub fn is_external_delivery(&self) -> bool {
        self.is_external
            || self
                .delivery_method
                .as_deref()
                .map(|method| method.eq_ignore_ascii_case("External"))
                .unwrap_or(false)
    }

    pub fn is_encode_delivery(&self) -> bool {
        self.delivery_method
            .as_deref()
            .map(|method| method.eq_ignore_ascii_case("Encode"))
            .unwrap_or(false)
    }

    /// Legenda de imagem, DVDSUB e PGS: não vira texto sem queima.
    pub fn is_image_subtitle(&self) -> bool {
        matches!(
            self.codec
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "pgssub" | "pgs" | "hdmv_pgs_subtitle" | "dvdsub" | "vobsub" | "dvd_subtitle" | "xsub"
        )
    }

    /// Rótulo para o seletor de faixa, igual ao que o servidor manda.
    pub fn label(&self) -> String {
        if let Some(title) = &self.display_title {
            if !title.is_empty() {
                return title.clone();
            }
        }
        let mut parts = Vec::new();
        if let Some(lang) = &self.language {
            parts.push(lang.to_uppercase());
        }
        if let Some(codec) = &self.codec {
            parts.push(codec.to_uppercase());
        }
        if parts.is_empty() {
            format!("Faixa {}", self.index)
        } else {
            parts.join(" · ")
        }
    }
}

/// Fonte de mídia de um item, com a decisão do servidor sobre tocar
/// direto ou transcodificar, vinda do PlaybackInfo oficial.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct MediaSource {
    pub id: String,
    pub name: Option<String>,
    pub container: Option<String>,
    pub run_time_ticks: Option<i64>,
    pub supports_direct_play: bool,
    pub supports_direct_stream: bool,
    pub supports_transcoding: bool,
    pub transcoding_url: Option<String>,
    pub transcoding_sub_protocol: Option<String>,
    pub e_tag: Option<String>,
    pub default_audio_stream_index: Option<i64>,
    pub default_subtitle_stream_index: Option<i64>,
    pub media_streams: Vec<MediaStream>,
}

impl MediaSource {
    pub fn streams_of(&self, kind: &str) -> Vec<&MediaStream> {
        self.media_streams
            .iter()
            .filter(|s| s.stream_type.eq_ignore_ascii_case(kind))
            .collect()
    }

    /// Resumo de vídeo para a tela de detalhes, por exemplo 1080p HEVC.
    pub fn video_summary(&self) -> String {
        let Some(video) = self.streams_of("Video").into_iter().next() else {
            return String::new();
        };
        let mut parts = Vec::new();
        if let Some(height) = video.height {
            parts.push(format!("{height}p"));
        }
        if let Some(codec) = &video.codec {
            parts.push(codec.to_uppercase());
        }
        parts.join(" · ")
    }
}

/// Resposta do POST /Items/{id}/PlaybackInfo.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "PascalCase", default)]
pub struct PlaybackInfo {
    pub media_sources: Vec<MediaSource>,
    pub play_session_id: String,
}

#[cfg(test)]
mod cast_tests {
    #[test]
    fn entrega_externa_e_imagem_em_ordem_mista() {
        let stream = |codec: &str, external: bool, delivery: Option<&str>| MediaStream {
            codec: Some(codec.into()),
            is_external: external,
            delivery_method: delivery.map(|d| d.to_string()),
            ..Default::default()
        };
        // Ordem mista igual a arquivo real: externa, embutida de
        // texto entregue External, imagem Embed, imagem Encode.
        let streams = vec![
            stream("srt", true, Some("External")),
            stream("srt", false, Some("External")),
            stream("dvdsub", false, Some("Embed")),
            stream("pgssub", false, Some("Encode")),
            stream("ass", false, None),
        ];
        let external: Vec<bool> = streams.iter().map(|s| s.is_external_delivery()).collect();
        assert_eq!(external, vec![true, true, false, false, false]);
        let image: Vec<bool> = streams.iter().map(|s| s.is_image_subtitle()).collect();
        assert_eq!(image, vec![false, false, true, true, false]);
        assert!(streams[3].is_encode_delivery());
        assert!(!streams[2].is_encode_delivery());
    }

    use super::*;

    #[test]
    fn elenco_exibido_tem_teto() {
        let mut item = Item {
            people: (0..50)
                .map(|i| Person {
                    id: i.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        assert_eq!(item.cast().len(), CAST_LIMIT);
        item.people.truncate(3);
        assert_eq!(item.cast().len(), 3);
    }
}
