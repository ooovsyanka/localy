mod console;
mod core_library;
mod dialogs;
mod icons;
mod presets_modal;
mod ripple;
mod server_modal;
mod sidebar;
mod theme;
mod widgets;

use crate::config::{
    detect_server_core_info_for_config, total_system_ram_mb, AppConfig, CoreInfo, ServerConfig,
    ServerCore,
};
use crate::cores::{catalog_entry, CoreKind};
use crate::server::ServerManager;
use crate::updater::{check_for_update, UpdateInfo};
use console::ConsoleGalleyCache;
use core_library::{load_core_small_icon_texture, CoreLibraryModal, CoreLibraryOutcome};
use dialogs::{CoreInfoModal, DeleteConfirmModal, JavaModalState, UpdateModalState};
use eframe::egui::{self, Color32, Frame, Margin, Rounding, Sense, TextureHandle, Vec2};
use presets_modal::PresetsModalState;
use ripple::prune_ripples;
use server_modal::ServerModalDraft;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use theme::{
    apply_theme, ease_out_cubic, lerp_f32, load_texture_from_path, BG_PURE_BLACK,
    MODAL_FADE_DURATION,
};

const SIDEBAR_ANIM_DURATION: f32 = 0.26;
const SIDEBAR_COLLAPSED_W: f32 = 50.0;

pub struct LocalyApp {
    config: AppConfig,
    manager: ServerManager,
    system_ram_mb: u32,
    command_input: String,
    command_history: HashMap<String, Vec<String>>,
    history_index: Option<usize>,
    server_modal: Option<ServerModalDraft>,
    presets_modal: Option<PresetsModalState>,
    core_info_modal: Option<CoreInfoModal>,
    core_library_modal: Option<CoreLibraryModal>,
    java_modal: Option<JavaModalState>,
    delete_confirm_modal: Option<DeleteConfirmModal>,
    update_modal: Option<UpdateModalState>,
    update_check_rx: Option<Arc<Mutex<Option<Option<UpdateInfo>>>>>,
    modal_extra_alpha: f32,
    banner_cache: HashMap<String, Option<(TextureHandle, f32)>>,
    core_cache: HashMap<String, CoreInfo>,
    core_icon_cache: HashMap<ServerCore, Option<TextureHandle>>,
    core_icon_ppp_bits: u32,
    console_cache: ConsoleGalleyCache,
    last_metrics_text: HashMap<String, String>,
    sidebar_collapsed: bool,
    sidebar_open_val: f32,
    sidebar_anim_from: f32,
    sidebar_anim_to: f32,
    sidebar_anim_start: f64,
    console_scroll_y: f32,
    console_stick_bottom: bool,
    last_log_version: u64,
    last_selected_id: Option<String>,
    intro_start: Option<f64>,
    intro_done: bool,
    style_initialized: bool,
}

impl LocalyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        let system_ram_mb = total_system_ram_mb();
        let mut manager = ServerManager::new();
        for srv in &config.servers {
            let _ = manager.runtime_for(srv);
        }
        let update_rx: Arc<Mutex<Option<Option<UpdateInfo>>>> = Arc::new(Mutex::new(None));
        let update_rx_bg = Arc::clone(&update_rx);
        let ctx_bg = cc.egui_ctx.clone();
        thread::spawn(move || {
            let found = check_for_update();
            if let Ok(mut guard) = update_rx_bg.lock() {
                *guard = Some(found);
            }
            ctx_bg.request_repaint();
        });
        Self {
            config,
            manager,
            system_ram_mb,
            command_input: String::new(),
            command_history: HashMap::new(),
            history_index: None,
            server_modal: None,
            presets_modal: None,
            core_info_modal: None,
            core_library_modal: None,
            java_modal: None,
            delete_confirm_modal: None,
            update_modal: None,
            update_check_rx: Some(update_rx),
            modal_extra_alpha: 1.0,
            banner_cache: HashMap::new(),
            core_cache: HashMap::new(),
            core_icon_cache: HashMap::new(),
            core_icon_ppp_bits: 0,
            console_cache: ConsoleGalleyCache::default(),
            last_metrics_text: HashMap::new(),
            sidebar_collapsed: false,
            sidebar_open_val: 1.0,
            sidebar_anim_from: 1.0,
            sidebar_anim_to: 1.0,
            sidebar_anim_start: 0.0,
            console_scroll_y: 0.0,
            console_stick_bottom: true,
            last_log_version: 0,
            last_selected_id: None,
            intro_start: None,
            intro_done: false,
            style_initialized: false,
        }
    }

    fn has_active_modal(&self) -> bool {
        self.update_modal.is_some()
            || self.server_modal.is_some()
            || self.presets_modal.is_some()
            || self.core_info_modal.is_some()
            || self.core_library_modal.is_some()
            || self.java_modal.is_some()
            || self.delete_confirm_modal.is_some()
    }

    fn has_non_closing_modal(&self, now: f64) -> bool {
        if let Some(ref m) = self.update_modal {
            if !m.is_fading_out(now) {
                return true;
            }
        }
        if let Some(ref m) = self.delete_confirm_modal {
            if m.closing_start.is_none() {
                return true;
            }
        }
        if let Some(ref m) = self.java_modal {
            if !m.is_fading_out(now) {
                return true;
            }
        }
        if let Some(ref m) = self.core_library_modal {
            if !m.is_standalone_closing() {
                return true;
            }
        }
        if let Some(ref m) = self.core_info_modal {
            if m.closing_start.is_none() {
                return true;
            }
        }
        if self.presets_modal.is_some() {
            return true;
        }
        if let Some(ref m) = self.server_modal {
            if !m.is_fading_out(now) {
                return true;
            }
        }
        false
    }

    fn draw_non_top_modals(&mut self, ctx: &egui::Context) {
        let modal_blocked = self.java_modal.is_some();
        if let Some(mut lib) = self.core_library_modal.take() {
            if self.core_info_modal.is_some() {
                self.draw_core_info_modal(ctx);
            }
            if lib.is_new_server_mode() && self.server_modal.is_some() {
                let lib_alpha = lib.current_alpha(ctx);
                if lib_alpha < 0.995 {
                    self.modal_extra_alpha = 1.0 - lib_alpha;
                    self.draw_server_modal(ctx);
                }
            }
            match lib.show(ctx, modal_blocked) {
                CoreLibraryOutcome::KeepOpen => {
                    self.core_library_modal = Some(lib);
                }
                CoreLibraryOutcome::BackToCaller => {
                    let now = ctx.input(|i| i.time);
                    if let Some(ref mut srv_draft) = self.server_modal {
                        srv_draft.fade_start = now - 1.0;
                    } else if let Some(ref mut ci) = self.core_info_modal {
                        ci.fade_start = now - 1.0;
                    }
                    ctx.request_repaint();
                }
                CoreLibraryOutcome::InstalledJar {
                    server_id,
                    jar_name,
                    core_name,
                    version,
                    build,
                } => {
                    let mut updated_cfg = None;
                    if let Some(srv) = self.config.servers.iter_mut().find(|s| s.id == server_id) {
                        srv.launch_file = jar_name;
                        srv.core_hint = Some(core_name);
                        srv.core_version_hint = Some(version);
                        srv.core_build_hint = build;
                        updated_cfg = Some(srv.clone());
                    }
                    self.config.save();
                    self.core_cache.remove(&server_id);
                    if let Some(cfg_snap) = updated_cfg {
                        let fresh = detect_server_core_info_for_config(&cfg_snap);
                        self.core_cache.insert(server_id.clone(), fresh);
                    }
                    self.core_library_modal = Some(lib);
                }
                CoreLibraryOutcome::SelectedForNewServer {
                    kind,
                    version,
                    build,
                    jar_name,
                    staged_path,
                } => {
                    if let Some(ref mut srv_draft) = self.server_modal {
                        if let Some(ref mut meta) = srv_draft.create_meta {
                            meta.core_kind = kind;
                            meta.core_version = version;
                            meta.core_build = build;
                            meta.staged_jar_name = Some(jar_name);
                            meta.staged_file_path = Some(staged_path);
                            meta.create_error = None;
                            meta.logo_cache_kind = None;
                            meta.logo_texture = None;
                        }
                        srv_draft.fade_start = ctx.input(|i| i.time) - 1.0;
                    }
                    self.draw_server_modal(ctx);
                    ctx.request_repaint();
                }
                CoreLibraryOutcome::NeedJava {
                    server_id,
                    recommended,
                } => {
                    self.core_library_modal = Some(lib);
                    self.java_modal = Some(JavaModalState::new(
                        crate::server::JavaIssue::Missing {
                            server_id,
                            recommended,
                        },
                        ctx.input(|i| i.time),
                    ));
                    ctx.request_repaint();
                }
            }
        } else if self.core_info_modal.is_some() {
            self.draw_core_info_modal(ctx);
        } else if let Some(ref p) = self.presets_modal {
            let p_alpha = p.current_alpha(ctx);
            if p_alpha < 0.995 && self.server_modal.is_some() {
                self.modal_extra_alpha = 1.0 - p_alpha;
                self.draw_server_modal(ctx);
            }
            self.draw_presets_modal(ctx);
        } else {
            self.draw_server_modal(ctx);
        }
    }

    fn set_sidebar_collapsed(&mut self, collapsed: bool, ctx: &egui::Context) {
        if self.sidebar_collapsed == collapsed {
            return;
        }
        self.sidebar_collapsed = collapsed;
        self.sidebar_anim_from = self.sidebar_open_val;
        self.sidebar_anim_to = if collapsed { 0.0 } else { 1.0 };
        self.sidebar_anim_start = ctx.input(|i| i.time);
        ctx.request_repaint();
    }

    fn update_sidebar_anim(&mut self, ctx: &egui::Context) -> f32 {
        if (self.sidebar_open_val - self.sidebar_anim_to).abs() < 0.0005 {
            self.sidebar_open_val = self.sidebar_anim_to;
            return self.sidebar_open_val;
        }
        let now = ctx.input(|i| i.time);
        let elapsed = ((now - self.sidebar_anim_start) as f32).max(0.0);
        let raw_t = (elapsed / SIDEBAR_ANIM_DURATION).clamp(0.0, 1.0);
        self.sidebar_open_val = lerp_f32(
            self.sidebar_anim_from,
            self.sidebar_anim_to,
            ease_out_cubic(raw_t),
        );
        if raw_t < 1.0 {
            ctx.request_repaint();
        } else {
            self.sidebar_open_val = self.sidebar_anim_to;
        }
        self.sidebar_open_val
    }

    fn selected_server(&self) -> Option<&ServerConfig> {
        let id = self.config.selected_id.as_deref()?;
        self.config.servers.iter().find(|s| s.id == id)
    }

    fn get_or_load_banner(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<(TextureHandle, f32)> {
        if let Some(cached) = self.banner_cache.get(path) {
            return cached.clone();
        }
        let loaded = load_texture_from_path(ctx, Path::new(path));
        self.banner_cache.insert(path.to_string(), loaded.clone());
        loaded
    }

    fn get_or_load_core_icon_tex(
        &mut self,
        ctx: &egui::Context,
        core: ServerCore,
    ) -> Option<TextureHandle> {
        let ppp_bits = ctx.pixels_per_point().to_bits();
        if self.core_icon_ppp_bits != ppp_bits {
            self.core_icon_cache.clear();
            self.core_icon_ppp_bits = ppp_bits;
        }
        if let Some(cached) = self.core_icon_cache.get(&core) {
            return cached.clone();
        }
        let kind_opt = match core {
            ServerCore::Folia => Some(CoreKind::Folia),
            ServerCore::Leaf => Some(CoreKind::Leaf),
            ServerCore::CanvasMC => Some(CoreKind::CanvasMC),
            ServerCore::Pufferfish => Some(CoreKind::Pufferfish),
            ServerCore::DivineMC => Some(CoreKind::DivineMC),
            ServerCore::PumpkinMC => Some(CoreKind::PumpkinMC),
            ServerCore::Minestom => Some(CoreKind::Minestom),
            ServerCore::Quilt => Some(CoreKind::Quilt),
            ServerCore::NeoForge => Some(CoreKind::NeoForge),
            ServerCore::Velocity => Some(CoreKind::Velocity),
            ServerCore::BungeeCord => Some(CoreKind::BungeeCord),
            _ => None,
        };
        let loaded = kind_opt.and_then(|k| load_core_small_icon_texture(ctx, catalog_entry(k)));
        self.core_icon_cache.insert(core, loaded.clone());
        loaded
    }

    fn is_folder_already_imported(&self, folder: &Path, ignore_server_id: Option<&str>) -> bool {
        self.config.servers.iter().any(|s| {
            if ignore_server_id == Some(s.id.as_str()) {
                return false;
            }
            paths_match(Path::new(&s.folder), folder)
        })
    }

    fn start_new_server_flow(&mut self, ctx: &egui::Context) {
        if let Some(parent_dir) = rfd::FileDialog::new()
            .set_title("Выберите папку для создания сервера")
            .pick_folder()
        {
            let now = ctx.input(|i| i.time);
            let default_name = self.next_new_server_name(&parent_dir);
            self.server_modal = Some(ServerModalDraft::for_create_new(
                parent_dir,
                default_name,
                self.system_ram_mb,
                now,
            ));
            ctx.request_repaint();
        }
    }

    fn start_create_server_flow(&mut self, ctx: &egui::Context) {
        if let Some(folder_path) = rfd::FileDialog::new()
            .set_title("Выберите папку сервера Minecraft")
            .pick_folder()
        {
            if self.is_folder_already_imported(&folder_path, None) {
                return;
            }
            let now = ctx.input(|i| i.time);
            self.server_modal = Some(ServerModalDraft::for_new_folder(
                &folder_path,
                self.system_ram_mb,
                now,
            ));
        }
    }

    fn open_server_editor(&mut self, server_id: &str, ctx: &egui::Context) {
        let Some(cfg) = self
            .config
            .servers
            .iter()
            .find(|s| s.id == server_id)
            .cloned()
        else {
            return;
        };
        self.server_modal = Some(ServerModalDraft::from_existing(
            &cfg,
            &self.config.presets,
            self.system_ram_mb,
            ctx,
        ));
    }

    fn delete_server(&mut self, server_id: &str) {
        let removed_img = self
            .config
            .servers
            .iter()
            .find(|s| s.id == server_id)
            .and_then(|s| s.image_path.clone());
        self.manager.remove_server(server_id);
        self.core_cache.remove(server_id);
        self.command_history.remove(server_id);
        self.last_metrics_text.remove(server_id);
        self.config.servers.retain(|s| s.id != server_id);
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
        if self.config.selected_id.as_deref() == Some(server_id) {
            self.config.selected_id = self.config.servers.first().map(|s| s.id.clone());
        }
        self.config.save();
    }
}

impl eframe::App for LocalyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.style_initialized {
            self.style_initialized = true;
            apply_theme(ctx);
        }
        prune_ripples(ctx);

        if self.intro_done {
            if let Some(ref rx) = self.update_check_rx {
                if let Some(result) = rx.lock().ok().and_then(|mut g| g.take()) {
                    self.update_check_rx = None;
                    if let Some(info) = result {
                        self.update_modal =
                            Some(UpdateModalState::new(info, ctx.input(|i| i.time)));
                    }
                }
            }
        }

        self.manager.tick_slp(&self.config.servers, ctx.clone());

        if let Some(issue) = self.manager.take_java_issue(&self.config.servers) {
            self.java_modal = Some(JavaModalState::new(issue, ctx.input(|i| i.time)));
        }

        if let Some(delay) = self.manager.next_slp_poll_delay(&self.config.servers) {
            ctx.request_repaint_after(delay);
        }

        let open_t = self.update_sidebar_anim(ctx);
        let can_auto_type = !self.has_active_modal() && self.intro_done;

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG_PURE_BLACK)
                    .inner_margin(Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                let total = ui.available_size();
                let gap = 10.0;
                let expanded_w = (total.x * 0.285).clamp(225.0, 310.0).round();
                let sidebar_w = lerp_f32(SIDEBAR_COLLAPSED_W, expanded_w, open_t).round();
                let main_w = (total.x - sidebar_w - gap).max(320.0).floor();
                let target_sidebar_w = if self.sidebar_collapsed {
                    SIDEBAR_COLLAPSED_W
                } else {
                    expanded_w
                };
                let target_main_w = (total.x - target_sidebar_w - gap).max(320.0).floor();
                let target_console_w = (target_main_w - 28.0 - 10.0 - 8.0).max(80.0).floor();

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(gap, 0.0);
                    self.draw_sidebar(ui, ctx, sidebar_w, expanded_w, open_t, total.y);
                    self.draw_main_panel(
                        ui,
                        ctx,
                        main_w,
                        total.y,
                        target_console_w,
                        can_auto_type,
                    );
                });
            });

        let now = ctx.input(|i| i.time);
        let backdrop_target = self.has_non_closing_modal(now);
        let bd_alpha = ease_out_cubic(ctx.animate_bool_with_time(
            egui::Id::new("unified_modal_backdrop_anim"),
            backdrop_target,
            MODAL_FADE_DURATION,
        ));
        if bd_alpha > 0.005 {
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("unified_modal_backdrop"))
                .fixed_pos(screen.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(
                        screen.size(),
                        if backdrop_target {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    ui.painter().rect_filled(
                        rect,
                        Rounding::ZERO,
                        Color32::from_rgba_unmultiplied(0, 0, 0, (212.0 * bd_alpha) as u8),
                    );
                });
        }

        if self.update_modal.is_some() {
            self.draw_update_modal(ctx);
        } else if self.delete_confirm_modal.is_some() {
            self.draw_delete_confirm_modal(ctx);
        } else if let Some(ref jm) = self.java_modal {
            let j_alpha = jm.current_alpha(ctx);
            self.draw_non_top_modals(ctx);
            if j_alpha > 0.005 {
                let screen = ctx.screen_rect();
                egui::Area::new(egui::Id::new("java_modal_parent_dim"))
                    .fixed_pos(screen.min)
                    .order(egui::Order::Tooltip)
                    .show(ctx, |ui| {
                        let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                        ui.painter().rect_filled(
                            rect,
                            Rounding::ZERO,
                            Color32::from_rgba_unmultiplied(0, 0, 0, (175.0 * j_alpha) as u8),
                        );
                    });
            }
            self.draw_java_modal(ctx);
        } else {
            self.draw_non_top_modals(ctx);
        }

        self.draw_intro_splash(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.manager.shutdown_all();
    }
}

fn normalize_path_key(p: &Path) -> String {
    let resolved = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = resolved.to_string_lossy().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.trim_end_matches('\\').to_lowercase()
}

fn paths_match(a: &Path, b: &Path) -> bool {
    normalize_path_key(a) == normalize_path_key(b)
}
