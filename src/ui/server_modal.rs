use super::core_library::{load_core_logo_texture, CoreLibraryModal};
use super::dialogs::JavaModalState;
use super::icons::{
    draw_box_icon, draw_check_icon, draw_chevron_right_icon, draw_link_icon, draw_mod_arrows_icon,
    draw_pencil_icon, draw_plus_icon, draw_swap_arrows_icon,
};
use super::presets_modal::{
    find_matching_preset_key, parse_ram_from_args, parse_ram_token, PresetsModalState, RamUnit,
};
use super::ripple::{handle_icon_ripple, handle_ripple, paint_ripples_for, trigger_ripple};
use super::theme::{
    clicked_outside_rect, ease_out_cubic, font_inter, font_montserrat, font_unbounded,
    font_unbounded_bold, lerp_f32, load_texture_from_path, modal_visibility_alpha, TEXT_MUTED,
    TEXT_PRIMARY,
};
use super::widgets::{
    args_contain_ram, draw_back_pill, draw_banner_picker, eval_progress_close_anim,
    paint_progress_finish_pill, paint_ram_block_frame, paint_ram_pair, truncate_text, BannerAction,
};
use super::LocalyApp;
use crate::config::{
    clamp_ram_args, detect_launch_file, read_server_properties_text, write_server_properties_text,
    ArgPreset, ServerConfig,
};
use crate::cores::{
    catalog_entry, download_default_core_version, CoreKind, InstalledCoreResult,
};
use crate::java::{has_any_java, recommended_java_for_mc_version};
use crate::server::JavaIssue;
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Event, Frame, Key, Layout, Margin, Pos2, Rect,
    RichText, Rounding, ScrollArea, Sense, TextEdit, TextureHandle, Vec2,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use uuid::Uuid;

const RAM_PRESETS: [(&str, &str); 3] = [("1", "2"), ("2", "4"), ("4", "8")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomRamEdit {
    None,
    Min,
    Max,
}

struct CreateServerDownload {
    progress: Arc<Mutex<f32>>,
    result: Arc<Mutex<Option<Result<InstalledCoreResult, String>>>>,
    display_progress: f32,
}

pub struct CreateServerMeta {
    pub parent_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub core_kind: CoreKind,
    pub core_version: String,
    pub core_build: Option<String>,
    pub staged_jar_name: Option<String>,
    pub staged_file_path: Option<PathBuf>,
    creating_download: Option<CreateServerDownload>,
    create_done_start: Option<f64>,
    pub create_error: Option<String>,
    editing_name: bool,
    pub logo_cache_kind: Option<CoreKind>,
    pub logo_texture: Option<TextureHandle>,
}

impl CreateServerMeta {
    pub fn sanitized_folder_name(raw_name: &str) -> String {
        let cleaned: String = raw_name
            .trim()
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let trimmed = cleaned.trim().trim_end_matches('.');
        if trimmed.is_empty() {
            "Новый сервер".to_string()
        } else {
            trimmed.to_string()
        }
    }

    pub fn target_folder(&self, name: &str) -> PathBuf {
        self.parent_dir.join(Self::sanitized_folder_name(name))
    }

    fn cleanup_staging(&self) {
        let _ = fs::remove_dir_all(&self.staging_dir);
    }

    fn get_logo_texture(&mut self, ctx: &egui::Context) -> Option<TextureHandle> {
        if self.logo_cache_kind == Some(self.core_kind) {
            return self.logo_texture.clone();
        }
        let tex = load_core_logo_texture(ctx, catalog_entry(self.core_kind));
        self.logo_cache_kind = Some(self.core_kind);
        self.logo_texture = tex.clone();
        tex
    }
}

#[derive(Clone, PartialEq, Eq)]
struct ServerModalSnapshot {
    name: String,
    folder: String,
    extra_args: String,
    selected_ram: Option<usize>,
    custom_min: String,
    custom_max: String,
    custom_min_unit: RamUnit,
    custom_max_unit: RamUnit,
    image_path: Option<String>,
    core_kind: Option<CoreKind>,
    core_version: Option<String>,
    staged_jar_name: Option<String>,
}

pub struct ServerModalDraft {
    pub editing_server_id: Option<String>,
    pub create_meta: Option<CreateServerMeta>,
    pub name: String,
    pub folder: String,
    pub extra_args: String,
    pub selected_preset_key: Option<String>,
    selected_ram: Option<usize>,
    custom_min: String,
    custom_max: String,
    custom_min_unit: RamUnit,
    custom_max_unit: RamUnit,
    prev_custom_min: String,
    prev_custom_max: String,
    editing_ram: CustomRamEdit,
    system_ram_mb: u32,
    image_path: Option<String>,
    image_texture: Option<TextureHandle>,
    image_aspect: f32,
    properties_text: String,
    properties_exists: bool,
    properties_dirty: bool,
    initial_snapshot: ServerModalSnapshot,
    pub java_path_override: Option<String>,
    pub fade_start: f64,
    pub closing_start: Option<f64>,
}

impl ServerModalDraft {
    pub fn is_fading_out(&self, now: f64) -> bool {
        if self.closing_start.is_some() {
            return true;
        }
        self.create_meta
            .as_ref()
            .and_then(|m| m.create_done_start)
            .map(|t0| ((now - t0) as f32) >= 0.50)
            .unwrap_or(false)
    }

    pub fn for_new_folder(folder_path: &Path, system_ram_mb: u32, now: f64) -> Self {
        let name = folder_path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Сервер")
            .to_string();
        let props = read_server_properties_text(folder_path);
        let properties_exists = props.is_some();

        let sys_gb = (system_ram_mb / 1024).max(1);
        let def_max = 16u32.min(sys_gb);
        let def_min = 8u32.min(def_max);

        let folder = folder_path.to_string_lossy().to_string();
        let initial_snapshot = ServerModalSnapshot {
            name: name.clone(),
            folder: folder.clone(),
            extra_args: String::new(),
            selected_ram: None,
            custom_min: def_min.to_string(),
            custom_max: def_max.to_string(),
            custom_min_unit: RamUnit::G,
            custom_max_unit: RamUnit::G,
            image_path: None,
            core_kind: None,
            core_version: None,
            staged_jar_name: None,
        };

        Self {
            editing_server_id: None,
            create_meta: None,
            name,
            folder,
            extra_args: String::new(),
            selected_preset_key: None,
            selected_ram: None,
            custom_min: def_min.to_string(),
            custom_max: def_max.to_string(),
            custom_min_unit: RamUnit::G,
            custom_max_unit: RamUnit::G,
            prev_custom_min: def_min.to_string(),
            prev_custom_max: def_max.to_string(),
            editing_ram: CustomRamEdit::None,
            system_ram_mb,
            image_path: None,
            image_texture: None,
            image_aspect: 1.0,
            properties_text: props.unwrap_or_default(),
            properties_exists,
            properties_dirty: false,
            initial_snapshot,
            java_path_override: None,
            fade_start: now,
            closing_start: None,
        }
    }

    pub fn for_create_new(
        parent_dir: PathBuf,
        default_name: String,
        system_ram_mb: u32,
        now: f64,
    ) -> Self {
        let sys_gb = (system_ram_mb / 1024).max(1);
        let def_max = 16u32.min(sys_gb);
        let def_min = 8u32.min(def_max);
        let staging_dir = std::env::temp_dir().join(format!("localy_new_{}", Uuid::new_v4()));
        let initial_folder = parent_dir.join(&default_name).to_string_lossy().to_string();

        let initial_snapshot = ServerModalSnapshot {
            name: default_name.clone(),
            folder: initial_folder.clone(),
            extra_args: String::new(),
            selected_ram: Some(3),
            custom_min: def_min.to_string(),
            custom_max: def_max.to_string(),
            custom_min_unit: RamUnit::G,
            custom_max_unit: RamUnit::G,
            image_path: None,
            core_kind: Some(CoreKind::Vanilla),
            core_version: Some("26.3".to_string()),
            staged_jar_name: None,
        };

        Self {
            editing_server_id: None,
            create_meta: Some(CreateServerMeta {
                parent_dir,
                staging_dir,
                core_kind: CoreKind::Vanilla,
                core_version: "26.3".to_string(),
                core_build: None,
                staged_jar_name: None,
                staged_file_path: None,
                creating_download: None,
                create_done_start: None,
                create_error: None,
                editing_name: false,
                logo_cache_kind: None,
                logo_texture: None,
            }),
            name: default_name,
            folder: initial_folder,
            extra_args: String::new(),
            selected_preset_key: None,
            selected_ram: Some(3),
            custom_min: def_min.to_string(),
            custom_max: def_max.to_string(),
            custom_min_unit: RamUnit::G,
            custom_max_unit: RamUnit::G,
            prev_custom_min: def_min.to_string(),
            prev_custom_max: def_max.to_string(),
            editing_ram: CustomRamEdit::None,
            system_ram_mb,
            image_path: None,
            image_texture: None,
            image_aspect: 1.0,
            properties_text: String::new(),
            properties_exists: false,
            properties_dirty: false,
            initial_snapshot,
            java_path_override: None,
            fade_start: now,
            closing_start: None,
        }
    }

    pub fn from_existing(
        cfg: &ServerConfig,
        custom_presets: &[ArgPreset],
        system_ram_mb: u32,
        ctx: &egui::Context,
    ) -> Self {
        let folder_path = Path::new(&cfg.folder);
        let props = read_server_properties_text(folder_path);
        let properties_exists = props.is_some();

        let (min_digits, min_unit) =
            parse_ram_token(&cfg.min_ram).unwrap_or(("1".to_string(), RamUnit::G));
        let (max_digits, max_unit) =
            parse_ram_token(&cfg.max_ram).unwrap_or(("2".to_string(), RamUnit::G));

        let sys_gb = (system_ram_mb / 1024).max(1);
        let def_max = 16u32.min(sys_gb);
        let def_min = 8u32.min(def_max);

        let mut selected_ram = Some(3);
        let mut custom_min = def_min.to_string();
        let mut custom_max = def_max.to_string();
        let mut custom_min_unit = RamUnit::G;
        let mut custom_max_unit = RamUnit::G;

        if min_unit == RamUnit::G && max_unit == RamUnit::G {
            for (idx, (p_min, p_max)) in RAM_PRESETS.iter().enumerate() {
                if min_digits == *p_min && max_digits == *p_max {
                    selected_ram = Some(idx);
                    break;
                }
            }
        }
        if selected_ram == Some(3) {
            custom_min = min_digits;
            custom_max = max_digits;
            custom_min_unit = min_unit;
            custom_max_unit = max_unit;
        }

        let (image_texture, image_aspect) = cfg
            .image_path
            .as_deref()
            .and_then(|p| load_texture_from_path(ctx, Path::new(p)))
            .map(|(t, a)| (Some(t), a))
            .unwrap_or((None, 1.0));

        let clamped_args = clamp_ram_args(&cfg.extra_args, system_ram_mb);
        let matched_preset = find_matching_preset_key(&clamped_args, custom_presets);

        let initial_snapshot = ServerModalSnapshot {
            name: cfg.name.clone(),
            folder: cfg.folder.clone(),
            extra_args: clamped_args.clone(),
            selected_ram,
            custom_min: custom_min.clone(),
            custom_max: custom_max.clone(),
            custom_min_unit,
            custom_max_unit,
            image_path: cfg.image_path.clone(),
            core_kind: None,
            core_version: None,
            staged_jar_name: None,
        };

        Self {
            editing_server_id: Some(cfg.id.clone()),
            create_meta: None,
            name: cfg.name.clone(),
            folder: cfg.folder.clone(),
            extra_args: clamped_args,
            selected_preset_key: matched_preset,
            selected_ram,
            prev_custom_min: custom_min.clone(),
            prev_custom_max: custom_max.clone(),
            custom_min,
            custom_max,
            custom_min_unit,
            custom_max_unit,
            editing_ram: CustomRamEdit::None,
            system_ram_mb,
            image_path: cfg.image_path.clone(),
            image_texture,
            image_aspect,
            properties_text: props.unwrap_or_default(),
            properties_exists,
            properties_dirty: false,
            initial_snapshot,
            java_path_override: None,
            fade_start: ctx.input(|i| i.time),
            closing_start: None,
        }
    }

    fn current_snapshot(
        &self,
        create_meta_override: Option<&CreateServerMeta>,
    ) -> ServerModalSnapshot {
        let meta = create_meta_override.or(self.create_meta.as_ref());
        ServerModalSnapshot {
            name: self.name.clone(),
            folder: self.folder.clone(),
            extra_args: self.extra_args.clone(),
            selected_ram: self.selected_ram,
            custom_min: self.custom_min.clone(),
            custom_max: self.custom_max.clone(),
            custom_min_unit: self.custom_min_unit,
            custom_max_unit: self.custom_max_unit,
            image_path: self.image_path.clone(),
            core_kind: meta.map(|m| m.core_kind),
            core_version: meta.map(|m| m.core_version.clone()),
            staged_jar_name: meta.and_then(|m| m.staged_jar_name.clone()),
        }
    }

    fn has_unsaved_changes(&self, create_meta_override: Option<&CreateServerMeta>) -> bool {
        self.properties_dirty
            || self.editing_ram != CustomRamEdit::None
            || self.current_snapshot(create_meta_override) != self.initial_snapshot
    }

    pub fn apply_preset(&mut self, key: Option<String>, args: String) {
        let clamped_args = clamp_ram_args(&args, self.system_ram_mb);
        self.selected_preset_key = key;
        self.extra_args = clamped_args.clone();

        let (parsed_min, parsed_max) = parse_ram_from_args(&clamped_args);
        if parsed_min.is_some() || parsed_max.is_some() {
            self.selected_ram = Some(3);
            if let Some((num, unit)) = parsed_max {
                let capped = self.clamp_val_to_system(num.parse::<u32>().unwrap_or(1), unit);
                let s = capped.to_string();
                self.custom_max = s.clone();
                self.prev_custom_max = s;
                self.custom_max_unit = unit;
            }
            if let Some((num, unit)) = parsed_min {
                let capped = self.clamp_val_to_system(num.parse::<u32>().unwrap_or(1), unit);
                let s = capped.to_string();
                self.custom_min = s.clone();
                self.prev_custom_min = s;
                self.custom_min_unit = unit;
            }
            let max_mb = self.current_max_mb();
            let min_val = self.custom_min.parse::<u32>().unwrap_or(1).max(1);
            if self.custom_min_unit.to_mb(min_val) > max_mb {
                self.custom_min = self.custom_max.clone();
                self.prev_custom_min = self.custom_max.clone();
                self.custom_min_unit = self.custom_max_unit;
            }
        }
    }

    fn apply_banner_action(&mut self, action: BannerAction) {
        match action {
            BannerAction::None => {}
            BannerAction::Deleted => {
                self.commit_ram_edit();
                self.image_path = None;
                self.image_texture = None;
                self.image_aspect = 1.0;
            }
            BannerAction::Picked {
                path,
                texture,
                aspect,
            } => {
                self.commit_ram_edit();
                self.image_path = Some(path);
                self.image_texture = Some(texture);
                self.image_aspect = aspect;
            }
        }
    }

    fn max_in_unit(&self, unit: RamUnit) -> u32 {
        match unit {
            RamUnit::Mb => self.system_ram_mb.max(1024),
            RamUnit::G => (self.system_ram_mb / 1024).max(1),
        }
    }

    fn clamp_val_to_system(&self, val: u32, unit: RamUnit) -> u32 {
        val.clamp(1, self.max_in_unit(unit))
    }

    fn update_folder(&mut self, folder_path: &Path) {
        self.name = folder_path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Сервер")
            .to_string();
        self.folder = folder_path.to_string_lossy().to_string();
        let props = read_server_properties_text(folder_path);
        self.properties_exists = props.is_some();
        self.properties_text = props.unwrap_or_default();
        self.properties_dirty = false;
    }

    fn current_max_value(&self) -> u32 {
        let s = if self.custom_max.is_empty() {
            &self.prev_custom_max
        } else {
            &self.custom_max
        };
        let raw = s.parse::<u32>().unwrap_or(16).max(1);
        self.clamp_val_to_system(raw, self.custom_max_unit)
    }

    fn current_max_mb(&self) -> u32 {
        self.custom_max_unit
            .to_mb(self.current_max_value())
            .min(self.system_ram_mb)
    }

    fn max_allowed_min_in_min_unit(&self) -> u32 {
        let max_mb = self.current_max_mb();
        match self.custom_min_unit {
            RamUnit::Mb => max_mb.max(1),
            RamUnit::G => (max_mb / 1024).max(1),
        }
    }

    fn commit_ram_edit(&mut self) {
        match self.editing_ram {
            CustomRamEdit::Min => {
                if self.custom_min.is_empty() {
                    self.custom_min = self.prev_custom_min.clone();
                }
                let max_mb = self.current_max_mb();
                let min_v = self.custom_min.parse::<u32>().unwrap_or(1).max(1);
                if self.custom_min_unit.to_mb(min_v) > max_mb {
                    let clamped = self.max_allowed_min_in_min_unit();
                    if self.custom_min_unit.to_mb(clamped) > max_mb {
                        self.custom_min_unit = self.custom_max_unit;
                        self.custom_min = self.current_max_value().to_string();
                    } else {
                        self.custom_min = clamped.to_string();
                    }
                } else {
                    self.custom_min = min_v.to_string();
                }
                self.prev_custom_min = self.custom_min.clone();
            }
            CustomRamEdit::Max => {
                if self.custom_max.is_empty() {
                    self.custom_max = self.prev_custom_max.clone();
                }
                let raw_max = self.custom_max.parse::<u32>().unwrap_or(16).max(1);
                let max_v = self.clamp_val_to_system(raw_max, self.custom_max_unit);
                self.custom_max = max_v.to_string();
                self.prev_custom_max = self.custom_max.clone();

                let max_mb = self.custom_max_unit.to_mb(max_v);
                let min_v = self.custom_min.parse::<u32>().unwrap_or(1).max(1);
                if self.custom_min_unit.to_mb(min_v) > max_mb {
                    self.custom_min_unit = self.custom_max_unit;
                    self.custom_min = max_v.to_string();
                    self.prev_custom_min = self.custom_min.clone();
                }
            }
            CustomRamEdit::None => {}
        }
        self.editing_ram = CustomRamEdit::None;
    }

    fn resolved_ram(&self) -> (String, String) {
        let sys_gb = (self.system_ram_mb / 1024).max(1);
        match self.selected_ram {
            Some(i) if i < 3 => {
                let p_max = RAM_PRESETS[i].1.parse::<u32>().unwrap_or(2).min(sys_gb);
                let p_min = RAM_PRESETS[i].0.parse::<u32>().unwrap_or(1).min(p_max);
                (format!("{}G", p_min), format!("{}G", p_max))
            }
            Some(3) => {
                let max_v = self.current_max_value();
                let max_mb = self.custom_max_unit.to_mb(max_v).min(self.system_ram_mb);
                let min_raw = if self.custom_min.is_empty() {
                    &self.prev_custom_min
                } else {
                    &self.custom_min
                };
                let min_v = min_raw.parse::<u32>().unwrap_or(1).max(1);
                let (final_min, final_min_unit) = if self.custom_min_unit.to_mb(min_v) > max_mb {
                    (max_v, self.custom_max_unit)
                } else {
                    (min_v, self.custom_min_unit)
                };
                (
                    format!("{}{}", final_min, final_min_unit.save_suffix()),
                    format!("{}{}", max_v, self.custom_max_unit.save_suffix()),
                )
            }
            _ => {
                let p_max = 2u32.min(sys_gb);
                let p_min = 1u32.min(p_max);
                (format!("{}G", p_min), format!("{}G", p_max))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ram_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        inner_w: f32,
        ram_row_h: f32,
        grid_gap: f32,
        enabled: bool,
        ram_lock_t: f32,
        id_prefix: &str,
        surrender_ids: &[egui::Id],
    ) -> Rect {
        let block_w = (inner_w - grid_gap * 3.0) / 4.0;
        let mut custom_block_rect = Rect::NOTHING;
        let lock_alpha = (178.0 * ram_lock_t.clamp(0.0, 1.0)).round() as u8;

        ui.horizontal(|ui| {
            ui.set_width(inner_w);
            ui.set_height(ram_row_h);
            ui.spacing_mut().item_spacing = Vec2::new(grid_gap, 0.0);

            let sys_gb = (self.system_ram_mb / 1024).max(1);
            for (idx, (min_s, max_s)) in RAM_PRESETS.iter().enumerate() {
                let preset_max_gb = max_s.parse::<u32>().unwrap_or(2);
                let fits_system = preset_max_gb <= sys_gb;
                let clickable = enabled && fits_system;
                let selected = self.selected_ram == Some(idx);

                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(block_w, ram_row_h),
                    if clickable {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let ram_hovered = clickable && (resp.hovered() || resp.is_pointer_button_down_on());
                paint_ram_block_frame(ui.painter(), rect, selected, ram_hovered);
                if clickable {
                    handle_ripple(
                        ui.painter(),
                        ctx,
                        ui.id().with((id_prefix, "ram_preset_ripple", idx)),
                        rect,
                        9.0,
                        &resp,
                        false,
                    );
                }
                paint_ram_pair(ui, rect, &format!("{}G", min_s), &format!("{}G", max_s));
                let dim_alpha = if !fits_system {
                    lock_alpha.max(130)
                } else {
                    lock_alpha
                };
                if dim_alpha > 0 {
                    ui.painter().rect_filled(
                        rect,
                        Rounding::same(9.0),
                        Color32::from_rgba_unmultiplied(8, 8, 8, dim_alpha),
                    );
                }
                if clickable && resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if clickable && resp.clicked() {
                    self.commit_ram_edit();
                    self.selected_ram = Some(idx);
                    for &sid in surrender_ids {
                        if ctx.memory(|m| m.has_focus(sid)) {
                            ctx.memory_mut(|m| m.surrender_focus(sid));
                        }
                    }
                }
            }

            let selected = self.selected_ram == Some(3);
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(block_w, ram_row_h),
                if enabled { Sense::click() } else { Sense::hover() },
            );
            custom_block_rect = rect;
            paint_ram_block_frame(
                ui.painter(),
                rect,
                selected,
                enabled && (resp.hovered() || resp.is_pointer_button_down_on()),
            );

            let custom_ripple_id = ui.id().with((id_prefix, "ram_custom_ripple"));
            paint_ripples_for(ui.painter(), ctx, custom_ripple_id, rect, 9.0);

            draw_pencil_icon(
                ui.painter(),
                Pos2::new(rect.right() - 10.5, rect.top() + 10.5),
                4.0,
                Color32::from_rgb(175, 175, 175),
                1.2,
            );

            let min_display = format!(
                "{}{}",
                self.custom_min,
                self.custom_min_unit.display_suffix()
            );
            let max_display = format!(
                "{}{}",
                self.custom_max,
                self.custom_max_unit.display_suffix()
            );
            let (min_hit, max_hit) = paint_ram_pair(ui, rect, &min_display, &max_display);

            if lock_alpha > 0 {
                ui.painter().rect_filled(
                    rect,
                    Rounding::same(9.0),
                    Color32::from_rgba_unmultiplied(8, 8, 8, lock_alpha),
                );
            }

            if enabled && resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }

            if enabled
                && resp.is_pointer_button_down_on()
                && ctx.input(|i| i.pointer.primary_pressed())
            {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if !min_hit.contains(pos) && !max_hit.contains(pos) {
                        trigger_ripple(ctx, custom_ripple_id, pos, false);
                    }
                }
            }

            if enabled && resp.clicked() {
                let click_pos = resp.interact_pointer_pos();
                self.selected_ram = Some(3);
                for &sid in surrender_ids {
                    if ctx.memory(|m| m.has_focus(sid)) {
                        ctx.memory_mut(|m| m.surrender_focus(sid));
                    }
                }
                if let Some(pos) = click_pos {
                    if min_hit.contains(pos) {
                        if self.editing_ram == CustomRamEdit::Max {
                            self.commit_ram_edit();
                        }
                        if !self.custom_min.is_empty() {
                            self.prev_custom_min = self.custom_min.clone();
                        }
                        self.custom_min.clear();
                        self.editing_ram = CustomRamEdit::Min;
                    } else if max_hit.contains(pos) {
                        if self.editing_ram == CustomRamEdit::Min {
                            self.commit_ram_edit();
                        }
                        if !self.custom_max.is_empty() {
                            self.prev_custom_max = self.custom_max.clone();
                        }
                        self.custom_max.clear();
                        self.editing_ram = CustomRamEdit::Max;
                    } else {
                        self.commit_ram_edit();
                    }
                }
            }
        });

        custom_block_rect
    }

    fn handle_custom_ram_keys(
        &mut self,
        ctx: &egui::Context,
        custom_block_rect: Rect,
        text_input_ids: &[egui::Id],
    ) {
        if self.editing_ram == CustomRamEdit::None {
            return;
        }
        let any_text_focused = text_input_ids
            .iter()
            .any(|&id| ctx.memory(|m| m.has_focus(id)));
        let clicked_outside = ctx.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .map(|p| !custom_block_rect.contains(p))
                    .unwrap_or(false)
        });
        if clicked_outside || any_text_focused {
            self.commit_ram_edit();
            return;
        }

        let mut finish_edit = false;
        ctx.input(|i| {
            for ev in &i.events {
                match ev {
                    Event::Text(text) => {
                        let max_mb = self.current_max_mb();
                        let max_min_in_unit = self.max_allowed_min_in_min_unit();
                        let is_min = self.editing_ram == CustomRamEdit::Min;
                        let active_unit = if is_min {
                            self.custom_min_unit
                        } else {
                            self.custom_max_unit
                        };
                        let max_sys_in_unit = self.max_in_unit(active_unit);
                        let max_len = active_unit.max_digits();
                        let target = match self.editing_ram {
                            CustomRamEdit::Min => &mut self.custom_min,
                            CustomRamEdit::Max => &mut self.custom_max,
                            CustomRamEdit::None => continue,
                        };
                        for ch in text.chars() {
                            if ch.is_ascii_digit() && target.len() < max_len {
                                if target.is_empty() && ch == '0' {
                                    continue;
                                }
                                let mut candidate = target.clone();
                                candidate.push(ch);
                                if let Ok(val) = candidate.parse::<u32>() {
                                    if is_min {
                                        if active_unit.to_mb(val) <= max_mb {
                                            *target = candidate;
                                        } else if target.is_empty() {
                                            *target = max_min_in_unit.to_string();
                                        }
                                    } else if val <= max_sys_in_unit {
                                        *target = candidate;
                                    } else {
                                        *target = max_sys_in_unit.to_string();
                                    }
                                }
                            }
                        }
                    }
                    Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        let target = match self.editing_ram {
                            CustomRamEdit::Min => &mut self.custom_min,
                            CustomRamEdit::Max => &mut self.custom_max,
                            CustomRamEdit::None => continue,
                        };
                        target.pop();
                    }
                    Event::Key {
                        key: Key::Enter | Key::Escape,
                        pressed: true,
                        ..
                    } => {
                        finish_edit = true;
                    }
                    _ => {}
                }
            }
        });
        if finish_edit {
            self.commit_ram_edit();
        }
    }

    fn sync_args_edit(&mut self, te_resp: &egui::Response, custom_presets: &[ArgPreset]) {
        if te_resp.gained_focus() {
            self.commit_ram_edit();
        }
        if te_resp.changed() {
            self.selected_preset_key = find_matching_preset_key(&self.extra_args, custom_presets);
        }
        if te_resp.lost_focus() && !self.extra_args.trim().is_empty() {
            let clamped = clamp_ram_args(&self.extra_args, self.system_ram_mb);
            if clamped != self.extra_args.trim() {
                self.extra_args = clamped;
            }
            let (pm, px) = parse_ram_from_args(&self.extra_args);
            if pm.is_some() || px.is_some() {
                let k = self.selected_preset_key.clone();
                let a = self.extra_args.clone();
                self.apply_preset(k, a);
            }
        }
    }
}

impl LocalyApp {
    pub(super) fn draw_server_modal(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.server_modal.take() else {
            return;
        };

        if draft.create_meta.is_some() {
            self.draw_create_server_modal(ctx, draft);
            return;
        }

        let extra_alpha = std::mem::replace(&mut self.modal_extra_alpha, 1.0);
        let (vis_alpha, close_done) =
            modal_visibility_alpha(ctx, draft.fade_start, draft.closing_start);
        if close_done {
            return;
        }
        let fade_alpha = vis_alpha * extra_alpha;
        let modal_blocked = self.java_modal.is_some()
            || self.presets_modal.is_some()
            || self.core_library_modal.is_some();
        let is_closing = draft.closing_start.is_some() || modal_blocked;

        let mut keep_open = true;
        let mut confirm_save = false;
        let mut open_presets_req = false;

        let screen = ctx.screen_rect();

        let card_gap = 14.0_f32;
        let max_total_w = (screen.width() - 48.0).max(660.0);
        let total_w = (screen.width() * 0.80)
            .clamp(860.0, 1340.0)
            .min(max_total_w);
        let right_w = (total_w * 0.335).clamp(250.0, 440.0);
        let left_w = total_w - right_w - card_gap;
        let modal_h = (screen.height() * 0.52)
            .clamp(424.0, 500.0)
            .min((screen.height() - 56.0).max(380.0));

        let origin = Pos2::new(
            screen.center().x - total_w * 0.5,
            screen.center().y - modal_h * 0.5,
        );

        let args_id = egui::Id::new("server_modal_args_input");
        let props_id = egui::Id::new("server_modal_props_editor");
        let mut custom_block_rect = Rect::NOTHING;

        egui::Area::new(egui::Id::new("server_modal_cards"))
            .fixed_pos(origin)
            .default_size(Vec2::new(total_w, modal_h))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(Vec2::new(total_w, modal_h));
                ui.set_max_size(Vec2::new(total_w, modal_h));

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(card_gap, 0.0);

                    Frame::none()
                        .fill(Color32::from_rgb(8, 8, 8))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(Margin::same(18.0))
                        .show(ui, |ui| {
                            let inner_w = left_w - 36.0;
                            let inner_h = modal_h - 36.0;
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_w, inner_h),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(inner_h);
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                                    let header_h = 44.0_f32;
                                    let gap_after_header = 10.0_f32;
                                    let float_label_h = 22.0_f32;
                                    let args_row_h = 32.0_f32;
                                    let gap_after_args = 8.0_f32;
                                    let ram_row_h = 60.0_f32;
                                    let gap_after_ram = 10.0_f32;
                                    let add_btn_h = 30.0_f32;
                                    let image_h = (inner_h
                                        - header_h
                                        - gap_after_header
                                        - float_label_h
                                        - args_row_h
                                        - gap_after_args
                                        - ram_row_h
                                        - gap_after_ram
                                        - add_btn_h)
                                        .max(110.0);

                                    let (header_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, header_h),
                                        Sense::hover(),
                                    );

                                    let back_w = 46.0_f32;
                                    let back_rect = Rect::from_min_size(
                                        Pos2::new(
                                            header_rect.right() - back_w,
                                            header_rect.top() + 2.0,
                                        ),
                                        Vec2::new(back_w, 28.0),
                                    );
                                    if draw_back_pill(
                                        ui,
                                        ctx,
                                        back_rect,
                                        ui.id().with("modal_back_btn"),
                                        !is_closing,
                                    ) {
                                        keep_open = false;
                                    }

                                    let title_font = font_unbounded(20.0);
                                    let max_title_w = (inner_w - back_w - 36.0).max(80.0);
                                    let title_str =
                                        truncate_text(ui, &draft.name, &title_font, max_title_w);
                                    let title_w = ui
                                        .fonts(|f| {
                                            f.layout_no_wrap(
                                                title_str.clone(),
                                                title_font.clone(),
                                                TEXT_PRIMARY,
                                            )
                                        })
                                        .size()
                                        .x;
                                    let title_row_h = 28.0_f32;
                                    let title_click_rect = Rect::from_min_size(
                                        header_rect.min,
                                        Vec2::new(
                                            (title_w + 28.0).min(inner_w - back_w - 10.0),
                                            title_row_h,
                                        ),
                                    );
                                    let title_resp = ui.interact(
                                        title_click_rect,
                                        ui.id().with("modal_title_pick_folder"),
                                        Sense::click(),
                                    );
                                    ui.painter().text(
                                        Pos2::new(
                                            header_rect.left(),
                                            header_rect.top() + title_row_h * 0.5,
                                        ),
                                        Align2::LEFT_CENTER,
                                        title_str,
                                        title_font,
                                        if title_resp.hovered() {
                                            Color32::WHITE
                                        } else {
                                            TEXT_PRIMARY
                                        },
                                    );
                                    draw_pencil_icon(
                                        ui.painter(),
                                        Pos2::new(
                                            header_rect.left() + title_w + 15.0,
                                            header_rect.top() + title_row_h * 0.5,
                                        ),
                                        6.5,
                                        if title_resp.hovered() {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(215, 215, 215)
                                        },
                                        1.5,
                                    );
                                    if title_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if title_resp.clicked() {
                                        let mut dlg = rfd::FileDialog::new()
                                            .set_title("Выберите папку сервера Minecraft");
                                        if Path::new(&draft.folder).exists() {
                                            dlg = dlg.set_directory(&draft.folder);
                                        }
                                        if let Some(new_folder) = dlg.pick_folder() {
                                            if !self.is_folder_already_imported(
                                                &new_folder,
                                                draft.editing_server_id.as_deref(),
                                            ) {
                                                draft.update_folder(&new_folder);
                                            }
                                        }
                                    }

                                    let path_font = font_inter(10.5);
                                    let formatted_path = draft.folder.replace('\\', "/");
                                    let display_path = truncate_text(
                                        ui,
                                        &formatted_path,
                                        &path_font,
                                        (inner_w - back_w - 14.0).max(80.0),
                                    );
                                    ui.painter().text(
                                        Pos2::new(header_rect.left(), header_rect.top() + 36.0),
                                        Align2::LEFT_CENTER,
                                        display_path,
                                        path_font,
                                        Color32::from_rgb(58, 58, 58),
                                    );

                                    ui.add_space(gap_after_header);

                                    let banner_act = draw_banner_picker(
                                        ui,
                                        ctx,
                                        Vec2::new(inner_w, image_h),
                                        draft.image_texture.as_ref(),
                                        draft.image_aspect,
                                        true,
                                    );
                                    draft.apply_banner_action(banner_act);

                                    let args_has_focus = ctx.memory(|m| m.has_focus(args_id));
                                    let args_floated =
                                        args_has_focus || !draft.extra_args.is_empty();
                                    let float_t = ease_out_cubic(ctx.animate_bool_with_time(
                                        egui::Id::new("modal_args_float_anim"),
                                        args_floated,
                                        0.20,
                                    ));

                                    let (float_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, float_label_h),
                                        Sense::hover(),
                                    );

                                    let grid_gap = 8.0_f32;
                                    let block_w = (inner_w - grid_gap * 3.0) / 4.0;
                                    let args_w = block_w * 3.0 + grid_gap * 2.0;

                                    ui.horizontal(|ui| {
                                        ui.set_width(inner_w);
                                        ui.set_height(args_row_h);
                                        ui.spacing_mut().item_spacing = Vec2::new(grid_gap, 0.0);

                                        let (args_box_rect, args_box_resp) = ui.allocate_exact_size(
                                            Vec2::new(args_w, args_row_h),
                                            Sense::hover(),
                                        );
                                        if args_box_resp.hovered() {
                                            ctx.set_cursor_icon(CursorIcon::Text);
                                        }
                                        ui.painter().rect_filled(
                                            args_box_rect,
                                            Rounding::same(7.0),
                                            Color32::from_rgb(15, 15, 15),
                                        );

                                        let inner_text_rect = Rect::from_min_max(
                                            Pos2::new(
                                                args_box_rect.left() + 14.0,
                                                args_box_rect.top(),
                                            ),
                                            Pos2::new(
                                                args_box_rect.right() - 10.0,
                                                args_box_rect.bottom(),
                                            ),
                                        );
                                        if !args_has_focus
                                            && ctx.input(|i| {
                                                i.pointer.primary_pressed()
                                                    && i.pointer
                                                        .interact_pos()
                                                        .map(|p| {
                                                            args_box_rect.contains(p)
                                                                && !inner_text_rect.contains(p)
                                                        })
                                                        .unwrap_or(false)
                                            })
                                        {
                                            ctx.memory_mut(|m| m.request_focus(args_id));
                                            draft.commit_ram_edit();
                                        }

                                        let mut child_ui = ui.new_child(
                                            egui::UiBuilder::new()
                                                .max_rect(inner_text_rect)
                                                .layout(Layout::left_to_right(Align::Center)),
                                        );
                                        let te_resp = child_ui.add_sized(
                                            inner_text_rect.size(),
                                            TextEdit::singleline(&mut draft.extra_args)
                                                .id(args_id)
                                                .frame(false)
                                                .vertical_align(Align::Center)
                                                .font(font_inter(12.0))
                                                .text_color(TEXT_PRIMARY),
                                        );
                                        draft.sync_args_edit(&te_resp, &self.config.presets);

                                        let text_x = lerp_f32(
                                            args_box_rect.left() + 14.0,
                                            float_rect.left() + 4.0,
                                            float_t,
                                        );
                                        let label_y = lerp_f32(
                                            args_box_rect.center().y,
                                            float_rect.bottom() - 9.0,
                                            float_t,
                                        );
                                        let label_size = lerp_f32(11.5, 11.0, float_t);
                                        let shade = lerp_f32(66.0, 116.0, float_t) as u8;
                                        let label_color = Color32::from_rgb(shade, shade, shade);

                                        ui.painter().text(
                                            Pos2::new(text_x, label_y),
                                            Align2::LEFT_CENTER,
                                            "Аргументы",
                                            font_inter(label_size),
                                            label_color,
                                        );

                                        if draw_presets_trigger(
                                            ui,
                                            ctx,
                                            Vec2::new(block_w, args_row_h),
                                            ui.id().with("modal_presets_ripple"),
                                            !is_closing,
                                        ) {
                                            draft.commit_ram_edit();
                                            open_presets_req = true;
                                        }
                                    });

                                    ui.add_space(gap_after_args);

                                    let ram_locked = args_contain_ram(&draft.extra_args);
                                    if ram_locked {
                                        draft.commit_ram_edit();
                                    }
                                    let ram_lock_t = ease_out_cubic(ctx.animate_bool_with_time(
                                        egui::Id::new("edit_srv_ram_lock_anim"),
                                        ram_locked,
                                        0.22,
                                    ));
                                    custom_block_rect = draft.draw_ram_row(
                                        ui,
                                        ctx,
                                        inner_w,
                                        ram_row_h,
                                        grid_gap,
                                        !is_closing && !ram_locked,
                                        ram_lock_t,
                                        "edit_srv",
                                        &[args_id, props_id],
                                    );

                                    ui.add_space(gap_after_ram);

                                    let (add_rect, add_resp) = ui.allocate_exact_size(
                                        Vec2::new(inner_w, add_btn_h),
                                        if is_closing {
                                            Sense::hover()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    let add_fill = if is_closing {
                                        Color32::from_rgb(228, 228, 228)
                                    } else if add_resp.is_pointer_button_down_on() {
                                        Color32::from_rgb(198, 198, 198)
                                    } else if add_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(228, 228, 228)
                                    };
                                    ui.painter().rect_filled(
                                        add_rect,
                                        Rounding::same(8.0),
                                        add_fill,
                                    );
                                    if !is_closing {
                                        handle_ripple(
                                            ui.painter(),
                                            ctx,
                                            ui.id().with("modal_confirm_ripple"),
                                            add_rect,
                                            8.0,
                                            &add_resp,
                                            true,
                                        );
                                    }
                                    if draft.editing_server_id.is_some() {
                                        draw_check_icon(
                                            ui.painter(),
                                            add_rect.center(),
                                            Color32::from_rgb(12, 12, 12),
                                        );
                                    } else {
                                        draw_plus_icon(
                                            ui.painter(),
                                            add_rect.center(),
                                            5.5,
                                            2.0,
                                            Color32::from_rgb(12, 12, 12),
                                        );
                                    }
                                    if !is_closing && add_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if !is_closing && add_resp.clicked() {
                                        draft.commit_ram_edit();
                                        confirm_save = true;
                                        keep_open = false;
                                    }
                                },
                            );
                        });

                    Frame::none()
                        .fill(Color32::from_rgb(8, 8, 8))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(Margin::symmetric(14.0, 14.0))
                        .show(ui, |ui| {
                            let inner_w = right_w - 28.0;
                            let inner_h = modal_h - 28.0;
                            ui.allocate_ui_with_layout(
                                Vec2::new(inner_w, inner_h),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(inner_h);

                                    {
                                        let style = ui.style_mut();
                                        style.spacing.scroll.floating = false;
                                        style.spacing.scroll.bar_width = 4.0;
                                        style.spacing.scroll.bar_inner_margin = 6.0;
                                        style.spacing.scroll.bar_outer_margin = 0.0;
                                        style.spacing.scroll.handle_min_length = 28.0;
                                        style.visuals.extreme_bg_color =
                                            Color32::from_rgb(14, 14, 14);
                                        style.visuals.widgets.inactive.bg_fill =
                                            Color32::from_rgb(225, 225, 225);
                                        style.visuals.widgets.hovered.bg_fill = Color32::WHITE;
                                        style.visuals.widgets.active.bg_fill = Color32::WHITE;
                                    }

                                    if draft.properties_exists || !draft.properties_text.is_empty()
                                    {
                                        ScrollArea::vertical()
                                            .id_salt("modal_props_scroll")
                                            .auto_shrink([false, false])
                                            .max_height(inner_h)
                                            .show(ui, |ui| {
                                                let resp = ui.add_sized(
                                                    Vec2::new(
                                                        (inner_w - 12.0).max(100.0),
                                                        inner_h,
                                                    ),
                                                    TextEdit::multiline(&mut draft.properties_text)
                                                        .id(props_id)
                                                        .frame(false)
                                                        .font(font_inter(11.0))
                                                        .text_color(Color32::from_rgb(
                                                            172, 172, 172,
                                                        )),
                                                );
                                                if resp.changed() {
                                                    draft.properties_dirty = true;
                                                }
                                                if resp.gained_focus() {
                                                    draft.commit_ram_edit();
                                                }
                                            });
                                    } else {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(inner_h * 0.44);
                                            ui.label(
                                                RichText::new("server.properties не найден")
                                                    .font(font_inter(11.5))
                                                    .color(TEXT_MUTED),
                                            );
                                        });
                                    }
                                },
                            );
                        });
                });
            });

        let modal_rect = Rect::from_min_size(origin, Vec2::new(total_w, modal_h));
        let is_topmost = extra_alpha >= 0.995
            && self.presets_modal.is_none()
            && self.core_library_modal.is_none()
            && self.java_modal.is_none();

        if !is_closing
            && draft.editing_ram != CustomRamEdit::None
            && !args_contain_ram(&draft.extra_args)
        {
            draft.handle_custom_ram_keys(ctx, custom_block_rect, &[args_id, props_id]);
        } else if !is_closing && is_topmost {
            let esc_close = ctx.input(|i| i.key_pressed(Key::Escape))
                && !ctx.memory(|m| m.has_focus(args_id) || m.has_focus(props_id));
            let safe_outside = !draft.has_unsaved_changes(None)
                && clicked_outside_rect(ctx, modal_rect, draft.fade_start);
            if esc_close || safe_outside {
                keep_open = false;
            }
        }

        if open_presets_req && !is_closing {
            let initial_key = draft
                .selected_preset_key
                .clone()
                .or_else(|| find_matching_preset_key(&draft.extra_args, &self.config.presets));
            let now = ctx.input(|i| i.time);
            self.server_modal = Some(draft);
            self.presets_modal = Some(PresetsModalState::new(initial_key, now));
            ctx.request_repaint();
            return;
        }

        if confirm_save {
            let folder_path = Path::new(&draft.folder);
            if draft.properties_dirty && draft.properties_exists {
                let _ = write_server_properties_text(folder_path, &draft.properties_text);
            }
            let clamped_extra = clamp_ram_args(&draft.extra_args, draft.system_ram_mb);
            let (min_ram, max_ram) = draft.resolved_ram();

            if let Some(ref edit_id) = draft.editing_server_id {
                if let Some(existing) = self.config.servers.iter_mut().find(|s| s.id == *edit_id) {
                    let folder_changed = existing.folder != draft.folder;
                    existing.name = draft.name.clone();
                    existing.folder = draft.folder.clone();
                    if folder_changed {
                        existing.launch_file = detect_launch_file(folder_path).unwrap_or_default();
                    }
                    existing.min_ram = min_ram;
                    existing.max_ram = max_ram;
                    existing.extra_args = clamped_extra;
                    existing.image_path = draft.image_path.clone();
                    let updated_clone = existing.clone();
                    self.manager.refresh_max_players(&updated_clone);
                }
                self.core_cache.remove(edit_id);
                if let Some(ref p) = draft.image_path {
                    self.banner_cache.remove(p);
                }
                self.config.save();
            } else {
                let mut srv = ServerConfig::new(draft.name.clone(), draft.folder.clone());
                srv.min_ram = min_ram;
                srv.max_ram = max_ram;
                srv.extra_args = clamped_extra;
                srv.image_path = draft.image_path.clone();

                let new_id = srv.id.clone();
                let _ = self.manager.runtime_for(&srv);
                self.config.servers.push(srv);
                self.config.selected_id = Some(new_id);
                self.config.save();

                if self.sidebar_collapsed {
                    self.set_sidebar_collapsed(false, ctx);
                }
            }
            draft.closing_start = Some(ctx.input(|i| i.time));
            self.server_modal = Some(draft);
            ctx.request_repaint();
        } else if !keep_open && !is_closing {
            draft.closing_start = Some(ctx.input(|i| i.time));
            self.server_modal = Some(draft);
            ctx.request_repaint();
        } else {
            self.server_modal = Some(draft);
        }
    }

    pub(super) fn next_new_server_name(&self, parent_dir: &Path) -> String {
        let base = "Новый сервер";
        let first = parent_dir.join(base);
        if !first.exists() && !self.is_folder_already_imported(&first, None) {
            return base.to_string();
        }
        let mut suffix = 2u32;
        loop {
            let cand = format!("{} {}", base, suffix);
            let path = parent_dir.join(&cand);
            if !path.exists() && !self.is_folder_already_imported(&path, None) {
                return cand;
            }
            suffix += 1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_new_server(
        &mut self,
        ctx: &egui::Context,
        draft: &ServerModalDraft,
        meta: &CreateServerMeta,
        staged_file: &Path,
        jar_name: &str,
        core_name: &str,
        version: &str,
        build: Option<String>,
    ) -> Result<(), String> {
        let base_name = CreateServerMeta::sanitized_folder_name(&draft.name);
        let mut target_dir = meta.parent_dir.join(&base_name);
        let mut suffix = 2u32;
        let mut collided = false;
        while target_dir.exists() || self.is_folder_already_imported(&target_dir, None) {
            target_dir = meta.parent_dir.join(format!("{} {}", base_name, suffix));
            suffix += 1;
            collided = true;
        }

        fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Не удалось создать папку сервера: {}", e))?;

        let dest_jar = target_dir.join(jar_name);
        if dest_jar.exists() {
            let _ = fs::remove_file(&dest_jar);
        }
        if fs::rename(staged_file, &dest_jar).is_err() {
            fs::copy(staged_file, &dest_jar)
                .map_err(|e| format!("Не удалось скопировать ядро: {}", e))?;
            let _ = fs::remove_file(staged_file);
        }
        meta.cleanup_staging();

        let clamped_extra = clamp_ram_args(&draft.extra_args, draft.system_ram_mb);
        let (min_ram, max_ram) = draft.resolved_ram();

        let final_name = if collided {
            target_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&base_name)
                .to_string()
        } else if draft.name.trim().is_empty() {
            "Новый сервер".to_string()
        } else {
            draft.name.trim().to_string()
        };
        let mut srv = ServerConfig::new(final_name, target_dir.to_string_lossy().to_string());
        srv.launch_file = jar_name.to_string();
        srv.min_ram = min_ram;
        srv.max_ram = max_ram;
        srv.extra_args = clamped_extra;
        srv.image_path = draft.image_path.clone();
        if let Some(ref jp) = draft.java_path_override {
            srv.java_path = jp.clone();
        }
        srv.core_hint = Some(core_name.to_string());
        srv.core_version_hint = Some(version.to_string());
        srv.core_build_hint = build;

        let new_id = srv.id.clone();
        let _ = self.manager.runtime_for(&srv);
        self.config.servers.push(srv);
        self.config.selected_id = Some(new_id);
        self.config.save();

        if self.sidebar_collapsed {
            self.set_sidebar_collapsed(false, ctx);
        }
        Ok(())
    }

    fn draw_create_server_modal(&mut self, ctx: &egui::Context, mut draft: ServerModalDraft) {
        let Some(mut meta) = draft.create_meta.take() else {
            return;
        };

        if let Some(ref mut job) = meta.creating_download {
            let raw_p = job.progress.lock().map(|p| *p).unwrap_or(0.0);
            let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
            job.display_progress +=
                (raw_p - job.display_progress) * (1.0 - (-dt * 12.0_f32).exp());
            if (raw_p - job.display_progress).abs() > 0.002 {
                ctx.request_repaint();
            }

            let finished = job.result.lock().ok().and_then(|mut r| r.take());
            if let Some(res) = finished {
                meta.creating_download = None;
                match res {
                    Ok(installed) => {
                        let staged_path = meta.staging_dir.join(&installed.jar_name);
                        match self.finalize_new_server(
                            ctx,
                            &draft,
                            &meta,
                            &staged_path,
                            &installed.jar_name,
                            &installed.core_name,
                            &installed.version,
                            installed.build,
                        ) {
                            Ok(()) => {
                                meta.create_error = None;
                                meta.create_done_start = Some(ctx.input(|i| i.time));
                                ctx.request_repaint();
                            }
                            Err(e) => meta.create_error = Some(e),
                        }
                    }
                    Err(e) => meta.create_error = Some(e),
                }
            } else {
                ctx.request_repaint();
            }
        }

        let extra_alpha = std::mem::replace(&mut self.modal_extra_alpha, 1.0);
        let (vis_alpha, close_done) =
            modal_visibility_alpha(ctx, draft.fade_start, draft.closing_start);
        if close_done {
            meta.cleanup_staging();
            return;
        }

        let finish_anim = meta
            .create_done_start
            .map(|t0| eval_progress_close_anim(ctx, t0));
        if let Some(anim) = finish_anim {
            if anim.finished {
                ctx.request_repaint();
                return;
            }
        }

        let modal_blocked = self.java_modal.is_some()
            || self.presets_modal.is_some()
            || self.core_library_modal.is_some();
        let is_closing = draft.closing_start.is_some();
        let is_creating_dl = meta.creating_download.is_some()
            || meta.create_done_start.is_some()
            || is_closing
            || modal_blocked;
        let mut keep_open = true;
        let mut open_presets_req = false;
        let mut open_core_library_req: Option<Option<CoreKind>> = None;
        let mut confirm_create = false;

        let screen = ctx.screen_rect();
        let fade_alpha = vis_alpha * extra_alpha * finish_anim.map(|a| a.window_alpha).unwrap_or(1.0);

        let modal_w = (screen.width() * 0.56)
            .clamp(580.0, 740.0)
            .min((screen.width() - 48.0).max(520.0));
        let modal_h = 392.0_f32.min((screen.height() - 56.0).max(348.0));
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));

        let name_id = egui::Id::new("create_srv_name_input");
        let args_id = egui::Id::new("create_srv_args_input");
        let mut custom_block_rect = Rect::NOTHING;

        let core_entry = catalog_entry(meta.core_kind);
        let core_logo_tex = meta.get_logo_texture(ctx);

        egui::Area::new(egui::Id::new("create_server_modal_card"))
            .fixed_pos(card_rect.min)
            .default_size(card_rect.size())
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(fade_alpha);
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());

                let pad = 20.0_f32;
                Frame::none()
                    .fill(Color32::from_rgb(8, 8, 8))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(pad))
                    .show(ui, |ui| {
                        let inner_w = modal_w - pad * 2.0;
                        let inner_h = modal_h - pad * 2.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new(inner_w, inner_h),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                ui.set_width(inner_w);
                                ui.set_height(inner_h);
                                ui.spacing_mut().item_spacing = Vec2::ZERO;

                                let header_h = 44.0_f32;
                                let gap_after_header = 4.0_f32;
                                let float_h = 16.0_f32;
                                let ram_row_h = 58.0_f32;
                                let gap_before_ram = 8.0_f32;
                                let gap_after_ram = 8.0_f32;
                                let add_btn_h = 30.0_f32;
                                let mid_h = (inner_h
                                    - header_h
                                    - gap_after_header
                                    - float_h
                                    - gap_before_ram
                                    - ram_row_h
                                    - gap_after_ram
                                    - add_btn_h)
                                    .max(124.0);

                                let (header_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, header_h),
                                    Sense::hover(),
                                );

                                let back_w = 46.0_f32;
                                let back_rect = Rect::from_min_size(
                                    Pos2::new(header_rect.right() - back_w, header_rect.top() + 2.0),
                                    Vec2::new(back_w, 28.0),
                                );
                                if draw_back_pill(
                                    ui,
                                    ctx,
                                    back_rect,
                                    ui.id().with("create_srv_back_btn"),
                                    !is_creating_dl,
                                ) {
                                    keep_open = false;
                                }

                                let title_font = font_unbounded(20.0);
                                let title_row_h = 28.0_f32;
                                let max_title_w = (inner_w - back_w - 42.0).max(120.0);

                                if meta.editing_name && !is_creating_dl {
                                    let edit_rect = Rect::from_min_size(
                                        header_rect.min,
                                        Vec2::new(max_title_w, title_row_h),
                                    );
                                    let mut name_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(edit_rect)
                                            .layout(Layout::left_to_right(Align::Center)),
                                    );
                                    name_ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    let te = name_ui.add_sized(
                                        edit_rect.size(),
                                        TextEdit::singleline(&mut draft.name)
                                            .id(name_id)
                                            .frame(false)
                                            .margin(Margin::ZERO)
                                            .vertical_align(Align::Center)
                                            .font(title_font.clone())
                                            .text_color(TEXT_PRIMARY),
                                    );
                                    if te.lost_focus() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                                        if draft.name.trim().is_empty() {
                                            draft.name = "Новый сервер".to_string();
                                        }
                                        meta.editing_name = false;
                                    }
                                } else {
                                    let shown_name = if draft.name.trim().is_empty() {
                                        "Новый сервер"
                                    } else {
                                        draft.name.as_str()
                                    };
                                    let title_str =
                                        truncate_text(ui, shown_name, &title_font, max_title_w);
                                    let title_w = ui
                                        .fonts(|f| {
                                            f.layout_no_wrap(
                                                title_str.clone(),
                                                title_font.clone(),
                                                TEXT_PRIMARY,
                                            )
                                        })
                                        .size()
                                        .x;
                                    let title_click_rect = Rect::from_min_size(
                                        header_rect.min,
                                        Vec2::new(
                                            (title_w + 30.0).min(inner_w - back_w - 10.0),
                                            title_row_h,
                                        ),
                                    );
                                    let title_resp = ui.interact(
                                        title_click_rect,
                                        ui.id().with("create_srv_edit_title_btn"),
                                        if is_creating_dl {
                                            Sense::hover()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    ui.painter().text(
                                        Pos2::new(
                                            header_rect.left(),
                                            header_rect.top() + title_row_h * 0.5,
                                        ),
                                        Align2::LEFT_CENTER,
                                        title_str,
                                        title_font,
                                        if !is_creating_dl && title_resp.hovered() {
                                            Color32::WHITE
                                        } else {
                                            TEXT_PRIMARY
                                        },
                                    );
                                    draw_pencil_icon(
                                        ui.painter(),
                                        Pos2::new(
                                            header_rect.left() + title_w + 15.0,
                                            header_rect.top() + title_row_h * 0.5,
                                        ),
                                        6.5,
                                        if !is_creating_dl && title_resp.hovered() {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(215, 215, 215)
                                        },
                                        1.5,
                                    );
                                    if !is_creating_dl && title_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if !is_creating_dl && title_resp.clicked() {
                                        draft.commit_ram_edit();
                                        meta.editing_name = true;
                                        ctx.memory_mut(|m| m.request_focus(name_id));
                                        let end_idx = draft.name.chars().count();
                                        let mut state =
                                            egui::text_edit::TextEditState::load(ctx, name_id)
                                                .unwrap_or_default();
                                        state.cursor.set_char_range(Some(
                                            egui::text::CCursorRange::one(
                                                egui::text::CCursor::new(end_idx),
                                            ),
                                        ));
                                        state.store(ctx, name_id);
                                    }
                                }

                                let path_font = font_inter(10.5);
                                let preview_path = meta
                                    .target_folder(&draft.name)
                                    .to_string_lossy()
                                    .replace('\\', "/");
                                let display_path = truncate_text(
                                    ui,
                                    &preview_path,
                                    &path_font,
                                    (inner_w - back_w - 14.0).max(80.0),
                                );
                                ui.painter().text(
                                    Pos2::new(header_rect.left(), header_rect.top() + 36.0),
                                    Align2::LEFT_CENTER,
                                    display_path,
                                    path_font,
                                    Color32::from_rgb(58, 58, 58),
                                );

                                ui.add_space(gap_after_header);

                                let grid_gap = 8.0_f32;
                                let ram_block_w = (inner_w - grid_gap * 3.0) / 4.0;
                                let col_gap = grid_gap;
                                let left_w = ((inner_w - col_gap) * 0.34).clamp(170.0, 235.0);
                                let right_w = (inner_w - col_gap - left_w).max(220.0);

                                let (float_row_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, float_h),
                                    Sense::hover(),
                                );
                                let float_rect = Rect::from_min_size(
                                    Pos2::new(
                                        float_row_rect.left() + left_w + col_gap,
                                        float_row_rect.top(),
                                    ),
                                    Vec2::new(right_w, float_h),
                                );

                                ui.horizontal_top(|ui| {
                                    ui.set_width(inner_w);
                                    ui.set_height(mid_h);
                                    ui.spacing_mut().item_spacing = Vec2::new(col_gap, 0.0);

                                    let (core_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(left_w, mid_h),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        core_rect,
                                        Rounding::same(10.0),
                                        Color32::from_rgb(14, 14, 14),
                                    );

                                    if let Some(ref tex) = core_logo_tex {
                                        let clip = core_rect.intersect(ui.clip_rect());
                                        if clip.is_positive() {
                                            let logo_sz = 106.0_f32;
                                            let logo_rect = Rect::from_min_size(
                                                Pos2::new(
                                                    core_rect.right() - logo_sz + 16.0,
                                                    core_rect.bottom() - logo_sz + 32.0,
                                                ),
                                                Vec2::splat(logo_sz),
                                            );
                                            let mut img_ui = ui.new_child(
                                                egui::UiBuilder::new().max_rect(core_rect),
                                            );
                                            img_ui.set_clip_rect(clip);
                                            egui::Image::new((tex.id(), logo_rect.size()))
                                                .tint(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 16,
                                                ))
                                                .paint_at(&img_ui, logo_rect);
                                        }
                                    }

                                    let c_pad = 12.0_f32;
                                    let cname_font = font_unbounded_bold(14.0);
                                    let cname_galley = ui.fonts(|f| {
                                        f.layout_no_wrap(
                                            core_entry.name.to_string(),
                                            cname_font.clone(),
                                            TEXT_PRIMARY,
                                        )
                                    });
                                    let cname_w = cname_galley.size().x;
                                    let crow_y = core_rect.top() + 20.0;
                                    ui.painter().galley(
                                        Pos2::new(
                                            core_rect.left() + c_pad,
                                            crow_y - cname_galley.size().y * 0.5,
                                        ),
                                        cname_galley,
                                        TEXT_PRIMARY,
                                    );
                                    let mut ix = core_rect.left() + c_pad + cname_w + 12.0;
                                    let icon_col = Color32::from_rgb(155, 155, 155);
                                    if core_entry.is_vanilla {
                                        draw_box_icon(ui.painter(), Pos2::new(ix, crow_y), icon_col);
                                        ix += 16.0;
                                    }
                                    if core_entry.is_modded {
                                        draw_mod_arrows_icon(
                                            ui.painter(),
                                            Pos2::new(ix, crow_y),
                                            icon_col,
                                        );
                                        ix += 16.0;
                                    }
                                    if core_entry.is_proxy {
                                        draw_link_icon(
                                            ui.painter(),
                                            Pos2::new(ix, crow_y),
                                            icon_col,
                                        );
                                    }

                                    let ver_font = font_inter(11.5);
                                    let ver_disp = truncate_text(
                                        ui,
                                        &meta.core_version,
                                        &ver_font,
                                        (left_w - c_pad * 2.0).max(60.0),
                                    );
                                    ui.painter().text(
                                        Pos2::new(core_rect.left() + c_pad, core_rect.top() + 38.0),
                                        Align2::LEFT_CENTER,
                                        ver_disp,
                                        ver_font,
                                        Color32::from_rgb(152, 152, 152),
                                    );

                                    let btn_h = 26.0_f32;
                                    let btn_y = core_rect.bottom() - 10.0 - btn_h;
                                    let swap_rect = Rect::from_min_size(
                                        Pos2::new(core_rect.left() + 10.0, btn_y),
                                        Vec2::new(26.0, btn_h),
                                    );
                                    let swap_resp = ui.interact(
                                        swap_rect,
                                        ui.id().with("create_srv_versions_btn"),
                                        if is_creating_dl {
                                            Sense::hover()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    if !is_creating_dl {
                                        handle_icon_ripple(
                                            ui.painter(),
                                            ctx,
                                            ui.id().with("create_srv_versions_ripple"),
                                            swap_rect,
                                            6.0,
                                            &swap_resp,
                                        );
                                    }
                                    draw_swap_arrows_icon(
                                        ui.painter(),
                                        swap_rect.center(),
                                        if !is_creating_dl && swap_resp.hovered() {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(218, 218, 218)
                                        },
                                    );
                                    if !is_creating_dl && swap_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if !is_creating_dl && swap_resp.clicked() {
                                        draft.commit_ram_edit();
                                        open_core_library_req = Some(Some(meta.core_kind));
                                    }

                                    let change_x = swap_rect.right() + 6.0;
                                    let change_w = (core_rect.right() - 10.0 - change_x).max(60.0);
                                    let change_rect = Rect::from_min_size(
                                        Pos2::new(change_x, btn_y),
                                        Vec2::new(change_w, btn_h),
                                    );
                                    let change_resp = ui.interact(
                                        change_rect,
                                        ui.id().with("create_srv_change_core_btn"),
                                        if is_creating_dl {
                                            Sense::hover()
                                        } else {
                                            Sense::click()
                                        },
                                    );
                                    let change_hovered = !is_creating_dl
                                        && (change_resp.hovered()
                                            || change_resp.is_pointer_button_down_on());
                                    let change_fill = if is_creating_dl {
                                        Color32::from_rgb(70, 70, 70)
                                    } else if change_hovered {
                                        Color32::WHITE
                                    } else {
                                        Color32::from_rgb(224, 224, 224)
                                    };
                                    ui.painter().rect_filled(
                                        change_rect,
                                        Rounding::same(6.0),
                                        change_fill,
                                    );
                                    if !is_creating_dl {
                                        handle_ripple(
                                            ui.painter(),
                                            ctx,
                                            ui.id().with("create_srv_change_core_ripple"),
                                            change_rect,
                                            6.0,
                                            &change_resp,
                                            true,
                                        );
                                    }
                                    ui.painter().text(
                                        Pos2::new(change_rect.left() + 10.0, change_rect.center().y),
                                        Align2::LEFT_CENTER,
                                        "сменить",
                                        font_montserrat(12.0),
                                        Color32::from_rgb(12, 12, 12),
                                    );
                                    draw_chevron_right_icon(
                                        ui.painter(),
                                        Pos2::new(change_rect.right() - 10.0, change_rect.center().y),
                                        Color32::from_rgb(12, 12, 12),
                                    );
                                    if !is_creating_dl && change_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if !is_creating_dl && change_resp.clicked() {
                                        draft.commit_ram_edit();
                                        open_core_library_req = Some(None);
                                    }

                                    ui.allocate_ui_with_layout(
                                        Vec2::new(right_w, mid_h),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.set_width(right_w);
                                            ui.set_height(mid_h);
                                            ui.spacing_mut().item_spacing = Vec2::ZERO;

                                            let args_row_h = 30.0_f32;
                                            let row_gap = 8.0_f32;
                                            let banner_h =
                                                (mid_h - args_row_h - row_gap).max(70.0);
                                            let presets_w = ram_block_w.min(right_w * 0.42);
                                            let args_w =
                                                (right_w - presets_w - grid_gap).max(110.0);

                                            let args_has_focus =
                                                ctx.memory(|m| m.has_focus(args_id));
                                            let args_floated =
                                                args_has_focus || !draft.extra_args.is_empty();
                                            let float_t = ease_out_cubic(ctx.animate_bool_with_time(
                                                egui::Id::new("create_srv_args_float_anim"),
                                                args_floated,
                                                0.20,
                                            ));

                                            ui.horizontal(|ui| {
                                                ui.set_width(right_w);
                                                ui.set_height(args_row_h);
                                                ui.spacing_mut().item_spacing =
                                                    Vec2::new(grid_gap, 0.0);

                                                let (args_box_rect, args_box_resp) =
                                                    ui.allocate_exact_size(
                                                        Vec2::new(args_w, args_row_h),
                                                        Sense::hover(),
                                                    );
                                                if !is_creating_dl && args_box_resp.hovered() {
                                                    ctx.set_cursor_icon(CursorIcon::Text);
                                                }
                                                ui.painter().rect_filled(
                                                    args_box_rect,
                                                    Rounding::same(7.0),
                                                    Color32::from_rgb(15, 15, 15),
                                                );

                                                let inner_text_rect = Rect::from_min_max(
                                                    Pos2::new(
                                                        args_box_rect.left() + 12.0,
                                                        args_box_rect.top(),
                                                    ),
                                                    Pos2::new(
                                                        args_box_rect.right() - 10.0,
                                                        args_box_rect.bottom(),
                                                    ),
                                                );
                                                if !is_creating_dl
                                                    && !args_has_focus
                                                    && ctx.input(|i| {
                                                        i.pointer.primary_pressed()
                                                            && i.pointer
                                                                .interact_pos()
                                                                .map(|p| {
                                                                    args_box_rect.contains(p)
                                                                        && !inner_text_rect
                                                                            .contains(p)
                                                                })
                                                                .unwrap_or(false)
                                                    })
                                                {
                                                    ctx.memory_mut(|m| m.request_focus(args_id));
                                                    draft.commit_ram_edit();
                                                }

                                                let mut child_ui = ui.new_child(
                                                    egui::UiBuilder::new()
                                                        .max_rect(inner_text_rect)
                                                        .layout(Layout::left_to_right(
                                                            Align::Center,
                                                        )),
                                                );
                                                let te_resp = child_ui.add_enabled(
                                                    !is_creating_dl,
                                                    TextEdit::singleline(&mut draft.extra_args)
                                                        .id(args_id)
                                                        .frame(false)
                                                        .desired_width(inner_text_rect.width())
                                                        .vertical_align(Align::Center)
                                                        .font(font_inter(12.0))
                                                        .text_color(TEXT_PRIMARY),
                                                );

                                                let label_x = lerp_f32(
                                                    args_box_rect.left() + 12.0,
                                                    float_rect.left() + 3.0,
                                                    float_t,
                                                );
                                                let label_y = lerp_f32(
                                                    args_box_rect.center().y,
                                                    float_rect.bottom() - 7.0,
                                                    float_t,
                                                );
                                                let label_sz = lerp_f32(11.5, 10.0, float_t);
                                                let shade = lerp_f32(72.0, 128.0, float_t) as u8;
                                                ui.painter().text(
                                                    Pos2::new(label_x, label_y),
                                                    Align2::LEFT_CENTER,
                                                    "Аргументы",
                                                    font_inter(label_sz),
                                                    Color32::from_rgb(shade, shade, shade),
                                                );
                                                draft.sync_args_edit(&te_resp, &self.config.presets);

                                                if draw_presets_trigger(
                                                    ui,
                                                    ctx,
                                                    Vec2::new(presets_w, args_row_h),
                                                    ui.id().with("create_srv_presets_ripple"),
                                                    !is_creating_dl,
                                                ) {
                                                    draft.commit_ram_edit();
                                                    open_presets_req = true;
                                                }
                                            });

                                            ui.add_space(row_gap);

                                            let banner_act = draw_banner_picker(
                                                ui,
                                                ctx,
                                                Vec2::new(right_w, banner_h),
                                                draft.image_texture.as_ref(),
                                                draft.image_aspect,
                                                !is_creating_dl,
                                            );
                                            draft.apply_banner_action(banner_act);
                                        },
                                    );
                                });

                                ui.add_space(gap_before_ram);

                                let ram_locked = args_contain_ram(&draft.extra_args);
                                if ram_locked {
                                    draft.commit_ram_edit();
                                }
                                let ram_lock_t = ease_out_cubic(ctx.animate_bool_with_time(
                                    egui::Id::new("create_srv_ram_lock_anim"),
                                    ram_locked,
                                    0.22,
                                ));
                                custom_block_rect = draft.draw_ram_row(
                                    ui,
                                    ctx,
                                    inner_w,
                                    ram_row_h,
                                    8.0,
                                    !is_creating_dl && !ram_locked,
                                    ram_lock_t,
                                    "create_srv",
                                    &[args_id, name_id],
                                );

                                ui.add_space(gap_after_ram);

                                let (add_rect, add_resp) = ui.allocate_exact_size(
                                    Vec2::new(inner_w, add_btn_h),
                                    if is_creating_dl {
                                        Sense::hover()
                                    } else {
                                        Sense::click()
                                    },
                                );
                                if let Some(anim) = finish_anim {
                                    paint_progress_finish_pill(ui.painter(), add_rect, 7.0, anim);
                                } else if let Some(ref job) = meta.creating_download {
                                    ui.painter().rect_filled(
                                        add_rect,
                                        Rounding::same(7.0),
                                        Color32::from_rgb(21, 21, 21),
                                    );
                                    let fill_w =
                                        add_rect.width() * job.display_progress.clamp(0.0, 1.0);
                                    if fill_w > 0.5 {
                                        let clip = Rect::from_min_size(
                                            add_rect.min,
                                            Vec2::new(fill_w, add_rect.height()),
                                        );
                                        ui.painter().with_clip_rect(clip).rect_filled(
                                            add_rect,
                                            Rounding::same(7.0),
                                            Color32::from_rgb(240, 240, 240),
                                        );
                                    }
                                } else {
                                    let add_fill =
                                        if add_resp.hovered() || add_resp.is_pointer_button_down_on() {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(228, 228, 228)
                                        };
                                    ui.painter().rect_filled(
                                        add_rect,
                                        Rounding::same(7.0),
                                        add_fill,
                                    );
                                    handle_ripple(
                                        ui.painter(),
                                        ctx,
                                        ui.id().with("create_srv_confirm_ripple"),
                                        add_rect,
                                        7.0,
                                        &add_resp,
                                        true,
                                    );
                                    if let Some(ref err) = meta.create_error {
                                        ui.painter().text(
                                            add_rect.center(),
                                            Align2::CENTER_CENTER,
                                            truncate_text(
                                                ui,
                                                err,
                                                &font_inter(11.5),
                                                add_rect.width() - 20.0,
                                            ),
                                            font_inter(11.5),
                                            Color32::from_rgb(180, 32, 32),
                                        );
                                    } else {
                                        draw_plus_icon(
                                            ui.painter(),
                                            add_rect.center(),
                                            5.5,
                                            2.0,
                                            Color32::from_rgb(12, 12, 12),
                                        );
                                    }
                                    if add_resp.hovered() {
                                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if add_resp.clicked() {
                                        draft.commit_ram_edit();
                                        meta.editing_name = false;
                                        meta.create_error = None;
                                        confirm_create = true;
                                    }
                                }
                            },
                        );
                    });
            });

        let is_topmost = !modal_blocked && extra_alpha >= 0.995;
        if draft.editing_ram != CustomRamEdit::None
            && !is_creating_dl
            && !args_contain_ram(&draft.extra_args)
        {
            draft.handle_custom_ram_keys(ctx, custom_block_rect, &[args_id, name_id]);
        } else if !is_creating_dl
            && !is_closing
            && is_topmost
            && !meta.editing_name
            && ((ctx.input(|i| i.key_pressed(Key::Escape))
                && !ctx.memory(|m| m.has_focus(args_id)))
                || (!draft.has_unsaved_changes(Some(&meta))
                    && clicked_outside_rect(ctx, card_rect, draft.fade_start)))
        {
            keep_open = false;
        }

        if open_presets_req && !is_creating_dl {
            let initial_key = draft
                .selected_preset_key
                .clone()
                .or_else(|| find_matching_preset_key(&draft.extra_args, &self.config.presets));
            let now = ctx.input(|i| i.time);
            draft.create_meta = Some(meta);
            self.server_modal = Some(draft);
            self.presets_modal = Some(PresetsModalState::new(initial_key, now));
            ctx.request_repaint();
            return;
        }

        if let Some(direct_core) = open_core_library_req {
            let staging_dir = meta.staging_dir.clone();
            draft.create_meta = Some(meta);
            self.server_modal = Some(draft);
            self.core_library_modal = Some(CoreLibraryModal::new_for_new_server(
                staging_dir,
                direct_core,
                ctx,
            ));
            ctx.request_repaint();
            return;
        }

        if confirm_create && !is_creating_dl {
            if meta.core_kind != CoreKind::PumpkinMC && !has_any_java() {
                let recommended = recommended_java_for_mc_version(&meta.core_version);
                draft.create_meta = Some(meta);
                self.server_modal = Some(draft);
                self.java_modal = Some(JavaModalState::new(
                    JavaIssue::Missing {
                        server_id: None,
                        recommended,
                    },
                    ctx.input(|i| i.time),
                ));
                ctx.request_repaint();
                return;
            }

            if let (Some(staged_path), Some(jar_name)) = (
                meta.staged_file_path.clone(),
                meta.staged_jar_name.clone(),
            ) {
                if staged_path.exists() {
                    let core_name = catalog_entry(meta.core_kind).name.to_string();
                    let version = meta.core_version.clone();
                    let build = meta.core_build.clone();
                    match self.finalize_new_server(
                        ctx,
                        &draft,
                        &meta,
                        &staged_path,
                        &jar_name,
                        &core_name,
                        &version,
                        build,
                    ) {
                        Ok(()) => {
                            draft.closing_start = Some(ctx.input(|i| i.time));
                            draft.create_meta = Some(meta);
                            self.server_modal = Some(draft);
                            ctx.request_repaint();
                            return;
                        }
                        Err(e) => meta.create_error = Some(e),
                    }
                } else {
                    meta.staged_file_path = None;
                    meta.staged_jar_name = None;
                }
            }

            if meta.staged_file_path.is_none() && meta.create_error.is_none() {
                let progress = Arc::new(Mutex::new(0.0_f32));
                let result: Arc<Mutex<Option<Result<InstalledCoreResult, String>>>> =
                    Arc::new(Mutex::new(None));
                let prog_bg = Arc::clone(&progress);
                let res_bg = Arc::clone(&result);
                let ctx_bg = ctx.clone();
                let kind = meta.core_kind;
                let pref_ver = meta.core_version.clone();
                let dest = meta.staging_dir.clone();

                thread::spawn(move || {
                    let res = download_default_core_version(kind, &pref_ver, &dest, |p| {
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

                meta.creating_download = Some(CreateServerDownload {
                    progress,
                    result,
                    display_progress: 0.0,
                });
            }
        }

        if !keep_open && !is_closing && !modal_blocked {
            draft.closing_start = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        }
        draft.create_meta = Some(meta);
        self.server_modal = Some(draft);
    }
}

fn draw_presets_trigger(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    size: Vec2,
    ripple_id: egui::Id,
    enabled: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let hovered = enabled && (resp.hovered() || resp.is_pointer_button_down_on());
    ui.painter().rect_filled(
        rect,
        Rounding::same(7.0),
        if hovered {
            Color32::from_rgb(20, 20, 20)
        } else {
            Color32::from_rgb(15, 15, 15)
        },
    );
    if enabled {
        handle_ripple(ui.painter(), ctx, ripple_id, rect, 7.0, &resp, false);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Пресеты",
        font_montserrat(11.5),
        Color32::from_rgb(220, 220, 220),
    );
    if enabled && resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    enabled && resp.clicked()
}
