mod ansi;
mod log_parser;
mod slp;

use crate::config::{
    clamp_ram_args, detect_launch_file, detect_server_core_info_for_config,
    read_server_properties_info, total_system_ram_mb, ServerConfig,
};
use crate::java::{recommended_java_for_mc_version, resolve_java_executable};
use eframe::egui;
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_LOG_LINES: usize = 1500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Restarting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Command,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JavaIssue {
    Missing {
        server_id: Option<String>,
        recommended: u32,
    },
    Outdated {
        server_id: Option<String>,
        required: u32,
    },
    TooNew {
        server_id: Option<String>,
        recommended: u32,
    },
    Arch32Bit {
        server_id: Option<String>,
        recommended: u32,
    },
}

impl JavaIssue {
    pub fn target_java_version(&self) -> u32 {
        match *self {
            JavaIssue::Missing { recommended, .. } => recommended,
            JavaIssue::Outdated { required, .. } => required,
            JavaIssue::TooNew { recommended, .. } => recommended,
            JavaIssue::Arch32Bit { recommended, .. } => recommended,
        }
    }

    pub fn server_id(&self) -> Option<&str> {
        match self {
            JavaIssue::Missing { server_id, .. }
            | JavaIssue::Outdated { server_id, .. }
            | JavaIssue::TooNew { server_id, .. }
            | JavaIssue::Arch32Bit { server_id, .. } => server_id.as_deref(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogLine {
    pub text: String,
    pub level: LogLevel,
    pub spans: Option<Vec<(String, Option<[u8; 3]>)>>,
}

pub struct ServerRuntime {
    pub status: ServerStatus,
    pub logs: VecDeque<LogLine>,
    pub online_players: u32,
    pub max_players: u32,
    pub server_port: u16,
    pub tps: f32,
    pub mspt: f32,
    pub pid: Option<u32>,
    pub stdin: Option<ChildStdin>,
    pub pending_restart: bool,
    pub auto_fix_attempted: bool,
    pub pending_auto_fix_lines: Vec<String>,
    pub java_issue: Option<JavaIssue>,
    pub last_slp_check: Instant,
    pub last_console_tps: Option<Instant>,
    pub slp_in_flight: bool,
    pub log_version: u64,
}

impl Default for ServerRuntime {
    fn default() -> Self {
        Self {
            status: ServerStatus::Stopped,
            logs: VecDeque::new(),
            online_players: 0,
            max_players: 20,
            server_port: 25565,
            tps: 0.0,
            mspt: 0.0,
            pid: None,
            stdin: None,
            pending_restart: false,
            auto_fix_attempted: false,
            pending_auto_fix_lines: Vec::new(),
            java_issue: None,
            last_slp_check: Instant::now() - Duration::from_secs(10),
            last_console_tps: None,
            slp_in_flight: false,
            log_version: 0,
        }
    }
}

impl ServerRuntime {
    pub fn push_log(&mut self, text: String, level: LogLevel) {
        self.push_log_with_spans(text, level, None);
    }

    pub fn push_log_with_spans(
        &mut self,
        text: String,
        level: LogLevel,
        spans: Option<Vec<(String, Option<[u8; 3]>)>>,
    ) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(LogLine { text, level, spans });
        self.log_version = self.log_version.wrapping_add(1);
    }
}

pub struct ServerManager {
    runtimes: HashMap<String, Arc<Mutex<ServerRuntime>>>,
}

impl ServerManager {
    pub fn new() -> Self {
        Self {
            runtimes: HashMap::new(),
        }
    }

    pub fn runtime_for(&mut self, cfg: &ServerConfig) -> Arc<Mutex<ServerRuntime>> {
        self.runtimes
            .entry(cfg.id.clone())
            .or_insert_with(|| {
                let mut rt = ServerRuntime::default();
                let (port, max_p) = read_server_properties_info(Path::new(&cfg.folder));
                rt.server_port = port;
                rt.max_players = max_p;
                Arc::new(Mutex::new(rt))
            })
            .clone()
    }

    pub fn get_runtime(&self, id: &str) -> Option<Arc<Mutex<ServerRuntime>>> {
        self.runtimes.get(id).cloned()
    }

    pub fn refresh_max_players(&mut self, cfg: &ServerConfig) {
        let (port, max_p) = read_server_properties_info(Path::new(&cfg.folder));
        if let Some(rt_arc) = self.runtimes.get(&cfg.id) {
            if let Ok(mut rt) = rt_arc.lock() {
                rt.server_port = port;
                rt.max_players = max_p;
            }
        }
    }

    pub fn remove_server(&mut self, id: &str) {
        if let Some(rt_arc) = self.runtimes.remove(id) {
            if let Ok(mut rt) = rt_arc.lock() {
                rt.pending_restart = false;
                if let Some(pid) = rt.pid.take() {
                    thread::spawn(move || force_kill_tree(pid));
                }
            }
        }
    }

    pub fn stop_and_delete_folder(&mut self, id: &str, folder: String) {
        let pid_opt = self.runtimes.remove(id).and_then(|rt_arc| {
            rt_arc.lock().ok().and_then(|mut rt| {
                rt.pending_restart = false;
                rt.stdin = None;
                rt.status = ServerStatus::Stopped;
                rt.pid.take()
            })
        });

        thread::spawn(move || {
            if let Some(pid) = pid_opt {
                force_kill_tree(pid);
                thread::sleep(Duration::from_millis(350));
            }
            let path = Path::new(&folder);
            if path.exists() {
                for _ in 0..5 {
                    if std::fs::remove_dir_all(path).is_ok() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(250));
                }
            }
        });
    }

    pub fn start_server(&mut self, cfg: &ServerConfig, ctx: egui::Context) {
        let rt_arc = self.runtime_for(cfg);
        if let Ok(mut rt) = rt_arc.lock() {
            rt.auto_fix_attempted = false;
            rt.pending_auto_fix_lines.clear();
            rt.java_issue = None;
        }
        start_server_with_runtime(rt_arc, cfg.clone(), ctx);
    }

    pub fn take_java_issue(&self, servers: &[ServerConfig]) -> Option<JavaIssue> {
        for cfg in servers {
            if let Some(rt_arc) = self.runtimes.get(&cfg.id) {
                if let Ok(mut rt) = rt_arc.lock() {
                    if let Some(issue) = rt.java_issue.take() {
                        return Some(issue);
                    }
                }
            }
        }
        None
    }

    pub fn stop_server(&mut self, cfg: &ServerConfig, ctx: egui::Context) {
        let rt_arc = self.runtime_for(cfg);
        let mut force_pid = None;
        if let Ok(mut rt) = rt_arc.lock() {
            rt.pending_restart = false;
            match rt.status {
                ServerStatus::Stopped => return,
                ServerStatus::Starting | ServerStatus::Running => {
                    rt.status = ServerStatus::Stopping;
                    if let Some(ref mut stdin) = rt.stdin {
                        let _ = stdin.write_all(b"stop\n");
                        let _ = stdin.flush();
                        rt.push_log(
                            "[localy] Отправлена команда stop... (нажмите STOP повторно для принудительного завершения)"
                                .to_string(),
                            LogLevel::System,
                        );
                    } else {
                        force_pid = rt.pid;
                    }
                }
                ServerStatus::Stopping | ServerStatus::Restarting => {
                    force_pid = rt.pid;
                    rt.push_log(
                        "[localy] Принудительное завершение процесса...".to_string(),
                        LogLevel::Warn,
                    );
                }
            }
        }
        if let Some(pid) = force_pid {
            thread::spawn(move || force_kill_tree(pid));
        }
        ctx.request_repaint();
    }

    pub fn restart_server(&mut self, cfg: &ServerConfig, ctx: egui::Context) {
        let rt_arc = self.runtime_for(cfg);
        let status = rt_arc
            .lock()
            .map(|rt| rt.status)
            .unwrap_or(ServerStatus::Stopped);

        match status {
            ServerStatus::Stopped => start_server_with_runtime(rt_arc, cfg.clone(), ctx),
            ServerStatus::Starting | ServerStatus::Running => {
                if let Ok(mut rt) = rt_arc.lock() {
                    rt.pending_restart = true;
                    rt.status = ServerStatus::Restarting;
                    if let Some(ref mut stdin) = rt.stdin {
                        let _ = stdin.write_all(b"stop\n");
                        let _ = stdin.flush();
                        rt.push_log(
                            "[localy] Перезапуск: отправлена команда stop...".to_string(),
                            LogLevel::System,
                        );
                    } else if let Some(pid) = rt.pid {
                        thread::spawn(move || force_kill_tree(pid));
                    }
                }
                ctx.request_repaint();
            }
            ServerStatus::Stopping => {
                if let Ok(mut rt) = rt_arc.lock() {
                    rt.pending_restart = true;
                    rt.status = ServerStatus::Restarting;
                }
                ctx.request_repaint();
            }
            ServerStatus::Restarting => {}
        }
    }

    pub fn send_command(&mut self, cfg: &ServerConfig, cmd: &str, ctx: egui::Context) {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }
        let lower_cmd = trimmed.trim_start_matches('/').to_lowercase();
        if lower_cmd == "restart" || lower_cmd == "spigot:restart" {
            self.restart_server(cfg, ctx);
            return;
        }

        let rt_arc = self.runtime_for(cfg);
        if let Ok(mut rt) = rt_arc.lock() {
            if let Some(ref mut stdin) = rt.stdin {
                let line = format!("{}\n", trimmed);
                if stdin.write_all(line.as_bytes()).is_ok() {
                    let _ = stdin.flush();
                    rt.push_log(format!("> {}", trimmed), LogLevel::Command);
                } else {
                    rt.push_log(
                        "[localy] Не удалось отправить команду в консоль сервера.".to_string(),
                        LogLevel::Error,
                    );
                }
            } else {
                rt.push_log("[localy] Сервер не запущен.".to_string(), LogLevel::System);
            }
        }
        ctx.request_repaint();
    }

    pub fn tick_slp(&mut self, servers: &[ServerConfig], ctx: egui::Context) {
        let now = Instant::now();
        for cfg in servers {
            let Some(rt_arc) = self.runtimes.get(&cfg.id).cloned() else {
                continue;
            };
            let ping_target = rt_arc
                .lock()
                .ok()
                .and_then(|mut rt| {
                    if rt.status == ServerStatus::Running
                        && !rt.slp_in_flight
                        && now.duration_since(rt.last_slp_check) >= Duration::from_secs(3)
                    {
                        rt.slp_in_flight = true;
                        rt.last_slp_check = now;
                        Some(rt.server_port)
                    } else {
                        None
                    }
                });

            let Some(port) = ping_target else {
                continue;
            };

            let ctx_clone = ctx.clone();
            thread::spawn(move || {
                let start = Instant::now();
                let ping_res = slp::ping_localhost(port);
                let ping_ms = start.elapsed().as_secs_f32() * 1000.0;
                if let Ok(mut rt) = rt_arc.lock() {
                    rt.slp_in_flight = false;
                    if let Some((online, max)) = ping_res {
                        if rt.status == ServerStatus::Running {
                            rt.online_players = online;
                            rt.max_players = max;
                            let console_fresh = rt
                                .last_console_tps
                                .map(|t| t.elapsed() < Duration::from_secs(15))
                                .unwrap_or(false);
                            if !console_fresh {
                                let sample = ping_ms.clamp(0.1, 250.0);
                                rt.mspt = if rt.mspt <= 0.0 {
                                    sample
                                } else {
                                    rt.mspt * 0.6 + sample * 0.4
                                };
                                rt.tps = if rt.mspt > 50.0 {
                                    (1000.0 / rt.mspt).clamp(0.0, 20.0)
                                } else {
                                    20.0
                                };
                            }
                        }
                    }
                }
                ctx_clone.request_repaint();
            });
        }
    }

    pub fn next_slp_poll_delay(&self, servers: &[ServerConfig]) -> Option<Duration> {
        let now = Instant::now();
        let interval = Duration::from_secs(3);
        let mut soonest: Option<Duration> = None;
        for cfg in servers {
            let Some(rt_arc) = self.runtimes.get(&cfg.id) else {
                continue;
            };
            if let Ok(rt) = rt_arc.lock() {
                if rt.status == ServerStatus::Running {
                    let rem = interval
                        .saturating_sub(now.duration_since(rt.last_slp_check))
                        .max(Duration::from_millis(200));
                    soonest = Some(match soonest {
                        Some(prev) => prev.min(rem),
                        None => rem,
                    });
                }
            }
        }
        soonest
    }

    pub fn shutdown_all(&self) {
        let mut graceful_pids = Vec::new();
        let mut immediate_pids = Vec::new();
        for rt_arc in self.runtimes.values() {
            if let Ok(mut rt) = rt_arc.lock() {
                rt.pending_restart = false;
                match rt.status {
                    ServerStatus::Stopped => {}
                    ServerStatus::Starting => {
                        if let Some(pid) = rt.pid {
                            immediate_pids.push(pid);
                        }
                    }
                    ServerStatus::Running | ServerStatus::Stopping | ServerStatus::Restarting => {
                        if let Some(ref mut stdin) = rt.stdin {
                            let _ = stdin.write_all(b"stop\n");
                            let _ = stdin.flush();
                        }
                        if let Some(pid) = rt.pid {
                            graceful_pids.push((Arc::clone(rt_arc), pid));
                        }
                    }
                }
            }
        }

        let mut killers = Vec::new();
        for pid in immediate_pids {
            killers.push(thread::spawn(move || force_kill_tree(pid)));
        }

        if !graceful_pids.is_empty() {
            let deadline = Instant::now() + Duration::from_millis(900);
            while Instant::now() < deadline {
                let still_running = graceful_pids.iter().any(|(rt_arc, _)| {
                    rt_arc
                        .lock()
                        .map(|rt| rt.status != ServerStatus::Stopped)
                        .unwrap_or(false)
                });
                if !still_running {
                    break;
                }
                thread::sleep(Duration::from_millis(30));
            }

            for (rt_arc, pid) in graceful_pids {
                let alive = rt_arc
                    .lock()
                    .map(|rt| rt.status != ServerStatus::Stopped)
                    .unwrap_or(false);
                if alive {
                    killers.push(thread::spawn(move || force_kill_tree(pid)));
                }
            }
        }

        for handle in killers {
            let _ = handle.join();
        }
    }
}

fn start_server_with_runtime(
    rt_arc: Arc<Mutex<ServerRuntime>>,
    cfg: ServerConfig,
    ctx: egui::Context,
) {
    {
        let Ok(mut rt) = rt_arc.lock() else { return };
        if !matches!(rt.status, ServerStatus::Stopped | ServerStatus::Restarting) {
            return;
        }
        let (port, max_p) = read_server_properties_info(Path::new(&cfg.folder));
        rt.server_port = port;
        rt.max_players = max_p;
        rt.online_players = 0;
        rt.pending_restart = false;
    }

    let folder_path = Path::new(&cfg.folder);
    if cfg.folder.trim().is_empty() || !folder_path.exists() {
        if let Ok(mut rt) = rt_arc.lock() {
            rt.push_log(
                format!(
                    "[localy] Папка сервера не найдена: \"{}\". Проверьте путь в настройках.",
                    cfg.folder
                ),
                LogLevel::Error,
            );
        }
        ctx.request_repaint();
        return;
    }

    let (mut command, launch_desc) = match build_launch_command(&cfg) {
        Ok(pair) => pair,
        Err(msg) => {
            if let Ok(mut rt) = rt_arc.lock() {
                rt.push_log(format!("[localy] {}", msg), LogLevel::Error);
            }
            ctx.request_repaint();
            return;
        }
    };

    command
        .current_dir(folder_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    command.creation_flags(CREATE_NO_WINDOW);

    if let Ok(mut rt) = rt_arc.lock() {
        rt.status = ServerStatus::Starting;
        rt.push_log(format!("[localy] Запуск: {}", launch_desc), LogLevel::System);
    }
    ctx.request_repaint();

    let mc_version = detect_server_core_info_for_config(&cfg).version;
    let rec_java = mc_version
        .as_deref()
        .map(recommended_java_for_mc_version)
        .unwrap_or(21);

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            let is_missing_java = e.kind() == std::io::ErrorKind::NotFound
                && !cfg.launch_file.to_lowercase().ends_with(".exe");
            if let Ok(mut rt) = rt_arc.lock() {
                rt.status = ServerStatus::Stopped;
                if is_missing_java {
                    rt.java_issue = Some(JavaIssue::Missing {
                        server_id: Some(cfg.id.clone()),
                        recommended: rec_java,
                    });
                }
                rt.push_log(
                    format!(
                        "[localy] Ошибка запуска ({}): {}. Убедитесь, что Java установлена и путь указан верно.",
                        launch_desc, e
                    ),
                    LogLevel::Error,
                );
            }
            ctx.request_repaint();
            return;
        }
    };

    let pid = child.id();
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    if let Ok(mut rt) = rt_arc.lock() {
        rt.pid = Some(pid);
        rt.stdin = stdin;
    }

    if let Some(out) = stdout {
        let rt_clone = Arc::clone(&rt_arc);
        let ctx_clone = ctx.clone();
        let sid = cfg.id.clone();
        let ver = mc_version.clone();
        thread::spawn(move || read_stream(out, rt_clone, ctx_clone, false, sid, ver));
    }

    if let Some(err) = stderr {
        let rt_clone = Arc::clone(&rt_arc);
        let ctx_clone = ctx.clone();
        let sid = cfg.id.clone();
        let ver = mc_version.clone();
        thread::spawn(move || read_stream(err, rt_clone, ctx_clone, true, sid, ver));
    }

    let rt_wait = Arc::clone(&rt_arc);
    let ctx_wait = ctx.clone();
    let cfg_wait = cfg.clone();
    thread::spawn(move || {
        let exit_status = child.wait();
        thread::sleep(Duration::from_millis(120));

        let (mut should_restart, pending_fix_lines, fix_already_used) = {
            if let Ok(mut rt) = rt_wait.lock() {
                rt.status = ServerStatus::Stopped;
                rt.pid = None;
                rt.stdin = None;
                rt.online_players = 0;
                rt.tps = 0.0;
                rt.mspt = 0.0;
                let code_str = match exit_status {
                    Ok(s) => match s.code() {
                        Some(c) => format!("код {}", c),
                        None => "завершён".to_string(),
                    },
                    Err(_) => "завершён".to_string(),
                };
                rt.push_log(
                    format!("[localy] Сервер остановлен ({}).", code_str),
                    LogLevel::System,
                );
                let restart = rt.pending_restart;
                rt.pending_restart = false;
                let lines = std::mem::take(&mut rt.pending_auto_fix_lines);
                let used = rt.auto_fix_attempted;
                (restart, lines, used)
            } else {
                (false, Vec::new(), true)
            }
        };

        if !fix_already_used && !pending_fix_lines.is_empty() {
            let folder = Path::new(&cfg_wait.folder);
            for line in &pending_fix_lines {
                if let Some(fix_note) = try_auto_fix_config_error(folder, line) {
                    if let Ok(mut rt) = rt_wait.lock() {
                        rt.auto_fix_attempted = true;
                        rt.status = ServerStatus::Restarting;
                        rt.push_log(fix_note, LogLevel::System);
                    }
                    should_restart = true;
                    break;
                }
            }
        }
        ctx_wait.request_repaint();

        if should_restart {
            thread::sleep(Duration::from_millis(500));
            start_server_with_runtime(rt_wait, cfg_wait, ctx_wait);
        }
    });
}

fn build_launch_command(cfg: &ServerConfig) -> Result<(Command, String), String> {
    if !cfg.custom_command.trim().is_empty() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", cfg.custom_command.trim()]);
        return Ok((cmd, cfg.custom_command.trim().to_string()));
    }

    let folder = Path::new(&cfg.folder);
    let target = if !cfg.launch_file.trim().is_empty() {
        cfg.launch_file.trim().to_string()
    } else {
        detect_launch_file(folder).ok_or_else(|| {
            "В папке не найден .jar или .bat файл сервера. Поместите server.jar в папку или выберите файл в настройках.".to_string()
        })?
    };

    let lower = target.to_lowercase();
    if lower.ends_with(".exe") {
        return Ok((Command::new(folder.join(&target)), target));
    }
    if lower.ends_with(".bat") || lower.ends_with(".cmd") {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", &target]);
        return Ok((cmd, format!("cmd /C {}", target)));
    }

    let java = resolve_java_executable(&cfg.java_path);

    let max_sys_mb = total_system_ram_mb();
    let clamped_extra = clamp_ram_args(&cfg.extra_args, max_sys_mb);
    let extra_tokens: Vec<&str> = clamped_extra.split_whitespace().collect();
    let extra_has_xms = extra_tokens
        .iter()
        .any(|t| t.to_lowercase().starts_with("-xms"));
    let extra_has_xmx = extra_tokens
        .iter()
        .any(|t| t.to_lowercase().starts_with("-xmx"));

    let mut cmd = Command::new(&java);
    let mut desc_parts = vec![java];

    if !extra_has_xms && !cfg.min_ram.trim().is_empty() {
        let arg = format!("-Xms{}", normalize_and_clamp_jvm_ram(&cfg.min_ram, max_sys_mb));
        cmd.arg(&arg);
        desc_parts.push(arg);
    }
    if !extra_has_xmx && !cfg.max_ram.trim().is_empty() {
        let arg = format!("-Xmx{}", normalize_and_clamp_jvm_ram(&cfg.max_ram, max_sys_mb));
        cmd.arg(&arg);
        desc_parts.push(arg);
    }

    cmd.arg("-Dfile.encoding=UTF-8");
    cmd.arg("-Dterminal.jline=false");
    cmd.arg("-Dterminal.ansi=true");
    cmd.arg("-Djansi.passthrough=true");
    cmd.env("TERM", "xterm-256color");

    for part in extra_tokens {
        let low = part.to_lowercase();
        let final_arg = if let Some(rest) = low.strip_prefix("-xms") {
            format!("-Xms{}", normalize_and_clamp_jvm_ram(rest, max_sys_mb))
        } else if let Some(rest) = low.strip_prefix("-xmx") {
            format!("-Xmx{}", normalize_and_clamp_jvm_ram(rest, max_sys_mb))
        } else {
            part.to_string()
        };
        cmd.arg(&final_arg);
        desc_parts.push(final_arg);
    }

    cmd.arg("-jar").arg(&target).arg("nogui");
    desc_parts.push("-jar".to_string());
    desc_parts.push(target);
    desc_parts.push("nogui".to_string());

    Ok((cmd, desc_parts.join(" ")))
}

fn normalize_and_clamp_jvm_ram(raw: &str, max_sys_mb: u32) -> String {
    let t = raw.trim().to_uppercase();
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    let Ok(val) = digits.parse::<u32>() else {
        return t;
    };
    if t.ends_with("MB") || t.ends_with('M') {
        format!("{}M", val.clamp(1, max_sys_mb))
    } else {
        let max_gb = (max_sys_mb / 1024).max(1);
        format!("{}G", val.clamp(1, max_gb))
    }
}

fn read_stream<R: std::io::Read>(
    stream: R,
    rt_arc: Arc<Mutex<ServerRuntime>>,
    ctx: egui::Context,
    is_stderr: bool,
    server_id: String,
    mc_version: Option<String>,
) {
    let mut reader = BufReader::new(stream);
    let mut raw_buf = Vec::with_capacity(256);
    let mut last_repaint = Instant::now() - Duration::from_secs(1);

    loop {
        raw_buf.clear();
        match reader.read_until(b'\n', &mut raw_buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                while raw_buf.ends_with(b"\n") || raw_buf.ends_with(b"\r") {
                    raw_buf.pop();
                }
                let decoded = log_parser::decode_bytes(&raw_buf);
                let (clean, spans) = ansi::parse_colored_spans(&decoded);
                if clean.is_empty() {
                    continue;
                }

                let has_colors = spans.iter().any(|(_, c)| c.is_some());
                let spans_opt = if has_colors { Some(spans) } else { None };
                let level = log_parser::classify_level(&clean, is_stderr);

                if let Ok(mut rt) = rt_arc.lock() {
                    if rt.status == ServerStatus::Starting && !clean.contains('<') {
                        let ready = clean.contains("For help, type")
                            || (clean.contains("Done (") && clean.contains("s)!"))
                            || clean.contains("Started Pumpkin")
                            || clean.contains("Server is now running")
                            || clean.contains("You can now connect");
                        if ready {
                            rt.status = ServerStatus::Running;
                            rt.tps = 20.0;
                            rt.mspt = 0.0;
                            rt.last_slp_check = Instant::now() - Duration::from_secs(10);
                        }
                    }

                    if rt.java_issue.is_none() && !clean.contains('<') {
                        if let Some(issue) =
                            detect_java_issue(&clean, Some(&server_id), mc_version.as_deref())
                        {
                            rt.java_issue = Some(issue);
                        }
                    }

                    if !rt.auto_fix_attempted
                        && rt.status != ServerStatus::Stopping
                        && !clean.contains('<')
                        && looks_like_auto_fix_prompt(&clean)
                    {
                        rt.pending_auto_fix_lines.push(clean.clone());
                    }

                    if rt.status != ServerStatus::Stopping && !clean.contains('<') {
                        let restarting = clean.contains("Attempting to restart")
                            || clean.contains("Restarting server")
                            || (clean.contains("Startup script")
                                && clean.contains("Stopping server"));
                        if restarting {
                            rt.pending_restart = true;
                            rt.status = ServerStatus::Restarting;
                        }
                    }

                    if let Some((tps, mspt)) = log_parser::parse_tps_mspt(&clean) {
                        if let Some(t) = tps {
                            rt.tps = t.clamp(0.0, 20.0);
                        }
                        if let Some(m) = mspt {
                            rt.mspt = m.max(0.0);
                        }
                        rt.last_console_tps = Some(Instant::now());
                    }

                    if clean.contains("joined the game") && !clean.contains('<') {
                        rt.online_players = rt.online_players.saturating_add(1);
                    } else if clean.contains("left the game") && !clean.contains('<') {
                        rt.online_players = rt.online_players.saturating_sub(1);
                    } else if let Some((online, max)) = log_parser::parse_list_output(&clean) {
                        rt.online_players = online;
                        rt.max_players = max;
                    }

                    rt.push_log_with_spans(clean, level, spans_opt);
                }
                let now = Instant::now();
                if now.duration_since(last_repaint) >= Duration::from_millis(33) {
                    last_repaint = now;
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(33));
                }
            }
        }
    }
    ctx.request_repaint();
}

fn looks_like_auto_fix_prompt(line: &str) -> bool {
    let lower = line.to_lowercase();
    if lower.contains("agree to the eula") || lower.contains("go to eula.txt") {
        return true;
    }
    lower.contains("true")
        && (lower.contains(".yml")
            || lower.contains(".yaml")
            || lower.contains(".properties")
            || lower.contains(".toml")
            || lower.contains(".txt"))
        && (lower.contains("set ")
            || lower.contains("enable")
            || lower.contains("change ")
            || lower.contains("agree")
            || lower.contains("accept"))
}

fn try_auto_fix_config_error(folder: &Path, line: &str) -> Option<String> {
    let lower = line.to_lowercase();

    if lower.contains("agree to the eula") || lower.contains("go to eula.txt") {
        let eula_path = folder.join("eula.txt");
        let new_content = if let Ok(existing) = std::fs::read_to_string(&eula_path) {
            let mut found = false;
            let mut lines: Vec<String> = existing
                .lines()
                .map(|l| {
                    let t = l.trim().to_lowercase();
                    if t.starts_with("eula=") || t.starts_with("eula =") {
                        found = true;
                        "eula=true".to_string()
                    } else {
                        l.to_string()
                    }
                })
                .collect();
            if !found {
                lines.push("eula=true".to_string());
            }
            format!("{}\n", lines.join("\n"))
        } else {
            "eula=true\n".to_string()
        };
        if std::fs::write(&eula_path, new_content).is_ok() {
            return Some(
                "[localy] EULA принята автоматически (eula.txt -> eula=true), перезапуск..."
                    .to_string(),
            );
        }
    }

    if lower.contains("true")
        && (lower.contains("set ")
            || lower.contains("enable")
            || lower.contains("change ")
            || lower.contains("agree")
            || lower.contains("accept"))
    {
        for raw_tok in line.split_whitespace() {
            let tok = raw_tok.trim_matches(|c: char| {
                matches!(
                    c,
                    '"' | '\'' | '`' | '(' | ')' | '[' | ']' | ',' | '.' | ';' | ':'
                )
            });
            let tl = tok.to_lowercase();
            let is_cfg = tl.ends_with(".yml")
                || tl.ends_with(".yaml")
                || tl.ends_with(".properties")
                || tl.ends_with(".toml")
                || tl.ends_with(".txt");
            if !is_cfg {
                continue;
            }
            for path in [folder.join(tok), folder.join("config").join(tok)] {
                if !path.is_file() {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let mentioned_keys: Vec<String> = line
                        .split(|c: char| matches!(c, ' ' | '"' | '\'' | '`' | '(' | ')' | ','))
                        .filter(|w| {
                            !w.is_empty()
                                && (w.contains('-') || w.contains('_') || w.contains('.'))
                        })
                        .map(|w| w.to_lowercase())
                        .collect();

                    let mut changed = false;
                    let updated: Vec<String> = content
                        .lines()
                        .map(|l| {
                            let trim = l.trim();
                            if trim.starts_with('#') || trim.is_empty() {
                                return l.to_string();
                            }
                            let low_l = trim.to_lowercase();
                            let matches_key = mentioned_keys.iter().any(|k| {
                                let last_seg = k.rsplit('.').next().unwrap_or(k);
                                low_l.starts_with(&format!("{}:", last_seg))
                                    || low_l.starts_with(&format!("{}=", last_seg))
                            }) || low_l.starts_with("eula=")
                                || low_l.starts_with("accept:")
                                || low_l.starts_with("agree:");
                            if matches_key
                                && (low_l.ends_with("false") || low_l.ends_with("false;"))
                            {
                                changed = true;
                                if let Some(pos) = l.rfind("false") {
                                    return format!("{}true{}", &l[..pos], &l[pos + 5..]);
                                }
                            }
                            l.to_string()
                        })
                        .collect();

                    if changed
                        && std::fs::write(&path, format!("{}\n", updated.join("\n"))).is_ok()
                    {
                        return Some(format!(
                            "[localy] Автоматически включено true в {}, перезапуск...",
                            tok
                        ));
                    }
                }
            }
        }
    }

    None
}

fn extract_java_version_number(lower: &str) -> Option<u32> {
    let parse_ver_prefix = |s: &str| -> Option<u32> {
        let trimmed = s.trim_start_matches(|c: char| matches!(c, 'v' | 'V' | '(' | '\'' | '"'));
        let num_str = if let Some(after_1dot) = trimmed.strip_prefix("1.") {
            after_1dot
        } else {
            trimmed
        };
        let digits: String = num_str.chars().take_while(|c| c.is_ascii_digit()).collect();
        let ver = digits.parse::<u32>().ok()?;
        if (7..=40).contains(&ver) {
            Some(ver)
        } else {
            None
        }
    };

    for prefix in ["java ", "jre ", "jdk "] {
        let mut scan = lower;
        while let Some(idx) = scan.find(prefix) {
            let rest = &scan[idx + prefix.len()..];
            if let Some(ver) = parse_ver_prefix(rest) {
                return Some(ver);
            }
            scan = rest;
        }
    }

    if lower.contains("java") {
        for prefix in ["with version ", "requires version "] {
            if let Some(idx) = lower.find(prefix) {
                if let Some(ver) = parse_ver_prefix(&lower[idx + prefix.len()..]) {
                    return Some(ver);
                }
            }
        }
    }

    None
}

fn detect_java_issue(
    line: &str,
    server_id: Option<&str>,
    mc_version: Option<&str>,
) -> Option<JavaIssue> {
    let lower = line.to_lowercase();
    if lower.contains("will require") || lower.contains("in the future") {
        return None;
    }
    let fallback_rec = mc_version.map(recommended_java_for_mc_version).unwrap_or(21);

    let is_arch_32 = lower.contains("could not reserve enough space for")
        || (lower.contains("invalid maximum heap size")
            && lower.contains("exceeds the maximum representable size"));
    if is_arch_32 {
        return Some(JavaIssue::Arch32Bit {
            server_id: server_id.map(|s| s.to_string()),
            recommended: fallback_rec,
        });
    }

    let is_too_new = lower.contains("appclassloader cannot be cast to")
        || lower.contains("unsupported class file major version")
        || lower.contains("inaccessibleobjectexception")
        || (lower.contains("module java.base does not") && lower.contains("opens"))
        || lower.contains("only up to java")
        || lower.contains("maximum supported java")
        || lower.contains("java version is too new")
        || lower.contains("you are running an unsupported java version")
        || lower.contains("not supported on java")
        || lower.contains("not compatible with java");

    if is_too_new {
        let rec = if lower.contains("appclassloader cannot be cast to") {
            8
        } else if lower.contains("only up to java") || lower.contains("maximum supported java") {
            extract_java_version_number(&lower)
                .or_else(|| mc_version.map(recommended_java_for_mc_version))
                .unwrap_or(17)
        } else if let Some(ver) = mc_version {
            recommended_java_for_mc_version(ver)
        } else {
            17
        };
        return Some(JavaIssue::TooNew {
            server_id: server_id.map(|s| s.to_string()),
            recommended: rec,
        });
    }

    let is_outdated = lower.contains("unsupportedclassversionerror")
        || lower.contains("compiled by a more recent version of the java runtime")
        || lower.contains("unsupported major.minor version")
        || lower.contains("unsupported java detected")
        || lower.contains("outdated java")
        || lower.contains("please update java")
        || lower.contains("download java ")
        || (!lower.contains("plugin")
            && lower.contains("java")
            && (lower.contains("requires ")
                || lower.contains("at least java")
                || lower.contains("or above")
                || lower.contains("or higher")
                || lower.contains("or newer")
                || lower.contains("or later")
                || lower.contains("must be run with java")
                || lower.contains("must run on java")
                || lower.contains("needs java")));

    if !is_outdated {
        return None;
    }

    let mut required = None;

    if let Some(idx) = lower.find("class file version ") {
        let rest = &lower[idx + "class file version ".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(cfv) = digits.parse::<u32>() {
            if cfv >= 52 {
                required = Some(cfv - 44);
            }
        }
    }

    if required.is_none() {
        if let Some(idx) = lower.find("major.minor version ") {
            let rest = &lower[idx + "major.minor version ".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(cfv) = digits.parse::<u32>() {
                if cfv >= 52 {
                    required = Some(cfv - 44);
                }
            }
        }
    }

    if required.is_none() {
        required = extract_java_version_number(&lower);
    }

    Some(JavaIssue::Outdated {
        server_id: server_id.map(|s| s.to_string()),
        required: required.unwrap_or(fallback_rec),
    })
}

fn force_kill_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_java_issues_from_stderr() {
        let outdated = "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: net/minecraft/bundler/Main has been compiled by a more recent version of the Java Runtime (class file version 69.0), this version of the Java Runtime only recognizes class file versions up to 52.0";
        assert_eq!(
            detect_java_issue(outdated, None, Some("26.3")),
            Some(JavaIssue::Outdated {
                server_id: None,
                required: 25
            })
        );
        assert_eq!(
            detect_java_issue("Paper requires Java 21 or above", None, None),
            Some(JavaIssue::Outdated {
                server_id: None,
                required: 21
            })
        );
        assert_eq!(
            detect_java_issue(
                "Minecraft 1.19 requires running the server with Java 17 or above. Download Java 17 (or above) from https://adoptium.net/",
                None,
                None
            ),
            Some(JavaIssue::Outdated {
                server_id: None,
                required: 17
            })
        );
        assert_eq!(
            detect_java_issue(
                "Unsupported Java detected (52.0). This version of Minecraft requires at least Java 17.",
                None,
                None
            ),
            Some(JavaIssue::Outdated {
                server_id: None,
                required: 17
            })
        );
        assert_eq!(
            detect_java_issue(
                "Unsupported Java detected (65.0). Only up to Java 21 is supported.",
                None,
                None
            ),
            Some(JavaIssue::TooNew {
                server_id: None,
                recommended: 21
            })
        );
        assert_eq!(
            detect_java_issue("Replace 'Java' (java) 8 with version 17 or later", None, None),
            Some(JavaIssue::Outdated {
                server_id: None,
                required: 17
            })
        );
        assert_eq!(
            detect_java_issue("[12:00:00 INFO]: Starting minecraft server version 1.19 on Java 17", None, None),
            None
        );
        assert_eq!(
            detect_java_issue("[12:00:00 WARN]: Plugin Example requires Java 21", None, None),
            None
        );
        assert_eq!(
            detect_java_issue("[12:00:00 WARN]: Paper will require Java 21 in the future", None, None),
            None
        );
        assert_eq!(
            detect_java_issue(
                "Could not reserve enough space for 2097152KB object heap",
                None,
                Some("1.21.4")
            ),
            Some(JavaIssue::Arch32Bit {
                server_id: None,
                recommended: 21
            })
        );
        let too_new = "java.lang.ClassCastException: class jdk.internal.loader.ClassLoaders$AppClassLoader cannot be cast to class java.net.URLClassLoader";
        assert_eq!(
            detect_java_issue(too_new, None, Some("1.12.2")),
            Some(JavaIssue::TooNew {
                server_id: None,
                recommended: 8
            })
        );
        let asm_too_new = "java.lang.IllegalArgumentException: Unsupported class file major version 69";
        assert_eq!(
            detect_java_issue(asm_too_new, None, Some("1.20.4")),
            Some(JavaIssue::TooNew {
                server_id: None,
                recommended: 17
            })
        );
        assert_eq!(detect_java_issue("[INFO]: Done (2.3s)!", None, None), None);
    }
}
