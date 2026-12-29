//! Testes das rotas novas com transporte fictício que grava método,
//! endereço e corpo, sem servidor real.

use rustfin_core::{
    Client, ItemKind, MediaSegmentType, PlaystateCommand, RemotePlayCommand, Response, Transport,
};
use std::sync::{Arc, Mutex};

struct FakeTransport {
    calls: Arc<Mutex<Vec<(String, String, String)>>>,
}

impl Transport for FakeTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        _headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> rustfin_core::Result<Response> {
        self.calls.lock().unwrap().push((
            method.to_string(),
            url.to_string(),
            body.unwrap_or("").to_string(),
        ));
        let body = if url.contains("/MediaSegments/") {
            r#"{"Items":[
                {"Id":"seg-1","ItemId":"filme-1","Type":"Intro","StartTicks":100,"EndTicks":900},
                {"Id":"seg-2","ItemId":"filme-1","Type":"Outro","StartTicks":5000,"EndTicks":6000}
            ],"TotalRecordCount":2,"StartIndex":0}"#
        } else if url.contains("/RemoteSearch/Subtitles/") && method == "GET" {
            r#"[{"Id":"leg/1","Name":"Filme 2024","ProviderName":"Provedor","ThreeLetterISOLanguageName":"por","Format":"srt","DownloadCount":12,"IsHashMatch":true}]"#
        } else if url.contains("/SyncPlay/List") {
            r#"[{"GroupId":"grupo-1","GroupName":"Cinema","State":"Waiting","Participants":["Ana","Beto"],"LastUpdatedAt":"2026-12-29T10:00:00Z"}]"#
        } else if url.contains("/SyncPlay/New") {
            r#"{"GroupId":"grupo-2","GroupName":"Cinema","State":"Idle","Participants":["Ana"]}"#
        } else if url.contains("/Sessions?") {
            r#"[{"Id":"sessao-1","UserName":"Ana","Client":"RustFin","DeviceName":"TV da sala","IsActive":true,"SupportsMediaControl":true,"SupportsRemoteControl":true,"SupportedCommands":["SetVolume","Mute"],"NowPlayingItem":{"Id":"filme-1","Name":"Maré Alta","Type":"Movie"},"PlayState":{"PositionTicks":123,"IsPaused":true,"VolumeLevel":40}}]"#
        } else if url.contains("/Items?")
            || url.contains("/Playlists/")
            || url.contains("/InstantMix")
        {
            r#"{"Items":[{"Id":"faixa-1","Name":"Rio","Type":"Audio","Album":"Maré","Artists":["Ana"],"ArtistItems":[{"Name":"Ana","Id":"artista-1"}],"PlaylistItemId":"entrada-1","Trickplay":null}],"TotalRecordCount":1,"StartIndex":0}"#
        } else {
            ""
        };
        Ok(Response {
            status: 200,
            body: body.to_string(),
        })
    }
}

type Calls = Arc<Mutex<Vec<(String, String, String)>>>;

fn client() -> (Client<FakeTransport>, Calls) {
    let calls: Calls = Arc::new(Mutex::new(Vec::new()));
    let mut client = Client::new(
        FakeTransport {
            calls: calls.clone(),
        },
        "http://servidor.local:8097",
        "Celular",
        "aparelho-1",
    );
    client.set_session("usuario-1", "token-ficticio");
    (client, calls)
}

fn seen(calls: &Calls) -> Vec<String> {
    calls
        .lock()
        .unwrap()
        .iter()
        .map(|(method, url, body)| format!("{method} {url} {body}"))
        .collect()
}

#[test]
fn segmentos_intro_e_creditos() {
    let (client, calls) = client();
    let segments = client
        .media_segments(
            "filme-1",
            &[MediaSegmentType::Intro, MediaSegmentType::Outro],
        )
        .unwrap();
    assert_eq!(segments.len(), 2);
    assert!(segments[0].is_intro());
    assert!(segments[1].is_credits());
    assert_eq!(segments[0].skip_target_ticks(), 900);
    assert!(seen(&calls)[0]
        .contains("/MediaSegments/filme-1?includeSegmentTypes=Intro&includeSegmentTypes=Outro"));
}

#[test]
fn trickplay_url_e_escolha_de_largura() {
    let (client, _calls) = client();
    assert_eq!(
        client.trickplay_tile_url("filme-1", 320, 2),
        "http://servidor.local:8097/Videos/filme-1/Trickplay/320/2.jpg?ApiKey=token-ficticio"
    );
    assert!(client
        .trickplay_playlist_url("filme-1", 320)
        .contains("/Trickplay/320/tiles.m3u8"));
    let item: rustfin_core::Item = serde_json::from_str(
        r#"{"Id":"filme-1","Name":"Maré","Type":"Movie","Trickplay":{"fonte-1":{"160":{"Width":160,"Height":90,"TileWidth":10,"TileHeight":10,"ThumbnailCount":50,"Interval":10000,"Bandwidth":1},"320":{"Width":320,"Height":180,"TileWidth":10,"TileHeight":10,"ThumbnailCount":50,"Interval":10000,"Bandwidth":2}}}}"#,
    )
    .unwrap();
    assert_eq!(item.trickplay_for(Some("fonte-1"), 200).unwrap().width, 320);
    assert_eq!(item.trickplay_for(Some("outra"), 100).unwrap().width, 160);
    assert_eq!(item.trickplay_for(None, 999).unwrap().width, 320);
}

#[test]
fn musica_fotos_colecoes_playlists_e_aleatorio() {
    let (client, calls) = client();
    let albums = client.music_albums(Some("bib-1"), 0, 50).unwrap();
    assert_eq!(albums.items[0].artist_label().as_deref(), Some("Ana"));
    assert_eq!(
        albums.items[0].playlist_item_id.as_deref(),
        Some("entrada-1")
    );
    client.music_artists(None, 0, 50).unwrap();
    client.album_tracks("album-1").unwrap();
    client.photos(None, 0, 50).unwrap();
    client.photo_albums(None, 0, 50).unwrap();
    client.collections(None, 0, 50).unwrap();
    client.playlists(None, 0, 50).unwrap();
    client.playlist_items("playlist-1", 0, 50).unwrap();
    let random = client.random_items(None, &[ItemKind::Audio], 20).unwrap();
    assert_eq!(random.len(), 1);
    client.instant_mix("faixa-1", 50).unwrap();
    let routes = seen(&calls).join("\n");
    for expected in [
        "IncludeItemTypes=MusicAlbum",
        "IncludeItemTypes=MusicArtist",
        "SortBy=ParentIndexNumber,IndexNumber,SortName",
        "IncludeItemTypes=Photo&",
        "IncludeItemTypes=PhotoAlbum",
        "IncludeItemTypes=BoxSet",
        "IncludeItemTypes=Playlist",
        "/Playlists/playlist-1/Items?UserId=usuario-1",
        "SortBy=Random",
        "/Items/faixa-1/InstantMix?UserId=usuario-1&Limit=50",
    ] {
        assert!(routes.contains(expected), "faltou {expected} em {routes}");
    }
    assert!(client
        .audio_stream_url("faixa-1", Some("fonte-1"))
        .contains("/Audio/faixa-1/stream?Static=true"));
}

#[test]
fn legenda_remota_busca_e_baixa() {
    let (client, calls) = client();
    let found = client.search_remote_subtitles("filme-1", "por").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].language.as_deref(), Some("por"));
    assert!(found[0].label().contains("hash"));
    client.download_remote_subtitle("filme-1", "leg/1").unwrap();
    let routes = seen(&calls).join("\n");
    assert!(
        routes.contains("GET http://servidor.local:8097/Items/filme-1/RemoteSearch/Subtitles/por")
    );
    assert!(routes
        .contains("POST http://servidor.local:8097/Items/filme-1/RemoteSearch/Subtitles/leg%2F1"));
}

#[test]
fn sessao_remota_lista_e_controla() {
    let (client, calls) = client();
    let sessions = client.remote_sessions().unwrap();
    assert_eq!(sessions.len(), 1);
    assert!(sessions[0].controllable());
    assert_eq!(sessions[0].label(), "TV da sala · RustFin");
    assert_eq!(
        sessions[0].now_playing_item.as_ref().unwrap().name,
        "Maré Alta"
    );
    assert!(sessions[0].play_state.as_ref().unwrap().is_paused);
    client
        .remote_play(
            "sessao-1",
            &["filme-1"],
            RemotePlayCommand::PlayNow,
            Some(0),
        )
        .unwrap();
    client
        .remote_playstate("sessao-1", PlaystateCommand::Seek, Some(600_000_000))
        .unwrap();
    client.remote_set_volume("sessao-1", 150).unwrap();
    client.remote_set_muted("sessao-1", true).unwrap();
    let routes = seen(&calls).join("\n");
    for expected in [
        "/Sessions?ControllableByUserId=usuario-1",
        "/Sessions/sessao-1/Playing?PlayCommand=PlayNow&ItemIds=filme-1&StartPositionTicks=0",
        "/Sessions/sessao-1/Playing/Seek?SeekPositionTicks=600000000",
        // Ordem de chave JSON não é contrato, confere os pedaços.
        r#""Name":"SetVolume""#,
        r#""Volume":"100""#,
        r#""Name":"Mute""#,
    ] {
        assert!(routes.contains(expected), "faltou {expected} em {routes}");
    }
}

#[test]
fn syncplay_grupo_basico() {
    let (client, calls) = client();
    let groups = client.syncplay_groups().unwrap();
    assert_eq!(groups[0].participants.len(), 2);
    assert!(!groups[0].is_playing());
    let created = client.syncplay_create_group("Cinema").unwrap();
    assert_eq!(created.group_id, "grupo-2");
    client.syncplay_join_group("grupo-1").unwrap();
    client.syncplay_set_queue(&["filme-1"], 0, 0).unwrap();
    client.syncplay_pause().unwrap();
    client.syncplay_unpause().unwrap();
    client.syncplay_seek(100).unwrap();
    client.syncplay_stop().unwrap();
    client.syncplay_leave_group().unwrap();
    let routes = seen(&calls).join("\n");
    for expected in [
        "GET http://servidor.local:8097/SyncPlay/List",
        r#"POST http://servidor.local:8097/SyncPlay/New {"GroupName":"Cinema"}"#,
        r#"POST http://servidor.local:8097/SyncPlay/Join {"GroupId":"grupo-1"}"#,
        r#""PlayingQueue":["filme-1"]"#,
        r#""PlayingItemPosition":0"#,
        "/SyncPlay/Pause",
        "/SyncPlay/Unpause",
        r#"/SyncPlay/Seek {"PositionTicks":100}"#,
        "/SyncPlay/Stop",
        "/SyncPlay/Leave",
    ] {
        assert!(routes.contains(expected), "faltou {expected} em {routes}");
    }
}
