//! Barra de ferramentas, sempre fora da seleção.

use std::f32::consts::PI;

use eframe::egui::{
    Align, Align2, Button, Color32, FontId, Layout, Painter, Pos2, Rect, Response, Role, Sense,
    Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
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
    pub acao: &'a mut Option<Acao>,
}

impl Barra<'_> {
    pub fn mostrar(mut self, ui: &mut Ui, lugar: Rect) {
        // Sem isto, clicar na barra começaria uma nova seleção por baixo dela.
        ui.interact(lugar, ui.scope_id().with("barra"), Sense::DRAG);
        ui.painter().rect_filled(lugar, 6.0, FUNDO);
        let conteudo = lugar.shrink2(vec2(12.0, 6.0));
        let layout = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(conteudo).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (rotulo, _) = ui.allocate_exact_size(vec2(ROTULO, 30.0), Sense::hover());
            // As dicas ficam na própria barra: um balão poderia cobrir a seleção.
            let mut dica = None;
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
    }

    fn ferramentas(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (f, nome, tecla, icone) in FERRAMENTAS {
            let r = botao(ui, nome, self.ferramenta == f, icone);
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

        let r = botao(ui, "Desfazer", false, icone_desfazer);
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

type Icone = fn(&Painter, Rect, Color32);

const FERRAMENTAS: [(Ferramenta, &str, char, Icone); 6] = [
    (Ferramenta::Selecionar, "Selecionar", 'V', |p, r, c| {
        let em = |x: f32, y: f32| r.min + vec2(x, y) * r.size();
        // Cabeça e cabo separados, porque o ponteiro não é convexo.
        let ponta = em(0.18, 0.0);
        for t in [
            vec![ponta, em(0.9, 0.68), em(0.18, 0.98)],
            vec![
                em(0.36, 0.7),
                em(0.54, 0.62),
                em(0.74, 1.08),
                em(0.56, 1.16),
            ],
        ] {
            p.add(Shape::convex_polygon(t, c, Stroke::NONE));
        }
    }),
    (Ferramenta::Retangulo, "Retângulo", 'R', |p, r, c| {
        p.rect_stroke(
            r.shrink2(vec2(0.0, 1.5)),
            0.0,
            Stroke::new(1.5, c),
            StrokeKind::Inside,
        );
    }),
    (Ferramenta::Elipse, "Elipse", 'E', |p, r, c| {
        p.circle_stroke(r.center(), r.height() / 2.0 - 0.5, Stroke::new(1.5, c));
    }),
    (Ferramenta::Linha, "Linha", 'L', |p, r, c| {
        p.line_segment([r.left_bottom(), r.right_top()], Stroke::new(1.5, c));
    }),
    (Ferramenta::Seta, "Seta", 'S', |p, r, c| {
        let ponta = r.right_top();
        p.line_segment([r.left_bottom(), ponta], Stroke::new(1.5, c));
        p.line_segment([ponta, ponta - vec2(8.0, 0.0)], Stroke::new(1.5, c));
        p.line_segment([ponta, ponta + vec2(0.0, 8.0)], Stroke::new(1.5, c));
    }),
    (Ferramenta::Texto, "Texto", 'T', |p, r, c| {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "T",
            FontId::proportional(19.0),
            c,
        );
    }),
];

fn icone_desfazer(p: &Painter, r: Rect, c: Color32) {
    let (centro, raio) = (r.center() + vec2(1.0, 1.5), r.height() * 0.38);
    let ponto = |g: f32| centro + Vec2::angled(g) * raio;
    let arco: Vec<Pos2> = (0..=16)
        .map(|i| ponto(-PI + i as f32 / 16.0 * 1.45 * PI))
        .collect();
    p.add(Shape::line(arco, Stroke::new(1.5, c)));
    let ini = ponto(-PI);
    let seta = vec![
        ini + vec2(-4.0, -0.5),
        ini + vec2(4.0, -0.5),
        ini + vec2(0.0, 4.5),
    ];
    p.add(Shape::convex_polygon(seta, c, Stroke::NONE));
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
    icone: impl FnOnce(&Painter, Rect, Color32),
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
    icone(ui.painter(), r.shrink(8.0), cor);
    resposta.widget_info(|| WidgetInfo::selected(Role::Button, true, ativo, nome));
    resposta
}
