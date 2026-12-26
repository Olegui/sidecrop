//! Barra de ferramentas.

use std::fmt::Display;
use std::sync::Arc;

use eframe::egui::{
    Align, Align2, Button, Color32, Context, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Layout, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::app::{Acao, Ferramenta};
use crate::idioma::t;
use crate::marcas::{CORES, Estilo, TRACOS};

const ALTURA: f32 = 42.0;
const MARGEM: Vec2 = vec2(12.0, 6.0);
const ESPACO: f32 = 4.0;
const BOTAO: f32 = 30.0;
const DIVISORIA: f32 = 9.0;
const FUNDO: Color32 = Color32::from_gray(32);
const CLARO: Color32 = Color32::from_gray(230);

/// A largura acompanha os textos do idioma em uso.
pub fn tamanho(ctx: &Context) -> Vec2 {
    let t = t();
    let estilo = ctx.global_style();
    let fonte = TextStyle::Button.resolve(&estilo);
    let botoes = [t.copiar, t.salvar, t.cancelar]
        .map(|s| largura(ctx, s.to_owned(), &fonte) + 2.0 * estilo.spacing.button_padding.x);
    // O rótulo, 6 ferramentas ou cores, 3 ajustes, 3 textos e 2 divisórias.
    let itens = 1 + 6 + 3 + 3 + 2;
    let largura = rotulo(ctx)
        + 9.0 * BOTAO
        + 2.0 * DIVISORIA
        + botoes.iter().sum::<f32>()
        + (itens - 1) as f32 * ESPACO
        + 2.0 * MARGEM.x;
    vec2(largura.ceil(), ALTURA)
}

/// Largura do espaço das medidas e das dicas: a da maior dica.
fn rotulo(ctx: &Context) -> f32 {
    let t = t();
    let ferramentas = t.ferramentas.iter().zip(FERRAMENTAS);
    let cores = t.cores.iter();
    ferramentas
        .map(|(nome, (_, tecla, _))| dica(nome, tecla))
        .chain(cores.clone().enumerate().map(|(i, nome)| dica(nome, i + 1)))
        .chain(cores.map(|nome| dica_da_cor(nome)))
        .chain([
            t.arraste.to_owned(),
            dica(t.espessura, "G"),
            dica(t.desfazer, DESFAZER_ATALHO),
            dica(t.copiar, "Enter"),
            dica(t.salvar, SALVAR_ATALHO),
            dica(t.cancelar, "Esc"),
        ])
        .map(|d| largura(ctx, d, &FontId::proportional(LETRA)))
        .fold(120.0, f32::max)
        + 8.0
}

fn largura(ctx: &Context, texto: String, fonte: &FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(texto, fonte.clone(), CLARO).size().x)
}

fn dica(nome: &str, tecla: impl Display) -> String {
    format!("{nome} ({tecla})")
}

fn dica_da_cor(nome: &str) -> String {
    format!("{}: {}", t().cor, nome.to_lowercase())
}

pub struct Barra<'a> {
    pub medidas: [u32; 2],
    pub ferramenta: Ferramenta,
    pub estilo: Estilo,
    pub cores_abertas: bool,
    /// Está por cima da seleção, então dá para arrastá-la.
    pub solta: bool,
    pub acao: &'a mut Option<Acao>,
}

impl Barra<'_> {
    /// Devolve quanto o usuário arrastou a barra.
    pub fn mostrar(mut self, ui: &mut Ui, lugar: Rect) -> Vec2 {
        // Sem isto, clicar na barra começaria uma nova seleção por baixo dela.
        let mut fundo = ui.interact(lugar, ui.scope_id().with("barra"), Sense::DRAG);
        if self.solta {
            fundo = fundo.on_hover_cursor(CursorIcon::Grab);
        }
        ui.painter().rect_filled(lugar, 6.0, FUNDO);
        let conteudo = lugar.shrink2(MARGEM);
        let layout = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(conteudo).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = ESPACO;
            let (rotulo, _) = ui.allocate_exact_size(vec2(rotulo(ui.ctx()), BOTAO), Sense::hover());
            // As dicas ficam na própria barra: um balão poderia cobrir a seleção.
            let mut dica = (self.solta && fundo.hovered()).then(|| t().arraste.to_owned());
            if self.cores_abertas {
                self.cores(ui, &mut dica);
            } else {
                self.ferramentas(ui, &mut dica);
            }
            divisoria(ui);
            self.ajustes(ui, &mut dica);
            divisoria(ui);
            let t = t();
            self.texto(ui, t.copiar, Acao::Copiar, "Enter", &mut dica);
            self.texto(ui, t.salvar, Acao::Salvar, SALVAR_ATALHO, &mut dica);
            self.texto(ui, t.cancelar, Acao::Cancelar, "Esc", &mut dica);

            let [w, h] = self.medidas;
            let (texto, fonte) = match dica {
                Some(d) => (d, FontId::proportional(LETRA)),
                None => (format!("{w} × {h}"), FontId::monospace(LETRA)),
            };
            ui.painter().text(
                rotulo.left_center(),
                Align2::LEFT_CENTER,
                texto,
                fonte,
                CLARO,
            );
        });
        if self.solta {
            fundo.drag_delta()
        } else {
            Vec2::ZERO
        }
    }

    fn ferramentas(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (nome, (f, tecla, glifo)) in t().ferramentas.iter().zip(FERRAMENTAS) {
            let r = botao(ui, nome, self.ferramenta == f, |p, r, c| {
                icone(p, r, c, glifo)
            });
            self.reagir(&r, Acao::Usar(f), || self::dica(nome, tecla), dica);
        }
    }

    fn cores(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (i, (nome, cor)) in t().cores.iter().zip(CORES).enumerate() {
            let r = botao(ui, nome, false, |p, r, _| amostra_de_cor(p, r, cor));
            self.reagir(&r, Acao::Cor(i), || self::dica(nome, i + 1), dica);
        }
    }

    fn ajustes(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        let t = t();
        let (nome, cor) = (t.cores[self.estilo.cor], CORES[self.estilo.cor]);
        let r = botao(ui, t.cor, self.cores_abertas, |p, r, _| {
            amostra_de_cor(p, r, cor)
        });
        self.reagir(&r, Acao::AbrirCores, || dica_da_cor(nome), dica);

        let largura = TRACOS[self.estilo.traco];
        let r = botao(ui, t.espessura, false, |p, r, c| {
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(largura, c));
        });
        self.reagir(&r, Acao::Espessura, || self::dica(t.espessura, "G"), dica);

        let r = botao(ui, t.desfazer, false, |p, r, c| icone(p, r, c, DESFAZER));
        self.reagir(
            &r,
            Acao::Desfazer,
            || self::dica(t.desfazer, DESFAZER_ATALHO),
            dica,
        );
    }

    fn texto(
        &mut self,
        ui: &mut Ui,
        nome: &str,
        acao: Acao,
        tecla: &str,
        dica: &mut Option<String>,
    ) {
        let r = ui.add(Button::new(nome));
        self.reagir(&r, acao, || self::dica(nome, tecla), dica);
    }

    fn reagir(
        &mut self,
        r: &Response,
        acao: Acao,
        d: impl FnOnce() -> String,
        dica: &mut Option<String>,
    ) {
        if r.clicked() {
            *self.acao = Some(acao);
        }
        if r.hovered() || r.has_focus() {
            *dica = Some(d());
        }
    }
}

/// Os nomes ficam em `idioma`, na mesma ordem.
const FERRAMENTAS: [(Ferramenta, char, char); 6] = [
    (Ferramenta::Selecionar, 'V', '\u{ec75}'), // cursor_line
    (Ferramenta::Retangulo, 'R', '\u{f23f}'),  // rectangle_line
    (Ferramenta::Elipse, 'E', '\u{f2a7}'),     // round_line
    (Ferramenta::Linha, 'L', '\u{f013}'),      // line_line
    (Ferramenta::Seta, 'S', '\u{e99b}'),       // arrow_right_up_line
    (Ferramenta::Texto, 'T', '\u{f465}'),      // text_line
];
const DESFAZER: char = '\u{e9d5}'; // back_2_line
const FAMILIA: &str = "mingcute";
const LETRA: f32 = 13.0;
const DESFAZER_ATALHO: &str = if cfg!(target_os = "macos") {
    "Cmd+Z"
} else {
    "Ctrl+Z"
};
const SALVAR_ATALHO: &str = if cfg!(target_os = "macos") {
    "Cmd+S"
} else {
    "Ctrl+S"
};

/// As fontes do egui mais os ícones MingCute. O arquivo só tem os glifos usados aqui: para outro
/// ícone, extraia-o da fonte original (pacote npm `mingcute_icon`).
pub fn fontes() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let dados = FontData::from_static(include_bytes!("../assets/mingcute.ttf"));
    f.font_data.insert(FAMILIA.to_owned(), Arc::new(dados));
    f.families
        .insert(FontFamily::Name(FAMILIA.into()), vec![FAMILIA.to_owned()]);
    // Chinês e japonês: a fonte do egui não tem essas letras.
    if let Some(dados) = t().fonte().and_then(|a| std::fs::read(a).ok()) {
        let nome = "sistema";
        f.font_data
            .insert(nome.to_owned(), Arc::new(FontData::from_owned(dados)));
        for familia in [FontFamily::Proportional, FontFamily::Monospace] {
            f.families.entry(familia).or_default().push(nome.to_owned());
        }
    }
    f
}

fn icone(p: &Painter, r: Rect, c: Color32, glifo: char) {
    let fonte = FontId::new(20.0, FontFamily::Name(FAMILIA.into()));
    p.text(r.center(), Align2::CENTER_CENTER, glifo, fonte, c);
}

fn amostra_de_cor(p: &Painter, r: Rect, cor: Color32) {
    let quadrado = Rect::from_center_size(r.center(), Vec2::splat(r.height()));
    p.rect(
        quadrado,
        3.0,
        cor,
        Stroke::new(1.0, Color32::from_gray(150)),
        StrokeKind::Inside,
    );
}

fn divisoria(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(DIVISORIA, 20.0), Sense::hover());
    let meio = r.center().x.floor() + 0.5;
    let traco = Stroke::new(1.0, Color32::from_gray(75));
    ui.painter()
        .line_segment([pos2(meio, r.min.y), pos2(meio, r.max.y)], traco);
}

fn botao(
    ui: &mut Ui,
    nome: &str,
    ativo: bool,
    desenho: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let (r, resposta) = ui.allocate_exact_size(Vec2::splat(BOTAO), Sense::click());
    let (fundo, cor) = if ativo {
        (CLARO, FUNDO)
    } else if resposta.hovered() {
        (Color32::from_gray(62), CLARO)
    } else {
        (FUNDO, CLARO)
    };
    ui.painter().rect_filled(r, 4.0, fundo);
    if resposta.has_focus() {
        ui.painter()
            .rect_stroke(r, 4.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside);
    }
    desenho(ui.painter(), r.shrink(8.0), cor);
    resposta.widget_info(|| WidgetInfo::selected(Role::Button, true, ativo, nome));
    resposta
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idioma::{IDIOMAS, usar};
    use eframe::egui::{Pos2, RawInput, Shape};

    #[test]
    fn em_todo_idioma_a_barra_cabe_nos_textos_e_a_fonte_tem_as_letras() {
        for (i, idioma) in IDIOMAS.iter().enumerate() {
            usar(i);
            if idioma.precisa_de_fonte() && idioma.fonte().is_none() {
                continue;
            }
            let ctx = Context::default();
            ctx.set_fonts(fontes());
            let mut lugar = Rect::NOTHING;
            let mut acao = None;
            let saida = ctx.run_ui(RawInput::default(), |ui| {
                lugar = Rect::from_min_size(Pos2::new(50.0, 50.0), tamanho(ui.ctx()));
                Barra {
                    medidas: [3840, 2160],
                    ferramenta: Ferramenta::Selecionar,
                    estilo: Estilo { cor: 0, traco: 1 },
                    cores_abertas: false,
                    solta: true,
                    acao: &mut acao,
                }
                .mostrar(ui, lugar);
            });
            let mut direita = 0.0_f32;
            for s in &saida.shapes {
                let r = s.shape.visual_bounding_rect();
                direita = direita.max(r.max.x);
                if let Shape::Text(t) = &s.shape {
                    let texto = t.galley.text();
                    let completa = ctx.fonts_mut(|f| {
                        let fonte = &t.galley.job.sections[0].format.font_id;
                        f.has_glyphs(fonte, texto)
                    });
                    assert!(completa, "{}: falta letra em {texto}", idioma.codigo);
                    assert!(
                        r.max.x <= lugar.max.x - MARGEM.x + 1.0,
                        "{}: {texto}",
                        idioma.codigo
                    );
                }
            }
            assert!(
                direita <= lugar.max.x + 1.0,
                "{}: {direita} > {lugar}",
                idioma.codigo
            );
        }
        usar(0);
    }
}
