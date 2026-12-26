//! Janela de opções (só no Windows). Roda em processo próprio; ao fechar, o residente relê o que mudou.

use std::error::Error;
use std::process::Command;
use std::ptr::null;

use eframe::egui::{
    self, Align, Align2, CentralPanel, Color32, ComboBox, CornerRadius, Event, Frame, Key, Layout,
    Margin, Painter, Panel, Rect, RichText, Role, Sense, Stroke, StrokeKind, Theme, Ui, UiBuilder,
    Vec2, ViewportBuilder, ViewportCommand, WidgetInfo, pos2, vec2,
};
use global_hotkey::{
    GlobalHotKeyManager,
    hotkey::{Code, HotKey, Modifiers},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows_sys::core::{PCWSTR, w};

use crate::app::perguntar_descarte;
use crate::atualizacao::Versao;
use crate::barra::{self, NEUTRO, PRINCIPAL, botao_de_texto};
use crate::idioma::{self, IDIOMAS, t};
use crate::inicializacao;
use crate::preferencias::{self, ATUALIZAR, SOM};
use crate::sinal::Sinal;

/// Existe enquanto um atalho está sendo escolhido, para o residente não obedecer às teclas.
pub const ESCOLHENDO: PCWSTR = w!("Sidecrop.escolhendo");
const SITE: &str = "https://assantech.com.br";
const TAMANHO: Vec2 = vec2(480.0, 536.0);
/// O que o aviso de versão nova acrescenta à altura.
const AVISO: f32 = 44.0;
const LINHA: f32 = 44.0;
const CARTAO: Color32 = Color32::from_gray(36);
const MARCA: Color32 = Color32::from_rgb(0xe5, 0x26, 0x2b);
const ICONE_CAPTURAR: char = '\u{f2f9}'; // screenshot_line
const ICONE_GRAVAR: char = '\u{f567}'; // video_line
const ICONE_SOM: char = '\u{f581}'; // volume_line
const ICONE_WINDOWS: char = '\u{f5d1}'; // windows_line
const ICONE_ATUALIZAR: char = '\u{f24d}'; // refresh_2_line
const ICONE_IDIOMA: char = '\u{f4c1}'; // translate_2_line
const ICONE_ABRIR: char = '\u{ece9}'; // down_line
const ICONE_EDITAR: char = '\u{ed33}'; // edit_2_line
const ICONE_SITE: char = '\u{ed73}'; // external_link_line
const APAGADO: Color32 = Color32::from_gray(160);
const ERRO: Color32 = Color32::from_rgb(255, 140, 130);

/// Com este código de saída, a janela pede ao residente que atualize o programa.
pub const PEDIU_ATUALIZACAO: i32 = 10;

pub fn executar() -> Result<(), Box<dyn Error>> {
    let nova = std::env::args().nth(2).and_then(|v| Versao::ler(&v));
    let mut atualizar = false;
    let icone = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"))?;
    eframe::run_native(
        "Sidecrop.opcoes",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_title(titulo())
                .with_icon(icone)
                .with_inner_size(tamanho(nova))
                .with_resizable(false)
                .with_maximize_button(false),
            centered: true,
            ..Default::default()
        },
        Box::new(|cc| {
            preparar(&cc.egui_ctx);
            Ok(Box::new(Opcoes::nova(nova, &mut atualizar)))
        }),
    )?;
    if atualizar {
        std::process::exit(PEDIU_ATUALIZACAO);
    }
    Ok(())
}

fn tamanho(nova: Option<Versao>) -> Vec2 {
    TAMANHO + vec2(0.0, if nova.is_some() { AVISO } else { 0.0 })
}

/// Traz para a frente a janela já aberta.
pub fn mostrar() {
    let nome: Vec<u16> = titulo().encode_utf16().chain([0]).collect();
    // SAFETY: `nome` termina em zero, e uma janela nula é ignorada.
    unsafe {
        let j = FindWindowW(null(), nome.as_ptr());
        ShowWindow(j, SW_RESTORE);
        SetForegroundWindow(j);
    }
}

/// "Ctrl+Shift+F9", com os nomes das teclas no idioma em uso.
pub fn escrever(a: HotKey) -> String {
    teclas(a).join("+")
}

fn teclas(a: HotKey) -> Vec<String> {
    let t = t();
    let tecla = a.key.to_string();
    let tecla = match a.key {
        Code::PrintScreen => t.tecla_print,
        _ => tecla.trim_start_matches("Key").trim_start_matches("Digit"),
    };
    [
        (Modifiers::CONTROL, t.tecla_ctrl),
        (Modifiers::ALT, "Alt"),
        (Modifiers::SHIFT, t.tecla_shift),
    ]
    .into_iter()
    .filter(|(m, _)| a.mods.contains(*m))
    .map(|(_, nome)| nome)
    .chain([tecla])
    .map(str::to_owned)
    .collect()
}

fn titulo() -> String {
    format!("Sidecrop - {}", t().opcoes)
}

/// Fontes e cores, as mesmas da barra.
fn preparar(ctx: &egui::Context) {
    // Os nomes dos idiomas aparecem na escrita de cada um.
    ctx.set_fonts(barra::fontes_de(std::iter::once(t()).chain(&IDIOMAS)));
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.override_font_id = Some(barra::letra());
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.interact_size.y = barra::BOTAO;
        s.spacing.icon_width = 16.0;
        s.spacing.button_padding.x = barra::FOLGA;
        let v = &mut s.visuals;
        v.panel_fill = barra::FUNDO;
        v.window_fill = barra::FUNDO;
        v.window_stroke = Stroke::new(1.0, barra::BORDA);
        v.hyperlink_color = Color32::WHITE;
        v.selection.bg_fill = Color32::from_gray(80);
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let w = &mut v.widgets;
        for (e, fundo) in [
            (&mut w.noninteractive, 28),
            (&mut w.inactive, 44),
            (&mut w.hovered, 58),
            (&mut w.active, 44),
            (&mut w.open, 58),
        ] {
            e.bg_fill = Color32::from_gray(fundo);
            e.weak_bg_fill = e.bg_fill;
            e.bg_stroke = Stroke::new(1.0, barra::BORDA);
            e.fg_stroke = Stroke::new(1.5, barra::CLARO);
            e.corner_radius = CornerRadius::same(6);
            e.expansion = 0.0;
        }
    });
}

#[derive(Clone, PartialEq)]
struct Valores {
    /// O do print e o do vídeo.
    atalhos: [HotKey; 2],
    som: bool,
    procurar_atualizacoes: bool,
    abrir_com_windows: bool,
    idioma: usize,
}

struct Opcoes<'a> {
    nova: Option<Versao>,
    /// Pedido para atualizar ao fechar.
    atualizar: &'a mut bool,
    guardados: Valores,
    valores: Valores,
    escolha: Option<Escolha>,
    /// O atalho recusado e o motivo.
    erro: Option<(usize, &'static str)>,
    confirmando: bool,
    saindo: bool,
}

/// O atalho que está sendo trocado.
struct Escolha {
    qual: usize,
    /// Código da tecla apertada e o que ela dá; só vale quando ela é solta.
    apertado: Option<(i32, Result<HotKey, &'static str>)>,
    _sinal: Sinal,
}

impl<'a> Opcoes<'a> {
    fn nova(nova: Option<Versao>, atualizar: &'a mut bool) -> Self {
        let guardados = Valores {
            atalhos: preferencias::atalhos(),
            som: preferencias::ligada(SOM),
            procurar_atualizacoes: preferencias::ligada(ATUALIZAR),
            abrir_com_windows: inicializacao::ligada(inicializacao::NOME),
            idioma: idioma::atual(),
        };
        Self {
            nova,
            atualizar,
            valores: guardados.clone(),
            guardados,
            escolha: None,
            erro: None,
            confirmando: false,
            saindo: false,
        }
    }

    fn mostrar(&mut self, ui: &mut Ui) {
        let t = t();
        let margem = Frame::new().fill(barra::FUNDO).inner_margin(20.0);
        Panel::top("titulo")
            .frame(margem.inner_margin(vec2(20.0, 12.0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    logo(ui.painter(), r);
                    ui.label(RichText::new(t.opcoes).size(18.0).color(Color32::WHITE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if botao_de_texto(ui, t.salvar, PRINCIPAL).clicked() {
                            self.salvar(ui);
                        }
                        if botao_de_texto(ui, t.cancelar, NEUTRO).clicked() {
                            self.cancelar(ui);
                        }
                    });
                });
            });
        Panel::bottom("creditos").frame(margem).show(ui, |ui| {
            if let Some(v) = self.nova {
                let texto = t.atualizar_para.replace("{}", &v.to_string());
                let icone = RichText::new(ICONE_ATUALIZAR).font(barra::letra_de_icone(16.0));
                let largura = ui.available_width();
                let r = ui.add_sized(
                    [largura, barra::BOTAO],
                    egui::Button::new((icone, texto.as_str())),
                );
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &texto));
                if r.clicked() {
                    *self.atualizar = true;
                    self.cancelar(ui);
                }
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().interact_size.y = 0.0;
                ui.label(RichText::new(t.criado_por).color(APAGADO));
                ui.label("Assan Tech");
                ui.label(RichText::new("·").color(APAGADO));
                let nome = SITE.trim_start_matches("https://");
                if ui.link(nome).clicked() {
                    // O Explorer entrega o endereço ao navegador padrão.
                    if let Err(e) = Command::new("explorer").arg(SITE).spawn() {
                        crate::erro(&e.to_string());
                    }
                }
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                barra::icone(ui.painter(), r, APAGADO, ICONE_SITE, 14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let versao = concat!("Sidecrop ", env!("CARGO_PKG_VERSION"));
                    ui.label(RichText::new(versao).color(APAGADO));
                });
            });
        });
        CentralPanel::default().frame(margem).show(ui, |ui| {
            cartao(ui, t.atalhos, |ui| {
                let linhas = [(ICONE_CAPTURAR, t.capturar), (ICONE_GRAVAR, t.gravar_tela)];
                for (i, (icone, nome)) in linhas.into_iter().enumerate() {
                    linha(ui, icone, nome, |ui| self.atalho(ui, i, nome));
                    if let Some((n, motivo)) = self.erro
                        && n == i
                    {
                        let margem = Margin {
                            left: 46,
                            right: 14,
                            top: 0,
                            bottom: 12,
                        };
                        Frame::new().inner_margin(margem).show(ui, |ui| {
                            ui.label(RichText::new(motivo).color(ERRO));
                        });
                    }
                }
            });
            ui.add_space(12.0);
            cartao(ui, t.geral, |ui| {
                let v = &mut self.valores;
                chave(ui, ICONE_SOM, t.gravar_som, &mut v.som);
                chave(
                    ui,
                    ICONE_WINDOWS,
                    t.abrir_com_windows,
                    &mut v.abrir_com_windows,
                );
                chave(
                    ui,
                    ICONE_ATUALIZAR,
                    t.procurar_atualizacoes,
                    &mut v.procurar_atualizacoes,
                );
                linha(ui, ICONE_IDIOMA, t.idioma, |ui| {
                    ComboBox::from_id_salt("idioma")
                        .width(180.0)
                        .height(400.0)
                        .selected_text(IDIOMAS[v.idioma].nome)
                        .icon(|ui, r, _, _| {
                            barra::icone(ui.painter(), r, barra::CLARO, ICONE_ABRIR, 16.0);
                        })
                        .show_ui(ui, |ui| {
                            for (i, l) in IDIOMAS.iter().enumerate() {
                                ui.selectable_value(&mut v.idioma, i, l.nome);
                            }
                        });
                });
            });
        });
    }

    /// O botão mostra o atalho; clicado, espera o novo.
    fn atalho(&mut self, ui: &mut Ui, i: usize, nome: &str) {
        let esperando = self.escolha.as_ref().is_some_and(|e| e.qual == i);
        let r = if esperando {
            let texto = RichText::new(t().pressione).color(APAGADO);
            let r = ui.add(
                egui::Button::new(texto)
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE),
            );
            marcas_de_corte(ui.painter(), r.rect);
            r
        } else {
            teclado(ui, teclas(self.valores.atalhos[i]))
        };
        r.widget_info(|| {
            let texto = format!("{nome}: {}", escrever(self.valores.atalhos[i]));
            WidgetInfo::labeled(Role::Button, true, texto)
        });
        if r.clicked() {
            self.erro = None;
            // Solta a escolha anterior antes de criar a outra.
            self.escolha = None;
            self.escolha = (!esperando).then(|| Escolha {
                qual: i,
                apertado: None,
                _sinal: Sinal::novo(ESCOLHENDO),
            });
        }
    }

    /// Lê direto o estado das teclas: um atalho em uso nunca chega à janela como tecla.
    fn escolher(&mut self, ui: &Ui) {
        let Some(e) = &mut self.escolha else { return };
        let (qual, parou) = (e.qual, ui.input(|i| i.viewport().focused) == Some(false));
        if let Some((codigo, novo)) = e.apertado {
            // Só ao soltar, para o residente ainda ver que era uma escolha.
            if !apertada(codigo) {
                self.escolha = None;
                match novo.and_then(|a| self.conferir(qual, a)) {
                    Ok(a) => self.valores.atalhos[qual] = a,
                    Err(motivo) => self.erro = Some((qual, motivo)),
                }
            }
        } else if parou || apertada(VK_ESCAPE.into()) {
            self.escolha = None;
        } else {
            e.apertado = (0..=0xFF)
                .find(|&c| nome_da_tecla(c).is_some() && apertada(c))
                .and_then(|c| Some((c, montar(c, modificadores()?)?)));
        }
        ui.input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)));
        });
        ui.ctx().request_repaint();
    }

    fn conferir(&self, qual: usize, novo: HotKey) -> Result<HotKey, &'static str> {
        if self.valores.atalhos[1 - qual] == novo {
            return Err(t().atalho_repetido);
        }
        // Os que já são do Sidecrop estão ocupados por ele mesmo.
        if self.guardados.atalhos.contains(&novo) {
            return Ok(novo);
        }
        GlobalHotKeyManager::new()
            .and_then(|g| {
                g.register(novo)?;
                g.unregister(novo)
            })
            .map(|()| novo)
            .map_err(|_| t().atalho_em_uso)
    }

    fn salvar(&mut self, ui: &Ui) {
        let (novo, antes) = (&self.valores, &self.guardados);
        if novo.atalhos != antes.atalhos {
            preferencias::guardar_atalhos(novo.atalhos);
        }
        if novo.som != antes.som {
            preferencias::ligar(SOM, novo.som);
        }
        if novo.procurar_atualizacoes != antes.procurar_atualizacoes {
            preferencias::ligar(ATUALIZAR, novo.procurar_atualizacoes);
        }
        if novo.abrir_com_windows != antes.abrir_com_windows
            && let Err(e) = inicializacao::definir(inicializacao::NOME, novo.abrir_com_windows)
        {
            crate::erro(&format!("{}\n{e}", t().erro_abrir_com_windows));
        }
        if novo.idioma != antes.idioma {
            idioma::definir(novo.idioma);
        }
        self.fechar(ui);
    }

    fn cancelar(&mut self, ui: &Ui) {
        self.escolha = None;
        if self.valores == self.guardados {
            self.fechar(ui);
        } else {
            self.confirmando = true;
        }
    }

    fn fechar(&mut self, ui: &Ui) {
        self.saindo = true;
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
}

impl eframe::App for Opcoes<'_> {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let esc = self.escolha.is_none() && ui.input(|i| i.key_pressed(Key::Escape));
        self.escolher(ui);
        if ui.input(|i| i.viewport().close_requested()) && !self.saindo {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.cancelar(ui);
        } else if esc && !self.confirmando && !egui::Popup::is_any_open(ui.ctx()) {
            self.cancelar(ui);
        }
        self.mostrar(ui);
        if self.confirmando {
            let t = t();
            match perguntar_descarte(ui, t.descartar_opcoes, t.descartar_opcoes_texto) {
                Some(true) => self.fechar(ui),
                Some(false) => {
                    self.confirmando = false;
                    *self.atualizar = false;
                }
                None => {}
            }
        }
    }
}

/// O logo, sem o fundo.
fn logo(p: &Painter, r: Rect) {
    // Coordenadas de assets/logo.svg, da ponta de um traço à outra.
    let traco = |a: [f32; 4], canto: f32, cor| {
        let [x0, y0, x1, y1] = a.map(|v| (v - 27.0) / 202.0 * r.width());
        let r = Rect::from_min_max(r.min + vec2(x0, y0), r.min + vec2(x1, y1));
        p.rect_filled(r, canto / 202.0 * r.width().max(r.height()), cor);
    };
    traco([65.0, 27.0, 95.0, 229.0], 15.0, Color32::WHITE);
    traco([27.0, 65.0, 229.0, 95.0], 15.0, Color32::WHITE);
    traco([42.0, 152.0, 200.0, 200.0], 0.0, barra::FUNDO);
    traco([152.0, 42.0, 200.0, 200.0], 0.0, barra::FUNDO);
    traco([27.0, 161.0, 191.0, 191.0], 15.0, MARCA);
    traco([161.0, 27.0, 191.0, 191.0], 15.0, MARCA);
}

/// As quinas de um recorte: aqui, o atalho que está sendo escolhido.
fn marcas_de_corte(p: &Painter, r: Rect) {
    let traco = Stroke::new(2.0, MARCA);
    for (canto, x, y) in [
        (r.left_top(), 8.0, 8.0),
        (r.right_top(), -8.0, 8.0),
        (r.left_bottom(), 8.0, -8.0),
        (r.right_bottom(), -8.0, -8.0),
    ] {
        p.line(
            vec![canto + vec2(x, 0.0), canto, canto + vec2(0.0, y)],
            traco,
        );
    }
}

fn cartao(ui: &mut Ui, nome: &str, linhas: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(nome).color(APAGADO));
    Frame::new()
        .fill(CARTAO)
        .stroke(Stroke::new(1.0, Color32::from_gray(50)))
        .corner_radius(10)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            linhas(ui);
        });
}

/// O espaço de uma linha do cartão, separada da anterior por um traço.
fn faixa(ui: &mut Ui, sentido: Sense) -> egui::Response {
    let (r, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), LINHA), sentido);
    if r.min.y > ui.max_rect().min.y {
        let traco = Stroke::new(1.0, Color32::from_gray(50));
        ui.painter().hline(r.min.x + 46.0..=r.max.x, r.min.y, traco);
    }
    resposta
}

fn icone_da_linha(ui: &Ui, linha: Rect, icone: char) {
    let r = Rect::from_center_size(
        linha.left_center() + vec2(24.0, 0.0),
        Vec2::splat(barra::ICONE),
    );
    let cor = Color32::from_gray(205);
    barra::icone(ui.painter(), r, cor, icone, barra::ICONE);
}

/// O nome à esquerda e o controle à direita.
fn linha(ui: &mut Ui, icone: char, nome: &str, controle: impl FnOnce(&mut Ui)) {
    let r = faixa(ui, Sense::hover()).rect;
    icone_da_linha(ui, r, icone);
    let dentro = Rect::from_min_max(r.min + vec2(46.0, 0.0), r.max - vec2(14.0, 0.0));
    let lugar = UiBuilder::new()
        .max_rect(dentro)
        .layout(Layout::left_to_right(Align::Center));
    ui.scope_builder(lugar, |ui| {
        ui.label(nome);
        ui.with_layout(Layout::right_to_left(Align::Center), controle);
    });
}

/// Liga e desliga; a linha inteira é clicável.
fn chave(ui: &mut Ui, icone: char, nome: &str, ligada: &mut bool) {
    let mut resposta = faixa(ui, Sense::click());
    if resposta.clicked() {
        *ligada = !*ligada;
        resposta.mark_changed();
    }
    let r = resposta.rect;
    if resposta.hovered() || resposta.has_focus() {
        ui.painter()
            .rect_filled(r.shrink(4.0), 7.0, Color32::from_gray(44));
    }
    if resposta.has_focus() {
        let traco = Stroke::new(1.5, Color32::WHITE);
        ui.painter()
            .rect_stroke(r.shrink(4.0), 7.0, traco, StrokeKind::Inside);
    }
    icone_da_linha(ui, r, icone);
    ui.painter().text(
        r.left_center() + vec2(46.0, 0.0),
        Align2::LEFT_CENTER,
        nome,
        barra::letra(),
        barra::CLARO,
    );
    let quanto = ui.ctx().animate_bool(resposta.id, *ligada);
    let trilho = Rect::from_center_size(r.right_center() - vec2(32.0, 0.0), vec2(36.0, 20.0));
    let fundo = Color32::from_gray(66).lerp_to_gamma(barra::CLARO, quanto);
    let bola = Color32::from_gray(190).lerp_to_gamma(barra::FUNDO, quanto);
    ui.painter().rect_filled(trilho, 10.0, fundo);
    let x = trilho.min.x + 10.0 + 16.0 * quanto;
    ui.painter()
        .circle_filled(pos2(x, trilho.center().y), 7.0, bola);
    resposta.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, *ligada, nome));
}

/// Um botão com o desenho das teclas do atalho e um lápis.
fn teclado(ui: &mut Ui, teclas: Vec<String>) -> egui::Response {
    const LAPIS: f32 = 16.0;
    const VAO: f32 = 4.0;
    let textos: Vec<_> = teclas
        .into_iter()
        .map(|t| ui.painter().layout_no_wrap(t, barra::letra(), barra::CLARO))
        .collect();
    let largura = |i: usize| (textos[i].size().x + 16.0).max(26.0);
    let total: f32 = (0..textos.len()).map(|i| largura(i) + VAO).sum();
    let (r, resposta) =
        ui.allocate_exact_size(vec2(total + LAPIS + 10.0, barra::BOTAO), Sense::click());
    if resposta.hovered() || resposta.has_focus() {
        ui.painter().rect_filled(r, 7.0, Color32::from_gray(50));
    }
    if resposta.has_focus() {
        let traco = Stroke::new(1.5, Color32::WHITE);
        ui.painter().rect_stroke(r, 7.0, traco, StrokeKind::Inside);
    }
    let mut x = r.min.x + 5.0;
    for (i, texto) in textos.iter().enumerate() {
        let tecla = Rect::from_min_size(pos2(x, r.min.y + 4.0), vec2(largura(i), 23.0));
        // A borda de baixo, mais grossa, dá a altura da tecla.
        ui.painter()
            .rect_filled(tecla.translate(vec2(0.0, 2.0)), 5.0, Color32::from_gray(88));
        ui.painter().rect_filled(tecla, 5.0, Color32::from_gray(62));
        let canto = tecla.center() - texto.size() / 2.0;
        ui.painter().galley(canto, texto.clone(), barra::CLARO);
        x += largura(i) + VAO;
    }
    let lapis = Rect::from_min_size(
        pos2(x + 2.0, r.center().y - LAPIS / 2.0),
        Vec2::splat(LAPIS),
    );
    let cor = if resposta.hovered() {
        barra::CLARO
    } else {
        APAGADO
    };
    barra::icone(ui.painter(), lapis, cor, ICONE_EDITAR, LAPIS);
    resposta
}

fn apertada(codigo: i32) -> bool {
    // SAFETY: só lê o estado de uma tecla.
    unsafe { GetAsyncKeyState(codigo) < 0 }
}

/// `None` com a tecla Windows: esses atalhos são do sistema.
fn modificadores() -> Option<Modifiers> {
    if apertada(VK_LWIN.into()) || apertada(VK_RWIN.into()) {
        return None;
    }
    Some(
        [
            (VK_CONTROL, Modifiers::CONTROL),
            (VK_MENU, Modifiers::ALT),
            (VK_SHIFT, Modifiers::SHIFT),
        ]
        .into_iter()
        .filter(|(c, _)| apertada((*c).into()))
        .fold(Modifiers::empty(), |a, (_, m)| a | m),
    )
}

/// O nome, para o `HotKey`, das teclas que podem virar atalho; o código é o do Windows.
fn nome_da_tecla(codigo: i32) -> Option<String> {
    Some(match codigo {
        0x30..=0x39 | 0x41..=0x5A => char::from(codigo as u8).to_string(),
        0x70..=0x87 => format!("F{}", codigo - 0x6F),
        0x2C => "PrintScreen".into(),
        0x13 => "Pause".into(),
        0x91 => "ScrollLock".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x2D => "Insert".into(),
        _ => return None,
    })
}

/// Recusa o que impediria de digitar nos outros programas.
fn montar(codigo: i32, mods: Modifiers) -> Option<Result<HotKey, &'static str>> {
    let tecla: HotKey = nome_da_tecla(codigo)?.parse().ok()?;
    let livre = matches!(codigo, 0x70..=0x87 | 0x2C | 0x13 | 0x91);
    if livre || mods.intersects(Modifiers::CONTROL | Modifiers::ALT) {
        Some(Ok(HotKey::new(Some(mods), tecla.key)))
    } else {
        Some(Err(t().atalho_simples))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_tecla_aceita_vira_atalho_e_volta_do_texto() {
        for codigo in (0..=0xFF).filter(|&c| nome_da_tecla(c).is_some()) {
            let a = montar(codigo, Modifiers::CONTROL).unwrap().unwrap();
            assert_eq!(a.to_string().parse::<HotKey>().unwrap(), a);
        }
    }

    #[test]
    fn tecla_de_digitar_precisa_de_ctrl_ou_alt() {
        let aceita = |c, m| montar(c, m).unwrap().is_ok();
        assert!(!aceita(0x41, Modifiers::empty()));
        assert!(!aceita(0x41, Modifiers::SHIFT));
        assert!(aceita(0x41, Modifiers::ALT));
        assert!(aceita(0x2C, Modifiers::empty()));
        assert!(aceita(0x78, Modifiers::SHIFT));
    }

    #[test]
    fn em_todo_idioma_a_janela_cabe_nos_textos_e_a_fonte_tem_as_letras() {
        for (n, l) in IDIOMAS.iter().enumerate() {
            idioma::usar(n);
            if l.precisa_de_fonte() && l.fonte().is_none() {
                continue;
            }
            let ctx = egui::Context::default();
            preparar(&ctx);
            let mut atualizar = false;
            let mut o = Opcoes::nova(Versao::ler("10.20.30"), &mut atualizar);
            o.valores.idioma = n;
            o.valores.atalhos = ["shift+control+alt+PrintScreen".parse().unwrap(); 2];
            o.erro = Some((1, t().atalho_em_uso));
            let tela = tamanho(o.nova);
            let mut formas = Vec::new();
            for _ in 0..3 {
                let entrada = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, tela)),
                    ..Default::default()
                };
                let mut saida = ctx.run_ui(entrada, |ui| o.mostrar(ui));
                saida.textures_delta.clear();
                formas = saida.shapes;
            }
            let textos: Vec<_> = formas
                .iter()
                .filter_map(|f| match &f.shape {
                    egui::Shape::Text(t) => Some((t, t.visual_bounding_rect(), f.clip_rect)),
                    _ => None,
                })
                .collect();
            assert!(textos.len() > 20, "{}", l.codigo);
            // O conteúdo termina antes do rodapé, mesmo com o aviso de atalho recusado.
            let rodape = tela.y - AVISO - 56.0;
            let baixo = formas.iter().filter_map(|f| match &f.shape {
                egui::Shape::Rect(r) if r.fill == CARTAO => Some(r.rect.max.y),
                _ => None,
            });
            assert!(baixo.fold(0.0, f32::max) <= rodape, "{}", l.codigo);
            for (i, (texto, r, corte)) in textos.iter().enumerate() {
                let nome = format!("{}: {}", l.codigo, texto.galley.text());
                assert!(
                    corte.expand(1.0).contains_rect(*r),
                    "{nome}: {r} em {corte}"
                );
                for s in &texto.galley.job.sections {
                    let trecho = &texto.galley.text()[s.byte_range.start.0..s.byte_range.end.0];
                    let completa = ctx.fonts_mut(|f| f.has_glyphs(&s.format.font_id, trecho));
                    assert!(completa, "{nome}: falta letra");
                }
                for (outro, r2, _) in &textos[..i] {
                    let junto = r.shrink(1.0).intersects(r2.shrink(1.0));
                    assert!(!junto, "{nome} sobre {}", outro.galley.text());
                }
            }
        }
        idioma::usar(0);
    }
}
