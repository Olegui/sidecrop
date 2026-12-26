//! O menu da bandeja (só no Windows), desenhado pelo programa: o do sistema não aceita cor nem letra.
//! Usa o mesmo desenho das outras janelas, mas sem placa de vídeo, para abrir na hora.

use std::ptr::{null, null_mut};
use std::sync::Once;

use eframe::egui::{
    self, Align2, Color32, Context, FontId, Pos2, RawInput, Rect, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    IDC_ARROW, LoadCursorW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SW_SHOW,
    SetForegroundWindow, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WA_INACTIVE, WM_ACTIVATE,
    WM_APP, WM_CLOSE, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_sys::core::{PCWSTR, w};
use xcap::image::{Rgba, RgbaImage};

use crate::barra::{self, FUNDO, MARCA, cinza};
use crate::gravacao;

pub const ICONE_OPCOES: char = '\u{f32d}'; // settings_3_line
pub const ICONE_SAIR: char = '\u{ed6d}'; // exit_line

const CLASSE: PCWSTR = w!("Sidecrop.menu");
/// Mandada pela própria janela quando ela perde o foco.
const FECHAR: u32 = WM_APP + 1;
const LINHA: f32 = 36.0;
const MARGEM: f32 = 6.0;
const SEPARADOR: f32 = 9.0;
const CANTO: f32 = 10.0;
/// Da borda da linha até o nome.
const RECUO: f32 = 40.0;

#[derive(Default)]
pub struct Item {
    pub icone: char,
    pub nome: String,
    pub atalho: String,
    pub desligado: bool,
    /// O ícone vai na cor do logo.
    pub destaque: bool,
    /// Tem um traço acima.
    pub separado: bool,
}

pub struct Menu(Context);

impl Menu {
    /// Com as letras do idioma em uso.
    pub fn novo() -> Self {
        let ctx = Context::default();
        ctx.set_fonts(barra::fontes());
        Self(ctx)
    }

    /// Abre junto do mouse e espera a escolha, como o menu do sistema.
    pub fn mostrar(&self, itens: &[Item]) -> Option<usize> {
        // SAFETY: só muda como esta thread mede a tela, e volta ao que era no fim.
        unsafe {
            let antes = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut mouse = POINT::default();
            GetCursorPos(&mut mouse);
            let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info);
            let (mut dpi, mut dpi_y) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
            let escala = dpi as f32 / 96.0;
            let area = info.rcWork;
            let r = self.abrir(itens, escala, |l, a| {
                POINT {
                    // Para o lado em que cabe, sem sair da área livre da tela.
                    x: if mouse.x + l > area.right {
                        mouse.x - l
                    } else {
                        mouse.x
                    }
                    .max(area.left),
                    y: if mouse.y + a > area.bottom {
                        mouse.y - a
                    } else {
                        mouse.y
                    }
                    .min(area.bottom - a)
                    .max(area.top),
                }
            });
            SetThreadDpiAwarenessContext(antes);
            r
        }
    }

    fn abrir(
        &self,
        itens: &[Item],
        escala: f32,
        lugar: impl FnOnce(i32, i32) -> POINT,
    ) -> Option<usize> {
        let tamanho = self.medir(itens, escala);
        let imagem = self.pintar(itens, None, tamanho, escala);
        let canto = lugar(imagem.width() as i32, imagem.height() as i32);
        registrar_classe();
        // SAFETY: a classe acabou de ser registrada, e a janela só é usada e destruída nesta função.
        unsafe {
            let janela = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASSE,
                w!("Sidecrop"),
                WS_POPUP,
                canto.x,
                canto.y,
                imagem.width() as i32,
                imagem.height() as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if janela.is_null() {
                return None;
            }
            entregar(janela, &imagem);
            ShowWindow(janela, SW_SHOW);
            SetForegroundWindow(janela);
            let escolha = self.esperar(janela, itens, tamanho, escala);
            DestroyWindow(janela);
            escolha
        }
    }

    fn esperar(&self, janela: HWND, itens: &[Item], tamanho: Vec2, escala: f32) -> Option<usize> {
        let mut foco = None;
        let mut msg = MSG::default();
        loop {
            // SAFETY: `msg` é válido durante todo o laço.
            if unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } <= 0 {
                // O programa está saindo: devolve o aviso ao laço de fora.
                unsafe { PostQuitMessage(0) };
                return None;
            }
            // Um atalho apertado com o menu aberto o fecha e é atendido em seguida.
            let atalho = msg.message == WM_HOTKEY;
            if msg.hwnd != janela || !(WM_KEYDOWN..=WM_RBUTTONUP).contains(&msg.message) {
                unsafe { DispatchMessageW(&msg) };
            }
            if atalho {
                return None;
            }
            if msg.hwnd != janela {
                continue;
            }
            let antes = foco;
            match msg.message {
                FECHAR => return None,
                WM_MOUSEMOVE => {
                    let mut saida = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: janela,
                        dwHoverTime: 0,
                    };
                    // SAFETY: a estrutura tem o tamanho informado.
                    unsafe { TrackMouseEvent(&mut saida) };
                    foco = alvo(itens, tamanho, ponto(msg.lParam, escala));
                }
                WM_MOUSELEAVE => foco = None,
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    let i = alvo(itens, tamanho, ponto(msg.lParam, escala));
                    if i.is_some() {
                        return i;
                    }
                }
                WM_KEYDOWN => match msg.wParam as u16 {
                    VK_ESCAPE => return None,
                    VK_RETURN | VK_SPACE if foco.is_some() => return foco,
                    VK_DOWN => foco = vizinho(itens, foco, 1),
                    VK_UP => foco = vizinho(itens, foco, itens.len() - 1),
                    _ => {}
                },
                _ => {}
            }
            if foco != antes {
                entregar(janela, &self.pintar(itens, foco, tamanho, escala));
            }
        }
    }

    fn quadro(&self, escala: f32, desenho: impl FnMut(&mut Ui)) -> Vec<egui::epaint::ClippedShape> {
        let mut entrada = RawInput::default();
        for v in entrada.viewports.values_mut() {
            v.native_pixels_per_point = Some(escala);
        }
        let mut saida = self.0.run_ui(entrada, desenho);
        // Quem pinta lê as letras direto do contexto.
        saida.textures_delta.clear();
        saida.shapes
    }

    fn medir(&self, itens: &[Item], escala: f32) -> Vec2 {
        let mut largura = 0.0_f32;
        self.quadro(escala, |ui| {
            let medir = |texto: &str| {
                let g = ui
                    .painter()
                    .layout_no_wrap(texto.to_owned(), barra::letra(), FUNDO);
                g.size().x
            };
            for i in itens {
                let atalho = if i.atalho.is_empty() {
                    0.0
                } else {
                    28.0 + medir(&i.atalho)
                };
                largura = largura.max(medir(&i.nome) + atalho);
            }
        });
        let altura = itens
            .last()
            .map_or(0.0, |_| linhas(itens, 0.0).last().unwrap().max.y);
        vec2(
            (largura + RECUO + 14.0 + 2.0 * MARGEM).ceil(),
            altura + MARGEM,
        )
    }

    fn pintar(&self, itens: &[Item], foco: Option<usize>, tamanho: Vec2, escala: f32) -> RgbaImage {
        let formas = self.quadro(escala, |ui| desenhar(ui, itens, foco, tamanho));
        let [l, a] = [tamanho.x, tamanho.y].map(|v| (v * escala).round() as u32);
        let fundo = Rgba([FUNDO.r(), FUNDO.g(), FUNDO.b(), 255]);
        let mut imagem = RgbaImage::from_pixel(l, a, fundo);
        gravacao::pintar(&self.0, formas, Vec2::ZERO, escala, &mut imagem);
        let (meio, raio) = (vec2(l as f32, a as f32) / 2.0, CANTO * escala);
        for (x, y, p) in imagem.enumerate_pixels_mut() {
            // Distância até a borda arredondada: corta o que fica fora dela.
            let q = (vec2(x as f32 + 0.5, y as f32 + 0.5) - meio).abs() - meio + Vec2::splat(raio);
            let fora = q.max(Vec2::ZERO).length() - raio;
            p.0[3] = ((0.5 - fora).clamp(0.0, 1.0) * 255.0) as u8;
        }
        imagem
    }
}

fn desenhar(ui: &Ui, itens: &[Item], foco: Option<usize>, tamanho: Vec2) {
    let p = ui.ctx().layer_painter(ui.layer_id());
    let texto = |onde: Pos2, lado: Align2, texto: &str, cor: Color32| {
        p.text(onde, lado, texto, barra::letra() as FontId, cor);
    };
    for (n, (i, r)) in itens.iter().zip(linhas(itens, tamanho.x)).enumerate() {
        if i.separado {
            let y = r.min.y - SEPARADOR / 2.0;
            p.hline(MARGEM..=tamanho.x - MARGEM, y, Stroke::new(1.0, cinza(50)));
        }
        if foco == Some(n) {
            p.rect_filled(r, 6.0, cinza(58));
        }
        let (cor, icone) = if i.desligado {
            (cinza(120), cinza(120))
        } else if i.destaque {
            (Color32::WHITE, MARCA)
        } else {
            (barra::CLARO, cinza(205))
        };
        let quadrado = Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0));
        barra::icone(&p, quadrado, icone, i.icone, 18.0);
        texto(
            r.left_center() + vec2(RECUO, 0.0),
            Align2::LEFT_CENTER,
            &i.nome,
            cor,
        );
        let fim = r.right_center() - vec2(14.0, 0.0);
        texto(fim, Align2::RIGHT_CENTER, &i.atalho, cinza(150));
    }
    let tudo = Rect::from_min_size(Pos2::ZERO, tamanho);
    let borda = Stroke::new(1.0, barra::BORDA);
    p.rect_stroke(tudo, CANTO, borda, StrokeKind::Inside);
}

/// O lugar de cada item.
fn linhas(itens: &[Item], largura: f32) -> Vec<Rect> {
    let mut y = MARGEM;
    itens
        .iter()
        .map(|i| {
            y += if i.separado { SEPARADOR } else { 0.0 };
            let r = Rect::from_min_max(pos2(MARGEM, y), pos2(largura - MARGEM, y + LINHA));
            y += LINHA;
            r
        })
        .collect()
}

fn alvo(itens: &[Item], tamanho: Vec2, onde: Pos2) -> Option<usize> {
    linhas(itens, tamanho.x)
        .iter()
        .position(|r| r.contains(onde))
        .filter(|&i| !itens[i].desligado)
}

/// O próximo item ligado, dando a volta; sem foco, começa da ponta.
fn vizinho(itens: &[Item], foco: Option<usize>, passo: usize) -> Option<usize> {
    let n = itens.len();
    let inicio = foco.unwrap_or(if passo == 1 { n - 1 } else { 0 });
    (1..=n)
        .map(|k| (inicio + k * passo) % n)
        .find(|&i| !itens[i].desligado)
}

fn ponto(l: LPARAM, escala: f32) -> Pos2 {
    let [x, y] = [l, l >> 16].map(|v| f32::from(v as i16));
    pos2(x, y) / escala
}

fn registrar_classe() {
    static UMA_VEZ: Once = Once::new();
    // SAFETY: os nomes são estáticos, e `procedimento` vive tanto quanto o programa.
    UMA_VEZ.call_once(|| unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedimento),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASSE,
            ..Default::default()
        });
    });
}

/// Perder o foco ou ser fechada vira `FECHAR`; quem destrói a janela é `abrir`.
unsafe extern "system" fn procedimento(j: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: repassa os parâmetros recebidos do sistema.
    unsafe {
        if m == WM_CLOSE || (m == WM_ACTIVATE && w as u32 & 0xffff == WA_INACTIVE) {
            PostMessageW(j, FECHAR, 0, 0);
            return 0;
        }
        DefWindowProcW(j, m, w, l)
    }
}

/// Põe a imagem na janela, com a transparência dela.
fn entregar(janela: HWND, imagem: &RgbaImage) {
    let (l, a) = (imagem.width() as i32, imagem.height() as i32);
    let formato = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: l,
            // Negativa: de cima para baixo.
            biHeight: -a,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: o bitmap tem `l * a` pixels de 4 bytes, os mesmos da imagem, e tudo é liberado no fim.
    unsafe {
        let mut pontos = null_mut();
        let bitmap = CreateDIBSection(
            null_mut(),
            &formato,
            DIB_RGB_COLORS,
            &mut pontos,
            null_mut(),
            0,
        );
        if bitmap.is_null() {
            return;
        }
        let destino = std::slice::from_raw_parts_mut(pontos.cast::<[u8; 4]>(), (l * a) as usize);
        for (d, p) in destino.iter_mut().zip(imagem.pixels()) {
            let [r, g, b, alfa] = p.0;
            *d = [b, g, r, 255].map(|c| (u16::from(c) * u16::from(alfa) / 255) as u8);
        }
        let dc = CreateCompatibleDC(null_mut());
        let antes = SelectObject(dc, bitmap);
        let mistura = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let tamanho = SIZE { cx: l, cy: a };
        let zero = POINT { x: 0, y: 0 };
        UpdateLayeredWindow(
            janela,
            null_mut(),
            null(),
            &tamanho,
            dc,
            &zero,
            0,
            &mistura,
            ULW_ALPHA,
        );
        SelectObject(dc, antes);
        DeleteDC(dc);
        DeleteObject(bitmap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idioma::{IDIOMAS, travar, usar};
    use std::time::Duration;
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    fn exemplo() -> Vec<Item> {
        let t = crate::idioma::t();
        [t.capturar, t.procurando, t.opcoes, t.sair]
            .into_iter()
            .enumerate()
            .map(|(i, nome)| Item {
                icone: ICONE_SAIR,
                nome: nome.to_owned(),
                atalho: if i == 0 { t.tecla_print } else { "" }.to_owned(),
                desligado: i == 1,
                separado: i == 1 || i == 3,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn setas_e_mouse_pulam_o_item_desligado() {
        let _trava = travar();
        let itens = exemplo();
        assert_eq!(vizinho(&itens, None, 1), Some(0));
        assert_eq!(vizinho(&itens, Some(0), 1), Some(2));
        assert_eq!(vizinho(&itens, Some(3), 1), Some(0));
        assert_eq!(vizinho(&itens, None, 3), Some(3));
        assert_eq!(vizinho(&itens, Some(2), 3), Some(0));
        let tamanho = vec2(200.0, 300.0);
        for (i, r) in linhas(&itens, tamanho.x).iter().enumerate() {
            let esperado = (i != 1).then_some(i);
            assert_eq!(alvo(&itens, tamanho, r.center()), esperado);
        }
        assert_eq!(alvo(&itens, tamanho, pos2(1.0, 1.0)), None);
    }

    #[test]
    fn em_todo_idioma_o_nome_nao_encosta_no_atalho_e_a_fonte_tem_as_letras() {
        let _trava = travar();
        for (n, l) in IDIOMAS.iter().enumerate() {
            usar(n);
            if l.precisa_de_fonte() && l.fonte().is_none() {
                continue;
            }
            let (menu, itens) = (Menu::novo(), exemplo());
            let tamanho = menu.medir(&itens, 1.0);
            let formas = menu.quadro(1.0, |ui| desenhar(ui, &itens, None, tamanho));
            let mut antes: Option<Rect> = None;
            for f in &formas {
                let egui::Shape::Text(t) = &f.shape else {
                    continue;
                };
                let r = t.visual_bounding_rect();
                if t.galley.text().is_empty() {
                    continue;
                }
                let fonte = &t.galley.job.sections[0].format.font_id;
                let completa = menu.0.fonts_mut(|f| f.has_glyphs(fonte, t.galley.text()));
                assert!(completa, "{}: {}", l.codigo, t.galley.text());
                assert!(r.max.x < tamanho.x, "{}", l.codigo);
                assert!(antes.is_none_or(|a| !a.intersects(r)), "{}", l.codigo);
                antes = Some(r);
            }
        }
        usar(0);
    }

    /// Abre uma janela fora da tela: `cargo test -- --ignored menu`.
    #[test]
    #[ignore]
    fn a_janela_obedece_ao_teclado_e_ao_mouse() {
        let _trava = travar();
        let itens = exemplo();
        let menu = Menu::novo();
        let ponto = |x: isize, y: isize| y << 16 | x;
        for (mensagens, esperado) in [
            (
                vec![
                    (WM_KEYDOWN, VK_DOWN as usize, 0),
                    (WM_KEYDOWN, VK_DOWN as usize, 0),
                    (WM_KEYDOWN, VK_RETURN as usize, 0),
                ],
                Some(2),
            ),
            (vec![(WM_KEYDOWN, VK_ESCAPE as usize, 0)], None),
            // No item desligado nada acontece; depois, o primeiro.
            (
                vec![
                    (WM_LBUTTONUP, 0, ponto(50, 70)),
                    (WM_MOUSEMOVE, 0, ponto(50, 20)),
                    (WM_LBUTTONUP, 0, ponto(50, 20)),
                ],
                Some(0),
            ),
            (vec![(WM_CLOSE, 0, 0)], None),
        ] {
            let outra = std::thread::spawn(move || {
                // SAFETY: só procura a janela pela classe e lhe manda mensagens sem ponteiros.
                unsafe {
                    let mut j: HWND = null_mut();
                    while j.is_null() {
                        std::thread::sleep(Duration::from_millis(5));
                        j = FindWindowW(CLASSE, null());
                    }
                    for (m, w, l) in mensagens {
                        PostMessageW(j, m, w, l);
                    }
                }
            });
            let r = menu.abrir(&itens, 1.0, |_, _| POINT { x: -4000, y: -4000 });
            outra.join().unwrap();
            assert_eq!(r, esperado);
        }
    }
}
