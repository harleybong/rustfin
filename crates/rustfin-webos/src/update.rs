//! Checagem de atualização nas releases do GitHub. Só informa a
//! versão nova e o endereço de download: quem instala na TV é o
//! empacotamento webOS, nunca este serviço por conta própria.

pub const REPO: &str = "harleybong/rustfin";

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split('.')
            .map(|p| {
                p.trim()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    parse(candidate) > parse(current)
}

/// Lê a resposta da API do GitHub e monta o JSON local. Prefere o
/// asset do webOS, depois qualquer pacote arm, e por fim a página
/// da release, para a interface sempre ter um endereço de download
/// quando há versão nova.
pub fn parse_release(json: &serde_json::Value, current: &str) -> serde_json::Value {
    let tag = json["tag_name"].as_str().unwrap_or("").to_string();
    let release_url = json["html_url"].as_str().unwrap_or("").to_string();
    let mut chosen: Option<(String, String, u64)> = None;
    let mut fallback: Option<(String, String, u64)> = None;
    if let Some(assets) = json["assets"].as_array() {
        for asset in assets {
            let name = asset["name"].as_str().unwrap_or("").to_string();
            let url = asset["browser_download_url"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let size = asset["size"].as_u64().unwrap_or(0);
            if name.is_empty() || url.is_empty() {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if lower.contains("webos") || lower.ends_with(".ipk") {
                chosen = Some((name, url, size));
                break;
            }
            if fallback.is_none() && (lower.contains("arm") || lower.contains("tv")) {
                fallback = Some((name, url, size));
            }
        }
    }
    let (asset_name, download_url, asset_size) = match chosen.or(fallback) {
        Some((name, url, size)) => (name, url, size),
        None => (String::new(), release_url.clone(), 0),
    };
    serde_json::json!({
        "current_version": current,
        "latest_version": tag.trim_start_matches('v'),
        "update_available": !tag.is_empty() && is_newer(&tag, current),
        "asset_name": asset_name,
        "asset_size": asset_size,
        "download_url": download_url,
        "release_url": release_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versoes() {
        assert!(is_newer("v1.1.0", "1.0.0"));
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("v0.9.9", "1.0.0"));
    }

    #[test]
    fn escolhe_asset_webos_e_monta_download() {
        let json = serde_json::json!({
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/harleybong/rustfin/releases/tag/v1.2.0",
            "assets": [
                { "name": "rustfin-android.apk", "browser_download_url": "https://exemplo/apk", "size": 10 },
                { "name": "rustfin-webos.ipk", "browser_download_url": "https://exemplo/ipk", "size": 20 }
            ]
        });
        let out = parse_release(&json, "1.0.0");
        assert_eq!(out["update_available"], true);
        assert_eq!(out["latest_version"], "1.2.0");
        assert_eq!(out["asset_name"], "rustfin-webos.ipk");
        assert_eq!(out["download_url"], "https://exemplo/ipk");
    }

    #[test]
    fn sem_asset_webos_cai_na_pagina_da_release() {
        let json = serde_json::json!({
            "tag_name": "v1.0.0",
            "html_url": "https://github.com/harleybong/rustfin/releases/tag/v1.0.0",
            "assets": []
        });
        let out = parse_release(&json, "1.0.0");
        assert_eq!(out["update_available"], false);
        assert_eq!(
            out["download_url"],
            "https://github.com/harleybong/rustfin/releases/tag/v1.0.0"
        );
    }
}
