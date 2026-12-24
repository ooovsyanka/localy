use super::dialogs::CoreInfoModal;
use super::icons::{
    draw_coffee_icon, draw_folder_icon, draw_pencil_icon, draw_pencil_underline_icon,
};
use super::ripple::handle_icon_ripple;
use super::theme::{
    cover_crop_uv, ease_out_cubic, fade_color, font_inter, font_mono, font_unbounded, lerp_f32,
    ACCENT_CMD, ACCENT_DANGER, ACCENT_WARN, PANEL_BG, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::widgets::{draw_action_button, draw_custom_scrollbar};
use super::LocalyApp;
use crate::config::{detect_server_core_info_for_config, open_folder_in_explorer};
use crate::server::{LogLevel, LogLine, ServerStatus};
use eframe::egui::{
    self, scroll_area::ScrollBarVisibility, Align, Align2, Color32, CursorIcon, Event, Frame, Key,
    Layout, Margin, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Default)]
pub struct ConsoleGalleyCache {
    server_id: String,
    log_version: u64,
    wrap_w_px: u32,
    ppp_bits: u32,
    galley: Option<Arc<egui::Galley>>,
}

impl ConsoleGalleyCache {
    fn matches(&self, server_id: &str, log_version: u64, wrap_w_px: u32, ppp_bits: u32) -> bool {
        self.galley.is_some()
            && self.server_id == server_id
            && self.log_version == log_version
            && self.wrap_w_px == wrap_w_px
            && self.ppp_bits == ppp_bits
    }

    fn build_layout_job(wrap_w: f32, logs: &VecDeque<LogLine>) -> egui::text::LayoutJob {
        let mono_font = font_mono(12.5);
        let est_chars: usize = logs.iter().map(|l| l.text.len() + 1).sum();
        let mut full_job = egui::text::LayoutJob::default();
        full_job.wrap.max_width = wrap_w;
        full_job.text.reserve(est_chars);
        full_job.sections.reserve(logs.len().saturating_mul(2));
        let last_idx = logs.len() - 1;

        for (idx, line) in logs.iter().enumerate() {
            let base_color = match line.level {
                LogLevel::Info => Color32::from_rgb(208, 208, 208),
                LogLevel::Warn => ACCENT_WARN,
                LogLevel::Error => ACCENT_DANGER,
                LogLevel::Command => ACCENT_CMD,
                LogLevel::System => Color32::from_rgb(122, 122, 122),
            };
            if let Some(ref spans) = line.spans {
                for (seg, rgb_opt) in spans {
                    let col = match rgb_opt {
                        Some([r, g, b]) => Color32::from_rgb(*r, *g, *b),
                        None => base_color,
                    };
                    full_job.append(
                        seg,
                        0.0,
                        egui::TextFormat {
                            font_id: mono_font.clone(),
                            color: col,
                            line_height: Some(17.5),
                            ..Default::default()
                        },
                    );
                }
            } else {
                full_job.append(
                    &line.text,
                    0.0,
                    egui::TextFormat {
                        font_id: mono_font.clone(),
                        color: base_color,
                        line_height: Some(17.5),
                        ..Default::default()
                    },
                );
            }
            if idx < last_idx {
                full_job.append(
                    "\n",
                    0.0,
                    egui::TextFormat {
                        font_id: mono_font.clone(),
                        color: base_color,
                        line_height: Some(17.5),
                        ..Default::default()
                    },
                );
            }
        }
        full_job
    }

    fn prepare_from_logs(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        log_version: u64,
        wrap_w: f32,
        logs: &VecDeque<LogLine>,
    ) -> (Option<Arc<egui::Galley>>, Option<egui::text::LayoutJob>) {
        let wrap_w_px = wrap_w as u32;
        let ppp_bits = ctx.pixels_per_point().to_bits();

        if logs.is_empty() {
            self.server_id.clear();
            self.galley = None;
            return (None, None);
        }

        if self.matches(server_id, log_version, wrap_w_px, ppp_bits) {
            return (self.galley.clone(), None);
        }

        (None, Some(Self::build_layout_job(wrap_w, logs)))
    }

    fn finish_layout(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        log_version: u64,
        wrap_w: f32,
        job: egui::text::LayoutJob,
    ) -> Arc<egui::Galley> {
        let galley = ctx.fonts(|f| f.layout_job(job));
        self.server_id = server_id.to_string();
        self.log_version = log_version;
        self.wrap_w_px = wrap_w as u32;
        self.ppp_bits = ctx.pixels_per_point().to_bits();
        self.galley = Some(Arc::clone(&galley));
        galley
    }
}

impl LocalyApp {
    pub(super) fn draw_main_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        width: f32,
        height: f32,
        target_console_w: f32,
        can_auto_type: bool,
    ) {
        if self.config.servers.is_empty() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Нет серверов",
                font_unbounded(20.0),
                Color32::from_rgb(86, 86, 86),
            );
            return;
        }

        let bottom_btn_h = 68.0_f32;
        let bottom_gap = 10.0_f32;

        let selected_cfg = self.selected_server().cloned();
        let selected_banner = selected_cfg
            .as_ref()
            .and_then(|c| c.image_path.as_deref())
            .and_then(|p| self.get_or_load_banner(ctx, p));

        let banner_gap = 10.0_f32;
        let banner_h = if selected_banner.is_some() {
            (height * 0.165).clamp(84.0, 118.0)
        } else {
            0.0
        };
        let console_h = (height
            - bottom_btn_h
            - bottom_gap
            - if selected_banner.is_some() {
                banner_h + banner_gap
            } else {
                0.0
            })
        .max(160.0);

        let stable_wrap_w = target_console_w.max(80.0).floor();

        ui.vertical(|ui| {
            ui.set_width(width);
            ui.set_height(height);
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            if let Some((ref tex, img_aspect)) = selected_banner {
                let (banner_rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, banner_h), Sense::hover());
                let uv = cover_crop_uv(banner_rect.size(), img_aspect);
                egui::Image::new((tex.id(), banner_rect.size()))
                    .uv(uv)
                    .rounding(Rounding::same(14.0))
                    .paint_at(ui, banner_rect);
                ui.add_space(banner_gap);
            }

            let (tps, mspt, online_players, current_status, log_version, cached_galley) =
                if let Some(ref cfg) = selected_cfg {
                    let rt_arc = self.manager.runtime_for(cfg);
                    let (tps, mspt, online, status, ver, galley_opt, pending_job) =
                        if let Ok(rt) = rt_arc.lock() {
                            let (cached, pending) = self.console_cache.prepare_from_logs(
                                ctx,
                                &cfg.id,
                                rt.log_version,
                                stable_wrap_w,
                                &rt.logs,
                            );
                            (
                                rt.tps,
                                rt.mspt,
                                rt.online_players,
                                rt.status,
                                rt.log_version,
                                cached,
                                pending,
                            )
                        } else {
                            (0.0, 0.0, 0, ServerStatus::Stopped, 0, None, None)
                        };
                    let final_galley = if let Some(job) = pending_job {
                        Some(self.console_cache.finish_layout(
                            ctx,
                            &cfg.id,
                            ver,
                            stable_wrap_w,
                            job,
                        ))
                    } else {
                        galley_opt
                    };
                    (tps, mspt, online, status, ver, final_galley)
                } else {
                    (0.0, 0.0, 0, ServerStatus::Stopped, 0, None)
                };

            let server_switched = self.last_selected_id != self.config.selected_id;
            let has_new_logs = log_version != self.last_log_version || server_switched;
            self.last_log_version = log_version;
            self.last_selected_id = self.config.selected_id.clone();
            if server_switched {
                self.console_stick_bottom = true;
            }

            let mut send_cmd_req: Option<String> = None;
            let mut open_folder_req = false;
            let mut open_core_info_req = false;
            let mut edit_server_req = false;

            let console_pad = 14.0_f32;
            Frame::none()
                .fill(PANEL_BG)
                .rounding(Rounding::same(14.0))
                .inner_margin(Margin::same(console_pad))
                .show(ui, |ui| {
                    let inner_w = width - console_pad * 2.0;
                    let inner_h = console_h - console_pad * 2.0;
                    ui.set_width(inner_w);
                    ui.set_height(inner_h);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    let input_h = 28.0_f32;
                    let header_h = 28.0_f32;
                    let mid_gap = 10.0_f32;
                    let log_h = (inner_h - header_h - input_h - mid_gap * 2.0).max(36.0);

                    let sb_col_w = 10.0_f32;
                    let content_w = (inner_w - sb_col_w).max(100.0);

                    let (hdr_rect, _) = ui.allocate_exact_size(
                        Vec2::new(inner_w, header_h),
                        Sense::hover(),
                    );
                    let is_online_metrics = current_status == ServerStatus::Running && tps > 0.0;
                    let srv_key = selected_cfg
                        .as_ref()
                        .map(|c| c.id.as_str())
                        .unwrap_or("");
                    if is_online_metrics {
                        let live_str = if (tps - tps.round()).abs() < 0.05 {
                            format!(
                                "{} TPS {:.1} mspt {} online",
                                tps.round() as i32,
                                mspt,
                                online_players
                            )
                        } else {
                            format!(
                                "{:.1} TPS {:.1} mspt {} online",
                                tps, mspt, online_players
                            )
                        };
                        self.last_metrics_text.insert(srv_key.to_string(), live_str);
                    }
                    let metrics_str = self
                        .last_metrics_text
                        .get(srv_key)
                        .map(|s| s.as_str())
                        .unwrap_or("20 TPS 0.0 mspt 0 online");
                    let online_t = ease_out_cubic(ctx.animate_bool_with_time(
                        ui.id().with(("console_status_online_anim", srv_key)),
                        is_online_metrics,
                        0.28,
                    ));
                    let hdr_clip = ui.painter().with_clip_rect(hdr_rect);
                    let text_x = hdr_rect.left() + 4.0;
                    let text_cy = hdr_rect.center().y;
                    let offline_alpha = (1.0 - online_t).clamp(0.0, 1.0);
                    if offline_alpha > 0.01 {
                        hdr_clip.text(
                            Pos2::new(text_x, text_cy + lerp_f32(0.0, -3.5, online_t)),
                            Align2::LEFT_CENTER,
                            "offline",
                            font_inter(11.5),
                            fade_color(TEXT_SECONDARY, offline_alpha),
                        );
                    }
                    if online_t > 0.01 {
                        hdr_clip.text(
                            Pos2::new(text_x, text_cy + lerp_f32(3.5, 0.0, online_t)),
                            Align2::LEFT_CENTER,
                            metrics_str,
                            font_inter(11.5),
                            fade_color(TEXT_SECONDARY, online_t),
                        );
                    }

                    let icon_btn_sz = 28.0_f32;
                    let icon_step = 30.0_f32;

                    // Order left-to-right: карандашик, кофе, папка
                    let folder_rect = Rect::from_center_size(
                        Pos2::new(hdr_rect.right() - icon_btn_sz * 0.5, hdr_rect.center().y),
                        Vec2::splat(icon_btn_sz),
                    );
                    let folder_resp = ui.interact(
                        folder_rect,
                        ui.id().with("console_open_folder_btn"),
                        Sense::click(),
                    );
                    handle_icon_ripple(
                        ui.painter(),
                        ctx,
                        ui.id().with("console_folder_ripple"),
                        folder_rect,
                        6.0,
                        &folder_resp,
                    );
                    draw_folder_icon(
                        ui.painter(),
                        folder_rect.center(),
                        if folder_resp.hovered() {
                            Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if folder_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if folder_resp.clicked() {
                        open_folder_req = true;
                    }

                    let core_rect = Rect::from_center_size(
                        Pos2::new(folder_rect.center().x - icon_step, hdr_rect.center().y),
                        Vec2::splat(icon_btn_sz),
                    );
                    let core_resp = ui.interact(
                        core_rect,
                        ui.id().with("console_core_info_btn"),
                        Sense::click(),
                    );
                    handle_icon_ripple(
                        ui.painter(),
                        ctx,
                        ui.id().with("console_core_ripple"),
                        core_rect,
                        6.0,
                        &core_resp,
                    );
                    draw_coffee_icon(
                        ui.painter(),
                        core_rect.center(),
                        if core_resp.hovered() {
                            Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if core_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if core_resp.clicked() {
                        open_core_info_req = true;
                    }

                    let edit_rect = Rect::from_center_size(
                        Pos2::new(core_rect.center().x - icon_step, hdr_rect.center().y),
                        Vec2::splat(icon_btn_sz),
                    );
                    let edit_resp = ui.interact(
                        edit_rect,
                        ui.id().with("console_edit_server_btn"),
                        Sense::click(),
                    );
                    handle_icon_ripple(
                        ui.painter(),
                        ctx,
                        ui.id().with("console_edit_server_ripple"),
                        edit_rect,
                        6.0,
                        &edit_resp,
                    );
                    draw_pencil_icon(
                        ui.painter(),
                        edit_rect.center(),
                        6.8,
                        if edit_resp.hovered() {
                            Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        },
                        1.4,
                    );
                    if edit_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if edit_resp.clicked() {
                        edit_server_req = true;
                    }

                    ui.add_space(mid_gap);

                    let mut content_height = log_h;
                    let mut viewport_height = log_h;
                    let mut console_inner_rect = Rect::NOTHING;
                    let mut new_scroll_y = self.console_scroll_y;

                    ui.horizontal_top(|ui| {
                        ui.set_width(inner_w);
                        ui.set_height(log_h);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        ui.allocate_ui_with_layout(
                            Vec2::new(content_w, log_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                let mut scroll = ScrollArea::vertical()
                                    .id_salt("console_scroll")
                                    .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                                    .drag_to_scroll(false)
                                    .auto_shrink([false, false])
                                    .max_height(log_h);
                                if self.console_stick_bottom {
                                    scroll = scroll.stick_to_bottom(true);
                                } else {
                                    scroll = scroll.vertical_scroll_offset(new_scroll_y);
                                }

                                let scroll_out = scroll.show(ui, |ui| {
                                    ui.set_min_width(stable_wrap_w);
                                    ui.set_max_width(stable_wrap_w);

                                    if let Some(galley) = cached_galley {
                                        ui.add(egui::Label::new(galley).selectable(true));
                                    }

                                    if self.console_stick_bottom && has_new_logs {
                                        ui.scroll_to_cursor(Some(Align::BOTTOM));
                                    }
                                });

                                content_height = scroll_out.content_size.y;
                                viewport_height = scroll_out.inner_rect.height().max(1.0);
                                console_inner_rect = scroll_out.inner_rect;
                                new_scroll_y = scroll_out.state.offset.y;
                            },
                        );

                        let (sb_rect, sb_resp) = ui.allocate_exact_size(
                            Vec2::new(sb_col_w, log_h),
                            Sense::click_and_drag(),
                        );
                        let max_scroll = (content_height - viewport_height).max(0.0);
                        let hovered_console = can_auto_type
                            && ctx
                                .input(|i| i.pointer.hover_pos())
                                .map(|p| console_inner_rect.contains(p))
                                .unwrap_or(false);
                        let wheel_delta_y = if hovered_console {
                            ctx.input(|i| i.raw_scroll_delta.y + i.smooth_scroll_delta.y)
                        } else {
                            0.0
                        };
                        let user_scrolled_up = wheel_delta_y > 0.5;
                        let sb_interacted =
                            can_auto_type && (sb_resp.clicked() || sb_resp.dragged());

                        let mut drag_select_scrolled = false;
                        if can_auto_type && max_scroll > 1.0 && !sb_interacted {
                            let (primary_down, press_origin, ptr_pos, dt) = ctx.input(|i| {
                                (
                                    i.pointer.primary_down(),
                                    i.pointer.press_origin(),
                                    i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()),
                                    i.stable_dt.clamp(0.001, 0.05),
                                )
                            });
                            let started_in_console = press_origin
                                .map(|p| console_inner_rect.contains(p))
                                .unwrap_or(false);
                            if primary_down && started_in_console {
                                if let Some(pos) = ptr_pos {
                                    let edge_margin = 18.0_f32;
                                    if pos.y < console_inner_rect.top() + edge_margin {
                                        let over = (console_inner_rect.top() + edge_margin - pos.y)
                                            .max(0.0);
                                        let speed = (200.0 + over * 10.0).min(950.0);
                                        new_scroll_y = (new_scroll_y - speed * dt).max(0.0);
                                        drag_select_scrolled = true;
                                        self.console_stick_bottom = false;
                                        ctx.request_repaint();
                                    } else if pos.y > console_inner_rect.bottom() - edge_margin {
                                        let over = (pos.y
                                            - (console_inner_rect.bottom() - edge_margin))
                                            .max(0.0);
                                        let speed = (200.0 + over * 10.0).min(950.0);
                                        new_scroll_y =
                                            (new_scroll_y + speed * dt).min(max_scroll);
                                        drag_select_scrolled = true;
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        }

                        if self.console_stick_bottom
                            && !user_scrolled_up
                            && !sb_interacted
                            && !drag_select_scrolled
                        {
                            new_scroll_y = max_scroll;
                        }

                        draw_custom_scrollbar(
                            ui.painter(),
                            sb_rect,
                            &sb_resp,
                            ctx,
                            &mut new_scroll_y,
                            content_height,
                            viewport_height,
                        );

                        if max_scroll <= 1.0 {
                            self.console_stick_bottom = true;
                            self.console_scroll_y = 0.0;
                        } else if sb_interacted || drag_select_scrolled {
                            self.console_scroll_y = new_scroll_y.clamp(0.0, max_scroll);
                            self.console_stick_bottom =
                                self.console_scroll_y >= max_scroll - 6.0;
                        } else if self.console_stick_bottom {
                            if user_scrolled_up {
                                self.console_stick_bottom = false;
                                self.console_scroll_y = new_scroll_y.clamp(0.0, max_scroll);
                            } else {
                                self.console_scroll_y = max_scroll;
                            }
                        } else {
                            self.console_scroll_y = new_scroll_y.clamp(0.0, max_scroll);
                            if self.console_scroll_y >= max_scroll - 6.0 && !user_scrolled_up {
                                self.console_stick_bottom = true;
                                self.console_scroll_y = max_scroll;
                            }
                        }
                    });

                    ui.add_space(mid_gap);

                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(inner_w, input_h), Sense::hover());
                    let cmd_id = egui::Id::new("console_cmd_input");
                    let icon_hit_rect = Rect::from_min_size(bar_rect.min, Vec2::splat(input_h));

                    if can_auto_type
                        && selected_cfg.is_some()
                        && !ctx.wants_keyboard_input()
                        && !ctx.memory(|m| m.has_focus(cmd_id))
                    {
                        let typed: String = ctx.input(|i| {
                            if i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command {
                                return String::new();
                            }
                            let mut buf = String::new();
                            for ev in &i.events {
                                if let Event::Text(t) = ev {
                                    for ch in t.chars() {
                                        if !ch.is_control() {
                                            buf.push(ch);
                                        }
                                    }
                                }
                            }
                            buf
                        });
                        if !typed.is_empty() {
                            self.command_input.push_str(&typed);
                            ctx.memory_mut(|m| m.request_focus(cmd_id));
                            let end_idx = self.command_input.chars().count();
                            let mut state = egui::text_edit::TextEditState::load(ctx, cmd_id)
                                .unwrap_or_default();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(end_idx),
                            )));
                            state.store(ctx, cmd_id);
                        }
                    }

                    let had_focus = ctx.memory(|m| m.has_focus(cmd_id));
                    if had_focus && ctx.input(|i| i.key_pressed(Key::Escape)) {
                        self.command_input.clear();
                        self.history_index = None;
                        ctx.memory_mut(|m| m.surrender_focus(cmd_id));
                    }

                    let is_expanded_pre =
                        ctx.memory(|m| m.has_focus(cmd_id)) || !self.command_input.is_empty();
                    let hit_rect = if is_expanded_pre {
                        bar_rect
                    } else {
                        icon_hit_rect
                    };
                    let bar_resp = ui.interact(
                        hit_rect,
                        ui.id().with("console_cmd_hit"),
                        if can_auto_type {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    if !is_expanded_pre && can_auto_type {
                        handle_icon_ripple(
                            ui.painter(),
                            ctx,
                            ui.id().with("console_cmd_icon_ripple"),
                            icon_hit_rect,
                            6.0,
                            &bar_resp,
                        );
                    }
                    if can_auto_type && bar_resp.hovered() {
                        ctx.set_cursor_icon(if is_expanded_pre {
                            CursorIcon::Text
                        } else {
                            CursorIcon::PointingHand
                        });
                    }
                    if can_auto_type && bar_resp.clicked() {
                        ctx.memory_mut(|m| m.request_focus(cmd_id));
                    }

                    let is_expanded =
                        ctx.memory(|m| m.has_focus(cmd_id)) || !self.command_input.is_empty();
                    let expand_t = ease_out_cubic(ctx.animate_bool_with_time(
                        egui::Id::new("console_cmd_expand_anim"),
                        is_expanded,
                        0.24,
                    ));

                    let bg_w = lerp_f32(input_h, inner_w, expand_t);
                    let bg_rect = Rect::from_min_size(bar_rect.min, Vec2::new(bg_w, input_h));
                    if expand_t > 0.005 {
                        let bg_alpha = (expand_t / 0.22).clamp(0.0, 1.0);
                        ui.painter().rect_filled(
                            bg_rect,
                            Rounding::same(8.0),
                            fade_color(Color32::from_rgb(18, 18, 18), bg_alpha),
                        );
                    }

                    let icon_alpha = 1.0 - (expand_t / 0.30).clamp(0.0, 1.0);
                    if icon_alpha > 0.01 {
                        let idle_icon_col = if can_auto_type && bar_resp.hovered() {
                            Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        };
                        draw_pencil_underline_icon(
                            ui.painter(),
                            icon_hit_rect.center(),
                            fade_color(idle_icon_col, icon_alpha),
                        );
                    }

                    if is_expanded || expand_t > 0.04 {
                        let text_rect = Rect::from_min_max(
                            Pos2::new(bar_rect.left() + 10.0, bar_rect.top()),
                            Pos2::new(bar_rect.right() - 10.0, bar_rect.bottom()),
                        );
                        let mut child_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(text_rect)
                                .layout(Layout::left_to_right(Align::Center)),
                        );
                        child_ui.set_clip_rect(bg_rect.intersect(ui.clip_rect()));
                        {
                            let v = child_ui.visuals_mut();
                            v.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 36);
                            v.selection.stroke = Stroke::NONE;
                            v.text_cursor.stroke = Stroke::new(1.5_f32, Color32::WHITE);
                            v.widgets.inactive.bg_stroke = Stroke::NONE;
                            v.widgets.hovered.bg_stroke = Stroke::NONE;
                            v.widgets.active.bg_stroke = Stroke::NONE;
                        }

                        let resp = child_ui.add_sized(
                            text_rect.size(),
                            TextEdit::singleline(&mut self.command_input)
                                .id(cmd_id)
                                .frame(false)
                                .vertical_align(Align::Center)
                                .font(font_inter(13.0))
                                .text_color(fade_color(TEXT_PRIMARY, expand_t)),
                        );

                        if resp.has_focus() {
                            if let Some(ref cfg) = selected_cfg {
                                if let Some(hist) = self.command_history.get(&cfg.id) {
                                    if !hist.is_empty() {
                                        if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                                            let next_idx = match self.history_index {
                                                None => hist.len() - 1,
                                                Some(idx) => idx.saturating_sub(1),
                                            };
                                            self.history_index = Some(next_idx);
                                            self.command_input = hist[next_idx].clone();
                                        } else if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                                            if let Some(idx) = self.history_index {
                                                if idx + 1 < hist.len() {
                                                    let next_idx = idx + 1;
                                                    self.history_index = Some(next_idx);
                                                    self.command_input = hist[next_idx].clone();
                                                } else {
                                                    self.history_index = None;
                                                    self.command_input.clear();
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            let cmd = self.command_input.trim().to_string();
                            if !cmd.is_empty() {
                                send_cmd_req = Some(cmd);
                                self.command_input.clear();
                                self.history_index = None;
                                resp.request_focus();
                            }
                        }
                    }
                });

            if edit_server_req {
                if let Some(ref cfg) = selected_cfg {
                    self.open_server_editor(&cfg.id, ctx);
                }
            }
            if open_folder_req {
                if let Some(ref cfg) = selected_cfg {
                    open_folder_in_explorer(&cfg.folder);
                }
            }
            if open_core_info_req {
                if let Some(ref cfg) = selected_cfg {
                    let fresh_info = detect_server_core_info_for_config(cfg);
                    self.core_cache.insert(cfg.id.clone(), fresh_info.clone());
                    self.core_info_modal = Some(CoreInfoModal::new(
                        cfg.id.clone(),
                        cfg.folder.clone(),
                        fresh_info,
                        ctx.input(|i| i.time),
                    ));
                }
            }

            if let Some(cmd) = send_cmd_req {
                if let Some(ref cfg) = selected_cfg {
                    let hist = self.command_history.entry(cfg.id.clone()).or_default();
                    if hist.last().map(|s| s.as_str()) != Some(cmd.as_str()) {
                        hist.push(cmd.clone());
                    }
                    self.console_stick_bottom = true;
                    self.manager.send_command(cfg, &cmd, ctx.clone());
                }
            }

            ui.add_space(bottom_gap);

            let gap = 10.0;
            let btn_w = (width - gap * 2.0) / 3.0;

            ui.horizontal(|ui| {
                ui.set_width(width);
                ui.set_height(bottom_btn_h);
                ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);

                let has_server = selected_cfg.is_some();
                let start_enabled = has_server && current_status == ServerStatus::Stopped;
                let restart_enabled = has_server && current_status != ServerStatus::Restarting;
                let stop_enabled = has_server && current_status != ServerStatus::Stopped;

                if draw_action_button(
                    ui,
                    ctx,
                    "START",
                    Vec2::new(btn_w, bottom_btn_h),
                    start_enabled,
                    false,
                ) {
                    if let Some(ref cfg) = selected_cfg {
                        self.manager.start_server(cfg, ctx.clone());
                    }
                }

                if draw_action_button(
                    ui,
                    ctx,
                    "RESTART",
                    Vec2::new(btn_w, bottom_btn_h),
                    restart_enabled,
                    false,
                ) {
                    if let Some(ref cfg) = selected_cfg {
                        self.manager.restart_server(cfg, ctx.clone());
                    }
                }

                let is_force_stop = matches!(
                    current_status,
                    ServerStatus::Stopping | ServerStatus::Restarting
                );
                let stop_label = if is_force_stop { "KILL" } else { "STOP" };
                if draw_action_button(
                    ui,
                    ctx,
                    stop_label,
                    Vec2::new(btn_w, bottom_btn_h),
                    stop_enabled,
                    is_force_stop,
                ) {
                    if let Some(ref cfg) = selected_cfg {
                        self.manager.stop_server(cfg, ctx.clone());
                    }
                }
            });
        });
    }
}
