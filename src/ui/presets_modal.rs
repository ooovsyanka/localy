use super::icons::{
    draw_check_icon, draw_copy_icon, draw_dashed_rounded_rect, draw_eye_icon, draw_pencil_icon,
    draw_plus_icon, draw_trash_icon,
};
use super::ripple::{handle_icon_ripple, handle_ripple, paint_ripples_for, trigger_ripple};
use super::theme::{
    clicked_outside_rect, ease_out_cubic, font_inter, font_unbounded_bold, lerp_f32,
    modal_visibility_alpha, ACCENT_DANGER, TEXT_PRIMARY,
};
use super::widgets::{
    draw_back_pill, draw_custom_scrollbar, draw_floating_input, truncate_text,
    wrap_and_truncate_lines,
};
use super::LocalyApp;
use crate::config::{clamp_ram_args, ArgPreset};
use eframe::egui::{
    self, scroll_area::ScrollBarVisibility, Align, Align2, Color32, CursorIcon, Frame, Key, Layout,
    Margin, Pos2, Rect, Rounding, ScrollArea, Sense, Stroke, Vec2,
};

pub const SYSTEM_PRESETS: [(&str, &str); 3] = [
    (
        "Standart",
        "-XX:+UseG1GC -XX:MaxGCPauseMillis=100 -XX:+UnlockExperimentalVMOptions",
    ),
    ("Economy", "-Xms512M -Xmx2G -XX:+UseSerialGC"),
    (
        "Performance",
        "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20",
    ),
];

const PRESET_SLIDE_DURATION: f32 = 0.24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RamUnit {
    G,
    Mb,
}

impl RamUnit {
    pub fn display_suffix(self) -> &'static str {
        match self {
            RamUnit::G => "G",
            RamUnit::Mb => "MB",
        }
    }

    pub fn save_suffix(self) -> &'static str {
        match self {
            RamUnit::G => "G",
            RamUnit::Mb => "M",
        }
    }

    pub fn to_mb(self, val: u32) -> u32 {
        match self {
            RamUnit::G => val.saturating_mul(1024),
            RamUnit::Mb => val,
        }
    }

    pub fn max_digits(self) -> usize {
        match self {
            RamUnit::G => 3,
            RamUnit::Mb => 5,
        }
    }
}

pub fn parse_ram_token(s: &str) -> Option<(String, RamUnit)> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    let upper = trimmed.to_uppercase();
    let unit = if upper.ends_with("MB") || upper.ends_with('M') {
        RamUnit::Mb
    } else {
        RamUnit::G
    };
    Some((digits, unit))
}

pub fn parse_ram_from_args(args: &str) -> (Option<(String, RamUnit)>, Option<(String, RamUnit)>) {
    let mut min_ram = None;
    let mut max_ram = None;
    for token in args.split_whitespace() {
        let lower = token.to_lowercase();
        if let Some(rest) = lower.strip_prefix("-xms") {
            if let Some(parsed) = parse_ram_token(rest) {
                min_ram = Some(parsed);
            }
        } else if let Some(rest) = lower.strip_prefix("-xmx") {
            if let Some(parsed) = parse_ram_token(rest) {
                max_ram = Some(parsed);
            }
        }
    }
    (min_ram, max_ram)
}

pub fn find_matching_preset_key(args: &str, custom_presets: &[ArgPreset]) -> Option<String> {
    let trimmed = args.trim();
    if trimmed.is_empty() {
        return None;
    }
    for (idx, (_, sys_args)) in SYSTEM_PRESETS.iter().enumerate() {
        if sys_args.trim() == trimmed {
            return Some(format!("sys:{}", idx));
        }
    }
    for preset in custom_presets {
        if preset.args.trim() == trimmed {
            return Some(format!("user:{}", preset.id));
        }
    }
    None
}

pub fn resolve_preset_args_by_key(key: &str, custom_presets: &[ArgPreset]) -> Option<String> {
    if let Some(idx_str) = key.strip_prefix("sys:") {
        let idx = idx_str.parse::<usize>().ok()?;
        return SYSTEM_PRESETS.get(idx).map(|(_, args)| (*args).to_string());
    }
    if let Some(id) = key.strip_prefix("user:") {
        return custom_presets
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.args.clone());
    }
    None
}

struct PresetEditorDraft {
    editing_preset_id: Option<String>,
    name: String,
    args: String,
    orig_name: String,
    orig_args: String,
    just_opened: bool,
    fade_start: f64,
    closing_start: Option<f64>,
}

impl PresetEditorDraft {
    fn new_empty(now: f64) -> Self {
        Self {
            editing_preset_id: None,
            name: String::new(),
            args: String::new(),
            orig_name: String::new(),
            orig_args: String::new(),
            just_opened: true,
            fade_start: now,
            closing_start: None,
        }
    }

    fn from_existing(preset: &ArgPreset, now: f64) -> Self {
        Self {
            editing_preset_id: Some(preset.id.clone()),
            name: preset.name.clone(),
            args: preset.args.clone(),
            orig_name: preset.name.clone(),
            orig_args: preset.args.clone(),
            just_opened: true,
            fade_start: now,
            closing_start: None,
        }
    }

    fn has_unsaved_changes(&self) -> bool {
        self.name != self.orig_name || self.args != self.orig_args
    }
}

pub struct PresetsModalState {
    hide_system: bool,
    slide_offset_from: f32,
    slide_start_time: f64,
    scroll_offset_y: f32,
    selected_preset_key: Option<String>,
    initial_preset_key: Option<String>,
    pub fade_start: f64,
    pub closing_start: Option<f64>,
    editor: Option<PresetEditorDraft>,
}

impl PresetsModalState {
    pub fn new(selected_preset_key: Option<String>, now: f64) -> Self {
        Self {
            hide_system: false,
            slide_offset_from: 0.0,
            slide_start_time: -10.0,
            scroll_offset_y: 0.0,
            initial_preset_key: selected_preset_key.clone(),
            selected_preset_key,
            fade_start: now,
            closing_start: None,
            editor: None,
        }
    }

    pub fn current_alpha(&self, ctx: &egui::Context) -> f32 {
        modal_visibility_alpha(ctx, self.fade_start, self.closing_start).0
    }

    fn current_user_slide_y(&self, ctx: &egui::Context) -> f32 {
        if self.slide_offset_from.abs() < 0.01 {
            return 0.0;
        }
        let now = ctx.input(|i| i.time);
        let elapsed = ((now - self.slide_start_time) as f32).max(0.0);
        if elapsed >= PRESET_SLIDE_DURATION {
            return 0.0;
        }
        let t = (elapsed / PRESET_SLIDE_DURATION).clamp(0.0, 1.0);
        ctx.request_repaint();
        lerp_f32(self.slide_offset_from, 0.0, ease_out_cubic(t))
    }
}

impl LocalyApp {
    pub(super) fn draw_presets_modal(&mut self, ctx: &egui::Context) {
        let Some(mut state) = self.presets_modal.take() else {
            return;
        };

        let (fade_alpha, close_done) =
            modal_visibility_alpha(ctx, state.fade_start, state.closing_start);
        if close_done {
            if let Some(ref mut srv_draft) = self.server_modal {
                srv_draft.fade_start = ctx.input(|i| i.time) - 1.0;
            }
            ctx.request_repaint();
            return;
        }
        let is_closing = state.closing_start.is_some();

        let mut request_close = false;
        let mut confirm_apply = false;
        let mut delete_preset_id: Option<String> = None;

        let screen = ctx.screen_rect();

        let modal_w = (screen.width() * 0.64)
            .clamp(580.0, 820.0)
            .min((screen.width() - 48.0).max(520.0));
        let modal_h = (screen.height() * 0.58)
            .clamp(400.0, 486.0)
            .min((screen.height() - 56.0).max(350.0));
        let presets_card_rect = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));

        let editor_open = state.editor.is_some();
        let grid_gap = 12.0_f32;
        let card_h = 108.0_f32;
        let row_stride = card_h + grid_gap;
        let custom_presets = self.config.presets.clone();

        egui::Area::new(egui::Id::new("presets_modal_card"))
            .fixed_pos(presets_card_rect.min)
            .default_size(presets_card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(presets_card_rect.size());
                ui.set_max_size(presets_card_rect.size());

                let pad = 18.0_f32;
                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(pad))
                    .show(ui, |ui| {
                        let inner_w = modal_w - pad * 2.0;
                        let inner_h = modal_h - pad * 2.0;
                        let sb_col_w = 12.0_f32;
                        let content_w = (inner_w - sb_col_w).max(200.0);
                        let bottom_bar_h = 28.0_f32;
                        let bottom_gap = 10.0_f32;
                        let main_area_h = (inner_h - bottom_bar_h - bottom_gap).max(160.0);

                        let mut content_h = main_area_h;
                        let mut viewport_h = main_area_h;
                        let mut scroll_y = state.scroll_offset_y;

                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_w, inner_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                ui.horizontal_top(|ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(main_area_h);
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                                    ui.allocate_ui_with_layout(
                                        Vec2::new(content_w, main_area_h),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                                            let top_h = 28.0_f32;
                                            let (top_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(content_w, top_h),
                                                Sense::hover(),
                                            );

                                            let back_rect = Rect::from_min_size(
                                                top_rect.min,
                                                Vec2::new(46.0, top_h),
                                            );
                                            if draw_back_pill(
                                                ui,
                                                ctx,
                                                back_rect,
                                                ui.id().with("presets_back_btn"),
                                                !editor_open && !is_closing,
                                            ) {
                                                request_close = true;
                                            }

                                            let eye_rect = Rect::from_center_size(
                                                Pos2::new(
                                                    back_rect.right() + 22.0,
                                                    top_rect.center().y,
                                                ),
                                                Vec2::new(28.0, 28.0),
                                            );
                                            let eye_resp = ui.interact(
                                                eye_rect,
                                                ui.id().with("presets_eye_btn"),
                                                if editor_open {
                                                    Sense::hover()
                                                } else {
                                                    Sense::click()
                                                },
                                            );
                                            if !editor_open {
                                                handle_icon_ripple(
                                                    ui.painter(),
                                                    ctx,
                                                    ui.id().with("presets_eye_ripple"),
                                                    eye_rect,
                                                    6.0,
                                                    &eye_resp,
                                                );
                                            }
                                            let eye_color = if !editor_open && eye_resp.hovered() {
                                                Color32::WHITE
                                            } else if state.hide_system {
                                                Color32::from_rgb(130, 130, 130)
                                            } else {
                                                Color32::from_rgb(218, 218, 218)
                                            };
                                            draw_eye_icon(
                                                ui.painter(),
                                                eye_rect.center(),
                                                state.hide_system,
                                                eye_color,
                                            );
                                            if !editor_open && eye_resp.hovered() {
                                                ctx.set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            if !editor_open && eye_resp.clicked() {
                                                state.hide_system = !state.hide_system;
                                                state.slide_start_time = ctx.input(|i| i.time);
                                                state.slide_offset_from = if state.hide_system {
                                                    row_stride
                                                } else {
                                                    -row_stride
                                                };
                                                ctx.request_repaint();
                                            }

                                            let user_slide_y = state.current_user_slide_y(ctx);

                                            ui.add_space(16.0);

                                            let grid_view_h =
                                                (main_area_h - top_h - 16.0).max(120.0);
                                            let grid_w = (content_w - 10.0).max(200.0);
                                            let col_w = (grid_w - grid_gap * 2.0) / 3.0;

                                            let scroll_out = ScrollArea::vertical()
                                                .id_salt("presets_grid_scroll")
                                                .scroll_bar_visibility(
                                                    ScrollBarVisibility::AlwaysHidden,
                                                )
                                                .drag_to_scroll(false)
                                                .auto_shrink([false, false])
                                                .max_height(grid_view_h)
                                                .vertical_scroll_offset(scroll_y)
                                                .show(ui, |ui| {
                                                    let sys_rows =
                                                        if state.hide_system { 0 } else { 1 };
                                                    let user_rows =
                                                        (custom_presets.len() + 1).div_ceil(3);
                                                    let total_rows = (sys_rows + user_rows).max(1);
                                                    let total_grid_h = (total_rows as f32) * card_h
                                                        + ((total_rows.saturating_sub(1)) as f32)
                                                            * grid_gap;

                                                    let (grid_rect, _) = ui.allocate_exact_size(
                                                        Vec2::new(
                                                            grid_w,
                                                            total_grid_h.max(grid_view_h),
                                                        ),
                                                        Sense::hover(),
                                                    );

                                                    if !state.hide_system {
                                                        for (idx, (name, args)) in
                                                            SYSTEM_PRESETS.iter().enumerate()
                                                        {
                                                            let key = format!("sys:{}", idx);
                                                            let is_selected = state
                                                                .selected_preset_key
                                                                .as_deref()
                                                                == Some(key.as_str());
                                                            let rect = Rect::from_min_size(
                                                                Pos2::new(
                                                                    grid_rect.left()
                                                                        + (idx as f32)
                                                                            * (col_w + grid_gap),
                                                                    grid_rect.top(),
                                                                ),
                                                                Vec2::new(col_w, card_h),
                                                            );
                                                            match draw_preset_card(
                                                                ui,
                                                                ctx,
                                                                ui.id().with(("sys_preset", idx)),
                                                                rect,
                                                                name,
                                                                args,
                                                                false,
                                                                is_selected,
                                                                !editor_open,
                                                            ) {
                                                                PresetCardAction::Select => {
                                                                    state.selected_preset_key =
                                                                        Some(key);
                                                                }
                                                                PresetCardAction::Copy => {
                                                                    ctx.copy_text(
                                                                        (*args).to_string(),
                                                                    );
                                                                }
                                                                _ => {}
                                                            }
                                                        }
                                                    }

                                                    let user_base_y = grid_rect.top()
                                                        + (sys_rows as f32) * row_stride
                                                        + user_slide_y;

                                                    for (idx, preset) in
                                                        custom_presets.iter().enumerate()
                                                    {
                                                        let key = format!("user:{}", preset.id);
                                                        let is_selected = state
                                                            .selected_preset_key
                                                            .as_deref()
                                                            == Some(key.as_str());
                                                        let col = idx % 3;
                                                        let row = idx / 3;
                                                        let rect = Rect::from_min_size(
                                                            Pos2::new(
                                                                grid_rect.left()
                                                                    + (col as f32)
                                                                        * (col_w + grid_gap),
                                                                user_base_y
                                                                    + (row as f32) * row_stride,
                                                            ),
                                                            Vec2::new(col_w, card_h),
                                                        );

                                                        match draw_preset_card(
                                                            ui,
                                                            ctx,
                                                            ui.id()
                                                                .with(("user_preset", &preset.id)),
                                                            rect,
                                                            &preset.name,
                                                            &preset.args,
                                                            true,
                                                            is_selected,
                                                            !editor_open,
                                                        ) {
                                                            PresetCardAction::Select => {
                                                                state.selected_preset_key =
                                                                    Some(key);
                                                            }
                                                            PresetCardAction::Copy => {
                                                                ctx.copy_text(preset.args.clone());
                                                            }
                                                            PresetCardAction::Edit => {
                                                                let now = ctx.input(|i| i.time);
                                                                state.editor = Some(
                                                                    PresetEditorDraft::from_existing(
                                                                        preset, now,
                                                                    ),
                                                                );
                                                            }
                                                            PresetCardAction::Delete => {
                                                                if state
                                                                    .selected_preset_key
                                                                    .as_deref()
                                                                    == Some(key.as_str())
                                                                {
                                                                    state.selected_preset_key =
                                                                        None;
                                                                }
                                                                delete_preset_id =
                                                                    Some(preset.id.clone());
                                                            }
                                                            PresetCardAction::None => {}
                                                        }
                                                    }

                                                    let plus_idx = custom_presets.len();
                                                    let plus_rect = Rect::from_min_size(
                                                        Pos2::new(
                                                            grid_rect.left()
                                                                + ((plus_idx % 3) as f32)
                                                                    * (col_w + grid_gap),
                                                            user_base_y
                                                                + ((plus_idx / 3) as f32)
                                                                    * row_stride,
                                                        ),
                                                        Vec2::new(col_w, card_h),
                                                    );
                                                    let plus_resp = ui.interact(
                                                        plus_rect,
                                                        ui.id().with("presets_add_tile"),
                                                        if editor_open {
                                                            Sense::hover()
                                                        } else {
                                                            Sense::click()
                                                        },
                                                    );
                                                    ui.painter().rect_filled(
                                                        plus_rect,
                                                        Rounding::same(10.0),
                                                        if !editor_open && plus_resp.hovered() {
                                                            Color32::from_rgb(13, 13, 13)
                                                        } else {
                                                            Color32::from_rgb(8, 8, 8)
                                                        },
                                                    );
                                                    draw_dashed_rounded_rect(
                                                        ui.painter(),
                                                        plus_rect,
                                                        10.0,
                                                        Stroke::new(
                                                            1.0_f32,
                                                            if !editor_open && plus_resp.hovered() {
                                                                Color32::from_rgb(95, 95, 95)
                                                            } else {
                                                                Color32::from_rgb(64, 64, 64)
                                                            },
                                                        ),
                                                        4.0,
                                                        3.0,
                                                    );
                                                    draw_plus_icon(
                                                        ui.painter(),
                                                        plus_rect.center(),
                                                        6.0,
                                                        1.6,
                                                        if !editor_open && plus_resp.hovered() {
                                                            Color32::WHITE
                                                        } else {
                                                            Color32::from_rgb(210, 210, 210)
                                                        },
                                                    );
                                                    if !editor_open && plus_resp.hovered() {
                                                        ctx.set_cursor_icon(
                                                            CursorIcon::PointingHand,
                                                        );
                                                    }
                                                    if !editor_open && plus_resp.clicked() {
                                                        let now = ctx.input(|i| i.time);
                                                        state.editor =
                                                            Some(PresetEditorDraft::new_empty(now));
                                                    }
                                                });

                                            content_h = scroll_out.content_size.y;
                                            viewport_h = scroll_out.inner_rect.height().max(1.0);
                                            scroll_y = scroll_out.state.offset.y;
                                        },
                                    );

                                    let (sb_rect, sb_resp) = ui.allocate_exact_size(
                                        Vec2::new(sb_col_w, main_area_h),
                                        if editor_open {
                                            Sense::hover()
                                        } else {
                                            Sense::click_and_drag()
                                        },
                                    );
                                    draw_custom_scrollbar(
                                        ui.painter(),
                                        sb_rect,
                                        &sb_resp,
                                        ctx,
                                        &mut scroll_y,
                                        content_h,
                                        viewport_h,
                                    );
                                    state.scroll_offset_y =
                                        scroll_y.clamp(0.0, (content_h - viewport_h).max(0.0));
                                });

                                ui.add_space(bottom_gap);

                                let (bottom_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, bottom_bar_h),
                                    Sense::hover(),
                                );
                                let has_selection = state.selected_preset_key.is_some();
                                let confirm_rect = Rect::from_center_size(
                                    Pos2::new(bottom_rect.right() - 14.0, bottom_rect.center().y),
                                    Vec2::new(30.0, 28.0),
                                );
                                let confirm_resp = ui.interact(
                                    confirm_rect,
                                    ui.id().with("presets_confirm_btn"),
                                    if !editor_open && has_selection {
                                        Sense::click()
                                    } else {
                                        Sense::hover()
                                    },
                                );
                                if !editor_open && has_selection {
                                    handle_ripple(
                                        ui.painter(),
                                        ctx,
                                        ui.id().with("presets_confirm_ripple"),
                                        confirm_rect,
                                        6.0,
                                        &confirm_resp,
                                        false,
                                    );
                                }
                                let check_color = if !has_selection {
                                    Color32::from_rgb(60, 60, 60)
                                } else if !editor_open && confirm_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(225, 225, 225)
                                };
                                draw_check_icon(ui.painter(), confirm_rect.center(), check_color);
                                if !editor_open && has_selection && confirm_resp.hovered() {
                                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if !editor_open && !is_closing && has_selection && confirm_resp.clicked() {
                                    confirm_apply = true;
                                    request_close = true;
                                }
                            },
                        );
                    });
            });

        if let Some(mut editor) = state.editor.take() {
            let (editor_fade, editor_closed_done) =
                modal_visibility_alpha(ctx, editor.fade_start, editor.closing_start);
            if !editor_closed_done {
                let is_ed_closing = editor.closing_start.is_some();
                let mut request_close_editor = false;
                let mut save_preset = false;

                let editor_w = 376.0_f32.min(presets_card_rect.width() - 32.0);
                let editor_h = 186.0_f32;
                let editor_rect = Rect::from_center_size(
                    presets_card_rect.center(),
                    Vec2::new(editor_w, editor_h),
                );

                egui::Area::new(egui::Id::new("preset_editor_dim_card"))
                    .fixed_pos(presets_card_rect.min)
                    .default_size(presets_card_rect.size())
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(presets_card_rect.size(), Sense::click());
                        ui.painter().rect_filled(
                            rect,
                            Rounding::same(14.0),
                            Color32::from_rgba_unmultiplied(0, 0, 0, (178.0 * editor_fade) as u8),
                        );
                    });

                let name_id = egui::Id::new("preset_editor_name_input");
                let args_id = egui::Id::new("preset_editor_args_input");

                egui::Area::new(egui::Id::new("preset_editor_popup"))
                    .fixed_pos(editor_rect.min)
                    .default_size(editor_rect.size())
                    .order(egui::Order::Debug)
                    .show(ctx, |ui| {
                        ui.multiply_opacity(editor_fade);
                        ui.set_min_size(editor_rect.size());
                        ui.set_max_size(editor_rect.size());

                        Frame::none()
                            .fill(Color32::from_rgb(9, 9, 9))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                let inner_w = editor_w - 32.0;
                                let inner_h = editor_h - 32.0;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(inner_w, inner_h),
                                    Layout::top_down(Align::LEFT),
                                    |ui| {
                                        ui.set_width(inner_w);
                                        ui.set_height(inner_h);
                                        ui.spacing_mut().item_spacing = Vec2::ZERO;

                                        draw_floating_input(
                                            ui,
                                            ctx,
                                            name_id,
                                            egui::Id::new("preset_name_float_anim"),
                                            "Название",
                                            &mut editor.name,
                                            inner_w,
                                        );

                                        ui.add_space(6.0);

                                        draw_floating_input(
                                            ui,
                                            ctx,
                                            args_id,
                                            egui::Id::new("preset_args_float_anim"),
                                            "Аргументы",
                                            &mut editor.args,
                                            inner_w,
                                        );

                                        ui.add_space(10.0);

                                        let (row_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(inner_w, 26.0),
                                            Sense::hover(),
                                        );
                                        let check_rect = Rect::from_center_size(
                                            Pos2::new(row_rect.right() - 12.0, row_rect.center().y),
                                            Vec2::new(28.0, 26.0),
                                        );
                                        let check_resp = ui.interact(
                                            check_rect,
                                            ui.id().with("preset_editor_save_btn"),
                                            if is_ed_closing {
                                                Sense::hover()
                                            } else {
                                                Sense::click()
                                            },
                                        );
                                        if !is_ed_closing {
                                            handle_icon_ripple(
                                                ui.painter(),
                                                ctx,
                                                ui.id().with("preset_editor_save_ripple"),
                                                check_rect,
                                                6.0,
                                                &check_resp,
                                            );
                                        }
                                        draw_check_icon(
                                            ui.painter(),
                                            check_rect.center(),
                                            if !is_ed_closing && check_resp.hovered() {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(225, 225, 225)
                                            },
                                        );
                                        if !is_ed_closing && check_resp.hovered() {
                                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if !is_ed_closing && check_resp.clicked() {
                                            save_preset = true;
                                            request_close_editor = true;
                                        }
                                    },
                                );
                            });
                    });

                if !is_ed_closing {
                    if editor.just_opened {
                        editor.just_opened = false;
                    } else {
                        let clicked_empty = !editor.has_unsaved_changes()
                            && clicked_outside_rect(ctx, editor_rect, editor.fade_start);
                        if clicked_empty || ctx.input(|i| i.key_pressed(Key::Escape)) {
                            request_close_editor = true;
                        }
                    }
                }

                if save_preset {
                    let trimmed_args = clamp_ram_args(&editor.args, self.system_ram_mb);
                    let trimmed_name = if editor.name.trim().is_empty() {
                        format!("Пресет {}", self.config.presets.len() + 1)
                    } else {
                        editor.name.trim().to_string()
                    };

                    if let Some(ref edit_id) = editor.editing_preset_id {
                        if let Some(existing) =
                            self.config.presets.iter_mut().find(|p| p.id == *edit_id)
                        {
                            existing.name = trimmed_name;
                            existing.args = trimmed_args;
                        }
                    } else {
                        self.config
                            .presets
                            .push(ArgPreset::new(trimmed_name, trimmed_args));
                    }
                    self.config.save();
                }

                if request_close_editor {
                    editor.closing_start = Some(ctx.input(|i| i.time));
                    ctx.request_repaint();
                }
                state.editor = Some(editor);
            }
        } else if !is_closing {
            let safe_outside = state.selected_preset_key == state.initial_preset_key
                && clicked_outside_rect(ctx, presets_card_rect, state.fade_start);
            if ctx.input(|i| i.key_pressed(Key::Escape)) || safe_outside {
                request_close = true;
            }
        }

        if let Some(del_id) = delete_preset_id {
            self.config.presets.retain(|p| p.id != del_id);
            self.config.save();
        }

        if confirm_apply {
            if let Some(ref key) = state.selected_preset_key {
                if let Some(args) = resolve_preset_args_by_key(key, &self.config.presets) {
                    if let Some(ref mut srv_draft) = self.server_modal {
                        srv_draft.apply_preset(Some(key.clone()), args);
                    }
                }
            }
        }

        if request_close && !is_closing {
            state.closing_start = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        }
        self.presets_modal = Some(state);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PresetCardAction {
    None,
    Select,
    Copy,
    Edit,
    Delete,
}

#[allow(clippy::too_many_arguments)]
fn draw_preset_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: egui::Id,
    rect: Rect,
    name: &str,
    args: &str,
    is_custom: bool,
    selected: bool,
    interactive: bool,
) -> PresetCardAction {
    let resp = ui.interact(
        rect,
        id,
        if interactive {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    let icon_sz = 22.0_f32;
    let icon_y = rect.bottom() - 16.0;
    let (trash_rect, copy_rect, edit_rect) = if is_custom {
        (
            Some(Rect::from_center_size(
                Pos2::new(rect.right() - 62.0, icon_y),
                Vec2::splat(icon_sz),
            )),
            Rect::from_center_size(Pos2::new(rect.right() - 39.0, icon_y), Vec2::splat(icon_sz)),
            Some(Rect::from_center_size(
                Pos2::new(rect.right() - 16.0, icon_y),
                Vec2::splat(icon_sz),
            )),
        )
    } else {
        (
            None,
            Rect::from_center_size(Pos2::new(rect.right() - 18.0, icon_y), Vec2::splat(icon_sz)),
            None,
        )
    };

    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
    let hover_trash = interactive
        && trash_rect
            .and_then(|r| pointer_pos.map(|p| r.contains(p)))
            .unwrap_or(false);
    let hover_copy = interactive
        && pointer_pos
            .map(|p| copy_rect.contains(p))
            .unwrap_or(false);
    let hover_edit = interactive
        && edit_rect
            .and_then(|r| pointer_pos.map(|p| r.contains(p)))
            .unwrap_or(false);
    let hovering_icon = hover_trash || hover_copy || hover_edit;

    let hovered_card =
        interactive && (resp.hovered() || resp.is_pointer_button_down_on()) && !hovering_icon;
    let bg = if selected {
        if hovered_card {
            Color32::from_rgb(38, 38, 38)
        } else {
            Color32::from_rgb(31, 31, 31)
        }
    } else if hovered_card {
        Color32::from_rgb(20, 20, 20)
    } else {
        Color32::from_rgb(14, 14, 14)
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), bg);

    let ripple_id = id.with("ripple");
    if interactive
        && resp.is_pointer_button_down_on()
        && ctx.input(|i| i.pointer.primary_pressed())
        && !hovering_icon
    {
        let origin = resp.interact_pointer_pos().unwrap_or(rect.center());
        trigger_ripple(ctx, ripple_id, origin, false);
    }
    paint_ripples_for(ui.painter(), ctx, ripple_id, rect, 10.0);

    let pad_x = 13.0_f32;
    let text_max_w = (rect.width() - pad_x * 2.0).max(40.0);
    let title_font = font_unbounded_bold(13.0);
    let display_title = truncate_text(ui, name, &title_font, text_max_w);
    ui.painter().text(
        Pos2::new(rect.left() + pad_x, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        display_title,
        title_font,
        TEXT_PRIMARY,
    );

    let body_font = font_inter(10.5);
    let body_color = Color32::from_rgb(112, 112, 112);
    let lines = wrap_and_truncate_lines(ui, args, &body_font, text_max_w, 3);
    for (i, line) in lines.iter().enumerate() {
        ui.painter().text(
            Pos2::new(rect.left() + pad_x, rect.top() + 36.0 + (i as f32) * 13.5),
            Align2::LEFT_CENTER,
            line,
            body_font.clone(),
            body_color,
        );
    }

    if let Some(tr) = trash_rect {
        draw_trash_icon(
            ui.painter(),
            tr.center(),
            if hover_trash {
                ACCENT_DANGER
            } else {
                Color32::from_rgb(190, 190, 190)
            },
        );
    }
    draw_copy_icon(
        ui.painter(),
        copy_rect.center(),
        if hover_copy {
            Color32::WHITE
        } else {
            Color32::from_rgb(190, 190, 190)
        },
    );
    if let Some(er) = edit_rect {
        draw_pencil_icon(
            ui.painter(),
            er.center(),
            5.0,
            if hover_edit {
                Color32::WHITE
            } else {
                Color32::from_rgb(190, 190, 190)
            },
            1.3,
        );
    }

    if interactive && resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }

    if interactive && resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if trash_rect.map(|r| r.contains(pos)).unwrap_or(false) {
                return PresetCardAction::Delete;
            }
            if copy_rect.contains(pos) {
                return PresetCardAction::Copy;
            }
            if edit_rect.map(|r| r.contains(pos)).unwrap_or(false) {
                return PresetCardAction::Edit;
            }
        }
        return PresetCardAction::Select;
    }

    PresetCardAction::None
}
