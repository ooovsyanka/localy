use super::theme::{font_unbounded_bold, PANEL_BG};
use crate::config::ServerCore;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Rounding, Stroke, TextureHandle, Vec2};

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
            let nose = Pos2::new(center.x + 8.0, center.y - 6.5);
            let left_tip = Pos2::new(center.x - 8.0, center.y - 1.0);
            let inner_notch = Pos2::new(center.x - 1.8, center.y + 1.5);
            let bottom_tip = Pos2::new(center.x + 4.2, center.y + 6.8);
            let lower_inner = Pos2::new(center.x + 0.2, center.y + 2.8);
            let tail_tip = Pos2::new(center.x - 1.4, center.y + 5.6);

            painter.add(egui::Shape::convex_polygon(
                vec![left_tip, nose, inner_notch],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![nose, bottom_tip, lower_inner],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(center.x - 1.2, center.y + 2.4),
                    Pos2::new(center.x + 1.2, center.y + 4.2),
                    tail_tip,
                ],
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 180),
                Stroke::NONE,
            ));
            painter.line_segment(
                [
                    Pos2::new(center.x + 4.8, center.y - 3.8),
                    Pos2::new(center.x - 1.5, center.y + 1.9),
                ],
                Stroke::new(1.5_f32, PANEL_BG),
            );
        }
        ServerCore::Purpur => {
            let sz = 5.0_f32;
            let off = 3.5_f32;
            for (dx, dy) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(center.x + dx, center.y + dy),
                        Vec2::splat(sz),
                    ),
                    Rounding::same(1.2),
                    color,
                );
            }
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
        ServerCore::Forge => {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, center.y - 3.2), Vec2::new(14.0, 3.8)),
                Rounding::same(1.2),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, center.y + 0.8), Vec2::new(5.5, 4.5)),
                Rounding::ZERO,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(center.x, center.y + 4.8), Vec2::new(11.0, 2.8)),
                Rounding::same(1.0),
                color,
            );
        }
        ServerCore::Vanilla => {
            let stroke = Stroke::new(1.3_f32, color);
            let top = Pos2::new(center.x, center.y - 6.8);
            let tr = Pos2::new(center.x + 6.2, center.y - 3.3);
            let br = Pos2::new(center.x + 6.2, center.y + 3.5);
            let bot = Pos2::new(center.x, center.y + 6.8);
            let bl = Pos2::new(center.x - 6.2, center.y + 3.5);
            let tl = Pos2::new(center.x - 6.2, center.y - 3.3);
            for seg in [top, tr, br, bot, bl, tl, top].windows(2) {
                painter.line_segment([seg[0], seg[1]], stroke);
            }
            painter.line_segment([tl, center], stroke);
            painter.line_segment([tr, center], stroke);
            painter.line_segment([center, bot], stroke);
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
    let stroke = Stroke::new(1.3_f32, color);
    let l = center.x - 6.5;
    let r = center.x + 6.5;
    let t = center.y - 4.8;
    let b = center.y + 5.0;
    let tab_x = l + 4.8;
    let tab_y = t + 2.0;

    let pts = [
        Pos2::new(l, t),
        Pos2::new(tab_x, t),
        Pos2::new(tab_x + 1.6, tab_y),
        Pos2::new(r, tab_y),
        Pos2::new(r, b),
        Pos2::new(l, b),
        Pos2::new(l, t),
    ];
    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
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

pub fn draw_palette_icon(painter: &egui::Painter, center: Pos2, crossed: bool, color: Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let r = 6.5_f32;
    const STEPS: usize = 16;
    let mut pts = Vec::with_capacity(STEPS + 4);

    let a_start = 0.22_f32;
    let a_end = std::f32::consts::TAU - 0.52_f32;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let a = a_start + (a_end - a_start) * t;
        pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
    }
    pts.push(Pos2::new(center.x + 2.4, center.y + 1.2));
    pts.push(Pos2::new(center.x + 1.8, center.y + 3.6));
    pts.push(pts[0]);

    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }

    for (dx, dy) in [(-2.8_f32, -1.6_f32), (-0.4, -3.4), (2.4, -2.0), (-2.2, 1.8)] {
        painter.circle_filled(Pos2::new(center.x + dx, center.y + dy), 1.05, color);
    }

    if crossed {
        painter.line_segment(
            [
                Pos2::new(center.x - 6.8, center.y + 6.0),
                Pos2::new(center.x + 6.8, center.y - 6.0),
            ],
            Stroke::new(1.6_f32, color),
        );
    }
}

pub fn draw_copy_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.25_f32, color);
    let front = Rect::from_center_size(
        Pos2::new(center.x + 1.5, center.y + 1.5),
        Vec2::new(8.0, 9.0),
    );
    painter.rect_stroke(front, Rounding::same(1.5), stroke);

    let bx0 = front.left() - 3.0;
    let by0 = front.top() - 3.0;
    let bx1 = front.right() - 3.0;
    let by1 = front.bottom() - 3.0;
    painter.line_segment([Pos2::new(bx0, by0), Pos2::new(bx1, by0)], stroke);
    painter.line_segment([Pos2::new(bx0, by0), Pos2::new(bx0, by1)], stroke);
    painter.line_segment([Pos2::new(bx1, by0), Pos2::new(bx1, front.top())], stroke);
    painter.line_segment([Pos2::new(bx0, by1), Pos2::new(front.left(), by1)], stroke);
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
    let stroke = Stroke::new(1.25_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x - 5.5, center.y - 4.5),
            Pos2::new(center.x + 5.5, center.y - 4.5),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 2.0, center.y - 6.5),
            Pos2::new(center.x + 2.0, center.y - 6.5),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 2.0, center.y - 6.5),
            Pos2::new(center.x - 2.0, center.y - 4.5),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x + 2.0, center.y - 6.5),
            Pos2::new(center.x + 2.0, center.y - 4.5),
        ],
        stroke,
    );
    let body = [
        Pos2::new(center.x - 4.2, center.y - 4.5),
        Pos2::new(center.x - 3.6, center.y + 5.8),
        Pos2::new(center.x + 3.6, center.y + 5.8),
        Pos2::new(center.x + 4.2, center.y - 4.5),
    ];
    for seg in body.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
    for dx in [-1.4_f32, 1.4_f32] {
        painter.line_segment(
            [
                Pos2::new(center.x + dx, center.y - 2.0),
                Pos2::new(center.x + dx, center.y + 3.6),
            ],
            Stroke::new(1.0_f32, color),
        );
    }
}

pub fn draw_pencil_icon(
    painter: &egui::Painter,
    center: Pos2,
    half_size: f32,
    color: Color32,
    width: f32,
) {
    let stroke = Stroke::new(width, color);
    let tip = Pos2::new(center.x - half_size, center.y + half_size);
    let top_right = Pos2::new(center.x + half_size, center.y - half_size);
    let d = half_size * 0.42;

    let p1 = Pos2::new(top_right.x - d, top_right.y - d * 0.25);
    let p2 = Pos2::new(top_right.x + d * 0.25, top_right.y + d);
    let p3 = Pos2::new(tip.x + d * 0.9, tip.y + d * 0.1);
    let p4 = Pos2::new(tip.x - d * 0.1, tip.y - d * 0.9);

    for seg in [p1, p2, p3, tip, p4, p1].windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
}

pub fn draw_pencil_underline_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    draw_pencil_icon(
        painter,
        Pos2::new(center.x, center.y - 1.5),
        6.0,
        color,
        1.5,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 6.5, center.y + 7.0),
            Pos2::new(center.x + 6.5, center.y + 7.0),
        ],
        Stroke::new(1.5_f32, color),
    );
}

pub fn draw_back_arrow_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(2.0_f32, color);
    let left = Pos2::new(center.x - 6.0, center.y);
    let right = Pos2::new(center.x + 6.0, center.y);
    painter.line_segment([left, right], stroke);
    painter.line_segment([left, Pos2::new(left.x + 4.5, center.y - 4.5)], stroke);
    painter.line_segment([left, Pos2::new(left.x + 4.5, center.y + 4.5)], stroke);
}

pub fn draw_plus_icon(
    painter: &egui::Painter,
    center: Pos2,
    arm: f32,
    width: f32,
    color: Color32,
) {
    let stroke = Stroke::new(width, color);
    painter.line_segment(
        [
            Pos2::new(center.x - arm, center.y),
            Pos2::new(center.x + arm, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - arm),
            Pos2::new(center.x, center.y + arm),
        ],
        stroke,
    );
}

pub fn draw_check_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(2.0_f32, color);
    let p1 = Pos2::new(center.x - 5.5, center.y + 0.5);
    let p2 = Pos2::new(center.x - 1.5, center.y + 4.5);
    let p3 = Pos2::new(center.x + 6.0, center.y - 4.0);
    painter.line_segment([p1, p2], stroke);
    painter.line_segment([p2, p3], stroke);
}

pub fn draw_check_icon_small(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [
            Pos2::new(center.x - 3.2, center.y + 0.2),
            Pos2::new(center.x - 0.8, center.y + 2.6),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x - 0.8, center.y + 2.6),
            Pos2::new(center.x + 3.5, center.y - 2.4),
        ],
        stroke,
    );
}

pub fn draw_terminal_prompt_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let gx = center.x - 3.5;
    let gy = center.y;
    painter.line_segment([Pos2::new(gx - 2.0, gy - 3.0), Pos2::new(gx + 1.5, gy)], stroke);
    painter.line_segment([Pos2::new(gx + 1.5, gy), Pos2::new(gx - 2.0, gy + 3.0)], stroke);
    painter.line_segment(
        [Pos2::new(gx + 3.0, gy + 3.0), Pos2::new(gx + 7.0, gy + 3.0)],
        stroke,
    );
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
    let stroke = Stroke::new(1.4_f32, color);
    painter.circle_stroke(center, 7.5, stroke);
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - 3.8),
            Pos2::new(center.x, center.y + 1.0),
        ],
        Stroke::new(1.5_f32, color),
    );
    painter.circle_filled(Pos2::new(center.x, center.y + 3.6), 1.0, color);
}

pub fn draw_git_branch_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.35_f32, color);
    let r = 1.9_f32;
    let top_l = Pos2::new(center.x - 3.6, center.y - 4.8);
    let bot_l = Pos2::new(center.x - 3.6, center.y + 4.8);
    let top_r = Pos2::new(center.x + 3.6, center.y - 2.6);

    painter.circle_stroke(top_l, r, stroke);
    painter.circle_stroke(bot_l, r, stroke);
    painter.circle_stroke(top_r, r, stroke);

    painter.line_segment(
        [
            Pos2::new(top_l.x, top_l.y + r),
            Pos2::new(bot_l.x, bot_l.y - r),
        ],
        stroke,
    );

    let pts = [
        Pos2::new(top_r.x, top_r.y + r),
        Pos2::new(top_r.x, center.y + 1.4),
        Pos2::new(center.x + 1.2, center.y + 3.2),
        Pos2::new(bot_l.x + r * 0.7, bot_l.y - r * 0.7),
    ];
    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
}

pub fn draw_swap_arrows_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    let l = center.x - 6.5;
    let r = center.x + 6.5;
    let top_y = center.y - 3.5;
    let bot_y = center.y + 3.5;

    painter.line_segment([Pos2::new(l, top_y), Pos2::new(r, top_y)], stroke);
    painter.line_segment([Pos2::new(l, top_y), Pos2::new(l, top_y + 2.5)], stroke);
    painter.line_segment([Pos2::new(r, top_y), Pos2::new(r - 3.2, top_y - 3.0)], stroke);
    painter.line_segment([Pos2::new(r, top_y), Pos2::new(r - 3.2, top_y + 3.0)], stroke);

    painter.line_segment([Pos2::new(l, bot_y), Pos2::new(r, bot_y)], stroke);
    painter.line_segment([Pos2::new(r, bot_y), Pos2::new(r, bot_y - 2.5)], stroke);
    painter.line_segment([Pos2::new(l, bot_y), Pos2::new(l + 3.2, bot_y - 3.0)], stroke);
    painter.line_segment([Pos2::new(l, bot_y), Pos2::new(l + 3.2, bot_y + 3.0)], stroke);
}

pub fn draw_server_rack_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.3_f32, color);
    let top = Rect::from_center_size(Pos2::new(center.x, center.y - 4.0), Vec2::new(15.0, 6.0));
    let bot = Rect::from_center_size(Pos2::new(center.x, center.y + 4.0), Vec2::new(15.0, 6.0));
    painter.rect_stroke(top, Rounding::same(2.0), stroke);
    painter.rect_stroke(bot, Rounding::same(2.0), stroke);
    painter.circle_filled(Pos2::new(top.left() + 3.5, top.center().y), 1.0, color);
    painter.circle_filled(Pos2::new(bot.left() + 3.5, bot.center().y), 1.0, color);
}

pub fn draw_box_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.15_f32, color);
    let r = 5.2_f32;
    let dx = r * 0.866;
    let dy = r * 0.5;
    let top = Pos2::new(center.x, center.y - r);
    let tr = Pos2::new(center.x + dx, center.y - dy);
    let br = Pos2::new(center.x + dx, center.y + dy);
    let bot = Pos2::new(center.x, center.y + r);
    let bl = Pos2::new(center.x - dx, center.y + dy);
    let tl = Pos2::new(center.x - dx, center.y - dy);

    for seg in [top, tr, br, bot, bl, tl, top].windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
    painter.line_segment([tl, center], stroke);
    painter.line_segment([tr, center], stroke);
    painter.line_segment([center, bot], stroke);
}

pub fn draw_mod_arrows_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.15_f32, color);
    let arm = 5.2_f32;
    let head = 2.0_f32;

    painter.line_segment(
        [
            Pos2::new(center.x - arm, center.y),
            Pos2::new(center.x + arm, center.y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - arm),
            Pos2::new(center.x, center.y + arm),
        ],
        stroke,
    );

    let arrows = [
        (
            Pos2::new(center.x, center.y - arm),
            Pos2::new(center.x - head, center.y - arm + head),
            Pos2::new(center.x + head, center.y - arm + head),
        ),
        (
            Pos2::new(center.x, center.y + arm),
            Pos2::new(center.x - head, center.y + arm - head),
            Pos2::new(center.x + head, center.y + arm - head),
        ),
        (
            Pos2::new(center.x - arm, center.y),
            Pos2::new(center.x - arm + head, center.y - head),
            Pos2::new(center.x - arm + head, center.y + head),
        ),
        (
            Pos2::new(center.x + arm, center.y),
            Pos2::new(center.x + arm - head, center.y - head),
            Pos2::new(center.x + arm - head, center.y + head),
        ),
    ];
    for (tip, a, b) in arrows {
        painter.line_segment([tip, a], stroke);
        painter.line_segment([tip, b], stroke);
    }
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
    let tr = Pos2::new(center.x + 3.5, center.y - 3.5);
    let bl = Pos2::new(center.x - 3.5, center.y + 3.5);
    painter.line_segment([bl, tr], stroke);
    painter.line_segment([tr, Pos2::new(tr.x - 4.2, tr.y)], stroke);
    painter.line_segment([tr, Pos2::new(tr.x, tr.y + 4.2)], stroke);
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
