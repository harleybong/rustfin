//! Entrada do serviço webOS: resolve porta e diretório de dados e
//! serve em 127.0.0.1. Uso: rustfin-webos [--port 18097]
//! [--data-dir CAMINHO]. Sem argumento, valem as variáveis
//! RUSTFIN_WEBOS_PORT e RUSTFIN_WEBOS_DATA_DIR, e a pasta atual.

use rustfin_webos::api::App;
use rustfin_webos::server::serve;
use rustfin_webos::store::{resolve_data_dir, resolve_port, Store};

fn main() {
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
