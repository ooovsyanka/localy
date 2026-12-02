use super::icons::{
    draw_box_icon, draw_check_icon, draw_check_icon_small, draw_core_type_icons_right,
    draw_download_tray_icon, draw_external_arrow_icon, draw_faded_vertical_line,
    draw_mod_arrows_icon, draw_plus_icon, draw_server_rack_icon,
};
use super::ripple::handle_ripple;
use super::theme::{
    ease_out_cubic, font_inter, font_unbounded, font_unbounded_bold, lerp_f32,
    modal_visibility_alpha, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::widgets::{
    draw_back_pill, draw_custom_scrollbar, eval_progress_close_anim, paint_progress_finish_pill,
    truncate_text,
};
use crate::cores::{
    catalog_entry, download_core_version, download_core_version_to_file, fetch_versions,
    open_url_in_browser, suggested_jar_filename, CoreBadge, CoreCatalogEntry, CoreKind,
    CoreVersionEntry, InstalledCoreResult, CORE_CATALOG,
};
use crate::java::{has_any_java, recommended_java_for_mc_version};
use eframe::egui::{
    self, scroll_area::ScrollBarVisibility, Align, Align2, Color32, ColorImage, CursorIcon, Event,
    Frame, Key, Layout, Margin, MouseWheelUnit, Pos2, Rect, RichText, Rounding, ScrollArea, Sense,
    TextEdit, TextureHandle, TextureOptions, Vec2,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

const CHECK_ANIM_TOTAL: f32 = 0.88;

#[derive(Debug, Clone)]
pub enum CoreLibraryOutcome {
    KeepOpen,
    BackToCaller,
    InstalledJar {
        server_id: String,
        jar_name: String,
        core_name: String,
        version: String,
        build: Option<String>,
    },
    SelectedForNewServer {
        kind: CoreKind,
        version: String,
        build: Option<String>,
        jar_name: String,
        staged_path: PathBuf,
    },
    NeedJava {
        server_id: Option<String>,
        recommended: u32,
    },
}

pub enum CoreLibraryMode {
    ReplaceExistingServer {
        server_id: String,
        server_folder: String,
    },
    SelectForNewServer {
        staging_dir: PathBuf,
        direct_to_installer: bool,
    },
}

#[derive(Clone, Copy)]
struct CardAnim {
    pos: Vec2,
    alpha: f32,
    initialized: bool,
}

struct DownloadJob {
    progress: Arc<Mutex<f32>>,
    result: Arc<Mutex<Option<Result<InstalledCoreResult, String>>>>,
    display_progress: f32,
}

struct CoreInstallerState {
    kind: CoreKind,
    search: String,
    last_search: String,
    versions: Vec<CoreVersionEntry>,
    loading: bool,
    fetch_error: Option<String>,
    fetch_rx: Option<Arc<Mutex<Option<Result<Vec<CoreVersionEntry>, String>>>>>,
    scroll_pos: f32,
    scroll_from: f32,
    scroll_target: f32,
    scroll_anim_start: f64,
    scroll_wheel_accum: f32,
    download: Option<DownloadJob>,
    download_error: Option<String>,
    install_done_start: Option<f64>,
    close_done_start: Option<f64>,
    pending_new_server_result: Option<CoreLibraryOutcome>,
    text_fade_val: f32,
}

impl CoreInstallerState {
    fn open(kind: CoreKind, ctx: &egui::Context) -> Self {
        let now = ctx.input(|i| i.time);
        let rx: Arc<Mutex<Option<Result<Vec<CoreVersionEntry>, String>>>> =
            Arc::new(Mutex::new(None));
        let rx_clone = Arc::clone(&rx);
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            let res = fetch_versions(kind);
            if let Ok(mut guard) = rx_clone.lock() {
                *guard = Some(res);
            }
            ctx_clone.request_repaint();
        });

        Self {
            kind,
            search: String::new(),
            last_search: String::new(),
            versions: Vec::new(),
            loading: true,
            fetch_error: None,
            fetch_rx: Some(rx),
            scroll_pos: 0.0,
            scroll_from: 0.0,
            scroll_target: 0.0,
            scroll_anim_start: now,
            scroll_wheel_accum: 0.0,
            download: None,
            download_error: None,
            install_done_start: None,
            close_done_start: None,
            pending_new_server_result: None,
            text_fade_val: 1.0,
        }
    }

    fn is_downloading(&self) -> bool {
        self.download.is_some()
    }

    fn set_scroll_target(&mut self, target: f32, ctx: &egui::Context) {
        let max_idx = self.versions.len().saturating_sub(1) as f32;
        let clamped = target.clamp(0.0, max_idx);
        if (clamped - self.scroll_target).abs() < 0.001 {
            return;
        }
        self.scroll_from = self.scroll_pos;
        self.scroll_target = clamped;
        self.scroll_anim_start = ctx.input(|i| i.time);
        ctx.request_repaint();
    }

    fn update_scroll(&mut self, ctx: &egui::Context) {
        if (self.scroll_pos - self.scroll_target).abs() < 0.001 {
            self.scroll_pos = self.scroll_target;
            return;
        }
        let now = ctx.input(|i| i.time);
        let elapsed = ((now - self.scroll_anim_start) as f32).max(0.0);
        let t = (elapsed / 0.22).clamp(0.0, 1.0);
        self.scroll_pos = lerp_f32(self.scroll_from, self.scroll_target, ease_out_cubic(t));
        if t < 1.0 {
            ctx.request_repaint();
        } else {
            self.scroll_pos = self.scroll_target;
        }
    }
}

fn load_core_logo_texture_sized(
    ctx: &egui::Context,
    entry: &CoreCatalogEntry,
    max_dim: u32,
    key_suffix: &str,
) -> Option<TextureHandle> {
    entry.logo_png.and_then(|bytes| {
        let img = image::load_from_memory(bytes).ok()?;
        let resized = if img.width() > max_dim || img.height() > max_dim {
            img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = resized.to_rgba8();
        let (w, h) = rgba.dimensions();
        let color_img =
            ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        Some(ctx.load_texture(
            format!("core_logo_{:?}_{}", entry.kind, key_suffix),
            color_img,
            TextureOptions::LINEAR,
        ))
    })
}

pub fn load_core_logo_texture(
    ctx: &egui::Context,
    entry: &CoreCatalogEntry,
) -> Option<TextureHandle> {
    load_core_logo_texture_sized(ctx, entry, 168, "lg")
}

pub fn load_core_small_icon_texture(
    ctx: &egui::Context,
    entry: &CoreCatalogEntry,
) -> Option<TextureHandle> {
    load_core_logo_texture_sized(ctx, entry, 48, "sm")
}

pub struct CoreLibraryModal {
    mode: CoreLibraryMode,
    search: String,
    filter_vanilla: bool,
    filter_modded: bool,
    scroll_offset_y: f32,
    card_anims: HashMap<CoreKind, CardAnim>,
    pub window_fade_start: f64,
    pub closing_start: Option<f64>,
    installer: Option<CoreInstallerState>,
    logo_textures: HashMap<CoreKind, Option<TextureHandle>>,
}

impl CoreLibraryModal {
    pub fn new(server_id: String, server_folder: String, now: f64) -> Self {
        Self {
            mode: CoreLibraryMode::ReplaceExistingServer {
                server_id,
                server_folder,
            },
            search: String::new(),
            filter_vanilla: true,
            filter_modded: true,
            scroll_offset_y: 0.0,
            card_anims: HashMap::new(),
            window_fade_start: now,
            closing_start: None,
            installer: None,
            logo_textures: HashMap::new(),
        }
    }

    pub fn new_for_new_server(
        staging_dir: PathBuf,
        direct_core: Option<CoreKind>,
        ctx: &egui::Context,
    ) -> Self {
        let now = ctx.input(|i| i.time);
        let direct_to_installer = direct_core.is_some();
        let installer = direct_core.map(|kind| CoreInstallerState::open(kind, ctx));
        Self {
            mode: CoreLibraryMode::SelectForNewServer {
                staging_dir,
                direct_to_installer,
            },
            search: String::new(),
            filter_vanilla: true,
            filter_modded: true,
            scroll_offset_y: 0.0,
            card_anims: HashMap::new(),
            window_fade_start: now - 1.0,
            closing_start: None,
            installer,
            logo_textures: HashMap::new(),
        }
    }

    pub fn is_standalone_closing(&self) -> bool {
        self.closing_start.is_some()
            && matches!(self.mode, CoreLibraryMode::ReplaceExistingServer { .. })
    }

    fn download_dest_dir(&self) -> PathBuf {
        match &self.mode {
            CoreLibraryMode::ReplaceExistingServer { server_folder, .. } => {
                PathBuf::from(server_folder)
            }
            CoreLibraryMode::SelectForNewServer { staging_dir, .. } => staging_dir.clone(),
        }
    }

    fn get_logo_texture(
        &mut self,
        ctx: &egui::Context,
        entry: &CoreCatalogEntry,
    ) -> Option<TextureHandle> {
        if let Some(cached) = self.logo_textures.get(&entry.kind) {
            return cached.clone();
        }
        let loaded = load_core_logo_texture(ctx, entry);
        self.logo_textures.insert(entry.kind, loaded.clone());
        loaded
    }

    pub fn show(&mut self, ctx: &egui::Context) -> CoreLibraryOutcome {
        if self.installer.is_some() {
            return self.draw_installer(ctx);
        }
        self.draw_library(ctx)
    }

    fn modal_rect(ctx: &egui::Context) -> Rect {
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() * 0.66)
            .clamp(620.0, 840.0)
            .min((screen.width() - 48.0).max(540.0));
        let modal_h = (screen.height() * 0.58)
            .clamp(400.0, 490.0)
            .min((screen.height() - 56.0).max(350.0));
        Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h))
    }

    fn draw_library(&mut self, ctx: &egui::Context) -> CoreLibraryOutcome {
        let (window_alpha, close_done) =
            modal_visibility_alpha(ctx, self.window_fade_start, self.closing_start);
        if close_done {
            return CoreLibraryOutcome::BackToCaller;
        }
        let is_closing = self.closing_start.is_some();

        let mut request_back = false;
        let mut open_core: Option<CoreKind> = None;

        let card_rect = Self::modal_rect(ctx);

        let mut logos_map: HashMap<CoreKind, TextureHandle> = HashMap::new();
        for entry in CORE_CATALOG {
            if let Some(tex) = self.get_logo_texture(ctx, entry) {
                logos_map.insert(entry.kind, tex);
            }
        }

        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);

        egui::Area::new(egui::Id::new("core_library_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(window_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                let pad = 20.0_f32;
                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(pad))
                    .show(ui, |ui| {
                        let inner_w = card_rect.width() - pad * 2.0;
                        let inner_h = card_rect.height() - pad * 2.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_w, inner_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_width(inner_w);
                                ui.set_height(inner_h);
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                let header_h = 30.0_f32;
                                let (hdr_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, header_h),
                                    Sense::hover(),
                                );

                                let title_font = font_unbounded(20.0);
                                let title_galley = ui.fonts(|f| {
                                    f.layout_no_wrap(
                                        "Библиотека ядер".to_string(),
                                        title_font.clone(),
                                        TEXT_PRIMARY,
                                    )
                                });
                                let title_w = title_galley.size().x;
                                ui.painter().galley(
                                    Pos2::new(
                                        hdr_rect.left(),
                                        hdr_rect.center().y - title_galley.size().y * 0.5,
                                    ),
                                    title_galley,
                                    TEXT_PRIMARY,
                                );
                                draw_server_rack_icon(
                                    ui.painter(),
                                    Pos2::new(hdr_rect.left() + title_w + 18.0, hdr_rect.center().y),
                                    Color32::from_rgb(215, 215, 215),
                                );

                                let back_rect = Rect::from_min_size(
                                    Pos2::new(hdr_rect.right() - 46.0, hdr_rect.top() + 1.0),
                                    Vec2::new(46.0, 28.0),
                                );
                                if draw_back_pill(
                                    ui,
                                    ctx,
                                    back_rect,
                                    ui.id().with("core_lib_back_btn"),
                                    !is_closing,
                                ) {
                                    request_back = true;
                                }

                                ui.add_space(14.0);

                                let sb_col_w = 12.0_f32;
                                let content_w = (inner_w - sb_col_w - 8.0).max(200.0);
                                let body_h = (inner_h - header_h - 14.0).max(160.0);

                                let mut content_h = body_h;
                                let mut viewport_h = body_h;
                                let mut scroll_y = self.scroll_offset_y;

                                ui.horizontal_top(|ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(body_h);
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                                    ui.allocate_ui_with_layout(
                                        Vec2::new(content_w, body_h),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                                            let float_h = 15.0_f32;
                                            let bar_h = 30.0_f32;
                                            let filter_gap = 8.0_f32;
                                            let filter_w = (content_w * 0.225).clamp(112.0, 146.0);
                                            let search_w =
                                                (content_w - filter_w * 2.0 - filter_gap * 2.0)
                                                    .max(120.0);

                                            let (float_row_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(content_w, float_h),
                                                Sense::hover(),
                                            );

                                            ui.horizontal(|ui| {
                                                ui.set_width(content_w);
                                                ui.set_height(bar_h);
                                                ui.spacing_mut().item_spacing =
                                                    Vec2::new(filter_gap, 0.0);

                                                let search_id =
                                                    egui::Id::new("core_lib_search_input");
                                                let (s_rect, s_resp) = ui.allocate_exact_size(
                                                    Vec2::new(search_w, bar_h),
                                                    Sense::hover(),
                                                );
                                                if s_resp.hovered() {
                                                    ctx.set_cursor_icon(CursorIcon::Text);
                                                }
                                                ui.painter().rect_filled(
                                                    s_rect,
                                                    Rounding::same(7.0),
                                                    Color32::from_rgb(17, 17, 17),
                                                );

                                                let s_inner = Rect::from_min_max(
                                                    Pos2::new(s_rect.left() + 12.0, s_rect.top()),
                                                    Pos2::new(s_rect.right() - 10.0, s_rect.bottom()),
                                                );
                                                let has_focus = ctx.memory(|m| m.has_focus(search_id));
                                                let floated = has_focus || !self.search.is_empty();
                                                let float_t = ease_out_cubic(
                                                    ctx.animate_bool_with_time(
                                                        egui::Id::new("core_lib_search_float"),
                                                        floated,
                                                        0.20,
                                                    ),
                                                );

                                                if !has_focus
                                                    && ctx.input(|i| {
                                                        i.pointer.primary_pressed()
                                                            && i.pointer
                                                                .interact_pos()
                                                                .map(|p| {
                                                                    s_rect.contains(p)
                                                                        && !s_inner.contains(p)
                                                                })
                                                                .unwrap_or(false)
                                                    })
                                                {
                                                    ctx.memory_mut(|m| m.request_focus(search_id));
                                                }

                                                let mut child_ui = ui.new_child(
                                                    egui::UiBuilder::new()
                                                        .max_rect(s_inner)
                                                        .layout(Layout::left_to_right(Align::Center)),
                                                );
                                                child_ui.add_sized(
                                                    s_inner.size(),
                                                    TextEdit::singleline(&mut self.search)
                                                        .id(search_id)
                                                        .frame(false)
                                                        .vertical_align(Align::Center)
                                                        .font(font_inter(12.0))
                                                        .text_color(TEXT_PRIMARY),
                                                );

                                                let label_x = lerp_f32(
                                                    s_rect.left() + 12.0,
                                                    float_row_rect.left() + 3.0,
                                                    float_t,
                                                );
                                                let label_y = lerp_f32(
                                                    s_rect.center().y,
                                                    float_row_rect.bottom() - 7.0,
                                                    float_t,
                                                );
                                                let label_sz = lerp_f32(11.5, 10.0, float_t);
                                                let shade = lerp_f32(84.0, 134.0, float_t) as u8;
                                                ui.painter().text(
                                                    Pos2::new(label_x, label_y),
                                                    Align2::LEFT_CENTER,
                                                    "Название ядра",
                                                    font_inter(label_sz),
                                                    Color32::from_rgb(shade, shade, shade),
                                                );

                                                let shift_down = ctx.input(|i| i.modifiers.shift);
                                                if draw_filter_pill(
                                                    ui,
                                                    ctx,
                                                    ui.id().with("filter_vanilla"),
                                                    Vec2::new(filter_w, bar_h),
                                                    "Ванильные",
                                                    true,
                                                    self.filter_vanilla,
                                                ) {
                                                    if shift_down {
                                                        if !(self.filter_vanilla
                                                            && !self.filter_modded)
                                                        {
                                                            self.filter_vanilla =
                                                                !self.filter_vanilla;
                                                        }
                                                    } else {
                                                        self.filter_vanilla = true;
                                                        self.filter_modded = false;
                                                    }
                                                }

                                                if draw_filter_pill(
                                                    ui,
                                                    ctx,
                                                    ui.id().with("filter_modded"),
                                                    Vec2::new(filter_w, bar_h),
                                                    "Модовые",
                                                    false,
                                                    self.filter_modded,
                                                ) {
                                                    if shift_down {
                                                        if !(self.filter_modded
                                                            && !self.filter_vanilla)
                                                        {
                                                            self.filter_modded =
                                                                !self.filter_modded;
                                                        }
                                                    } else {
                                                        self.filter_modded = true;
                                                        self.filter_vanilla = false;
                                                    }
                                                }
                                            });

                                            ui.add_space(16.0);

                                            let query = self.search.trim().to_lowercase();
                                            let visible_indices: Vec<usize> = CORE_CATALOG
                                                .iter()
                                                .enumerate()
                                                .filter(|(_, entry)| {
                                                    let matches_filter = (self.filter_vanilla
                                                        && entry.is_vanilla)
                                                        || (self.filter_modded && entry.is_modded);
                                                    let matches_search = query.is_empty()
                                                        || entry.name.to_lowercase().contains(&query);
                                                    matches_filter && matches_search
                                                })
                                                .map(|(idx, _)| idx)
                                                .collect();

                                            let grid_view_h =
                                                (body_h - float_h - bar_h - 16.0).max(120.0);
                                            let grid_gap = 12.0_f32;
                                            let col_w = (content_w - grid_gap * 2.0) / 3.0;
                                            let card_h = 104.0_f32;
                                            let row_stride = card_h + grid_gap;

                                            let rows = visible_indices.len().div_ceil(3).max(1);
                                            let total_grid_h = (rows as f32) * card_h
                                                + ((rows.saturating_sub(1)) as f32) * grid_gap;

                                            let mut still_animating = false;
                                            let mut target_slots: HashMap<CoreKind, Vec2> =
                                                HashMap::new();
                                            for (slot, &cat_idx) in
                                                visible_indices.iter().enumerate()
                                            {
                                                let col = slot % 3;
                                                let row = slot / 3;
                                                target_slots.insert(
                                                    CORE_CATALOG[cat_idx].kind,
                                                    Vec2::new(
                                                        (col as f32) * (col_w + grid_gap),
                                                        (row as f32) * row_stride,
                                                    ),
                                                );
                                            }

                                            for entry in CORE_CATALOG {
                                                let anim = self
                                                    .card_anims
                                                    .entry(entry.kind)
                                                    .or_insert(CardAnim {
                                                        pos: Vec2::ZERO,
                                                        alpha: 0.0,
                                                        initialized: false,
                                                    });
                                                if let Some(&target) = target_slots.get(&entry.kind)
                                                {
                                                    if !anim.initialized {
                                                        anim.pos = target;
                                                        anim.alpha = 1.0;
                                                        anim.initialized = true;
                                                    } else {
                                                        let factor = 1.0 - (-dt * 16.0_f32).exp();
                                                        anim.pos += (target - anim.pos) * factor;
                                                        if (anim.pos - target).length() > 0.4 {
                                                            still_animating = true;
                                                        } else {
                                                            anim.pos = target;
                                                        }
                                                        if anim.alpha < 0.995 {
                                                            anim.alpha =
                                                                (anim.alpha + dt * 9.0).min(1.0);
                                                            still_animating = true;
                                                        } else {
                                                            anim.alpha = 1.0;
                                                        }
                                                    }
                                                } else if !anim.initialized {
                                                    anim.alpha = 0.0;
                                                    anim.initialized = true;
                                                } else if anim.alpha > 0.005 {
                                                    anim.alpha = (anim.alpha - dt * 11.0).max(0.0);
                                                    still_animating = true;
                                                } else {
                                                    anim.alpha = 0.0;
                                                }
                                            }
                                            if still_animating {
                                                ctx.request_repaint();
                                            }

                                            let scroll_out = ScrollArea::vertical()
                                                .id_salt("core_lib_grid_scroll")
                                                .scroll_bar_visibility(
                                                    ScrollBarVisibility::AlwaysHidden,
                                                )
                                                .auto_shrink([false, false])
                                                .max_height(grid_view_h)
                                                .vertical_scroll_offset(scroll_y)
                                                .show(ui, |ui| {
                                                    let (grid_rect, _) = ui.allocate_exact_size(
                                                        Vec2::new(
                                                            content_w,
                                                            total_grid_h.max(grid_view_h),
                                                        ),
                                                        Sense::hover(),
                                                    );

                                                    for pass_visible in [false, true] {
                                                        for entry in CORE_CATALOG {
                                                            let is_vis = target_slots
                                                                .contains_key(&entry.kind);
                                                            if is_vis != pass_visible {
                                                                continue;
                                                            }
                                                            let Some(anim) =
                                                                self.card_anims.get(&entry.kind)
                                                            else {
                                                                continue;
                                                            };
                                                            if anim.alpha <= 0.01 {
                                                                continue;
                                                            }

                                                            let rect = Rect::from_min_size(
                                                                grid_rect.min + anim.pos,
                                                                Vec2::new(col_w, card_h),
                                                            );
                                                            if draw_core_card(
                                                                ui,
                                                                ctx,
                                                                entry,
                                                                rect,
                                                                logos_map.get(&entry.kind),
                                                                anim.alpha,
                                                                is_vis,
                                                            ) {
                                                                open_core = Some(entry.kind);
                                                            }
                                                        }
                                                    }
                                                });

                                            content_h = scroll_out.content_size.y;
                                            viewport_h = scroll_out.inner_rect.height().max(1.0);
                                            scroll_y = scroll_out.state.offset.y;
                                        },
                                    );

                                    ui.add_space(8.0);

                                    let (sb_rect, sb_resp) = ui.allocate_exact_size(
                                        Vec2::new(sb_col_w, body_h),
                                        Sense::click_and_drag(),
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
                                    self.scroll_offset_y =
                                        scroll_y.clamp(0.0, (content_h - viewport_h).max(0.0));
                                });
                            },
                        );
                    });
            });

        if !is_closing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            request_back = true;
        }

        if !is_closing {
            if let Some(kind) = open_core {
                self.installer = Some(CoreInstallerState::open(kind, ctx));
                ctx.request_repaint();
                return CoreLibraryOutcome::KeepOpen;
            }
        }

        if request_back {
            if matches!(self.mode, CoreLibraryMode::ReplaceExistingServer { .. }) {
                self.closing_start = Some(ctx.input(|i| i.time));
                ctx.request_repaint();
                return CoreLibraryOutcome::KeepOpen;
            }
            return CoreLibraryOutcome::BackToCaller;
        }

        CoreLibraryOutcome::KeepOpen
    }

    fn draw_installer(&mut self, ctx: &egui::Context) -> CoreLibraryOutcome {
        let Some(mut inst) = self.installer.take() else {
            return CoreLibraryOutcome::KeepOpen;
        };

        let entry = catalog_entry(inst.kind);
        let logo_tex = self.get_logo_texture(ctx, entry);

        if let Some(ref rx) = inst.fetch_rx {
            let received = rx.lock().ok().and_then(|mut g| g.take());
            if let Some(res) = received {
                inst.loading = false;
                inst.fetch_rx = None;
                match res {
                    Ok(list) => {
                        inst.versions = list;
                        inst.fetch_error = None;
                    }
                    Err(err) => inst.fetch_error = Some(err),
                }
            }
        }

        let mut outcome = CoreLibraryOutcome::KeepOpen;
        let mut keep_installer = true;
        let mut start_install_req = false;
        let mut save_as_req = false;

        if let Some(ref mut job) = inst.download {
            let raw_p = job.progress.lock().map(|p| *p).unwrap_or(0.0);
            let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
            job.display_progress +=
                (raw_p - job.display_progress) * (1.0 - (-dt * 12.0_f32).exp());
            if (raw_p - job.display_progress).abs() > 0.002 {
                ctx.request_repaint();
            }

            let finished = job.result.lock().ok().and_then(|mut r| r.take());
            if let Some(res) = finished {
                inst.download = None;
                match res {
                    Ok(installed) => {
                        inst.download_error = None;
                        match &self.mode {
                            CoreLibraryMode::ReplaceExistingServer { server_id, .. } => {
                                inst.install_done_start = Some(ctx.input(|i| i.time));
                                outcome = CoreLibraryOutcome::InstalledJar {
                                    server_id: server_id.clone(),
                                    jar_name: installed.jar_name,
                                    core_name: installed.core_name,
                                    version: installed.version,
                                    build: installed.build,
                                };
                            }
                            CoreLibraryMode::SelectForNewServer { staging_dir, .. } => {
                                let staged_path = staging_dir.join(&installed.jar_name);
                                inst.pending_new_server_result =
                                    Some(CoreLibraryOutcome::SelectedForNewServer {
                                        kind: inst.kind,
                                        version: installed.version,
                                        build: installed.build,
                                        jar_name: installed.jar_name,
                                        staged_path,
                                    });
                                inst.close_done_start = Some(ctx.input(|i| i.time));
                            }
                        }
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        inst.download_error = Some(e);
                        inst.install_done_start = None;
                        inst.close_done_start = None;
                    }
                }
            } else {
                ctx.request_repaint();
            }
        }

        let close_anim = inst
            .close_done_start
            .map(|t0| eval_progress_close_anim(ctx, t0));
        if let Some(anim) = close_anim {
            if anim.finished {
                ctx.request_repaint();
                return inst
                    .pending_new_server_result
                    .take()
                    .unwrap_or(CoreLibraryOutcome::BackToCaller);
            }
        }

        let is_downloading = inst.is_downloading() || inst.close_done_start.is_some();
        let now = ctx.input(|i| i.time);
        let mut done_white_alpha = 0.0_f32;
        let mut check_alpha = 0.0_f32;
        let mut check_hides_text = false;
        if let Some(t0) = inst.install_done_start {
            let elapsed = ((now - t0) as f32).max(0.0);
            if elapsed >= CHECK_ANIM_TOTAL {
                inst.install_done_start = None;
            } else {
                ctx.request_repaint();
                if elapsed < 0.16 {
                    done_white_alpha = 1.0 - ease_out_cubic(elapsed / 0.16);
                }
                if elapsed < 0.06 {
                    check_alpha = 0.0;
                } else if elapsed < 0.22 {
                    check_alpha = ease_out_cubic((elapsed - 0.06) / 0.16);
                } else if elapsed < 0.58 {
                    check_alpha = 1.0;
                } else if elapsed < 0.76 {
                    check_alpha = 1.0 - ease_out_cubic((elapsed - 0.58) / 0.18);
                }
                if elapsed < 0.72 {
                    check_hides_text = true;
                }
            }
        }

        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let target_text_alpha = if is_downloading || check_hides_text {
            0.0
        } else {
            1.0
        };
        let fade_speed = if target_text_alpha < 0.5 { 9.5 } else { 7.5 };
        if (inst.text_fade_val - target_text_alpha).abs() > 0.005 {
            if inst.text_fade_val < target_text_alpha {
                inst.text_fade_val = (inst.text_fade_val + dt * fade_speed).min(1.0);
            } else {
                inst.text_fade_val = (inst.text_fade_val - dt * fade_speed).max(0.0);
            }
            ctx.request_repaint();
        } else {
            inst.text_fade_val = target_text_alpha;
        }

        inst.update_scroll(ctx);

        let (base_alpha, _) =
            modal_visibility_alpha(ctx, self.window_fade_start, self.closing_start);
        let window_alpha = base_alpha * close_anim.map(|a| a.window_alpha).unwrap_or(1.0);
        let card_rect = Self::modal_rect(ctx);

        egui::Area::new(egui::Id::new("core_library_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(window_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                let pad = 20.0_f32;
                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(pad))
                    .show(ui, |ui| {
                        let inner_w = card_rect.width() - pad * 2.0;
                        let inner_h = card_rect.height() - pad * 2.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_w, inner_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_width(inner_w);
                                ui.set_height(inner_h);
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                let header_h = 30.0_f32;
                                let (hdr_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, header_h),
                                    Sense::hover(),
                                );

                                let title_font = font_unbounded(20.0);
                                let left_galley = ui.fonts(|f| {
                                    f.layout_no_wrap(
                                        "Библиотека ядер".to_string(),
                                        title_font.clone(),
                                        TEXT_PRIMARY,
                                    )
                                });
                                let left_w = left_galley.size().x;
                                ui.painter().galley(
                                    Pos2::new(
                                        hdr_rect.left(),
                                        hdr_rect.center().y - left_galley.size().y * 0.5,
                                    ),
                                    left_galley,
                                    TEXT_PRIMARY,
                                );

                                let rack_cx = hdr_rect.left() + left_w + 18.0;
                                draw_server_rack_icon(
                                    ui.painter(),
                                    Pos2::new(rack_cx, hdr_rect.center().y),
                                    Color32::from_rgb(215, 215, 215),
                                );

                                ui.painter().text(
                                    Pos2::new(rack_cx + 18.0, hdr_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    "Установка",
                                    title_font,
                                    TEXT_PRIMARY,
                                );

                                let back_rect = Rect::from_min_size(
                                    Pos2::new(hdr_rect.right() - 46.0, hdr_rect.top() + 1.0),
                                    Vec2::new(46.0, 28.0),
                                );
                                if draw_back_pill(
                                    ui,
                                    ctx,
                                    back_rect,
                                    ui.id().with("core_inst_back_btn"),
                                    !is_downloading,
                                ) {
                                    keep_installer = false;
                                }

                                ui.add_space(16.0);

                                let body_h = (inner_h - header_h - 16.0).max(200.0);
                                let col_gap = 28.0_f32;
                                let left_col_w = (inner_w * 0.44).clamp(240.0, 340.0);
                                let right_col_w = (inner_w - left_col_w - col_gap).max(220.0);

                                ui.horizontal_top(|ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(body_h);
                                    ui.spacing_mut().item_spacing = Vec2::new(col_gap, 0.0);

                                    let (left_area_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(left_col_w, body_h),
                                        Sense::hover(),
                                    );
                                    draw_faded_vertical_line(
                                        ui.painter(),
                                        left_area_rect.left() + 2.0,
                                        left_area_rect.top(),
                                        left_area_rect.bottom(),
                                    );

                                    let content_left = left_area_rect.left() + 14.0;
                                    let content_w = (left_area_rect.right() - content_left).max(120.0);

                                    let float_rect = Rect::from_min_size(
                                        Pos2::new(content_left, left_area_rect.top()),
                                        Vec2::new(content_w, 15.0),
                                    );
                                    let search_rect = Rect::from_min_size(
                                        Pos2::new(content_left, float_rect.bottom()),
                                        Vec2::new(content_w, 30.0),
                                    );
                                    let vs_id = egui::Id::new("core_inst_ver_search");
                                    let has_focus = ctx.memory(|m| m.has_focus(vs_id));
                                    let floated = has_focus || !inst.search.is_empty();
                                    let float_t = ease_out_cubic(ctx.animate_bool_with_time(
                                        egui::Id::new("core_inst_ver_search_float"),
                                        floated,
                                        0.20,
                                    ));

                                    if !is_downloading
                                        && ctx
                                            .input(|i| i.pointer.hover_pos())
                                            .map(|p| search_rect.contains(p))
                                            .unwrap_or(false)
                                    {
                                        ctx.set_cursor_icon(CursorIcon::Text);
                                    }

                                    ui.painter().rect_filled(
                                        search_rect,
                                        Rounding::same(7.0),
                                        Color32::from_rgb(17, 17, 17),
                                    );

                                    let s_inner = Rect::from_min_max(
                                        Pos2::new(search_rect.left() + 12.0, search_rect.top()),
                                        Pos2::new(search_rect.right() - 10.0, search_rect.bottom()),
                                    );
                                    if !is_downloading
                                        && !has_focus
                                        && ctx.input(|i| {
                                            i.pointer.primary_pressed()
                                                && i.pointer
                                                    .interact_pos()
                                                    .map(|p| {
                                                        search_rect.contains(p)
                                                            && !s_inner.contains(p)
                                                    })
                                                    .unwrap_or(false)
                                        })
                                    {
                                        ctx.memory_mut(|m| m.request_focus(vs_id));
                                    }

                                    let mut s_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(s_inner)
                                            .layout(Layout::left_to_right(Align::Center)),
                                    );
                                    s_ui.add_enabled(
                                        !is_downloading,
                                        TextEdit::singleline(&mut inst.search)
                                            .id(vs_id)
                                            .frame(false)
                                            .desired_width(s_inner.width())
                                            .vertical_align(Align::Center)
                                            .font(font_inter(12.0))
                                            .text_color(TEXT_PRIMARY),
                                    );

                                    let label_x = lerp_f32(
                                        search_rect.left() + 12.0,
                                        float_rect.left() + 3.0,
                                        float_t,
                                    );
                                    let label_y = lerp_f32(
                                        search_rect.center().y,
                                        float_rect.bottom() - 7.0,
                                        float_t,
                                    );
                                    let label_sz = lerp_f32(11.5, 10.0, float_t);
                                    let shade = lerp_f32(84.0, 134.0, float_t) as u8;
                                    ui.painter().text(
                                        Pos2::new(label_x, label_y),
                                        Align2::LEFT_CENTER,
                                        "Поиск версий",
                                        font_inter(label_sz),
                                        Color32::from_rgb(shade, shade, shade),
                                    );

                                    if !is_downloading && inst.search != inst.last_search {
                                        inst.last_search = inst.search.clone();
                                        let q = inst.search.trim().to_lowercase();
                                        if !q.is_empty() && !inst.versions.is_empty() {
                                            let best = inst
                                                .versions
                                                .iter()
                                                .position(|v| v.version.to_lowercase().starts_with(&q))
                                                .or_else(|| {
                                                    inst.versions.iter().position(|v| {
                                                        v.version.to_lowercase().contains(&q)
                                                            || v.display.to_lowercase().contains(&q)
                                                    })
                                                });
                                            if let Some(target_idx) = best {
                                                inst.set_scroll_target(target_idx as f32, ctx);
                                            }
                                        }
                                    }

                                    let wheel_rect = Rect::from_min_max(
                                        Pos2::new(content_left, search_rect.bottom() + 8.0),
                                        Pos2::new(left_area_rect.right(), left_area_rect.bottom() - 4.0),
                                    );

                                    if !is_downloading && !inst.versions.is_empty() {
                                        let pointer_in_wheel = ctx
                                            .input(|i| i.pointer.hover_pos())
                                            .map(|p| wheel_rect.contains(p))
                                            .unwrap_or(false);
                                        let mut wheel_steps: i32 = 0;
                                        if pointer_in_wheel {
                                            let events = ctx.input(|i| i.events.clone());
                                            for ev in events {
                                                if let Event::MouseWheel { unit, delta, .. } = ev {
                                                    if delta.y.abs() < 0.001 {
                                                        continue;
                                                    }
                                                    match unit {
                                                        MouseWheelUnit::Line
                                                        | MouseWheelUnit::Page => {
                                                            wheel_steps +=
                                                                if delta.y > 0.0 { -1 } else { 1 };
                                                        }
                                                        MouseWheelUnit::Point => {
                                                            inst.scroll_wheel_accum += delta.y;
                                                            let threshold = 38.0_f32;
                                                            while inst.scroll_wheel_accum
                                                                >= threshold
                                                            {
                                                                inst.scroll_wheel_accum -=
                                                                    threshold;
                                                                wheel_steps -= 1;
                                                            }
                                                            while inst.scroll_wheel_accum
                                                                <= -threshold
                                                            {
                                                                inst.scroll_wheel_accum +=
                                                                    threshold;
                                                                wheel_steps += 1;
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        } else {
                                            inst.scroll_wheel_accum = 0.0;
                                        }

                                        if !has_focus {
                                            if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                                                wheel_steps -= 1;
                                            }
                                            if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                                                wheel_steps += 1;
                                            }
                                        }

                                        if wheel_steps != 0 {
                                            inst.install_done_start = None;
                                            let next = (inst.scroll_target.round()
                                                + wheel_steps as f32)
                                                .round();
                                            inst.set_scroll_target(next, ctx);
                                        }
                                    }

                                    if inst.loading {
                                        ui.painter().text(
                                            wheel_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "Загрузка версий...",
                                            font_inter(12.5),
                                            TEXT_SECONDARY,
                                        );
                                    } else if let Some(ref err) = inst.fetch_error {
                                        ui.painter().text(
                                            wheel_rect.center(),
                                            Align2::CENTER_CENTER,
                                            truncate_text(
                                                ui,
                                                err,
                                                &font_inter(11.5),
                                                wheel_rect.width(),
                                            ),
                                            font_inter(11.5),
                                            Color32::from_rgb(225, 82, 82),
                                        );
                                    } else if inst.versions.is_empty() {
                                        ui.painter().text(
                                            wheel_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "Версии не найдены",
                                            font_inter(12.5),
                                            TEXT_MUTED,
                                        );
                                    } else {
                                        let wheel_painter = ui.painter().with_clip_rect(wheel_rect);
                                        let center_y = wheel_rect.center().y;
                                        let item_h = 34.0_f32;
                                        let stride = item_h + 4.0;
                                        let active_idx = (inst.scroll_pos.round() as usize)
                                            .min(inst.versions.len() - 1);

                                        let dl_btn_w = 34.0_f32;
                                        let btn_gap = 6.0_f32;
                                        let pill_w =
                                            (wheel_rect.width() - dl_btn_w - btn_gap).max(100.0);
                                        let pill_rect = Rect::from_center_size(
                                            Pos2::new(wheel_rect.left() + pill_w * 0.5, center_y),
                                            Vec2::new(pill_w, item_h),
                                        );
                                        let dl_rect = Rect::from_min_size(
                                            Pos2::new(pill_rect.right() + btn_gap, pill_rect.top()),
                                            Vec2::new(dl_btn_w, item_h),
                                        );

                                        wheel_painter.rect_filled(
                                            pill_rect,
                                            Rounding::same(7.0),
                                            Color32::from_rgb(21, 21, 21),
                                        );

                                        if let Some(anim) = close_anim {
                                            paint_progress_finish_pill(
                                                &wheel_painter,
                                                pill_rect,
                                                7.0,
                                                anim,
                                            );
                                        } else {
                                            if let Some(ref job) = inst.download {
                                                let fill_w = pill_rect.width()
                                                    * job.display_progress.clamp(0.0, 1.0);
                                                if fill_w > 0.5 {
                                                    let fill_clip = Rect::from_min_size(
                                                        pill_rect.min,
                                                        Vec2::new(fill_w, pill_rect.height()),
                                                    );
                                                    ui.painter()
                                                        .with_clip_rect(fill_clip)
                                                        .rect_filled(
                                                            pill_rect,
                                                            Rounding::same(7.0),
                                                            Color32::from_rgb(240, 240, 240),
                                                        );
                                                }
                                            } else if done_white_alpha > 0.01 {
                                                wheel_painter.rect_filled(
                                                    pill_rect,
                                                    Rounding::same(7.0),
                                                    Color32::from_rgba_unmultiplied(
                                                        240,
                                                        240,
                                                        240,
                                                        (255.0 * done_white_alpha) as u8,
                                                    ),
                                                );
                                            }

                                            if check_alpha > 0.01 {
                                                draw_check_icon(
                                                    &wheel_painter,
                                                    pill_rect.center(),
                                                    Color32::from_rgba_unmultiplied(
                                                        242,
                                                        242,
                                                        242,
                                                        (255.0 * check_alpha) as u8,
                                                    ),
                                                );
                                            }
                                        }

                                        let first_i =
                                            (inst.scroll_pos.floor() as isize - 5).max(0) as usize;
                                        let last_i = ((inst.scroll_pos.ceil() as isize + 5)
                                            .min(inst.versions.len() as isize - 1))
                                            as usize;

                                        for i in first_i..=last_i {
                                            let rel = i as f32 - inst.scroll_pos;
                                            let y = center_y + rel * stride;
                                            if y + item_h * 0.5 < wheel_rect.top()
                                                || y - item_h * 0.5 > wheel_rect.bottom()
                                            {
                                                continue;
                                            }

                                            let dist = rel.abs();
                                            let dist_fade =
                                                (1.0 - (dist / 3.8).clamp(0.0, 1.0)).powf(1.65);
                                            let top_edge =
                                                ((y - wheel_rect.top()) / 38.0).clamp(0.0, 1.0);
                                            let bot_edge =
                                                ((wheel_rect.bottom() - y) / 38.0).clamp(0.0, 1.0);
                                            let mut alpha = dist_fade * top_edge * bot_edge;

                                            let is_center = i == active_idx && dist < 0.45;
                                            if is_center {
                                                alpha *= inst.text_fade_val;
                                            }
                                            if alpha <= 0.01 {
                                                continue;
                                            }

                                            let text_color = Color32::from_rgba_unmultiplied(
                                                235,
                                                235,
                                                235,
                                                (255.0 * alpha) as u8,
                                            );
                                            let font = font_inter(12.5);
                                            let label = truncate_text(
                                                ui,
                                                &inst.versions[i].display,
                                                &font,
                                                (pill_w - 42.0).max(60.0),
                                            );
                                            wheel_painter.text(
                                                Pos2::new(pill_rect.left() + 12.0, y),
                                                Align2::LEFT_CENTER,
                                                label,
                                                font,
                                                text_color,
                                            );

                                            if !is_downloading && !is_center && alpha > 0.08 {
                                                let row_hit = Rect::from_center_size(
                                                    Pos2::new(pill_rect.center().x, y),
                                                    Vec2::new(pill_w, item_h),
                                                );
                                                let row_resp = ui.interact(
                                                    row_hit,
                                                    ui.id().with(("ver_row_click", i)),
                                                    Sense::click(),
                                                );
                                                if row_resp.hovered() {
                                                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                                                }
                                                if row_resp.clicked() {
                                                    inst.install_done_start = None;
                                                    inst.set_scroll_target(i as f32, ctx);
                                                }
                                            }
                                        }

                                        let plus_active = !is_downloading && !check_hides_text;
                                        let plus_rect = Rect::from_center_size(
                                            Pos2::new(pill_rect.right() - 17.0, center_y),
                                            Vec2::new(26.0, 26.0),
                                        );
                                        let plus_resp = ui.interact(
                                            plus_rect,
                                            ui.id().with("ver_install_plus_btn"),
                                            if plus_active {
                                                Sense::click()
                                            } else {
                                                Sense::hover()
                                            },
                                        );
                                        if inst.text_fade_val > 0.01 {
                                            if plus_active {
                                                handle_ripple(
                                                    &wheel_painter,
                                                    ctx,
                                                    ui.id().with("ver_install_plus_ripple"),
                                                    plus_rect,
                                                    6.0,
                                                    &plus_resp,
                                                    false,
                                                );
                                            }
                                            let p_col = if plus_active && plus_resp.hovered() {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(220, 220, 220)
                                            };
                                            draw_plus_icon(
                                                &wheel_painter,
                                                plus_rect.center(),
                                                5.5,
                                                1.7,
                                                Color32::from_rgba_unmultiplied(
                                                    p_col.r(),
                                                    p_col.g(),
                                                    p_col.b(),
                                                    (255.0 * inst.text_fade_val) as u8,
                                                ),
                                            );
                                        }
                                        if plus_active && plus_resp.hovered() {
                                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if plus_active && plus_resp.clicked() {
                                            start_install_req = true;
                                        }

                                        let dl_resp = ui.interact(
                                            dl_rect,
                                            ui.id().with("ver_download_pc_btn"),
                                            Sense::click(),
                                        );
                                        wheel_painter.rect_filled(
                                            dl_rect,
                                            Rounding::same(7.0),
                                            if dl_resp.hovered() {
                                                Color32::from_rgb(30, 30, 30)
                                            } else {
                                                Color32::from_rgb(21, 21, 21)
                                            },
                                        );
                                        handle_ripple(
                                            &wheel_painter,
                                            ctx,
                                            ui.id().with("ver_download_pc_ripple"),
                                            dl_rect,
                                            7.0,
                                            &dl_resp,
                                            false,
                                        );
                                        draw_download_tray_icon(
                                            &wheel_painter,
                                            dl_rect.center(),
                                            if dl_resp.hovered() {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(215, 215, 215)
                                            },
                                        );
                                        if dl_resp.hovered() {
                                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if dl_resp.clicked() {
                                            save_as_req = true;
                                        }
                                    }

                                    let (right_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(right_col_w, body_h),
                                        Sense::hover(),
                                    );
                                    let right_clip = right_rect.intersect(ui.clip_rect());
                                    let right_painter = ui.painter().with_clip_rect(right_clip);

                                    if let Some(ref tex) = logo_tex {
                                        if right_clip.is_positive() {
                                            let logo_sz = 168.0_f32;
                                            let logo_rect = Rect::from_min_size(
                                                Pos2::new(
                                                    right_rect.right() - logo_sz + 18.0,
                                                    right_rect.bottom() - logo_sz + 42.0,
                                                ),
                                                Vec2::splat(logo_sz),
                                            );
                                            let mut img_ui = ui.new_child(
                                                egui::UiBuilder::new().max_rect(right_rect),
                                            );
                                            img_ui.set_clip_rect(right_clip);
                                            egui::Image::new((tex.id(), logo_rect.size()))
                                                .tint(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 16,
                                                ))
                                                .paint_at(&img_ui, logo_rect);
                                        }
                                    }

                                    let name_font = font_unbounded_bold(19.0);
                                    let name_galley = ui.fonts(|f| {
                                        f.layout_no_wrap(
                                            entry.name.to_string(),
                                            name_font.clone(),
                                            TEXT_PRIMARY,
                                        )
                                    });
                                    let name_w = name_galley.size().x;
                                    let title_cy = right_rect.top() + 14.0;
                                    right_painter.galley(
                                        Pos2::new(
                                            right_rect.left(),
                                            title_cy - name_galley.size().y * 0.5,
                                        ),
                                        name_galley,
                                        TEXT_PRIMARY,
                                    );

                                    if let Some(badge) = entry.badge {
                                        let badge_font = font_inter(10.5);
                                        let pad_x = 10.0_f32;
                                        let badge_h = 20.0_f32;
                                        let (label, bg_col, fg_col, has_check) = match badge {
                                            CoreBadge::Official => (
                                                "Официальное",
                                                Color32::from_rgb(30, 44, 18),
                                                Color32::from_rgb(164, 236, 82),
                                                true,
                                            ),
                                            CoreBadge::Framework => (
                                                "Framework",
                                                Color32::from_rgb(14, 42, 48),
                                                Color32::from_rgb(0x54, 0xda, 0xf4),
                                                false,
                                            ),
                                        };
                                        let text_w = ui
                                            .fonts(|f| {
                                                f.layout_no_wrap(
                                                    label.to_string(),
                                                    badge_font.clone(),
                                                    fg_col,
                                                )
                                            })
                                            .size()
                                            .x;
                                        let check_part_w = if has_check { 12.0_f32 } else { 0.0 };
                                        let content_w = check_part_w + text_w;
                                        let badge_w = content_w + pad_x * 2.0;
                                        let badge_rect = Rect::from_min_size(
                                            Pos2::new(
                                                right_rect.left() + name_w + 12.0,
                                                title_cy - badge_h * 0.5,
                                            ),
                                            Vec2::new(badge_w, badge_h),
                                        );
                                        right_painter.rect_filled(
                                            badge_rect,
                                            Rounding::same(badge_h * 0.5),
                                            bg_col,
                                        );
                                        if has_check {
                                            let start_x = badge_rect.center().x - content_w * 0.5;
                                            draw_check_icon_small(
                                                &right_painter,
                                                Pos2::new(start_x + 3.5, badge_rect.center().y),
                                                fg_col,
                                            );
                                            right_painter.text(
                                                Pos2::new(
                                                    start_x + check_part_w,
                                                    badge_rect.center().y,
                                                ),
                                                Align2::LEFT_CENTER,
                                                label,
                                                badge_font,
                                                fg_col,
                                            );
                                        } else {
                                            right_painter.text(
                                                badge_rect.center(),
                                                Align2::CENTER_CENTER,
                                                label,
                                                badge_font,
                                                fg_col,
                                            );
                                        }
                                    }

                                    draw_core_type_icons_right(
                                        &right_painter,
                                        Pos2::new(right_rect.right() - 8.0, title_cy),
                                        entry.is_vanilla,
                                        entry.is_modded,
                                        Color32::from_rgb(172, 172, 172),
                                    );

                                    let desc_rect = Rect::from_min_max(
                                        Pos2::new(right_rect.left(), right_rect.top() + 44.0),
                                        Pos2::new(right_rect.right() - 8.0, right_rect.bottom() - 56.0),
                                    );
                                    let mut desc_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(desc_rect)
                                            .layout(Layout::top_down(Align::LEFT)),
                                    );
                                    desc_ui.label(
                                        RichText::new(entry.description)
                                            .font(font_inter(11.5))
                                            .color(Color32::from_rgb(140, 140, 140)),
                                    );

                                    if let Some(ref err_msg) = inst.download_error {
                                        desc_ui.add_space(10.0);
                                        desc_ui.label(
                                            RichText::new(err_msg)
                                                .font(font_inter(11.5))
                                                .color(Color32::from_rgb(225, 82, 82)),
                                        );
                                    }

                                    let src_rect = Rect::from_min_size(
                                        Pos2::new(right_rect.left(), right_rect.bottom() - 32.0),
                                        Vec2::new(112.0, 30.0),
                                    );
                                    let src_resp = ui.interact(
                                        src_rect,
                                        ui.id().with("core_inst_source_btn"),
                                        Sense::click(),
                                    );
                                    right_painter.rect_filled(
                                        src_rect,
                                        Rounding::same(7.0),
                                        if src_resp.hovered() {
                                            Color32::from_rgb(26, 26, 26)
                                        } else {
                                            Color32::from_rgb(18, 18, 18)
                                        },
                                    );
                                    handle_ripple(
                                        &right_painter,
                                        ctx,
                                        ui.id().with("core_inst_source_ripple"),
                                        src_rect,
                                        7.0,
                                        &src_resp,
                                        false,
                                    );
                                    let src_fg = if src_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(212, 212, 212)
                                    };
                                    right_painter.text(
                                        Pos2::new(src_rect.center().x - 7.0, src_rect.center().y),
                                        Align2::CENTER_CENTER,
                                        "Источник",
                                        font_inter(11.5),
                                        src_fg,
                                    );
                                    draw_external_arrow_icon(
                                        &right_painter,
                                        Pos2::new(src_rect.right() - 18.0, src_rect.center().y),
                                        src_fg,
                                    );
                                    if src_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if src_resp.clicked() {
                                        open_url_in_browser(entry.source_url);
                                    }
                                });
                            },
                        );
                    });
            });

        if start_install_req && !inst.versions.is_empty() {
            let active_idx = (inst.scroll_pos.round() as usize).min(inst.versions.len() - 1);
            let ver_entry = inst.versions[active_idx].clone();
            if inst.kind != CoreKind::PumpkinMC && !has_any_java() {
                let server_id = match &self.mode {
                    CoreLibraryMode::ReplaceExistingServer { server_id, .. } => {
                        Some(server_id.clone())
                    }
                    CoreLibraryMode::SelectForNewServer { .. } => None,
                };
                let recommended = recommended_java_for_mc_version(&ver_entry.version);
                self.installer = Some(inst);
                return CoreLibraryOutcome::NeedJava {
                    server_id,
                    recommended,
                };
            }
            let dest_dir = self.download_dest_dir();
            let progress = Arc::new(Mutex::new(0.0_f32));
            let result: Arc<Mutex<Option<Result<InstalledCoreResult, String>>>> =
                Arc::new(Mutex::new(None));

            let prog_bg = Arc::clone(&progress);
            let res_bg = Arc::clone(&result);
            let ctx_bg = ctx.clone();
            let kind = inst.kind;
            thread::spawn(move || {
                let res = download_core_version(kind, &ver_entry, &dest_dir, |p| {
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

            inst.download_error = None;
            inst.install_done_start = None;
            inst.download = Some(DownloadJob {
                progress,
                result,
                display_progress: 0.0,
            });
        }

        if save_as_req && !inst.versions.is_empty() {
            let active_idx = (inst.scroll_pos.round() as usize).min(inst.versions.len() - 1);
            let ver_entry = inst.versions[active_idx].clone();
            let kind = inst.kind;
            let default_name = suggested_jar_filename(kind, &ver_entry);
            let mut dialog = rfd::FileDialog::new()
                .set_title("Сохранить ядро")
                .set_file_name(&default_name);
            dialog = if kind == CoreKind::PumpkinMC {
                dialog.add_filter("EXE файл", &["exe"])
            } else {
                dialog.add_filter("JAR файл", &["jar"])
            };
            if let Some(dl_dir) = dirs::download_dir() {
                dialog = dialog.set_directory(dl_dir);
            }
            if let Some(dest_file) = dialog.save_file() {
                thread::spawn(move || {
                    let _ = download_core_version_to_file(kind, &ver_entry, &dest_file);
                });
            }
        }

        if !is_downloading && ctx.input(|i| i.key_pressed(Key::Escape)) {
            keep_installer = false;
        }

        if keep_installer {
            self.installer = Some(inst);
        } else {
            ctx.request_repaint();
            if matches!(
                self.mode,
                CoreLibraryMode::SelectForNewServer {
                    direct_to_installer: true,
                    ..
                }
            ) {
                return CoreLibraryOutcome::BackToCaller;
            }
        }

        outcome
    }
}

fn draw_core_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    entry: &CoreCatalogEntry,
    rect: Rect,
    logo_tex: Option<&TextureHandle>,
    alpha: f32,
    interactive: bool,
) -> bool {
    let resp = ui.interact(
        rect,
        ui.id().with(("core_lib_card", entry.kind)),
        if interactive {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = interactive && resp.hovered();
    let bg = if hovered {
        Color32::from_rgba_unmultiplied(24, 24, 24, (255.0 * alpha) as u8)
    } else {
        Color32::from_rgba_unmultiplied(16, 16, 16, (255.0 * alpha) as u8)
    };

    ui.painter().rect_filled(rect, Rounding::same(10.0), bg);

    if interactive {
        handle_ripple(
            ui.painter(),
            ctx,
            ui.id().with(("core_lib_card_ripple", entry.kind)),
            rect,
            10.0,
            &resp,
            false,
        );
    }

    if let Some(tex) = logo_tex {
        let card_clip = rect.intersect(ui.clip_rect());
        if card_clip.is_positive() {
            let logo_sz = 86.0_f32;
            let logo_rect = Rect::from_min_size(
                Pos2::new(rect.right() - logo_sz + 14.0, rect.bottom() - logo_sz + 30.0),
                Vec2::splat(logo_sz),
            );
            let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
            child_ui.set_clip_rect(card_clip);
            egui::Image::new((tex.id(), logo_rect.size()))
                .tint(Color32::from_rgba_unmultiplied(
                    255,
                    255,
                    255,
                    (18.0 * alpha) as u8,
                ))
                .paint_at(&child_ui, logo_rect);
        }
    }

    let pad_x = 14.0_f32;
    let name_font = font_unbounded_bold(13.5);
    let name_color = Color32::from_rgba_unmultiplied(242, 242, 242, (255.0 * alpha) as u8);
    let name_galley = ui.fonts(|f| {
        f.layout_no_wrap(entry.name.to_string(), name_font.clone(), name_color)
    });
    let name_w = name_galley.size().x;
    let row_y = rect.top() + 22.0;
    ui.painter().galley(
        Pos2::new(rect.left() + pad_x, row_y - name_galley.size().y * 0.5),
        name_galley,
        name_color,
    );

    let icon_color = Color32::from_rgba_unmultiplied(150, 150, 150, (255.0 * alpha) as u8);
    let mut icon_x = rect.left() + pad_x + name_w + 13.0;
    if entry.is_vanilla {
        draw_box_icon(ui.painter(), Pos2::new(icon_x, row_y), icon_color);
        icon_x += 16.0;
    }
    if entry.is_modded {
        draw_mod_arrows_icon(ui.painter(), Pos2::new(icon_x, row_y), icon_color);
    }

    ui.painter().text(
        Pos2::new(rect.left() + pad_x, rect.top() + 41.0),
        Align2::LEFT_CENTER,
        entry.version_range,
        font_inter(11.5),
        Color32::from_rgba_unmultiplied(145, 145, 145, (255.0 * alpha) as u8),
    );

    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    interactive && resp.clicked()
}

fn draw_filter_pill(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: egui::Id,
    size: Vec2,
    label: &str,
    is_vanilla: bool,
    active: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let (bg, fg) = if active {
        (
            if hovered {
                Color32::WHITE
            } else {
                Color32::from_rgb(240, 240, 240)
            },
            Color32::from_rgb(12, 12, 12),
        )
    } else {
        (
            if hovered {
                Color32::from_rgb(24, 24, 24)
            } else {
                Color32::from_rgb(16, 16, 16)
            },
            if hovered {
                Color32::from_rgb(190, 190, 190)
            } else {
                Color32::from_rgb(128, 128, 128)
            },
        )
    };

    ui.painter().rect_filled(rect, Rounding::same(7.0), bg);
    handle_ripple(ui.painter(), ctx, id.with("ripple"), rect, 7.0, &resp, active);

    let font = font_inter(11.5);
    let galley = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font, fg));
    let icon_w = 13.0_f32;
    let gap = 6.0_f32;
    let total_w = icon_w + gap + galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    let cy = rect.center().y;

    if is_vanilla {
        draw_box_icon(ui.painter(), Pos2::new(start_x + icon_w * 0.5, cy), fg);
    } else {
        draw_mod_arrows_icon(ui.painter(), Pos2::new(start_x + icon_w * 0.5, cy), fg);
    }
    ui.painter().galley(
        Pos2::new(start_x + icon_w + gap, cy - galley.size().y * 0.5),
        galley,
        fg,
    );

    if hovered {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked()
}
