use eframe::egui::{
    self, Color32, ColorImage, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use std::fs;
use std::path::Path;

pub const BG_PURE_BLACK: Color32 = Color32::from_rgb(0, 0, 0);
pub const PANEL_BG: Color32 = Color32::from_rgb(7, 7, 7);
pub const CARD_BG: Color32 = Color32::from_rgb(14, 14, 14);
pub const CARD_BG_HOVER: Color32 = Color32::from_rgb(20, 20, 20);
pub const CARD_BG_SELECTED: Color32 = Color32::from_rgb(19, 19, 19);
pub const BTN_BG: Color32 = Color32::from_rgb(8, 8, 8);
pub const BTN_BG_HOVER: Color32 = Color32::from_rgb(17, 17, 17);
pub const BTN_BG_ACTIVE: Color32 = Color32::from_rgb(24, 24, 24);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 242);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 148, 148);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(82, 82, 82);

pub const DOT_GREEN: Color32 = Color32::from_rgb(70, 214, 40);
pub const DOT_ORANGE: Color32 = Color32::from_rgb(255, 152, 36);
pub const DOT_RED: Color32 = Color32::from_rgb(229, 68, 68);
pub const DOT_GRAY: Color32 = Color32::from_rgb(68, 68, 68);

pub const ACCENT_DANGER: Color32 = Color32::from_rgb(225, 82, 82);
pub const ACCENT_WARN: Color32 = Color32::from_rgb(232, 193, 90);
pub const ACCENT_CMD: Color32 = Color32::from_rgb(138, 232, 108);

pub const MODAL_FADE_DURATION: f32 = 0.13;

pub fn font_unbounded(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("unbounded".into()))
}

pub fn font_unbounded_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("unbounded_bold".into()))
}

pub fn font_montserrat(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("montserrat".into()))
}

pub fn font_inter(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("inter".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn fade_color(color: Color32, alpha_factor: f32) -> Color32 {
    let a = ((color.a() as f32) * alpha_factor.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn modal_fade_alpha(ctx: &egui::Context, start_time: f64) -> f32 {
    let now = ctx.input(|i| i.time);
    let elapsed = ((now - start_time) as f32).max(0.0);
    if elapsed >= MODAL_FADE_DURATION {
        return 1.0;
    }
    ctx.request_repaint();
    ease_out_cubic((elapsed / MODAL_FADE_DURATION).clamp(0.0, 1.0))
}

pub fn modal_visibility_alpha(
    ctx: &egui::Context,
    fade_start: f64,
    closing_start: Option<f64>,
) -> (f32, bool) {
    let now = ctx.input(|i| i.time);
    if let Some(t0) = closing_start {
        let elapsed = ((now - t0) as f32).max(0.0);
        if elapsed >= MODAL_FADE_DURATION {
            return (0.0, true);
        }
        ctx.request_repaint();
        let a = 1.0 - ease_out_cubic((elapsed / MODAL_FADE_DURATION).clamp(0.0, 1.0));
        return (a, false);
    }
    (modal_fade_alpha(ctx, fade_start), false)
}

pub fn clicked_outside_rect(ctx: &egui::Context, card_rect: Rect, open_time: f64) -> bool {
    let now = ctx.input(|i| i.time);
    if (now - open_time) < 0.08 {
        return false;
    }
    ctx.input(|i| {
        if !i.pointer.primary_released() {
            return false;
        }
        let origin_out = i
            .pointer
            .press_origin()
            .map(|p| !card_rect.contains(p))
            .unwrap_or(false);
        let release_out = i
            .pointer
            .interact_pos()
            .or_else(|| i.pointer.latest_pos())
            .map(|p| !card_rect.contains(p))
            .unwrap_or(false);
        origin_out && release_out
    })
}

pub fn cover_crop_uv(box_size: Vec2, img_aspect: f32) -> Rect {
    let box_aspect = box_size.x / box_size.y.max(1.0);
    let aspect = img_aspect.max(0.01);
    if aspect > box_aspect {
        let w_frac = box_aspect / aspect;
        let margin = (1.0 - w_frac) * 0.5;
        Rect::from_min_max(Pos2::new(margin, 0.0), Pos2::new(1.0 - margin, 1.0))
    } else {
        let h_frac = aspect / box_aspect;
        let margin = (1.0 - h_frac) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, margin), Pos2::new(1.0, 1.0 - margin))
    }
}

pub fn load_texture_from_path(ctx: &egui::Context, path: &Path) -> Option<(TextureHandle, f32)> {
    let bytes = fs::read(path).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let orig_w = dyn_img.width();
    let orig_h = dyn_img.height();
    if orig_w == 0 || orig_h == 0 {
        return None;
    }
    let aspect = orig_w as f32 / orig_h as f32;
    let resized = if orig_w > 1200 || orig_h > 480 {
        dyn_img.resize(1200, 480, image::imageops::FilterType::CatmullRom)
    } else {
        dyn_img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    let color_image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
    let handle = ctx.load_texture(
        format!("srv_banner_{}", path.to_string_lossy()),
        color_image,
        TextureOptions::LINEAR,
    );
    Some((handle, aspect))
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_PURE_BLACK;
    visuals.window_fill = Color32::from_rgb(10, 10, 10);
    visuals.window_stroke = Stroke::NONE;
    visuals.window_rounding = Rounding::same(14.0);
    visuals.extreme_bg_color = Color32::from_rgb(14, 14, 14);
    visuals.faint_bg_color = Color32::from_rgb(14, 14, 14);
    visuals.selection.bg_fill = Color32::from_rgb(48, 48, 48);
    visuals.selection.stroke = Stroke::NONE;

    visuals.widgets.noninteractive.bg_fill = PANEL_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    visuals.widgets.inactive.bg_fill = CARD_BG;
    visuals.widgets.inactive.weak_bg_fill = CARD_BG;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);

    visuals.widgets.hovered.bg_fill = CARD_BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = CARD_BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);

    visuals.widgets.active.bg_fill = BTN_BG_ACTIVE;
    visuals.widgets.active.weak_bg_fill = BTN_BG_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(8.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.scroll.bar_width = 4.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.floating = true;
    ctx.set_style(style);
}
