//! Cache de capas em disco com limite de tamanho. A capa já vem
//! reduzida do servidor no tamanho do cartão, pedido na rota
//! /img, então o cache guarda imagem pequena e a TV não baixa a
//! arte grande. Ao passar do limite, as capas mais antigas saem
//! primeiro.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

/// Limite padrão do cache de capas: 64 MiB, folgado para uma
/// biblioteca grande em cartões e pequeno para o armazenamento
/// da TV. Ajustável por RUSTFIN_WEBOS_CACHE_MB.
pub const DEFAULT_CACHE_LIMIT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone)]
pub struct ImageCache {
    dir: PathBuf,
    limit_bytes: u64,
}

impl ImageCache {
    pub fn new(data_dir: &std::path::Path) -> Self {
        let limit = std::env::var("RUSTFIN_WEBOS_CACHE_MB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|mb| *mb > 0)
            .map(|mb| mb * 1024 * 1024)
            .unwrap_or(DEFAULT_CACHE_LIMIT_BYTES);
        Self::with_limit(data_dir.join("covers"), limit)
    }

    pub fn with_limit(dir: PathBuf, limit_bytes: u64) -> Self {
        Self { dir, limit_bytes }
    }

    fn path_for(&self, key: &str) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        self.dir.join(format!("{:016x}.img", hasher.finish()))
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let bytes = std::fs::read(self.path_for(key)).ok()?;
        if bytes.is_empty() {
            None
        } else {
            Some(bytes)
        }
    }

    pub fn put(&self, key: &str, bytes: &[u8]) {
        if bytes.is_empty() || bytes.len() as u64 > self.limit_bytes {
            return;
        }
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(self.path_for(key), bytes);
        self.prune();
    }

    /// Apaga as capas mais antigas até caber no limite.
    pub fn prune(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
        let mut total: u64 = 0;
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            total += meta.len();
            files.push((
                meta.modified().unwrap_or(std::time::UNIX_EPOCH),
                meta.len(),
                entry.path(),
            ));
        }
        if total <= self.limit_bytes {
            return;
        }
        files.sort_by_key(|(modified, _, _)| *modified);
        for (_, len, path) in files {
            if total <= self.limit_bytes {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }

    pub fn total_bytes(&self) -> u64 {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        entries
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_guarda_e_poda_pelo_limite() {
        let dir = std::env::temp_dir().join(format!("rustfin-webos-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = ImageCache::with_limit(dir.clone(), 100);
        cache.put("capa-a", &[1u8; 60]);
        assert_eq!(cache.get("capa-a").map(|b| b.len()), Some(60));
        cache.put("capa-b", &[2u8; 60]);
        assert!(cache.total_bytes() <= 100);
        // Capa maior que o limite inteiro não entra.
        cache.put("capa-gigante", &[3u8; 500]);
        assert!(cache.get("capa-gigante").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
