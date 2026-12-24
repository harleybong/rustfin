//! Recursos do executável Windows: manifesto de controles comuns
//! versão 6, sem o qual o GPUI nem abre (TaskDialogIndirect só
//! existe no comctl32 v6), e o ícone do RustFin.
//!
//! O alvo é conferido por CARGO_CFG_TARGET_OS, nunca por
//! #[cfg(windows)], que olha o sistema que compila: na compilação
//! cruzada com MinGW a partir do Linux o cfg antigo desligava tudo
//! e o executável saía sem recurso nenhum, erro visto no PC real
//! em 2026-12-24. Caminho provado do Perin: MinGW embute pelo
//! windres com o rustfin.rc, MSVC embute o manifesto pelo próprio
//! link.exe e o rc leva só o ícone, para não colidir com o
//! manifesto que o link.exe gera.

fn main() {
    println!("cargo:rerun-if-changed=assets/rustfin.ico");
    println!("cargo:rerun-if-changed=assets/rustfin.rc");
    println!("cargo:rerun-if-changed=assets/manifest.xml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    let raiz = std::env::current_dir().expect("pasta do crate");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifesto = raiz.join("assets").join("manifest.xml");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg=/MANIFESTINPUT:{}",
            manifesto.display()
        );
        let icone = raiz.join("assets").join("rustfin.ico");
        let rc_icon = std::path::Path::new(&out).join("icone.rc");
        std::fs::write(
            &rc_icon,
            format!(
                "1 ICON \"{}\"\n",
                icone.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("gerar rc só com ícone");
        let res = format!("{out}/recursos.res");
        let rc = achar_rc().expect("rc.exe não encontrado para embutir o ícone");
        let s = std::process::Command::new(&rc)
            .args(["/nologo", &format!("/fo{res}"), &rc_icon.to_string_lossy()])
            .status()
            .expect("rodar o rc.exe");
        assert!(s.success(), "rc.exe falhou ao gerar os recursos");
        println!("cargo:rustc-link-arg={res}");
        return;
    }
    let obj = format!("{out}/recursos.o");
    let windres = if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64") {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let rc = raiz.join("assets").join("rustfin.rc");
    let status = std::process::Command::new(windres)
        .current_dir(raiz.join("assets"))
        .args([&rc.to_string_lossy(), "-O", "coff", "-o", &obj])
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg={obj}");
        }
        outro => {
            panic!("windres falhou ao embutir manifesto e ícone: {outro:?}");
        }
    }
}

fn achar_rc() -> Option<std::path::PathBuf> {
    if std::process::Command::new("rc.exe")
        .arg("/?")
        .output()
        .is_ok()
    {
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
