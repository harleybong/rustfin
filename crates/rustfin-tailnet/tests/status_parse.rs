use rustfin_tailnet::{route_for, Config, Platform, Route, State, Status, TailnetManager};
use std::path::PathBuf;
use std::time::Duration;

const RUNNING: &str = r#"{
  "protocol": 1,
  "state": "running",
  "enabled": true,
  "hostname": "rustfin-pc",
  "backend_state": "Running",
  "socks5_addr": "127.0.0.1:41001",
  "socks5_user": "tsnet",
  "socks5_password": "segredo/com+simbolos",
  "tailscale_ips": ["100.64.0.10", "fd7a:115c:a1e0::10"],
  "self_dns_name": "rustfin-pc.exemplo.ts.net.",
  "tailnet_name": "exemplo.ts.net",
  "magic_dns_suffix": "exemplo.ts.net",
  "health": [],
  "version": "1.106.7",
  "campo_futuro": {"ignorado": true}
}"#;

const NEEDS_LOGIN: &str = r#"{
  "protocol": 1,
  "state": "needs_login",
  "enabled": true,
  "hostname": "rustfin-android",
  "backend_state": "NeedsLogin",
  "auth_url": "https://login.tailscale.com/a/abc123XYZ",
  "socks5_addr": "127.0.0.1:41002",
  "socks5_user": "tsnet",
  "socks5_password": "segredo"
}"#;

#[test]
fn parse_running_e_rota_tailnet() {
    let status = Status::parse_json(RUNNING).unwrap();
    assert_eq!(status.state, State::Running);
    assert!(status.is_running());
    assert_eq!(status.hostname, "rustfin-pc");
    assert_eq!(
        status.self_dns_name.as_deref(),
        Some("rustfin-pc.exemplo.ts.net")
    );
    assert_eq!(status.tailscale_ips.len(), 2);
    assert_eq!(
        status.socks5_url().as_deref(),
        Some("socks5h://tsnet:segredo%2Fcom%2Bsimbolos@127.0.0.1:41001")
    );
    assert_eq!(
        route_for(true, Some(&status)),
        Route::Tailnet {
            proxy_url: "socks5h://tsnet:segredo%2Fcom%2Bsimbolos@127.0.0.1:41001".to_string()
        }
    );
    // Desligado nos Ajustes volta para o direto mesmo com nó rodando.
    assert_eq!(route_for(false, Some(&status)), Route::Direct);
}

#[test]
fn parse_needs_login_extrai_codigo_e_mantem_direto() {
    let status = Status::parse_json(NEEDS_LOGIN).unwrap();
    assert!(status.needs_login());
    assert_eq!(status.login_code.as_deref(), Some("abc123XYZ"));
    // Login pendente nunca quebra o acesso direto.
    assert_eq!(route_for(true, Some(&status)), Route::Direct);
}

#[test]
fn parse_recusa_socks5_fora_do_loopback() {
    let linha = RUNNING.replace("127.0.0.1:41001", "192.168.0.10:41001");
    assert!(Status::parse_json(&linha).is_err());
}

#[test]
fn parse_estado_desconhecido_vira_direto() {
    let status = Status::parse_json(
        r#"{"state":"estado_novo_do_futuro","enabled":true,"hostname":"rustfin-pc"}"#,
    )
    .unwrap();
    assert_eq!(status.state, State::Unknown);
    assert_eq!(route_for(true, Some(&status)), Route::Direct);
    assert_eq!(route_for(true, None), Route::Direct);
}

#[test]
fn debug_nao_vaza_senha_nem_url_de_login() {
    let status = Status::parse_json(NEEDS_LOGIN).unwrap();
    let texto = format!("{status:?}");
    assert!(!texto.contains("segredo"));
    assert!(!texto.contains("abc123XYZ"));

    let config = Config::new(Platform::Pc, "/tmp/rustfin")
        .with_auth_key(Some("tskey-auth-segredo".to_string()));
    assert!(!format!("{config:?}").contains("tskey-auth-segredo"));
}

#[test]
fn hostnames_por_plataforma_e_validacao() {
    assert_eq!(Platform::Android.hostname(), "rustfin-android");
    assert_eq!(Platform::Pc.hostname(), "rustfin-pc");

    let android = Config::new(Platform::Android, "/data/files");
    assert_eq!(android.hostname, "rustfin-android");
    assert_eq!(android.state_dir, PathBuf::from("/data/files/tailnet"));
    assert!(!android.enabled);
    android.validate().unwrap();

    let mut ruim = Config::new(Platform::Pc, "/tmp/rustfin");
    ruim.hostname = "nome com espaco".to_string();
    assert!(ruim.validate().is_err());
}

#[test]
fn manager_desligado_nao_sobe_processo() {
    // Sidecar inexistente de propósito: desligado nem tenta subir.
    let config = Config::new(Platform::Pc, "/tmp/rustfin-tailnet-teste")
        .with_sidecar_path("/caminho/que/nao/existe/rustfin-tailnet");
    let mut manager = TailnetManager::new(config);
    let status = manager.start().unwrap();
    assert_eq!(status.state, State::Disabled);
    assert_eq!(manager.route(), Route::Direct);
}

#[cfg(unix)]
#[test]
fn manager_conversa_com_sidecar_falso() {
    use std::os::unix::fs::PermissionsExt;

    let base = std::env::temp_dir().join(format!("rustfin-tailnet-teste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let sidecar = base.join("sidecar-falso.sh");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '{}'\nwhile read -r linha; do\n  case \"$linha\" in\n    *shutdown*) exit 0 ;;\n    *status*) printf '%s\\n' '{}' ;;\n  esac\ndone\n",
        RUNNING.replace('\n', " "),
        RUNNING.replace('\n', " ")
    );
    std::fs::write(&sidecar, script).unwrap();
    std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o755)).unwrap();

    let config = Config::new(Platform::Pc, &base)
        .with_enabled(true)
        .with_sidecar_path(&sidecar);
    let mut manager = TailnetManager::new(config);
    manager.start().unwrap();
    let status = manager
        .wait_for(Duration::from_secs(5), |s| s.is_running())
        .unwrap();
    assert_eq!(status.hostname, "rustfin-pc");
    assert!(matches!(manager.route(), Route::Tailnet { .. }));

    // Desligar encerra o sidecar e volta para o direto.
    let status = manager.set_enabled(false).unwrap();
    assert_eq!(status.state, State::Disabled);
    assert_eq!(manager.route(), Route::Direct);

    let _ = std::fs::remove_dir_all(&base);
}
