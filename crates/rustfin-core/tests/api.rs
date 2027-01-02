//! Testes do cliente com respostas fictícias gravadas, sem servidor real
//! e sem senha de ninguém.

use rustfin_core::{Client, Error, Response, Transport};
use std::sync::{Arc, Mutex};

type RecordedCalls = Arc<Mutex<Vec<(String, String, String, String)>>>;

struct FakeTransport {
    calls: RecordedCalls,
}

impl FakeTransport {
    fn new() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Transport for FakeTransport {
    fn request(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> rustfin_core::Result<Response> {
        let auth = headers
            .iter()
            .find(|(name, _)| *name == "Authorization")
            .map(|(_, value)| value.to_string())
            .unwrap_or_default();
        self.calls.lock().unwrap().push((
            method.to_string(),
            url.to_string(),
            auth,
            body.unwrap_or_default().to_string(),
        ));

        let body = if url.contains("/System/Info/Public") {
            include_str!("fixtures/public_info.json")
        } else if url.contains("/Users/AuthenticateByName") {
            include_str!("fixtures/auth.json")
        } else if url.contains("/Views") {
            include_str!("fixtures/views.json")
        } else if url.contains("/Items/Resume") {
            include_str!("fixtures/resume.json")
        } else if url.contains("/PlaybackInfo") {
            include_str!("fixtures/playback_info.json")
        } else if url.contains("/Episodes") {
            include_str!("fixtures/episodes.json")
        } else if url.contains("/FavoriteItems/") || url.contains("/Sessions/Playing") {
            ""
        } else {
            return Ok(Response {
                status: 404,
                body: "não encontrado".into(),
            });
        };
        Ok(Response {
            status: 200,
            body: body.to_string(),
        })
    }
}

fn client() -> Client<FakeTransport> {
    Client::new(
        FakeTransport::new(),
        "http://servidor.local:8097/",
        "Celular",
        "aparelho-1",
    )
}

#[test]
fn info_publica_sem_login() {
    let info = client().public_info().unwrap();
    assert_eq!(info.server_name, "Casa");
    assert_eq!(info.version, "10.11.10");
}

#[test]
fn login_guarda_sessao_e_manda_token_depois() {
    let mut client = client();
    let auth = client.authenticate("teste", "senha-ficticia").unwrap();
    assert_eq!(auth.user.id, "usuario-1");
    assert_eq!(client.user_id(), Some("usuario-1"));

    let views = client.views().unwrap();
    assert_eq!(views.len(), 2);
    assert!(views[0].is_library());
    assert_eq!(views[0].child_count, Some(248));
}

#[test]
fn continuar_assistindo_com_progresso_e_tempo_restante() {
    let mut client = client();
    client.authenticate("teste", "senha-ficticia").unwrap();
    let resume = client.resume(12).unwrap();
    assert_eq!(resume[0].name, "Maré Alta");
    let progress = resume[0].progress().unwrap();
    assert!((progress - 0.577).abs() < 0.01);
    assert_eq!(resume[0].minutes_left(), Some(38));
}

#[test]
fn sem_login_biblioteca_recusa() {
    match client().views() {
        Err(Error::NotAuthenticated) => {}
        other => panic!("esperava NotAuthenticated, veio {other:?}"),
    }
}

#[test]
fn url_da_capa_no_tamanho_do_cartao() {
    let client = client();
    let url = client.image_url("filme-1", "Primary", 400, Some("abc123"));
    assert_eq!(
        url,
        "http://servidor.local:8097/Items/filme-1/Images/Primary?fillWidth=400&quality=90&tag=abc123"
    );
}

#[test]
fn busca_codifica_o_termo() {
    assert_eq!(
        rustfin_core::client::percent_encode("maré alta"),
        "mar%C3%A9%20alta"
    );
}

#[test]
fn playback_info_decide_direto_ou_transcode() {
    let mut client = client();
    client.authenticate("teste", "senha-ficticia").unwrap();
    let info = client
        .playback_info("filme-1", None, None, None, 0)
        .unwrap();
    assert_eq!(info.play_session_id, "sessao-1");
    let direta = &info.media_sources[0];
    assert!(direta.supports_direct_play);
    assert_eq!(direta.video_summary(), "1080p · HEVC");
    assert_eq!(
        direta.streams_of("Audio")[0].label(),
        "Português · EAC3 · 5.1"
    );
    let url = client.stream_url("filme-1", direta).unwrap();
    assert!(url.contains("/Videos/filme-1/stream.mkv?Static=true"));
    assert!(url.contains("MediaSourceId=fonte-1"));
    let transcode = &info.media_sources[1];
    let url = client.stream_url("filme-1", transcode).unwrap();
    assert_eq!(
        url,
        "http://servidor.local:8097/videos/filme-1/master.m3u8?PlaySessionId=sessao-1"
    );
    // DirectStream com queima Encode: o endereço do servidor é o
    // que carrega a legenda queimada. O estático tocaria o
    // original sem legenda, defeito DVDSUB da TV em 2027-01-01.
    let mut direct_stream = transcode.clone();
    direct_stream.supports_direct_stream = true;
    let url = client.stream_url("filme-1", &direct_stream).unwrap();
    assert_eq!(
        url,
        "http://servidor.local:8097/videos/filme-1/master.m3u8?PlaySessionId=sessao-1"
    );
    let download = client.download_url("filme-1", &direct_stream).unwrap();
    assert!(download.contains("/Videos/filme-1/stream.avi?Static=true"));
    assert!(client.download_url("filme-1", transcode).is_none());
    let burn = client.burn_in_stream_url(direta).unwrap();
    assert!(burn.contains("master.m3u8"));
    let legenda = client.subtitle_url("filme-1", direta, 2);
    assert!(legenda.contains("/Subtitles/2/0/Stream.vtt"));
}

#[test]
fn episodios_da_temporada() {
    let mut client = client();
    client.authenticate("teste", "senha-ficticia").unwrap();
    let episodios = client.episodes("serie-1", Some("temp-2")).unwrap();
    assert_eq!(episodios[0].name, "Rio seco");
    assert_eq!(episodios[0].index_number, Some(5));
}

#[test]
fn playback_info_manda_fonte_e_legenda_desligada_explicita() {
    let transport = FakeTransport::new();
    let calls = transport.calls.clone();
    let mut client = Client::new(transport, "http://servidor.local:8097", "TV", "tv-1");
    client.set_session("usuario-1", "token-ficticio");
    client
        .playback_info_source("filme-1", Some("fonte-9"), None, Some(1), Some(-1), 0)
        .unwrap();
    // O corpo gravado prova MediaSourceId e SubtitleStreamIndex -1:
    // omitir qualquer um faz o servidor escolher fonte e faixa
    // padrão sozinho, que era a queima do Lawrence com legenda
    // desligada na interface.
    let body: serde_json::Value = serde_json::from_str(&calls.lock().unwrap()[0].3).unwrap();
    assert_eq!(body["MediaSourceId"], "fonte-9");
    assert_eq!(body["SubtitleStreamIndex"], -1);
    assert_eq!(body["AudioStreamIndex"], 1);
}

#[test]
fn legenda_respeita_delivery_url_do_servidor() {
    let mut client = client();
    client.set_session("usuario-1", "token-ficticio");
    let source = rustfin_core::MediaSource {
        id: "fonte-1".into(),
        ..Default::default()
    };
    let stream = |delivery: Option<&str>| rustfin_core::MediaStream {
        index: 3,
        delivery_method: Some("External".into()),
        delivery_url: delivery.map(|d| d.to_string()),
        ..Default::default()
    };
    // Relativo junta na base e ganha token.
    assert_eq!(
        client.subtitle_url_for_stream(
            "filme-1",
            &source,
            &stream(Some("/Videos/filme-1/fonte-1/Subtitles/3/0/Stream.vtt"))
        ),
        "http://servidor.local:8097/Videos/filme-1/fonte-1/Subtitles/3/0/Stream.vtt?ApiKey=token-ficticio"
    );
    // Absoluto com token próprio vai como veio, sem duplicar.
    assert_eq!(
        client.subtitle_url_for_stream(
            "filme-1",
            &source,
            &stream(Some("http://outro.local/legenda.vtt?ApiKey=do-servidor"))
        ),
        "http://outro.local/legenda.vtt?ApiKey=do-servidor"
    );
    // Sem DeliveryUrl cai na rota montada de sempre.
    assert!(client
        .subtitle_url_for_stream("filme-1", &source, &stream(None))
        .contains("/Videos/filme-1/fonte-1/Subtitles/3/0/Stream.vtt?ApiKey=token-ficticio"));
}
