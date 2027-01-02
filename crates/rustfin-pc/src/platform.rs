//! Plataforma: janela, bandeja, instância única e janela filha do
//! vídeo. Padrões reaproveitados do Perin, adaptados para janela
//! redimensionável de mídia: sem maximizar, fechar para a bandeja de
//! verdade sem moldura fantasma, janela escondida nunca ressuscita
//! com mudança de tela e identidade própria nas notificações.

use std::sync::atomic::{AtomicBool, Ordering};

#[allow(dead_code)]
pub const APP_ID: &str = "app.rustfin";

static DESIRED_VISIBLE: AtomicBool = AtomicBool::new(true);
static TRAY_PRESENT: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static HWND_MAIN: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
static HWND_VIDEO: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
static EVENT_SHOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
#[cfg(windows)]
static SCREEN_METRICS: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
#[cfg(not(windows))]
static XID_MAIN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
// Ícone da bandeja guardado, nunca esquecido com mem::forget:
// TrayIcon guarda Rc por dentro, então mora na thread da
// interface, a mesma que cria e que roda a vigia conferindo o
// retângulo dele.
#[cfg(windows)]
thread_local! {
    static TRAY: std::cell::RefCell<Option<tray_icon::TrayIcon>> =
        const { std::cell::RefCell::new(None) };
}

#[allow(dead_code)]
pub fn desired_visible() -> bool {
    DESIRED_VISIBLE.load(Ordering::SeqCst)
}
pub fn tray_present() -> bool {
    TRAY_PRESENT.load(Ordering::SeqCst)
}

/// Janela de fato na frente do usuário, para a vigia adaptativa:
/// visível e não minimizada. Fora do Windows não há como saber
/// pelo handle, então vale o desejo de visibilidade.
pub fn window_active() -> bool {
    #[cfg(windows)]
    {
        let hwnd = HWND_MAIN.load(Ordering::SeqCst);
        if hwnd == 0 {
            return desired_visible();
        }
        unsafe { win::IsWindowVisible(hwnd) != 0 && win::IsIconic(hwnd) == 0 }
    }
    #[cfg(not(windows))]
    {
        desired_visible()
    }
}

/// Antes de criar a aplicação: DirectComposition desligado no
/// Windows, identidade de notificação e instância única. Segunda
/// abertura sinaliza a existente e encerra, sem processo novo.
pub fn prepare() {
    #[cfg(windows)]
    {
        // Com DirectComposition e WS_EX_NOREDIRECTIONBITMAP a
        // superfície nasce maior que a janela e fica moldura
        // transparente com sombra ao esconder. Desligado, esconder
        // some de verdade.
        std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1");
        register_aumid();
        single_instance_windows();
    }
    #[cfg(not(windows))]
    single_instance_unix();
}

/// Guarda o handle nativo da janela principal e tira o maximizar no
/// Windows. Redimensionar e minimizar continuam.
pub fn capture_window(window: &gpui::Window) {
    // Só no Windows: no GPUI 0.2.2 o window_handle do X11 é
    // unimplemented e panica. No Linux o wid fica zero e o mpv abre
    // janela própria, reserva declarada.
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = <gpui::Window as HasWindowHandle>::window_handle(window) {
            if let RawWindowHandle::Win32(win) = handle.as_raw() {
                HWND_MAIN.store(win.hwnd.get(), Ordering::SeqCst);
                strip_maximize(win.hwnd.get());
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}

/// Wid para o mpv embutir o vídeo entre as barras. Windows cria a
/// janela filha na área pedida; Linux devolve o X11 da janela
/// principal; sem wid, zero e o mpv abre janela própria, reserva
/// declarada na interface.
pub fn video_wid(x: i32, y: i32, width: i32, height: i32) -> i64 {
    #[cfg(windows)]
    {
        create_video_child(x, y, width, height)
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, width, height);
        XID_MAIN.load(Ordering::SeqCst)
    }
}

pub fn move_video(x: i32, y: i32, width: i32, height: i32, visible: bool) {
    #[cfg(windows)]
    {
        let child = HWND_VIDEO.load(Ordering::SeqCst);
        if child != 0 {
            unsafe {
                win::MoveWindow(child, x, y, width.max(1), height.max(1), 1);
                win::ShowWindow(child, if visible { 5 } else { 0 });
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, width, height, visible);
    }
}

pub fn destroy_video() {
    #[cfg(windows)]
    {
        let child = HWND_VIDEO.swap(0, Ordering::SeqCst);
        if child != 0 {
            unsafe { win::DestroyWindow(child) };
        }
    }
}

#[allow(dead_code)]
pub fn show_window() {
    DESIRED_VISIBLE.store(true, Ordering::SeqCst);
    #[cfg(windows)]
    {
        let hwnd = HWND_MAIN.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                taskbar_style(hwnd, true);
                dwm_frame(hwnd, true);
                if win::IsIconic(hwnd) != 0 {
                    win::ShowWindow(hwnd, 9); // SW_RESTORE
                } else {
                    win::ShowWindow(hwnd, 5); // SW_SHOW
                }
                win::SetWindowPos(hwnd, -1, 0, 0, 0, 0, 0x0002 | 0x0001);
                win::SetWindowPos(hwnd, -2, 0, 0, 0, 0, 0x0002 | 0x0001);
                win::BringWindowToTop(hwnd);
                win::SetForegroundWindow(hwnd);
                win::SetFocus(hwnd);
            }
        }
        hide_auxiliaries();
    }
}

/// Fechar para a bandeja: esconde de verdade, sem botão na barra de
/// tarefas, sem moldura do DWM e sem capturar clique.
pub fn hide_window() {
    DESIRED_VISIBLE.store(false, Ordering::SeqCst);
    #[cfg(windows)]
    {
        let hwnd = HWND_MAIN.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                taskbar_style(hwnd, false);
                dwm_frame(hwnd, false);
                win::ShowWindow(hwnd, 0); // SW_HIDE
                win::SetWindowPos(
                    hwnd,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0x0080 | 0x0010 | 0x0002 | 0x0001 | 0x0004,
                );
            }
        }
        hide_auxiliaries();
    }
}

/// Decisão pura da vigia: janela escondida que apareceu sem pedido
/// reesconde; tela que mudou com ela escondida refaz o esconder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum WatchAction {
    Nothing,
    Rehide,
}

#[allow(dead_code)]
pub fn watch_action(
    desired: bool,
    visible: bool,
    minimized: bool,
    metrics_changed: bool,
) -> WatchAction {
    if !desired && (visible || minimized || metrics_changed) {
        WatchAction::Rehide
    } else {
        WatchAction::Nothing
    }
}

/// Vigia chamada no tick da interface. Devolve true quando outra
/// abertura pediu para mostrar a janela existente.
pub fn watchdog_tick() -> bool {
    #[cfg(windows)]
    {
        // Bandeja conferida de novo a cada vigia: ícone que sumiu
        // do shell não pode segurar processo invisível. Se a
        // janela estava escondida e a bandeja sumiu, ela volta.
        let present = TRAY.with(|slot| {
            slot.borrow()
                .as_ref()
                .map(|tray| tray.rect().is_some())
                .unwrap_or(false)
        });
        TRAY_PRESENT.store(present, Ordering::SeqCst);
        let mut show_requested = false;
        if !present && !desired_visible() && HWND_MAIN.load(Ordering::SeqCst) != 0 {
            show_window();
            show_requested = true;
        }
        let event = EVENT_SHOW.load(Ordering::SeqCst);
        if event != 0 && unsafe { win::WaitForSingleObject(event, 0) == 0 } {
            show_requested = true;
            show_window();
        }
        let hwnd = HWND_MAIN.load(Ordering::SeqCst);
        if hwnd != 0 {
            let metrics = screen_metrics(hwnd);
            let previous = SCREEN_METRICS.swap(metrics, Ordering::SeqCst);
            let changed = previous != 0 && previous != metrics;
            let (visible, minimized) =
                unsafe { (win::IsWindowVisible(hwnd) != 0, win::IsIconic(hwnd) != 0) };
            if watch_action(desired_visible(), visible, minimized, changed) == WatchAction::Rehide {
                hide_window();
            }
            if !desired_visible() {
                hide_auxiliaries();
            }
        }
        show_requested
    }
    #[cfg(not(windows))]
    {
        // Segunda abertura deixa o pedido em arquivo; quem mostra é
        // este processo, ativando a janela existente.
        let path = crate::backend::data_dir().join("show-request");
        if path.exists() {
            let _ = std::fs::remove_file(&path);
            DESIRED_VISIBLE.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }
}

/// Notificação com nome RustFin. No Windows o AUMID registrado dá
/// nome e ícone do app, nunca identidade genérica.
pub fn notify(title: &str, body: &str) {
    let mut notification = notify_rust::Notification::new();
    notification
        .appname("RustFin")
        .summary(title)
        .body(body)
        .icon("rustfin");
    #[cfg(windows)]
    notification.app_id(APP_ID);
    let _ = notification.show();
}

// ---------------------------------------------------------------- tray

/// Cria o ícone da bandeja no Windows com menu Abrir e Sair e clique
/// esquerdo abrindo. Fora do Windows é reserva declarada: fechar
/// minimiza e a segunda abertura traz a janela de volta.
pub fn create_tray(open_label: &str, quit_label: &str) -> bool {
    #[cfg(windows)]
    {
        use std::sync::Once;
        static HANDLERS: Once = Once::new();
        HANDLERS.call_once(|| {
            tray_icon::menu::MenuEvent::set_event_handler(Some(
                |event: tray_icon::menu::MenuEvent| match event.id.0.as_str() {
                    "rustfin-abrir" => show_window(),
                    "rustfin-sair" => std::process::exit(0),
                    _ => {}
                },
            ));
            tray_icon::TrayIconEvent::set_event_handler(Some(|event| {
                if matches!(
                    event,
                    tray_icon::TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    } | tray_icon::TrayIconEvent::DoubleClick {
                        button: tray_icon::MouseButton::Left,
                        ..
                    }
                ) {
                    show_window();
                }
            }));
        });
        use tray_icon::menu::{Menu, MenuItem};
        let menu = Menu::new();
        let _ = menu.append(&MenuItem::with_id("rustfin-abrir", open_label, true, None));
        let _ = menu.append(&MenuItem::with_id("rustfin-sair", quit_label, true, None));
        let rgba = crate::icon::icon_rgba(64);
        let Ok(icon) = tray_icon::Icon::from_rgba(rgba, 64, 64) else {
            return false;
        };
        match tray_icon::TrayIconBuilder::new()
            .with_id("rustfin-app".to_string())
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("RustFin")
            .with_icon(icon)
            .build()
        {
            Ok(tray) => {
                // Objeto criado não prova ícone no shell: presença
                // só com retângulo, conferido de novo no tick. O
                // ícone fica guardado na thread da interface.
                let present = tray.rect().is_some();
                TRAY_PRESENT.store(present, Ordering::SeqCst);
                TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
                present
            }
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (open_label, quit_label);
        false
    }
}

// ------------------------------------------------------------- windows

#[cfg(windows)]
mod win {
    pub type Hwnd = isize;
    #[link(name = "user32")]
    extern "system" {
        pub fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        pub fn SetForegroundWindow(hwnd: Hwnd) -> i32;
        pub fn SetWindowPos(
            hwnd: Hwnd,
            after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
        pub fn EnumWindows(cb: extern "system" fn(Hwnd, isize) -> i32, param: isize) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        pub fn GetClassNameW(hwnd: Hwnd, buf: *mut u16, max: i32) -> i32;
        pub fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        pub fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
        pub fn IsWindowVisible(hwnd: Hwnd) -> i32;
        pub fn IsIconic(hwnd: Hwnd) -> i32;
        pub fn GetWindowRect(hwnd: Hwnd, rect: *mut [i32; 4]) -> i32;
        pub fn GetDpiForWindow(hwnd: Hwnd) -> u32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn BringWindowToTop(hwnd: Hwnd) -> i32;
        pub fn AllowSetForegroundWindow(pid: u32) -> i32;
        pub fn SetFocus(hwnd: Hwnd) -> Hwnd;
        pub fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;
        pub fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: Hwnd,
            menu: Hwnd,
            instance: Hwnd,
            param: *mut std::ffi::c_void,
        ) -> Hwnd;
        pub fn MoveWindow(hwnd: Hwnd, x: i32, y: i32, width: i32, height: i32, repaint: i32)
            -> i32;
        pub fn DestroyWindow(hwnd: Hwnd) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcessId() -> u32;
        pub fn CreateMutexW(attrs: *const u8, owner: i32, name: *const u16) -> isize;
        pub fn CreateEventW(attrs: *const u8, manual: i32, initial: i32, name: *const u16)
            -> isize;
        pub fn SetEvent(handle: isize) -> i32;
        pub fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
        pub fn GetLastError() -> u32;
        pub fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(hwnd: Hwnd, attr: u32, value: *const u8, size: u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegCreateKeyExW(
            key: isize,
            subkey: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            access: u32,
            attrs: *const u8,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        pub fn RegSetValueExW(
            key: isize,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            size: u32,
        ) -> i32;
        pub fn RegCloseKey(key: isize) -> i32;
        pub fn RegOpenKeyExW(
            key: isize,
            subkey: *const u16,
            options: u32,
            access: u32,
            result: *mut isize,
        ) -> i32;
        pub fn RegQueryValueExW(
            key: isize,
            name: *const u16,
            reserved: *mut u32,
            kind: *mut u32,
            data: *mut u8,
            size: *mut u32,
        ) -> i32;
        pub fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        pub fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(windows)]
fn strip_maximize(hwnd: isize) {
    const WS_MAXIMIZEBOX: isize = 0x0001_0000;
    unsafe {
        let style = win::GetWindowLongPtrW(hwnd, -16);
        win::SetWindowLongPtrW(hwnd, -16, style & !WS_MAXIMIZEBOX);
        win::SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            0x0002 | 0x0001 | 0x0004 | 0x0010 | 0x0020,
        );
    }
}

#[cfg(windows)]
fn taskbar_style(hwnd: isize, show: bool) {
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const WS_EX_APPWINDOW: isize = 0x0004_0000;
    unsafe {
        let current = win::GetWindowLongPtrW(hwnd, -20);
        let next = if show {
            (current & !WS_EX_TOOLWINDOW) | WS_EX_APPWINDOW
        } else {
            (current | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
        };
        if next != current {
            win::SetWindowLongPtrW(hwnd, -20, next);
            win::SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                0x0002 | 0x0001 | 0x0004 | 0x0010 | 0x0020,
            );
        }
    }
}

#[cfg(windows)]
fn dwm_frame(hwnd: isize, render: bool) {
    let policy: i32 = if render { 0 } else { 1 };
    unsafe {
        win::DwmSetWindowAttribute(hwnd, 2, &policy as *const i32 as *const u8, 4);
    }
}

#[cfg(windows)]
fn screen_metrics(hwnd: isize) -> i64 {
    unsafe {
        let width = win::GetSystemMetrics(0) as i64;
        let height = win::GetSystemMetrics(1) as i64;
        let dpi = win::GetDpiForWindow(hwnd) as i64;
        (width << 32) | (height << 16) | dpi
    }
}

/// Auxiliar visível do processo que não é a principal nem a filha do
/// vídeo some: moldura transparente do GPUI não fica sobre a área de
/// trabalho. Menu da bandeja e dono do ícone, em tamanho próprio,
/// ficam.
#[cfg(windows)]
fn auxiliary_allowed(class: &str, width: i32, height: i32) -> bool {
    match class {
        "#32770" => true,
        "#32768" => width <= 512 && height <= 512,
        "tray_icon_app" => width <= 128 && height <= 128,
        _ => false,
    }
}

#[cfg(windows)]
fn hide_auxiliaries() {
    let main = HWND_MAIN.load(Ordering::SeqCst);
    if main == 0 {
        return;
    }
    extern "system" fn callback(hwnd: isize, _param: isize) -> i32 {
        unsafe {
            let mut pid = 0u32;
            win::GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != win::GetCurrentProcessId() {
                return 1;
            }
            let main = HWND_MAIN.load(Ordering::SeqCst);
            let video = HWND_VIDEO.load(Ordering::SeqCst);
            if hwnd == main || hwnd == video || win::IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut buf = [0u16; 128];
            let n = win::GetClassNameW(hwnd, buf.as_mut_ptr(), 128).max(0) as usize;
            let class = String::from_utf16_lossy(&buf[..n]);
            let mut rect = [0i32; 4];
            win::GetWindowRect(hwnd, &mut rect);
            let width = rect[2] - rect[0];
            let height = rect[3] - rect[1];
            if width <= 0 || height <= 0 || auxiliary_allowed(&class, width, height) {
                return 1;
            }
            taskbar_style(hwnd, false);
            dwm_frame(hwnd, false);
            win::ShowWindow(hwnd, 0);
            win::SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                0x0080 | 0x0010 | 0x0002 | 0x0001 | 0x0004,
            );
        }
        1
    }
    unsafe { win::EnumWindows(callback, 0) };
}

#[cfg(windows)]
fn create_video_child(x: i32, y: i32, width: i32, height: i32) -> i64 {
    destroy_video();
    let parent = HWND_MAIN.load(Ordering::SeqCst);
    if parent == 0 {
        return 0;
    }
    let class = wide("STATIC");
    let title = wide("RustFinVideo");
    // WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, fundo preto do mpv.
    let child = unsafe {
        win::CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            0x4000_0000 | 0x1000_0000 | 0x0400_0000,
            x,
            y,
            width.max(1),
            height.max(1),
            parent,
            0,
            0,
            std::ptr::null_mut(),
        )
    };
    HWND_VIDEO.store(child, Ordering::SeqCst);
    child as i64
}

/// Cópia da Microsoft Store: identidade de pacote presente, com
/// reserva para a pasta WindowsApps. Na cópia da loja quem atualiza
/// é a loja, e o verificar atualizações do GitHub fica desligado.
pub fn is_store_package() -> bool {
    use std::sync::OnceLock;
    static STORE: OnceLock<bool> = OnceLock::new();
    *STORE.get_or_init(|| {
        #[cfg(windows)]
        {
            // APPMODEL_ERROR_NO_PACKAGE (15700) fora de pacote. Com
            // pacote, buffer nulo devolve ERROR_INSUFFICIENT_BUFFER.
            let mut len: u32 = 0;
            let rc = unsafe { win::GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
            if rc != 15700 {
                return true;
            }
            if let Ok(exe) = std::env::current_exe() {
                let path = exe.to_string_lossy().to_ascii_lowercase();
                if path.contains("\\windowsapps\\") {
                    return true;
                }
            }
            false
        }
        #[cfg(not(windows))]
        {
            false
        }
    })
}

/// Abre a página de atualizações da Microsoft Store. Só faz sentido
/// na cópia da loja, onde o botão de verificar atualizações aponta
/// para cá em vez de consultar o GitHub.
pub fn open_store_updates() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", "ms-windows-store://downloadsandupdates"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

#[cfg(windows)]
fn register_aumid() {
    // Na cópia da loja a identidade de notificação vem do pacote.
    // Registrar AUMID solto em HKCU ou forçar o AUMID do processo
    // brigaria com a identidade do pacote.
    if is_store_package() {
        return;
    }
    unsafe {
        let app_id = wide(APP_ID);
        win::SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());
    }
    let key = format!("Software\\Classes\\AppUserModelId\\{APP_ID}");
    reg_set_string(&key, "DisplayName", "RustFin");
    if let Ok(exe) = std::env::current_exe() {
        reg_set_string(
            &key,
            "IconResource",
            &format!("{},0", exe.to_string_lossy()),
        );
    }
}

#[cfg(windows)]
fn reg_set_string(subkey: &str, name: &str, value: &str) {
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    unsafe {
        let subkey_w = wide(subkey);
        let mut key: isize = 0;
        let rc = win::RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            std::ptr::null(),
            0,
            0x0002,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if rc != 0 {
            return;
        }
        let name_w = wide(name);
        let value_w = wide(value);
        win::RegSetValueExW(
            key,
            name_w.as_ptr(),
            0,
            1,
            value_w.as_ptr() as *const u8,
            (value_w.len() * 2) as u32,
        );
        win::RegCloseKey(key);
    }
}

#[cfg(windows)]
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const STARTUP_APPROVED_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// Abre ou cria chave do HKCU com leitura e escrita. Quem chama
/// fecha com RegCloseKey.
#[cfg(windows)]
fn reg_open(subkey: &str, create: bool) -> Option<isize> {
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    // KEY_QUERY_VALUE | KEY_SET_VALUE.
    const ACCESS: u32 = 0x0001 | 0x0002;
    unsafe {
        let subkey_w = wide(subkey);
        let mut key: isize = 0;
        let rc = if create {
            win::RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                std::ptr::null(),
                0,
                ACCESS,
                std::ptr::null(),
                &mut key,
                std::ptr::null_mut(),
            )
        } else {
            win::RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, ACCESS, &mut key)
        };
        if rc == 0 && key != 0 {
            Some(key)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn reg_get_string(subkey: &str, name: &str) -> Option<String> {
    let key = reg_open(subkey, false)?;
    let name_w = wide(name);
    let mut kind = 0u32;
    let mut size = 0u32;
    let rc = unsafe {
        win::RegQueryValueExW(
            key,
            name_w.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if rc != 0 || size == 0 || (kind != 1 && kind != 2) {
        unsafe { win::RegCloseKey(key) };
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let rc = unsafe {
        win::RegQueryValueExW(
            key,
            name_w.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buffer.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    unsafe { win::RegCloseKey(key) };
    if rc != 0 {
        return None;
    }
    let len = (size as usize / 2).min(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..len]);
    Some(text.trim_end_matches('\0').to_string())
}

/// Primeiro byte do valor binário, para o estado do
/// StartupApproved: 2 ligado, 3 desligado pelo Gerenciador de
/// Tarefas.
#[cfg(windows)]
fn reg_get_first_byte(subkey: &str, name: &str) -> Option<u8> {
    let key = reg_open(subkey, false)?;
    let name_w = wide(name);
    let mut byte = 0u8;
    let mut size = 1u32;
    let rc = unsafe {
        win::RegQueryValueExW(
            key,
            name_w.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut byte,
            &mut size,
        )
    };
    unsafe { win::RegCloseKey(key) };
    if rc == 0 && size >= 1 {
        Some(byte)
    } else {
        None
    }
}

#[cfg(windows)]
fn reg_delete_value(subkey: &str, name: &str) -> bool {
    let Some(key) = reg_open(subkey, true) else {
        return false;
    };
    let name_w = wide(name);
    let rc = unsafe { win::RegDeleteValueW(key, name_w.as_ptr()) };
    unsafe { win::RegCloseKey(key) };
    // 2 é valor que já não existe: remoção cumprida do mesmo jeito.
    rc == 0 || rc == 2
}

#[cfg(windows)]
fn autostart_command(minimized: bool) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let mut command = format!("\"{}\"", exe.to_string_lossy());
    if minimized {
        command.push_str(" --minimized");
    }
    Some(command)
}

/// Estado real do iniciar com o Windows, lido do registro:
/// ligado só com entrada no Run e sem o desligado do
/// StartupApproved, minimizado só com o argumento na entrada.
pub fn autostart_state() -> (bool, bool) {
    #[cfg(windows)]
    {
        let Some(command) = reg_get_string(RUN_KEY, "RustFin") else {
            return (false, false);
        };
        let disabled = reg_get_first_byte(STARTUP_APPROVED_KEY, "RustFin") == Some(3);
        (!disabled, command.contains("--minimized"))
    }
    #[cfg(not(windows))]
    {
        (false, false)
    }
}

/// Liga ou desliga o iniciar com o Windows gravando no HKCU Run,
/// com leitura de volta conferindo antes de dizer que deu certo.
/// Ligando, limpa o estado desativado do StartupApproved, senão o
/// Gerenciador de Tarefas continua segurando a entrada. Fora do
/// Windows devolve false e os Ajustes nem mostram o interruptor.
pub fn set_autostart(enabled: bool, minimized: bool) -> bool {
    #[cfg(windows)]
    {
        if !enabled {
            return reg_delete_value(RUN_KEY, "RustFin")
                && reg_get_string(RUN_KEY, "RustFin").is_none();
        }
        let Some(command) = autostart_command(minimized) else {
            return false;
        };
        reg_set_string(RUN_KEY, "RustFin", &command);
        if !reg_delete_value(STARTUP_APPROVED_KEY, "RustFin") {
            return false;
        }
        // Leitura de volta: entrada exata e nenhum desligado
        // segurando, senão a tela reverte o interruptor.
        reg_get_string(RUN_KEY, "RustFin").as_deref() == Some(command.as_str())
            && reg_get_first_byte(STARTUP_APPROVED_KEY, "RustFin") != Some(3)
            && autostart_state() == (true, minimized)
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, minimized);
        false
    }
}

#[cfg(windows)]
fn single_instance_windows() {
    unsafe {
        let event_name = wide("RustFin-mostrar-janela");
        let event = win::CreateEventW(std::ptr::null(), 0, 0, event_name.as_ptr());
        EVENT_SHOW.store(event, Ordering::SeqCst);
        let mutex_name = wide("RustFin-instancia-unica");
        win::CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
        if win::GetLastError() != 183 {
            return;
        }
        // Segunda abertura: libera o primeiro plano para qualquer
        // processo antes de sinalizar, senão o Windows pode negar
        // o SetForegroundWindow de quem já estava rodando e a
        // janela volta atrás das outras. Quem mostra é o processo
        // existente pelo caminho completo.
        // ASFW_ANY: -1 como u32.
        win::AllowSetForegroundWindow(u32::MAX);
        for _ in 0..60 {
            if event != 0 {
                win::SetEvent(event);
            }
            let title = wide("RustFin");
            let hwnd = win::FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 && win::IsWindowVisible(hwnd) != 0 && win::IsIconic(hwnd) == 0 {
                win::SetForegroundWindow(hwnd);
                std::process::exit(0);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::process::exit(0);
    }
}

#[cfg(not(windows))]
fn single_instance_unix() {
    // Trava por arquivo com pid: processo vivo com o mesmo pid
    // recebe o pedido de mostrar e esta abertura encerra.
    let dir = crate::backend::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let lock = dir.join("instance.lock");
    if let Ok(text) = std::fs::read_to_string(&lock) {
        if let Ok(pid) = text.trim().parse::<i32>() {
            if pid > 0 && pid != std::process::id() as i32 && process_alive(pid) {
                let _ = std::fs::write(dir.join("show-request"), "1");
                std::process::exit(0);
            }
        }
    }
    let _ = std::fs::write(&lock, std::process::id().to_string());
}

#[cfg(not(windows))]
fn process_alive(pid: i32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escondida_nao_ressuscita() {
        assert_eq!(watch_action(false, true, false, false), WatchAction::Rehide);
        assert_eq!(watch_action(false, false, true, false), WatchAction::Rehide);
        assert_eq!(watch_action(false, false, false, true), WatchAction::Rehide);
        assert_eq!(
            watch_action(false, false, false, false),
            WatchAction::Nothing
        );
        assert_eq!(watch_action(true, true, false, true), WatchAction::Nothing);
    }
}
