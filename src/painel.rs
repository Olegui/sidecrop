//! O que fica na tela durante a gravação de um vídeo: o contorno da área e a barra com o tempo e o botão
//! de parar. São janelas simples do Windows, fora de qualquer captura; a barra é pintada sem placa de vídeo.

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect, Vec2, pos2, vec2};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    SIZE, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CombineRgn,
    CreateCompatibleDC, CreateDIBSection, CreateRectRgn, CreateSolidBrush, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, RGN_DIFF, SelectObject, SetWindowRgn,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};
use xcap::image::{Rgba, RgbaImage};

use crate::idioma::t;
use crate::marcas::CORES;
use crate::{barra, gravacao, preferencias, selecao, video};

/// Existe enquanto há uma gravação; sinalizado, ela termina.
pub const EVENTO: PCWSTR = w!("Sidecrop.gravando");

/// Depois deste tempo sem o mouse, a barra fica mais discreta.
const DESCANSO: Duration = Duration::from_secs(2);
const TRANSICAO: Duration = Duration::from_millis(600);
/// De 0 a 255.
const DISCRETA: u8 = 165;

static PARAR: AtomicBool = AtomicBool::new(false);
static TERMINOU: AtomicBool = AtomicBool::new(false);
static INICIO: OnceLock<Instant> = OnceLock::new();

thread_local! {
    /// O que o mouse fez na barra, em pixels dela, desde a última pintura.
    static MOUSE: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    /// O botão, em pixels da barra; pelo resto dela dá para arrastar.
    static BOTAO: Cell<Rect> = const { Cell::new(Rect::NOTHING) };
    static SOB_O_MOUSE: Cell<bool> = const { Cell::new(false) };
    /// Durante um arraste, a distância do canto da barra ao mouse.
    static ARRASTE: Cell<Option<Vec2>> = const { Cell::new(None) };
}

/// Encerra a gravação em andamento; devolve se havia uma.
pub fn parar() -> bool {
    // SAFETY: o identificador é fechado logo depois de usado.
    unsafe {
        let evento = OpenEventW(EVENT_MODIFY_STATE, 0, EVENTO);
        if evento.is_null() {
            return false;
        }
        SetEvent(evento);
        CloseHandle(evento);
    }
    true
}

/// Grava `[x, y, largura, altura]`, em pixels da área de trabalho, até alguém mandar parar.
pub fn executar(area: [i32; 4]) -> Result<(), Box<dyn Error>> {
    // SAFETY: o nome é estático, e o erro é lido logo em seguida.
    let evento = unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let evento = CreateEventW(null(), 1, 0, EVENTO);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        evento
    };
    let tela = video::monitor_em([area[0], area[1]])?.1;
    let area = video::ajustar(area, tela);
    let caminho = pasta()?.join(format!("video-{}.mp4", crate::segundos()));
    let barra = Barra::nova(em_rect(area), em_rect(tela))?;
    let contorno = contorno(area, tela)?;

    let destino = caminho.clone();
    let com_som = preferencias::ligada(preferencias::SOM);
    let gravador = std::thread::spawn(move || {
        let r = video::gravar(area, &destino, &PARAR, &INICIO, com_som);
        TERMINOU.store(true, Ordering::Release);
        r
    });
    esperar(evento, barra, contorno);
    let gravado = gravador
        .join()
        .unwrap_or_else(|p| std::panic::resume_unwind(p));
    if INICIO.get().is_none() {
        // Nem começou: não deixa um arquivo vazio para trás.
        let _ = std::fs::remove_file(&caminho);
    } else {
        Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", caminho.display()))
            .spawn()?;
    }
    gravado.map_err(|e| format!("{}\n{e}", t().erro_gravar).into())
}

/// Atende as janelas até o arquivo ficar pronto.
fn esperar(evento: HANDLE, mut barra: Barra, contorno: HWND) {
    let mut msg = MSG::default();
    let mut segundo = None;
    // SAFETY: as janelas são desta thread, e `msg` vive durante todo o laço.
    unsafe {
        SetTimer(barra.janela, 1, 100, None);
        while !TERMINOU.load(Ordering::Acquire) && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
            if WaitForSingleObject(evento, 0) == WAIT_OBJECT_0 {
                PARAR.store(true, Ordering::Relaxed);
            }
            let agora = INICIO.get().map_or(0, |i| i.elapsed().as_secs());
            let mouse = MOUSE.take();
            if barra.esmaecer() || segundo != Some(agora) || !mouse.is_empty() {
                segundo = Some(agora);
                if barra.pintar(agora, mouse) {
                    PARAR.store(true, Ordering::Relaxed);
                }
            }
            if PARAR.load(Ordering::Relaxed) {
                ShowWindow(barra.janela, SW_HIDE);
                ShowWindow(contorno, SW_HIDE);
            }
        }
    }
}

struct Barra {
    janela: HWND,
    ctx: Context,
    tamanho: Vec2,
    /// Pixels por ponto.
    escala: f32,
    /// Última vez com o mouse em cima.
    uso: Instant,
    opacidade: u8,
}

impl Barra {
    fn nova(area: Rect, tela: Rect) -> Result<Self, Box<dyn Error>> {
        let janela = janela(w!("Sidecrop.barra"), WS_EX_LAYERED, area, null_mut())?;
        let ctx = Context::default();
        ctx.set_fonts(barra::fontes());
        let mut barra = Self {
            janela,
            ctx,
            tamanho: Vec2::ZERO,
            // SAFETY: a janela acabou de ser criada, já no monitor da área.
            escala: unsafe { GetDpiForWindow(janela) } as f32 / 96.0,
            uso: Instant::now(),
            opacidade: 255,
        };
        // As fontes só existem dentro de um quadro; este também deixa o botão no lugar.
        barra.pintar(0, Vec::new());
        let t = (barra.tamanho * barra.escala).ceil();
        let lugar = selecao::lugar_da_barra(area, tela, t)
            .unwrap_or_else(|| selecao::barra_dentro(area, tela, t));
        // SAFETY: a janela é desta thread.
        unsafe {
            SetWindowPos(
                janela,
                HWND_TOPMOST,
                lugar.min.x as i32,
                lugar.min.y as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        Ok(barra)
    }

    /// Atualiza a opacidade e devolve se ela mudou.
    fn esmaecer(&mut self) -> bool {
        if SOB_O_MOUSE.get() {
            self.uso = Instant::now();
        }
        let antes = std::mem::replace(&mut self.opacidade, opacidade(self.uso.elapsed()));
        if antes == self.opacidade {
            return false;
        }
        let parada = matches!(self.opacidade, DISCRETA | 255);
        // SAFETY: só troca o intervalo do temporizador desta janela.
        unsafe { SetTimer(self.janela, 1, if parada { 100 } else { 16 }, None) };
        true
    }

    /// Devolve se o botão de parar foi clicado.
    fn pintar(&mut self, segundos: u64, mouse: Vec<Event>) -> bool {
        // Muda se a barra foi arrastada para um monitor com outra escala.
        // SAFETY: a janela é desta thread.
        self.escala = unsafe { GetDpiForWindow(self.janela) } as f32 / 96.0;
        let mut entrada = RawInput {
            events: mouse,
            ..Default::default()
        };
        for v in entrada.viewports.values_mut() {
            v.native_pixels_per_point = Some(self.escala);
        }
        let tempo = format!("{:02}:{:02}", segundos / 60, segundos % 60);
        let mut botao = None;
        let mut saida = self.ctx.run_ui(entrada, |ui| {
            self.tamanho = barra::tamanho_da_gravacao(ui.ctx());
            let lugar = Rect::from_min_size(pos2(0.0, 0.0), self.tamanho);
            botao = Some(barra::gravacao(ui, lugar, &tempo));
        });
        saida.textures_delta.clear();
        let t = (self.tamanho * self.escala).ceil();
        let mut imagem = RgbaImage::from_pixel(t.x as u32, t.y as u32, Rgba([0; 4]));
        gravacao::pintar(
            &self.ctx,
            saida.shapes,
            Vec2::ZERO,
            self.escala,
            &mut imagem,
        );
        mostrar(self.janela, imagem, self.opacidade);
        let Some(botao) = botao else { return false };
        BOTAO.set(botao.rect * self.escala);
        botao.clicked()
    }
}

/// Troca o conteúdo da janela pela imagem, com transparência.
fn mostrar(janela: HWND, imagem: RgbaImage, opacidade: u8) {
    let (largura, altura) = (imagem.width() as i32, imagem.height() as i32);
    let mut pixels = imagem.into_raw();
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: largura,
            // Negativa: a primeira linha é a de cima.
            biHeight: -altura,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mistura = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: opacidade,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: o bitmap tem exatamente o tamanho de `pixels`, e tudo que é criado aqui é liberado aqui.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut dados = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut dados, null_mut(), 0);
        if !bitmap.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), dados.cast(), pixels.len());
            let antigo = SelectObject(dc, bitmap);
            UpdateLayeredWindow(
                janela,
                null_mut(),
                null(),
                &SIZE {
                    cx: largura,
                    cy: altura,
                },
                dc,
                &POINT { x: 0, y: 0 },
                0,
                &mistura,
                ULW_ALPHA,
            );
            SelectObject(dc, antigo);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
    }
}

/// Uma moldura oca por fora da área; o que passar do monitor não aparece no vizinho.
fn contorno(area: [i32; 4], tela: [i32; 4]) -> Result<HWND, Box<dyn Error>> {
    let traco = 2.0;
    let area = em_rect(area);
    let fora = area.expand(traco).intersect(em_rect(tela));
    let [r, g, b, _] = CORES[0].to_array().map(u32::from);
    // SAFETY: o pincel e a região passam a ser do Windows, e a janela é desta thread.
    unsafe {
        let pincel = CreateSolidBrush(r | g << 8 | b << 16);
        let janela = janela(
            w!("Sidecrop.contorno"),
            WS_EX_LAYERED | WS_EX_TRANSPARENT,
            fora,
            pincel,
        )?;
        SetLayeredWindowAttributes(janela, 0, 255, LWA_ALPHA);
        let regiao = |r: Rect| {
            let r = r.translate(-fora.min.to_vec2());
            CreateRectRgn(
                r.min.x as i32,
                r.min.y as i32,
                r.max.x as i32,
                r.max.y as i32,
            )
        };
        let (moldura, miolo) = (regiao(fora), regiao(area));
        CombineRgn(moldura, moldura, miolo, RGN_DIFF);
        DeleteObject(miolo);
        SetWindowRgn(janela, moldura, 1);
        ShowWindow(janela, SW_SHOWNOACTIVATE);
        Ok(janela)
    }
}

/// Uma janela sem borda, por cima de tudo, que não rouba o foco nem sai em capturas.
fn janela(
    classe: PCWSTR,
    estilo: WINDOW_EX_STYLE,
    lugar: Rect,
    fundo: windows_sys::Win32::Graphics::Gdi::HBRUSH,
) -> Result<HWND, Box<dyn Error>> {
    // SAFETY: os nomes são estáticos, e `receber` segue o contrato de uma WNDPROC.
    unsafe {
        let programa = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(receber),
            hInstance: programa,
            hbrBackground: fundo,
            lpszClassName: classe,
            ..Default::default()
        });
        let janela = CreateWindowExW(
            estilo | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            classe,
            w!("Sidecrop"),
            WS_POPUP,
            lugar.min.x as i32,
            lugar.min.y as i32,
            lugar.width() as i32,
            lugar.height() as i32,
            null_mut(),
            null_mut(),
            programa,
            null(),
        );
        if janela.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        // Falha antes do Windows 10 2004; lá, a barra aparece no vídeo se ficar por cima da área.
        SetWindowDisplayAffinity(janela, WDA_EXCLUDEFROMCAPTURE);
        Ok(janela)
    }
}

unsafe extern "system" fn receber(janela: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let ponto = pos2(f32::from(l as i16), f32::from((l >> 16) as i16));
    let escala = || {
        // SAFETY: a janela que recebe a mensagem existe.
        unsafe { GetDpiForWindow(janela) as f32 / 96.0 }
    };
    let clique = |pressed| Event::PointerButton {
        pos: ponto / escala(),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let evento = match msg {
        WM_MOUSEMOVE => {
            if let Some(distancia) = ARRASTE.get() {
                arrastar(janela, distancia);
                return 0;
            }
            SOB_O_MOUSE.set(true);
            usar_cursor(if barra::na_alca(ponto.x / escala()) {
                IDC_SIZEALL
            } else {
                IDC_ARROW
            });
            let mut aviso = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: janela,
                dwHoverTime: 0,
            };
            // SAFETY: `aviso` é local e traz o próprio tamanho.
            unsafe { TrackMouseEvent(&mut aviso) };
            Event::PointerMoved(ponto / escala())
        }
        windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
            SOB_O_MOUSE.set(false);
            Event::PointerGone
        }
        WM_LBUTTONDOWN => {
            // SAFETY: a janela é desta thread; assim o mouse continua nela mesmo que saia de cima.
            unsafe { SetCapture(janela) };
            if !BOTAO.get().contains(ponto) {
                ARRASTE.set(Some(ponto.to_vec2()));
                usar_cursor(IDC_SIZEALL);
                return 0;
            }
            clique(true)
        }
        WM_LBUTTONUP => {
            let arrastava = ARRASTE.take().is_some();
            // SAFETY: só devolve o mouse.
            unsafe { ReleaseCapture() };
            if arrastava {
                return 0;
            }
            clique(false)
        }
        WM_CAPTURECHANGED => {
            ARRASTE.set(None);
            return 0;
        }
        WM_CLOSE => {
            PARAR.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_ENDSESSION if w != 0 => {
            // O Windows está desligando e encerra o processo quando isto volta: antes, fecha o arquivo.
            PARAR.store(true, Ordering::Relaxed);
            let limite = Instant::now() + Duration::from_secs(4);
            while !TERMINOU.load(Ordering::Acquire) && Instant::now() < limite {
                std::thread::sleep(Duration::from_millis(20));
            }
            return 0;
        }
        // SAFETY: repassa a mensagem como veio.
        _ => return unsafe { DefWindowProcW(janela, msg, w, l) },
    };
    MOUSE.with_borrow_mut(|m| m.push(evento));
    0
}

fn usar_cursor(cursor: PCWSTR) {
    // SAFETY: os cursores são do sistema.
    unsafe { SetCursor(LoadCursorW(null_mut(), cursor)) };
}

/// Leva a barra com o mouse, sem sair do monitor em que ele está.
fn arrastar(janela: HWND, distancia: Vec2) {
    let (mut mouse, mut r) = (POINT::default(), RECT::default());
    // SAFETY: a janela existe, e os ponteiros são locais.
    unsafe {
        GetCursorPos(&mut mouse);
        GetWindowRect(janela, &mut r);
    }
    let Ok((_, tela)) = video::monitor_em([mouse.x, mouse.y]) else {
        return;
    };
    let tamanho = vec2((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let canto = pos2(mouse.x as f32, mouse.y as f32) - distancia;
    let lugar = selecao::mover(
        Rect::from_min_size(canto, tamanho),
        Vec2::ZERO,
        em_rect(tela),
    );
    // SAFETY: a janela é desta thread.
    unsafe {
        SetWindowPos(
            janela,
            null_mut(),
            lugar.min.x as i32,
            lugar.min.y as i32,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// A opacidade da barra depois desse tempo sem o mouse.
fn opacidade(sem_uso: Duration) -> u8 {
    let andou = sem_uso.saturating_sub(DESCANSO).as_secs_f32() / TRANSICAO.as_secs_f32();
    255 - (f32::from(255 - DISCRETA) * andou.min(1.0)).round() as u8
}

/// `Vídeos\Sidecrop`, onde quer que o usuário tenha posto a pasta Vídeos.
fn pasta() -> Result<PathBuf, Box<dyn Error>> {
    let mut p = null_mut();
    // SAFETY: em caso de sucesso `p` é uma string terminada em zero, liberada aqui.
    let videos = unsafe {
        let r = SHGetKnownFolderPath(&FOLDERID_Videos, 0, null_mut(), &mut p);
        let nome = (r >= 0).then(|| {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
        });
        CoTaskMemFree(p.cast());
        nome.ok_or_else(|| std::io::Error::from_raw_os_error(r))?
    };
    let pasta = PathBuf::from(videos).join("Sidecrop");
    std::fs::create_dir_all(&pasta)?;
    Ok(pasta)
}

fn em_rect([x, y, l, a]: [i32; 4]) -> Rect {
    Rect::from_min_size(pos2(x as f32, y as f32), vec2(l as f32, a as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barra_so_fica_discreta_depois_do_descanso() {
        let em = |ms| opacidade(Duration::from_millis(ms));
        assert_eq!(
            [em(0), em(2000), em(2600), em(60_000)],
            [255, 255, DISCRETA, DISCRETA]
        );
        assert!((DISCRETA + 1..255).contains(&em(2300)));
    }
}
