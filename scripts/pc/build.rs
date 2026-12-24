//! Recursos do executável Windows do RustFin PC: manifesto de
//! controles comuns versão 6, ícone e VERSIONINFO.
//!
//! Sem o manifesto de controles comuns v6 o GPUI nem abre no
//! Windows: ele importa TaskDialogIndirect, que só existe no
//! comctl32 v6, e sem o manifesto o carregador liga o comctl32
//! antigo e o processo morre antes da primeira janela. Lição do
//! protótipo GPUI do Farol e do Perin, reaproveitada aqui.
//!
//! Como integrar, frente do app: copie este build.rs, o
//! manifest.xml e o manifest.rc desta pasta para
//! crates/rustfin-pc/, e o installer/rustfin.ico para
//! crates/rustfin-pc/assets/rustfin.ico. O gpui precisa entrar sem
//! a feature windows-manifest, senão o manifesto dele colide com
//! este no link.exe do MSVC, erro CVT1100 já visto no Perin:
//!   gpui = { version = "0.2", default-features = false, ... }
//! O resto do checklist está em scripts/pc/EMPACOTAMENTO.md.
//!
//! Caminhos: no MSVC o manifesto entra pelo próprio link.exe
//! (/MANIFEST:EMBED com /MANIFESTINPUT) e o rc leva só ícone e
//! VERSIONINFO, porque o link.exe gera o manifesto dele e colide
//! com um MANIFEST 1 vindo do rc. No MinGW o windres compila o
//! manifest.rc inteiro, manifesto, ícone e VERSIONINFO juntos.
//! Manter a versão do manifest.rc igual à do Cargo.toml ao trocar
//! de versão; o caminho MSVC lê a versão do Cargo sozinho.

/// Bloco VERSIONINFO para o rc gerado no caminho MSVC, com a
/// versão vinda do Cargo.toml. Só ASCII, para rc.exe e windres
/// lerem igual. O mesmo bloco, com a versão escrita, fica em
/// manifest.rc para o caminho MinGW.
fn versioninfo_rc() -> String {
    let versao = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".into());
    let mut partes = versao.split('.');
    let maior = partes.next().unwrap_or("1");
    let menor = partes.next().unwrap_or("0");
    let patch = partes.next().unwrap_or("0");
    format!(
        "1 VERSIONINFO\n\
         FILEVERSION {maior},{menor},{patch},0\n\
         PRODUCTVERSION {maior},{menor},{patch},0\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         BLOCK \"StringFileInfo\"\n\
         BEGIN\n\
         BLOCK \"040904b0\"\n\
         BEGIN\n\
         VALUE \"CompanyName\", \"RustFin\"\n\
         VALUE \"FileDescription\", \"RustFin, filmes e series do Jellyfin no PC\"\n\
         VALUE \"FileVersion\", \"{versao}.0\"\n\
         VALUE \"InternalName\", \"RustFin\"\n\
         VALUE \"OriginalFilename\", \"RustFin.exe\"\n\
         VALUE \"ProductName\", \"RustFin\"\n\
         VALUE \"ProductVersion\", \"{versao}.0\"\n\
         END\n\
         END\n\
         BLOCK \"VarFileInfo\"\n\
         BEGIN\n\
         VALUE \"Translation\", 0x409, 1200\n\
         END\n\
         END\n"
    )
}

fn main() {
    println!("cargo:rerun-if-changed=manifest.xml");
    println!("cargo:rerun-if-changed=manifest.rc");
    println!("cargo:rerun-if-changed=assets/rustfin.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icone = std::path::Path::new("assets/rustfin.ico");
    assert!(
        icone.exists(),
        "assets/rustfin.ico nao existe: copie installer/rustfin.ico para \
         crates/rustfin-pc/assets/rustfin.ico, ou gere com \
         scripts/pc/gerar-icone.py"
    );
    let manifesto = std::path::Path::new("manifest.xml");
    assert!(
        manifesto.exists(),
        "manifest.xml nao existe ao lado do Cargo.toml do rustfin-pc: \
         copie de scripts/pc/manifest.xml, sem ele o GPUI nao abre"
    );
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let out_dir = std::path::Path::new(&out);
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let raiz = std::env::current_dir().expect("pasta do crate");
        let manifesto_abs = raiz.join("manifest.xml");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifesto_abs.display()
        );
        let icone_abs = raiz.join("assets").join("rustfin.ico");
        let rc = out_dir.join("recursos.rc");
        std::fs::write(
            &rc,
            format!(
                "1 ICON \"{}\"\n{}",
                icone_abs.display().to_string().replace('\\', "\\\\"),
                versioninfo_rc()
            ),
        )
        .expect("gerar rc com icone e VERSIONINFO");
        let res = format!("{out}/recursos.res");
        let rc_exe = achar_rc().expect("rc.exe nao encontrado para embutir icone e VERSIONINFO");
        let status = std::process::Command::new(&rc_exe)
            .args(["/nologo", &format!("/fo{res}"), &rc.to_string_lossy()])
            .status()
            .expect("rodar o rc.exe");
        assert!(status.success(), "rc.exe falhou ao gerar os recursos");
        println!("cargo:rustc-link-arg={res}");
        return;
    }
    // MinGW: windres compila o manifest.rc inteiro. Se o windres
    // nao existir, cai para o rc.exe do SDK, igual ao Perin.
    let obj = format!("{out}/recursos.o");
    let windres = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64") {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let status = std::process::Command::new(windres)
        .args(["manifest.rc", "-O", "coff", "-o", &obj])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={obj}");
        }
        _ => {
            let res = format!("{out}/recursos.res");
            let rc_exe = achar_rc()
                .expect("windres e rc.exe nao encontrados para embutir manifesto e icone");
            let s = std::process::Command::new(&rc_exe)
                .args(["/nologo", &format!("/fo{res}"), "manifest.rc"])
                .status()
                .expect("rodar o rc.exe");
            assert!(s.success(), "rc.exe falhou ao gerar os recursos");
            println!("cargo:rustc-link-arg={res}");
        }
    }
}

fn achar_rc() -> Option<std::path::PathBuf> {
    if std::process::Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some("rc.exe".into());
    }
    let base = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut candidatos: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(versoes) = std::fs::read_dir(base) {
        for v in versoes.flatten() {
            let p = v.path().join(r"x64\rc.exe");
            if p.exists() {
                candidatos.push(p);
            }
        }
    }
    candidatos.sort();
    candidatos.pop()
}
