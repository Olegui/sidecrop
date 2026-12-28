//! Avisos, erros e perguntas com o visual do programa (só no Windows). Cada um roda em processo próprio, porque
//! quem avisa pode não ter janela.

use std::error::Error;
use std::process::Command;

use eframe::egui::{
    self, Align, CentralPanel, Color32, Frame, Key, Layout, Panel, RawInput, ScrollArea, Sense, Ui,
    Vec2, ViewportCommand, vec2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

use crate::barra::{self, PRINCIPAL, SECUNDARIO, botao_de_texto};
use crate::idioma::t;
use crate::moldura;

const LARGURA: f32 = 420.0;
const MARGEM: f32 = 20.0;
const ICONE: f32 = 24.0;
/// Um erro mais longo que isto rola.
const TEXTO_MAXIMO: f32 = 300.0;
/// Código de saída de quem aceitou a pergunta.
const ACEITOU: i32 = 10;
const ICONE_INFORMACAO: char = '\u{ef79}'; // information_line
const ICONE_ERRO: char = '\u{e937}'; // alert_line
const ICONE_ATUALIZAR: char = '\u{eced}'; // download_2_line

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Informacao,
    Erro,
    /// Pergunta se é para atualizar.
    Atualizar,
}

impl Tipo {
    const TODOS: [(Self, &str); 3] = [
        (Self::Informacao, "informacao"),
        (Self::Erro, "erro"),
        (Self::Atualizar, "atualizar"),
    ];
}

/// Mostra e espera fechar; devolve se a pergunta foi aceita.
pub fn mostrar(tipo: Tipo, texto: &str) -> bool {
    let nome = Tipo::TODOS.iter().find(|(t, _)| *t == tipo).map(|t| t.1);
    let codigo = std::env::current_exe()
        .and_then(|exe| {
            Command::new(exe)
                .arg(crate::AVISO)
                .args(nome)
                .arg(texto)
                .spawn()
        })
        .and_then(|mut janela| {
            // SAFETY: só autoriza o outro processo a vir para a frente.
            unsafe { AllowSetForegroundWindow(janela.id()) };
            janela.wait()
        })
        .map(|fim| fim.code());
    match codigo {
        Ok(Some(0)) => false,
        Ok(Some(ACEITOU)) => true,
        // A janela não abriu (sem placa de vídeo, por exemplo), e o aviso não pode se perder.
        _ => nativo(tipo, texto),
    }
}

fn nativo(tipo: Tipo, texto: &str) -> bool {
    let (nivel, botoes) = match tipo {
        Tipo::Informacao => (rfd::MessageLevel::Info, rfd::MessageButtons::Ok),
        Tipo::Erro => (rfd::MessageLevel::Error, rfd::MessageButtons::Ok),
        Tipo::Atualizar => (rfd::MessageLevel::Info, rfd::MessageButtons::YesNo),
    };
    rfd::MessageDialog::new()
        .set_level(nivel)
        .set_buttons(botoes)
        .set_title("Sidecrop")
        .set_description(texto)
        .show()
        == rfd::MessageDialogResult::Yes
}

/// O processo do aviso. Não devolve erro: quem o abriu vê o código de saída e mostra o do sistema.
pub fn executar() -> ! {
    let mut args = std::env::args().skip(2);
    let nome = args.next().unwrap_or_default();
    let tipo = Tipo::TODOS.iter().find(|(_, n)| *n == nome).map(|t| t.0);
    let codigo = match (tipo, args.next()) {
        (Some(tipo), Some(texto)) => match abrir(tipo, texto) {
            Ok(true) => ACEITOU,
            Ok(false) => 0,
            Err(_) => 1,
        },
        _ => 1,
    };
    std::process::exit(codigo)
}

fn abrir(tipo: Tipo, texto: String) -> Result<bool, Box<dyn Error>> {
    let mut aceitou = false;
    let tamanho = medir(&texto);
    eframe::run_native(
        "Sidecrop.aviso",
        eframe::NativeOptions {
            // Por cima, para não abrir atrás da tela escurecida do print.
            viewport: moldura::janela("Sidecrop".into(), tamanho)?.with_always_on_top(),
            centered: true,
            ..Default::default()
        },
        Box::new(|cc| {
            moldura::preparar(&cc.egui_ctx);
            moldura::arredondar(cc);
            Ok(Box::new(Aviso {
                tipo,
                texto,
                aceitou: &mut aceitou,
            }))
        }),
    )?;
    Ok(aceitou)
}

/// O tamanho da janela para o texto, calculado antes de ela existir.
fn medir(texto: &str) -> Vec2 {
    let ctx = egui::Context::default();
    moldura::preparar(&ctx);
    let mut alto = 0.0;
    let mut saida = ctx.run_ui(RawInput::default(), |ui| {
        let largura = LARGURA - 2.0 * MARGEM - ICONE - 12.0;
        let g = ui
            .painter()
            .layout(texto.to_owned(), barra::letra(), Color32::WHITE, largura);
        // A altura da linha muda um pouco com a escala da tela.
        alto = g.size().y + g.rows.len() as f32;
    });
    saida.textures_delta.clear();
    let texto = alto.clamp(ICONE, TEXTO_MAXIMO);
    vec2(
        LARGURA,
        (moldura::TOPO + 12.0 + texto + MARGEM + barra::BOTAO + MARGEM).ceil(),
    )
}

struct Aviso<'a> {
    tipo: Tipo,
    texto: String,
    aceitou: &'a mut bool,
}

impl Aviso<'_> {
    fn mostrar(&mut self, ui: &mut Ui) {
        let mut fechar = moldura::topo(ui, false) || ui.input(|i| i.key_pressed(Key::Escape));
        let margem = Frame::new().fill(barra::FUNDO).inner_margin(MARGEM);
        Panel::bottom("botoes")
            .frame(margem)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let t = t();
                    let pergunta = self.tipo == Tipo::Atualizar;
                    let nome = if pergunta { t.atualizar } else { "OK" };
                    let principal = botao_de_texto(ui, nome, PRINCIPAL);
                    if ui.memory(|m| m.focused().is_none()) {
                        principal.request_focus();
                    }
                    if principal.clicked() {
                        *self.aceitou = pergunta;
                        fechar = true;
                    }
                    if pergunta && botao_de_texto(ui, t.agora_nao, SECUNDARIO).clicked() {
                        fechar = true;
                    }
                });
            });
        let mut margem = margem;
        margem.inner_margin.top = 12;
        margem.inner_margin.bottom = 0;
        CentralPanel::default().frame(margem).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(ICONE), Sense::hover());
                let (icone, cor) = match self.tipo {
                    Tipo::Informacao => (ICONE_INFORMACAO, barra::CLARO),
                    Tipo::Erro => (ICONE_ERRO, Color32::from_rgb(255, 140, 130)),
                    Tipo::Atualizar => (ICONE_ATUALIZAR, barra::CLARO),
                };
                // Na altura da primeira linha do texto.
                let r = r.translate(vec2(0.0, -4.0));
                barra::icone(ui.painter(), r, cor, icone, ICONE);
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        // Um texto de uma linha fica na altura do ícone.
                        let g = ui.painter().layout(
                            self.texto.clone(),
                            barra::letra(),
                            barra::CLARO,
                            ui.available_width(),
                        );
                        ui.add_space(((ICONE - g.size().y) / 2.0).max(0.0));
                        ui.label(g);
                    });
            });
        });
        if fechar {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

impl eframe::App for Aviso<'_> {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.mostrar(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idioma::{IDIOMAS, travar, usar};

    #[test]
    fn em_todo_idioma_os_avisos_cabem_na_janela() {
        let _trava = travar();
        for (n, l) in IDIOMAS.iter().enumerate() {
            usar(n);
            if l.precisa_de_fonte() && l.fonte().is_none() {
                continue;
            }
            for (tipo, texto) in [
                (Tipo::Informacao, l.ja_atualizado.to_owned()),
                (Tipo::Atualizar, l.pergunta_atualizar.to_owned()),
                (Tipo::Erro, format!("{}\ncurl: (6) host", l.erro_procurar)),
            ] {
                let tela = egui::Rect::from_min_size(egui::Pos2::ZERO, medir(&texto));
                let ctx = egui::Context::default();
                moldura::preparar(&ctx);
                let mut aceitou = false;
                let mut aviso = Aviso {
                    tipo,
                    texto: texto.clone(),
                    aceitou: &mut aceitou,
                };
                let mut formas = Vec::new();
                for _ in 0..3 {
                    let entrada = RawInput {
                        screen_rect: Some(tela),
                        ..Default::default()
                    };
                    let mut saida = ctx.run_ui(entrada, |ui| aviso.mostrar(ui));
                    saida.textures_delta.clear();
                    formas = saida.shapes;
                }
                let mut achou = false;
                for f in &formas {
                    let egui::Shape::Text(t) = &f.shape else {
                        continue;
                    };
                    let r = t.visual_bounding_rect();
                    achou |= t.galley.text() == texto;
                    assert!(
                        f.clip_rect.expand(1.0).contains_rect(r),
                        "{}: {}",
                        l.codigo,
                        t.galley.text()
                    );
                }
                assert!(achou, "{}", l.codigo);
            }
        }
        usar(0);
    }
}
