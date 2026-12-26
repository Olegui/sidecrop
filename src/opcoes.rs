//! Janela de opções (só no Windows). Roda em processo próprio; ao fechar, o residente relê o que mudou.

use std::error::Error;
use std::process::Command;
use std::ptr::null;

use eframe::egui::{
    self, Align, CentralPanel, Color32, ComboBox, CornerRadius, Event, Frame, Key, Layout, Panel,
    RichText, Stroke, Theme, Ui, Vec2, ViewportBuilder, ViewportCommand, vec2,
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
const TAMANHO: Vec2 = vec2(480.0, 540.0);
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
                .with_inner_size(TAMANHO)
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
    .collect::<Vec<_>>()
    .join("+")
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
        s.spacing.icon_width = 18.0;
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
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().interact_size.y = 0.0;
                ui.label(t.criado_por);
                ui.label(RichText::new("Assan Tech").color(Color32::WHITE));
                ui.label(RichText::new("·").color(APAGADO));
                let nome = SITE.trim_start_matches("https://");
                if ui.link(RichText::new(nome).underline()).clicked() {
                    // O Explorer entrega o endereço ao navegador padrão.
                    if let Err(e) = Command::new("explorer").arg(SITE).spawn() {
                        crate::erro(&e.to_string());
                    }
                }
            });
            let versao = env!("CARGO_PKG_VERSION");
            let texto = format!("Sidecrop {versao} · {}", t.icones_e_fonte);
            ui.label(RichText::new(texto).color(APAGADO));
            if let Some(v) = self.nova {
                let texto = t.atualizar_para.replace("{}", &v.to_string());
                if ui.link(RichText::new(texto).underline()).clicked() {
                    *self.atualizar = true;
                    self.cancelar(ui);
                }
            }
        });
        CentralPanel::default().frame(margem).show(ui, |ui| {
            secao(ui, t.atalhos);
            for (i, nome) in [t.capturar, t.gravar_tela].into_iter().enumerate() {
                linha(ui, nome, |ui| self.atalho(ui, i, nome));
                if let Some((n, motivo)) = self.erro
                    && n == i
                {
                    ui.label(RichText::new(motivo).color(ERRO));
                }
            }
            ui.add_space(16.0);
            secao(ui, t.geral);
            ui.checkbox(&mut self.valores.som, t.gravar_som);
            ui.checkbox(&mut self.valores.abrir_com_windows, t.abrir_com_windows);
            ui.checkbox(
                &mut self.valores.procurar_atualizacoes,
                t.procurar_atualizacoes,
            );
            linha(ui, t.idioma, |ui| {
                ComboBox::from_id_salt("idioma")
                    .width(200.0)
                    .height(400.0)
                    .selected_text(IDIOMAS[self.valores.idioma].nome)
                    .show_ui(ui, |ui| {
                        for (i, l) in IDIOMAS.iter().enumerate() {
                            ui.selectable_value(&mut self.valores.idioma, i, l.nome);
                        }
                    });
            });
        });
    }

    /// O botão mostra o atalho; clicado, espera o novo.
    fn atalho(&mut self, ui: &mut Ui, i: usize, nome: &str) {
        let esperando = self.escolha.as_ref().is_some_and(|e| e.qual == i);
        let texto = if esperando {
            RichText::new(t().pressione).color(APAGADO)
        } else {
            RichText::new(escrever(self.valores.atalhos[i]))
        };
        let r = ui.add_sized([200.0, barra::BOTAO], egui::Button::new(texto));
        r.widget_info(|| {
            let texto = format!("{nome}: {}", escrever(self.valores.atalhos[i]));
            egui::WidgetInfo::labeled(egui::Role::Button, true, texto)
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

fn secao(ui: &mut Ui, nome: &str) {
    ui.label(RichText::new(nome).color(APAGADO));
}

/// O nome à esquerda e o controle à direita.
fn linha(ui: &mut Ui, nome: &str, controle: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(nome);
        ui.with_layout(Layout::right_to_left(Align::Center), controle);
    });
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
}
