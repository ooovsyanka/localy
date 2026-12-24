use super::core_library::CoreLibraryModal;
use super::icons::{
    draw_exclamation_circle_icon, draw_git_branch_icon, draw_server_core_icon,
    draw_swap_arrows_icon,
};
use super::ripple::handle_icon_ripple;
use super::theme::{
    clicked_outside_rect, ease_out_cubic, font_inter, font_unbounded, lerp_f32, modal_fade_alpha,
    modal_visibility_alpha, ACCENT_DANGER, TEXT_PRIMARY,
};
use super::widgets::{
    draw_light_pill_button, eval_progress_close_anim, paint_progress_finish_pill, truncate_text,
};
use super::LocalyApp;
use crate::config::CoreInfo;
use crate::java::download_java_runtime;
use crate::server::JavaIssue;
use crate::updater::{apply_staged_update_and_relaunch, download_update_binary, UpdateInfo};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Frame, Key, Margin, Pos2, Rect, Rounding, Sense, Vec2,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

struct PathDownloadJob {
    progress: Arc<Mutex<f32>>,
    result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    display_progress: f32,
}

pub struct UpdateModalState {
    pub info: UpdateInfo,
    pub fade_start: f64,
    download: Option<PathDownloadJob>,
    done_start: Option<f64>,
    staged_path: Option<PathBuf>,
    error: Option<String>,
}

impl UpdateModalState {
    pub fn new(info: UpdateInfo, now: f64) -> Self {
        Self {
            info,
            fade_start: now,
            download: None,
            done_start: None,
            staged_path: None,
            error: None,
        }
    }

    pub fn is_fading_out(&self, now: f64) -> bool {
        self.done_start
            .map(|t0| ((now - t0) as f32) >= 0.50)
            .unwrap_or(false)
    }
}

pub struct CoreInfoModal {
    pub server_id: String,
    pub server_folder: String,
    pub info: CoreInfo,
    pub fade_start: f64,
    pub closing_start: Option<f64>,
}

impl CoreInfoModal {
    pub fn new(server_id: String, server_folder: String, info: CoreInfo, now: f64) -> Self {
        Self {
            server_id,
            server_folder,
            info,
            fade_start: now,
            closing_start: None,
        }
    }
}

pub struct JavaModalState {
    pub issue: JavaIssue,
    pub fade_start: f64,
    pub closing_start: Option<f64>,
    download: Option<PathDownloadJob>,
    done_start: Option<f64>,
    error: Option<String>,
}

impl JavaModalState {
    pub fn new(issue: JavaIssue, now: f64) -> Self {
        Self {
            issue,
            fade_start: now,
            closing_start: None,
            download: None,
            done_start: None,
            error: None,
        }
    }

    pub fn is_fading_out(&self, now: f64) -> bool {
        self.closing_start.is_some()
            || self
                .done_start
                .map(|t0| ((now - t0) as f32) >= 0.50)
                .unwrap_or(false)
    }

    pub fn current_alpha(&self, ctx: &egui::Context) -> f32 {
        let (vis, _) = modal_visibility_alpha(ctx, self.fade_start, self.closing_start);
        let fin = self
            .done_start
            .map(|t0| eval_progress_close_anim(ctx, t0).window_alpha)
            .unwrap_or(1.0);
        vis * fin
    }
}

pub struct DeleteConfirmModal {
    pub server_id: String,
    pub folder: String,
    pub fade_start: f64,
    pub closing_start: Option<f64>,
}

impl DeleteConfirmModal {
    pub fn new(server_id: String, folder: String, now: f64) -> Self {
        Self {
            server_id,
            folder,
            fade_start: now,
            closing_start: None,
        }
    }
}

impl LocalyApp {
    pub(super) fn draw_update_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.update_modal.take() else {
            return;
        };

        let mut start_download = false;

        if let Some(ref mut job) = modal.download {
            let raw_p = job.progress.lock().map(|p| *p).unwrap_or(0.0);
            let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
            job.display_progress +=
                (raw_p - job.display_progress) * (1.0 - (-dt * 12.0_f32).exp());
            if (raw_p - job.display_progress).abs() > 0.002 {
                ctx.request_repaint();
            }

            let finished = job.result.lock().ok().and_then(|mut r| r.take());
            if let Some(res) = finished {
                modal.download = None;
                match res {
                    Ok(staged_path) => {
                        modal.staged_path = Some(staged_path);
                        modal.done_start = Some(ctx.input(|i| i.time));
                        ctx.request_repaint();
                    }
                    Err(e) => modal.error = Some(e),
                }
            } else {
                ctx.request_repaint();
            }
        }

        let finish_anim = modal
            .done_start
            .map(|t0| eval_progress_close_anim(ctx, t0));
        if let Some(anim) = finish_anim {
            if anim.finished {
                if let Some(staged_path) = modal.staged_path.take() {
                    self.config.save();
                    self.manager.shutdown_all();
                    match apply_staged_update_and_relaunch(&staged_path) {
                        Ok(()) => std::process::exit(0),
                        Err(e) => {
                            modal.done_start = None;
                            modal.error = Some(e);
                        }
                    }
                }
            }
        }

        let screen = ctx.screen_rect();
        let fade_alpha = modal_fade_alpha(ctx, modal.fade_start)
            * finish_anim.map(|a| a.window_alpha).unwrap_or(1.0);

        let card_w = 296.0_f32;
        let card_h = 114.0_f32;
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

        egui::Area::new(egui::Id::new("update_required_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(16.0))
                    .show(ui, |ui| {
                        let inner_w = card_w - 32.0;
                        let inner_h = card_h - 32.0;
                        let (content_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, inner_h), Sense::hover());

                        let top_y = content_rect.top() + 10.0;
                        draw_git_branch_icon(
                            ui.painter(),
                            Pos2::new(content_rect.left() + 10.0, top_y),
                            TEXT_PRIMARY,
                        );

                        let text_x = content_rect.left() + 28.0;
                        ui.painter().text(
                            Pos2::new(text_x, top_y),
                            Align2::LEFT_CENTER,
                            "Доступна новая версия",
                            font_inter(14.5),
                            TEXT_PRIMARY,
                        );

                        let ver_font = font_inter(13.0);
                        let ver_str = truncate_text(
                            ui,
                            &modal.info.tag,
                            &ver_font,
                            (inner_w - 30.0).max(80.0),
                        );
                        ui.painter().text(
                            Pos2::new(text_x, content_rect.top() + 29.0),
                            Align2::LEFT_CENTER,
                            ver_str,
                            ver_font,
                            Color32::from_rgb(190, 190, 190),
                        );

                        if let Some(ref err) = modal.error {
                            let err_font = font_inter(10.5);
                            let err_str = truncate_text(
                                ui,
                                err,
                                &err_font,
                                (inner_w - 30.0).max(80.0),
                            );
                            ui.painter().text(
                                Pos2::new(text_x, content_rect.top() + 47.0),
                                Align2::LEFT_CENTER,
                                err_str,
                                err_font,
                                ACCENT_DANGER,
                            );
                        }

                        let btn_w = 88.0_f32;
                        let btn_h = 24.0_f32;
                        let btn_rect = Rect::from_min_size(
                            Pos2::new(content_rect.right() - btn_w, content_rect.bottom() - btn_h),
                            Vec2::new(btn_w, btn_h),
                        );

                        if let Some(anim) = finish_anim {
                            paint_progress_finish_pill(ui.painter(), btn_rect, 6.0, anim);
                        } else if let Some(ref job) = modal.download {
                            ui.painter().rect_filled(
                                btn_rect,
                                Rounding::same(6.0),
                                Color32::from_rgb(21, 21, 21),
                            );
                            let fill_w = btn_rect.width() * job.display_progress.clamp(0.0, 1.0);
                            if fill_w > 0.5 {
                                let clip = Rect::from_min_size(
                                    btn_rect.min,
                                    Vec2::new(fill_w, btn_rect.height()),
                                );
                                ui.painter().with_clip_rect(clip).rect_filled(
                                    btn_rect,
                                    Rounding::same(6.0),
                                    Color32::from_rgb(240, 240, 240),
                                );
                            }
                        } else if draw_light_pill_button(
                            ui,
                            ctx,
                            btn_rect,
                            ui.id().with("update_now_btn"),
                            "обновить",
                        ) {
                            start_download = true;
                        }
                    });
            });

        if start_download && modal.download.is_none() && modal.done_start.is_none() {
            let progress = Arc::new(Mutex::new(0.0_f32));
            let result: Arc<Mutex<Option<Result<PathBuf, String>>>> = Arc::new(Mutex::new(None));
            let prog_bg = Arc::clone(&progress);
            let res_bg = Arc::clone(&result);
            let ctx_bg = ctx.clone();
            let url = modal.info.download_url.clone();

            thread::spawn(move || {
                let res = download_update_binary(&url, |p| {
                    if let Ok(mut g) = prog_bg.lock() {
                        *g = p;
                    }
                    ctx_bg.request_repaint();
                });
                if let Ok(mut r) = res_bg.lock() {
                    *r = Some(res);
                }
                ctx_bg.request_repaint();
            });

            modal.error = None;
            modal.download = Some(PathDownloadJob {
                progress,
                result,
                display_progress: 0.0,
            });
        }

        self.update_modal = Some(modal);
    }

    pub(super) fn draw_core_info_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.core_info_modal.take() else {
            return;
        };

        let (fade_alpha, closed_done) =
            modal_visibility_alpha(ctx, modal.fade_start, modal.closing_start);
        if closed_done {
            return;
        }
        let is_closing = modal.closing_start.is_some();

        let mut request_close = false;
        let mut open_library = false;
        let screen = ctx.screen_rect();
        let modal_core_icon_tex = self.get_or_load_core_icon_tex(ctx, modal.info.core);

        let card_w = 276.0_f32;
        let card_h = 108.0_f32;
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

        egui::Area::new(egui::Id::new("core_info_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(16.0))
                    .show(ui, |ui| {
                        let inner_w = card_w - 32.0;
                        let inner_h = card_h - 32.0;
                        let (content_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, inner_h), Sense::hover());

                        draw_server_core_icon(
                            ui,
                            Pos2::new(content_rect.left() + 10.0, content_rect.top() + 10.0),
                            modal.info.core,
                            modal_core_icon_tex.as_ref(),
                            TEXT_PRIMARY,
                        );

                        let text_x = content_rect.left() + 28.0;
                        ui.painter().text(
                            Pos2::new(text_x, content_rect.top() + 10.0),
                            Align2::LEFT_CENTER,
                            modal.info.core.display_name(),
                            font_inter(14.5),
                            TEXT_PRIMARY,
                        );

                        let sub_font = font_inter(13.0);
                        let sub_str = truncate_text(
                            ui,
                            &modal.info.subtitle(),
                            &sub_font,
                            (inner_w - 32.0).max(80.0),
                        );
                        ui.painter().text(
                            Pos2::new(text_x, content_rect.top() + 29.0),
                            Align2::LEFT_CENTER,
                            sub_str,
                            sub_font,
                            Color32::from_rgb(190, 190, 190),
                        );

                        let ok_w = 54.0_f32;
                        let ok_h = 23.0_f32;
                        let ok_rect = Rect::from_min_size(
                            Pos2::new(content_rect.right() - ok_w, content_rect.bottom() - ok_h),
                            Vec2::new(ok_w, ok_h),
                        );

                        let swap_sz = 24.0_f32;
                        let swap_rect = Rect::from_center_size(
                            Pos2::new(ok_rect.left() - 10.0 - swap_sz * 0.5, ok_rect.center().y),
                            Vec2::new(swap_sz, ok_h),
                        );
                        let swap_resp = ui.interact(
                            swap_rect,
                            ui.id().with("core_info_swap_btn"),
                            if is_closing {
                                Sense::hover()
                            } else {
                                Sense::click()
                            },
                        );
                        if !is_closing {
                            handle_icon_ripple(
                                ui.painter(),
                                ctx,
                                ui.id().with("core_info_swap_ripple"),
                                swap_rect,
                                6.0,
                                &swap_resp,
                            );
                        }
                        draw_swap_arrows_icon(
                            ui.painter(),
                            swap_rect.center(),
                            if !is_closing && swap_resp.hovered() {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(225, 225, 225)
                            },
                        );
                        if !is_closing && swap_resp.hovered() {
                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if !is_closing && swap_resp.clicked() {
                            open_library = true;
                        }

                        if !is_closing
                            && draw_light_pill_button(
                                ui,
                                ctx,
                                ok_rect,
                                ui.id().with("core_info_ok_btn"),
                                "OK",
                            )
                        {
                            request_close = true;
                        } else if is_closing {
                            ui.painter().rect_filled(
                                ok_rect,
                                Rounding::same(6.0),
                                Color32::from_rgb(220, 220, 220),
                            );
                            ui.painter().text(
                                ok_rect.center(),
                                Align2::CENTER_CENTER,
                                "OK",
                                super::theme::font_montserrat(11.5),
                                Color32::from_rgb(12, 12, 12),
                            );
                        }
                    });
            });

        let is_topmost = self.core_library_modal.is_none() && self.java_modal.is_none();
        if !is_closing
            && is_topmost
            && (ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter))
                || clicked_outside_rect(ctx, card_rect, modal.fade_start))
        {
            request_close = true;
        }

        if open_library {
            let now = ctx.input(|i| i.time);
            self.core_library_modal = Some(CoreLibraryModal::new(
                modal.server_id.clone(),
                modal.server_folder.clone(),
                now,
            ));
            modal.closing_start = Some(now);
            self.core_info_modal = Some(modal);
            ctx.request_repaint();
        } else if request_close {
            modal.closing_start = Some(ctx.input(|i| i.time));
            self.core_info_modal = Some(modal);
            ctx.request_repaint();
        } else {
            self.core_info_modal = Some(modal);
        }
    }

    pub(super) fn draw_java_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.java_modal.take() else {
            return;
        };

        let mut close_modal = false;
        let mut start_download = false;

        if let Some(ref mut job) = modal.download {
            let raw_p = job.progress.lock().map(|p| *p).unwrap_or(0.0);
            let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
            job.display_progress +=
                (raw_p - job.display_progress) * (1.0 - (-dt * 12.0_f32).exp());
            if (raw_p - job.display_progress).abs() > 0.002 {
                ctx.request_repaint();
            }

            let finished = job.result.lock().ok().and_then(|mut r| r.take());
            if let Some(res) = finished {
                modal.download = None;
                match res {
                    Ok(java_exe) => {
                        let java_str = java_exe.to_string_lossy().to_string();
                        if let Some(sid) = modal.issue.server_id() {
                            if let Some(srv) = self.config.servers.iter_mut().find(|s| s.id == sid)
                            {
                                srv.java_path = java_str.clone();
                            }
                            self.config.save();
                        }
                        if let Some(ref mut draft) = self.server_modal {
                            draft.java_path_override = Some(java_str);
                        }
                        modal.error = None;
                        modal.done_start = Some(ctx.input(|i| i.time));
                        ctx.request_repaint();
                    }
                    Err(e) => modal.error = Some(e),
                }
            } else {
                ctx.request_repaint();
            }
        }

        let (vis_alpha, close_done) =
            modal_visibility_alpha(ctx, modal.fade_start, modal.closing_start);
        if close_done {
            return;
        }

        let finish_anim = modal
            .done_start
            .map(|t0| eval_progress_close_anim(ctx, t0));
        if let Some(anim) = finish_anim {
            if anim.finished {
                let now = ctx.input(|i| i.time);
                if let Some(ref mut draft) = self.server_modal {
                    draft.fade_start = now - 1.0;
                }
                if let Some(ref mut lib) = self.core_library_modal {
                    lib.window_fade_start = now - 1.0;
                }
                ctx.request_repaint();
                return;
            }
        }

        let is_closing = modal.closing_start.is_some();
        let is_busy = modal.download.is_some() || modal.done_start.is_some() || is_closing;
        let screen = ctx.screen_rect();
        let fade_alpha = vis_alpha * finish_anim.map(|a| a.window_alpha).unwrap_or(1.0);

        let card_w = 342.0_f32;
        let card_h = 118.0_f32;
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

        let (title, subtitle, action_label) = match modal.issue {
            JavaIssue::Missing { recommended, .. } => (
                "У вас не установлена Java",
                format!("Установить Java {}", recommended),
                "скачать",
            ),
            JavaIssue::Outdated { required, .. } => (
                "У вас устаревшая Java",
                format!("Требуется Java {} или новее", required),
                "скачать",
            ),
            JavaIssue::TooNew { recommended, .. } => (
                "Слишком новая версия Java",
                format!("Замените на Java {} для этой версии", recommended),
                "заменить",
            ),
            JavaIssue::Arch32Bit { recommended, .. } => (
                "Установлена 32-битная Java",
                format!("Для >1 ГБ ОЗУ нужна 64-битная Java {}", recommended),
                "скачать",
            ),
        };

        egui::Area::new(egui::Id::new("java_missing_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Debug)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(16.0))
                    .show(ui, |ui| {
                        let inner_w = card_w - 32.0;
                        let inner_h = card_h - 32.0;
                        let (content_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, inner_h), Sense::hover());

                        let top_y = content_rect.top() + 10.0;
                        draw_exclamation_circle_icon(
                            ui.painter(),
                            Pos2::new(content_rect.left() + 10.0, top_y),
                            TEXT_PRIMARY,
                        );
                        let text_x = content_rect.left() + 28.0;
                        ui.painter().text(
                            Pos2::new(text_x, top_y),
                            Align2::LEFT_CENTER,
                            title,
                            font_inter(14.5),
                            TEXT_PRIMARY,
                        );
                        ui.painter().text(
                            Pos2::new(text_x, top_y + 19.0),
                            Align2::LEFT_CENTER,
                            subtitle,
                            font_inter(12.5),
                            Color32::from_rgb(175, 175, 175),
                        );

                        if let Some(ref err) = modal.error {
                            let err_font = font_inter(10.5);
                            let err_str = truncate_text(
                                ui,
                                err,
                                &err_font,
                                (inner_w - 30.0).max(80.0),
                            );
                            ui.painter().text(
                                Pos2::new(text_x, top_y + 36.0),
                                Align2::LEFT_CENTER,
                                err_str,
                                err_font,
                                ACCENT_DANGER,
                            );
                        }

                        let btn_h = 24.0_f32;
                        let ok_w = 50.0_f32;
                        let dl_w = 82.0_f32;
                        let ok_rect = Rect::from_min_size(
                            Pos2::new(content_rect.right() - ok_w, content_rect.bottom() - btn_h),
                            Vec2::new(ok_w, btn_h),
                        );
                        let dl_rect = Rect::from_min_size(
                            Pos2::new(ok_rect.left() - 8.0 - dl_w, content_rect.bottom() - btn_h),
                            Vec2::new(dl_w, btn_h),
                        );
                        let progress_rect = Rect::from_min_max(dl_rect.min, ok_rect.max);

                        if let Some(anim) = finish_anim {
                            paint_progress_finish_pill(ui.painter(), progress_rect, 6.0, anim);
                        } else if let Some(ref job) = modal.download {
                            ui.painter().rect_filled(
                                progress_rect,
                                Rounding::same(6.0),
                                Color32::from_rgb(21, 21, 21),
                            );
                            let fill_w = (progress_rect.width()
                                * job.display_progress.clamp(0.0, 1.0))
                            .max(14.0)
                            .min(progress_rect.width());
                            let fill_rect = Rect::from_min_size(
                                progress_rect.min,
                                Vec2::new(fill_w, progress_rect.height()),
                            );
                            ui.painter().rect_filled(
                                fill_rect,
                                Rounding::same(6.0),
                                Color32::from_rgb(236, 236, 236),
                            );
                        } else if !is_closing {
                            if draw_light_pill_button(
                                ui,
                                ctx,
                                dl_rect,
                                ui.id().with("java_err_download_btn"),
                                action_label,
                            ) {
                                start_download = true;
                            }
                            if draw_light_pill_button(
                                ui,
                                ctx,
                                ok_rect,
                                ui.id().with("java_err_ok_btn"),
                                "ок",
                            ) {
                                close_modal = true;
                            }
                        } else {
                            for (r, lbl) in [(dl_rect, action_label), (ok_rect, "ок")] {
                                ui.painter().rect_filled(
                                    r,
                                    Rounding::same(6.0),
                                    Color32::from_rgb(220, 220, 220),
                                );
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    lbl,
                                    super::theme::font_montserrat(11.5),
                                    Color32::from_rgb(12, 12, 12),
                                );
                            }
                        }
                    });
            });

        if start_download && !is_busy {
            let progress = Arc::new(Mutex::new(0.0_f32));
            let result: Arc<Mutex<Option<Result<PathBuf, String>>>> = Arc::new(Mutex::new(None));
            let prog_bg = Arc::clone(&progress);
            let res_bg = Arc::clone(&result);
            let ctx_bg = ctx.clone();
            let target_ver = modal.issue.target_java_version();

            thread::spawn(move || {
                let res = download_java_runtime(target_ver, |p| {
                    if let Ok(mut g) = prog_bg.lock() {
                        *g = p;
                    }
                    ctx_bg.request_repaint();
                });
                if let Ok(mut r) = res_bg.lock() {
                    *r = Some(res);
                }
                ctx_bg.request_repaint();
            });

            modal.error = None;
            modal.download = Some(PathDownloadJob {
                progress,
                result,
                display_progress: 0.0,
            });
        }

        if !is_busy
            && (ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter))
                || clicked_outside_rect(ctx, card_rect, modal.fade_start))
        {
            close_modal = true;
        }

        if close_modal {
            modal.closing_start = Some(ctx.input(|i| i.time));
            self.java_modal = Some(modal);
            ctx.request_repaint();
        } else {
            self.java_modal = Some(modal);
        }
    }

    pub(super) fn draw_delete_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.delete_confirm_modal.take() else {
            return;
        };

        let (fade_alpha, close_done) =
            modal_visibility_alpha(ctx, modal.fade_start, modal.closing_start);
        if close_done {
            return;
        }
        let is_closing = modal.closing_start.is_some();

        let mut request_close = false;
        let mut choice: Option<bool> = None;
        let screen = ctx.screen_rect();

        let card_w = 324.0_f32;
        let card_h = 114.0_f32;
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));

        egui::Area::new(egui::Id::new("delete_confirm_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::same(16.0))
                    .show(ui, |ui| {
                        let inner_w = card_w - 32.0;
                        let inner_h = card_h - 32.0;
                        let (content_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, inner_h), Sense::hover());

                        let top_y = content_rect.top() + 12.0;
                        draw_exclamation_circle_icon(
                            ui.painter(),
                            Pos2::new(content_rect.left() + 10.0, top_y),
                            TEXT_PRIMARY,
                        );
                        ui.painter().text(
                            Pos2::new(content_rect.left() + 28.0, top_y),
                            Align2::LEFT_CENTER,
                            "Удалить корневую папку?",
                            font_inter(14.5),
                            TEXT_PRIMARY,
                        );

                        let btn_h = 24.0_f32;
                        let btn_w = 54.0_f32;
                        let no_rect = Rect::from_min_size(
                            Pos2::new(content_rect.right() - btn_w, content_rect.bottom() - btn_h),
                            Vec2::new(btn_w, btn_h),
                        );
                        let yes_rect = Rect::from_min_size(
                            Pos2::new(no_rect.left() - 8.0 - btn_w, content_rect.bottom() - btn_h),
                            Vec2::new(btn_w, btn_h),
                        );

                        if !is_closing {
                            if draw_light_pill_button(
                                ui,
                                ctx,
                                yes_rect,
                                ui.id().with("del_srv_yes_btn"),
                                "да",
                            ) {
                                choice = Some(true);
                                request_close = true;
                            }
                            if draw_light_pill_button(
                                ui,
                                ctx,
                                no_rect,
                                ui.id().with("del_srv_no_btn"),
                                "нет",
                            ) {
                                choice = Some(false);
                                request_close = true;
                            }
                        } else {
                            for (r, lbl) in [(yes_rect, "да"), (no_rect, "нет")] {
                                ui.painter().rect_filled(
                                    r,
                                    Rounding::same(6.0),
                                    Color32::from_rgb(220, 220, 220),
                                );
                                ui.painter().text(
                                    r.center(),
                                    Align2::CENTER_CENTER,
                                    lbl,
                                    super::theme::font_montserrat(11.5),
                                    Color32::from_rgb(12, 12, 12),
                                );
                            }
                        }
                    });
            });

        if !is_closing
            && (ctx.input(|i| i.key_pressed(Key::Escape))
                || clicked_outside_rect(ctx, card_rect, modal.fade_start))
        {
            request_close = true;
        }

        if let Some(delete_root) = choice {
            if delete_root {
                let removed_img = self
                    .config
                    .servers
                    .iter()
                    .find(|s| s.id == modal.server_id)
                    .and_then(|s| s.image_path.clone());
                self.manager
                    .stop_and_delete_folder(&modal.server_id, modal.folder.clone());
                self.config.servers.retain(|s| s.id != modal.server_id);
                self.core_cache.remove(&modal.server_id);
                self.command_history.remove(&modal.server_id);
                self.last_metrics_text.remove(&modal.server_id);
                if let Some(img) = removed_img {
                    let still_used = self
                        .config
                        .servers
                        .iter()
                        .any(|s| s.image_path.as_deref() == Some(img.as_str()));
                    if !still_used {
                        self.banner_cache.remove(&img);
                    }
                }
                if self.config.selected_id.as_deref() == Some(modal.server_id.as_str()) {
                    self.config.selected_id = self.config.servers.first().map(|s| s.id.clone());
                }
                self.config.save();
            } else {
                self.delete_server(&modal.server_id);
            }
        }

        if request_close {
            modal.closing_start = Some(ctx.input(|i| i.time));
            self.delete_confirm_modal = Some(modal);
            ctx.request_repaint();
        } else {
            self.delete_confirm_modal = Some(modal);
        }
    }

    pub(super) fn draw_intro_splash(&mut self, ctx: &egui::Context) {
        if self.intro_done {
            return;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.intro_start.get_or_insert(now);
        let elapsed = ((now - start) as f32).max(0.0);
        const INTRO_TOTAL: f32 = 1.60;

        if elapsed >= INTRO_TOTAL {
            self.intro_done = true;
            ctx.request_repaint();
            return;
        }

        ctx.request_repaint();

        let bg_alpha = if elapsed < 1.12 {
            1.0
        } else {
            1.0 - ease_out_cubic(((elapsed - 1.12) / (INTRO_TOTAL - 1.12)).clamp(0.0, 1.0))
        };

        let title_in = ease_out_cubic(((elapsed - 0.05) / 0.37).clamp(0.0, 1.0));
        let title_out = if elapsed < 0.92 {
            1.0
        } else {
            1.0 - ease_out_cubic(((elapsed - 0.92) / 0.28).clamp(0.0, 1.0))
        };
        let title_alpha = (title_in * title_out).clamp(0.0, 1.0);
        let title_y_offset = lerp_f32(8.0, 0.0, title_in);

        let beta_in = ease_out_cubic(((elapsed - 0.16) / 0.36).clamp(0.0, 1.0));
        let beta_alpha = (beta_in * title_out).clamp(0.0, 1.0);

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("localy_intro_splash"))
            .fixed_pos(screen.min)
            .order(egui::Order::Debug)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    Rounding::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, (255.0 * bg_alpha) as u8),
                );
                if title_alpha > 0.01 {
                    ui.painter().text(
                        Pos2::new(rect.center().x, rect.center().y - 6.0 + title_y_offset),
                        Align2::CENTER_CENTER,
                        "localy",
                        font_unbounded(32.0),
                        Color32::from_rgba_unmultiplied(242, 242, 242, (255.0 * title_alpha) as u8),
                    );
                }
                if beta_alpha > 0.01 {
                    ui.painter().text(
                        Pos2::new(
                            rect.center().x,
                            rect.center().y + 24.0 + title_y_offset * 0.5,
                        ),
                        Align2::CENTER_CENTER,
                        "beta",
                        font_inter(12.0),
                        Color32::from_rgba_unmultiplied(54, 54, 54, (255.0 * beta_alpha) as u8),
                    );
                }
            });
    }
}
