//! Servidor HTTP local só com a biblioteca padrão, preso em
//! 127.0.0.1: quem fala com ele é a interface dentro da própria
//! TV, nunca a rede. Uma thread por conexão, resposta com
//! Connection: close, limites de tamanho no cabeçalho e no corpo.

use crate::api::{App, Reply, Request};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Mata processo rustfin-webos antigo segurando a porta. Provado
/// na TV em 2027-01-01: pacote 1.2.9 instalado, health ainda
/// 1.2.8, processo velho órfão com binário apagado e o serviço
/// JS sem entregar stop nem status pelo Luna, então o lançador
/// esperava a versão nova para sempre e nada conectava. Quem
/// sobe novo se cura sozinho: acha o velho pelo /proc, manda
/// SIGTERM pelo /bin/kill da jaula e tenta a porta de novo.
fn kill_stale_binaries() {
    let own = std::process::id();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        if pid == own {
            continue;
        }
        let Ok(exe) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
            continue;
        };
        if !exe.to_string_lossy().contains("rustfin-webos") {
            continue;
        }
        eprintln!("rustfin-webos: encerrando processo antigo {pid} segurando a porta");
        let _ = std::process::Command::new("/bin/kill")
            .arg(pid.to_string())
            .status();
    }
}

fn bind_with_self_heal(port: u16) -> std::io::Result<TcpListener> {
    let mut last_error = None;
    for attempt in 0..25 {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => return Ok(listener),
            Err(error) => {
                last_error = Some(error);
                if attempt == 0 {
                    kill_stale_binaries();
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Err(last_error.unwrap())
}

pub fn serve(app: App, port: u16) -> std::io::Result<()> {
    let listener = bind_with_self_heal(port)?;
    let app = Arc::new(app);
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let app = Arc::clone(&app);
                std::thread::spawn(move || handle_connection(stream, &app));
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn handle_connection(stream: TcpStream, app: &App) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let mut writer = match stream.try_clone() {
        Ok(w) => w,
        Err(_) => return,
    };
    let mut reader = BufReader::new(stream);
    let reply = match read_request(&mut reader) {
        Ok(Some(request)) => app.handle(&request),
        Ok(None) => return,
        Err(reply) => reply,
    };
    let _ = write_reply(&mut writer, &reply);
}

fn read_request(reader: &mut impl BufRead) -> Result<Option<Request>, Reply> {
    let mut first_line = String::new();
    let read = reader
        .read_line(&mut first_line)
        .map_err(|_| Reply::error(400, "bad_request", "pedido ilegível"))?;
    if read == 0 {
        return Ok(None);
    }
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let target = parts.next().unwrap_or("/").to_string();
    if method.is_empty() {
        return Err(Reply::error(400, "bad_request", "método vazio"));
    }
    let mut content_length: usize = 0;
    let mut header_bytes = first_line.len();
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|_| Reply::error(400, "bad_request", "cabeçalho ilegível"))?;
        if read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        header_bytes += line.len();
        if header_bytes > MAX_HEADER_BYTES {
            return Err(Reply::error(
                431,
                "headers_too_large",
                "cabeçalho grande demais",
            ));
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_length > MAX_BODY_BYTES {
        return Err(Reply::error(413, "body_too_large", "corpo grande demais"));
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|_| Reply::error(400, "bad_request", "corpo incompleto"))?;
    }
    let (path, query) = parse_target(&target);
    Ok(Some(Request {
        method,
        path,
        query,
        body,
    }))
}

fn write_reply(writer: &mut impl Write, reply: &Reply) -> std::io::Result<()> {
    let reason = match reply.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        502 => "Bad Gateway",
        _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        reply.status,
        reason,
        reply.content_type,
        reply.body.len()
    );
    writer.write_all(head.as_bytes())?;
    writer.write_all(&reply.body)?;
    writer.flush()
}

/// Separa caminho e consulta, decodificando percentuais e o sinal
/// de mais da consulta.
pub fn parse_target(target: &str) -> (String, Vec<(String, String)>) {
    let (raw_path, raw_query) = match target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (target, ""),
    };
    let path = percent_decode(raw_path, false);
    let mut query = Vec::new();
    for pair in raw_query.split('&').filter(|p| !p.is_empty()) {
        let (name, value) = match pair.split_once('=') {
            Some((n, v)) => (n, v),
            None => (pair, ""),
        };
        query.push((percent_decode(name, true), percent_decode(value, true)));
    }
    (if path.is_empty() { "/".into() } else { path }, query)
}

fn percent_decode(text: &str, plus_as_space: bool) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn le_pedido_http_com_corpo_e_consulta() {
        let raw = b"POST /api/search?q=filme%20bom&limit=10 HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\n\r\n{}";
        let mut reader = Cursor::new(&raw[..]);
        let request = read_request(&mut reader).unwrap().unwrap();
        assert_eq!(request.method, "POST");
        assert_eq!(request.path, "/api/search");
        assert_eq!(request.query_get("q"), Some("filme bom"));
        assert_eq!(request.body, b"{}");
    }

    #[test]
    fn alvo_sem_consulta_e_raiz() {
        assert_eq!(parse_target("/").0, "/");
        let (path, query) = parse_target("/api/items/abc?season_id=s1");
        assert_eq!(path, "/api/items/abc");
        assert_eq!(query, vec![("season_id".into(), "s1".into())]);
    }
}
