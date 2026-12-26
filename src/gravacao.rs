//! Grava as marcações na imagem com a mesma geometria que o egui pinta na tela.

use eframe::egui::{
    ColorImage, Context, Pos2, Rect, Vec2,
    epaint::{ClippedShape, Primitive, Vertex},
};
use xcap::image::{Rgba as Pixel, RgbaImage, imageops};

use crate::marcas::Marca;

/// Junta em uma imagem só o pedaço de cada monitor. `telas` traz a área de cada um na mesa, que começa
/// em `canto`; onde não há monitor fica preto.
pub fn compor<'a>(
    telas: impl IntoIterator<Item = (&'a RgbaImage, Rect)>,
    canto: Pos2,
    escala: f32,
    [x, y, w, h]: [u32; 4],
) -> RgbaImage {
    let mut saida = RgbaImage::from_pixel(w, h, Pixel([0, 0, 0, 255]));
    for (imagem, area) in telas {
        let em = ((area.min - canto) * escala).round();
        let (dx, dy) = (em.x as i64 - i64::from(x), em.y as i64 - i64::from(y));
        let tam = (area.size() * escala).round();
        let (tw, th) = (tam.x as u32, tam.y as u32);
        if imagem.dimensions() == (tw, th) {
            imageops::replace(&mut saida, imagem, dx, dy);
        } else {
            let ajustada = imageops::resize(imagem, tw, th, imageops::FilterType::Triangle);
            imageops::replace(&mut saida, &ajustada, dx, dy);
        }
    }
    saida
}

/// `imagem` é o recorte; `origem` é o canto dele em pixels da mesa e `escala`, pixels por ponto.
pub fn gravar(ctx: &Context, marcas: &[Marca], origem: Vec2, escala: f32, imagem: &mut RgbaImage) {
    let formas = marcas
        .iter()
        .flat_map(|m| m.desenhar(ctx))
        .map(|shape| ClippedShape {
            clip_rect: Rect::EVERYTHING,
            shape,
            transform_after_tessellation: Default::default(),
        })
        .collect();
    pintar(ctx, formas, origem, escala, imagem);
}

/// Pinta as formas por cima do que já há em `imagem`, inclusive se for transparente.
pub fn pintar(
    ctx: &Context,
    formas: Vec<ClippedShape>,
    origem: Vec2,
    escala: f32,
    imagem: &mut RgbaImage,
) {
    let malhas = ctx.tessellate(formas, ctx.pixels_per_point());
    let fonte = ctx.fonts(|f| f.image());
    for malha in malhas {
        if let Primitive::Mesh(m) = malha.primitive {
            for t in m.indices.as_chunks::<3>().0 {
                let v = [0, 1, 2].map(|i| {
                    let v = m.vertices[t[i] as usize];
                    Vertex {
                        pos: (v.pos.to_vec2() * escala - origem).to_pos2(),
                        ..v
                    }
                });
                triangulo(v, &fonte, imagem);
            }
        }
    }
}

fn triangulo(mut v: [Vertex; 3], fonte: &ColorImage, imagem: &mut RgbaImage) {
    let area = lado(v[0].pos, v[1].pos, v[2].pos);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    if area < 0.0 {
        v.swap(1, 2);
    }
    let area = area.abs();
    let caixa = Rect::from_points(&v.map(|v| v.pos));
    let (w, h) = imagem.dimensions();
    let faixa = |min: f32, max: f32, fim: u32| {
        (min.floor().max(0.0) as u32)..(max.ceil().max(0.0) as u32).min(fim)
    };
    for y in faixa(caixa.min.y, caixa.max.y, h) {
        // Só o trecho da linha que o triângulo cruza: um traço longo na diagonal tem caixa enorme.
        let meio = y as f32 + 0.5;
        let (mut min, mut max) = (caixa.max.x, caixa.min.x);
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (v[i].pos, v[j].pos)) {
            if (a.y <= meio) != (b.y <= meio) {
                let x = a.x + (meio - a.y) / (b.y - a.y) * (b.x - a.x);
                (min, max) = (min.min(x), max.max(x));
            }
        }
        // Um pixel de folga cobre o arredondamento; o teste exato continua abaixo.
        for x in faixa(
            (min - 1.0).max(caixa.min.x),
            (max + 1.0).min(caixa.max.x),
            w,
        ) {
            let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            let pesos = [(1, 2), (2, 0), (0, 1)].map(|(i, j)| (lado(v[i].pos, v[j].pos, p), i, j));
            if !pesos
                .iter()
                .all(|&(e, i, j)| e > 0.0 || (e == 0.0 && dono(v[i].pos, v[j].pos)))
            {
                continue;
            }
            let k = pesos.map(|(e, ..)| e / area);
            let mut cor = [0.0; 4];
            let mut uv = Vec2::ZERO;
            for (v, k) in v.iter().zip(k) {
                for (c, canal) in cor.iter_mut().zip(v.color.to_array()) {
                    *c += f32::from(canal) / 255.0 * k;
                }
                uv += v.uv.to_vec2() * k;
            }
            let textura = amostra(fonte, uv);
            let alfa = cor[3] * textura[3];
            let Pixel(fundo) = imagem.get_pixel_mut(x, y);
            for c in 0..4 {
                let valor = cor[c] * textura[c] * 255.0 + f32::from(fundo[c]) * (1.0 - alfa);
                fundo[c] = valor.round() as u8;
            }
        }
    }
}

fn lado(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Um pixel exatamente na aresta comum pertence a só um dos triângulos, senão seria pintado duas vezes.
fn dono(a: Pos2, b: Pos2) -> bool {
    b.y < a.y || (b.y == a.y && b.x > a.x)
}

/// Interpolação bilinear, como a da placa de vídeo.
fn amostra(img: &ColorImage, uv: Vec2) -> [f32; 4] {
    let [w, h] = img.resolution();
    let (x, y) = (uv.x * w as f32 - 0.5, uv.y * h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let mut soma = [0.0; 4];
    for (dx, dy, k) in [
        (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
        (1.0, 0.0, fx * (1.0 - fy)),
        (0.0, 1.0, (1.0 - fx) * fy),
        (1.0, 1.0, fx * fy),
    ] {
        let px = ((x.floor() + dx).max(0.0) as usize).min(w - 1);
        let py = ((y.floor() + dy).max(0.0) as usize).min(h - 1);
        for (s, c) in soma.iter_mut().zip(img.pixels()[py * w + px].to_array()) {
            *s += f32::from(c) / 255.0 * k;
        }
    }
    soma
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marcas::{Estilo, Forma};
    use eframe::egui::{RawInput, vec2};

    fn gravar_em_branco(marca: Marca, origem: Vec2, escala: f32) -> RgbaImage {
        let ctx = Context::default();
        ctx.begin_pass(RawInput::default());
        let mut img = RgbaImage::from_pixel(100, 100, Pixel([255; 4]));
        gravar(&ctx, &[marca], origem, escala, &mut img);
        ctx.end_pass().textures_delta.clear();
        img
    }

    fn marca(forma: Forma, a: [f32; 2], b: [f32; 2]) -> Marca {
        Marca {
            forma,
            a: a.into(),
            b: b.into(),
            estilo: Estilo { cor: 0, traco: 1 },
            letra: 26.0,
        }
    }

    const VERMELHO: Pixel<u8> = Pixel([226, 46, 46, 255]);
    const BRANCO: Pixel<u8> = Pixel([255; 4]);

    #[test]
    fn compor_junta_dois_monitores_e_deixa_preto_onde_nao_ha_nenhum() {
        let (a, b) = (Pixel([1, 1, 1, 255]), Pixel([2, 2, 2, 255]));
        let (esq, dir) = (
            RgbaImage::from_pixel(10, 5, a),
            RgbaImage::from_pixel(10, 10, b),
        );
        let area = |x: f32, w: f32, h: f32| Rect::from_min_size(Pos2::new(x, 0.0), vec2(w, h));
        let telas = [
            (&dir, area(0.0, 10.0, 10.0)),
            (&esq, area(-10.0, 10.0, 5.0)),
        ];
        let img = compor(telas, Pos2::new(-10.0, 0.0), 1.0, [8, 3, 4, 4]);
        let em = |x, y| *img.get_pixel(x, y);
        assert_eq!(
            [em(1, 1), em(2, 1), em(1, 2)],
            [a, b, Pixel([0, 0, 0, 255])]
        );
    }

    #[test]
    fn retangulo_pinta_a_borda_e_preserva_o_resto() {
        let m = marca(Forma::Retangulo, [20.0, 20.0], [80.0, 80.0]);
        let img = gravar_em_branco(m, Vec2::ZERO, 1.0);
        assert_eq!(*img.get_pixel(50, 20), VERMELHO);
        assert_eq!(*img.get_pixel(50, 50), BRANCO);
        assert_eq!(*img.get_pixel(50, 10), BRANCO);
    }

    #[test]
    fn origem_e_escala_posicionam_a_marca_no_recorte() {
        let m = marca(Forma::Linha, [60.0, 50.0], [90.0, 50.0]);
        let img = gravar_em_branco(m, vec2(100.0, 50.0), 2.0);
        assert_eq!(*img.get_pixel(40, 50), VERMELHO); // (70, 50) * 2 - origem
        assert_eq!(*img.get_pixel(10, 50), BRANCO);
    }

    #[test]
    fn marca_que_sai_do_recorte_e_cortada_sem_falhar() {
        let m = marca(Forma::Seta, [-500.0, 50.0], [500.0, 50.0]);
        assert_eq!(
            *gravar_em_branco(m, Vec2::ZERO, 1.0).get_pixel(99, 50),
            VERMELHO
        );
    }

    #[test]
    fn linha_na_diagonal_e_pintada_inteira() {
        let m = marca(Forma::Linha, [10.0, 10.0], [90.0, 50.0]);
        let img = gravar_em_branco(m, Vec2::ZERO, 1.0);
        assert!((12..88).all(|x| *img.get_pixel(x, 10 + (x - 10) / 2) == VERMELHO));
        assert_eq!(*img.get_pixel(20, 45), BRANCO);
    }

    #[test]
    fn texto_e_gravado() {
        let m = marca(Forma::Texto("Olá".into()), [10.0, 10.0], [10.0, 10.0]);
        let img = gravar_em_branco(m, Vec2::ZERO, 1.0);
        assert!(img.pixels().filter(|p| **p != BRANCO).count() > 50);
    }
}
