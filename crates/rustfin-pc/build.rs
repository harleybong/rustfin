//! Ícone e manifesto do Windows embutidos no executável, para janela,
//! barra de tarefas, bandeja e notificação mostrarem RustFin com o
//! ícone próprio. Fora do Windows não faz nada.

fn main() {
    println!("cargo:rerun-if-changed=assets/rustfin.ico");
    println!("cargo:rerun-if-changed=assets/rustfin.rc");
    println!("cargo:rerun-if-changed=assets/manifest.xml");
    #[cfg(windows)]
    {
        let _ = embed_resource::compile("assets/rustfin.rc", embed_resource::NONE);
    }
}
