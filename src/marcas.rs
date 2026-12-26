//! Marcações desenhadas sobre o recorte, em pontos da tela.

use std::f32::consts::FRAC_PI_4;
use std::sync::Arc;

use eframe::egui::{
    Color32, Context, FontId, Galley, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};

pub const CORES: [(&str, Color32); 6] = [
    ("Vermelho", Color32::from_rgb(226, 46, 46)),
    ("Amarelo", Color32::from_rgb(250, 200, 30)),
    ("Verde", Color32::from_rgb(30, 160, 80)),
    ("Azul", Color32::from_rgb(30, 110, 230)),
    ("Preto", Color32::from_rgb(20, 20, 20)),
    ("Branco", Color32::from_rgb(255, 255, 255)),
];
pub const TRACOS: [f32; 3] = [2.0, 4.0, 7.0];
const LETRAS: [f32; 3] = [18.0, 26.0, 38.0];

/// Distância em que o mouse já pega uma marcação.
const PEGA: f32 = 7.0;
/// Menor arraste que conta como desenho, e não como clique.
const MINIMO: f32 = 3.0;
/// Espaço entre o texto e o contorno de seleção.
pub const FOLGA_TEXTO: f32 = 4.0;
const LETRA_MIN: f32 = 8.0;
const LETRA_MAX: f32 = 300.0;

/// Índices em `CORES` e `TRACOS`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estilo {
    pub cor: usize,
    pub traco: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Forma {
    Retangulo,
    Elipse,
    Linha,
    Seta,
    Texto(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marca {
    pub forma: Forma,
    pub a: Pos2,
    /// No texto é o canto oposto, calculado por `medir`; nas setas é a ponta.
    pub b: Pos2,
    pub estilo: Estilo,
    /// Tamanho da letra; só o texto usa.
    pub letra: f32,
}

impl Marca {
    pub fn nova(forma: Forma, p: Pos2, estilo: Estilo) -> Self {
        Self {
            forma,
            a: p,
            b: p,
            estilo,
            letra: LETRAS[estilo.traco],
        }
    }

    pub fn cor(&self) -> Color32 {
        CORES[self.estilo.cor].1
    }

    pub fn ret(&self) -> Rect {
        Rect::from_two_pos(self.a, self.b)
    }

    pub fn galley(&self, ctx: &Context, texto: &str) -> Arc<Galley> {
        let fonte = FontId::proportional(self.letra);
        ctx.fonts_mut(|f| f.layout_no_wrap(texto.to_owned(), fonte, self.cor()))
    }

    pub fn medir(&mut self, ctx: &Context) {
        if let Forma::Texto(t) = &self.forma {
            self.b = self.a + self.galley(ctx, t).size();
        }
    }

    pub fn mudar_estilo(&mut self, estilo: Estilo, ctx: &Context) {
        if estilo.traco != self.estilo.traco {
            self.letra = LETRAS[estilo.traco];
        }
        self.estilo = estilo;
        self.medir(ctx);
    }

    pub fn desenhar(&self, ctx: &Context) -> Vec<Shape> {
        let traco = Stroke::new(TRACOS[self.estilo.traco], self.cor());
        match &self.forma {
            Forma::Retangulo => {
                vec![Shape::rect_stroke(
                    self.ret(),
                    0.0,
                    traco,
                    StrokeKind::Middle,
                )]
            }
            Forma::Elipse => {
                let r = self.ret();
                vec![Shape::ellipse_stroke(r.center(), r.size() / 2.0, traco)]
            }
            Forma::Linha => vec![Shape::line_segment([self.a, self.b], traco)],
            Forma::Seta => {
                let d = self.b - self.a;
                let dir = d.normalized();
                let ponta = (traco.width * 2.0 + 8.0).min(d.length());
                let base = self.b - dir * ponta;
                let lado = dir.rot90() * ponta * 0.6;
                vec![
                    Shape::line_segment([self.a, base], traco),
                    Shape::convex_polygon(
                        vec![self.b, base + lado, base - lado],
                        self.cor(),
                        Stroke::NONE,
                    ),
                ]
            }
            Forma::Texto(t) => {
                // A fonte do egui é fina demais para marcar um print; a segunda passada engrossa.
                let grosso = vec2(self.letra / 26.0, 0.0);
                [self.a, self.a + grosso]
                    .map(|p| Shape::galley(p, self.galley(ctx, t), self.cor()))
                    .to_vec()
            }
        }
    }

    fn vazia(&self) -> bool {
        match &self.forma {
            Forma::Texto(t) => t.trim().is_empty(),
            _ => self.a.distance(self.b) < MINIMO,
        }
    }

    fn distancia(&self, p: Pos2) -> f32 {
        let r = self.ret();
        match self.forma {
            Forma::Retangulo => r.signed_distance_to_pos(p).abs(),
            Forma::Elipse => {
                let raio = (r.size() / 2.0).max(Vec2::splat(1.0));
                (((p - r.center()) / raio).length() - 1.0).abs() * raio.min_elem()
            }
            Forma::Linha | Forma::Seta => {
                let d = self.b - self.a;
                let t = ((p - self.a).dot(d) / d.length_sq().max(1.0)).clamp(0.0, 1.0);
                p.distance(self.a + d * t)
            }
            Forma::Texto(_) => r.distance_to_pos(p),
        }
    }

    /// Pontos que redimensionam a marcação; o índice é o usado em `mover_ponto`.
    pub fn pontos(&self) -> Vec<Pos2> {
        let (a, b) = (self.a, self.b);
        match self.forma {
            Forma::Retangulo | Forma::Elipse => cantos(a, b),
            Forma::Linha | Forma::Seta => vec![a, b],
            Forma::Texto(_) => {
                let r = self.ret().expand(FOLGA_TEXTO);
                cantos(r.min, r.max)
            }
        }
    }

    pub fn ponto_em(&self, p: Pos2) -> Option<usize> {
        self.pontos().iter().position(|q| q.distance(p) <= PEGA)
    }

    /// `travar` faz quadrado, círculo ou ângulo múltiplo de 45°.
    pub fn mover_ponto(&mut self, ponto: usize, mut p: Pos2, travar: bool) {
        let (a, b) = (self.a, self.b);
        if travar {
            let fixo = [b, a, pos2(b.x, a.y), pos2(a.x, b.y)][ponto];
            let d = p - fixo;
            p = fixo
                + if matches!(self.forma, Forma::Linha | Forma::Seta) {
                    Vec2::angled((d.angle() / FRAC_PI_4).round() * FRAC_PI_4) * d.length()
                } else {
                    let lado = d.abs().max_elem();
                    vec2(lado.copysign(d.x), lado.copysign(d.y))
                };
        }
        match ponto {
            0 => self.a = p,
            1 => self.b = p,
            2 => (self.a.x, self.b.y) = (p.x, p.y),
            _ => (self.b.x, self.a.y) = (p.x, p.y),
        }
    }

    /// O texto cresce pela letra, mantendo a proporção e o canto oposto no lugar.
    pub fn redimensionar_texto(&mut self, ponto: usize, p: Pos2, ctx: &Context) {
        let pontos = self.pontos();
        let (canto, oposto) = (pontos[ponto], pontos[[1, 0, 3, 2][ponto]]);
        let (antes, agora) = (canto - oposto, p - oposto);
        // Projetar na diagonal evita saltos quando o mouse se move em um eixo só.
        let fator = agora.dot(antes) / antes.length_sq();
        let fixo = pos2(
            if antes.x > 0.0 { self.a.x } else { self.b.x },
            if antes.y > 0.0 { self.a.y } else { self.b.y },
        );
        // Inteiro para não encher o atlas de fontes com um tamanho por movimento.
        self.letra = (self.letra * fator).round().clamp(LETRA_MIN, LETRA_MAX);
        self.medir(ctx);
        let tamanho = self.b - self.a;
        self.a = pos2(
            if antes.x > 0.0 {
                fixo.x
            } else {
                fixo.x - tamanho.x
            },
            if antes.y > 0.0 {
                fixo.y
            } else {
                fixo.y - tamanho.y
            },
        );
        self.b = self.a + tamanho;
    }

    pub fn mover(&mut self, delta: Vec2) {
        self.a += delta;
        self.b += delta;
    }
}

fn cantos(a: Pos2, b: Pos2) -> Vec<Pos2> {
    vec![a, b, pos2(a.x, b.y), pos2(b.x, a.y)]
}

/// As marcações e o histórico delas.
#[derive(Default)]
pub struct Quadro {
    pub marcas: Vec<Marca>,
    passado: Vec<Vec<Marca>>,
    futuro: Vec<Vec<Marca>>,
}

impl Quadro {
    /// Fecha uma alteração começada com `antes`, descartando marcações vazias.
    pub fn registrar(&mut self, antes: Vec<Marca>) {
        self.marcas.retain(|m| !m.vazia());
        if self.marcas != antes {
            self.passado.push(antes);
            self.futuro.clear();
        }
    }

    pub fn desfazer(&mut self) {
        if let Some(m) = self.passado.pop() {
            self.futuro.push(std::mem::replace(&mut self.marcas, m));
        }
    }

    pub fn refazer(&mut self) {
        if let Some(m) = self.futuro.pop() {
            self.passado.push(std::mem::replace(&mut self.marcas, m));
        }
    }

    /// A marcação mais à frente perto do ponto.
    pub fn em(&self, p: Pos2) -> Option<usize> {
        self.marcas
            .iter()
            .rposition(|m| m.distancia(p) <= PEGA + TRACOS[m.estilo.traco] / 2.0)
    }

    /// Como `em`, mas clicar no miolo de uma forma também vale; entre várias, a menor.
    pub fn em_ou_dentro(&self, p: Pos2) -> Option<usize> {
        self.em(p).or_else(|| {
            let area = |n: &usize| self.marcas[*n].ret().area();
            (0..self.marcas.len())
                .filter(|&n| {
                    let m = &self.marcas[n];
                    matches!(m.forma, Forma::Retangulo | Forma::Elipse) && m.ret().contains(p)
                })
                .min_by(|a, b| area(a).total_cmp(&area(b)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marca(forma: Forma, a: [f32; 2], b: [f32; 2]) -> Marca {
        Marca {
            forma,
            a: a.into(),
            b: b.into(),
            estilo: Estilo::default(),
            letra: LETRAS[0],
        }
    }

    #[test]
    fn retangulo_so_e_pego_pela_borda() {
        let mut q = Quadro::default();
        q.marcas
            .push(marca(Forma::Retangulo, [100.0, 100.0], [300.0, 300.0]));
        assert_eq!(q.em(pos2(102.0, 200.0)), Some(0));
        assert_eq!(q.em(pos2(200.0, 200.0)), None);
    }

    #[test]
    fn miolo_pega_a_menor_forma_que_contem_o_ponto() {
        let mut q = Quadro::default();
        q.marcas
            .push(marca(Forma::Elipse, [180.0, 180.0], [220.0, 220.0]));
        q.marcas
            .push(marca(Forma::Retangulo, [0.0, 0.0], [400.0, 400.0]));
        assert_eq!(q.em_ou_dentro(pos2(200.0, 200.0)), Some(0));
        assert_eq!(q.em_ou_dentro(pos2(500.0, 200.0)), None);
    }

    fn texto_puxado(ponto: usize, delta: Vec2) -> (Marca, Marca) {
        let ctx = Context::default();
        ctx.begin_pass(Default::default());
        let mut m = marca(
            Forma::Texto("Sidecrop".into()),
            [100.0, 100.0],
            [100.0, 100.0],
        );
        m.medir(&ctx);
        let antes = m.clone();
        let p = m.pontos()[ponto] + delta;
        m.redimensionar_texto(ponto, p, &ctx);
        ctx.end_pass().textures_delta.clear();
        (antes, m)
    }

    #[test]
    fn puxar_o_canto_do_texto_aumenta_a_letra_e_segura_o_oposto() {
        let (antes, m) = texto_puxado(0, vec2(-80.0, -20.0));
        assert!(m.letra > antes.letra);
        assert!(m.b.distance(antes.b) < 0.01, "{:?} {:?}", m.b, antes.b);
    }

    #[test]
    fn agarrar_o_canto_do_texto_sem_mexer_nao_muda_nada() {
        for ponto in 0..4 {
            let (antes, m) = texto_puxado(ponto, Vec2::ZERO);
            assert_eq!(m.letra, antes.letra);
            assert!(m.a.distance(antes.a) < 0.01);
        }
    }

    #[test]
    fn texto_nunca_fica_menor_que_o_minimo() {
        assert_eq!(texto_puxado(1, vec2(-900.0, -900.0)).1.letra, LETRA_MIN);
    }

    #[test]
    fn linha_e_pega_no_meio_mas_nao_alem_das_pontas() {
        let m = marca(Forma::Linha, [0.0, 0.0], [100.0, 0.0]);
        assert_eq!(m.distancia(pos2(50.0, 4.0)), 4.0);
        assert_eq!(m.distancia(pos2(130.0, 0.0)), 30.0);
    }

    #[test]
    fn shift_faz_quadrado_para_qualquer_lado() {
        let mut m = marca(Forma::Retangulo, [100.0, 100.0], [100.0, 100.0]);
        m.mover_ponto(1, pos2(40.0, 130.0), true);
        assert_eq!(m.b, pos2(40.0, 160.0));
    }

    #[test]
    fn shift_trava_a_seta_na_horizontal() {
        let mut m = marca(Forma::Seta, [0.0, 0.0], [0.0, 0.0]);
        m.mover_ponto(1, pos2(100.0, 10.0), true);
        assert!(m.b.y.abs() < 0.001 && m.b.x > 100.0);
    }

    #[test]
    fn cada_canto_move_so_os_seus_lados() {
        let mut m = marca(Forma::Elipse, [0.0, 0.0], [10.0, 10.0]);
        m.mover_ponto(2, pos2(-5.0, 20.0), false);
        assert_eq!((m.a, m.b), (pos2(-5.0, 0.0), pos2(10.0, 20.0)));
    }

    #[test]
    fn desfazer_e_refazer_voltam_ao_mesmo_estado() {
        let mut q = Quadro::default();
        q.marcas.push(marca(Forma::Linha, [0.0, 0.0], [50.0, 0.0]));
        q.registrar(vec![]);
        let feito = q.marcas.clone();
        q.desfazer();
        assert!(q.marcas.is_empty());
        q.refazer();
        assert_eq!(q.marcas, feito);
    }

    #[test]
    fn clique_sem_arrastar_nao_cria_marca_nem_passo_de_desfazer() {
        let mut q = Quadro::default();
        q.marcas.push(marca(Forma::Seta, [5.0, 5.0], [6.0, 5.0]));
        q.registrar(vec![]);
        assert!(q.marcas.is_empty() && q.passado.is_empty());
    }
}
