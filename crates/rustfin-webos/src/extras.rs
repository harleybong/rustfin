//! Extras leves da TV que o núcleo ainda não expõe: segmentos de
//! abertura e créditos, miniaturas trickplay, bibliotecas de música,
//! fotos, coleções e playlists, sessões, SyncPlay básico por consulta
//! periódica e aparência da legenda.
//!
//! Tudo aqui é normalização pura da resposta do servidor para o JSON
//! local. Quem fala com o servidor é `api.rs`, com o token guardado no
//! serviço. A interface nunca vê token, endereço interno de sessão nem
//! campo que não precisa mostrar.
//!
//! Chromecast fica fora de propósito: a TV já é o aparelho que recebe
//! transmissão, não faz sentido ela procurar outro Chromecast para
//! mandar o vídeo. A declaração vai em `capabilities_json` para a
//! interface explicar isso em vez de mostrar botão morto.

use serde_json::{json, Value};

pub const TICKS_PER_SECOND: i64 = 10_000_000;

pub fn capabilities_json() -> Value {
    json!({
        "segments": { "available": true, "server_dependent": true },
        "trickplay": { "available": true, "server_dependent": true },
        "music": { "available": true },
        "photos": { "available": true },
        "collections": { "available": true },
        "playlists": { "available": true },
        "subtitle_style": { "available": true, "external_track_only": true },
        "sessions": { "available": true, "server_dependent": true },
        "syncplay": {
            "available": true,
            "mode": "basic_polling",
            "websocket": false,
            "note": "SyncPlay básico por consulta periódica ao grupo. Sem WebSocket, a sincronia é de poucos segundos, não quadro a quadro."
        },
        "chromecast": {
            "available": false,
            "reason_code": "tv_is_receiver",
            "reason": "Chromecast não se aplica na TV: ela já é o aparelho que recebe a transmissão. Para assistir junto, use o SyncPlay."
        },
        "downloads": {
            "available": false,
            "reason_code": "webos_storage_lifecycle"
        }
    })
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

fn ticks_seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND as f64
}

/// Segmentos do servidor viram lista curta e ordenada. Só tipos que a
/// TV sabe pular entram; segmento invertido ou vazio é descartado.
pub fn segments_json(raw: &Value) -> Value {
    let items = raw["Items"]
        .as_array()
        .or_else(|| raw.as_array())
        .cloned()
        .unwrap_or_default();
    let mut segments: Vec<Value> = Vec::new();
    for item in &items {
        let kind = text(item, "Type").to_lowercase();
        if !matches!(
            kind.as_str(),
            "intro" | "outro" | "recap" | "preview" | "commercial"
        ) {
            continue;
        }
        let start = item["StartTicks"].as_i64().unwrap_or(0).max(0);
        let end = item["EndTicks"].as_i64().unwrap_or(0);
        if end <= start {
            continue;
        }
        segments.push(json!({
            "type": kind,
            "start_ticks": start,
            "end_ticks": end,
            "start_seconds": ticks_seconds(start),
            "end_seconds": ticks_seconds(end),
        }));
    }
    segments.sort_by_key(|s| s["start_ticks"].as_i64().unwrap_or(0));
    json!({
        "available": !segments.is_empty(),
        "segments": segments,
    })
}

/// Manifesto trickplay do item: o servidor guarda por fonte e por
/// largura. A TV escolhe a menor largura que ainda fica legível no
/// balão sobre a barra, para não baixar folha gigante.
pub fn trickplay_json(item_id: &str, raw_item: &Value) -> Value {
    let mut best: Option<(i64, Value)> = None;
    if let Some(by_source) = raw_item["Trickplay"].as_object() {
        for widths in by_source.values() {
            if let Some(by_width) = widths.as_object() {
                for (width_key, info) in by_width {
                    let width = info["Width"]
                        .as_i64()
                        .or_else(|| width_key.parse().ok())
                        .unwrap_or(0);
                    let count = info["ThumbnailCount"].as_i64().unwrap_or(0);
                    let interval = info["Interval"].as_i64().unwrap_or(0);
                    if width <= 0 || count <= 0 || interval <= 0 {
                        continue;
                    }
                    let score = (width - 320).abs();
                    let replace = match &best {
                        None => true,
                        Some((best_score, _)) => score < *best_score,
                    };
                    if replace {
                        best = Some((
                            score,
                            json!({
                                "available": true,
                                "width": width,
                                "height": info["Height"].as_i64().unwrap_or(0),
                                "tile_width": info["TileWidth"].as_i64().unwrap_or(1).max(1),
                                "tile_height": info["TileHeight"].as_i64().unwrap_or(1).max(1),
                                "thumbnail_count": count,
                                "interval_ms": interval,
                                "tile_url_template": format!(
                                    "/api/items/{item_id}/trickplay/{width}/{{index}}.jpg"
                                ),
                            }),
                        ));
                    }
                }
            }
        }
    }
    best.map(|(_, value)| value)
        .unwrap_or_else(|| json!({ "available": false }))
}

/// Item cru do servidor no mesmo formato de `item_json`, com os campos
/// que música e foto precisam e o modelo do núcleo não carrega.
pub fn browse_item_json(raw: &Value) -> Value {
    let id = text(raw, "Id");
    let image = raw["ImageTags"]["Primary"].as_str().map(|tag| {
        format!(
            "/img/{id}/Primary?w=280&h=420&tag={}",
            rustfin_core::client::percent_encode(tag)
        )
    });
    let thumb_tag = raw["ImageTags"]["Thumb"]
        .as_str()
        .or_else(|| raw["ImageTags"]["Backdrop"].as_str())
        .or_else(|| raw["ImageTags"]["Primary"].as_str());
    let thumb = thumb_tag.map(|tag| {
        format!(
            "/img/{id}/Primary?w=590&h=333&tag={}",
            rustfin_core::client::percent_encode(tag)
        )
    });
    let user = &raw["UserData"];
    let run = raw["RunTimeTicks"].as_i64();
    let position = user["PlaybackPositionTicks"].as_i64().unwrap_or(0);
    let progress = match (user["PlayedPercentage"].as_f64(), run) {
        (Some(pct), _) => Some((pct / 100.0).clamp(0.0, 1.0)),
        (None, Some(total)) if total > 0 && position > 0 => {
            Some((position as f64 / total as f64).clamp(0.0, 1.0))
        }
        _ => None,
    };
    let artists: Vec<String> = raw["Artists"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| a.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    json!({
        "id": id,
        "name": text(raw, "Name"),
        "type": text(raw, "Type"),
        "collection_type": raw["CollectionType"].as_str(),
        "year": raw["ProductionYear"].as_i64(),
        "run_time_ticks": run,
        "overview": raw["Overview"].as_str(),
        "genres": raw["Genres"].as_array().cloned().unwrap_or_default(),
        "rating": raw["CommunityRating"].as_f64(),
        "series_name": raw["SeriesName"].as_str(),
        "season_name": raw["SeasonName"].as_str(),
        "parent_index_number": raw["ParentIndexNumber"].as_i64(),
        "index_number": raw["IndexNumber"].as_i64(),
        "child_count": raw["ChildCount"].as_i64(),
        "series_id": raw["SeriesId"].as_str(),
        "season_id": raw["SeasonId"].as_str(),
        "album": raw["Album"].as_str(),
        "album_artist": raw["AlbumArtist"].as_str(),
        "artists": artists,
        "progress": progress,
        "minutes_left": run.map(|total| ((total - position).max(0)) / 600_000_000),
        "playback_position_ticks": position,
        "played": user["Played"].as_bool().unwrap_or(false),
        "is_favorite": user["IsFavorite"].as_bool().unwrap_or(false),
        "unplayed_item_count": user["UnplayedItemCount"].as_i64(),
        "image": image,
        "thumb": thumb,
        "backdrop": thumb,
        "people": [],
        "media_sources": [],
    })
}

pub fn browse_list_json(raw: &Value) -> Value {
    let items = raw["Items"]
        .as_array()
        .or_else(|| raw.as_array())
        .cloned()
        .unwrap_or_default();
    json!({
        "items": items.iter().map(browse_item_json).collect::<Vec<_>>(),
        "total": raw["TotalRecordCount"].as_i64().unwrap_or(items.len() as i64),
        "start": raw["StartIndex"].as_i64().unwrap_or(0),
    })
}

/// Tipo de biblioteca pedido pela interface e como achar no servidor.
pub fn browse_kind(kind: &str) -> Option<(&'static str, &'static str)> {
    // (collection_type da biblioteca, IncludeItemTypes sem pai)
    match kind {
        "music" => Some(("music", "MusicArtist,MusicAlbum,Audio")),
        "photos" => Some(("photos", "PhotoAlbum,Photo")),
        "collections" => Some(("boxsets", "BoxSet")),
        "playlists" => Some(("playlists", "Playlist")),
        _ => None,
    }
}

/// Sessões do servidor sem endereço de rede, sem token e sem fila
/// inteira: só o que a tela de sessões mostra.
pub fn sessions_json(raw: &Value) -> Value {
    let items = raw.as_array().cloned().unwrap_or_default();
    let sessions: Vec<Value> = items
        .iter()
        .map(|s| {
            let now = &s["NowPlayingItem"];
            json!({
                "id": text(s, "Id"),
                "user_name": text(s, "UserName"),
                "client": text(s, "Client"),
                "device_name": text(s, "DeviceName"),
                "device_type": text(s, "DeviceType"),
                "is_active": s["IsActive"].as_bool().unwrap_or(false),
                "supports_remote_control": s["SupportsRemoteControl"].as_bool().unwrap_or(false),
                "now_playing": if now.is_object() {
                    json!({
                        "id": text(now, "Id"),
                        "name": text(now, "Name"),
                        "type": text(now, "Type"),
                        "series_name": now["SeriesName"].as_str(),
                    })
                } else {
                    Value::Null
                },
                "is_paused": s["PlayState"]["IsPaused"].as_bool().unwrap_or(false),
                "position_ticks": s["PlayState"]["PositionTicks"].as_i64().unwrap_or(0),
            })
        })
        .collect();
    json!({ "available": true, "sessions": sessions })
}

/// Grupo SyncPlay no formato curto que a TV consulta de tempos em
/// tempos. Aceita GroupId e o Id antigo.
pub fn syncplay_group_json(raw: &Value) -> Value {
    let id = {
        let group = text(raw, "GroupId");
        if group.is_empty() {
            text(raw, "Id")
        } else {
            group
        }
    };
    json!({
        "group_id": id,
        "group_name": text(raw, "GroupName"),
        "state": text(raw, "State"),
        "participants": raw["Participants"].as_array().cloned().unwrap_or_default(),
        "playing_item_id": raw["PlayingItemId"].as_str(),
        "position_ticks": raw["PositionTicks"].as_i64().unwrap_or(0),
        "playlist_item_id": raw["PlaylistItemId"].as_str(),
    })
}

pub fn syncplay_list_json(raw: &Value) -> Value {
    let items = raw.as_array().cloned().unwrap_or_default();
    json!({
        "available": true,
        "mode": "basic_polling",
        "groups": items.iter().map(syncplay_group_json).collect::<Vec<_>>(),
    })
}

/// Aparência da legenda guardada só na TV. Tamanho em percentual,
/// cor de uma lista curta e atraso em milissegundos com passo de 250.
pub fn subtitle_prefs_default() -> Value {
    json!({ "size_percent": 100, "color": "white", "delay_ms": 0 })
}

pub fn subtitle_prefs_normalize(raw: &Value, current: &Value) -> Result<Value, &'static str> {
    let mut out = if current.is_object() {
        current.clone()
    } else {
        subtitle_prefs_default()
    };
    if let Some(size) = raw["size_percent"].as_i64() {
        if !(75..=200).contains(&size) {
            return Err("tamanho de legenda fora de 75 a 200");
        }
        out["size_percent"] = json!(size);
    }
    if let Some(color) = raw["color"].as_str() {
        if !matches!(color, "white" | "yellow" | "cyan" | "green") {
            return Err("cor de legenda fora da lista");
        }
        out["color"] = json!(color);
    }
    if let Some(delay) = raw["delay_ms"].as_i64() {
        if !(-5000..=5000).contains(&delay) || delay % 250 != 0 {
            return Err("atraso de legenda fora de menos 5000 a 5000 em passos de 250");
        }
        out["delay_ms"] = json!(delay);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segmentos_ordenam_e_descartam_invalidos() {
        let raw = json!({ "Items": [
            { "Type": "Outro", "StartTicks": 3_000_000_000i64, "EndTicks": 3_300_000_000i64 },
            { "Type": "Intro", "StartTicks": 100_000_000, "EndTicks": 700_000_000 },
            { "Type": "Unknown", "StartTicks": 0, "EndTicks": 10 },
            { "Type": "Recap", "StartTicks": 50, "EndTicks": 50 }
        ]});
        let out = segments_json(&raw);
        assert_eq!(out["available"], true);
        assert_eq!(out["segments"][0]["type"], "intro");
        assert_eq!(out["segments"][0]["end_seconds"], 70.0);
        assert_eq!(out["segments"][1]["type"], "outro");
        assert_eq!(segments_json(&json!([]))["available"], false);
    }

    #[test]
    fn trickplay_escolhe_largura_perto_de_320() {
        let raw = json!({ "Trickplay": { "src1": {
            "160": { "Width": 160, "Height": 90, "TileWidth": 10, "TileHeight": 10,
                     "ThumbnailCount": 100, "Interval": 10000 },
            "320": { "Width": 320, "Height": 180, "TileWidth": 10, "TileHeight": 10,
                     "ThumbnailCount": 100, "Interval": 10000 },
            "640": { "Width": 640, "Height": 360, "TileWidth": 5, "TileHeight": 5,
                     "ThumbnailCount": 100, "Interval": 10000 }
        }}});
        let out = trickplay_json("abc", &raw);
        assert_eq!(out["available"], true);
        assert_eq!(out["width"], 320);
        assert_eq!(
            out["tile_url_template"],
            "/api/items/abc/trickplay/320/{index}.jpg"
        );
        assert_eq!(trickplay_json("abc", &json!({}))["available"], false);
    }

    #[test]
    fn item_de_musica_e_foto_mantem_campos() {
        let raw = json!({
            "Id": "a1", "Name": "Faixa", "Type": "Audio", "Album": "Disco",
            "Artists": ["Artista"], "RunTimeTicks": 2_000_000_000i64,
            "ImageTags": { "Primary": "tag 1" },
            "UserData": { "PlaybackPositionTicks": 500_000_000, "Played": false }
        });
        let out = browse_item_json(&raw);
        assert_eq!(out["album"], "Disco");
        assert_eq!(out["artists"][0], "Artista");
        assert_eq!(out["progress"], 0.25);
        assert_eq!(out["image"], "/img/a1/Primary?w=280&h=420&tag=tag%201");
    }

    #[test]
    fn sessao_nao_vaza_endereco_nem_token() {
        let raw = json!([{
            "Id": "s1", "UserName": "Ana", "Client": "Web", "DeviceName": "PC",
            "RemoteEndPoint": "192.168.0.9", "AccessToken": "segredo",
            "IsActive": true, "SupportsRemoteControl": true,
            "NowPlayingItem": { "Id": "m1", "Name": "Filme", "Type": "Movie" },
            "PlayState": { "IsPaused": true, "PositionTicks": 42 }
        }]);
        let out = sessions_json(&raw);
        let text = out.to_string();
        assert!(!text.contains("192.168"));
        assert!(!text.contains("segredo"));
        assert_eq!(out["sessions"][0]["now_playing"]["name"], "Filme");
        assert_eq!(out["sessions"][0]["is_paused"], true);
    }

    #[test]
    fn grupo_syncplay_aceita_id_antigo() {
        let out = syncplay_group_json(&json!({
            "Id": "g1", "GroupName": "Sala", "State": "Playing",
            "Participants": ["Ana"], "PlayingItemId": "m1", "PositionTicks": 7
        }));
        assert_eq!(out["group_id"], "g1");
        assert_eq!(out["state"], "Playing");
    }

    #[test]
    fn legenda_valida_tamanho_cor_e_atraso() {
        let current = subtitle_prefs_default();
        let out = subtitle_prefs_normalize(
            &json!({ "size_percent": 150, "color": "yellow", "delay_ms": -500 }),
            &current,
        )
        .unwrap();
        assert_eq!(out["size_percent"], 150);
        assert_eq!(out["color"], "yellow");
        assert_eq!(out["delay_ms"], -500);
        assert!(subtitle_prefs_normalize(&json!({ "size_percent": 300 }), &current).is_err());
        assert!(subtitle_prefs_normalize(&json!({ "color": "pink" }), &current).is_err());
        assert!(subtitle_prefs_normalize(&json!({ "delay_ms": 100 }), &current).is_err());
    }

    #[test]
    fn chromecast_declarado_fora_na_tv() {
        let caps = capabilities_json();
        assert_eq!(caps["chromecast"]["available"], false);
        assert_eq!(caps["chromecast"]["reason_code"], "tv_is_receiver");
        assert_eq!(caps["syncplay"]["mode"], "basic_polling");
    }
}
