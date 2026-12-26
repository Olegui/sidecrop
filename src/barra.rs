//! Barra de ferramentas.

use std::sync::Arc;

use eframe::egui::{
    Align, Align2, Button, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Layout, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
    WidgetInfo, pos2, vec2,
};

use crate::app::{Acao, Ferramenta};
use crate::marcas::{CORES, Estilo, TRACOS};

pub const TAMANHO: Vec2 = vec2(692.0, 42.0);
const ROTULO: f32 = 150.0;
const FUNDO: Color32 = Color32::from_gray(32);
const CLARO: Color32 = Color32::from_gray(230);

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
        let conteudo = lugar.shrink2(vec2(12.0, 6.0));
        let layout = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(conteudo).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (rotulo, _) = ui.allocate_exact_size(vec2(ROTULO, 30.0), Sense::hover());
            // As dicas ficam na própria barra: um balão poderia cobrir a seleção.
            let mut dica = (self.solta && fundo.hovered()).then(|| "Arraste para mover".to_owned());
            if self.cores_abertas {
                self.cores(ui, &mut dica);
            } else {
                self.ferramentas(ui, &mut dica);
            }
            divisoria(ui);
            self.ajustes(ui, &mut dica);
            divisoria(ui);
            let ctrl = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            self.texto(
                ui,
                "Copiar",
                Acao::Copiar,
                "Copiar (Enter)".into(),
                &mut dica,
            );
            self.texto(
                ui,
                "Salvar",
                Acao::Salvar,
                format!("Salvar ({ctrl}+S)"),
                &mut dica,
            );
            self.texto(
                ui,
                "Cancelar",
                Acao::Cancelar,
                "Cancelar (Esc)".into(),
                &mut dica,
            );

            let [w, h] = self.medidas;
            let (texto, fonte) = match dica {
                Some(d) => (d, FontId::proportional(13.0)),
                None => (format!("{w} × {h}"), FontId::monospace(13.0)),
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
        for (f, nome, tecla, glifo) in FERRAMENTAS {
            let r = botao(ui, nome, self.ferramenta == f, |p, r, c| {
                icone(p, r, c, glifo)
            });
            self.reagir(&r, Acao::Usar(f), || format!("{nome} ({tecla})"), dica);
        }
    }

    fn cores(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (i, (nome, cor)) in CORES.into_iter().enumerate() {
            let r = botao(ui, nome, false, |p, r, _| amostra_de_cor(p, r, cor));
            self.reagir(&r, Acao::Cor(i), || format!("{nome} ({})", i + 1), dica);
        }
    }

    fn ajustes(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        let (nome, cor) = CORES[self.estilo.cor];
        let r = botao(ui, "Cor", self.cores_abertas, |p, r, _| {
            amostra_de_cor(p, r, cor)
        });
        self.reagir(
            &r,
            Acao::AbrirCores,
            || format!("Cor: {}", nome.to_lowercase()),
            dica,
        );

        let largura = TRACOS[self.estilo.traco];
        let r = botao(ui, "Espessura", false, |p, r, c| {
            p.line_segment([r.left_center(), r.right_center()], Stroke::new(largura, c));
        });
        self.reagir(&r, Acao::Espessura, || "Espessura (G)".into(), dica);

        let r = botao(ui, "Desfazer", false, |p, r, c| icone(p, r, c, DESFAZER));
        let atalho = if cfg!(target_os = "macos") {
            "Cmd+Z"
        } else {
            "Ctrl+Z"
        };
        self.reagir(&r, Acao::Desfazer, || format!("Desfazer ({atalho})"), dica);
    }

    fn texto(&mut self, ui: &mut Ui, nome: &str, acao: Acao, d: String, dica: &mut Option<String>) {
        let r = ui.add(Button::new(nome));
        self.reagir(&r, acao, || d, dica);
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

const FERRAMENTAS: [(Ferramenta, &str, char, char); 6] = [
    (Ferramenta::Selecionar, "Selecionar", 'V', '\u{ec75}'), // cursor_line
    (Ferramenta::Retangulo, "Retângulo", 'R', '\u{f23f}'),   // rectangle_line
    (Ferramenta::Elipse, "Elipse", 'E', '\u{f2a7}'),         // round_line
    (Ferramenta::Linha, "Linha", 'L', '\u{f013}'),           // line_line
    (Ferramenta::Seta, "Seta", 'S', '\u{e99b}'),             // arrow_right_up_line
    (Ferramenta::Texto, "Texto", 'T', '\u{f465}'),           // text_line
];
const DESFAZER: char = '\u{e9d5}'; // back_2_line
const FAMILIA: &str = "mingcute";

/// As fontes do egui mais os ícones MingCute. O arquivo só tem os glifos usados aqui: para outro
/// ícone, extraia-o da fonte original (pacote npm `mingcute_icon`).
pub fn fontes() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let dados = FontData::from_static(include_bytes!("../assets/mingcute.ttf"));
    f.font_data.insert(FAMILIA.to_owned(), Arc::new(dados));
    f.families
        .insert(FontFamily::Name(FAMILIA.into()), vec![FAMILIA.to_owned()]);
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
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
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
    let (r, resposta) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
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
