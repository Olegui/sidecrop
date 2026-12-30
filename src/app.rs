//! Janela de captura: recorte, marcações, teclado e mouse.

use std::error::Error;

use eframe::egui::{
    self, Align, Color32, ColorImage, CursorIcon, Event, FocusDirection, Frame, Id, Key, Layout,
    Margin, Modal, PointerButton, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind,
    TextBuffer, TextEdit, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId, emath::TSTransform, pos2, vec2,
};
use xcap::image::RgbaImage;

use crate::barra::{self, Barra, PRINCIPAL, SECUNDARIO, botao_de_texto};
#[cfg(windows)]
use crate::espera::{Espera, encobrir};
use crate::gravacao::{compor, gravar};
use crate::idioma::t;
use crate::marcas::{Estilo, FOLGA_TEXTO, Forma, Marca, Quadro, TRACOS};
use crate::preferencias;
use crate::selecao::{
    Arraste, barra_dentro, em_pixels, lugar_da_barra, mover, na_divisa, redimensionar, sobrepoe,
    uniao,
};

#[derive(Clone, Copy)]
pub enum Destino {
    Copiar,
    Salvar,
    /// Em uma janela sempre no topo, no lugar de onde saiu.
    Fixar {
        /// Em pixels.
        canto: [i32; 2],
        /// Pixels por ponto.
        escala: f32,
    },
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ferramenta {
    Selecionar,
    Retangulo,
    Elipse,
    Linha,
    Seta,
    Texto,
}

#[derive(Clone, Copy)]
pub enum Acao {
    Usar(Ferramenta),
    AbrirCores,
    Cor(usize),
    Espessura,
    Desfazer,
    Refazer,
    Copiar,
    Salvar,
    Fixar,
    /// Só no modo de vídeo.
    Gravar,
    Cancelar,
}

/// O que o arraste atual do mouse está fazendo.
#[derive(Clone, Copy)]
enum Gesto {
    Recortar(Arraste),
    /// Move a marcação; guarda a última posição do mouse.
    Mover(usize, Pos2),
    /// Puxa um ponto da marcação.
    Puxar(usize, usize),
}

pub struct Captura {
    pub x: i32,
    pub y: i32,
    pub imagem: RgbaImage,
}

impl Captura {
    /// Posição e tamanho do monitor, para reconhecê-lo em outra captura.
    pub fn lugar(&self) -> [i64; 4] {
        let (w, h) = self.imagem.dimensions();
        [self.x.into(), self.y.into(), w.into(), h.into()]
    }
}

pub const TITULO: &str = "Sidecrop";

struct Tela {
    #[cfg(windows)]
    lugar: [i64; 4],
    imagem: RgbaImage,
    textura: TextureHandle,
    /// Lugar do monitor na mesa, o espaço comum a todos. Seleção e marcações vivem nela.
    area: Rect,
    /// Área da janela em pontos, atualizada a cada quadro.
    janela: Rect,
}

pub struct App<'a> {
    /// Na ordem de monitores do winit, que é a que `with_monitor` usa.
    telas: Vec<Tela>,
    selecao: Option<Rect>,
    /// Tela em que o gesto atual começou ou em que o último terminou.
    ativa: usize,
    /// Tela em que o mouse passou por último.
    sob_mouse: Option<usize>,
    /// Quanto a barra foi arrastada a partir do lugar dela.
    desvio: Vec2,
    /// Tamanho da barra, atualizado a cada quadro.
    barra: Vec2,
    gesto: Option<Gesto>,
    ferramenta: Ferramenta,
    estilo: Estilo,
    quadro: Quadro,
    /// Marcação escolhida com a ferramenta Selecionar.
    escolhida: Option<usize>,
    /// Texto em edição.
    escrevendo: Option<usize>,
    /// Marcações antes do gesto ou da edição atual, para o desfazer.
    antes: Vec<Marca>,
    cores_abertas: bool,
    /// A área escolhida vai ser gravada em vídeo, e não virar um print.
    video: bool,
    confirmando: bool,
    saindo: bool,
    /// Primeiros quadros do modo de espera, desenhados sem aparecer.
    aquecendo: bool,
    #[cfg(windows)]
    espera: Option<Espera>,
    /// A nova captura já foi desenhada; falta mostrar as janelas.
    #[cfg(windows)]
    revelar: bool,
    resultado: &'a mut Option<(Destino, RgbaImage)>,
}

pub fn janela(monitor: usize) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title(TITULO)
        .with_always_on_top()
        .with_taskbar(false)
        .with_monitor(monitor)
}

impl<'a> App<'a> {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut capturas: Vec<Captura>,
        resultado: &'a mut Option<(Destino, RgbaImage)>,
        esperar: bool,
        video: bool,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        // O eframe só mostra a janela principal depois do primeiro quadro.
        #[cfg(windows)]
        sem_animacao();
        #[cfg(windows)]
        if esperar {
            encobrir(true);
        }
        cc.egui_ctx.set_fonts(barra::fontes());
        barra::estilo(&cc.egui_ctx);
        let janela = cc.winit_window().ok_or(t().erro_janela)?;
        let mut telas = Vec::new();
        let referencia = janela
            .available_monitors()
            .next()
            .map_or(1.0, |m| m.scale_factor());
        for monitor in janela.available_monitors() {
            // O xcap usa pontos no macOS e pixels nos demais; o winit usa sempre pixels.
            let escala = if cfg!(target_os = "macos") {
                monitor.scale_factor()
            } else {
                1.0
            };
            let pos = monitor.position();
            let distancia = |c: &Captura| {
                let dx = f64::from(pos.x) / escala - f64::from(c.x);
                let dy = f64::from(pos.y) / escala - f64::from(c.y);
                dx.hypot(dy)
            };
            let Some(i) = (0..capturas.len())
                .min_by(|&a, &b| distancia(&capturas[a]).total_cmp(&distancia(&capturas[b])))
            else {
                break;
            };
            let captura = capturas.remove(i);
            #[cfg(windows)]
            let lugar = captura.lugar();
            let imagem = captura.imagem;
            let textura = cc.egui_ctx.load_texture(
                format!("tela-{}", telas.len()),
                pintura(&imagem),
                TextureOptions::NEAREST,
            );
            // Uma divisão só para todos mantém os pixels alinhados; no macOS a posição já depende da escala.
            let divisor = if cfg!(target_os = "macos") {
                escala
            } else {
                referencia
            } as f32;
            telas.push(Tela {
                #[cfg(windows)]
                lugar,
                area: Rect::from_min_size(
                    pos2(pos.x as f32, pos.y as f32) / divisor,
                    vec2(imagem.width() as f32, imagem.height() as f32) / divisor,
                ),
                janela: Rect::ZERO,
                imagem,
                textura,
            });
        }
        // Com tudo selecionado, a barra e as fontes dela também ficam prontas.
        let areas: Vec<_> = telas.iter().map(|t| t.area).collect();
        Ok(Self {
            telas,
            selecao: esperar.then(|| uniao(&areas)),
            ativa: 0,
            sob_mouse: None,
            desvio: Vec2::ZERO,
            barra: Vec2::ZERO,
            gesto: None,
            ferramenta: Ferramenta::Selecionar,
            estilo: preferencias::carregar(),
            quadro: Quadro::default(),
            escolhida: None,
            escrevendo: None,
            antes: Vec::new(),
            cores_abertas: false,
            video,
            confirmando: false,
            saindo: false,
            aquecendo: esperar,
            #[cfg(windows)]
            espera: None,
            #[cfg(windows)]
            revelar: false,
            resultado,
        })
    }

    fn recorte(&self) -> Option<Rect> {
        self.selecao.map(normalizar)
    }

    fn areas(&self) -> Vec<Rect> {
        self.telas.iter().map(|t| t.area).collect()
    }

    /// Pixels por ponto da mesa; se a seleção pega monitores diferentes, vale o mais nítido.
    fn escala(&self, sel: Rect) -> f32 {
        self.telas
            .iter()
            .filter(|t| sobrepoe(t.area, sel))
            .map(|t| t.imagem.width() as f32 / t.area.width())
            .reduce(f32::max)
            .unwrap_or(1.0)
    }

    /// Da mesa para os pontos da janela `i`.
    fn para_janela(&self, i: usize) -> TSTransform {
        let t = &self.telas[i];
        let escala = t.janela.width() / t.area.width();
        TSTransform::new(t.janela.min - (t.area.min * escala), escala)
    }

    /// Tela e lugar da barra, antes de o usuário a arrastar.
    fn lugar_da_barra(&self, sel: Rect) -> (usize, Rect) {
        let ativa = if sobrepoe(self.telas[self.ativa].area, sel) {
            self.ativa
        } else {
            (0..self.telas.len())
                .find(|&i| sobrepoe(self.telas[i].area, sel))
                .unwrap_or(0)
        };
        let na = |i: usize| (self.para_janela(i) * sel, self.telas[i].janela);
        std::iter::once(ativa)
            .chain((0..self.telas.len()).filter(|&i| sobrepoe(self.telas[i].area, sel)))
            .find_map(|i| {
                let (sel, janela) = na(i);
                Some((i, lugar_da_barra(sel, janela, self.barra)?))
            })
            .unwrap_or_else(|| {
                let (sel, janela) = na(ativa);
                (ativa, barra_dentro(sel, janela, self.barra))
            })
    }

    fn mostrar_tela(&mut self, i: usize, ui: &mut Ui) {
        let tela = ui.ctx().viewport_rect();
        self.telas[i].janela = tela;
        self.barra = barra::tamanho(ui.ctx(), self.video);
        if self.aquecendo {
            // O que for digitado agora era para outro programa.
            ui.input_mut(|e| e.events.clear());
        }
        #[cfg(windows)]
        if self.revelar {
            // Restos do print anterior: um botão focado ficaria com o Enter deste.
            ui.memory_mut(|m| m.stop_text_input());
            ui.ctx().stop_dragging();
        }
        let para_janela = self.para_janela(i);

        if ui.input(|e| e.viewport().close_requested()) && !self.saindo {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.cancelar(ui);
        }
        self.teclado(i, ui);
        if !self.confirmando {
            self.mouse(i, ui, tela);
        }

        ui.painter().image(
            self.telas[i].textura.id(),
            tela,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let Some(na_mesa) = self.recorte() else {
            ui.painter()
                .rect_filled(tela, 0.0, Color32::from_black_alpha(50));
            return;
        };
        let px = tela.width() / self.telas[i].imagem.width() as f32;
        let sel = para_janela * na_mesa;

        // Escurece só em volta; a área selecionada fica exatamente como será salva.
        let claro = sel.intersect(tela);
        let claro = if claro.is_positive() {
            claro
        } else {
            Rect::from_min_max(tela.max, tela.max)
        };
        for r in [
            Rect::from_min_max(tela.min, pos2(tela.max.x, claro.min.y)),
            Rect::from_min_max(pos2(tela.min.x, claro.max.y), tela.max),
            Rect::from_min_max(
                pos2(tela.min.x, claro.min.y),
                pos2(claro.min.x, claro.max.y),
            ),
            Rect::from_min_max(
                pos2(claro.max.x, claro.min.y),
                pos2(tela.max.x, claro.max.y),
            ),
        ] {
            ui.painter()
                .rect_filled(r, 0.0, Color32::from_black_alpha(120));
        }
        ui.painter().rect_stroke(
            sel,
            0.0,
            Stroke::new(px, Color32::WHITE),
            StrokeKind::Outside,
        );

        self.mostrar_marcas(i, ui, sel, para_janela);
        let (tela_da_barra, lugar) = self.lugar_da_barra(na_mesa);
        if self.gesto.is_none()
            && tela_da_barra == i
            && let Some([_, _, w, h]) = self.pixels(na_mesa)
        {
            let mut acao = None;
            let arrasto = Barra {
                medidas: [w, h],
                ferramenta: self.ferramenta,
                estilo: self.estilo,
                cores_abertas: self.cores_abertas,
                video: self.video,
                acao: &mut acao,
            }
            .mostrar(ui, mover(lugar, self.desvio, tela));
            if arrasto != Vec2::ZERO {
                // Guarda só o que a barra andou de fato, sem acumular além da beirada.
                self.desvio = mover(lugar, self.desvio + arrasto, tela).min - lugar.min;
            }
            if let Some(a) = acao {
                self.executar(a, ui);
                if i != self.ativa {
                    // O clique trouxe o teclado para cá; um texto em edição precisa dele de volta.
                    self.focar(self.ativa, ui);
                }
            }
        }
        if self.confirmando && i == self.ativa {
            self.confirmar_descarte(ui);
        }
    }

    /// Seleção em pixels, a partir do canto da mesa.
    fn pixels(&self, sel: Rect) -> Option<[u32; 4]> {
        let mesa = uniao(&self.areas());
        let tam = (mesa.size() * self.escala(sel)).round();
        em_pixels(sel, mesa, [tam.x as u32, tam.y as u32])
    }

    fn focar(&self, i: usize, ui: &Ui) {
        ui.ctx()
            .send_viewport_cmd_to(id_da_janela(i), ViewportCommand::Focus);
    }

    fn mostrar_marcas(&mut self, i: usize, ui: &mut Ui, sel: Rect, para_janela: TSTransform) {
        let pintor = ui.painter().with_clip_rect(sel);
        for (n, m) in self.quadro.marcas.iter().enumerate() {
            if self.escrevendo != Some(n) || i != self.ativa {
                pintor.extend(m.desenhar(ui.ctx()).into_iter().map(|mut s| {
                    s.transform(para_janela);
                    s
                }));
            }
        }
        if let Some(m) = self.escolhida.and_then(|n| self.quadro.marcas.get(n)) {
            if matches!(m.forma, Forma::Texto(_)) {
                contorno(&pintor, para_janela * m.ret().expand(FOLGA_TEXTO));
            }
            let traco = Stroke::new(1.0, Color32::from_gray(40));
            for p in m.pontos() {
                let r = Rect::from_center_size(para_janela * p, Vec2::splat(8.0));
                pintor.rect(r, 0.0, Color32::WHITE, traco, StrokeKind::Inside);
            }
        }
        if let Some(n) = self.escrevendo
            && i == self.ativa
        {
            self.editor(ui, sel, n, para_janela);
        }
    }

    fn editor(&mut self, ui: &mut Ui, sel: Rect, n: usize, para_janela: TSTransform) {
        let mut marca = self.quadro.marcas[n].clone();
        marca.a = para_janela * marca.a;
        marca.letra *= para_janela.scaling;
        let Forma::Texto(texto) = &mut self.quadro.marcas[n].forma else {
            return;
        };
        let tamanho = marca.galley(ui.ctx(), texto).size();
        let caixa = Rect::from_min_size(marca.a, tamanho + vec2(tamanho.y.min(40.0), 0.0));
        let pintor = ui.painter().with_clip_rect(sel);
        contorno(&pintor, caixa.expand(FOLGA_TEXTO));
        // O editor só pinta uma passada; esta dá a mesma espessura do texto final.
        pintor.extend(marca.desenhar(ui.ctx()));
        // O mesmo layout do texto final, para nada pular ao concluir.
        let mut layout =
            |ui: &Ui, t: &dyn TextBuffer, _largura: f32| marca.galley(ui.ctx(), t.as_str());
        ui.scope_builder(UiBuilder::new().max_rect(caixa), |ui| {
            ui.set_clip_rect(sel);
            let r = TextEdit::multiline(texto)
                .id(Id::unique("texto"))
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .desired_rows(1)
                .desired_width(caixa.width())
                .layouter(&mut layout)
                .show(ui)
                .response;
            if !r.response.has_focus() {
                r.response.request_focus();
            }
        });
    }

    fn teclado(&mut self, i: usize, ui: &Ui) {
        let (esc, m) = ui.input(|e| (e.key_pressed(Key::Escape), e.modifiers));
        if self.confirmando {
            self.confirmando = !esc;
            return;
        }
        let tecla = |k| ui.input(|e| e.key_pressed(k));
        if self.escrevendo.is_some() {
            if esc {
                self.terminar_texto(ui);
            } else if m.command && tecla(Key::S) {
                self.executar(Acao::Salvar, ui);
            }
            return;
        }
        if esc {
            // Um nível por vez; só o último descarta o print.
            if self.cores_abertas {
                self.cores_abertas = false;
            } else if self.ferramenta != Ferramenta::Selecionar {
                self.ferramenta = Ferramenta::Selecionar;
                self.escolhida = None;
            } else if self.escolhida.take().is_none() {
                self.cancelar(ui);
            }
            return;
        }
        if self.gesto.is_some() {
            return;
        }
        if m.command && tecla(Key::A) {
            self.selecionar_tudo(self.sob_mouse.unwrap_or(i), ui);
        }
        let Some(sel) = self.recorte() else { return };
        self.setas(ui, uniao(&self.areas()), self.escala(sel).recip());
        if self.video {
            if ui.memory(|m| m.focused().is_none()) && tecla(Key::Enter) {
                self.executar(Acao::Gravar, ui);
            }
            return;
        }
        if let Some(n) = self.escolhida
            && (tecla(Key::Delete) || tecla(Key::Backspace))
        {
            let antes = self.quadro.marcas.clone();
            self.quadro.marcas.remove(n);
            self.quadro.registrar(antes);
            self.escolhida = None;
        }
        // Com um botão focado pelo Tab, o Enter é dele.
        let livre = ui.memory(|m| m.focused().is_none());
        let acao = if ui.input(|e| e.events.contains(&Event::Copy)) || (livre && tecla(Key::Enter))
        {
            Some(Acao::Copiar)
        } else if m.command {
            if tecla(Key::S) {
                Some(Acao::Salvar)
            } else if tecla(Key::Y) || (m.shift && tecla(Key::Z)) {
                Some(Acao::Refazer)
            } else {
                tecla(Key::Z).then_some(Acao::Desfazer)
            }
        } else if m.any() {
            None
        } else {
            [
                (Key::V, Acao::Usar(Ferramenta::Selecionar)),
                (Key::R, Acao::Usar(Ferramenta::Retangulo)),
                (Key::E, Acao::Usar(Ferramenta::Elipse)),
                (Key::L, Acao::Usar(Ferramenta::Linha)),
                (Key::S, Acao::Usar(Ferramenta::Seta)),
                (Key::T, Acao::Usar(Ferramenta::Texto)),
                (Key::G, Acao::Espessura),
                (Key::F, Acao::Fixar),
                (Key::Num1, Acao::Cor(0)),
                (Key::Num2, Acao::Cor(1)),
                (Key::Num3, Acao::Cor(2)),
                (Key::Num4, Acao::Cor(3)),
                (Key::Num5, Acao::Cor(4)),
                (Key::Num6, Acao::Cor(5)),
            ]
            .into_iter()
            .find_map(|(k, a)| tecla(k).then_some(a))
        };
        if let Some(a) = acao {
            self.executar(a, ui);
        }
    }

    /// Primeiro o monitor do mouse; repetindo, todos.
    fn selecionar_tudo(&mut self, i: usize, ui: &Ui) {
        let area = self.telas[i].area;
        self.selecao = Some(if self.selecao == Some(area) {
            uniao(&self.areas())
        } else {
            area
        });
        self.ativa = i;
        self.desvio = Vec2::ZERO;
        self.focar(i, ui);
        ui.ctx().request_repaint_of(ViewportId::ROOT);
    }

    /// Setas movem a marcação escolhida ou, sem nenhuma, o recorte.
    fn setas(&mut self, ui: &Ui, tela: Rect, px: f32) {
        let (seta, shift) = ui.input(|e| {
            let eixo =
                |menos, mais| f32::from(e.key_pressed(mais)) - f32::from(e.key_pressed(menos));
            let x = eixo(Key::ArrowLeft, Key::ArrowRight);
            (
                vec2(x, eixo(Key::ArrowUp, Key::ArrowDown)),
                e.modifiers.shift,
            )
        });
        if seta == Vec2::ZERO {
            return;
        }
        // Sem isto o egui também passaria o foco aos botões.
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        if let Some(n) = self.escolhida {
            let antes = self.quadro.marcas.clone();
            self.quadro.marcas[n].mover(seta * px);
            self.quadro.registrar(antes);
        } else if let Some(r) = &mut self.selecao {
            *r = if shift {
                redimensionar(*r, seta * px, tela, px)
            } else {
                mover(*r, seta * px, tela)
            };
        }
    }

    fn executar(&mut self, acao: Acao, ui: &Ui) {
        match acao {
            Acao::Usar(f) => {
                self.terminar_texto(ui);
                self.ferramenta = f;
                self.escolhida = None;
            }
            Acao::AbrirCores => self.cores_abertas = !self.cores_abertas,
            Acao::Cor(cor) => {
                self.cores_abertas = false;
                self.mudar_estilo(Estilo { cor, ..self.estilo }, ui);
            }
            Acao::Espessura => {
                let traco = (self.estilo.traco + 1) % TRACOS.len();
                self.mudar_estilo(
                    Estilo {
                        traco,
                        ..self.estilo
                    },
                    ui,
                );
            }
            Acao::Desfazer | Acao::Refazer => {
                self.terminar_texto(ui);
                self.escolhida = None;
                if matches!(acao, Acao::Desfazer) {
                    self.quadro.desfazer();
                } else {
                    self.quadro.refazer();
                }
            }
            Acao::Copiar => self.concluir(|_, _| Destino::Copiar, ui),
            Acao::Salvar => self.concluir(|_, _| Destino::Salvar, ui),
            Acao::Fixar => self.concluir(
                |canto, escala| Destino::Fixar {
                    canto: [canto.x as i32, canto.y as i32],
                    escala,
                },
                ui,
            ),
            #[cfg(windows)]
            Acao::Gravar => self.gravar_video(ui),
            #[cfg(not(windows))]
            Acao::Gravar => {}
            Acao::Cancelar => self.cancelar(ui),
        }
    }

    /// Vale para os próximos desenhos e para o que estiver escolhido ou em edição.
    fn mudar_estilo(&mut self, estilo: Estilo, ui: &Ui) {
        self.estilo = estilo;
        if let Some(n) = self.escrevendo {
            self.quadro.marcas[n].mudar_estilo(estilo, ui.ctx());
        } else if let Some(n) = self.escolhida {
            let antes = self.quadro.marcas.clone();
            self.quadro.marcas[n].mudar_estilo(estilo, ui.ctx());
            self.quadro.registrar(antes);
        }
    }

    fn terminar_texto(&mut self, ui: &Ui) {
        if let Some(n) = self.escrevendo.take() {
            self.quadro.marcas[n].medir(ui.ctx());
            self.quadro.registrar(std::mem::take(&mut self.antes));
            ui.memory_mut(|m| m.surrender_focus(Id::unique("texto")));
        }
    }

    fn mouse(&mut self, i: usize, ui: &Ui, tela: Rect) {
        let para_mesa = self.para_janela(i).inverse();
        let area = ui.interact(tela, ui.scope_id().with("area"), Sense::DRAG);
        if area.drag_started_by(PointerButton::Primary)
            && let Some(p) = ui.input(|e| e.pointer.press_origin())
        {
            self.ativa = i;
            self.apertar(ui, para_mesa * p);
            // A tela raiz é desenhada antes das outras e só veria a mudança no próximo evento.
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
        if let Some(gesto) = self.gesto
            && self.ativa == i
        {
            self.arrastar(gesto, &area, ui, para_mesa);
        }
        if area.hover_pos().is_some() {
            self.sob_mouse = Some(i);
        }
        let cursor = area
            .hover_pos()
            .map_or(CursorIcon::Crosshair, |p| self.cursor(para_mesa * p));
        area.on_hover_cursor(cursor);
    }

    fn apertar(&mut self, ui: &Ui, p: Pos2) {
        self.cores_abertas = false;
        if self.escrevendo.is_some() {
            self.terminar_texto(ui);
            return;
        }
        self.antes = self.quadro.marcas.clone();
        if let Some(sel) = self.recorte() {
            if let Some((n, ponto)) = self.ponto_escolhido(p) {
                self.gesto = Some(Gesto::Puxar(n, ponto));
                return;
            }
            self.escolhida = self.marca_em(sel, p);
            if let Some(n) = self.escolhida {
                self.estilo = self.quadro.marcas[n].estilo;
                self.gesto = Some(Gesto::Mover(n, p));
                return;
            }
            if sel.contains(p) && self.ferramenta != Ferramenta::Selecionar {
                self.desenhar_em(p);
                return;
            }
            self.gesto = Arraste::em(sel, p).map(Gesto::Recortar);
        }
        // Com marcações feitas, clicar fora não recomeça o recorte: elas se perderiam.
        if self.gesto.is_none() && self.quadro.marcas.is_empty() {
            let p = na_divisa(p, &self.areas());
            self.selecao = Some(Rect::from_min_max(p, p));
            self.desvio = Vec2::ZERO;
            self.gesto = Some(Gesto::Recortar(Arraste::nova_selecao()));
        }
    }

    /// Com uma ferramenta de desenho só a borda conta, para dar para desenhar dentro de uma forma.
    fn marca_em(&self, sel: Rect, p: Pos2) -> Option<usize> {
        if !sel.contains(p) {
            None
        } else if self.ferramenta == Ferramenta::Selecionar {
            self.quadro.em_ou_dentro(p)
        } else {
            self.quadro.em(p)
        }
    }

    fn ponto_escolhido(&self, p: Pos2) -> Option<(usize, usize)> {
        let n = self.escolhida?;
        Some((n, self.quadro.marcas.get(n)?.ponto_em(p)?))
    }

    fn desenhar_em(&mut self, p: Pos2) {
        let forma = match self.ferramenta {
            Ferramenta::Selecionar => return,
            Ferramenta::Retangulo => Forma::Retangulo,
            Ferramenta::Elipse => Forma::Elipse,
            Ferramenta::Linha => Forma::Linha,
            Ferramenta::Seta => Forma::Seta,
            Ferramenta::Texto => Forma::Texto(String::new()),
        };
        let n = self.quadro.marcas.len();
        if matches!(forma, Forma::Texto(_)) {
            self.escrevendo = Some(n);
        } else {
            self.gesto = Some(Gesto::Puxar(n, 1));
        }
        self.quadro.marcas.push(Marca::nova(forma, p, self.estilo));
    }

    fn arrastar(&mut self, gesto: Gesto, area: &Response, ui: &Ui, para_mesa: TSTransform) {
        // Vale o ponto em que o botão foi solto, não um movimento posterior no mesmo quadro.
        let solto = ui.input(|e| {
            e.events.iter().find_map(|ev| match ev {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    ..
                } if *button == PointerButton::Primary => Some(*pos),
                _ => None,
            })
        });
        let shift = ui.input(|e| e.modifiers.shift);
        let areas = self.areas();
        let Some(sel) = self.recorte() else { return };
        let px = self.escala(sel).recip();
        let Some(r) = &mut self.selecao else { return };
        // O mouse pode já estar em outro monitor: o sistema segue mandando a posição a esta janela.
        let p = solto.or(area.interact_pointer_pos()).map(|p| para_mesa * p);
        if let Some(p) = p {
            if area.drag_delta() != Vec2::ZERO {
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
            match gesto {
                Gesto::Recortar(a) => *r = a.aplicar(*r, p, &areas, px),
                Gesto::Mover(n, ultimo) => {
                    self.quadro.marcas[n].mover(p - ultimo);
                    self.gesto = Some(Gesto::Mover(n, p));
                }
                Gesto::Puxar(n, ponto) => {
                    let m = &mut self.quadro.marcas[n];
                    if matches!(m.forma, Forma::Texto(_)) {
                        m.redimensionar_texto(ponto, p, ui.ctx());
                    } else {
                        m.mover_ponto(ponto, p, shift);
                    }
                }
            }
        }
        if solto.is_some() || !ui.input(|e| e.pointer.primary_down()) {
            self.gesto = None;
            if matches!(gesto, Gesto::Recortar(_)) {
                let r = normalizar(*r);
                self.selecao = self.pixels(r).map(|_| r);
                // A barra e o teclado acompanham o monitor em que o arraste terminou.
                if let Some(i) = p.and_then(|p| areas.iter().position(|a| a.contains(p)))
                    && i != self.ativa
                {
                    self.ativa = i;
                    self.focar(i, ui);
                }
            } else {
                self.quadro.registrar(std::mem::take(&mut self.antes));
                if self
                    .escolhida
                    .is_some_and(|n| n >= self.quadro.marcas.len())
                {
                    self.escolhida = None;
                }
                // O primeiro clique escolhe o texto; o segundo abre a edição.
                if let Gesto::Mover(n, _) = gesto
                    && matches!(self.quadro.marcas[n].forma, Forma::Texto(_))
                    && ui.input(|e| e.pointer.button_double_clicked(PointerButton::Primary))
                {
                    self.antes = self.quadro.marcas.clone();
                    self.escolhida = None;
                    self.escrevendo = Some(n);
                }
            }
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
    }

    fn cursor(&self, p: Pos2) -> CursorIcon {
        match self.gesto {
            Some(Gesto::Recortar(a)) => return a.cursor(),
            Some(Gesto::Mover(..)) => return CursorIcon::Move,
            Some(Gesto::Puxar(..)) => return CursorIcon::Crosshair,
            None => {}
        }
        let sem_recorte = if self.quadro.marcas.is_empty() {
            CursorIcon::Crosshair
        } else {
            CursorIcon::Default
        };
        let Some(sel) = self.recorte() else {
            return sem_recorte;
        };
        if sel.contains(p) {
            if let Some((n, ponto)) = self.ponto_escolhido(p) {
                return cursor_do_ponto(&self.quadro.marcas[n], ponto);
            }
            if self.marca_em(sel, p).is_some() {
                return CursorIcon::Move;
            }
            match self.ferramenta {
                Ferramenta::Selecionar => {}
                Ferramenta::Texto => return CursorIcon::Text,
                _ => return CursorIcon::Crosshair,
            }
        }
        Arraste::em(sel, p).map_or(sem_recorte, Arraste::cursor)
    }

    /// `destino` recebe o canto do recorte, em pixels, e a escala.
    fn concluir(&mut self, destino: impl FnOnce(Vec2, f32) -> Destino, ui: &Ui) {
        self.terminar_texto(ui);
        let Some(sel) = self.recorte() else { return };
        let Some(pixels) = self.pixels(sel) else {
            return;
        };
        let escala = self.escala(sel);
        let canto = uniao(&self.areas()).min;
        let telas = self
            .telas
            .iter()
            .filter(|t| sobrepoe(t.area, sel))
            .map(|t| (&t.imagem, t.area));
        let mut recorte = compor(telas, canto, escala, pixels);
        let origem = (canto.to_vec2() * escala).round() + vec2(pixels[0] as f32, pixels[1] as f32);
        if !self.quadro.marcas.is_empty() {
            gravar(ui.ctx(), &self.quadro.marcas, origem, escala, &mut recorte);
        }
        *self.resultado = Some((destino(origem, escala), recorte));
        self.fechar(ui);
    }

    /// Deixa a gravação com outro processo, para este já poder atender um novo print.
    #[cfg(windows)]
    fn gravar_video(&mut self, ui: &Ui) {
        let Some(sel) = self.recorte() else { return };
        // O vídeo sai de um monitor só: o que tem a maior parte da seleção.
        let partes = self.telas.iter().map(|t| (t, t.area.intersect(sel)));
        let Some((tela, parte)) = partes
            .filter(|(_, p)| p.is_positive())
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
        else {
            return;
        };
        let (largura, altura) = tela.imagem.dimensions();
        let Some([x, y, l, a]) = em_pixels(parte, tela.area, [largura, altura]) else {
            return;
        };
        let area = [
            tela.lugar[0] + i64::from(x),
            tela.lugar[1] + i64::from(y),
            l.into(),
            a.into(),
        ];
        self.fechar(ui);
        let r = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .arg(crate::GRAVAR)
                .args(area.map(|n| n.to_string()))
                .spawn()
        });
        if let Err(e) = r {
            crate::erro(&format!("{}\n{e}", t().erro_gravar));
        }
    }

    fn cancelar(&mut self, ui: &Ui) {
        self.terminar_texto(ui);
        if self.quadro.marcas.is_empty() {
            self.fechar(ui);
        } else {
            self.confirmando = true;
        }
    }

    fn confirmar_descarte(&mut self, ui: &Ui) {
        match perguntar_descarte(ui, t().descartar_titulo, t().descartar_texto) {
            Some(true) => self.fechar(ui),
            Some(false) => self.confirmando = false,
            None => {}
        }
    }

    fn fechar(&mut self, ui: &Ui) {
        self.saindo = true;
        preferencias::guardar(self.estilo);
        #[cfg(windows)]
        if let Some(e) = &self.espera {
            // A janela some já; copiar ou salvar vem no fim do quadro.
            e.esconder();
            return;
        }
        ui.ctx()
            .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
    }

    #[cfg(windows)]
    fn atender_pedido(&mut self, ui: &Ui) {
        if std::mem::take(&mut self.revelar) {
            encobrir(false);
        }
        let Some((novas, video)) = self.espera.as_ref().and_then(Espera::nova_captura) else {
            return;
        };
        for c in novas {
            if let Some(t) = self.telas.iter_mut().find(|t| t.lugar == c.lugar()) {
                t.textura.set(pintura(&c.imagem), TextureOptions::NEAREST);
                t.imagem = c.imagem;
            }
        }
        self.video = video;
        // Só aparece no quadro seguinte, com este já na tela; antes, mostraria o print anterior.
        self.revelar = true;
        ui.ctx().request_repaint();
    }

    #[cfg(windows)]
    fn voltar_a_esperar(&mut self, ui: &Ui) {
        if self.aquecendo {
            if ui.ctx().cumulative_pass_nr() < 2 {
                ui.ctx().request_repaint();
                return;
            }
            self.aquecendo = false;
            self.selecao = None;
            let lugares = self.telas.iter().map(|t| t.lugar).collect();
            self.espera = Some(Espera::iniciar(ui.ctx().clone(), lugares));
        }
        if self.saindo
            && let Some(espera) = &self.espera
        {
            if let Err(e) = crate::entregar(self.resultado.take()) {
                crate::erro(&e.to_string());
            }
            self.selecao = None;
            self.ativa = 0;
            self.sob_mouse = None;
            self.desvio = Vec2::ZERO;
            self.gesto = None;
            self.ferramenta = Ferramenta::Selecionar;
            self.quadro = Quadro::default();
            self.escolhida = None;
            self.escrevendo = None;
            self.antes.clear();
            self.cores_abertas = false;
            self.confirmando = false;
            self.saindo = false;
            espera.liberar();
        }
    }
}

impl eframe::App for App<'_> {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        #[cfg(windows)]
        self.atender_pedido(ui);
        self.mostrar_tela(0, ui);
        for i in 1..self.telas.len() {
            let id = id_da_janela(i);
            // No Windows nasce oculta: a animação só pode ser desligada depois de criada.
            let janela = janela(i).with_visible(!cfg!(windows));
            ui.ctx()
                .clone()
                .show_viewport_immediate(id, janela, |ui, _| {
                    #[cfg(windows)]
                    if ui.ctx().cumulative_pass_nr() == 0 {
                        sem_animacao();
                        if self.aquecendo {
                            encobrir(true);
                        }
                        ui.ctx().send_viewport_cmd(ViewportCommand::Visible(true));
                    }
                    self.mostrar_tela(i, ui);
                });
        }
        #[cfg(windows)]
        self.voltar_a_esperar(ui);
    }
}

/// Devolve se é para descartar, quando o usuário responde.
pub fn perguntar_descarte(ui: &Ui, titulo: &str, texto: &str) -> Option<bool> {
    let moldura = Frame::popup(ui.style()).inner_margin(20.0);
    let mut resposta = None;
    Modal::new(Id::unique("descartar"))
        .frame(moldura)
        .show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            ui.label(
                RichText::new(titulo)
                    .size(barra::TITULO)
                    .color(Color32::WHITE),
            );
            ui.add_space(6.0);
            ui.label(texto);
            ui.add_space(14.0);
            let linha = vec2(ui.available_width(), barra::BOTAO);
            let direita = Layout::right_to_left(Align::Center);
            ui.allocate_ui_with_layout(linha, direita, |ui| {
                let descartar = botao_de_texto(ui, t().descartar, PRINCIPAL);
                if ui.memory(|m| m.focused().is_none()) {
                    descartar.request_focus();
                }
                if descartar.clicked() {
                    resposta = Some(true);
                }
                if botao_de_texto(ui, t().continuar, SECUNDARIO).clicked() {
                    resposta = Some(false);
                }
            });
        });
    resposta
}

fn id_da_janela(i: usize) -> ViewportId {
    if i == 0 {
        ViewportId::ROOT
    } else {
        ViewportId::from_hash_of(("tela", i))
    }
}

/// Desliga a animação de abrir e fechar do Windows nas janelas deste programa, para a tela
/// escurecer de uma vez em vez de crescer do centro.
#[cfg(windows)]
fn sem_animacao() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
    use windows_sys::core::BOOL;

    unsafe extern "system" fn desligar(janela: HWND, _: LPARAM) -> BOOL {
        let sim: BOOL = 1;
        // SAFETY: o atributo é um BOOL, e `sim` vive até o fim da chamada. Falhar só mantém a animação.
        unsafe {
            DwmSetWindowAttribute(
                janela,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                (&raw const sim).cast(),
                size_of::<BOOL>() as u32,
            )
        };
        1
    }
    // SAFETY: `desligar` tem a assinatura pedida e não usa o parâmetro.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(desligar), 0) };
}

fn cursor_do_ponto(m: &Marca, ponto: usize) -> CursorIcon {
    if matches!(m.forma, Forma::Linha | Forma::Seta) {
        return CursorIcon::Grab;
    }
    let d = m.pontos()[ponto] - m.ret().center();
    if d.x * d.y > 0.0 {
        CursorIcon::ResizeNwSe
    } else {
        CursorIcon::ResizeNeSw
    }
}

fn contorno(pintor: &egui::Painter, r: Rect) {
    let cantos = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    pintor.extend(Shape::dashed_line(
        &cantos,
        Stroke::new(1.0, Color32::from_gray(130)),
        4.0,
        3.0,
    ));
}

/// A captura é sempre opaca, então dispensa a multiplicação pelo alfa.
fn pintura(imagem: &RgbaImage) -> ColorImage {
    let tamanho = [imagem.width() as usize, imagem.height() as usize];
    ColorImage::from_rgba_premultiplied(tamanho, imagem.as_raw())
}

fn normalizar(r: Rect) -> Rect {
    Rect::from_two_pos(r.min, r.max)
}
