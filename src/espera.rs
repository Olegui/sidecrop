//! Captura em espera (só no Windows): o processo fica escondido com a placa de vídeo, as janelas e as
//! fontes prontas, e o PrintScreen só atualiza a imagem e mostra tudo.

use std::io::stdin;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use eframe::egui::{Context, ViewportCommand, ViewportId};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, EnumThreadWindows, GetCursorPos, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, HWND_TOPMOST, SW_HIDE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow,
};
use windows_sys::core::{BOOL, PCWSTR, w};

use crate::app::{Captura, TITULO};
use crate::sinal::Sinal;

/// Linha que pede a seleção de uma área para vídeo; qualquer outra pede um print.
pub const VIDEO: &str = "video";

/// Existe do pedido até o print ser copiado, salvo ou cancelado.
pub const OCUPADA: PCWSTR = w!("Sidecrop.capturando");

type Ocupado = Arc<Mutex<Option<Sinal>>>;

pub struct Espera {
    /// As imagens e se o pedido é para gravar um vídeo.
    capturas: Receiver<(Vec<Captura>, bool)>,
    ocupado: Ocupado,
    thread: u32,
}

impl Espera {
    /// Esconde as janelas já aquecidas e passa a atender cada linha da entrada padrão.
    /// `lugares` é o de cada monitor, como em `Captura::lugar`.
    pub fn iniciar(ctx: Context, lugares: Vec<[i64; 4]>) -> Self {
        // SAFETY: só lê o número da thread atual.
        let thread = unsafe { GetCurrentThreadId() };
        let (enviar, capturas) = channel();
        let ocupado = Ocupado::default();
        let espera = Self {
            capturas,
            ocupado: ocupado.clone(),
            thread,
        };
        espera.esconder();
        std::thread::spawn(move || {
            loop {
                let mut linha = String::new();
                if !matches!(stdin().read_line(&mut linha), Ok(n) if n > 0) {
                    break;
                }
                let video = linha.trim_end() == VIDEO;
                {
                    let mut o = travar(&ocupado);
                    if o.is_some() {
                        continue;
                    }
                    *o = Some(Sinal::novo(OCUPADA));
                }
                let novas = match crate::capturar() {
                    Ok(c) => c,
                    Err(e) => {
                        crate::erro(&e.to_string());
                        *travar(&ocupado) = None;
                        continue;
                    }
                };
                if !mesmos_lugares(&novas, &lugares) {
                    recomecar_do_zero(video);
                }
                // O eframe atrasa em 100 ms os quadros de janelas ocultas; estas já estão visíveis
                // para ele, e só para ele.
                if !mostrar(thread) {
                    // Com um menu aberto, por exemplo, o Windows nega o foco; o winit sabe forçar.
                    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                }
                if enviar.send((novas, video)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            // O residente fechou; um print aberto ou sendo salvo ainda termina.
            while travar(&ocupado).is_some() {
                std::thread::sleep(Duration::from_millis(100));
            }
            std::process::exit(0);
        });
        espera
    }

    pub fn nova_captura(&self) -> Option<(Vec<Captura>, bool)> {
        self.capturas.try_recv().ok()
    }

    pub fn esconder(&self) {
        encobrir(true);
        for j in janelas(self.thread) {
            // SAFETY: a janela é desta thread.
            unsafe { ShowWindow(j, SW_HIDE) };
        }
    }

    /// O print anterior terminou; o próximo pedido já pode ser atendido.
    pub fn liberar(&self) {
        *travar(&self.ocupado) = None;
    }
}

fn travar(ocupado: &Ocupado) -> MutexGuard<'_, Option<Sinal>> {
    ocupado.lock().unwrap_or_else(|e| e.into_inner())
}

fn mesmos_lugares(capturas: &[Captura], lugares: &[[i64; 4]]) -> bool {
    capturas.len() == lugares.len() && capturas.iter().all(|c| lugares.contains(&c.lugar()))
}

/// Os monitores mudaram e estas janelas não servem mais: atende em outro processo e sai. O residente
/// deixa um novo em espera no próximo pedido.
fn recomecar_do_zero(video: bool) -> ! {
    // SAFETY: só repassa a permissão de vir para a frente, dada pelo residente.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let modo = if video {
        crate::CAPTURAR_VIDEO
    } else {
        crate::CAPTURAR
    };
    let r = std::env::current_exe()
        .and_then(|exe| Command::new(exe).arg(modo).spawn())
        .and_then(|mut p| p.wait());
    if let Err(e) = r {
        crate::erro(&e.to_string());
    }
    std::process::exit(0);
}

/// Mostra as janelas ainda encobertas e dá o teclado à do monitor em que está o mouse.
/// Devolve se conseguiu dar o teclado.
fn mostrar(thread: u32) -> bool {
    let todas = janelas(thread);
    let mut mouse = POINT::default();
    // SAFETY: as janelas vivem tanto quanto o processo, e os ponteiros são de variáveis locais.
    unsafe {
        GetCursorPos(&mut mouse);
        for &j in &todas {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
            SetWindowPos(j, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        let com_mouse = todas.iter().find(|&&j| {
            let mut r = RECT::default();
            GetWindowRect(j, &mut r);
            (r.left..r.right).contains(&mouse.x) && (r.top..r.bottom).contains(&mouse.y)
        });
        com_mouse
            .or(todas.first())
            .is_some_and(|&j| SetForegroundWindow(j) != 0)
    }
}

/// Uma janela encoberta é desenhada normalmente, mas não aparece na tela.
pub fn encobrir(sim: bool) {
    // SAFETY: só lê o número da thread atual.
    for j in janelas(unsafe { GetCurrentThreadId() }) {
        let valor = BOOL::from(sim);
        // SAFETY: o atributo é um BOOL, e `valor` vive até o fim da chamada.
        unsafe {
            DwmSetWindowAttribute(
                j,
                DWMWA_CLOAK as u32,
                (&raw const valor).cast(),
                size_of::<BOOL>() as u32,
            )
        };
    }
}

/// As janelas de captura; a thread também tem outras, internas, que não podem ser mostradas.
fn janelas(thread: u32) -> Vec<HWND> {
    unsafe extern "system" fn juntar(j: HWND, lista: LPARAM) -> BOOL {
        let mut texto = [0u16; TITULO.len() + 1];
        // SAFETY: `lista` é o Vec abaixo, vivo durante a enumeração, e `texto` tem o tamanho informado.
        unsafe {
            let n = GetWindowTextW(j, texto.as_mut_ptr(), texto.len() as i32) as usize;
            if GetWindowTextLengthW(j) as usize == n
                && TITULO.encode_utf16().eq(texto[..n].iter().copied())
            {
                (*(lista as *mut Vec<HWND>)).push(j);
            }
        }
        1
    }
    let mut lista: Vec<HWND> = Vec::new();
    // SAFETY: `juntar` recebe o ponteiro de `lista`, que só é usado durante a chamada.
    unsafe { EnumThreadWindows(thread, Some(juntar), &raw mut lista as LPARAM) };
    lista
}
