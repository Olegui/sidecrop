//! Janela de captura: recorte, marcações, teclado e mouse.

use std::error::Error;

use eframe::egui::{
    self, Color32, ColorImage, CursorIcon, Event, FocusDirection, Frame, Id, Key, Margin, Modal,
    PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, TextBuffer, TextEdit,
    TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, pos2, vec2,
};
use xcap::image::{RgbaImage, imageops};

use crate::barra::{self, Barra};
use crate::gravacao::gravar;
use crate::marcas::{Estilo, Forma, Marca, Quadro, TRACOS};
use crate::preferencias;
use crate::selecao::{Arraste, em_pixels, lugar_da_barra, mover, redimensionar};

#[derive(Clone, Copy)]
pub enum Destino {
    Copiar,
    Salvar,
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

struct Tela {
    imagem: RgbaImage,
    textura: TextureHandle,
    /// Área da janela em pontos, atualizada a cada quadro.
    area: Rect,
}

pub struct App<'a> {
    /// Na ordem de monitores do winit, que é a que `with_monitor` usa.
    telas: Vec<Tela>,
    /// Índice da tela e área selecionada nela.
    selecao: Option<(usize, Rect)>,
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
    confirmando: bool,
    saindo: bool,
    resultado: &'a mut Option<(Destino, RgbaImage)>,
}

pub fn janela(monitor: usize) -> ViewportBuilder {
    ViewportBuilder::default()
        .with_title("Sidecrop")
        .with_always_on_top()
        .with_taskbar(false)
        .with_monitor(monitor)
}

impl<'a> App<'a> {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut capturas: Vec<Captura>,
        resultado: &'a mut Option<(Destino, RgbaImage)>,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let janela = cc.winit_window().ok_or("Janela indisponível.")?;
        let mut telas = Vec::new();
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
            let imagem = capturas.remove(i).imagem;
            let tamanho = [imagem.width() as usize, imagem.height() as usize];
            let textura = cc.egui_ctx.load_texture(
                format!("tela-{}", telas.len()),
                ColorImage::from_rgba_unmultiplied(tamanho, imagem.as_raw()),
                TextureOptions::NEAREST,
            );
            telas.push(Tela {
                imagem,
                textura,
                area: Rect::ZERO,
            });
        }
        Ok(Self {
            telas,
            selecao: None,
            gesto: None,
            ferramenta: Ferramenta::Selecionar,
            estilo: preferencias::carregar(),
            quadro: Quadro::default(),
            escolhida: None,
            escrevendo: None,
            antes: Vec::new(),
            cores_abertas: false,
            confirmando: false,
            saindo: false,
            resultado,
        })
    }

    fn recorte_em(&self, i: usize) -> Option<Rect> {
        self.selecao
            .filter(|(t, _)| *t == i)
            .map(|(_, r)| normalizar(r))
    }

    fn mostrar_tela(&mut self, i: usize, ui: &mut Ui) {
        let tela = ui.ctx().viewport_rect();
        self.telas[i].area = tela;
        let px = tela.width() / self.telas[i].imagem.width() as f32;

        if ui.input(|e| e.viewport().close_requested()) && !self.saindo {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.cancelar(ui);
        }
        self.teclado(ui, tela, px);
        if !self.confirmando {
            self.mouse(i, ui, tela, px);
        }

        ui.painter().image(
            self.telas[i].textura.id(),
            tela,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let Some(sel) = self.recorte_em(i) else {
            let alfa = if self.selecao.is_some() { 120 } else { 50 };
            ui.painter()
                .rect_filled(tela, 0.0, Color32::from_black_alpha(alfa));
            return;
        };

        // Escurece só em volta; a área selecionada fica exatamente como será salva.
        for r in [
            Rect::from_min_max(tela.min, pos2(tela.max.x, sel.min.y)),
            Rect::from_min_max(pos2(tela.min.x, sel.max.y), tela.max),
            Rect::from_min_max(pos2(tela.min.x, sel.min.y), pos2(sel.min.x, sel.max.y)),
            Rect::from_min_max(pos2(sel.max.x, sel.min.y), pos2(tela.max.x, sel.max.y)),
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

        self.mostrar_marcas(ui, sel);
        if self.gesto.is_none()
            && let Some(lugar) = lugar_da_barra(sel, tela, barra::TAMANHO)
            && let Some([_, _, w, h]) = self.pixels(i, sel)
        {
            let mut acao = None;
            Barra {
                medidas: [w, h],
                ferramenta: self.ferramenta,
                estilo: self.estilo,
                cores_abertas: self.cores_abertas,
                acao: &mut acao,
            }
            .mostrar(ui, lugar);
            if let Some(a) = acao {
                self.executar(a, ui);
            }
        }
        if self.confirmando {
            self.confirmar_descarte(ui);
        }
    }

    fn pixels(&self, i: usize, sel: Rect) -> Option<[u32; 4]> {
        let t = &self.telas[i];
        em_pixels(sel, t.area, t.imagem.dimensions().into())
    }

    fn mostrar_marcas(&mut self, ui: &mut Ui, sel: Rect) {
        let pintor = ui.painter().with_clip_rect(sel);
        for (n, m) in self.quadro.marcas.iter().enumerate() {
            if self.escrevendo != Some(n) {
                pintor.extend(m.desenhar(ui.ctx()));
            }
        }
        if let Some(m) = self.escolhida.and_then(|n| self.quadro.marcas.get(n)) {
            let traco = Stroke::new(1.0, Color32::from_gray(40));
            for p in m.pontos() {
                let r = Rect::from_center_size(p, Vec2::splat(8.0));
                pintor.rect(r, 0.0, Color32::WHITE, traco, StrokeKind::Inside);
            }
            if matches!(m.forma, Forma::Texto(_)) {
                contorno(&pintor, m.ret().expand(4.0));
            }
        }
        if let Some(n) = self.escrevendo {
            self.editor(ui, sel, n);
        }
    }

    fn editor(&mut self, ui: &mut Ui, sel: Rect, n: usize) {
        let marca = self.quadro.marcas[n].clone();
        let Forma::Texto(texto) = &mut self.quadro.marcas[n].forma else {
            return;
        };
        let tamanho = marca.galley(ui.ctx(), texto).size();
        let caixa = Rect::from_min_size(marca.a, tamanho + vec2(tamanho.y.min(40.0), 0.0));
        let pintor = ui.painter().with_clip_rect(sel);
        contorno(&pintor, caixa.expand(4.0));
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

    fn teclado(&mut self, ui: &Ui, tela: Rect, px: f32) {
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
            } else if self.escolhida.take().is_none() {
                self.cancelar(ui);
            }
            return;
        }
        if self.gesto.is_some() || self.selecao.is_none() {
            return;
        }
        self.setas(ui, tela, px);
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
        } else if let Some((_, r)) = &mut self.selecao {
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
            Acao::Copiar => self.concluir(Destino::Copiar, ui),
            Acao::Salvar => self.concluir(Destino::Salvar, ui),
            Acao::Cancelar => self.cancelar(ui),
        }
    }

    /// Vale para os próximos desenhos e para o que estiver escolhido ou em edição.
    fn mudar_estilo(&mut self, estilo: Estilo, ui: &Ui) {
        self.estilo = estilo;
        if let Some(n) = self.escrevendo {
            self.quadro.marcas[n].estilo = estilo;
        } else if let Some(n) = self.escolhida {
            let antes = self.quadro.marcas.clone();
            self.quadro.marcas[n].estilo = estilo;
            self.quadro.marcas[n].medir(ui.ctx());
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

    fn mouse(&mut self, i: usize, ui: &Ui, tela: Rect, px: f32) {
        let area = ui.interact(tela, ui.scope_id().with("area"), Sense::DRAG);
        if area.drag_started_by(PointerButton::Primary)
            && let Some(p) = ui.input(|e| e.pointer.press_origin())
        {
            self.apertar(i, ui, p);
            // A tela raiz é desenhada antes das outras e só veria a mudança no próximo evento.
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
        if let Some(gesto) = self.gesto
            && self.selecao.is_some_and(|(t, _)| t == i)
        {
            self.arrastar(gesto, &area, ui, tela, px);
        }
        let cursor = area
            .hover_pos()
            .map_or(CursorIcon::Crosshair, |p| self.cursor(i, p));
        area.on_hover_cursor(cursor);
    }

    fn apertar(&mut self, i: usize, ui: &Ui, p: Pos2) {
        self.cores_abertas = false;
        if self.escrevendo.is_some() {
            self.terminar_texto(ui);
            return;
        }
        self.antes = self.quadro.marcas.clone();
        if let Some(sel) = self.recorte_em(i) {
            if sel.contains(p) && self.ferramenta != Ferramenta::Selecionar {
                self.desenhar_em(p);
                return;
            }
            if self.ferramenta == Ferramenta::Selecionar {
                if let Some((n, ponto)) = self.ponto_escolhido(p) {
                    self.gesto = Some(Gesto::Puxar(n, ponto));
                    return;
                }
                self.escolhida = self.quadro.em(p).filter(|_| sel.contains(p));
                if let Some(n) = self.escolhida {
                    self.estilo = self.quadro.marcas[n].estilo;
                    self.gesto = Some(Gesto::Mover(n, p));
                    return;
                }
            }
            self.gesto = Arraste::em(sel, p).map(Gesto::Recortar);
        }
        // Com marcações feitas, clicar fora não recomeça o recorte: elas se perderiam.
        if self.gesto.is_none() && self.quadro.marcas.is_empty() {
            self.selecao = Some((i, Rect::from_min_max(p, p)));
            self.gesto = Some(Gesto::Recortar(Arraste::nova_selecao()));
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
            Ferramenta::Texto => {
                // Clicar em um texto pronto volta a editá-lo.
                let pronto = self
                    .quadro
                    .em(p)
                    .filter(|&n| matches!(self.quadro.marcas[n].forma, Forma::Texto(_)));
                if let Some(n) = pronto {
                    self.estilo = self.quadro.marcas[n].estilo;
                    self.escrevendo = Some(n);
                    return;
                }
                Forma::Texto(String::new())
            }
        };
        let n = self.quadro.marcas.len();
        if matches!(forma, Forma::Texto(_)) {
            self.escrevendo = Some(n);
        } else {
            self.gesto = Some(Gesto::Puxar(n, 1));
        }
        self.quadro.marcas.push(Marca::nova(forma, p, self.estilo));
    }

    fn arrastar(&mut self, gesto: Gesto, area: &Response, ui: &Ui, tela: Rect, px: f32) {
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
        let Some((i, r)) = &mut self.selecao else {
            return;
        };
        if let Some(p) = solto.or(area.interact_pointer_pos()) {
            match gesto {
                Gesto::Recortar(a) => *r = a.aplicar(*r, p, tela, px),
                Gesto::Mover(n, ultimo) => {
                    self.quadro.marcas[n].mover(p - ultimo);
                    self.gesto = Some(Gesto::Mover(n, p));
                }
                Gesto::Puxar(n, ponto) => self.quadro.marcas[n].mover_ponto(ponto, p, shift),
            }
        }
        if solto.is_some() || !ui.input(|e| e.pointer.primary_down()) {
            self.gesto = None;
            if matches!(gesto, Gesto::Recortar(_)) {
                let (i, r) = (*i, normalizar(*r));
                self.selecao = self.pixels(i, r).map(|_| (i, r));
            } else {
                self.quadro.registrar(std::mem::take(&mut self.antes));
                if self
                    .escolhida
                    .is_some_and(|n| n >= self.quadro.marcas.len())
                {
                    self.escolhida = None;
                }
            }
            ui.ctx().request_repaint_of(ViewportId::ROOT);
        }
    }

    fn cursor(&self, i: usize, p: Pos2) -> CursorIcon {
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
        let Some(sel) = self.recorte_em(i) else {
            return sem_recorte;
        };
        if sel.contains(p) {
            match self.ferramenta {
                Ferramenta::Selecionar if self.ponto_escolhido(p).is_some() => {
                    return CursorIcon::Crosshair;
                }
                Ferramenta::Selecionar if self.quadro.em(p).is_some() => {
                    return CursorIcon::PointingHand;
                }
                Ferramenta::Selecionar => {}
                Ferramenta::Texto => return CursorIcon::Text,
                _ => return CursorIcon::Crosshair,
            }
        }
        Arraste::em(sel, p).map_or(sem_recorte, Arraste::cursor)
    }

    fn concluir(&mut self, destino: Destino, ui: &Ui) {
        self.terminar_texto(ui);
        let Some((i, sel)) = self.selecao else { return };
        let Some([x, y, w, h]) = self.pixels(i, normalizar(sel)) else {
            return;
        };
        let tela = &self.telas[i];
        let mut recorte = imageops::crop_imm(&tela.imagem, x, y, w, h).to_image();
        if !self.quadro.marcas.is_empty() {
            let escala = tela.imagem.width() as f32 / tela.area.width();
            let origem = vec2(x as f32, y as f32);
            gravar(ui.ctx(), &self.quadro.marcas, origem, escala, &mut recorte);
        }
        *self.resultado = Some((destino, recorte));
        self.fechar(ui);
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
        let moldura = Frame::popup(ui.style()).inner_margin(20.0);
        Modal::new(Id::unique("descartar"))
            .frame(moldura)
            .show(ui.ctx(), |ui| {
                ui.set_width(300.0);
                ui.heading("Descartar o print?");
                ui.add_space(6.0);
                ui.label("As marcações que você fez serão perdidas.");
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let descartar = ui.button("Descartar");
                    if ui.memory(|m| m.focused().is_none()) {
                        descartar.request_focus();
                    }
                    if descartar.clicked() {
                        self.fechar(ui);
                    }
                    if ui.button("Continuar editando").clicked() {
                        self.confirmando = false;
                    }
                });
            });
    }

    fn fechar(&mut self, ui: &Ui) {
        self.saindo = true;
        preferencias::guardar(self.estilo);
        ui.ctx()
            .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
    }
}

impl eframe::App for App<'_> {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.mostrar_tela(0, ui);
        for i in 1..self.telas.len() {
            let id = ViewportId::from_hash_of(("tela", i));
            ui.ctx()
                .clone()
                .show_viewport_immediate(id, janela(i), |ui, _| self.mostrar_tela(i, ui));
        }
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

fn normalizar(r: Rect) -> Rect {
    Rect::from_two_pos(r.min, r.max)
}
