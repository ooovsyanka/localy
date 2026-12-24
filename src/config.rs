use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: String,
    pub name: String,
    pub folder: String,
    #[serde(default)]
    pub launch_file: String,
    #[serde(default = "default_java")]
    pub java_path: String,
    #[serde(default = "default_min_ram")]
    pub min_ram: String,
    #[serde(default = "default_max_ram")]
    pub max_ram: String,
    #[serde(default)]
    pub extra_args: String,
    #[serde(default)]
    pub custom_command: String,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub core_hint: Option<String>,
    #[serde(default)]
    pub core_version_hint: Option<String>,
    #[serde(default)]
    pub core_build_hint: Option<String>,
}

fn default_java() -> String {
    "java".to_string()
}

fn default_min_ram() -> String {
    "1G".to_string()
}

fn default_max_ram() -> String {
    "2G".to_string()
}

impl ServerConfig {
    pub fn new(name: String, folder: String) -> Self {
        let detected = detect_launch_file(Path::new(&folder)).unwrap_or_default();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            folder,
            launch_file: detected,
            java_path: default_java(),
            min_ram: default_min_ram(),
            max_ram: default_max_ram(),
            extra_args: String::new(),
            custom_command: String::new(),
            image_path: None,
            core_hint: None,
            core_version_hint: None,
            core_build_hint: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArgPreset {
    pub id: String,
    pub name: String,
    pub args: String,
}

impl ArgPreset {
    pub fn new(name: String, args: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            args,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServerCore {
    Paper,
    Purpur,
    Folia,
    Leaf,
    CanvasMC,
    Pufferfish,
    Patina,
    DivineMC,
    PumpkinMC,
    Minestom,
    Spigot,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    Mohist,
    Arclight,
    Vanilla,
    Velocity,
    BungeeCord,
    Unknown,
}

impl ServerCore {
    pub fn display_name(self) -> &'static str {
        match self {
            ServerCore::Paper => "Paper",
            ServerCore::Purpur => "Purpur",
            ServerCore::Folia => "Folia",
            ServerCore::Leaf => "Leaf",
            ServerCore::CanvasMC => "CanvasMC",
            ServerCore::Pufferfish => "Pufferfish",
            ServerCore::Patina => "Patina",
            ServerCore::DivineMC => "DivineMC",
            ServerCore::PumpkinMC => "PumpkinMC",
            ServerCore::Minestom => "Minestom",
            ServerCore::Spigot => "Spigot",
            ServerCore::Fabric => "Fabric",
            ServerCore::Quilt => "Quilt",
            ServerCore::Forge => "Forge",
            ServerCore::NeoForge => "NeoForge",
            ServerCore::Mohist => "Mohist",
            ServerCore::Arclight => "Arclight",
            ServerCore::Vanilla => "Vanilla",
            ServerCore::Velocity => "Velocity",
            ServerCore::BungeeCord => "BungeeCord",
            ServerCore::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CoreInfo {
    pub core: ServerCore,
    pub version: Option<String>,
    pub build: Option<String>,
}

impl CoreInfo {
    pub fn subtitle(&self) -> String {
        match (&self.version, &self.build) {
            (Some(v), Some(b)) => format!("{}  Build #{}", v, b),
            (None, Some(b)) => format!("Build #{}", b),
            (Some(v), None) => v.clone(),
            (None, None) => "Версия не определена".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub servers: Vec<ServerConfig>,
    pub selected_id: Option<String>,
    #[serde(default)]
    pub presets: Vec<ArgPreset>,
}

impl AppConfig {
    pub fn data_dir() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("localy.json").exists() || dir.join("mc-control.json").exists() {
                    return dir.to_path_buf();
                }
            }
        }
        if let Some(cfg_dir) = dirs::config_dir() {
            let localy_dir = cfg_dir.join("localy");
            let _ = fs::create_dir_all(&localy_dir);
            return localy_dir;
        }
        PathBuf::from(".")
    }

    pub fn config_path() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let portable = dir.join("localy.json");
                if portable.exists() {
                    return portable;
                }
                let legacy = dir.join("mc-control.json");
                if legacy.exists() {
                    return legacy;
                }
            }
        }
        if let Some(cfg_dir) = dirs::config_dir() {
            let localy_dir = cfg_dir.join("localy");
            let _ = fs::create_dir_all(&localy_dir);
            return localy_dir.join("config.json");
        }
        PathBuf::from("localy.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let text = fs::read_to_string(&path).ok().or_else(|| {
            let legacy = dirs::config_dir()?.join("mc-control").join("config.json");
            fs::read_to_string(legacy).ok()
        });
        if let Some(text) = text {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
                if cfg.selected_id.is_none() && !cfg.servers.is_empty() {
                    cfg.selected_id = Some(cfg.servers[0].id.clone());
                }
                return cfg;
            }
        }
        AppConfig::default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&path, json);
        }
    }
}

pub fn detect_launch_file(folder: &Path) -> Option<String> {
    let entries = fs::read_dir(folder).ok()?;
    let mut jars: Vec<String> = Vec::new();
    let mut scripts: Vec<String> = Vec::new();
    let mut pumpkin_exe: Option<String> = None;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_lowercase();
        if lower == "pumpkin.exe" {
            pumpkin_exe = Some(name.to_string());
        } else if lower.ends_with(".jar") {
            jars.push(name.to_string());
        } else if lower.ends_with(".bat") || lower.ends_with(".cmd") {
            scripts.push(name.to_string());
        }
    }

    if let Some(exe) = pumpkin_exe {
        return Some(exe);
    }

    const JAR_PRIORITIES: &[&str] = &[
        "paper",
        "purpur",
        "leaf",
        "canvas",
        "pufferfish",
        "divinemc",
        "patina",
        "folia",
        "spigot",
        "fabric-server",
        "fabric",
        "quilt",
        "neoforge",
        "forge",
        "mohist",
        "arclight",
        "minestom",
        "server",
    ];

    for prefix in JAR_PRIORITIES {
        if let Some(found) = jars
            .iter()
            .find(|j| j.to_lowercase().starts_with(prefix) && !j.to_lowercase().contains("installer"))
        {
            return Some(found.clone());
        }
    }

    if let Some(found) = jars
        .iter()
        .find(|j| !j.to_lowercase().contains("installer"))
    {
        return Some(found.clone());
    }

    for pref in ["start.bat", "run.bat", "start.cmd", "run.cmd"] {
        if let Some(found) = scripts.iter().find(|s| s.eq_ignore_ascii_case(pref)) {
            return Some(found.clone());
        }
    }

    scripts.first().cloned().or_else(|| jars.first().cloned())
}

pub fn classify_core_name(s: &str) -> Option<ServerCore> {
    let lower = s.to_lowercase();
    if lower.contains("leaf") {
        Some(ServerCore::Leaf)
    } else if lower.contains("canvas") {
        Some(ServerCore::CanvasMC)
    } else if lower.contains("pufferfish") {
        Some(ServerCore::Pufferfish)
    } else if lower.contains("patina") {
        Some(ServerCore::Patina)
    } else if lower.contains("divinemc") || lower.contains("divine") {
        Some(ServerCore::DivineMC)
    } else if lower.contains("folia") {
        Some(ServerCore::Folia)
    } else if lower.contains("purpur") {
        Some(ServerCore::Purpur)
    } else if lower.contains("pumpkin") {
        Some(ServerCore::PumpkinMC)
    } else if lower.contains("minestom") {
        Some(ServerCore::Minestom)
    } else if lower.contains("neoforge") {
        Some(ServerCore::NeoForge)
    } else if lower.contains("mohist") {
        Some(ServerCore::Mohist)
    } else if lower.contains("arclight") {
        Some(ServerCore::Arclight)
    } else if lower.contains("quilt") {
        Some(ServerCore::Quilt)
    } else if lower.contains("paper") {
        Some(ServerCore::Paper)
    } else if lower.contains("bungee") {
        Some(ServerCore::BungeeCord)
    } else if lower.contains("velocity") || lower.contains("waterfall") {
        Some(ServerCore::Velocity)
    } else if lower.contains("fabric") {
        Some(ServerCore::Fabric)
    } else if lower.contains("forge") {
        Some(ServerCore::Forge)
    } else if lower.contains("spigot")
        || lower.contains("craftbukkit")
        || lower.contains("bukkit")
    {
        Some(ServerCore::Spigot)
    } else if lower.contains("vanilla") || lower.contains("minecraft_server") {
        Some(ServerCore::Vanilla)
    } else {
        None
    }
}

pub fn detect_server_core(folder: &Path, launch_file: &str) -> ServerCore {
    if !launch_file.trim().is_empty() {
        if let Some(core) = classify_core_name(launch_file) {
            return core;
        }
    }

    if let Ok(entries) = fs::read_dir(folder) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.to_lowercase().ends_with(".jar") {
                        if let Some(core) = classify_core_name(name) {
                            return core;
                        }
                    }
                }
            }
        }
    }

    if let Ok(vh) = fs::read_to_string(folder.join("version_history.json")) {
        if let Some(core) = classify_core_name(&vh) {
            return core;
        }
    }

    if folder.join("config").join("leaf-global.yml").exists() || folder.join("leaf.yml").exists() {
        return ServerCore::Leaf;
    }
    if folder.join("config").join("divinemc.yml").exists() || folder.join("divinemc.yml").exists() {
        return ServerCore::DivineMC;
    }
    if folder.join("canvas.yml").exists()
        || folder.join("config").join("canvas-global.yml").exists()
    {
        return ServerCore::CanvasMC;
    }
    if folder.join("pufferfish.yml").exists() {
        return ServerCore::Pufferfish;
    }
    if folder.join("patina.yml").exists() {
        return ServerCore::Patina;
    }
    if folder.join("purpur.yml").exists() {
        return ServerCore::Purpur;
    }
    if folder.join("config").join("paper-global.yml").exists()
        || folder.join("paper.yml").exists()
    {
        return ServerCore::Paper;
    }
    if folder.join("velocity.toml").exists() || folder.join("waterfall.yml").exists() {
        return ServerCore::Velocity;
    }
    if folder.join("proxy.log.0").exists() || folder.join("locations.yml").exists() {
        return ServerCore::BungeeCord;
    }
    if folder.join(".fabric").exists()
        || folder.join("fabric-server-launcher.properties").exists()
    {
        return ServerCore::Fabric;
    }
    if folder.join("libraries").join("net").join("minecraftforge").exists()
        || folder.join("libraries").join("net").join("neoforged").exists()
        || folder.join("user_jvm_args.txt").exists()
    {
        return ServerCore::Forge;
    }
    if folder.join("spigot.yml").exists() || folder.join("bukkit.yml").exists() {
        return ServerCore::Spigot;
    }

    ServerCore::Unknown
}

pub fn detect_server_core_info_for_config(cfg: &ServerConfig) -> CoreInfo {
    let folder = Path::new(&cfg.folder);
    if let Some(ref hint) = cfg.core_hint {
        if let Some(core) = classify_core_name(hint) {
            let mut version = cfg.core_version_hint.clone();
            let mut build = cfg.core_build_hint.clone();

            let jar_mtime = fs::metadata(folder.join(&cfg.launch_file))
                .and_then(|m| m.modified())
                .ok();
            let vh_path = folder.join("version_history.json");
            let vh_mtime = fs::metadata(&vh_path).and_then(|m| m.modified()).ok();
            if matches!((vh_mtime, jar_mtime), (Some(v), Some(j)) if v >= j) {
                if let Ok(text) = fs::read_to_string(&vh_path) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(cur) = json.get("currentVersion").and_then(|v| v.as_str()) {
                            let (v, b) = parse_version_and_build_str(cur);
                            if v.is_some() {
                                version = v;
                            }
                            if b.is_some() {
                                build = b;
                            }
                        }
                    }
                }
            }

            return CoreInfo {
                core,
                version,
                build,
            };
        }
    }
    detect_server_core_info(folder, &cfg.launch_file)
}

pub fn detect_server_core_info(folder: &Path, launch_file: &str) -> CoreInfo {
    let core = detect_server_core(folder, launch_file);
    let mut version: Option<String> = None;
    let mut build: Option<String> = None;

    if let Ok(text) = fs::read_to_string(folder.join("version_history.json")) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(cur) = json.get("currentVersion").and_then(|v| v.as_str()) {
                let (v, b) = parse_version_and_build_str(cur);
                version = version.or(v);
                build = build.or(b);
            }
        }
    }

    if (version.is_none() || build.is_none()) && !launch_file.trim().is_empty() {
        let (v, b) = parse_version_and_build_str(launch_file);
        version = version.or(v);
        build = build.or(b);
    }

    if version.is_none() || build.is_none() {
        if let Ok(entries) = fs::read_dir(folder) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if name.to_lowercase().ends_with(".jar") {
                            let (v, b) = parse_version_and_build_str(name);
                            version = version.or(v);
                            build = build.or(b);
                            if version.is_some() && build.is_some() {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    CoreInfo {
        core,
        version,
        build,
    }
}

fn parse_version_and_build_str(raw: &str) -> (Option<String>, Option<String>) {
    let cleaned = raw.trim().trim_end_matches(".jar").trim_end_matches(".JAR");
    let mut version: Option<String> = None;
    let mut build: Option<String> = None;

    if let Some(mc_idx) = cleaned.find("MC:") {
        let rest = cleaned[mc_idx + 3..].trim_start();
        let ver: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if ver.contains('.') && ver.len() >= 3 {
            version = Some(ver);
        }
    }

    let tokens: Vec<&str> = cleaned
        .split(|c: char| matches!(c, '-' | '_' | ' ' | '(' | ')' | '/' | '@'))
        .filter(|t| !t.is_empty())
        .collect();

    for (idx, tok) in tokens.iter().enumerate() {
        let candidate = tok.trim_start_matches("mc.").trim_start_matches('v');
        if version.is_none() && looks_like_mc_version(candidate) {
            version = Some(candidate.to_string());
            if build.is_none() {
                if let Some(next) = tokens.get(idx + 1) {
                    let b = next.trim_start_matches('#');
                    if !b.is_empty() && b.len() <= 6 && b.chars().all(|c| c.is_ascii_digit()) {
                        build = Some(b.to_string());
                    }
                }
            }
        } else if build.is_none() {
            let lower = tok.to_lowercase();
            if matches!(
                lower.as_str(),
                "paper"
                    | "purpur"
                    | "pufferfish"
                    | "folia"
                    | "leaf"
                    | "canvas"
                    | "divinemc"
                    | "patina"
                    | "velocity"
                    | "build"
            ) {
                if let Some(next) = tokens.get(idx + 1) {
                    let b = next.trim_start_matches('#');
                    if !b.is_empty() && b.len() <= 6 && b.chars().all(|c| c.is_ascii_digit()) {
                        build = Some(b.to_string());
                    }
                }
            }
        }
    }

    (version, build)
}

fn looks_like_mc_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return false;
    }
    let Ok(first) = parts[0].parse::<u32>() else {
        return false;
    };
    if first != 1 && first != 2 && !(20..=99).contains(&first) {
        return false;
    }
    parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
}

pub fn read_server_properties_info(folder: &Path) -> (u16, u32) {
    let mut port: u16 = 25565;
    let mut max_players: u32 = 20;

    if let Ok(content) = fs::read_to_string(folder.join("server.properties")) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') || trimmed.is_empty() {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if key == "server-port" {
                    if let Ok(p) = val.parse::<u16>() {
                        port = p;
                    }
                } else if key == "max-players" {
                    if let Ok(m) = val.parse::<u32>() {
                        max_players = m;
                    }
                }
            }
        }
    }

    (port, max_players)
}

pub fn read_server_properties_text(folder: &Path) -> Option<String> {
    fs::read_to_string(folder.join("server.properties")).ok()
}

pub fn write_server_properties_text(folder: &Path, content: &str) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|e| format!("Не удалось создать папку: {}", e))?;
    fs::write(folder.join("server.properties"), content)
        .map_err(|e| format!("Ошибка записи server.properties: {}", e))
}

pub fn open_folder_in_explorer(folder: &str) {
    if !Path::new(folder).exists() {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let folder_owned = folder.to_string();
        std::thread::spawn(move || {
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;

            #[link(name = "shell32")]
            extern "system" {
                fn ShellExecuteW(
                    hwnd: *mut std::ffi::c_void,
                    lp_operation: *const u16,
                    lp_file: *const u16,
                    lp_parameters: *const u16,
                    lp_directory: *const u16,
                    n_show_cmd: i32,
                ) -> isize;
            }

            let op: Vec<u16> = OsStr::new("open")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let file: Vec<u16> = OsStr::new(&folder_owned)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();

            unsafe {
                let res = ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    file.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                );
                if res <= 32 {
                    let _ = std::process::Command::new("explorer")
                        .arg(&folder_owned)
                        .spawn();
                }
            }
        });
    }
}

pub fn total_system_ram_mb() -> u32 {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            dw_length: u32,
            dw_memory_load: u32,
            ull_total_phys: u64,
            ull_avail_phys: u64,
            ull_total_page_file: u64,
            ull_avail_page_file: u64,
            ull_total_virtual: u64,
            ull_avail_virtual: u64,
            ull_avail_extended_virtual: u64,
        }

        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
        }

        unsafe {
            let mut status: MemoryStatusEx = std::mem::zeroed();
            status.dw_length = std::mem::size_of::<MemoryStatusEx>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 && status.ull_total_phys > 0 {
                let mb = (status.ull_total_phys / (1024 * 1024)) as u32;
                let rounded_gb = ((mb as f64 / 1024.0).round() as u32).max(1);
                return rounded_gb.saturating_mul(1024);
            }
        }
    }
    16 * 1024
}

pub fn clamp_ram_args(args: &str, max_sys_mb: u32) -> String {
    let max_mb = max_sys_mb.max(1024);
    let max_gb = (max_mb / 1024).max(1);

    let mut tokens: Vec<String> = args.split_whitespace().map(|s| s.to_string()).collect();
    if tokens.is_empty() {
        return String::new();
    }

    let mut xms_idx: Option<(usize, u32, bool)> = None;
    let mut xmx_idx: Option<(usize, u32, bool)> = None;

    for (idx, tok) in tokens.iter_mut().enumerate() {
        let lower = tok.to_lowercase();
        let (prefix, rest) = if let Some(r) = lower.strip_prefix("-xms") {
            ("-Xms", r)
        } else if let Some(r) = lower.strip_prefix("-xmx") {
            ("-Xmx", r)
        } else {
            continue;
        };

        let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
        let Ok(val) = digits.parse::<u32>() else {
            continue;
        };
        if val == 0 {
            continue;
        }
        let upper_rest = rest.to_uppercase();
        let is_mb = upper_rest.ends_with("MB") || upper_rest.ends_with('M');
        let suffix_mb = if upper_rest.ends_with("MB") { "MB" } else { "M" };
        let suffix_gb = if upper_rest.ends_with("GB") { "GB" } else { "G" };

        let mut val_mb = if is_mb { val } else { val.saturating_mul(1024) };
        if val_mb > max_mb {
            val_mb = max_mb;
            if is_mb {
                *tok = format!("{}{}{}", prefix, max_mb, suffix_mb);
            } else {
                *tok = format!("{}{}{}", prefix, max_gb, suffix_gb);
            }
        }

        if prefix == "-Xms" {
            xms_idx = Some((idx, val_mb, is_mb));
        } else {
            xmx_idx = Some((idx, val_mb, is_mb));
        }
    }

    if let (Some((min_i, min_mb, min_is_mb)), Some((_, max_val_mb, _))) = (xms_idx, xmx_idx) {
        if min_mb > max_val_mb {
            let clamped_gb = (max_val_mb / 1024).max(1);
            if min_is_mb || max_val_mb < 1024 || max_val_mb % 1024 != 0 {
                tokens[min_i] = format!("-Xms{}M", max_val_mb);
            } else {
                tokens[min_i] = format!("-Xms{}G", clamped_gb);
            }
        }
    }

    tokens.join(" ")
}
