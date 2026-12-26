#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod barra;
#[cfg(windows)]
mod espera;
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
    let resultado = match std::env::args().nth(1).as_deref() {
        Some("--capturar") => executar(false),
        Some(residente::ESPERAR) => executar(true),
        _ => residente::executar(),
    };
    #[cfg(not(windows))]
    let resultado = executar(false);
    if let Err(e) = resultado {
        erro(&e.to_string());
    }
}

/// Com `esperar`, prepara tudo escondido e atende um pedido por linha da entrada padrão.
fn executar(esperar: bool) -> Result<(), Box<dyn Error>> {
    // Captura antes de abrir janelas, para que elas não apareçam no print.
    let capturas = capturar()?;
    let mut resultado = None;
    eframe::run_native(
        "Sidecrop",
        eframe::NativeOptions {
            viewport: janela(0),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc, capturas, &mut resultado, esperar)?))),
    )?;
    entregar(resultado)
}

pub fn entregar(resultado: Option<(Destino, RgbaImage)>) -> Result<(), Box<dyn Error>> {
    match resultado {
        Some((Destino::Copiar, imagem)) => copiar(imagem),
        Some((Destino::Salvar, imagem)) => {
            salvar(&imagem);
            Ok(())
        }
        None => Ok(()),
    }
}

pub fn capturar() -> Result<Vec<Captura>, Box<dyn Error>> {
    let total = xcap::Monitor::all()?.len();
    let capturas: Vec<_> = if cfg!(windows) {
        // Ao mesmo tempo, para demorar o mesmo que um monitor só.
        std::thread::scope(|s| {
            let threads: Vec<_> = (0..total)
                .map(|i| s.spawn(move || capturar_monitor(i)))
                .collect();
            threads
                .into_iter()
                .map(|t| t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect::<Result<_, _>>()
        })?
    } else {
        (0..total).map(capturar_monitor).collect::<Result<_, _>>()?
    };
    if capturas.is_empty() {
        return Err("Nenhum monitor encontrado.".into());
    }
    Ok(capturas)
}

/// Recebe o índice porque o monitor do xcap não passa de uma thread para outra.
fn capturar_monitor(i: usize) -> Result<Captura, String> {
    let capturar = || {
        let todos = xcap::Monitor::all()?;
        let m = todos
            .get(i)
            .ok_or_else(|| xcap::XCapError::new("Os monitores mudaram durante a captura."))?;
        Ok(Captura {
            x: m.x()?,
            y: m.y()?,
            imagem: m.capture_image()?,
        })
    };
    capturar().map_err(|e: xcap::XCapError| e.to_string())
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

pub fn erro(mensagem: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Sidecrop")
        .set_description(mensagem)
        .show();
}
