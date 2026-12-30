//! Print fixado: uma janela sempre no topo só com a imagem, para consultar enquanto se usa outro programa.
//! Cada um roda em processo próprio, que recebe os pixels pela entrada padrão.

use std::error::Error;
use std::io::{Read, Write, stdin};
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

use eframe::egui::{
    self, Color32, ColorImage, CursorIcon, Id, Key, PointerButton, Pos2, Rect, Role, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, ViewportBuilder, ViewportCommand,
    WidgetInfo, pos2, vec2,
};
use xcap::image::{RgbaImage, imageops};

use crate::barra;
use crate::idioma::t;

/// O menor lado da janela, para sobrar por onde arrastar em volta do botão de fechar.
const MINIMO: f32 = 64.0;
const BOTAO: f32 = 28.0;
const BORDA: f32 = 8.0;
const CANTO: f32 = 18.0;
/// Da beirada até os botões, para a borda e o canto também poderem ser puxados.
const RECUO: f32 = 10.0;
/// De um botão ao seguinte.
const PASSO: f32 = BOTAO + 4.0;
/// Lado que a janela precisa ter para mostrar os três botões em fila e ainda sobrar por onde arrastar.
const FILA: f32 = 2.0 * RECUO + 2.0 * PASSO + BOTAO + 16.0;
/// Segundos em que o botão de copiar mostra que copiou.
const COPIADO: f64 = 1.5;
const ICONE_FECHAR: char = '\u{ebc3}'; // close_line
const ICONE_COPIADO: char = '\u{eb81}'; // check_line
const COPIAR_ATALHO: &str = if cfg!(target_os = "macos") {
    "Cmd+C"
} else {
    "Ctrl+C"
};

/// Abre o print no lugar `[x, y]`, em pixels, de onde ele saiu.
pub fn abrir(imagem: &RgbaImage, [x, y]: [i32; 2], escala: f32) -> Result<(), Box<dyn Error>> {
    let (largura, altura) = imagem.dimensions();
    let mut processo = Command::new(std::env::current_exe()?)
        .arg(crate::FIXAR)
        .args([x, y].map(|n| n.to_string()))
        .args([largura, altura].map(|n| n.to_string()))
        .arg(escala.to_string())
        .stdin(Stdio::piped())
        .spawn()?;
    if let Some(mut entrada) = processo.stdin.take() {
        entrada.write_all(imagem.as_raw())?;
    }
    Ok(())
}

/// O processo da janela.
pub fn executar() -> Result<(), Box<dyn Error>> {
    const USO: &str = "--fixar x y largura altura escala";
    let args: Vec<String> = std::env::args().skip(2).collect();
    let [x, y, largura, altura, escala] = args.as_slice() else {
        return Err(USO.into());
    };
    let canto: [i32; 2] = [x.parse()?, y.parse()?];
    let escala: f32 = escala.parse()?;
    let mut pixels = Vec::new();
    stdin().read_to_end(&mut pixels)?;
    let imagem = RgbaImage::from_raw(largura.parse()?, altura.parse()?, pixels).ok_or(USO)?;

    let tamanho = vec2(imagem.width() as f32, imagem.height() as f32);
    let viewport = ViewportBuilder::default()
        .with_title("Sidecrop")
        .with_position(pos2(canto[0] as f32, canto[1] as f32) / escala)
        .with_inner_size(da_janela(tamanho, escala.recip()))
        .with_clamp_size_to_monitor_size(false)
        .with_decorations(false)
        // Quem redimensiona é a própria janela, para manter a proporção.
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        // O teclado continua com o programa em uso.
        .with_active(false);
    let mut copia = None;
    eframe::run_native(
        "Sidecrop.fixado",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_fonts(barra::fontes());
            barra::estilo(&cc.egui_ctx);
            let limite = cc.egui_ctx.input(|i| i.max_texture_side);
            let original = imagem;
            let menor = limitar(&original, limite as u32);
            let imagem = menor.as_ref().unwrap_or(&original);
            #[cfg(windows)]
            {
                let tamanho = vec2(imagem.width() as f32, imagem.height() as f32);
                let tamanho = da_janela(tamanho, escala.recip()) * escala;
                // Ao mudar de monitor a janela troca de escala e de tamanho; a segunda vez acerta o tamanho.
                for _ in 0..2 {
                    posicionar(cc, |_| canto, tamanho);
                }
            }
            let lados = [imagem.width() as usize, imagem.height() as usize];
            // O print é sempre opaco, então dispensa a multiplicação pelo alfa.
            let cores = ColorImage::from_rgba_premultiplied(lados, imagem.as_raw());
            let fixado = Fixado {
                imagem: vec2(lados[0] as f32, lados[1] as f32),
                textura: cc
                    .egui_ctx
                    .load_texture("fixado", cores, TextureOptions::LINEAR),
                pega: Vec2::ZERO,
                copiado: None,
            };
            Ok(Box::new(Janela {
                fixado,
                original,
                copia: &mut copia,
            }))
        }),
    )?;
    // No Linux o conteúdo copiado some com o processo: ele espera até outro programa copiar algo.
    if let Some(c) = copia {
        let _ = c.join();
    }
    Ok(())
}

/// Vários monitores juntos podem passar do que a placa de vídeo aceita; devolve a imagem menor, se precisar.
fn limitar(imagem: &RgbaImage, limite: u32) -> Option<RgbaImage> {
    let (w, h) = imagem.dimensions();
    let maior = w.max(h);
    if maior <= limite {
        return None;
    }
    let lado = |n: u32| (u64::from(n) * u64::from(limite) / u64::from(maior)).max(1) as u32;
    Some(imageops::resize(
        imagem,
        lado(w),
        lado(h),
        imageops::FilterType::Triangle,
    ))
}

/// Muda o lugar e o tamanho de uma vez, para o lado que fica parado não tremer. `canto` recebe quanto a
/// janela vai encolher e o canto atual. Em pixels: com monitores de escalas diferentes, os pontos do
/// winit não dizem o lugar certo.
#[cfg(windows)]
fn posicionar(
    janela: &impl eframe::wgpu::rwh::HasWindowHandle,
    canto: impl FnOnce([[i32; 2]; 2]) -> [i32; 2],
    tamanho: Vec2,
) {
    use eframe::wgpu::rwh::RawWindowHandle;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    };

    let Ok(RawWindowHandle::Win32(j)) = janela.window_handle().map(|j| j.as_raw()) else {
        return;
    };
    let j = j.hwnd.get() as _;
    let (w, h) = (tamanho.x.round() as i32, tamanho.y.round() as i32);
    let mut r = RECT::default();
    // SAFETY: a janela existe e é desta thread, e `r` vive até o fim da chamada.
    unsafe {
        if GetWindowRect(j, &mut r) == 0 {
            return;
        }
        let encolhe = [r.right - r.left - w, r.bottom - r.top - h];
        let [x, y] = canto([encolhe, [r.left, r.top]]);
        SetWindowPos(
            j,
            std::ptr::null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

/// O tamanho da janela para a imagem ampliada em `zoom`.
fn da_janela(imagem: Vec2, zoom: f32) -> Vec2 {
    (imagem * zoom).max(Vec2::splat(MINIMO))
}

/// De onde a janela é puxada: em cada eixo, -1 é a esquerda ou o topo, 1 é a direita ou a base, e 0, nenhum.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Puxador {
    x: i8,
    y: i8,
}

impl Puxador {
    /// Os cantos por último: ficam por cima das bordas.
    const TODOS: [Self; 8] = [
        Self { x: -1, y: 0 },
        Self { x: 1, y: 0 },
        Self { x: 0, y: -1 },
        Self { x: 0, y: 1 },
        Self { x: -1, y: -1 },
        Self { x: 1, y: -1 },
        Self { x: -1, y: 1 },
        Self::BASE_DIREITA,
    ];
    const BASE_DIREITA: Self = Self { x: 1, y: 1 };

    fn area(self, tela: Rect) -> Rect {
        let lado = if self.x != 0 && self.y != 0 {
            CANTO
        } else {
            BORDA
        };
        let faixa = |d: i8, min: f32, max: f32| match d {
            -1 => (min, min + lado),
            0 => (min, max),
            _ => (max - lado, max),
        };
        let (x0, x1) = faixa(self.x, tela.min.x, tela.max.x);
        let (y0, y1) = faixa(self.y, tela.min.y, tela.max.y);
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    /// Do lado que fica parado até `p`.
    fn alcance(self, p: Pos2, janela: Vec2) -> Vec2 {
        let eixo = |d: i8, p: f32, lado: f32| if d < 0 { lado - p } else { p };
        vec2(eixo(self.x, p.x, janela.x), eixo(self.y, p.y, janela.y))
    }

    /// O zoom que leva a imagem até `alcance`, na proporção original.
    fn zoom(self, imagem: Vec2, alcance: Vec2) -> f32 {
        if self.y == 0 {
            alcance.x / imagem.x
        } else if self.x == 0 {
            alcance.y / imagem.y
        } else {
            alcance.dot(imagem) / imagem.length_sq()
        }
    }

    fn cursor(self) -> CursorIcon {
        if self.y == 0 {
            CursorIcon::ResizeHorizontal
        } else if self.x == 0 {
            CursorIcon::ResizeVertical
        } else if self.x == self.y {
            CursorIcon::ResizeNwSe
        } else {
            CursorIcon::ResizeNeSw
        }
    }
}

struct Fixado {
    /// Tamanho da imagem em pixels.
    imagem: Vec2,
    textura: TextureHandle,
    /// Do mouse até o canto da imagem quando a janela começou a ser puxada.
    pega: Vec2,
    /// Quando o print foi copiado pela última vez.
    copiado: Option<f64>,
}

/// O que a janela que mostra o print precisa fazer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pedido {
    /// O novo tamanho, em pontos, e de onde ela foi puxada.
    Redimensionar(Puxador, Vec2),
    Copiar,
    Salvar,
    Fechar,
}

impl Fixado {
    fn mostrar(&mut self, ui: &mut Ui) -> Option<Pedido> {
        let tela = ui.ctx().viewport_rect();
        let zoom = (tela.size() / self.imagem).min_elem();
        let mut novo = None;

        let corpo = ui
            .interact(tela, Id::unique("mover"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Move);
        if corpo.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let mut puxando = false;
        let (movido, sem_lugar) = ui.input(|i| {
            // Só vale a posição que chegou neste quadro: a janela pode ter mudado de lugar desde a anterior.
            let movido = i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerMoved(p) => Some(*p),
                _ => None,
            });
            (movido, i.viewport().outer_rect.is_none())
        });
        for puxador in Puxador::TODOS {
            // No Wayland a janela não sabe nem escolhe o próprio lugar.
            if sem_lugar && (puxador.x < 0 || puxador.y < 0) {
                continue;
            }
            let id = Id::unique(("puxar", puxador.x, puxador.y));
            let r = ui
                .interact(puxador.area(tela), id, Sense::drag())
                .on_hover_and_drag_cursor(puxador.cursor());
            puxando |= r.dragged();
            if r.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
            {
                self.pega = self.imagem * zoom - puxador.alcance(p, tela.size());
            }
            if r.dragged()
                && let Some(p) = movido
            {
                let alcance = puxador.alcance(p, tela.size()) + self.pega;
                novo = Some((puxador, puxador.zoom(self.imagem, alcance)));
            }
        }

        ui.painter().rect_filled(tela, 0.0, barra::FUNDO);
        ui.painter().image(
            self.textura.id(),
            Rect::from_center_size(tela.center(), self.imagem * zoom),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        // Separa o print do que está atrás, que pode ser igual a ele.
        let traco = Stroke::new(1.0, barra::cinza(105));
        ui.painter()
            .rect_stroke(tela, 0.0, traco, StrokeKind::Inside);

        let botao = self.botoes(ui, tela, puxando);
        let (tecla, passo) = ui.input(|i| {
            let mais = i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals);
            let menos = i.key_pressed(Key::Minus);
            let tecla = if i.key_pressed(Key::Escape) {
                Some(Pedido::Fechar)
            } else if i.events.contains(&egui::Event::Copy) {
                Some(Pedido::Copiar)
            } else if i.modifiers.command && i.key_pressed(Key::S) {
                Some(Pedido::Salvar)
            } else {
                None
            };
            (tecla, i32::from(mais) - i32::from(menos))
        });
        if passo != 0 {
            novo = Some((Puxador::BASE_DIREITA, zoom * 1.1_f32.powi(passo)));
        }
        if let Some(p) = botao.or(tecla) {
            if p == Pedido::Copiar {
                self.copiado = Some(ui.input(|i| i.time));
                ui.ctx().request_repaint();
            }
            return Some(p);
        }
        let (puxador, z) = novo?;
        // Entre o lado mínimo e o que a placa de vídeo aceita.
        let limite = ui.input(|i| i.max_texture_side) as f32 / ui.ctx().pixels_per_point();
        let maior = self.imagem.max_elem();
        let z = z.clamp(MINIMO / maior, limite / maior);
        Some(Pedido::Redimensionar(puxador, da_janela(self.imagem, z)))
    }

    /// Só com o mouse na janela ou pelo Tab, para não cobrir a imagem.
    fn botoes(&self, ui: &Ui, tela: Rect, puxando: bool) -> Option<Pedido> {
        let t = t();
        let falta = self
            .copiado
            .map(|c| COPIADO - (ui.input(|i| i.time) - c))
            .filter(|f| *f > 0.0);
        if let Some(f) = falta {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(f));
        }
        let copiar = if falta.is_some() {
            ICONE_COPIADO
        } else {
            barra::COPIAR
        };
        let todos = [
            (Pedido::Fechar, t.fechar, "Esc", ICONE_FECHAR),
            (
                Pedido::Salvar,
                t.salvar,
                barra::SALVAR_ATALHO,
                barra::SALVAR,
            ),
            (Pedido::Copiar, t.copiar, COPIAR_ATALHO, copiar),
        ];
        // Em fila ou, sem largura, em coluna; se nenhuma couber, só o de fechar.
        let (passo, quantos) = if tela.width() >= FILA {
            (vec2(-PASSO, 0.0), 3)
        } else if tela.height() >= FILA {
            (vec2(0.0, PASSO), 3)
        } else {
            (Vec2::ZERO, 1)
        };
        let primeiro = Rect::from_min_size(
            pos2(tela.max.x - BOTAO - RECUO, tela.min.y + RECUO),
            Vec2::splat(BOTAO),
        );
        let respostas: Vec<_> = todos[..quantos]
            .iter()
            .enumerate()
            .map(|(n, (_, nome, tecla, _))| {
                let r = primeiro.translate(passo * n as f32);
                let resposta = ui.interact(r, Id::unique(("botao", n)), Sense::click());
                resposta.widget_info(|| WidgetInfo::labeled(Role::Button, true, *nome));
                resposta
                    .on_hover_cursor(CursorIcon::Default)
                    .on_hover_text(barra::dica(nome, tecla))
            })
            .collect();
        let visiveis = puxando
            || ui.input(|i| i.pointer.has_pointer())
            || respostas.iter().any(|r| r.has_focus());
        let mut pedido = None;
        for ((p, _, _, icone), resposta) in todos.iter().zip(&respostas) {
            if visiveis {
                let fundo = match (resposta.hovered(), p) {
                    (false, _) => barra::FUNDO,
                    (true, Pedido::Fechar) => barra::MARCA,
                    (true, _) => barra::cinza(66),
                };
                ui.painter().rect_filled(resposta.rect, barra::CANTO, fundo);
                barra::icone(ui.painter(), resposta.rect, barra::CLARO, *icone, 16.0);
                barra::foco(ui, resposta, resposta.rect);
            }
            if resposta.clicked() {
                pedido = Some(*p);
            }
        }
        pedido
    }
}

struct Janela<'a> {
    fixado: Fixado,
    /// Como foi capturado, para copiar e salvar sem perda.
    original: RgbaImage,
    copia: &'a mut Option<JoinHandle<()>>,
}

impl Janela<'_> {
    /// Em outra thread, porque no Linux só termina quando outro programa copiar algo.
    fn copiar(&mut self) {
        let imagem = self.original.clone();
        *self.copia = Some(std::thread::spawn(move || {
            if let Err(e) = crate::copiar(imagem) {
                crate::erro(&e.to_string());
            }
        }));
    }

    #[cfg(windows)]
    fn redimensionar(ui: &Ui, frame: &eframe::Frame, p: Puxador, tamanho: Vec2) {
        let canto = |[encolhe, atual]: [[i32; 2]; 2]| {
            [
                atual[0] + if p.x < 0 { encolhe[0] } else { 0 },
                atual[1] + if p.y < 0 { encolhe[1] } else { 0 },
            ]
        };
        posicionar(frame, canto, tamanho * ui.ctx().pixels_per_point());
    }

    #[cfg(not(windows))]
    fn redimensionar(ui: &Ui, _: &eframe::Frame, p: Puxador, tamanho: Vec2) {
        let encolhe = ui.ctx().viewport_rect().size() - tamanho;
        let anda = vec2(
            if p.x < 0 { encolhe.x } else { 0.0 },
            if p.y < 0 { encolhe.y } else { 0.0 },
        );
        if anda != Vec2::ZERO
            && let Some(r) = ui.input(|i| i.viewport().outer_rect)
        {
            let canto = r.min + anda;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::OuterPosition(canto));
        }
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::InnerSize(tamanho));
    }
}

impl eframe::App for Janela<'_> {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        match self.fixado.mostrar(ui) {
            Some(Pedido::Redimensionar(p, tamanho)) => Self::redimensionar(ui, frame, p, tamanho),
            Some(Pedido::Copiar) => self.copiar(),
            Some(Pedido::Salvar) => crate::salvar(&self.original, Some(frame)),
            Some(Pedido::Fechar) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma janela de mentira, que muda de lugar e de tamanho como a de verdade.
    struct Simulada {
        ctx: egui::Context,
        fixado: Fixado,
        lugar: Rect,
        pedidos: Vec<Pedido>,
        moveu: bool,
    }

    impl Simulada {
        fn nova(imagem: Vec2) -> Self {
            let ctx = egui::Context::default();
            ctx.set_fonts(barra::fontes());
            let cores = ColorImage::filled([1, 1], Color32::WHITE);
            let textura = ctx.load_texture("fixado", cores, TextureOptions::LINEAR);
            let mut janela = Self {
                ctx,
                fixado: Fixado {
                    imagem,
                    textura,
                    pega: Vec2::ZERO,
                    copiado: None,
                },
                lugar: Rect::from_min_size(pos2(1000.0, 500.0), da_janela(imagem, 1.0)),
                pedidos: vec![],
                moveu: false,
            };
            janela.quadro(vec![]);
            janela
        }

        fn quadro(&mut self, events: Vec<egui::Event>) {
            let mut entrada = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.lugar.size())),
                events,
                ..Default::default()
            };
            let id = entrada.viewport_id;
            entrada.viewports.entry(id).or_default().outer_rect = Some(self.lugar);
            let mut pedido = None;
            let mut saida = self
                .ctx
                .run_ui(entrada, |ui| pedido = self.fixado.mostrar(ui).or(pedido));
            if let Some(Pedido::Redimensionar(p, tamanho)) = pedido {
                let Rect { min, max } = self.lugar;
                let x = if p.x < 0 { max.x - tamanho.x } else { min.x };
                let y = if p.y < 0 { max.y - tamanho.y } else { min.y };
                self.lugar = Rect::from_min_size(pos2(x, y), tamanho);
            } else {
                self.pedidos.extend(pedido);
            }
            saida.textures_delta.clear();
            for v in saida.viewport_output.values() {
                for c in &v.commands {
                    self.moveu |= *c == ViewportCommand::StartDrag;
                }
            }
        }

        /// Os pontos são da tela; cada evento chega em relação à janela naquele momento.
        fn arrastar(&mut self, de: Pos2, ate: Pos2) {
            let botao = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            let na_janela = |j: &Self, p: Pos2| p - j.lugar.min.to_vec2();
            let p = na_janela(self, de);
            self.quadro(vec![egui::Event::PointerMoved(p)]);
            self.quadro(vec![botao(p, true)]);
            for i in 1..=5 {
                let p = na_janela(self, de + (ate - de) * (i as f32 / 5.0));
                self.quadro(vec![egui::Event::PointerMoved(p)]);
                // Um quadro sem o mouse mexer não pode mudar nada.
                let antes = self.lugar;
                self.quadro(vec![]);
                assert_eq!(self.lugar, antes);
            }
            let p = na_janela(self, ate);
            self.quadro(vec![botao(p, false)]);
            self.quadro(vec![]);
        }

        fn tecla(&mut self, key: Key) {
            self.quadro(vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
    }

    fn perto(a: Vec2, b: Vec2) {
        assert!((a - b).length() < 0.1, "{a} {b}");
    }

    #[test]
    fn todo_canto_e_borda_redimensiona_e_o_lado_oposto_fica_parado() {
        for p in Puxador::TODOS {
            for passo in [-60.0, 90.0] {
                let mut j = Simulada::nova(vec2(600.0, 400.0));
                let antes = j.lugar;
                let sentido = vec2(p.x.into(), p.y.into());
                // Longe do botão de fechar e, nas bordas, dos cantos.
                let de = antes.center() + sentido * (antes.size() / 2.0 - Vec2::splat(4.0));
                let anda = sentido * vec2(1.5, 1.0) * passo;
                j.arrastar(de, de + anda);
                let zoom = if p.x == 0 {
                    1.0 + passo / 400.0
                } else {
                    1.0 + 1.5 * passo / 600.0
                };
                perto(j.lugar.size(), vec2(600.0, 400.0) * zoom);
                let parado = |r: Rect| {
                    vec2(
                        if p.x < 0 { r.max.x } else { r.min.x },
                        if p.y < 0 { r.max.y } else { r.min.y },
                    )
                };
                perto(parado(j.lugar), parado(antes));
                assert!(!j.moveu && j.pedidos.is_empty(), "{p:?}");
            }
        }
    }

    #[test]
    fn no_menor_tamanho_ainda_da_para_mover_e_fechar() {
        let mut j = Simulada::nova(vec2(600.0, 600.0));
        let quina = j.lugar.max;
        j.arrastar(quina - Vec2::splat(4.0), j.lugar.min);
        perto(j.lugar.size(), Vec2::splat(MINIMO));
        let p = j.lugar.min + vec2(22.0, 42.0);
        j.arrastar(p, p + Vec2::splat(10.0));
        assert!(j.moveu && j.pedidos.is_empty());
        perto(j.lugar.size(), Vec2::splat(MINIMO));
        let x = pos2(j.lugar.max.x - 24.0, j.lugar.min.y + 24.0);
        j.arrastar(x, x);
        assert_eq!(j.pedidos, [Pedido::Fechar]);
    }

    #[test]
    fn mais_e_menos_mudam_o_tamanho() {
        let mut j = Simulada::nova(vec2(600.0, 400.0));
        j.tecla(Key::Minus);
        perto(j.lugar.size(), vec2(600.0, 400.0) / 1.1);
        j.tecla(Key::Plus);
        perto(j.lugar.size(), vec2(600.0, 400.0));
    }

    #[test]
    fn esc_fecha() {
        let mut j = Simulada::nova(vec2(300.0, 200.0));
        j.tecla(Key::Escape);
        assert_eq!(j.pedidos, [Pedido::Fechar]);
    }

    #[test]
    fn os_botoes_copiam_salvam_e_fecham_em_fila_ou_em_coluna() {
        let ordem = [Pedido::Fechar, Pedido::Salvar, Pedido::Copiar];
        for (tamanho, passo) in [
            (vec2(600.0, 64.0), vec2(-PASSO, 0.0)),
            (vec2(64.0, 600.0), vec2(0.0, PASSO)),
        ] {
            let mut j = Simulada::nova(tamanho);
            let x = pos2(j.lugar.max.x - 24.0, j.lugar.min.y + 24.0);
            for n in 0..3 {
                let p = x + passo * n as f32;
                j.arrastar(p, p);
            }
            assert_eq!(j.pedidos, ordem);
            assert!(!j.moveu);
        }
    }

    #[test]
    fn ctrl_c_copia_e_ctrl_s_salva() {
        let mut j = Simulada::nova(vec2(300.0, 200.0));
        j.quadro(vec![egui::Event::Copy]);
        assert!(j.fixado.copiado.is_some());
        let ctrl = egui::Modifiers::COMMAND;
        j.quadro(vec![
            egui::Event::ModifiersChanged(ctrl),
            egui::Event::Key {
                key: Key::S,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: ctrl,
            },
        ]);
        assert_eq!(j.pedidos, [Pedido::Copiar, Pedido::Salvar]);
    }

    #[test]
    fn a_janela_de_um_print_pequeno_ainda_cabe_o_botao() {
        assert_eq!(da_janela(vec2(500.0, 5.0), 1.0), vec2(500.0, MINIMO));
    }

    #[test]
    fn imagem_maior_que_o_limite_encolhe_na_proporcao() {
        let limitada = |w, h| limitar(&RgbaImage::new(w, h), 100).map(|i| i.dimensions());
        assert_eq!(limitada(200, 50), Some((100, 25)));
        assert_eq!(limitada(100, 1), None);
        assert_eq!(limitada(400, 1), Some((100, 1)));
    }
}
