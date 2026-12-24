use super::dialogs::DeleteConfirmModal;
use super::icons::{
    draw_external_arrow_icon, draw_plus_icon, draw_sidebar_badge_icon, draw_trash_icon,
};
use super::ripple::{handle_icon_ripple, paint_ripples_for, trigger_ripple};
use super::theme::{
    ease_out_cubic, fade_color, font_inter, font_unbounded_bold, lerp_f32, ACCENT_DANGER, CARD_BG,
    CARD_BG_HOVER, CARD_BG_SELECTED, DOT_GRAY, DOT_GREEN, DOT_ORANGE, DOT_RED, PANEL_BG,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::widgets::truncate_text;
use super::LocalyApp;
use crate::server::ServerStatus;
use eframe::egui::{
    self, scroll_area::ScrollBarVisibility, Align, Align2, Color32, CursorIcon, Frame, Layout,
    Margin, Pos2, Rect, Rounding, ScrollArea, Sense, Vec2,
};

impl LocalyApp {
    pub(super) fn draw_sidebar(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        width: f32,
        expanded_w: f32,
        open_t: f32,
        height: f32,
    ) {
        let mut clicked_server: Option<String> = None;
        let mut delete_server_req: Option<String> = None;
        let mut open_new_server_req = false;
        let mut open_create_req = false;
        let mut toggle_collapse_req = false;

        let pad_x = 12.0_f32;
        let pad_y = 12.0_f32;
        let content_alpha = ((open_t - 0.18) / 0.82).clamp(0.0, 1.0);

        Frame::none()
            .fill(PANEL_BG)
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::symmetric(pad_x, pad_y))
            .show(ui, |ui| {
                let inner_w = (width - pad_x * 2.0).max(26.0);
                let inner_h = (height - pad_y * 2.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(inner_w, inner_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(inner_w);
                        ui.set_height(inner_h);
                        let panel_inner_rect = ui.max_rect();
                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                        let header_h = 26.0_f32;
                        let (hdr_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, header_h), Sense::hover());

                        if content_alpha > 0.01 {
                            let hdr_clip = ui.painter().with_clip_rect(hdr_rect);
                            hdr_clip.text(
                                Pos2::new(hdr_rect.left() + 2.0, hdr_rect.center().y),
                                Align2::LEFT_CENTER,
                                "Ваши сервера",
                                font_inter(11.5),
                                fade_color(TEXT_SECONDARY, content_alpha),
                            );
                        }

                        let btn_sz = 24.0_f32;
                        let toggle_cx = lerp_f32(
                            hdr_rect.center().x,
                            hdr_rect.right() - btn_sz * 0.5,
                            open_t,
                        );
                        let toggle_rect = Rect::from_center_size(
                            Pos2::new(toggle_cx, hdr_rect.center().y),
                            Vec2::splat(btn_sz),
                        );
                        let toggle_resp = ui.interact(
                            toggle_rect,
                            ui.id().with("sidebar_collapse_toggle"),
                            Sense::click(),
                        );
                        handle_icon_ripple(
                            ui.painter(),
                            ctx,
                            ui.id().with("sidebar_collapse_ripple"),
                            toggle_rect,
                            6.0,
                            &toggle_resp,
                        );
                        draw_sidebar_badge_icon(
                            ui.painter(),
                            toggle_rect.center(),
                            if toggle_resp.hovered() {
                                Color32::WHITE
                            } else {
                                TEXT_SECONDARY
                            },
                        );
                        if toggle_resp.hovered() {
                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if toggle_resp.clicked() {
                            toggle_collapse_req = true;
                        }

                        let top_icons_alpha = ((open_t - 0.35) / 0.65).clamp(0.0, 1.0);
                        if top_icons_alpha > 0.01 {
                            let icon_gap = 25.0_f32;
                            let plus_rect = Rect::from_center_size(
                                Pos2::new(toggle_cx - icon_gap, hdr_rect.center().y),
                                Vec2::splat(btn_sz),
                            );
                            let plus_resp = ui.interact(
                                plus_rect,
                                ui.id().with("sidebar_new_srv_btn"),
                                if open_t > 0.7 {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            if open_t > 0.7 {
                                handle_icon_ripple(
                                    ui.painter(),
                                    ctx,
                                    ui.id().with("sidebar_new_srv_ripple"),
                                    plus_rect,
                                    6.0,
                                    &plus_resp,
                                );
                            }
                            let plus_col = if open_t > 0.7 && plus_resp.hovered() {
                                Color32::WHITE
                            } else {
                                TEXT_SECONDARY
                            };
                            draw_plus_icon(
                                ui.painter(),
                                plus_rect.center(),
                                5.0,
                                1.5,
                                fade_color(plus_col, top_icons_alpha),
                            );
                            if open_t > 0.7 && plus_resp.hovered() {
                                ctx.set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if open_t > 0.7 && plus_resp.clicked() {
                                open_new_server_req = true;
                            }

                            let import_rect = Rect::from_center_size(
                                Pos2::new(toggle_cx - icon_gap * 2.0, hdr_rect.center().y),
                                Vec2::splat(btn_sz),
                            );
                            let import_resp = ui.interact(
                                import_rect,
                                ui.id().with("sidebar_import_srv_btn"),
                                if open_t > 0.7 {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            if open_t > 0.7 {
                                handle_icon_ripple(
                                    ui.painter(),
                                    ctx,
                                    ui.id().with("sidebar_add_btn_ripple"),
                                    import_rect,
                                    6.0,
                                    &import_resp,
                                );
                            }
                            let import_col = if open_t > 0.7 && import_resp.hovered() {
                                Color32::WHITE
                            } else {
                                TEXT_SECONDARY
                            };
                            draw_external_arrow_icon(
                                ui.painter(),
                                import_rect.center(),
                                fade_color(import_col, top_icons_alpha),
                            );
                            if open_t > 0.7 && import_resp.hovered() {
                                ctx.set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if open_t > 0.7 && import_resp.clicked() {
                                open_create_req = true;
                            }
                        }

                        ui.add_space(10.0);

                        let list_h = (inner_h - header_h - 10.0).max(40.0);
                        let (list_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, list_h), Sense::hover());

                        if content_alpha > 0.01 {
                            let fixed_card_w = (expanded_w - pad_x * 2.0).max(160.0);
                            let interactive = open_t > 0.88;
                            let clip_rect = Rect::from_min_max(
                                list_rect.min,
                                Pos2::new(panel_inner_rect.right(), list_rect.bottom()),
                            );
                            let virtual_rect = Rect::from_min_size(
                                list_rect.min,
                                Vec2::new(fixed_card_w, list_h),
                            );
                            let mut list_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(virtual_rect)
                                    .layout(Layout::top_down(Align::LEFT)),
                            );
                            list_ui.set_clip_rect(clip_rect);

                            ScrollArea::vertical()
                                .id_salt("sidebar_server_list")
                                .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
                                .drag_to_scroll(false)
                                .auto_shrink([false, false])
                                .max_height(list_h)
                                .show(&mut list_ui, |ui| {
                                    ui.set_clip_rect(clip_rect);
                                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 9.0);

                                    for srv in &self.config.servers {
                                        let is_selected = self.config.selected_id.as_deref()
                                            == Some(srv.id.as_str());
                                        let status = self
                                            .manager
                                            .get_runtime(&srv.id)
                                            .and_then(|rt| rt.lock().ok().map(|r| r.status))
                                            .unwrap_or(ServerStatus::Stopped);

                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(fixed_card_w, 52.0),
                                            if interactive {
                                                Sense::click()
                                            } else {
                                                Sense::hover()
                                            },
                                        );

                                        let trash_rect = Rect::from_center_size(
                                            Pos2::new(rect.right() - 22.0, rect.center().y),
                                            Vec2::splat(26.0),
                                        );

                                        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
                                        let hovered = interactive
                                            && (resp.hovered() || resp.is_pointer_button_down_on());
                                        let hover_trash = hovered
                                            && pointer_pos
                                                .map(|p| trash_rect.contains(p))
                                                .unwrap_or(false);

                                        let trash_vis = ease_out_cubic(ctx.animate_bool_with_time(
                                            ui.id().with(("srv_trash_vis", &srv.id)),
                                            hovered,
                                            0.16,
                                        ));

                                        let bg = if is_selected {
                                            if hovered && !hover_trash {
                                                CARD_BG_HOVER
                                            } else {
                                                CARD_BG_SELECTED
                                            }
                                        } else if hovered && !hover_trash {
                                            CARD_BG_HOVER
                                        } else {
                                            CARD_BG
                                        };

                                        ui.painter().rect_filled(
                                            rect,
                                            Rounding::same(9.0),
                                            fade_color(bg, content_alpha),
                                        );

                                        let card_ripple_id =
                                            ui.id().with(("srv_card_ripple", &srv.id));
                                        if interactive
                                            && resp.is_pointer_button_down_on()
                                            && ctx.input(|i| i.pointer.primary_pressed())
                                            && !hover_trash
                                        {
                                            let origin = resp
                                                .interact_pointer_pos()
                                                .unwrap_or(rect.center());
                                            trigger_ripple(ctx, card_ripple_id, origin, false);
                                        }
                                        paint_ripples_for(
                                            ui.painter(),
                                            ctx,
                                            card_ripple_id,
                                            rect,
                                            9.0,
                                        );

                                        let dot_color = match status {
                                            ServerStatus::Running => DOT_GREEN,
                                            ServerStatus::Starting | ServerStatus::Restarting => {
                                                DOT_ORANGE
                                            }
                                            ServerStatus::Stopping => DOT_RED,
                                            ServerStatus::Stopped => DOT_GRAY,
                                        };
                                        ui.painter().circle_filled(
                                            Pos2::new(rect.left() + 17.0, rect.center().y),
                                            3.4,
                                            fade_color(dot_color, content_alpha),
                                        );

                                        let name_font = font_unbounded_bold(15.5);
                                        let max_text_w = (rect.width() - 68.0).max(40.0);
                                        let display_name =
                                            truncate_text(ui, &srv.name, &name_font, max_text_w);
                                        ui.painter().text(
                                            Pos2::new(rect.left() + 31.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            display_name,
                                            name_font,
                                            fade_color(TEXT_PRIMARY, content_alpha),
                                        );

                                        if trash_vis > 0.01 {
                                            draw_trash_icon(
                                                ui.painter(),
                                                trash_rect.center(),
                                                fade_color(
                                                    if hover_trash {
                                                        ACCENT_DANGER
                                                    } else {
                                                        Color32::from_rgb(168, 168, 168)
                                                    },
                                                    content_alpha * trash_vis,
                                                ),
                                            );
                                        }

                                        if hovered {
                                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                                        }

                                        if interactive && resp.clicked() {
                                            if let Some(pos) = resp.interact_pointer_pos() {
                                                if trash_rect.contains(pos) {
                                                    delete_server_req = Some(srv.id.clone());
                                                } else {
                                                    clicked_server = Some(srv.id.clone());
                                                }
                                            } else {
                                                clicked_server = Some(srv.id.clone());
                                            }
                                        }
                                    }
                                });
                        }

                        let collapsed_alpha = ((0.55 - open_t) / 0.55).clamp(0.0, 1.0);
                        if collapsed_alpha > 0.01 {
                            let col_interactive = open_t < 0.35;
                            let slide_y = lerp_f32(8.0, 0.0, collapsed_alpha);
                            let col_cx = hdr_rect.center().x;
                            let bot_import_y = panel_inner_rect.bottom() - 13.0 + slide_y;
                            let bot_plus_y = bot_import_y - 28.0;

                            let plus_rect = Rect::from_center_size(
                                Pos2::new(col_cx, bot_plus_y),
                                Vec2::splat(btn_sz),
                            );
                            let plus_resp = ui.interact(
                                plus_rect,
                                ui.id().with("sidebar_col_new_srv_btn"),
                                if col_interactive {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            if col_interactive {
                                handle_icon_ripple(
                                    ui.painter(),
                                    ctx,
                                    ui.id().with("sidebar_col_new_srv_ripple"),
                                    plus_rect,
                                    6.0,
                                    &plus_resp,
                                );
                            }
                            let plus_col = if col_interactive
                                && (plus_resp.hovered() || plus_resp.is_pointer_button_down_on())
                            {
                                Color32::WHITE
                            } else {
                                TEXT_SECONDARY
                            };
                            draw_plus_icon(
                                ui.painter(),
                                plus_rect.center(),
                                5.0,
                                1.5,
                                fade_color(plus_col, collapsed_alpha),
                            );
                            if col_interactive && plus_resp.hovered() {
                                ctx.set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if col_interactive && plus_resp.clicked() {
                                open_new_server_req = true;
                            }

                            let import_rect = Rect::from_center_size(
                                Pos2::new(col_cx, bot_import_y),
                                Vec2::splat(btn_sz),
                            );
                            let import_resp = ui.interact(
                                import_rect,
                                ui.id().with("sidebar_col_import_srv_btn"),
                                if col_interactive {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                },
                            );
                            if col_interactive {
                                handle_icon_ripple(
                                    ui.painter(),
                                    ctx,
                                    ui.id().with("sidebar_col_import_srv_ripple"),
                                    import_rect,
                                    6.0,
                                    &import_resp,
                                );
                            }
                            let import_col = if col_interactive
                                && (import_resp.hovered()
                                    || import_resp.is_pointer_button_down_on())
                            {
                                Color32::WHITE
                            } else {
                                TEXT_SECONDARY
                            };
                            draw_external_arrow_icon(
                                ui.painter(),
                                import_rect.center(),
                                fade_color(import_col, collapsed_alpha),
                            );
                            if col_interactive && import_resp.hovered() {
                                ctx.set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if col_interactive && import_resp.clicked() {
                                open_create_req = true;
                            }
                        }
                    },
                );
            });

        if toggle_collapse_req {
            self.set_sidebar_collapsed(!self.sidebar_collapsed, ctx);
        }
        if let Some(id) = clicked_server {
            self.config.selected_id = Some(id);
            self.config.save();
            self.history_index = None;
            self.console_stick_bottom = true;
        }
        if let Some(id) = delete_server_req {
            if let Some(srv) = self.config.servers.iter().find(|s| s.id == id) {
                self.delete_confirm_modal = Some(DeleteConfirmModal::new(
                    srv.id.clone(),
                    srv.folder.clone(),
                    ctx.input(|i| i.time),
                ));
                ctx.request_repaint();
            }
        }
        if open_new_server_req {
            self.start_new_server_flow(ctx);
        }
        if open_create_req {
            self.start_create_server_flow(ctx);
        }
    }
}
