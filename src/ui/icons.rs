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
    Copy,
    Folder,
    Forge,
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
    fn png_bytes(self) -> &'static [u8] {
        match self {
            SvgIcon::Check => include_bytes!("../../assets/icons/check.png"),
            SvgIcon::Copy => include_bytes!("../../assets/icons/copy.png"),
            SvgIcon::Folder => include_bytes!("../../assets/icons/folder.png"),
            SvgIcon::Forge => include_bytes!("../../assets/icons/forge.png"),
            SvgIcon::Mods => include_bytes!("../../assets/icons/mods.png"),
            SvgIcon::Paper => include_bytes!("../../assets/icons/paper.png"),
            SvgIcon::Pencil => include_bytes!("../../assets/icons/pencil.png"),
            SvgIcon::Plugin => include_bytes!("../../assets/icons/plugin.png"),
            SvgIcon::Plus => include_bytes!("../../assets/icons/plus.png"),
            SvgIcon::Purpur => include_bytes!("../../assets/icons/purpur.png"),
            SvgIcon::Reverse => include_bytes!("../../assets/icons/reverse.png"),
            SvgIcon::RightArrow => include_bytes!("../../assets/icons/right_arrow.png"),
            SvgIcon::Server => include_bytes!("../../assets/icons/server.png"),
            SvgIcon::Trash => include_bytes!("../../assets/icons/trash.png"),
            SvgIcon::Version => include_bytes!("../../assets/icons/version.png"),
            SvgIcon::Warning => include_bytes!("../../assets/icons/warning.png"),
        }
    }

    fn key_name(self) -> &'static str {
        match self {
            SvgIcon::Check => "svg_icon_check",
            SvgIcon::Copy => "svg_icon_copy",
            SvgIcon::Folder => "svg_icon_folder",
            SvgIcon::Forge => "svg_icon_forge",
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
    textures: HashMap<SvgIcon, (TextureHandle, f32)>,
}

fn get_svg_icon_tex(ctx: &egui::Context, icon: SvgIcon) -> Option<(TextureHandle, f32)> {
    let cached = ctx.data(|d| {
        d.get_temp::<SvgIconCache>(egui::Id::new(SVG_ICON_CACHE_KEY))
            .and_then(|c| c.textures.get(&icon).cloned())
    });
    if cached.is_some() {
        return cached;
    }

    let img = image::load_from_memory(icon.png_bytes()).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let aspect = w as f32 / h as f32;
    let color_img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
    let tex = ctx.load_texture(icon.key_name(), color_img, TextureOptions::LINEAR);
    let entry = (tex, aspect);

    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<SvgIconCache>(egui::Id::new(SVG_ICON_CACHE_KEY));
        cache.textures.insert(icon, entry.clone());
    });
    Some(entry)
}

pub fn draw_svg_icon(
    painter: &egui::Painter,
    icon: SvgIcon,
    center: Pos2,
    max_dim: f32,
    color: Color32,
) {
    let Some((tex, aspect)) = get_svg_icon_tex(painter.ctx(), icon) else {
        return;
    };
    let size = if aspect >= 1.0 {
        Vec2::new(max_dim, max_dim / aspect)
    } else {
        Vec2::new(max_dim * aspect, max_dim)
    };
    let rect = Rect::from_center_size(center, size);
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
        let icon_rect = Rect::from_center_size(center, Vec2::splat(16.0));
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
        ServerCore::Velocity => {
            let stroke = Stroke::new(2.0_f32, color);
            painter.line_segment(
                [
                    Pos2::new(center.x - 6.0, center.y - 5.0),
                    Pos2::new(center.x, center.y + 5.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y + 5.5),
                    Pos2::new(center.x + 6.0, center.y - 5.0),
                ],
                stroke,
            );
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
    painter.line_segment(
        [
            Pos2::new(center.x - 6.5, center.y + 7.0),
            Pos2::new(center.x + 6.5, center.y + 7.0),
        ],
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
    draw_svg_icon(painter, SvgIcon::Check, center, 8.5, color);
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
    draw_svg_icon(painter, SvgIcon::Server, center, 17.0, color);
}

pub fn draw_box_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Plugin, center, 13.0, color);
}

pub fn draw_mod_arrows_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_svg_icon(painter, SvgIcon::Mods, center, 13.0, color);
}

pub fn draw_core_type_icons_right(
    painter: &egui::Painter,
    right_center: Pos2,
    is_vanilla: bool,
    is_modded: bool,
    color: Color32,
) {
    if is_vanilla && is_modded {
        draw_mod_arrows_icon(painter, right_center, color);
        draw_box_icon(
            painter,
            Pos2::new(right_center.x - 16.0, right_center.y),
            color,
        );
    } else if is_vanilla {
        draw_box_icon(painter, right_center, color);
    } else if is_modded {
        draw_mod_arrows_icon(painter, right_center, color);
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
