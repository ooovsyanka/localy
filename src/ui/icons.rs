use super::theme::font_unbounded_bold;
use crate::config::ServerCore;
use eframe::egui::{
    self, Align2, Color32, ColorImage, Pos2, Rect, Rounding, Stroke, TextureHandle, TextureOptions,
    Vec2,
};
use std::collections::HashMap;

const SVG_ICON_CACHE_KEY: &str = "localy_svg_icon_cache";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SvgIcon {
    Check,
    Coffee,
    Copy,
    Folder,
    Forge,
    Link,
    Mods,
    Paper,
    Pencil,
    Plugin,
    Plus,
    Purpur,
    Reverse,
    RightArrow,
    Server,
    Trash,
    Version,
    Warning,
}

impl SvgIcon {
    fn svg_bytes(self) -> &'static [u8] {
        match self {
            SvgIcon::Check => include_bytes!("../../assets/icons/check.svg"),
            SvgIcon::Coffee => include_bytes!("../../assets/icons/coffee.svg"),
            SvgIcon::Copy => include_bytes!("../../assets/icons/copy.svg"),
            SvgIcon::Folder => include_bytes!("../../assets/icons/folder.svg"),
            SvgIcon::Forge => include_bytes!("../../assets/icons/forge.svg"),
            SvgIcon::Link => include_bytes!("../../assets/icons/link.svg"),
            SvgIcon::Mods => include_bytes!("../../assets/icons/mods.svg"),
            SvgIcon::Paper => include_bytes!("../../assets/icons/paper.svg"),
            SvgIcon::Pencil => include_bytes!("../../assets/icons/pencil.svg"),
            SvgIcon::Plugin => include_bytes!("../../assets/icons/plugin.svg"),
            SvgIcon::Plus => include_bytes!("../../assets/icons/plus.svg"),
            SvgIcon::Purpur => include_bytes!("../../assets/icons/purpur.svg"),
            SvgIcon::Reverse => include_bytes!("../../assets/icons/reverse.svg"),
            SvgIcon::RightArrow => include_bytes!("../../assets/icons/right_arrow.svg"),
            SvgIcon::Server => include_bytes!("../../assets/icons/server.svg"),
            SvgIcon::Trash => include_bytes!("../../assets/icons/trash.svg"),
            SvgIcon::Version => include_bytes!("../../assets/icons/version.svg"),
            SvgIcon::Warning => include_bytes!("../../assets/icons/warning.svg"),
        }
    }

    const fn aspect(self) -> f32 {
        match self {
            SvgIcon::Check => 18.0 / 13.0,
            SvgIcon::Coffee => 1.0,
            SvgIcon::Copy => 1.0,
            SvgIcon::Folder => 23.0 / 21.0,
            SvgIcon::Forge => 134.0 / 67.0,
            SvgIcon::Link => 1.0,
            SvgIcon::Mods => 1.0,
            SvgIcon::Paper => 1.0,
            SvgIcon::Pencil => 1.0,
            SvgIcon::Plugin => 15.0 / 16.0,
            SvgIcon::Plus => 1.0,
            SvgIcon::Purpur => 88.0 / 100.0,
            SvgIcon::Reverse => 20.0 / 24.0,
            SvgIcon::RightArrow => 1.0,
            SvgIcon::Server => 1.0,
            SvgIcon::Trash => 20.0 / 22.0,
            SvgIcon::Version => 1.0,
            SvgIcon::Warning => 1.0,
        }
    }

    fn key_name(self) -> &'static str {
        match self {
            SvgIcon::Check => "svg_icon_check",
            SvgIcon::Coffee => "svg_icon_coffee",
            SvgIcon::Copy => "svg_icon_copy",
            SvgIcon::Folder => "svg_icon_folder",
            SvgIcon::Forge => "svg_icon_forge",
            SvgIcon::Link => "svg_icon_link",
            SvgIcon::Mods => "svg_icon_mods",
            SvgIcon::Paper => "svg_icon_paper",
            SvgIcon::Pencil => "svg_icon_pencil",
            SvgIcon::Plugin => "svg_icon_plugin",
            SvgIcon::Plus => "svg_icon_plus",
            SvgIcon::Purpur => "svg_icon_purpur",
            SvgIcon::Reverse => "svg_icon_reverse",
            SvgIcon::RightArrow => "svg_icon_right_arrow",
            SvgIcon::Server => "svg_icon_server",
            SvgIcon::Trash => "svg_icon_trash",
            SvgIcon::Version => "svg_icon_version",
            SvgIcon::Warning => "svg_icon_warning",
        }
    }
}

#[derive(Clone, Default)]
struct SvgIconCache {
    ppp_bits: u32,
    textures: HashMap<(SvgIcon, u32, u32), TextureHandle>,
}

fn rasterize_svg(svg_bytes: &[u8], phys_w: u32, phys_h: u32) -> Option<ColorImage> {
    let opt = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers::default();
    let tree = resvg::usvg::Tree::from_data(svg_bytes, &opt, &resolvers).ok()?;
    let tree_size = tree.size();
    if tree_size.width() <= 0.0 || tree_size.height() <= 0.0 {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(phys_w, phys_h)?;
    let sx = phys_w as f32 / tree_size.width();
    let sy = phys_h as f32 / tree_size.height();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(sx, sy),
        &mut pixmap.as_mut(),
    );
    let pixels: Vec<Color32> = pixmap
        .data()
        .chunks_exact(4)
        .map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]))
        .collect();
    Some(ColorImage {
        size: [phys_w as usize, phys_h as usize],
        pixels,
    })
}

fn get_svg_icon_tex(
    ctx: &egui::Context,
    icon: SvgIcon,
    phys_w: u32,
    phys_h: u32,
    ppp: f32,
) -> Option<TextureHandle> {
    let ppp_bits = ppp.to_bits();
    let key = (icon, phys_w, phys_h);
    let cached = ctx.data(|d| {
        d.get_temp::<SvgIconCache>(egui::Id::new(SVG_ICON_CACHE_KEY))
            .filter(|c| c.ppp_bits == ppp_bits)
            .and_then(|c| c.textures.get(&key).cloned())
    });
    if cached.is_some() {
        return cached;
    }

    let color_img = rasterize_svg(icon.svg_bytes(), phys_w, phys_h)?;
    let tex = ctx.load_texture(
        format!("{}_{}x{}", icon.key_name(), phys_w, phys_h),
        color_img,
        TextureOptions::LINEAR,
    );

    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<SvgIconCache>(egui::Id::new(SVG_ICON_CACHE_KEY));
        if cache.ppp_bits != ppp_bits {
            cache.textures.clear();
            cache.ppp_bits = ppp_bits;
        }
        cache.textures.insert(key, tex.clone());
    });
    Some(tex)
}

pub fn draw_svg_icon(
    painter: &egui::Painter,
    icon: SvgIcon,
    center: Pos2,
    max_dim: f32,
    color: Color32,
) {
    let ctx = painter.ctx();
    let ppp = ctx.pixels_per_point().max(0.5);
    let aspect = icon.aspect();
    let raw_size = if aspect >= 1.0 {
        Vec2::new(max_dim, max_dim / aspect)
    } else {
        Vec2::new(max_dim * aspect, max_dim)
    };
    let phys_w = (raw_size.x * ppp).round().max(1.0) as u32;
    let phys_h = (raw_size.y * ppp).round().max(1.0) as u32;
    let Some(tex) = get_svg_icon_tex(ctx, icon, phys_w, phys_h, ppp) else {
        return;
    };
    let logical_size = Vec2::new(phys_w as f32 / ppp, phys_h as f32 / ppp);
    let min_x = ((center.x - logical_size.x * 0.5) * ppp).round() / ppp;
    let min_y = ((center.y - logical_size.y * 0.5) * ppp).round() / ppp;
    let rect = Rect::from_min_size(Pos2::new(min_x, min_y), logical_size);
    painter.image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        color,
    );
}

pub fn draw_server_core_icon(
    ui: &egui::Ui,
    center: Pos2,
    core: ServerCore,
    custom_tex: Option<&TextureHandle>,
    color: Color32,
) {
    if let Some(tex) = custom_tex {
        let ppp = ui.ctx().pixels_per_point().max(0.5);
        let phys = (16.0 * ppp).round().max(1.0);
        let logical = phys / ppp;
        let min_x = ((center.x - logical * 0.5) * ppp).round() / ppp;
        let min_y = ((center.y - logical * 0.5) * ppp).round() / ppp;
        let icon_rect = Rect::from_min_size(Pos2::new(min_x, min_y), Vec2::splat(logical));
        egui::Image::new((tex.id(), icon_rect.size()))
            .tint(color)
            .paint_at(ui, icon_rect);
        return;
    }
    let painter = ui.painter();
    match core {
        ServerCore::Paper => {
            draw_svg_icon(painter, SvgIcon::Paper, center, 15.5, color);
        }
        ServerCore::Purpur => {
            draw_svg_icon(painter, SvgIcon::Purpur, center, 16.0, color);
        }
        ServerCore::Forge => {
            draw_svg_icon(painter, SvgIcon::Forge, center, 18.0, color);
        }
        ServerCore::Spigot => {
            let stroke = Stroke::new(1.7_f32, color);
            painter.line_segment(
                [
                    Pos2::new(center.x - 6.0, center.y - 3.0),
                    Pos2::new(center.x + 2.5, center.y - 3.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 2.0, center.y - 6.0),
                    Pos2::new(center.x - 2.0, center.y - 3.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - 4.0, center.y - 6.0),
                    Pos2::new(center.x, center.y - 6.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + 2.5, center.y - 3.0),
                    Pos2::new(center.x + 2.5, center.y + 0.5),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(center.x + 2.5, center.y + 5.0), 2.3, color);
        }
        ServerCore::Fabric => {
            let stroke = Stroke::new(1.4_f32, color);
            let r = Rect::from_center_size(center, Vec2::new(11.0, 13.0));
            painter.rect_stroke(r, Rounding::same(2.5), stroke);
            for dy in [-2.5_f32, 0.5, 3.5] {
                painter.line_segment(
                    [
                        Pos2::new(center.x - 3.0, center.y + dy),
                        Pos2::new(center.x + 3.0, center.y + dy),
                    ],
                    Stroke::new(1.2_f32, color),
                );
            }
        }
        ServerCore::Vanilla => {
            draw_svg_icon(painter, SvgIcon::Plugin, center, 15.0, color);
        }
        ServerCore::Velocity | ServerCore::BungeeCord => {
            draw_link_icon(painter, center, color);
        }
        _ => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                "?",
                font_unbounded_bold(14.0),
                color,
            );
        }
    }
}

pub fn draw_folder_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Folder, center, 15.5, color);
}

pub fn draw_eye_icon(painter: &egui::Painter, center: Pos2, hidden: bool, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    let rx = 7.5_f32;
    let ry = 4.6_f32;
    const N: usize = 8;
    let mut upper = Vec::with_capacity(N + 1);
    let mut lower = Vec::with_capacity(N + 1);
    for i in 0..=N {
        let t = (i as f32 / N as f32) * std::f32::consts::PI;
        let x = center.x - rx * t.cos();
        let dy = ry * t.sin();
        upper.push(Pos2::new(x, center.y - dy));
        lower.push(Pos2::new(x, center.y + dy));
    }
    for seg in upper.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
    for seg in lower.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
    painter.circle_stroke(center, 2.2, Stroke::new(1.3_f32, color));

    if hidden {
        painter.line_segment(
            [
                Pos2::new(center.x - 6.5, center.y + 5.5),
                Pos2::new(center.x + 6.5, center.y - 5.5),
            ],
            Stroke::new(1.6_f32, color),
        );
    }
}

pub fn draw_copy_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Copy, center, 13.5, color);
}

pub fn draw_sidebar_badge_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let rect = Rect::from_center_size(center, Vec2::new(12.0, 10.5));
    let stroke = Stroke::new(1.15_f32, color);
    painter.rect_stroke(rect, Rounding::same(2.0), stroke);
    let div_x = rect.left() + 4.0;
    painter.line_segment(
        [Pos2::new(div_x, rect.top()), Pos2::new(div_x, rect.bottom())],
        stroke,
    );
}

pub fn draw_trash_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Trash, center, 15.5, color);
}

pub fn draw_pencil_icon(
    painter: &egui::Painter,
    center: Pos2,
    half_size: f32,
    color: Color32,
    _width: f32,
) {
    let dim = (half_size * 2.15).clamp(10.0, 16.0);
    draw_svg_icon(painter, SvgIcon::Pencil, center, dim, color);
}

pub fn draw_pencil_underline_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(
        painter,
        SvgIcon::Pencil,
        Pos2::new(center.x, center.y - 1.5),
        13.5,
        color,
    );
    let ppp = painter.ctx().pixels_per_point().max(0.5);
    let y = ((center.y + 7.0) * ppp).round() / ppp;
    painter.line_segment(
        [Pos2::new(center.x - 6.5, y), Pos2::new(center.x + 6.5, y)],
        Stroke::new(1.35_f32, color),
    );
}

pub fn draw_back_arrow_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::RightArrow, center, 12.5, color);
}

pub fn draw_plus_icon(
    painter: &egui::Painter,
    center: Pos2,
    arm: f32,
    _width: f32,
    color: Color32,
) {
    let dim = (arm * 2.0).clamp(10.0, 14.0);
    draw_svg_icon(painter, SvgIcon::Plus, center, dim, color);
}

pub fn draw_check_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Check, center, 14.5, color);
}

pub fn draw_check_icon_small(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Check, center, 9.5, color);
}

pub fn draw_chevron_right_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.8_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x - 2.5, center.y - 4.0),
            Pos2::new(center.x + 2.0, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x + 2.0, center.y),
            Pos2::new(center.x - 2.5, center.y + 4.0),
        ],
        stroke,
    );
}

pub fn draw_exclamation_circle_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Warning, center, 16.5, color);
}

pub fn draw_git_branch_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Version, center, 15.5, color);
}

pub fn draw_swap_arrows_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Reverse, center, 15.0, color);
}

pub fn draw_server_rack_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Server, center, 18.0, color);
}

pub fn draw_box_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Plugin, center, 14.0, color);
}

pub fn draw_mod_arrows_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Mods, center, 14.0, color);
}

pub fn draw_link_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Link, center, 14.0, color);
}

pub fn draw_coffee_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Coffee, center, 16.0, color);
}

pub fn draw_core_type_icons_right(
    painter: &egui::Painter,
    right_center: Pos2,
    is_vanilla: bool,
    is_modded: bool,
    is_proxy: bool,
    color: Color32,
) {
    let mut x = right_center.x;
    if is_proxy {
        draw_link_icon(painter, Pos2::new(x, right_center.y), color);
        x -= 16.0;
    }
    if is_modded {
        draw_mod_arrows_icon(painter, Pos2::new(x, right_center.y), color);
        x -= 16.0;
    }
    if is_vanilla {
        draw_box_icon(painter, Pos2::new(x, right_center.y), color);
    }
}

pub fn draw_download_tray_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - 5.5),
            Pos2::new(center.x, center.y + 2.2),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y + 2.2),
            Pos2::new(center.x - 3.2, center.y - 1.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y + 2.2),
            Pos2::new(center.x + 3.2, center.y - 1.0),
        ],
        stroke,
    );
    let tray = [
        Pos2::new(center.x - 5.5, center.y + 2.5),
        Pos2::new(center.x - 5.5, center.y + 5.5),
        Pos2::new(center.x + 5.5, center.y + 5.5),
        Pos2::new(center.x + 5.5, center.y + 2.5),
    ];
    for seg in tray.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
}

pub fn draw_external_arrow_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let tr = Pos2::new(center.x + 3.8, center.y - 3.8);
    let bl = Pos2::new(center.x - 3.8, center.y + 3.8);
    painter.line_segment([bl, tr], stroke);
    painter.line_segment([tr, Pos2::new(tr.x - 4.6, tr.y)], stroke);
    painter.line_segment([tr, Pos2::new(tr.x, tr.y + 4.6)], stroke);
}

pub fn draw_faded_vertical_line(painter: &egui::Painter, x: f32, y_top: f32, y_bottom: f32) {
    const SEGMENTS: usize = 40;
    let h = (y_bottom - y_top).max(1.0);
    let half_w = 1.0_f32;

    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve((SEGMENTS + 1) * 2);
    mesh.indices.reserve(SEGMENTS * 6);

    for i in 0..=SEGMENTS {
        let t = i as f32 / SEGMENTS as f32;
        let y = y_top + h * t;
        let intensity = (t * std::f32::consts::PI).sin().max(0.0).powf(1.35);
        let alpha = (232.0 * intensity).round().clamp(0.0, 255.0) as u8;
        let color = Color32::from_rgba_unmultiplied(235, 235, 235, alpha);

        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x - half_w, y),
            uv: egui::epaint::WHITE_UV,
            color,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(x + half_w, y),
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }

    for i in 0..SEGMENTS {
        let base = (i * 2) as u32;
        mesh.indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
            base + 1,
            base + 3,
            base + 2,
        ]);
    }

    painter.add(egui::Shape::mesh(mesh));
}

pub fn draw_dashed_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let r = radius.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let step = dash + gap;

    let mut x = rect.left() + r;
    while x < rect.right() - r {
        let x2 = (x + dash).min(rect.right() - r);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x2, rect.top())], stroke);
        x += step;
    }
    let mut x = rect.left() + r;
    while x < rect.right() - r {
        let x2 = (x + dash).min(rect.right() - r);
        painter.line_segment(
            [Pos2::new(x, rect.bottom()), Pos2::new(x2, rect.bottom())],
            stroke,
        );
        x += step;
    }
    let mut y = rect.top() + r;
    while y < rect.bottom() - r {
        let y2 = (y + dash).min(rect.bottom() - r);
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.left(), y2)], stroke);
        y += step;
    }
    let mut y = rect.top() + r;
    while y < rect.bottom() - r {
        let y2 = (y + dash).min(rect.bottom() - r);
        painter.line_segment(
            [Pos2::new(rect.right(), y), Pos2::new(rect.right(), y2)],
            stroke,
        );
        y += step;
    }

    let corners = [
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            std::f32::consts::FRAC_PI_2 * 3.0,
        ),
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            std::f32::consts::FRAC_PI_2 * 3.0,
            std::f32::consts::TAU,
        ),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r, rect.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
    ];
    let segments = 6;
    for (c, a0, a1) in corners {
        for s in 0..segments {
            let t0 = a0 + (a1 - a0) * (s as f32 / segments as f32);
            let t1 = a0 + (a1 - a0) * ((s + 1) as f32 / segments as f32);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * t0.cos(), c.y + r * t0.sin()),
                    Pos2::new(c.x + r * t1.cos(), c.y + r * t1.sin()),
                ],
                stroke,
            );
        }
    }
}
