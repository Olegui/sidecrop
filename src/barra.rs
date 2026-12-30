//! Barra de ferramentas.

use std::fmt::Display;
use std::sync::Arc;

use eframe::egui::{
    Align, Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions,
    FontFamily, FontId, Id, Key, Layout, Painter, Rect, Response, Role, Sense, Stroke, StrokeKind,
    Theme, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::app::{Acao, Ferramenta};
use crate::idioma::{Textos, t};
use crate::marcas::{CORES, Estilo};

const MARGEM: Vec2 = Vec2::splat(6.0);
const ESPACO: f32 = 2.0;
pub const BOTAO: f32 = 32.0;
/// Espaço de cada lado do texto de um botão.
pub const FOLGA: f32 = 12.0;
const DIVISORIA: f32 = 13.0;
/// Entre dois botões de texto.
const ENTRE_BOTOES: f32 = 8.0;
pub const CANTO: f32 = 6.0;
/// Letra do título de uma janela ou pergunta.
pub const TITULO: f32 = 18.0;
pub const FUNDO: Color32 = Color32::from_rgb(0x18, 0x01, 0x06);

/// Um cinza puxado para o tom do fundo: 28 é o próprio `FUNDO`, e 255, branco.
pub const fn cinza(claridade: u8) -> Color32 {
    const fn canal(fundo: u8, claridade: u8) -> u8 {
        let sobe = claridade.saturating_sub(28) as u32;
        (fundo as u32 + (255 - fundo as u32) * sobe / 227) as u8
    }
    Color32::from_rgb(
        canal(FUNDO.r(), claridade),
        canal(FUNDO.g(), claridade),
        canal(FUNDO.b(), claridade),
    )
}

/// Separa a barra de um print escuro.
pub const BORDA: Color32 = cinza(70);
/// A cor do logo.
pub const MARCA: Color32 = Color32::from_rgb(0xf2, 0x01, 0x50);
pub const CLARO: Color32 = cinza(235);

/// Fundo, fundo com o mouse em cima e desenho de um botão.
pub type Tom = [Color32; 3];
/// Os botões só com ícone.
const NEUTRO: Tom = [Color32::TRANSPARENT, cinza(52), cinza(205)];
const ATIVO: Tom = [cinza(80), cinza(88), Color32::WHITE];
/// Os botões de texto fora da ação principal.
pub const SECUNDARIO: Tom = [cinza(52), cinza(66), CLARO];
/// Só na ação principal de cada barra ou janela.
pub const PRINCIPAL: Tom = [MARCA, Color32::from_rgb(0xd0, 0x00, 0x45), Color32::WHITE];

/// A largura acompanha os textos do idioma em uso.
pub fn tamanho(ctx: &Context, video: bool) -> Vec2 {
    if video {
        // A alça, o rótulo, 2 divisórias e 2 ações.
        let largura = ALCA
            + rotulo(ctx, true)
            + 2.0 * DIVISORIA
            + 2.0 * BOTAO
            + 5.0 * ESPACO
            + 2.0 * MARGEM.x;
        return vec2(largura.ceil(), BOTAO + 2.0 * MARGEM.y);
    }
    // A alça, o rótulo, 6 ferramentas ou cores, 3 ajustes, 4 ações e 4 divisórias.
    let itens = 1 + 1 + 6 + 3 + 4 + 4;
    let largura = ALCA
        + rotulo(ctx, false)
        + 13.0 * BOTAO
        + 4.0 * DIVISORIA
        + (itens - 1) as f32 * ESPACO
        + 2.0 * MARGEM.x;
    vec2(largura.ceil(), BOTAO + 2.0 * MARGEM.y)
}

/// Largura do espaço das medidas e das dicas: a da maior dica.
fn rotulo(ctx: &Context, video: bool) -> f32 {
    let t = t();
    if video {
        return [
            t.arraste.to_owned(),
            dica(t.gravar, "Enter"),
            dica(t.cancelar, "Esc"),
        ]
        .map(|d| largura(ctx, d))
        .into_iter()
        .fold(120.0, f32::max)
            + 8.0;
    }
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
            dica(t.fixar, "F"),
            dica(t.cancelar, "Esc"),
        ])
        .map(|d| largura(ctx, d))
        .fold(120.0, f32::max)
        + 8.0
}

fn largura(ctx: &Context, texto: String) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(texto, letra(), CLARO).size().x)
}

fn largura_do_botao(ctx: &Context, nome: &str) -> f32 {
    largura(ctx, nome.to_owned()) + 2.0 * FOLGA
}

/// Largura da alça, que mostra que a barra pode ser arrastada.
const ALCA: f32 = 14.0;
/// Espaço do tempo na barra da gravação.
const TEMPO: f32 = 56.0;

pub fn tamanho_da_gravacao(ctx: &Context) -> Vec2 {
    let largura =
        ALCA + DIVISORIA + TEMPO + 3.0 * ESPACO + largura_do_botao(ctx, t().parar) + 2.0 * MARGEM.x;
    vec2(largura.ceil(), BOTAO + 2.0 * MARGEM.y)
}

/// A barra que fica na tela durante a gravação; devolve o botão de parar.
pub fn gravacao(ui: &mut Ui, lugar: Rect, tempo: &str) -> Response {
    moldura(ui, lugar);
    let layout = Layout::left_to_right(Align::Center);
    let dentro = UiBuilder::new()
        .max_rect(lugar.shrink2(MARGEM))
        .layout(layout);
    ui.scope_builder(dentro, |ui| {
        ui.spacing_mut().item_spacing.x = ESPACO;
        alca(ui);
        let (r, _) = ui.allocate_exact_size(vec2(TEMPO, BOTAO), Sense::hover());
        ui.painter()
            .text(r.center(), Align2::CENTER_CENTER, tempo, letra(), CLARO);
        botao_de_texto(ui, t().parar, PRINCIPAL)
    })
    .inner
}

fn moldura(ui: &Ui, lugar: Rect) {
    ui.painter().rect(
        lugar,
        CANTO + MARGEM.x,
        FUNDO,
        Stroke::new(1.0, BORDA),
        StrokeKind::Inside,
    );
}

pub fn dica(nome: &str, tecla: impl Display) -> String {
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
    /// Só as medidas, Gravar e Cancelar.
    pub video: bool,
    pub acao: &'a mut Option<Acao>,
}

impl Barra<'_> {
    /// Devolve quanto o usuário arrastou a barra.
    pub fn mostrar(mut self, ui: &mut Ui, lugar: Rect) -> Vec2 {
        // Sem isto, clicar na barra começaria uma nova seleção por baixo dela.
        let mut fundo = ui.interact(lugar, ui.scope_id().with("barra"), Sense::DRAG);
        let na_alca = fundo
            .hover_pos()
            .is_some_and(|p| na_alca(p.x - lugar.min.x));
        if na_alca || fundo.dragged() {
            fundo = fundo.on_hover_cursor(CursorIcon::Move);
        }
        moldura(ui, lugar);
        let conteudo = lugar.shrink2(MARGEM);
        let layout = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(conteudo).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = ESPACO;
            alca(ui);
            let (rotulo, _) =
                ui.allocate_exact_size(vec2(rotulo(ui.ctx(), self.video), BOTAO), Sense::hover());
            divisoria(ui);
            // As dicas ficam na própria barra: um balão poderia cobrir a seleção.
            let mut dica = na_alca.then(|| t().arraste.to_owned());
            let t = t();
            if self.video {
                let gravar = (t.gravar, "Enter", GRAVAR);
                self.acao(ui, gravar, PRINCIPAL, Acao::Gravar, &mut dica);
            } else {
                if self.cores_abertas {
                    self.cores(ui, &mut dica);
                } else {
                    self.ferramentas(ui, &mut dica);
                }
                divisoria(ui);
                self.ajustes(ui, &mut dica);
                divisoria(ui);
                let copiar = (t.copiar, "Enter", COPIAR);
                self.acao(ui, copiar, PRINCIPAL, Acao::Copiar, &mut dica);
                let salvar = (t.salvar, SALVAR_ATALHO, SALVAR);
                self.acao(ui, salvar, NEUTRO, Acao::Salvar, &mut dica);
                self.acao(ui, (t.fixar, "F", FIXAR), NEUTRO, Acao::Fixar, &mut dica);
            }
            let cancelar = (t.cancelar, "Esc", CANCELAR);
            self.acao(ui, cancelar, NEUTRO, Acao::Cancelar, &mut dica);

            let [w, h] = self.medidas;
            let texto = dica.unwrap_or_else(|| format!("{w} × {h}"));
            ui.painter().text(
                rotulo.center(),
                Align2::CENTER_CENTER,
                texto,
                letra(),
                CLARO,
            );
        });
        fundo.drag_delta()
    }

    fn ferramentas(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (nome, (f, tecla, glifo)) in t().ferramentas.iter().zip(FERRAMENTAS) {
            let r = botao(ui, nome, self.ferramenta == f, |p, r, c| {
                icone(p, r, c, glifo, ICONE)
            });
            self.reagir(&r, Acao::Usar(f), || self::dica(nome, tecla), dica);
        }
    }

    fn cores(&mut self, ui: &mut Ui, dica: &mut Option<String>) {
        for (i, (nome, cor)) in t().cores.iter().zip(CORES).enumerate() {
            let r = botao(ui, nome, self.estilo.cor == i, |p, r, _| {
                amostra_de_cor(p, r, cor)
            });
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

        let traco = self.estilo.traco;
        let r = botao(ui, t.espessura, false, |p, r, c| {
            // Os três traços, com o atual em destaque.
            for (i, (y, altura)) in [(1.0, 1.5), (6.0, 3.0), (12.0, 4.5)]
                .into_iter()
                .enumerate()
            {
                let linha = Rect::from_min_size(r.min + vec2(0.0, y), vec2(r.width(), altura));
                let cor = if i == traco { c } else { cinza(105) };
                p.rect_filled(linha, altura / 2.0, cor);
            }
        });
        self.reagir(&r, Acao::Espessura, || self::dica(t.espessura, "G"), dica);

        let r = botao(ui, t.desfazer, false, |p, r, c| {
            icone(p, r, c, DESFAZER, ICONE)
        });
        self.reagir(
            &r,
            Acao::Desfazer,
            || self::dica(t.desfazer, DESFAZER_ATALHO),
            dica,
        );
    }

    fn acao(
        &mut self,
        ui: &mut Ui,
        (nome, tecla, glifo): (&str, &str, char),
        tom: Tom,
        acao: Acao,
        dica: &mut Option<String>,
    ) {
        let (r, cor) = base(ui, Vec2::splat(BOTAO), tom);
        icone(ui.painter(), r.rect, cor, glifo, ICONE);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, nome));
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
    (Ferramenta::Selecionar, 'V', '\u{ec70}'), // cursor_2_fill
    (Ferramenta::Retangulo, 'R', '\u{f23f}'),  // rectangle_line
    (Ferramenta::Elipse, 'E', '\u{f2a7}'),     // round_line
    (Ferramenta::Linha, 'L', '\u{f013}'),      // line_line
    (Ferramenta::Seta, 'S', '\u{e99b}'),       // arrow_right_up_line
    (Ferramenta::Texto, 'T', '\u{f45b}'),      // text_2_line
];
const DESFAZER: char = '\u{e9d5}'; // back_2_line
pub const COPIAR: char = '\u{ec1d}'; // copy_2_line
pub const SALVAR: char = '\u{f2dd}'; // save_2_line
const FIXAR: char = '\u{f1c3}'; // pin_2_line
const CANCELAR: char = '\u{ebc3}'; // close_line
const GRAVAR: char = '\u{f567}'; // video_line
const FAMILIA: &str = "mingcute";
const INTER: &str = "inter";
pub const ICONE: f32 = 20.0;
const LETRA: f32 = 13.0;
const DESFAZER_ATALHO: &str = if cfg!(target_os = "macos") {
    "Cmd+Z"
} else {
    "Ctrl+Z"
};
pub const SALVAR_ATALHO: &str = if cfg!(target_os = "macos") {
    "Cmd+S"
} else {
    "Ctrl+S"
};

/// A Inter, em todos os textos, com as fontes do egui de reserva, e os ícones MingCute. O arquivo
/// de ícones só tem os glifos usados aqui: para outro, extraia-o da fonte original (pacote npm `mingcute_icon`).
pub fn fontes() -> FontDefinitions {
    fontes_de(std::iter::once(t()))
}

/// Com a escrita de todos esses idiomas; o primeiro tem preferência.
pub fn fontes_de(idiomas: impl Iterator<Item = &'static Textos>) -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let dados = FontData::from_static(include_bytes!("../assets/mingcute.ttf"));
    f.font_data.insert(FAMILIA.to_owned(), Arc::new(dados));
    f.families
        .insert(FontFamily::Name(FAMILIA.into()), vec![FAMILIA.to_owned()]);
    // Chinês e japonês: a fonte do egui não tem essas letras.
    for idioma in idiomas {
        let nome = idioma.codigo;
        if f.font_data.contains_key(nome) {
            continue;
        }
        let Some(dados) = idioma.fonte().and_then(|a| std::fs::read(a).ok()) else {
            continue;
        };
        f.font_data
            .insert(nome.to_owned(), Arc::new(FontData::from_owned(dados)));
        for familia in [FontFamily::Proportional, FontFamily::Monospace] {
            f.families.entry(familia).or_default().push(nome.to_owned());
        }
    }
    let dados = FontData::from_static(include_bytes!("../assets/inter.ttf"));
    f.font_data.insert(INTER.to_owned(), Arc::new(dados));
    f.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, INTER.to_owned());
    f
}

/// A letra de todos os textos do programa, fora os títulos.
pub fn letra() -> FontId {
    FontId::proportional(LETRA)
}

pub fn letra_de_icone(lado: f32) -> FontId {
    FontId::new(lado, FontFamily::Name(FAMILIA.into()))
}

pub fn icone(p: &Painter, r: Rect, c: Color32, glifo: char, lado: f32) {
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        glifo,
        letra_de_icone(lado),
        c,
    );
}

fn amostra_de_cor(p: &Painter, r: Rect, cor: Color32) {
    let quadrado = Rect::from_center_size(r.center(), Vec2::splat(r.height()));
    p.rect(
        quadrado,
        4.0,
        cor,
        Stroke::new(1.0, cinza(105)),
        StrokeKind::Inside,
    );
}

/// Se essa distância da beirada esquerda da barra fica na alça.
pub fn na_alca(x: f32) -> bool {
    x < MARGEM.x + ALCA
}

/// Seis pontos e uma divisória.
fn alca(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ALCA, BOTAO), Sense::hover());
    for x in [-2.5, 2.5] {
        for y in [-5.0, 0.0, 5.0] {
            let cor = cinza(150);
            ui.painter()
                .circle_filled(r.center() + vec2(x, y), 1.25, cor);
        }
    }
    divisoria(ui);
}

fn divisoria(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(DIVISORIA, 20.0), Sense::hover());
    let meio = r.center().x.floor() + 0.5;
    let traco = Stroke::new(1.0, cinza(58));
    ui.painter()
        .line_segment([pos2(meio, r.min.y), pos2(meio, r.max.y)], traco);
}

fn botao(
    ui: &mut Ui,
    nome: &str,
    ativo: bool,
    desenho: impl FnOnce(&Painter, Rect, Color32),
) -> Response {
    let tom = if ativo { ATIVO } else { NEUTRO };
    let (resposta, cor) = base(ui, Vec2::splat(BOTAO), tom);
    desenho(ui.painter(), resposta.rect.shrink(8.0), cor);
    resposta.widget_info(|| WidgetInfo::selected(Role::Button, true, ativo, nome));
    resposta
}

pub fn botao_de_texto(ui: &mut Ui, nome: &str, tom: Tom) -> Response {
    let tamanho = vec2(largura_do_botao(ui.ctx(), nome), BOTAO);
    let (r, cor) = base(ui, tamanho, tom);
    ui.painter()
        .text(r.rect.center(), Align2::CENTER_CENTER, nome, letra(), cor);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, nome));
    r
}

/// O fundo e o foco de todo botão da barra; devolve também a cor do que vai por cima.
fn base(ui: &mut Ui, tamanho: Vec2, [fundo, sobre, cor]: Tom) -> (Response, Color32) {
    let (r, resposta) = ui.allocate_exact_size(tamanho, Sense::click());
    // Apertado, volta ao fundo normal: é o retorno do clique.
    let destaque = resposta.hovered() && !resposta.is_pointer_button_down_on();
    ui.painter()
        .rect_filled(r, CANTO, if destaque { sobre } else { fundo });
    foco(ui, &resposta, r);
    (resposta, cor)
}

/// O anel do foco, só para quem está usando o teclado: com o mouse, ele seria uma borda a mais.
pub fn foco(ui: &Ui, resposta: &Response, r: Rect) {
    const TECLAS: [Key; 5] = [
        Key::Tab,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowRight,
    ];
    let id = Id::unique("foco pelo teclado");
    let (mouse, tecla) = ui.input(|i| {
        let tecla = TECLAS.iter().any(|&k| i.key_pressed(k));
        (i.pointer.any_pressed(), tecla)
    });
    if mouse || tecla {
        ui.data_mut(|d| d.insert_temp(id, tecla));
    }
    if resposta.has_focus() && ui.data(|d| d.get_temp(id)).unwrap_or(false) {
        // Afastado, para aparecer também no botão da mesma cor.
        ui.painter().rect_stroke(
            r.expand(2.0),
            CANTO + 2.0,
            Stroke::new(1.5, MARCA),
            StrokeKind::Outside,
        );
    }
}

/// Letras, cores e tamanhos dos componentes do egui, iguais aos da barra.
pub fn estilo(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.override_font_id = Some(letra());
        s.spacing.item_spacing = Vec2::splat(ENTRE_BOTOES);
        s.spacing.interact_size.y = BOTAO;
        s.spacing.icon_width = 16.0;
        s.spacing.button_padding.x = FOLGA;
        let v = &mut s.visuals;
        v.panel_fill = FUNDO;
        v.window_fill = FUNDO;
        v.window_stroke = Stroke::new(1.0, BORDA);
        v.hyperlink_color = Color32::WHITE;
        v.selection.bg_fill = cinza(80);
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let [fundo, sobre, _] = SECUNDARIO;
        let w = &mut v.widgets;
        for (e, fundo, borda) in [
            (&mut w.noninteractive, FUNDO, Stroke::new(1.0, BORDA)),
            (&mut w.inactive, fundo, Stroke::NONE),
            (&mut w.hovered, sobre, Stroke::NONE),
            (&mut w.active, fundo, Stroke::NONE),
            (&mut w.open, sobre, Stroke::NONE),
        ] {
            e.bg_fill = fundo;
            e.weak_bg_fill = fundo;
            e.bg_stroke = borda;
            e.fg_stroke = Stroke::new(1.5, CLARO);
            e.corner_radius = CornerRadius::same(CANTO as u8);
            e.expansion = 0.0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::idioma::{IDIOMAS, travar, usar};
    use eframe::egui::{Pos2, RawInput, Shape};

    #[test]
    fn em_todo_idioma_a_barra_cabe_nos_textos_e_a_fonte_tem_as_letras() {
        let _trava = travar();
        for (i, idioma) in IDIOMAS.iter().enumerate() {
            usar(i);
            if idioma.precisa_de_fonte() && idioma.fonte().is_none() {
                continue;
            }
            for video in [false, true] {
                let ctx = Context::default();
                ctx.set_fonts(fontes());
                let mut lugar = Rect::NOTHING;
                let mut acao = None;
                let mut saida = ctx.run_ui(RawInput::default(), |ui| {
                    lugar = Rect::from_min_size(Pos2::new(50.0, 50.0), tamanho(ui.ctx(), video));
                    Barra {
                        medidas: [3840, 2160],
                        ferramenta: Ferramenta::Selecionar,
                        estilo: Estilo { cor: 0, traco: 1 },
                        cores_abertas: false,
                        video,
                        acao: &mut acao,
                    }
                    .mostrar(ui, lugar);
                });
                saida.textures_delta.clear();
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
        }
        usar(0);
    }

    #[test]
    fn o_cursor_de_mover_aparece_so_na_alca() {
        let ctx = Context::default();
        ctx.set_fonts(fontes());
        let cursor = |x, y| {
            let mut cursor = CursorIcon::Default;
            // O egui sabe o que está sob o mouse pelo quadro anterior.
            for _ in 0..3 {
                let entrada = RawInput {
                    events: vec![eframe::egui::Event::PointerMoved(pos2(x, y))],
                    ..Default::default()
                };
                let mut saida = ctx.run_ui(entrada, |ui| {
                    let lugar = Rect::from_min_size(pos2(20.0, 20.0), tamanho(ui.ctx(), false));
                    let barra = Barra {
                        medidas: [800, 600],
                        ferramenta: Ferramenta::Selecionar,
                        estilo: Estilo::default(),
                        cores_abertas: false,
                        video: false,
                        acao: &mut None,
                    };
                    barra.mostrar(ui, lugar);
                });
                saida.textures_delta.clear();
                cursor = saida.platform_output.cursor_icon;
            }
            cursor
        };
        assert_eq!(cursor(32.0, 40.0), CursorIcon::Move);
        // Nas medidas, em um botão e na beirada de cima.
        for x in [100.0, 260.0, 600.0] {
            assert_eq!(cursor(x, 40.0), CursorIcon::Default, "{x}");
        }
        assert_eq!(cursor(300.0, 22.0), CursorIcon::Default);
    }

    #[test]
    fn o_anel_do_foco_so_aparece_com_o_teclado() {
        let ctx = Context::default();
        ctx.set_fonts(fontes());
        let evento = |key| eframe::egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let aneis = |events| {
            let entrada = RawInput {
                events,
                ..Default::default()
            };
            let mut saida = ctx.run_ui(entrada, |ui| {
                let r = botao_de_texto(ui, "OK", PRINCIPAL);
                r.request_focus();
            });
            saida.textures_delta.clear();
            let anel = |f: &&eframe::epaint::ClippedShape| matches!(&f.shape, Shape::Rect(r) if r.stroke.width > 0.0);
            saida.shapes.iter().filter(anel).count()
        };
        aneis(vec![]);
        assert_eq!(aneis(vec![]), 0);
        assert_eq!(aneis(vec![evento(Key::ArrowDown)]), 1);
        assert_eq!(aneis(vec![]), 1);
    }
}
