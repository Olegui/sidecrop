#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(windows)]
mod atualizacao;
#[cfg(windows)]
mod aviso;
mod barra;
#[cfg(windows)]
mod espera;
mod fixado;
mod gravacao;
mod idioma;
#[cfg(windows)]
mod inicializacao;
mod marcas;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod moldura;
#[cfg(windows)]
mod opcoes;
#[cfg(windows)]
mod painel;
mod preferencias;
#[cfg(windows)]
mod residente;
mod selecao;
#[cfg(windows)]
mod sinal;
#[cfg(windows)]
mod som;
#[cfg(windows)]
mod video;

use std::error::Error;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use app::{App, Captura, Destino, janela};
use idioma::t;
use xcap::image::codecs::jpeg::JpegEncoder;
use xcap::image::{DynamicImage, ImageFormat, ImageResult, RgbaImage};

#[cfg(windows)]
pub const CAPTURAR: &str = "--capturar";
#[cfg(windows)]
pub const CAPTURAR_VIDEO: &str = "--capturar-video";
/// Seguido da posição e do tamanho da área, em pixels.
#[cfg(windows)]
pub const GRAVAR: &str = "--gravar";
/// Seguido da versão nova, se houver.
#[cfg(windows)]
pub const OPCOES: &str = "--opcoes";
/// Seguido do tipo e do texto.
#[cfg(windows)]
pub const AVISO: &str = "--aviso";
/// Seguido do lugar, do tamanho e da escala do print, que vem pela entrada padrão.
pub const FIXAR: &str = "--fixar";

fn main() {
    idioma::iniciar();
    // Fora do Windows quem associa a tecla é o próprio sistema (ver README).
    #[cfg(windows)]
    let resultado = match std::env::args().nth(1).as_deref() {
        Some(CAPTURAR) => executar(false, false),
        Some(CAPTURAR_VIDEO) => executar(false, true),
        Some(residente::ESPERAR) => executar(true, false),
        Some(GRAVAR) => area_dos_argumentos().and_then(painel::executar),
        Some(OPCOES) => opcoes::executar(),
        Some(AVISO) => aviso::executar(),
        Some(FIXAR) => fixado::executar(),
        _ => residente::executar(),
    };
    #[cfg(not(windows))]
    let resultado = if std::env::args().nth(1).as_deref() == Some(FIXAR) {
        fixado::executar()
    } else {
        executar(false, false)
    };
    if let Err(e) = resultado {
        erro(&e.to_string());
    }
}

#[cfg(windows)]
fn area_dos_argumentos() -> Result<[i32; 4], Box<dyn Error>> {
    let numeros: Vec<i32> = std::env::args()
        .skip(2)
        .map(|n| n.parse())
        .collect::<Result<_, _>>()?;
    numeros
        .try_into()
        .map_err(|_| "--gravar x y largura altura".into())
}

/// Com `esperar`, prepara tudo escondido e atende um pedido por linha da entrada padrão.
fn executar(esperar: bool, video: bool) -> Result<(), Box<dyn Error>> {
    // Captura antes de abrir janelas, para que elas não apareçam no print.
    let capturas = capturar()?;
    let mut resultado = None;
    eframe::run_native(
        "Sidecrop",
        eframe::NativeOptions {
            viewport: janela(0),
            ..Default::default()
        },
        Box::new(|cc| {
            Ok(Box::new(App::new(
                cc,
                capturas,
                &mut resultado,
                esperar,
                video,
            )?))
        }),
    )?;
    entregar(resultado)
}

pub fn entregar(resultado: Option<(Destino, RgbaImage)>) -> Result<(), Box<dyn Error>> {
    match resultado {
        Some((Destino::Copiar, imagem)) => copiar(imagem),
        Some((Destino::Salvar, imagem)) => {
            salvar(&imagem, None);
            Ok(())
        }
        Some((Destino::Fixar { canto, escala }, imagem)) => fixado::abrir(&imagem, canto, escala),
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
        return Err(t().erro_sem_monitor.into());
    }
    Ok(capturas)
}

/// Recebe o índice porque o monitor do xcap não passa de uma thread para outra.
fn capturar_monitor(i: usize) -> Result<Captura, String> {
    let capturar = || {
        let todos = xcap::Monitor::all()?;
        let m = todos
            .get(i)
            .ok_or_else(|| xcap::XCapError::new(t().erro_monitores))?;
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

/// Com `dona`, a janela de salvar abre por cima dela.
fn salvar(imagem: &RgbaImage, dona: Option<&eframe::Frame>) {
    // Se falhar, pergunta de novo em vez de perder o print.
    let nome = |formato| t().imagem.replace("{}", formato);
    let dialogo = || match dona {
        Some(d) => rfd::FileDialog::new().set_parent(d),
        None => rfd::FileDialog::new(),
    };
    while let Some(caminho) = dialogo()
        .set_title(t().salvar_titulo)
        .add_filter(nome("PNG"), &["png"])
        .add_filter(nome("JPG"), &["jpg", "jpeg"])
        .add_filter(nome("WebP"), &["webp"])
        .set_file_name(format!("print-{}.png", segundos()))
        .save_file()
    {
        match escrever(imagem, &caminho) {
            Ok(()) => return,
            Err(e) => erro(&format!("{} {}\n{e}", t().erro_salvar, caminho.display())),
        }
    }
}

/// No formato da extensão. Só o JPG perde qualidade.
fn escrever(imagem: &RgbaImage, caminho: &Path) -> ImageResult<()> {
    if ImageFormat::from_path(caminho)? != ImageFormat::Jpeg {
        return imagem.save(caminho);
    }
    // O JPG não tem transparência. A qualidade padrão, 75, borra letras.
    let rgb = DynamicImage::from(imagem.clone()).into_rgb8();
    let mut bytes = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 95))?;
    std::fs::write(caminho, bytes)?;
    Ok(())
}

/// Para dar nome aos arquivos sem repetir.
pub fn segundos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn erro(mensagem: &str) {
    #[cfg(windows)]
    aviso::mostrar(aviso::Tipo::Erro, mensagem);
    #[cfg(not(windows))]
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Sidecrop")
        .set_description(mensagem)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use xcap::image::{ImageReader, Rgba};

    #[test]
    fn salva_no_formato_da_extensao() {
        let mut imagem = RgbaImage::from_pixel(64, 48, Rgba([24, 1, 6, 255]));
        for (x, _, p) in imagem.enumerate_pixels_mut() {
            if x >= 32 {
                *p = Rgba([242, 1, 80, 255]);
            }
        }
        let pasta = std::env::temp_dir().join(format!("sidecrop-teste-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        for (nome, formato) in [
            ("a.png", ImageFormat::Png),
            ("a.jpg", ImageFormat::Jpeg),
            ("a.JPEG", ImageFormat::Jpeg),
            ("a.webp", ImageFormat::WebP),
        ] {
            let caminho = pasta.join(nome);
            escrever(&imagem, &caminho).unwrap();
            let lido = ImageReader::open(&caminho)
                .unwrap()
                .with_guessed_format()
                .unwrap();
            assert_eq!(lido.format(), Some(formato), "{nome}");
            let lido = lido.decode().unwrap().into_rgba8();
            assert_eq!(lido.dimensions(), (64, 48), "{nome}");
            let folga = if formato == ImageFormat::Jpeg { 6 } else { 0 };
            // Longe da divisa, onde o JPG mistura as cores.
            for x in [8, 56] {
                let (a, b) = (lido.get_pixel(x, 24), imagem.get_pixel(x, 24));
                assert!(
                    a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= folga),
                    "{nome}: {a:?}"
                );
            }
        }
        assert!(escrever(&imagem, &pasta.join("sem-extensao")).is_err());
        std::fs::remove_dir_all(pasta).unwrap();
    }
}
