//! O que as janelas comuns têm em comum (só no Windows): cores, letras e o topo, no lugar da barra do sistema.

use std::error::Error;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, Frame, Id, Panel, PointerButton, Rect, Role, Sense,
    Stroke, TextureHandle, TextureOptions, Theme, Ui, Vec2, ViewportBuilder, ViewportCommand,
    WidgetInfo, pos2, vec2,
};
use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};

use xcap::image::{self, imageops::FilterType};

use crate::barra;
use crate::idioma::{IDIOMAS, t};

pub const TOPO: f32 = 36.0;
const BOTAO: Vec2 = vec2(40.0, 30.0);
const ICONE_MINIMIZAR: char = '\u{f0c1}'; // minimize_line
const ICONE_FECHAR: char = '\u{ebc3}'; // close_line

pub fn janela(titulo: String, tamanho: Vec2) -> Result<ViewportBuilder, Box<dyn Error>> {
    let icone = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"))?;
    Ok(ViewportBuilder::default()
        .with_title(titulo)
        .with_icon(icone)
        .with_inner_size(tamanho)
        .with_decorations(false)
        .with_resizable(false)
        .with_maximize_button(false))
}

/// Sem a barra do sistema, o Windows 11 só arredonda os cantos se for pedido; o 10 ignora.
pub fn arredondar(cc: &eframe::CreationContext<'_>) {
    let Ok(RawWindowHandle::Win32(j)) = cc.window_handle().map(|j| j.as_raw()) else {
        return;
    };
    let canto = DWMWCP_ROUND;
    // SAFETY: a janela existe, e o valor tem o tamanho informado.
    unsafe {
        DwmSetWindowAttribute(
            j.hwnd.get() as _,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            (&raw const canto).cast(),
            size_of_val(&canto) as u32,
        );
    }
}

/// Fontes e cores, as mesmas da barra.
pub fn preparar(ctx: &egui::Context) {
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
        v.selection.bg_fill = barra::cinza(80);
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let w = &mut v.widgets;
        for (e, fundo) in [
            (&mut w.noninteractive, 28),
            (&mut w.inactive, 44),
            (&mut w.hovered, 58),
            (&mut w.active, 44),
            (&mut w.open, 58),
        ] {
            e.bg_fill = barra::cinza(fundo);
            e.weak_bg_fill = e.bg_fill;
            e.bg_stroke = Stroke::new(1.0, barra::BORDA);
            e.fg_stroke = Stroke::new(1.5, barra::CLARO);
            e.corner_radius = CornerRadius::same(6);
            e.expansion = 0.0;
        }
    });
}

/// Logo, nome e botões da janela; arrastar move. Devolve se clicaram em fechar.
pub fn topo(ui: &mut Ui, minimizar: bool) -> bool {
    let mut fechar = false;
    Panel::top("topo")
        .exact_size(TOPO)
        .frame(Frame::new().fill(barra::FUNDO))
        .show_separator_line(false)
        .show(ui, |ui| {
            let r = ui.max_rect();
            let fundo = ui.interact(r, ui.scope_id().with("mover"), Sense::click_and_drag());
            if fundo.drag_started_by(PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            let marca =
                Rect::from_center_size(pos2(r.min.x + 28.0, r.center().y), Vec2::splat(18.0));
            logo(ui, marca);
            ui.painter().text(
                pos2(marca.max.x + 8.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                "Sidecrop",
                barra::letra(),
                barra::cinza(160),
            );
            let largura = BOTAO.x * if minimizar { 2.0 } else { 1.0 };
            let canto = Rect::from_min_max(
                pos2(r.max.x - largura, r.min.y),
                pos2(r.max.x, r.min.y + BOTAO.y),
            );
            let redondo = CornerRadius {
                sw: 10,
                ..CornerRadius::ZERO
            };
            ui.painter().rect_filled(canto, redondo, barra::cinza(44));
            let x = Rect::from_min_size(pos2(canto.max.x - BOTAO.x, canto.min.y), BOTAO);
            let so_ele = if minimizar {
                CornerRadius::ZERO
            } else {
                redondo
            };
            fechar = botao(ui, x, so_ele, ICONE_FECHAR, t().fechar, barra::MARCA);
            if minimizar {
                let r = x.translate(vec2(-BOTAO.x, 0.0));
                let cor = barra::cinza(66);
                if botao(ui, r, redondo, ICONE_MINIMIZAR, t().minimizar, cor) {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
                }
            }
        });
    fechar
}

fn botao(
    ui: &Ui,
    r: Rect,
    canto: CornerRadius,
    icone: char,
    nome: &str,
    destaque: Color32,
) -> bool {
    let resposta = ui.interact(r, ui.scope_id().with(icone), Sense::click());
    if resposta.hovered() || resposta.has_focus() {
        ui.painter().rect_filled(r, canto, destaque);
    }
    barra::icone(ui.painter(), r, barra::CLARO, icone, 16.0);
    resposta.widget_info(|| WidgetInfo::labeled(Role::Button, true, nome));
    resposta.clicked()
}

/// O logo no tamanho exato em pixels: reduzido pela placa de vídeo, ele ficaria serrilhado.
fn logo(ui: &Ui, r: Rect) {
    let ctx = ui.ctx();
    let lado = (r.width() * ctx.pixels_per_point()).round() as u32;
    let id = Id::unique(("logo", lado));
    let textura = ctx.data(|d| d.get_temp::<TextureHandle>(id)).or_else(|| {
        let png = include_bytes!("../assets/logo.png");
        let grande = image::load_from_memory(png).ok()?.into_rgba8();
        let pequeno = image::imageops::resize(&grande, lado, lado, FilterType::Triangle);
        let cores = ColorImage::from_rgba_unmultiplied([lado as usize; 2], &pequeno);
        let t = ctx.load_texture("logo", cores, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        Some(t)
    });
    if let Some(t) = textura {
        let tudo = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(t.id(), r, tudo, Color32::WHITE);
    }
}
