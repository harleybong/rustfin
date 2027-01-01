//! Tailscale embutido opcional no Android, pela biblioteca Go do
//! `rustfin-tailnet` carregada em tempo de execução.
//!
//! A biblioteca `librustfin_tailnet.so` é peça separada, compilada do
//! Go com o script da crate. Sem ela no pacote, ligar a opção mostra o
//! motivo nos Ajustes e a rota fica direta, sem quebrar nada. Com ela,
//! o nó sobe dentro do processo, o login interativo entrega URL e
//! código para a tela e o SOCKS5 local fica de reserva: rede local
//! e endereço público tentam direto primeiro sempre, só endereço
//! que só existe na tailnet tenta o SOCKS5 primeiro. Qualquer outro
//! estado devolve a rota direta, que é o retorno seguro desenhado
//! na crate.

use crate::extras_ui::tr3;
use crate::{bridge, data_dir, AppWindow, Lang, Shared};
use rustfin_tailnet::{route_for, Config, Platform, Route, State as TailnetState, Status};
use slint::ComponentHandle;
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

static ENABLED: AtomicBool = AtomicBool::new(false);
/// Rota que a última leitura do servidor provou: verdade é SOCKS5,
/// falso é direto. Player e downloads seguem essa rota provada em
/// vez de irem sempre pelo SOCKS5 com o nó rodando, que era o que
/// prendia até o filme da rede de casa no proxy.
static ROUTE_KNOWN: AtomicBool = AtomicBool::new(false);
static ROUTE_VIA_PROXY: AtomicBool = AtomicBool::new(false);

/// Registra a rota que respondeu e alinha player e downloads.
pub fn note_route(via_proxy: bool) {
    let changed =
        !ROUTE_KNOWN.load(Ordering::SeqCst) || ROUTE_VIA_PROXY.load(Ordering::SeqCst) != via_proxy;
    ROUTE_VIA_PROXY.store(via_proxy, Ordering::SeqCst);
    ROUTE_KNOWN.store(true, Ordering::SeqCst);
    if changed {
        sync_bridge_proxy();
    }
}

pub fn proven_route() -> Option<bool> {
    ROUTE_KNOWN
        .load(Ordering::SeqCst)
        .then(|| ROUTE_VIA_PROXY.load(Ordering::SeqCst))
}

/// Esquece a rota provada, ao desligar a opção ou trocar de servidor.
pub fn forget_route() {
    ROUTE_KNOWN.store(false, Ordering::SeqCst);
    ROUTE_VIA_PROXY.store(false, Ordering::SeqCst);
}
static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static LIB_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Estado da opção para a tela de ajustes.
#[derive(Clone)]
pub struct TailnetUi {
    pub enabled: bool,
    pub status: Option<Status>,
    pub error: Option<String>,
    pub last_poll: std::time::Instant,
    pub started: bool,
}

impl Default for TailnetUi {
    fn default() -> Self {
        Self {
            enabled: false,
            status: None,
            error: None,
            last_poll: std::time::Instant::now() - std::time::Duration::from_secs(60),
            started: false,
        }
    }
}

fn prefs_path() -> std::path::PathBuf {
    data_dir().join("tailnet-prefs.json")
}

pub fn load_enabled() -> bool {
    let enabled = std::fs::read_to_string(prefs_path())
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value["enabled"].as_bool())
        .unwrap_or(false);
    ENABLED.store(enabled, Ordering::SeqCst);
    enabled
}

fn save_enabled(enabled: bool) {
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(
        prefs_path(),
        serde_json::json!({ "enabled": enabled }).to_string(),
    );
}

/// Marca de subida do nó em andamento, com a hora em segundos.
/// Se o processo morrer com a marca recente, a próxima abertura
/// desliga a opção sozinha em vez de repetir o mesmo fechamento
/// em loop. Marca velha é só fechamento normal do app e some.
fn starting_marker_path() -> std::path::PathBuf {
    data_dir().join("tailnet-starting.txt")
}

fn mark_starting() {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(starting_marker_path(), secs.to_string());
}

fn clear_starting() {
    let _ = std::fs::remove_file(starting_marker_path());
}

fn died_starting() -> bool {
    let Ok(text) = std::fs::read_to_string(starting_marker_path()) else {
        return false;
    };
    clear_starting();
    let Ok(secs) = text.trim().parse::<u64>() else {
        return true;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    now.saturating_sub(secs) < 180
}

/// URL do proxy SOCKS5 quando a rota é a tailnet, senão caminho direto.
/// É esta decisão que o transporte HTTP, o player e os downloads leem.
pub fn proxy_url() -> Option<String> {
    let enabled = ENABLED.load(Ordering::SeqCst);
    let status = STATUS.lock().ok().and_then(|guard| guard.clone());
    match route_for(enabled, status.as_ref()) {
        Route::Tailnet { proxy_url } => Some(proxy_url),
        Route::Direct => None,
    }
}

/// Endereço, usuário e senha do SOCKS5 para a cola Java do player.
/// A senha só existe em memória, vinda do status do nó.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

pub fn node_state() -> Option<TailnetState> {
    STATUS.lock().ok().and_then(|g| g.as_ref().map(|s| s.state))
}

/// Candidatos de reserva aprendidos do nó rodando: para cada
/// endereço de rede local, o par que anuncia a sub-rede dele entra
/// pelo IP tailnet e pelo nome MagicDNS, na mesma porta. Sem dado
/// pessoal no código, tudo vem do status em tempo de execução.
/// Se a rota de sub-rede não estiver aprovada ou anunciada, o
/// servidor que mora no próprio roteador de sub-rede ainda
/// responde pelo endereço tailnet dele.
pub fn fallback_candidates(candidates: &[String]) -> Vec<String> {
    let status = STATUS.lock().ok().and_then(|g| g.clone());
    let Some(status) = status.filter(|s| s.is_running()) else {
        return Vec::new();
    };
    fallback_candidates_from(&status, candidates)
}

pub fn fallback_candidates_from(status: &Status, candidates: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for url in candidates {
        let Some((host, port)) = rustfin_core::split_server_input(url, 8097) else {
            continue;
        };
        let Ok(ip) = host
            .trim_matches(|c| c == '[' || c == ']')
            .parse::<std::net::IpAddr>()
        else {
            continue;
        };
        if !rustfin_core::is_lan_url(url) {
            continue;
        }
        let scheme = if url.to_ascii_lowercase().starts_with("https://") {
            "https"
        } else {
            "http"
        };
        for peer in &status.peers {
            let mut routes = peer.primary_routes.iter().chain(peer.allowed_ips.iter());
            let covers = routes.any(|r| prefix_contains(r, &ip));
            if !covers {
                continue;
            }
            for tail_ip in &peer.tailscale_ips {
                let host = if tail_ip.contains(':') {
                    format!("[{}]", tail_ip.trim_matches(|c| c == '[' || c == ']'))
                } else {
                    tail_ip.clone()
                };
                let candidate = format!("{scheme}://{host}:{port}");
                if !candidates.contains(&candidate) && !out.contains(&candidate) {
                    out.push(candidate);
                }
            }
            if let Some(dns) = peer.dns_name.as_deref().filter(|d| !d.is_empty()) {
                let candidate = format!("{scheme}://{dns}:{port}");
                if !candidates.contains(&candidate) && !out.contains(&candidate) {
                    out.push(candidate);
                }
            }
        }
    }
    out
}

fn prefix_contains(prefix: &str, ip: &std::net::IpAddr) -> bool {
    let Some((addr, bits)) = prefix.split_once('/') else {
        return false;
    };
    let (Ok(net), Ok(bits)) = (addr.parse::<std::net::IpAddr>(), bits.parse::<u32>()) else {
        return false;
    };
    match (net, ip) {
        (std::net::IpAddr::V4(net), std::net::IpAddr::V4(ip)) if bits <= 32 => {
            let mask = if bits == 0 {
                0
            } else {
                u32::MAX << (32 - bits)
            };
            u32::from(net) & mask == u32::from(*ip) & mask
        }
        (std::net::IpAddr::V6(net), std::net::IpAddr::V6(ip)) if bits <= 128 => {
            let mask = if bits == 0 {
                0
            } else {
                u128::MAX << (128 - bits)
            };
            u128::from(net) & mask == u128::from(*ip) & mask
        }
        _ => false,
    }
}

/// Resumo do nó para a mensagem de erro da home, sem credencial.
pub fn node_diagnostic() -> String {
    let status = STATUS.lock().ok().and_then(|g| g.clone());
    match status {
        Some(s) => {
            let routes: usize = s.peers.iter().map(|p| p.primary_routes.len()).sum();
            format!(
                "nó {:?}, aceitar rotas {}, pares {}, rotas de sub-rede {}",
                s.state,
                if s.route_all { "sim" } else { "não" },
                s.peers.len(),
                routes
            )
        }
        None => "nó sem status".to_string(),
    }
}

pub fn node_error() -> Option<String> {
    STATUS
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|s| s.error.clone()))
        .filter(|error| !error.is_empty())
}

/// Resultado da espera pelo nó durante a conexão automática. Login
/// pendente e erro encerram a espera na hora: esperar o teto inteiro
/// só atrasava a tela e escondia a ação que a pessoa precisava fazer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    Running,
    NeedsLogin,
    Error,
    Disabled,
    Cancelled,
    Timeout,
}

/// Espera o nó ficar rodando, com teto e cancelamento. Usado pela
/// conexão automática fora de casa: o endereço de casa só responde
/// pela tailnet, e provar antes de o nó subir condenava a abertura.
/// Cancelar pelo voltar encerra a espera na hora, sem a thread
/// acordar depois e reabrir a conexão que a pessoa cancelou.
pub fn wait_running(timeout: std::time::Duration, cancelled: impl Fn() -> bool) -> WaitOutcome {
    let start = std::time::Instant::now();
    loop {
        if proxy_url().is_some() {
            return WaitOutcome::Running;
        }
        if cancelled() {
            return WaitOutcome::Cancelled;
        }
        if !enabled() {
            return WaitOutcome::Disabled;
        }
        match node_state() {
            Some(TailnetState::NeedsLogin) => return WaitOutcome::NeedsLogin,
            Some(TailnetState::Error) => return WaitOutcome::Error,
            _ => {}
        }
        if start.elapsed() >= timeout {
            return WaitOutcome::Timeout;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

pub fn proxy_parts() -> Option<(String, String, String)> {
    let status = STATUS.lock().ok().and_then(|guard| guard.clone())?;
    if !ENABLED.load(Ordering::SeqCst) || !status.is_running() {
        return None;
    }
    Some((
        status.socks5_addr?,
        status.socks5_user.unwrap_or_else(|| "tsnet".into()),
        status.socks5_password?,
    ))
}

fn set_status(status: Option<Status>) {
    if let Ok(mut guard) = STATUS.lock() {
        *guard = status;
    }
    sync_bridge_proxy();
}

/// Entrega a rota provada para a cola Java: player e downloads
/// novos usam o SOCKS5 só quando a leitura do servidor provou que
/// é ele que alcança o servidor. Rota direta provada, ou nó parado,
/// vai direto com endereço vazio. Sem prova ainda, o SOCKS5 fica
/// entregue e o erro do player cai para direto uma vez.
pub(crate) fn sync_bridge_proxy() {
    if ROUTE_KNOWN.load(Ordering::SeqCst) && !ROUTE_VIA_PROXY.load(Ordering::SeqCst) {
        bridge::set_proxy("", "", "");
        return;
    }
    match proxy_parts() {
        Some((addr, user, pass)) => bridge::set_proxy(&addr, &user, &pass),
        None => bridge::set_proxy("", "", ""),
    }
}

// ------------------------------------------------------- biblioteca Go
// Carregamento dinâmico de propósito: sem a peça no pacote o app abre
// igual, só a opção fica indisponível e declarada na tela.

type StartFn =
    unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, *const c_char) -> *mut c_char;
type StopFn = unsafe extern "C" fn() -> *mut c_char;
type StatusFn = unsafe extern "C" fn() -> *mut c_char;
type FreeFn = unsafe extern "C" fn(*mut c_char);

struct Lib {
    start: StartFn,
    stop: StopFn,
    status: StatusFn,
    free: FreeFn,
}

static LIB: Mutex<Option<Lib>> = Mutex::new(None);

extern "C" {
    fn dlopen(filename: *const c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

fn load_lib() -> Result<(), String> {
    if LIB.lock().map(|guard| guard.is_some()).unwrap_or(false) {
        return Ok(());
    }
    let mut candidates = vec!["librustfin_tailnet.so".to_string()];
    if let Ok(path) = std::env::var("RUSTFIN_TAILNET_LIB") {
        candidates.insert(0, path);
    }
    candidates.push(
        data_dir()
            .join("librustfin_tailnet.so")
            .to_string_lossy()
            .into_owned(),
    );
    candidates.push(
        data_dir()
            .join("../lib/librustfin_tailnet.so")
            .to_string_lossy()
            .into_owned(),
    );
    const RTLD_NOW: i32 = 2;
    for candidate in &candidates {
        let Ok(name) = CString::new(candidate.as_str()) else {
            continue;
        };
        let handle = unsafe { dlopen(name.as_ptr(), RTLD_NOW) };
        if handle.is_null() {
            continue;
        }
        let symbol = |text: &str| -> *mut c_void {
            let name = CString::new(text).unwrap();
            unsafe { dlsym(handle, name.as_ptr()) }
        };
        let (start, stop, status, free) = (
            symbol("RustFinTailnetStart"),
            symbol("RustFinTailnetStop"),
            symbol("RustFinTailnetStatusJSON"),
            symbol("RustFinTailnetFree"),
        );
        if start.is_null() || stop.is_null() || status.is_null() || free.is_null() {
            continue;
        }
        let lib = Lib {
            start: unsafe { std::mem::transmute::<*mut c_void, StartFn>(start) },
            stop: unsafe { std::mem::transmute::<*mut c_void, StopFn>(stop) },
            status: unsafe { std::mem::transmute::<*mut c_void, StatusFn>(status) },
            free: unsafe { std::mem::transmute::<*mut c_void, FreeFn>(free) },
        };
        if let Ok(mut guard) = LIB.lock() {
            *guard = Some(lib);
        }
        if let Ok(mut guard) = LIB_ERROR.lock() {
            *guard = None;
        }
        return Ok(());
    }
    let message = "librustfin_tailnet.so ausente no pacote".to_string();
    if let Ok(mut guard) = LIB_ERROR.lock() {
        *guard = Some(message.clone());
    }
    Err(message)
}

fn take_c_string(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    if let Ok(guard) = LIB.lock() {
        if let Some(lib) = guard.as_ref() {
            unsafe { (lib.free)(ptr) };
        }
    }
    Some(text)
}

fn ffi_start() -> Result<(), String> {
    mark_starting();
    let result = ffi_start_inner();
    if result.is_err() {
        clear_starting();
    }
    result
}

fn ffi_start_inner() -> Result<(), String> {
    load_lib()?;
    let config = Config::new(Platform::Android, data_dir()).with_enabled(true);
    config.validate().map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(&config.state_dir);
    let hostname = CString::new(config.hostname.as_str()).map_err(|e| e.to_string())?;
    let state_dir =
        CString::new(config.state_dir.to_string_lossy().as_ref()).map_err(|e| e.to_string())?;
    // Chave opcional só por ambiente, nunca gravada pelo app.
    let auth_key = std::env::var("RUSTFIN_TAILNET_AUTH_KEY").unwrap_or_default();
    let control_url = std::env::var("RUSTFIN_TAILNET_CONTROL_URL").unwrap_or_default();
    let auth_key = CString::new(auth_key).map_err(|e| e.to_string())?;
    let control_url = CString::new(control_url).map_err(|e| e.to_string())?;
    let result = {
        let guard = LIB.lock().map_err(|_| "biblioteca travada".to_string())?;
        let lib = guard.as_ref().ok_or("biblioteca não carregada")?;
        unsafe {
            (lib.start)(
                hostname.as_ptr(),
                state_dir.as_ptr(),
                auth_key.as_ptr(),
                control_url.as_ptr(),
            )
        }
    };
    match take_c_string(result) {
        None => Ok(()),
        Some(error) if error.is_empty() => Ok(()),
        Some(error) => Err(error),
    }
}

fn ffi_stop() {
    let result = {
        let Ok(guard) = LIB.lock() else { return };
        let Some(lib) = guard.as_ref() else { return };
        unsafe { (lib.stop)() }
    };
    let _ = take_c_string(result);
}

fn ffi_status() -> Option<Status> {
    let result = {
        let guard = LIB.lock().ok()?;
        let lib = guard.as_ref()?;
        unsafe { (lib.status)() }
    };
    let text = take_c_string(result)?;
    Status::parse_json(&text).ok()
}

// ----------------------------------------------------------------- tela

fn status_text(lang: Lang, ui: &TailnetUi) -> String {
    if !ui.enabled {
        return tr3(
            lang,
            "Desligado. O tráfego do servidor segue direto.",
            "Off. Server traffic goes direct.",
            "Apagado. El tráfico del servidor va directo.",
        )
        .into();
    }
    if let Some(error) = &ui.error {
        return format!(
            "{} ({error})",
            tr3(
                lang,
                "Indisponível neste pacote, rota direta mantida",
                "Unavailable in this package, direct route kept",
                "No disponible en este paquete, ruta directa mantenida",
            )
        );
    }
    let Some(status) = &ui.status else {
        return tr3(
            lang,
            "Subindo o nó",
            "Starting the node",
            "Iniciando el nodo",
        )
        .into();
    };
    let base = match status.state {
        TailnetState::Running => tr3(
            lang,
            "Rodando, rede local direta e tailnet de reserva",
            "Running, local network direct and tailnet as backup",
            "En marcha, red local directa y tailnet de reserva",
        ),
        TailnetState::NeedsLogin => tr3(
            lang,
            "Aguardando login",
            "Waiting for login",
            "Esperando inicio de sesión",
        ),
        TailnetState::Starting => tr3(
            lang,
            "Subindo o nó",
            "Starting the node",
            "Iniciando el nodo",
        ),
        TailnetState::Error => tr3(
            lang,
            "Erro no nó, rota direta mantida",
            "Node error, direct route kept",
            "Error en el nodo, ruta directa mantenida",
        ),
        TailnetState::Stopped => tr3(lang, "Parado", "Stopped", "Detenido"),
        TailnetState::Disabled => tr3(lang, "Desligado", "Off", "Apagado"),
        TailnetState::Unknown => tr3(
            lang,
            "Estado desconhecido",
            "Unknown state",
            "Estado desconocido",
        ),
    };
    let mut parts = vec![base.to_string()];
    if !status.hostname.is_empty() {
        parts.push(status.hostname.clone());
    }
    if let Some(dns) = &status.self_dns_name {
        if !dns.is_empty() {
            parts.push(dns.clone());
        }
    }
    if !status.tailscale_ips.is_empty() {
        parts.push(status.tailscale_ips.join(", "));
    }
    if let Some(error) = &status.error {
        if !error.is_empty() {
            parts.push(error.clone());
        }
    }
    if !status.is_running() {
        for health in &status.health {
            if !health.is_empty() && !parts.iter().any(|part| part == health) {
                parts.push(health.clone());
            }
        }
        if status.needs_login() && status.auth_url.is_none() {
            parts.push(
                tr3(
                    lang,
                    "pedindo a URL de login, tentando de novo se demorar",
                    "requesting the login URL, retrying if it takes long",
                    "pidiendo la URL de inicio, reintentando si tarda",
                )
                .into(),
            );
        }
    }
    parts.join(" · ")
}

pub fn apply_tailnet(app: &AppWindow, state: &Shared) {
    let (lang, ui) = state
        .lock()
        .map(|s| (s.lang, s.tailnet.clone()))
        .unwrap_or_else(|_| (Lang::Pt, TailnetUi::default()));
    app.set_t_tailnet(
        tr3(
            lang,
            "Tailscale embutido",
            "Embedded Tailscale",
            "Tailscale integrado",
        )
        .into(),
    );
    app.set_t_tailnet_hint(
        tr3(
            lang,
            "Nó próprio do RustFin na sua tailnet, sem VPN do sistema. Só o tráfego do servidor passa por ele.",
            "RustFin's own node on your tailnet, no system VPN. Only server traffic goes through it.",
            "Nodo propio de RustFin en tu tailnet, sin VPN del sistema. Solo pasa el tráfico del servidor.",
        )
        .into(),
    );
    app.set_t_tailnet_open_login(
        tr3(lang, "Abrir login", "Open login", "Abrir inicio de sesión").into(),
    );
    app.set_t_tailnet_copy_code(tr3(lang, "Copiar código", "Copy code", "Copiar código").into());
    app.set_tailnet_enabled(ui.enabled);
    app.set_tailnet_status(status_text(lang, &ui).into());
    let (url, code) = match &ui.status {
        Some(status) if ui.enabled && status.needs_login() => (
            status.auth_url.clone().unwrap_or_default(),
            status.login_code.clone().unwrap_or_default(),
        ),
        _ => (String::new(), String::new()),
    };
    app.set_tailnet_login_url(url.into());
    app.set_tailnet_login_code(code.into());
}

/// Liga ou desliga a opção. Desligar para o nó e volta a rota direta
/// na hora. Ligar sobe o nó em segundo plano e o status entra pelo
/// polling do relógio principal.
pub fn set_tailnet_enabled(weak: slint::Weak<AppWindow>, state: Shared, enabled: bool) {
    ENABLED.store(enabled, Ordering::SeqCst);
    save_enabled(enabled);
    if let Ok(mut s) = state.lock() {
        s.tailnet.enabled = enabled;
        s.tailnet.error = None;
        if !enabled {
            s.tailnet.status = Some(Status::disabled(Platform::Android.hostname()));
            s.tailnet.started = false;
        } else {
            s.tailnet.status = Some(Status::starting(Platform::Android.hostname()));
        }
        s.tailnet.last_poll = std::time::Instant::now() - std::time::Duration::from_secs(60);
    }
    // Fila única de liga e desliga: cada toque gera uma geração e
    // só a última vale. Threads soltas correndo Start e Stop fora
    // de ordem derrubavam o app ao alternar a opção.
    static TOGGLE_GEN: AtomicU64 = AtomicU64::new(0);
    static TOGGLE_LOCK: Mutex<()> = Mutex::new(());
    let generation = TOGGLE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if !enabled {
        forget_route();
        set_status(None);
        clear_starting();
        std::thread::spawn(move || {
            let Ok(_guard) = TOGGLE_LOCK.lock() else {
                return;
            };
            if TOGGLE_GEN.load(Ordering::SeqCst) == generation {
                ffi_stop();
            }
        });
    } else {
        let state2 = state.clone();
        let weak2 = weak.clone();
        std::thread::spawn(move || {
            let Ok(_guard) = TOGGLE_LOCK.lock() else {
                return;
            };
            if TOGGLE_GEN.load(Ordering::SeqCst) != generation {
                return;
            }
            let result = ffi_start();
            if let Ok(mut s) = state2.lock() {
                match result {
                    Ok(()) => {
                        s.tailnet.started = true;
                        s.tailnet.error = None;
                    }
                    Err(error) => {
                        s.tailnet.started = false;
                        s.tailnet.error = Some(error);
                    }
                }
            }
            poll_tailnet(&weak2, &state2, true);
        });
    }
    if let Some(app) = weak.upgrade() {
        apply_tailnet(&app, &state);
    }
}

/// Polling curto do status enquanto a opção está ligada. Atualiza a
/// rota global e a tela de ajustes sem prender a interface.
pub fn poll_tailnet(weak: &slint::Weak<AppWindow>, state: &Shared, force: bool) {
    let due = state
        .lock()
        .map(|s| {
            s.tailnet.enabled
                && (force || s.tailnet.last_poll.elapsed() >= std::time::Duration::from_secs(2))
        })
        .unwrap_or(false);
    if !due {
        return;
    }
    if let Ok(mut s) = state.lock() {
        s.tailnet.last_poll = std::time::Instant::now();
    }
    let weak = weak.clone();
    let state = state.clone();
    std::thread::spawn(move || {
        let status = ffi_status();
        if status
            .as_ref()
            .map(|s| s.state != TailnetState::Starting)
            .unwrap_or(false)
        {
            clear_starting();
        }
        let became_running = status.as_ref().map(|s| s.is_running()).unwrap_or(false)
            && node_state() != Some(TailnetState::Running);
        if let Some(status) = status.clone() {
            set_status(Some(status.clone()));
            if let Ok(mut s) = state.lock() {
                if s.tailnet.enabled {
                    s.tailnet.status = Some(status);
                    s.tailnet.error = None;
                }
            }
        }
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                apply_tailnet(&app, &state);
                // Nó acabou de subir: se a abertura já tinha falhado
                // no endereço de casa fora do Wi-Fi, tenta de novo
                // agora pela tailnet, sem o usuário reabrir o app.
                // Só quando a conexão ainda é querida: voltar ou
                // cancelar durante o Conectando desliga esse desejo
                // e o nó subindo depois não pode arrastar a pessoa
                // de volta para a tela de conexão, que era parte do
                // loop. Uma tentativa só por subida do nó.
                if became_running {
                    let retry = state
                        .lock()
                        .map(|mut s| {
                            let wanted = s.session.is_some()
                                && s.home_retry_wanted
                                && !app.get_home_loading()
                                && (!app.get_connected() || !app.get_home_error().is_empty());
                            if wanted {
                                s.home_retry_wanted = false;
                            }
                            wanted
                        })
                        .unwrap_or(false);
                    if retry {
                        crate::refresh_home(app.as_weak(), state.clone(), true);
                    }
                }
            }
        });
    });
}

pub fn open_login(state: &Shared) {
    let url = state.lock().ok().and_then(|s| {
        s.tailnet
            .status
            .as_ref()
            .and_then(|status| status.auth_url.clone())
    });
    if let Some(url) = url {
        bridge::open_url(&url);
    }
}

pub fn copy_login_code(state: &Shared) {
    let code = state.lock().ok().and_then(|s| {
        s.tailnet
            .status
            .as_ref()
            .and_then(|status| status.login_code.clone())
    });
    if let Some(code) = code {
        bridge::copy_text(&code);
    }
}

/// Arranque do app com a opção já ligada de uma sessão anterior.
pub fn restore_tailnet(weak: slint::Weak<AppWindow>, state: Shared) {
    let enabled = load_enabled();
    if enabled && died_starting() {
        // Processo anterior morreu subindo o nó. Desliga a opção e
        // abre direto, sem repetir o loop. Religar nos Ajustes
        // continua possível e mostra o erro se acontecer de novo.
        ENABLED.store(false, Ordering::SeqCst);
        save_enabled(false);
        if let Ok(mut s) = state.lock() {
            s.tailnet.enabled = false;
            s.tailnet.status = Some(Status::error(
                Platform::Android.hostname(),
                "nó desligado após fechamento na subida anterior",
            ));
        }
        return;
    }
    if let Ok(mut s) = state.lock() {
        s.tailnet.enabled = enabled;
        if enabled {
            s.tailnet.status = Some(Status::starting(Platform::Android.hostname()));
        }
    }
    if enabled {
        // Nó sobe já, em paralelo com a prova da rede local. A trava
        // anti-loop acima continua protegendo a abertura, e fora de
        // casa não há mais atraso serial antes da rota existir.
        std::thread::spawn(move || {
            let weak2 = weak.clone();
            let state2 = state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                set_tailnet_enabled(weak2, state2, true);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn rota_direta_sem_no_rodando() {
        let _guard = TEST_LOCK.lock().unwrap();
        ENABLED.store(false, Ordering::SeqCst);
        set_status(None);
        assert_eq!(proxy_url(), None);
        assert_eq!(proxy_parts(), None);
    }

    #[test]
    fn candidato_lan_responde_pelo_socks5_da_tailnet() {
        let _guard = TEST_LOCK.lock().unwrap();
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;
        use std::sync::mpsc;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let (target_tx, target_rx) = mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut greeting = [0u8; 2];
            stream.read_exact(&mut greeting).unwrap();
            assert_eq!(greeting[0], 5);
            let mut methods = vec![0u8; greeting[1] as usize];
            stream.read_exact(&mut methods).unwrap();
            assert!(methods.contains(&2));
            stream.write_all(&[5, 2]).unwrap();
            let mut auth_head = [0u8; 2];
            stream.read_exact(&mut auth_head).unwrap();
            let mut user = vec![0u8; auth_head[1] as usize];
            stream.read_exact(&mut user).unwrap();
            let mut pass_len = [0u8; 1];
            stream.read_exact(&mut pass_len).unwrap();
            let mut pass = vec![0u8; pass_len[0] as usize];
            stream.read_exact(&mut pass).unwrap();
            stream.write_all(&[1, 0]).unwrap();

            let mut head = [0u8; 4];
            stream.read_exact(&mut head).unwrap();
            assert_eq!(&head[..3], &[5, 1, 0]);
            let host = match head[3] {
                1 => {
                    let mut ip = [0u8; 4];
                    stream.read_exact(&mut ip).unwrap();
                    std::net::Ipv4Addr::from(ip).to_string()
                }
                3 => {
                    let mut len = [0u8; 1];
                    stream.read_exact(&mut len).unwrap();
                    let mut name = vec![0u8; len[0] as usize];
                    stream.read_exact(&mut name).unwrap();
                    String::from_utf8(name).unwrap()
                }
                other => panic!("tipo de alvo SOCKS5 inesperado: {other}"),
            };
            let mut port = [0u8; 2];
            stream.read_exact(&mut port).unwrap();
            target_tx
                .send(format!("{host}:{}", u16::from_be_bytes(port)))
                .unwrap();
            stream.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request).unwrap();
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]",
                )
                .unwrap();
        });

        ENABLED.store(true, Ordering::SeqCst);
        set_status(Some(Status {
            state: TailnetState::Running,
            enabled: true,
            hostname: "rustfin-android".into(),
            socks5_addr: Some(addr),
            socks5_user: Some("tsnet".into()),
            socks5_password: Some("segredo-teste".into()),
            ..Status::default()
        }));
        let transport = crate::HttpTransport::with_timeout(6);
        let response = rustfin_core::Transport::request(
            &transport,
            "GET",
            "http://192.168.31.27:8097/Users/u1/Views",
            &[],
            None,
        )
        .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "[]");
        assert_eq!(target_rx.recv().unwrap(), "192.168.31.27:8097");
        server.join().unwrap();
        ENABLED.store(false, Ordering::SeqCst);
        set_status(None);
    }

    #[test]
    fn reserva_pelo_par_que_anuncia_a_subrede() {
        let status = Status {
            state: TailnetState::Running,
            route_all: true,
            peers: vec![rustfin_tailnet::Peer {
                dns_name: Some("servidor.exemplo.ts.net".into()),
                tailscale_ips: vec!["100.64.0.9".into()],
                primary_routes: vec!["192.168.31.0/24".into()],
                allowed_ips: vec!["100.64.0.9/32".into(), "192.168.31.0/24".into()],
                online: true,
                ..Default::default()
            }],
            ..Status::default()
        };
        let out = fallback_candidates_from(&status, &["http://192.168.31.27:8097".to_string()]);
        assert_eq!(
            out,
            vec![
                "http://100.64.0.9:8097".to_string(),
                "http://servidor.exemplo.ts.net:8097".to_string()
            ]
        );
        assert!(prefix_contains(
            "192.168.31.0/24",
            &"192.168.31.27".parse().unwrap()
        ));
        assert!(!prefix_contains(
            "192.168.30.0/24",
            &"192.168.31.27".parse().unwrap()
        ));
    }

    #[test]
    fn biblioteca_ausente_e_erro_declarado() {
        let _guard = TEST_LOCK.lock().unwrap();
        // Sem a peça Go no pacote de teste, carregar falha com motivo
        // e a rota continua direta. Se a peça existir na máquina, o
        // carregamento pode passar e o teste só confere a rota.
        let _ = load_lib();
        ENABLED.store(false, Ordering::SeqCst);
        assert_eq!(proxy_url(), None);
    }
}
