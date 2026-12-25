#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod barra;
mod gravacao;
#[cfg(windows)]
mod inicializacao;
mod marcas;
mod preferencias;
#[cfg(windows)]
mod residente;
mod selecao;

use std::error::Error;
use std::time::{SystemTime, UNIX_EPOCH};

use app::{App, Captura, Destino, janela};
use xcap::image::RgbaImage;

fn main() {
    // Fora do Windows quem associa a tecla é o próprio sistema (ver README).
    #[cfg(windows)]
    let resultado = if std::env::args().any(|a| a == "--capturar") {
        executar()
    } else {
        residente::executar()
    };
    #[cfg(not(windows))]
    let resultado = executar();
    if let Err(e) = resultado {
        erro(&e.to_string());
    }
}

fn executar() -> Result<(), Box<dyn Error>> {
    // Captura antes de abrir janelas, para que elas não apareçam no print.
    let capturas = capturar()?;
    let mut resultado = None;
    eframe::run_native(
        "Sidecrop",
        eframe::NativeOptions {
            viewport: janela(0),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc, capturas, &mut resultado)?))),
    )?;
    match resultado {
        Some((Destino::Copiar, imagem)) => copiar(imagem),
        Some((Destino::Salvar, imagem)) => {
            salvar(&imagem);
            Ok(())
        }
        None => Ok(()),
    }
}

fn capturar() -> Result<Vec<Captura>, Box<dyn Error>> {
    let mut capturas = Vec::new();
    for m in xcap::Monitor::all()? {
        capturas.push(Captura {
            x: m.x()?,
            y: m.y()?,
            imagem: m.capture_image()?,
        });
    }
    if capturas.is_empty() {
        return Err("Nenhum monitor encontrado.".into());
    }
    Ok(capturas)
}

fn copiar(imagem: RgbaImage) -> Result<(), Box<dyn Error>> {
    let (largura, altura) = imagem.dimensions();
    let dados = arboard::ImageData {
        width: largura as usize,
        height: altura as usize,
        bytes: imagem.into_raw().into(),
    };
    let mut area = arboard::Clipboard::new()?;
    let set = area.set();
    // No Linux o conteúdo some com o processo: ele espera até outro programa copiar algo.
    #[cfg(target_os = "linux")]
    let set = arboard::SetExtLinux::wait(set);
    set.image(dados)?;
    Ok(())
}

fn salvar(imagem: &RgbaImage) {
    let segundos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Se falhar, pergunta de novo em vez de perder o print.
    while let Some(caminho) = rfd::FileDialog::new()
        .set_title("Salvar print")
        .add_filter("Imagem PNG", &["png"])
        .set_file_name(format!("print-{segundos}.png"))
        .save_file()
    {
        match imagem.save(&caminho) {
            Ok(()) => return,
            Err(e) => erro(&format!(
                "Não foi possível salvar em {}.\n{e}",
                caminho.display()
            )),
        }
    }
}

fn erro(mensagem: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Sidecrop")
        .set_description(mensagem)
        .show();
}
