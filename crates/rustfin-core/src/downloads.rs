//! Downloads offline: registro guardado no aparelho e regras de
//! progresso e retomada. O arquivo em si mora na pasta do app; aqui
//! fica só o que a tela precisa saber sem abrir o arquivo.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DownloadStatus {
    #[default]
    Queued,
    Downloading,
    Paused,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DownloadEntry {
    pub item_id: String,
    pub title: String,
    pub subtitle: String,
    /// Nome do arquivo dentro da pasta de downloads do app.
    pub file_name: String,
    /// Legenda externa baixada junto, quando havia.
    #[serde(default)]
    pub subtitle_file: String,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub status: DownloadStatus,
    /// Posição guardada para continuar assistindo sem rede.
    #[serde(default)]
    pub position_ms: i64,
    #[serde(default)]
    pub duration_ms: i64,
}

impl DownloadEntry {
    pub fn progress(&self) -> f32 {
        if self.total_bytes == 0 {
            if self.status == DownloadStatus::Done {
                1.0
            } else {
                0.0
            }
        } else {
            (self.done_bytes as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
        }
    }

    pub fn is_done(&self) -> bool {
        self.status == DownloadStatus::Done
    }
}

/// Cabeçalho de retomada: continua do byte já gravado. Sem nada
/// gravado, nenhum cabeçalho e o download começa do zero.
pub fn range_header(done_bytes: u64) -> Option<String> {
    (done_bytes > 0).then(|| format!("bytes={done_bytes}-"))
}

/// Tamanho total a partir da resposta: com retomada aceita o
/// Content-Range traz o total; sem ele, Content-Length mais o que
/// já estava gravado quando o servidor respondeu parcial.
pub fn total_from_headers(
    status: u16,
    content_length: Option<u64>,
    content_range: Option<&str>,
    already: u64,
) -> u64 {
    if let Some(range) = content_range {
        if let Some(total) = range.rsplit('/').next().and_then(|t| t.trim().parse().ok()) {
            return total;
        }
    }
    match content_length {
        Some(len) if status == 206 => already + len,
        Some(len) => len,
        None => 0,
    }
}

pub fn fmt_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < 3 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retomada_e_progresso() {
        assert_eq!(range_header(0), None);
        assert_eq!(range_header(500).as_deref(), Some("bytes=500-"));
        assert_eq!(
            total_from_headers(206, Some(500), Some("bytes 500-999/1000"), 500),
            1000
        );
        assert_eq!(total_from_headers(206, Some(500), None, 500), 1000);
        assert_eq!(total_from_headers(200, Some(1000), None, 500), 1000);
        let entry = DownloadEntry {
            total_bytes: 1000,
            done_bytes: 250,
            status: DownloadStatus::Paused,
            ..Default::default()
        };
        assert_eq!(entry.progress(), 0.25);
        assert_eq!(fmt_bytes(1536), "1.5 KB");
    }
}
