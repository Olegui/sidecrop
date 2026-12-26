//! Geometria da seleção. Fora a barra, tudo usa as coordenadas da mesa: os monitores lado a lado.

use eframe::egui::{CursorIcon, Pos2, Rect, Vec2, pos2, vec2};

/// Distância da borda em que o mouse já a agarra.
const PEGA: f32 = 8.0;
const FOLGA_BARRA: f32 = 10.0;
/// Distância em que a divisa entre dois monitores atrai a borda, para dar para pegar um monitor exato.
const IMA: f32 = 8.0;

/// O que o mouse segura em cada eixo: -1 = borda mínima, 1 = borda máxima, 0 = nenhuma.
/// Com os dois eixos em 0, o arraste move a seleção inteira.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arraste {
    x: i8,
    y: i8,
    /// Distância entre o mouse e a borda agarrada, para ela não pular ao clicar.
    folga: Vec2,
}

impl Arraste {
    pub fn nova_selecao() -> Self {
        Self {
            x: 1,
            y: 1,
            folga: Vec2::ZERO,
        }
    }

    /// `None` quando o ponto está fora da seleção.
    pub fn em(sel: Rect, p: Pos2) -> Option<Self> {
        if !sel.expand(PEGA).contains(p) {
            return None;
        }
        let x = borda(p.x, sel.min.x, sel.max.x);
        let y = borda(p.y, sel.min.y, sel.max.y);
        let agarrado = pos2(
            if x == 1 { sel.max.x } else { sel.min.x },
            if y == 1 { sel.max.y } else { sel.min.y },
        );
        Some(Self {
            x,
            y,
            folga: p - agarrado,
        })
    }

    /// Durante o arraste o retângulo pode ficar invertido; normalize ao soltar.
    pub fn aplicar(self, sel: Rect, p: Pos2, telas: &[Rect], px: f32) -> Rect {
        let tela = uniao(telas);
        let alvo = p - self.folga;
        if self.x == 0 && self.y == 0 {
            return mover(sel, alvo - sel.min, tela);
        }
        let mut r = sel;
        let x = ate_a_borda(p.x, alvo.x, tela.min.x, tela.max.x, px);
        let y = ate_a_borda(p.y, alvo.y, tela.min.y, tela.max.y, px);
        let Pos2 { x, y } = na_divisa(pos2(x, y), telas);
        match self.x {
            -1 => r.min.x = x,
            1 => r.max.x = x,
            _ => {}
        }
        match self.y {
            -1 => r.min.y = y,
            1 => r.max.y = y,
            _ => {}
        }
        r
    }

    pub fn cursor(self) -> CursorIcon {
        match (self.x, self.y) {
            (0, 0) => CursorIcon::Move,
            (0, _) => CursorIcon::ResizeVertical,
            (_, 0) => CursorIcon::ResizeHorizontal,
            (x, y) if x == y => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}

fn borda(p: f32, min: f32, max: f32) -> i8 {
    let (ao_min, ao_max) = ((p - min).abs(), (p - max).abs());
    if ao_min.min(ao_max) > PEGA {
        0
    } else if ao_max <= ao_min {
        1
    } else {
        -1
    }
}

/// O mouse para no último pixel, então encostar nele precisa valer como a borda da tela.
fn ate_a_borda(mouse: f32, alvo: f32, min: f32, max: f32, px: f32) -> f32 {
    if mouse >= max - px * 1.01 {
        max
    } else if mouse <= min {
        min
    } else {
        alvo.clamp(min, max)
    }
}

/// Monitores vizinhos se encostam, e para o `intersects` do egui isso já conta.
pub fn sobrepoe(a: Rect, b: Rect) -> bool {
    a.intersect(b).is_positive()
}

pub fn uniao(telas: &[Rect]) -> Rect {
    telas.iter().fold(Rect::NOTHING, |a, b| a.union(*b))
}

/// Encosta o ponto na divisa entre monitores, se estiver perto dela.
pub fn na_divisa(p: Pos2, telas: &[Rect]) -> Pos2 {
    let fora = uniao(telas);
    let puxar = |v: f32, min: f32, max: f32, bordas: &mut dyn Iterator<Item = f32>| {
        bordas
            .filter(|b| *b > min && *b < max && (b - v).abs() <= IMA)
            .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
            .unwrap_or(v)
    };
    pos2(
        puxar(
            p.x,
            fora.min.x,
            fora.max.x,
            &mut telas.iter().flat_map(|t| [t.min.x, t.max.x]),
        ),
        puxar(
            p.y,
            fora.min.y,
            fora.max.y,
            &mut telas.iter().flat_map(|t| [t.min.y, t.max.y]),
        ),
    )
}

pub fn mover(sel: Rect, delta: Vec2, tela: Rect) -> Rect {
    let min = (sel.min + delta).min(tela.max - sel.size()).max(tela.min);
    Rect::from_min_size(min, sel.size())
}

/// Estica ou encolhe pelo canto inferior direito, sem sumir nem sair da tela.
pub fn redimensionar(sel: Rect, delta: Vec2, tela: Rect, px: f32) -> Rect {
    let max = (sel.max + delta)
        .max(sel.min + Vec2::splat(px))
        .min(tela.max);
    Rect::from_min_max(sel.min, max)
}

/// Lugar da barra fora da seleção, ou `None` se não sobrar espaço nesta tela.
pub fn lugar_da_barra(sel: Rect, tela: Rect, barra: Vec2) -> Option<Rect> {
    let x = sel.min.x.min(tela.max.x - barra.x).max(tela.min.x);
    let y = sel.min.y.min(tela.max.y - barra.y).max(tela.min.y);
    [
        pos2(x, sel.max.y + FOLGA_BARRA),
        pos2(x, sel.min.y - FOLGA_BARRA - barra.y),
        pos2(sel.max.x + FOLGA_BARRA, y),
        pos2(sel.min.x - FOLGA_BARRA - barra.x, y),
    ]
    .into_iter()
    .map(|min| Rect::from_min_size(min, barra))
    .find(|r| tela.contains_rect(*r))
}

/// Para quando não há espaço fora: na parte de baixo da seleção, deslocada pelo que o usuário arrastou.
pub fn barra_dentro(sel: Rect, tela: Rect, barra: Vec2, desvio: Vec2) -> Rect {
    let visivel = sel.intersect(tela);
    let min = pos2(
        visivel.center().x - barra.x / 2.0,
        visivel.max.y - FOLGA_BARRA - barra.y,
    );
    mover(Rect::from_min_size(min.round(), barra), desvio, tela)
}

/// Seleção em pixels da imagem: `[x, y, largura, altura]`. `None` se for vazia.
pub fn em_pixels(sel: Rect, tela: Rect, imagem: [u32; 2]) -> Option<[u32; 4]> {
    let limite = vec2(imagem[0] as f32, imagem[1] as f32);
    let escala = limite / tela.size();
    let min = ((sel.min - tela.min) * escala)
        .round()
        .clamp(Vec2::ZERO, limite);
    let max = ((sel.max - tela.min) * escala)
        .round()
        .clamp(Vec2::ZERO, limite);
    let tam = max - min;
    (tam.x >= 1.0 && tam.y >= 1.0).then_some([
        min.x as u32,
        min.y as u32,
        tam.x as u32,
        tam.y as u32,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const BARRA: Vec2 = vec2(400.0, 40.0);

    fn ret(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    fn tela() -> Rect {
        ret(0.0, 0.0, 1920.0, 1080.0)
    }

    #[test]
    fn barra_nunca_cobre_a_selecao_nem_sai_da_tela() {
        for x0 in (0..1920).step_by(120) {
            for y0 in (0..1080).step_by(90) {
                for x1 in (x0 + 120..=1920).step_by(120) {
                    for y1 in (y0 + 90..=1080).step_by(90) {
                        let sel = ret(x0 as f32, y0 as f32, x1 as f32, y1 as f32);
                        if let Some(b) = lugar_da_barra(sel, tela(), BARRA) {
                            assert!(!b.intersects(sel), "{b:?} cobre {sel:?}");
                            assert!(tela().contains_rect(b), "{b:?} fora da tela");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn barra_some_quando_a_selecao_ocupa_a_tela_toda() {
        assert_eq!(lugar_da_barra(tela(), tela(), BARRA), None);
    }

    #[test]
    fn barra_dentro_fica_na_tela_mesmo_arrastada_para_longe() {
        for desvio in [Vec2::ZERO, vec2(-5000.0, -5000.0), vec2(5000.0, 5000.0)] {
            assert!(tela().contains_rect(barra_dentro(tela(), tela(), BARRA, desvio)));
        }
    }

    fn duas_telas() -> [Rect; 2] {
        [tela(), ret(-1920.0, 0.0, 0.0, 1080.0)]
    }

    #[test]
    fn monitor_vizinho_que_so_encosta_nao_faz_parte_da_selecao() {
        let [direita, esquerda] = duas_telas();
        assert!(!sobrepoe(esquerda, direita));
        assert!(sobrepoe(esquerda, ret(-1.0, 0.0, 500.0, 500.0)));
    }

    #[test]
    fn selecao_atravessa_de_um_monitor_para_o_outro() {
        let inicio = ret(500.0, 100.0, 500.0, 100.0);
        let r = Arraste::nova_selecao().aplicar(inicio, pos2(-700.0, 900.0), &duas_telas(), 1.0);
        assert_eq!(r, ret(500.0, 100.0, -700.0, 900.0));
    }

    #[test]
    fn divisa_entre_monitores_atrai_mas_a_borda_externa_nao() {
        let perto = |x| na_divisa(pos2(x, 500.0), &duas_telas()).x;
        assert_eq!(
            [perto(-6.0), perto(5.0), perto(20.0), perto(1915.0)],
            [0.0, 0.0, 20.0, 1915.0]
        );
    }

    #[test]
    fn arrastar_ate_o_ultimo_pixel_inclui_a_borda_da_tela() {
        let inicio = Rect::from_min_max(Pos2::ZERO, Pos2::ZERO);
        let r = Arraste::nova_selecao().aplicar(inicio, pos2(1919.0, 1079.0), &[tela()], 1.0);
        assert_eq!(em_pixels(r, tela(), [1920, 1080]), Some([0, 0, 1920, 1080]));
    }

    #[test]
    fn agarrar_a_borda_sem_mexer_o_mouse_nao_altera_a_selecao() {
        let sel = ret(100.0, 100.0, 500.0, 400.0);
        let p = pos2(505.0, 250.0);
        let a = Arraste::em(sel, p).unwrap();
        assert_eq!(a.aplicar(sel, p, &[tela()], 1.0), sel);
    }

    #[test]
    fn arrastar_o_meio_move_sem_sair_da_tela() {
        let sel = ret(100.0, 100.0, 500.0, 400.0);
        let a = Arraste::em(sel, pos2(300.0, 250.0)).unwrap();
        assert_eq!(
            a.aplicar(sel, pos2(0.0, 0.0), &[tela()], 1.0),
            ret(0.0, 0.0, 400.0, 300.0)
        );
    }

    #[test]
    fn pixels_respeitam_a_escala_do_monitor() {
        let tela = ret(0.0, 0.0, 1280.0, 720.0); // 1920x1080 a 150%
        assert_eq!(
            em_pixels(ret(10.0, 20.0, 110.0, 70.0), tela, [1920, 1080]),
            Some([15, 30, 150, 75])
        );
    }

    #[test]
    fn clique_sem_arrastar_nao_gera_recorte() {
        assert_eq!(
            em_pixels(ret(5.0, 5.0, 5.0, 5.0), tela(), [1920, 1080]),
            None
        );
    }
}
