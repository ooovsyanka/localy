use super::icons::{
    draw_back_arrow_icon, draw_check_icon, draw_dashed_rounded_rect, draw_plus_icon,
};
use super::ripple::handle_ripple;
use super::theme::{
    cover_crop_uv, ease_out_cubic, font_inter, font_montserrat, font_unbounded_bold, lerp_f32,
    load_texture_from_path, ACCENT_DANGER, BTN_BG, BTN_BG_ACTIVE, BTN_BG_HOVER, TEXT_MUTED,
    TEXT_PRIMARY,
};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Layout, Pos2, Rect, Rounding, Sense, Stroke,
    TextEdit, TextureHandle, Vec2,
};

pub const PROGRESS_FINISH_CLOSE_DURATION: f32 = 0.72;

#[derive(Debug, Clone, Copy)]
pub struct ProgressFinishFrame {
    pub done_white_alpha: f32,
    pub check_alpha: f32,
    pub window_alpha: f32,
    pub finished: bool,
}

pub fn eval_progress_close_anim(ctx: &egui::Context, done_start: f64) -> ProgressFinishFrame {
    let now = ctx.input(|i| i.time);
    let elapsed = ((now - done_start) as f32).max(0.0);
    if elapsed >= PROGRESS_FINISH_CLOSE_DURATION {
        return ProgressFinishFrame {
            done_white_alpha: 0.0,
            check_alpha: 0.0,
            window_alpha: 0.0,
            finished: true,
        };
    }
    ctx.request_repaint();

    let done_white_alpha = if elapsed < 0.16 {
        1.0 - ease_out_cubic(elapsed / 0.16)
    } else {
        0.0
    };
    let check_alpha = if elapsed < 0.06 {
        0.0
    } else if elapsed < 0.22 {
        ease_out_cubic((elapsed - 0.06) / 0.16)
    } else {
        1.0
    };
    let window_alpha = if elapsed < 0.50 {
        1.0
    } else {
        1.0 - ease_out_cubic(((elapsed - 0.50) / (PROGRESS_FINISH_CLOSE_DURATION - 0.50)).clamp(0.0, 1.0))
    };

    ProgressFinishFrame {
        done_white_alpha,
        check_alpha,
        window_alpha,
        finished: false,
    }
}

pub fn paint_progress_finish_pill(
    painter: &egui::Painter,
    rect: Rect,
    rounding: f32,
    anim: ProgressFinishFrame,
) {
    painter.rect_filled(rect, Rounding::same(rounding), Color32::from_rgb(21, 21, 21));
    if anim.done_white_alpha > 0.01 {
        painter.rect_filled(
            rect,
            Rounding::same(rounding),
            Color32::from_rgba_unmultiplied(240, 240, 240, (255.0 * anim.done_white_alpha) as u8),
        );
    }
    if anim.check_alpha > 0.01 {
        draw_check_icon(
            painter,
            rect.center(),
            Color32::from_rgba_unmultiplied(242, 242, 242, (255.0 * anim.check_alpha) as u8),
        );
    }
}

pub fn args_contain_ram(args: &str) -> bool {
    for tok in args.split_whitespace() {
        let lower = tok.to_lowercase();
        if lower.starts_with("-xms")
            || lower.starts_with("-xmx")
            || lower.starts_with("-xx:maxram")
            || lower.starts_with("-xx:initialram")
            || lower.starts_with("-xx:minram")
            || lower.starts_with("-xx:maxheapsize")
            || lower.starts_with("-xx:initialheapsize")
        {
            return true;
        }
    }
    false
}

pub enum BannerAction {
    None,
    Deleted,
    Picked {
        path: String,
        texture: TextureHandle,
        aspect: f32,
    },
}

pub fn draw_back_pill(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
    id: egui::Id,
    enabled: bool,
) -> bool {
    let resp = ui.interact(
        rect,
        id,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let fill = if !enabled {
        Color32::from_rgb(48, 48, 48)
    } else if resp.is_pointer_button_down_on() {
        Color32::from_rgb(200, 200, 200)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(228, 228, 228)
    };
    ui.painter().rect_filled(rect, Rounding::same(14.0), fill);
    if enabled {
        handle_ripple(
            ui.painter(),
            ctx,
            id.with("ripple"),
            rect,
            14.0,
            &resp,
            true,
        );
    }
    draw_back_arrow_icon(
        ui.painter(),
        rect.center(),
        if enabled {
            Color32::from_rgb(12, 12, 12)
        } else {
            Color32::from_rgb(100, 100, 100)
        },
    );
    if enabled && resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}

pub fn draw_light_pill_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: Rect,
    id: egui::Id,
    label: &str,
) -> bool {
    let resp = ui.interact(rect, id, Sense::click());
    let fill = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(192, 192, 192)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(220, 220, 220)
    };
    ui.painter().rect_filled(rect, Rounding::same(6.0), fill);
    handle_ripple(
        ui.painter(),
        ctx,
        id.with("ripple"),
        rect,
        6.0,
        &resp,
        true,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_montserrat(11.5),
        Color32::from_rgb(12, 12, 12),
    );
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}

pub fn draw_action_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    label: &str,
    size: Vec2,
    enabled: bool,
    danger_hint: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );

    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();

    let bg = if pressed {
        BTN_BG_ACTIVE
    } else if hovered {
        if danger_hint {
            Color32::from_rgb(38, 16, 16)
        } else {
            BTN_BG_HOVER
        }
    } else {
        BTN_BG
    };

    let text_color = if !enabled {
        TEXT_MUTED
    } else if danger_hint && hovered {
        ACCENT_DANGER
    } else {
        TEXT_PRIMARY
    };

    ui.painter().rect_filled(rect, Rounding::same(12.0), bg);
    if enabled {
        handle_ripple(
            ui.painter(),
            ctx,
            ui.id().with(("action_btn_ripple", label)),
            rect,
            12.0,
            &resp,
            false,
        );
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font_unbounded_bold(15.5),
        text_color,
    );

    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }

    enabled && resp.clicked()
}

pub fn draw_floating_input(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    input_id: egui::Id,
    anim_id: egui::Id,
    label: &str,
    value: &mut String,
    width: f32,
) {
    let has_focus = ctx.memory(|m| m.has_focus(input_id));
    let floated = has_focus || !value.is_empty();
    let raw_t = ctx.animate_bool_with_time(anim_id, floated, 0.20);
    let t = ease_out_cubic(raw_t);

    let (float_rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    let (box_rect, box_resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::hover());
    if box_resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::Text);
    }

    ui.painter()
        .rect_filled(box_rect, Rounding::same(7.0), Color32::from_rgb(17, 17, 17));

    let text_rect = Rect::from_min_max(
        Pos2::new(box_rect.left() + 12.0, box_rect.top()),
        Pos2::new(box_rect.right() - 10.0, box_rect.bottom()),
    );
    if !has_focus
        && ctx.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .map(|p| box_rect.contains(p) && !text_rect.contains(p))
                    .unwrap_or(false)
        })
    {
        ctx.memory_mut(|m| m.request_focus(input_id));
    }

    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child_ui.add_sized(
        text_rect.size(),
        TextEdit::singleline(value)
            .id(input_id)
            .frame(false)
            .vertical_align(Align::Center)
            .font(font_inter(12.0))
            .text_color(TEXT_PRIMARY),
    );

    let label_x = lerp_f32(box_rect.left() + 12.0, float_rect.left() + 4.0, t);
    let label_y = lerp_f32(box_rect.center().y, float_rect.bottom() - 8.0, t);
    let label_sz = lerp_f32(11.5, 10.5, t);
    let shade = lerp_f32(84.0, 126.0, t) as u8;
    ui.painter().text(
        Pos2::new(label_x, label_y),
        Align2::LEFT_CENTER,
        label,
        font_inter(label_sz),
        Color32::from_rgb(shade, shade, shade),
    );
}

pub fn draw_banner_picker(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    size: Vec2,
    texture: Option<&TextureHandle>,
    aspect: f32,
    enabled: bool,
) -> BannerAction {
    let (img_rect, img_resp) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );

    if let Some(tex) = texture {
        let uv = cover_crop_uv(img_rect.size(), aspect);
        egui::Image::new((tex.id(), img_rect.size()))
            .uv(uv)
            .rounding(Rounding::same(8.0))
            .paint_at(ui, img_rect);
        if enabled && img_resp.hovered() {
            ui.painter().rect_filled(
                img_rect,
                Rounding::same(8.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, 50),
            );
        }
    } else {
        let fill = if enabled && img_resp.hovered() {
            Color32::from_rgb(13, 13, 13)
        } else {
            Color32::from_rgb(8, 8, 8)
        };
        ui.painter()
            .rect_filled(img_rect, Rounding::same(8.0), fill);
        draw_dashed_rounded_rect(
            ui.painter(),
            img_rect,
            8.0,
            Stroke::new(
                1.0_f32,
                if enabled && img_resp.hovered() {
                    Color32::from_rgb(95, 95, 95)
                } else {
                    Color32::from_rgb(66, 66, 66)
                },
            ),
            4.0,
            3.0,
        );
        draw_plus_icon(
            ui.painter(),
            img_rect.center(),
            6.0,
            1.6,
            if enabled && img_resp.hovered() {
                Color32::WHITE
            } else {
                Color32::from_rgb(215, 215, 215)
            },
        );
    }

    if enabled && img_resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }

    if !enabled {
        return BannerAction::None;
    }

    let has_banner = texture.is_some();
    if has_banner && img_resp.clicked() {
        return BannerAction::Deleted;
    }
    if (!has_banner && img_resp.clicked()) || (has_banner && img_resp.secondary_clicked()) {
        if let Some(img_path) = rfd::FileDialog::new()
            .set_title("Выберите баннер для сервера")
            .add_filter("Изображения", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_file()
        {
            if let Some((tex, img_aspect)) = load_texture_from_path(ctx, &img_path) {
                return BannerAction::Picked {
                    path: img_path.to_string_lossy().to_string(),
                    texture: tex,
                    aspect: img_aspect,
                };
            }
        }
    }

    BannerAction::None
}

pub fn paint_ram_block_frame(painter: &egui::Painter, rect: Rect, selected: bool, hovered: bool) {
    let bg = if selected {
        if hovered {
            Color32::from_rgb(38, 38, 38)
        } else {
            Color32::from_rgb(31, 31, 31)
        }
    } else if hovered {
        Color32::from_rgb(20, 20, 20)
    } else {
        Color32::from_rgb(14, 14, 14)
    };
    painter.rect_filled(rect, Rounding::same(9.0), bg);
}

pub fn paint_ram_pair(ui: &egui::Ui, rect: Rect, min_text: &str, max_text: &str) -> (Rect, Rect) {
    let min_font = font_montserrat(12.5);
    let max_font = font_montserrat(16.5);
    let min_color = Color32::from_rgb(122, 122, 122);
    let max_color = TEXT_PRIMARY;

    let min_galley = ui.fonts(|f| f.layout_no_wrap(min_text.to_string(), min_font, min_color));
    let max_galley = ui.fonts(|f| f.layout_no_wrap(max_text.to_string(), max_font, max_color));

    let pair_gap = 5.0_f32;
    let total_w = min_galley.size().x + pair_gap + max_galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    let cy = rect.center().y;

    let min_pos = Pos2::new(start_x, cy - min_galley.size().y * 0.5 + 1.5);
    let max_pos = Pos2::new(
        start_x + min_galley.size().x + pair_gap,
        cy - max_galley.size().y * 0.5,
    );

    let min_visual = Rect::from_min_size(min_pos, min_galley.size());
    let max_visual = Rect::from_min_size(max_pos, max_galley.size());

    ui.painter().galley(min_pos, min_galley, min_color);
    ui.painter().galley(max_pos, max_galley, max_color);

    let mid_x = (min_visual.right() + max_visual.left()) * 0.5;
    let min_hit = Rect::from_min_max(
        Pos2::new(
            (min_visual.left() - 8.0).max(rect.left() + 4.0),
            rect.top() + 8.0,
        ),
        Pos2::new(mid_x, rect.bottom() - 8.0),
    );
    let max_hit = Rect::from_min_max(
        Pos2::new(mid_x, rect.top() + 8.0),
        Pos2::new(
            (max_visual.right() + 8.0).min(rect.right() - 4.0),
            rect.bottom() - 8.0,
        ),
    );

    (min_hit, max_hit)
}

pub fn draw_custom_scrollbar(
    painter: &egui::Painter,
    track_rect: Rect,
    resp: &egui::Response,
    ctx: &egui::Context,
    scroll_y: &mut f32,
    content_h: f32,
    viewport_h: f32,
) {
    let bar_w = 3.5_f32;
    let bar_x = track_rect.right() - bar_w;
    let full_bar = Rect::from_min_max(
        Pos2::new(bar_x, track_rect.top()),
        Pos2::new(track_rect.right(), track_rect.bottom()),
    );

    painter.rect_filled(full_bar, Rounding::same(2.0), Color32::from_rgb(18, 18, 18));

    let max_scroll = (content_h - viewport_h).max(0.0);
    if max_scroll <= 1.0 {
        return;
    }

    let track_h = full_bar.height().max(1.0);
    let thumb_h = ((viewport_h / content_h.max(1.0)) * track_h).clamp(28.0, track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let ratio = (*scroll_y / max_scroll).clamp(0.0, 1.0);
    let thumb_y = full_bar.top() + travel * ratio;
    let thumb_rect = Rect::from_min_size(Pos2::new(bar_x, thumb_y), Vec2::new(bar_w, thumb_h));

    let thumb_color = if resp.hovered() || resp.dragged() {
        Color32::WHITE
    } else {
        Color32::from_rgb(230, 230, 230)
    };
    painter.rect_filled(thumb_rect, Rounding::same(2.0), thumb_color);

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if travel > 0.5 {
                let new_ratio = ((pos.y - full_bar.top() - thumb_h * 0.5) / travel).clamp(0.0, 1.0);
                *scroll_y = new_ratio * max_scroll;
                ctx.request_repaint();
            }
        }
    }
}

pub fn truncate_text(ui: &egui::Ui, text: &str, font: &FontId, max_width: f32) -> String {
    let galley = ui.fonts(|f| f.layout_no_wrap(text.to_string(), font.clone(), TEXT_PRIMARY));
    if galley.size().x <= max_width {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate: String = chars.iter().collect::<String>() + "…";
        let g = ui.fonts(|f| f.layout_no_wrap(candidate.clone(), font.clone(), TEXT_PRIMARY));
        if g.size().x <= max_width {
            return candidate;
        }
    }
    "…".to_string()
}

pub fn wrap_and_truncate_lines(
    ui: &egui::Ui,
    text: &str,
    font: &FontId,
    max_width: f32,
    max_lines: usize,
) -> Vec<String> {
    if text.trim().is_empty() || max_lines == 0 {
        return Vec::new();
    }

    let measure = |s: &str| -> f32 {
        ui.fonts(|f| f.layout_no_wrap(s.to_string(), font.clone(), TEXT_PRIMARY))
            .size()
            .x
    };

    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut truncated = false;

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };

        if measure(&candidate) <= max_width {
            current = candidate;
        } else if current.is_empty() {
            let mut rest = word;
            while !rest.is_empty() {
                if lines.len() + 1 >= max_lines {
                    current = rest.to_string();
                    truncated = true;
                    break;
                }
                let mut take_end = 0;
                for (byte_idx, ch) in rest.char_indices() {
                    let next_end = byte_idx + ch.len_utf8();
                    if measure(&rest[..next_end]) <= max_width {
                        take_end = next_end;
                    } else {
                        break;
                    }
                }
                if take_end == 0 {
                    take_end = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(rest.len());
                }
                lines.push(rest[..take_end].to_string());
                rest = &rest[take_end..];
            }
            if truncated {
                break;
            }
        } else if lines.len() + 1 >= max_lines {
            truncated = true;
            break;
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }

    if !current.is_empty() && lines.len() < max_lines {
        if measure(&current) > max_width {
            truncated = true;
        }
        lines.push(current);
    }

    if truncated {
        if let Some(last) = lines.last_mut() {
            let mut chars: Vec<char> = last.chars().collect();
            loop {
                let candidate: String = chars.iter().collect::<String>() + "...";
                if measure(&candidate) <= max_width || chars.is_empty() {
                    *last = candidate;
                    break;
                }
                chars.pop();
            }
        }
    }

    lines
}
