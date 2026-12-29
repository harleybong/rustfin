//! Persistência no diretório de dados do app na TV: sessão,
//! servidores lembrados, preferências e perfis moram nos mesmos
//! formatos do núcleo, nos arquivos session.json e prefs.json.
//! Escrita é atômica por arquivo temporário e renomeação, porque a
//! TV pode perder energia no meio de uma gravação.

use rustfin_core::{Prefs, Session};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let store = Self { dir };
        store.migrate_legacy();
        store
    }

    /// Até a 1.0.1 os dados moravam na pasta do serviço dentro do
    /// pacote, apagada a cada instalação por cima, e a sessão vinha
    /// vazia depois de atualizar. Se a pasta nova ainda não tem os
    /// arquivos e a pasta atual, antiga, tem, copia uma vez.
    fn migrate_legacy(&self) {
        let legacy = PathBuf::from(".");
        if legacy.canonicalize().ok() == self.dir.canonicalize().ok() {
            return;
        }
        for name in ["session.json", "prefs.json", "device_id.txt"] {
            let from = legacy.join(name);
            let to = self.dir.join(name);
            if from.is_file() && !to.exists() {
                let _ = std::fs::create_dir_all(&self.dir);
                let _ = std::fs::copy(&from, &to);
            }
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read_json<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        let text = std::fs::read_to_string(self.dir.join(name)).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn write_json<T: serde::Serialize>(&self, name: &str, value: &T) -> std::io::Result<()> {
        let _ = std::fs::create_dir_all(&self.dir);
        let text = serde_json::to_string(value).map_err(std::io::Error::other)?;
        let tmp = self.dir.join(format!("{name}.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, self.dir.join(name))
    }

    pub fn load_session(&self) -> Option<Session> {
        self.read_json::<Session>("session.json")
            .filter(|s| s.is_valid())
    }

    pub fn save_session(&self, session: &Session) {
        let _ = self.write_json("session.json", session);
    }

    pub fn clear_session(&self) {
        let _ = std::fs::remove_file(self.dir.join("session.json"));
    }

    pub fn load_prefs(&self) -> Prefs {
        self.read_json("prefs.json").unwrap_or_default()
    }

    pub fn save_prefs(&self, prefs: &Prefs) {
        let _ = self.write_json("prefs.json", prefs);
    }

    /// Aparência da legenda é preferência só da TV, fora do formato
    /// de prefs do núcleo. Arquivo próprio, mesmo cuidado atômico.
    pub fn load_subtitle_prefs(&self) -> serde_json::Value {
        self.read_json::<serde_json::Value>("subtitle_prefs.json")
            .unwrap_or_else(crate::extras::subtitle_prefs_default)
    }

    pub fn save_subtitle_prefs(&self, prefs: &serde_json::Value) {
        let _ = self.write_json("subtitle_prefs.json", prefs);
    }

    /// Identidade estável deste aparelho para o servidor, gerada uma
    /// vez e guardada. Não carrega dado pessoal nenhum: é um número
    /// derivado do relógio e do processo na primeira abertura.
    pub fn device_id(&self) -> String {
        let path = self.dir.join("device_id.txt");
        if let Ok(text) = std::fs::read_to_string(&path) {
            let text = text.trim().to_string();
            if !text.is_empty() {
                return text;
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let id = format!("rustfin-webos-{:x}-{:x}", nanos, std::process::id());
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&path, &id);
        id
    }
}

/// Diretório de dados: argumento --data-dir vence, depois as
/// variáveis RUSTFIN_WEBOS_DATA_DIR e RUSTFIN_DATA_DIR, e por fim a
/// pasta atual, que na TV é a pasta do app quando o serviço sobe
/// pelo empacotamento. Quem empacota passa o caminho gravável.
pub fn resolve_data_dir(args: &[String]) -> PathBuf {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--data-dir" {
            if let Some(value) = iter.next() {
                return PathBuf::from(value);
            }
        } else if let Some(value) = arg.strip_prefix("--data-dir=") {
            return PathBuf::from(value);
        }
    }
    for name in ["RUSTFIN_WEBOS_DATA_DIR", "RUSTFIN_DATA_DIR"] {
        if let Ok(value) = std::env::var(name) {
            if !value.trim().is_empty() {
                return PathBuf::from(value);
            }
        }
    }
    PathBuf::from(".")
}

/// Porta local: argumento --port vence, depois RUSTFIN_WEBOS_PORT,
/// e o padrão é 18097.
pub fn resolve_port(args: &[String]) -> u16 {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--port" {
            if let Some(value) = iter.next() {
                if let Ok(port) = value.parse() {
                    return port;
                }
            }
        } else if let Some(value) = arg.strip_prefix("--port=") {
            if let Ok(port) = value.parse() {
                return port;
            }
        }
    }
    std::env::var("RUSTFIN_WEBOS_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(crate::DEFAULT_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> Store {
        let dir =
            std::env::temp_dir().join(format!("rustfin-webos-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::new(dir)
    }

    #[test]
    fn sessao_e_prefs_sobrevivem_ao_reinicio() {
        let store = temp_store("persistencia");
        let session = Session {
            server_url: "http://192.168.0.10:8097".into(),
            server_name: "Casa".into(),
            server_id: "s1".into(),
            user_id: "u1".into(),
            user_name: "Ana".into(),
            token: "segredo".into(),
            device_id: "dev1".into(),
            lang: "pt".into(),
        };
        store.save_session(&session);
        let mut prefs = Prefs::default();
        prefs.remember_id("Casa", "http://192.168.0.10:8097", "s1");
        prefs.remember_profile(&session);
        prefs.theme = 2;
        store.save_prefs(&prefs);

        let loaded = store.load_session().unwrap();
        assert_eq!(loaded.user_name, "Ana");
        assert_eq!(loaded.server_id, "s1");
        let prefs = store.load_prefs();
        assert_eq!(prefs.known_servers.len(), 1);
        assert_eq!(prefs.profiles.len(), 1);
        assert_eq!(prefs.theme, 2);

        store.clear_session();
        assert!(store.load_session().is_none());
        let _ = std::fs::remove_dir_all(store.dir());
    }

    #[test]
    fn arquivo_corrompido_volta_ao_padrao() {
        let store = temp_store("corrompido");
        std::fs::create_dir_all(store.dir()).unwrap();
        std::fs::write(store.dir().join("prefs.json"), "não é json").unwrap();
        std::fs::write(store.dir().join("session.json"), "{}").unwrap();
        assert!(store.load_prefs().auto_connect);
        assert!(store.load_session().is_none());
        let _ = std::fs::remove_dir_all(store.dir());
    }

    #[test]
    fn device_id_estavel_e_porta_configuravel() {
        let store = temp_store("device");
        let first = store.device_id();
        assert!(!first.is_empty());
        assert_eq!(first, store.device_id());
        let _ = std::fs::remove_dir_all(store.dir());
        assert_eq!(resolve_port(&["--port".into(), "19000".into()]), 19000);
        assert_eq!(resolve_port(&["--port=19001".into()]), 19001);
        assert_eq!(
            resolve_data_dir(&["--data-dir=/tmp/rustfin".into()]),
            PathBuf::from("/tmp/rustfin")
        );
    }
}
