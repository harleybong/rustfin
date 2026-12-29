//! Player libmpv carregado em runtime com libloading: nenhum link em
//! tempo de compilação, então compila sem mpv instalado e, se a
//! biblioteca faltar no aparelho de quem usa, o erro é claro e com
//! tentar de novo, nunca crash.
//!
//! Windows procura libmpv-2.dll ao lado do executável e no sistema;
//! Linux procura libmpv.so.2 e libmpv.so. O vídeo embutido recebe a
//! janela filha pelo wid, criado pela plataforma entre as barras.

use std::ffi::{c_char, c_int, c_void, CString};

type MpvHandle = c_void;
type CreateFn = unsafe extern "C" fn() -> *mut MpvHandle;
type InitializeFn = unsafe extern "C" fn(*mut MpvHandle) -> c_int;
type SetOptionFn = unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type CommandFn = unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int;
type SetPropertyFn = SetOptionFn;
type GetPropertyStringFn = unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> *mut c_char;
type FreeFn = unsafe extern "C" fn(*mut c_void);
type TerminateFn = unsafe extern "C" fn(*mut MpvHandle);

pub struct Mpv {
    _library: libloading::Library,
    handle: *mut MpvHandle,
    command: CommandFn,
    set_property: SetPropertyFn,
    get_property: GetPropertyStringFn,
    free: FreeFn,
    terminate: TerminateFn,
}

// O handle do mpv é usado só pela thread da tela neste app; os
// comandos são chamadas curtas e o poll lê propriedades no tick.
unsafe impl Send for Mpv {}

fn candidates() -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in library_names() {
                names.push(dir.join(name).to_string_lossy().into_owned());
            }
        }
    }
    if let Ok(extra) = std::env::var("RUSTFIN_LIBMPV") {
        names.insert(0, extra);
    }
    for name in library_names() {
        names.push(name.to_string());
    }
    names
}

fn library_names() -> &'static [&'static str] {
    if cfg!(windows) {
        &["libmpv-2.dll", "mpv-2.dll", "libmpv-1.dll"]
    } else {
        &["libmpv.so.2", "libmpv.so"]
    }
}

/// A biblioteca existe neste aparelho? Para o erro aparecer antes de
/// tentar tocar, com tentar de novo depois de instalar.
#[allow(dead_code)]
pub fn available() -> bool {
    candidates()
        .iter()
        .any(|name| unsafe { libloading::Library::new(name).is_ok() })
}

/// Argumentos do loadfile com posicao inicial. Forma atual do
/// mpv, 0.38 ou mais novo, leva o indice -1 antes das opcoes.
fn load_args<'a>(url: &'a str, start: &'a str, modern: bool) -> Vec<&'a str> {
    if modern {
        vec!["loadfile", url, "replace", "-1", start]
    } else {
        vec!["loadfile", url, "replace", start]
    }
}

impl Mpv {
    /// Cria e inicializa. wid maior que zero embute o vídeo na janela
    /// filha; zero deixa o mpv abrir a própria janela, reserva
    /// declarada quando não há wid utilizável.
    // Atalho direto, usado nos testes e como reserva sem proxy.
    #[allow(dead_code)]
    pub fn new(wid: i64) -> Result<Mpv, String> {
        Self::new_with_proxy(wid, None)
    }

    /// Com proxy, o tráfego do servidor no player segue a mesma
    /// rota SOCKS5 da API e dos downloads. Sem proxy, direto.
    pub fn new_with_proxy(wid: i64, proxy_url: Option<&str>) -> Result<Mpv, String> {
        let mut last_error = String::new();
        let mut library = None;
        for name in candidates() {
            match unsafe { libloading::Library::new(&name) } {
                Ok(lib) => {
                    library = Some(lib);
                    break;
                }
                Err(e) => last_error = e.to_string(),
            }
        }
        let library = library.ok_or_else(|| {
            if last_error.is_empty() {
                "libmpv não encontrada".to_string()
            } else {
                last_error
            }
        })?;
        unsafe {
            let create: libloading::Symbol<CreateFn> =
                library.get(b"mpv_create\0").map_err(|e| e.to_string())?;
            let initialize: libloading::Symbol<InitializeFn> = library
                .get(b"mpv_initialize\0")
                .map_err(|e| e.to_string())?;
            let set_option: libloading::Symbol<SetOptionFn> = library
                .get(b"mpv_set_option_string\0")
                .map_err(|e| e.to_string())?;
            let command: libloading::Symbol<CommandFn> =
                library.get(b"mpv_command\0").map_err(|e| e.to_string())?;
            let set_property: libloading::Symbol<SetPropertyFn> = library
                .get(b"mpv_set_property_string\0")
                .map_err(|e| e.to_string())?;
            let get_property: libloading::Symbol<GetPropertyStringFn> = library
                .get(b"mpv_get_property_string\0")
                .map_err(|e| e.to_string())?;
            let free: libloading::Symbol<FreeFn> =
                library.get(b"mpv_free\0").map_err(|e| e.to_string())?;
            let terminate: libloading::Symbol<TerminateFn> = library
                .get(b"mpv_terminate_destroy\0")
                .map_err(|e| e.to_string())?;
            let create = *create;
            let initialize = *initialize;
            let set_option = *set_option;
            let handle = create();
            if handle.is_null() {
                return Err("mpv_create falhou".into());
            }
            let mpv = Mpv {
                command: *command,
                set_property: *set_property,
                get_property: *get_property,
                free: *free,
                terminate: *terminate,
                handle,
                _library: library,
            };
            let opt = |name: &str, value: &str| {
                let n = CString::new(name).unwrap();
                let v = CString::new(value).unwrap();
                set_option(handle, n.as_ptr(), v.as_ptr());
            };
            if wid > 0 {
                opt("wid", &wid.to_string());
            }
            opt("vo", "gpu");
            opt("hwdec", "auto-safe");
            opt("osc", "no");
            opt("input-default-bindings", "no");
            opt("input-vo-keyboard", "no");
            opt("terminal", "no");
            opt("keep-open", "yes");
            opt("force-window", if wid > 0 { "no" } else { "yes" });
            opt("title", "RustFin");
            if let Some(proxy) = proxy_url {
                opt("http-proxy", proxy);
                opt("https-proxy", proxy);
            }
            let rc = initialize(handle);
            if rc < 0 {
                return Err(format!("mpv_initialize falhou: {rc}"));
            }
            Ok(mpv)
        }
    }

    fn run(&self, args: &[&str]) -> Result<(), String> {
        let owned: Vec<CString> = args
            .iter()
            .map(|a| CString::new(*a).unwrap_or_default())
            .collect();
        let mut pointers: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        pointers.push(std::ptr::null());
        let rc = unsafe { (self.command)(self.handle, pointers.as_ptr()) };
        if rc < 0 {
            Err(format!("mpv comando falhou: {rc}"))
        } else {
            Ok(())
        }
    }

    pub fn load(&self, url: &str, start_seconds: f64) -> Result<(), String> {
        if start_seconds > 1.0 {
            let start = format!("start={start_seconds:.3}");
            // mpv 0.38 inseriu o indice antes das opcoes:
            // loadfile url replace -1 start=N. A forma antiga,
            // sem o indice, e rejeitada com erro de parse e o
            // arquivo nem carrega, o que quebrava continuar de
            // onde parou em item com posicao salva. Tenta a forma
            // atual e cai para a antiga em mpv anterior a 0.38.
            self.run(&load_args(url, &start, true))
                .or_else(|_| self.run(&load_args(url, &start, false)))
        } else {
            self.run(&["loadfile", url, "replace"])
        }
    }

    pub fn set(&self, property: &str, value: &str) {
        let n = CString::new(property).unwrap_or_default();
        let v = CString::new(value).unwrap_or_default();
        unsafe { (self.set_property)(self.handle, n.as_ptr(), v.as_ptr()) };
    }

    pub fn get(&self, property: &str) -> Option<String> {
        let n = CString::new(property).unwrap_or_default();
        unsafe {
            let raw = (self.get_property)(self.handle, n.as_ptr());
            if raw.is_null() {
                return None;
            }
            let text = std::ffi::CStr::from_ptr(raw).to_string_lossy().into_owned();
            (self.free)(raw as *mut c_void);
            Some(text)
        }
    }

    pub fn get_f64(&self, property: &str) -> Option<f64> {
        self.get(property).and_then(|v| v.parse().ok())
    }
    pub fn get_bool(&self, property: &str) -> Option<bool> {
        self.get(property).map(|v| v == "yes" || v == "true")
    }

    pub fn pause(&self, paused: bool) {
        self.set("pause", if paused { "yes" } else { "no" });
    }
    pub fn seek_relative(&self, seconds: f64) {
        let _ = self.run(&["seek", &format!("{seconds:.3}"), "relative"]);
    }
    pub fn seek_absolute(&self, seconds: f64) {
        let _ = self.run(&["seek", &format!("{seconds:.3}"), "absolute"]);
    }
    pub fn set_speed(&self, speed: f32) {
        self.set("speed", &format!("{speed}"));
    }
    pub fn set_mute(&self, muted: bool) {
        self.set("mute", if muted { "yes" } else { "no" });
    }
    /// Faixa de áudio pela ordem das faixas: aid do mpv começa em 1
    /// na ordem em que as faixas aparecem no arquivo.
    pub fn set_audio_track(&self, order: Option<usize>) {
        match order {
            Some(order) => self.set("aid", &(order + 1).to_string()),
            None => self.set("aid", "no"),
        }
    }
    /// Troca só o sid: legenda embutida em direct play, inclusive
    /// de imagem, muda na hora sem recarregar o arquivo.
    pub fn set_subtitle_track(&self, order: Option<usize>) {
        match order {
            Some(order) => {
                self.set("sid", &(order + 1).to_string());
                self.set("sub-visibility", "yes");
            }
            None => self.set("sid", "no"),
        }
    }
    pub fn add_subtitle(&self, url: &str) {
        let _ = self.run(&["sub-add", url, "select"]);
    }
    /// Tamanho, cor e atraso da legenda nas propriedades do mpv:
    /// sub-scale multiplica o tamanho, sub-color aceita cor
    /// hexadecimal e sub-delay atrasa em segundos, negativo adianta.
    pub fn set_subtitle_style(&self, scale: f32, color: &str, delay_seconds: f64) {
        self.set("sub-scale", &format!("{:.2}", scale.clamp(0.6, 2.0)));
        self.set("sub-color", color);
        self.set(
            "sub-delay",
            &format!("{:.3}", delay_seconds.clamp(-10.0, 10.0)),
        );
        self.set("sub-border-size", "2");
        self.set("sub-border-color", "#000000");
    }
    pub fn eof_reached(&self) -> bool {
        self.get_bool("eof-reached").unwrap_or(false)
    }
    pub fn stop(&self) {
        let _ = self.run(&["stop"]);
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe { (self.terminate)(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loadfile_com_posicao_leva_indice_no_mpv_atual() {
        assert_eq!(
            load_args("http://x/stream.mkv", "start=42.000", true),
            vec![
                "loadfile",
                "http://x/stream.mkv",
                "replace",
                "-1",
                "start=42.000"
            ]
        );
        assert_eq!(
            load_args("http://x/stream.mkv", "start=42.000", false),
            vec!["loadfile", "http://x/stream.mkv", "replace", "start=42.000"]
        );
    }

    #[test]
    fn nomes_da_biblioteca_por_sistema() {
        if cfg!(windows) {
            assert_eq!(library_names()[0], "libmpv-2.dll");
        } else {
            assert_eq!(library_names()[0], "libmpv.so.2");
        }
        // Sem mpv instalado, criar devolve erro, nunca crash.
        if !available() {
            assert!(Mpv::new(0).is_err());
        }
    }
}
