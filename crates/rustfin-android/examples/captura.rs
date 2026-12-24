//! Auditoria visual: renderiza a tela real com o renderizador de
//! software e grava um PPM, sem precisar de janela nem de aparelho.
//! Uso: RUSTFIN_LANG=pt captura saida.ppm 432 960

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

struct PlataformaCaptura {
    janela: Rc<RefCell<Option<Rc<MinimalSoftwareWindow>>>>,
}

impl Platform for PlataformaCaptura {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let janela = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        *self.janela.borrow_mut() = Some(janela.clone());
        Ok(janela)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let saida = args.get(1).cloned().unwrap_or_else(|| "captura.ppm".into());
    let largura: u32 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(432);
    let altura: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(960);

    let guardada = Rc::new(RefCell::new(None));
    let plataforma = PlataformaCaptura {
        janela: guardada.clone(),
    };
    slint::platform::set_platform(Box::new(plataforma)).expect("plataforma de captura");

    let app = rustfin_android::build_app().expect("montar a tela");
    app.window().set_size(PhysicalSize::new(largura, altura));
    app.show().expect("mostrar a tela");
    slint::platform::update_timers_and_animations();

    let janela = guardada.borrow().clone().expect("janela de captura");
    janela.window().request_redraw();
    let mut buffer = vec![Rgb8Pixel::default(); (largura * altura) as usize];
    janela.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, largura as usize);
    });

    let mut arquivo = std::fs::File::create(&saida).expect("criar a captura");
    write!(arquivo, "P6\n{largura} {altura}\n255\n").unwrap();
    for pixel in &buffer {
        arquivo.write_all(&[pixel.r, pixel.g, pixel.b]).unwrap();
    }
    println!("captura gravada em {saida} ({largura}x{altura})");
}
