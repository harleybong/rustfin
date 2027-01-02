//! Entrada do serviço webOS: resolve porta e diretório de dados e
//! serve em 127.0.0.1. Uso: rustfin-webos [--port 18097]
//! [--data-dir CAMINHO]. Sem argumento, valem as variáveis
//! RUSTFIN_WEBOS_PORT e RUSTFIN_WEBOS_DATA_DIR, e a pasta atual.

use rustfin_webos::api::App;
use rustfin_webos::server::serve;
use rustfin_webos::store::{resolve_data_dir, resolve_port, Store};

/// Fecha descritores herdados do servico JS pai, menos 0, 1 e 2.
/// Causa provada na TV em 2027-01-02, atualizando 1.2.11 para
/// 1.2.12: o binario orfao herdou o socket do barramento Luna do
/// pai, o hub seguiu achando o servico vivo com o JS morto,
/// chamadas start e stop voltavam vazias, o JS novo nao conseguia
/// registrar o nome e o health seguia na versao velha com o
/// pacote novo instalado. Sem herdar o socket, o nome libera
/// quando o JS sai e a proxima chamada ativa o servico novo,
/// que mata o orfao e sobe o binario da versao instalada.
#[cfg(unix)]
fn close_inherited_fds() {
    extern "C" {
        fn close(fd: i32) -> i32;
    }
    let fds: Vec<i32> = match std::fs::read_dir("/proc/self/fd") {
        Ok(entries) => entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok())
            .filter(|fd| *fd > 2)
            .collect(),
        Err(_) => Vec::new(),
    };
    for fd in fds {
        unsafe { close(fd) };
    }
}

#[cfg(not(unix))]
fn close_inherited_fds() {}

fn main() {
    close_inherited_fds();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("uso: rustfin-webos [--port PORTA] [--data-dir CAMINHO]");
        return;
    }
    let port = resolve_port(&args);
    let data_dir = resolve_data_dir(&args);
    let app = App::new(Store::new(data_dir));
    eprintln!("rustfin-webos servindo em 127.0.0.1:{port}");
    if let Err(error) = serve(app, port) {
        eprintln!("rustfin-webos: não deu para servir na porta {port}: {error}");
        std::process::exit(1);
    }
}
