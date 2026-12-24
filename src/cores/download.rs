use super::api::{extract_xml_tags, fetch_versions, http_agent};
use super::{catalog_entry, CoreKind, CoreVersionEntry};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct InstalledCoreResult {
    pub jar_name: String,
    pub core_name: String,
    pub version: String,
    pub build: Option<String>,
}

pub fn suggested_jar_filename(kind: CoreKind, entry: &CoreVersionEntry) -> String {
    if kind == CoreKind::PumpkinMC {
        let safe_ver = entry
            .version
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        return format!("pumpkin-{}.exe", safe_ver);
    }
    let prefix = match kind {
        CoreKind::Vanilla => "vanilla",
        CoreKind::Paper => "paper",
        CoreKind::Purpur => "purpur",
        CoreKind::Folia => "folia",
        CoreKind::Leaf => "leaf",
        CoreKind::CanvasMC => "canvas",
        CoreKind::Pufferfish => "pufferfish",
        CoreKind::Patina => "patina",
        CoreKind::DivineMC => "divinemc",
        CoreKind::PumpkinMC => "pumpkin",
        CoreKind::Minestom => "minestom",
        CoreKind::Fabric => "fabric-server",
        CoreKind::Quilt => "quilt-installer",
        CoreKind::Forge => "forge-installer",
        CoreKind::NeoForge => "neoforge-installer",
        CoreKind::Mohist => "mohist",
        CoreKind::Arclight => "arclight",
        CoreKind::Velocity => "velocity",
        CoreKind::BungeeCord => "bungeecord",
    };
    format!("{}-{}.jar", prefix, entry.version)
}

pub fn download_core_version_to_file(
    kind: CoreKind,
    entry: &CoreVersionEntry,
    dest_file: &Path,
) -> Result<PathBuf, String> {
    let agent = http_agent()?;
    let (download_url, _) = resolve_download_url(agent, kind, entry)?;

    if let Some(parent) = dest_file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку: {}", e))?;
    }
    let temp_path = dest_file.with_extension("part");

    let resp = agent
        .get(&download_url)
        .call()
        .map_err(|e| format!("Ошибка скачивания: {}", e))?;

    let mut reader = resp.into_reader();
    let mut file =
        File::create(&temp_path).map_err(|e| format!("Не удалось создать файл: {}", e))?;

    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения потока: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи на диск: {}", e))?;
    }

    file.flush()
        .map_err(|e| format!("Ошибка сохранения файла: {}", e))?;
    drop(file);

    if dest_file.exists() {
        let _ = fs::remove_file(dest_file);
    }
    fs::rename(&temp_path, dest_file).map_err(|e| format!("Ошибка сохранения файла: {}", e))?;
    Ok(dest_file.to_path_buf())
}

pub fn download_core_version<F>(
    kind: CoreKind,
    entry: &CoreVersionEntry,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<InstalledCoreResult, String>
where
    F: FnMut(f32),
{
    let agent = http_agent()?;
    on_progress(0.02);

    let (download_url, orig_file_name) = resolve_download_url(agent, kind, entry)?;
    let build = entry
        .download_hint
        .split("#build=")
        .nth(1)
        .map(|s| s.to_string())
        .or_else(|| extract_build_from_filename(&orig_file_name, &entry.version));
    on_progress(0.06);

    fs::create_dir_all(dest_dir).map_err(|e| format!("Не удалось создать папку: {}", e))?;
    let target_name = if kind == CoreKind::PumpkinMC {
        "pumpkin.exe"
    } else {
        "server.jar"
    };
    let final_path = dest_dir.join(target_name);
    let temp_path = dest_dir.join(format!("{}.part", target_name));

    let resp = agent
        .get(&download_url)
        .call()
        .map_err(|e| format!("Ошибка скачивания {}: {}", orig_file_name, e))?;

    let total_bytes: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n > 0);

    let mut reader = resp.into_reader();
    let mut file =
        File::create(&temp_path).map_err(|e| format!("Не удалось создать файл: {}", e))?;

    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения потока: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи на диск: {}", e))?;
        downloaded += n as u64;

        let frac = match total_bytes {
            Some(total) => 0.06 + 0.92 * (downloaded as f32 / total as f32).clamp(0.0, 1.0),
            None => 0.06 + 0.85 * (1.0 - (-((downloaded as f32) / (30.0 * 1024.0 * 1024.0))).exp()),
        };
        on_progress(frac);
    }

    file.flush()
        .map_err(|e| format!("Ошибка сохранения файла: {}", e))?;
    drop(file);

    if let Ok(entries) = fs::read_dir(dest_dir) {
        for item in entries.flatten() {
            let p = item.path();
            if p.is_file() {
                let is_old_jar = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("jar"))
                    .unwrap_or(false);
                let is_old_pumpkin = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("pumpkin.exe"))
                    .unwrap_or(false);
                if (is_old_jar || is_old_pumpkin) && fs::remove_file(&p).is_err() {
                    let _ = fs::remove_file(&temp_path);
                    return Err("Остановите сервер перед заменой ядра".to_string());
                }
            }
        }
    }

    if fs::rename(&temp_path, &final_path).is_err() {
        let _ = fs::remove_file(&temp_path);
        return Err("Остановите сервер перед заменой ядра".to_string());
    }

    on_progress(1.0);
    Ok(InstalledCoreResult {
        jar_name: target_name.to_string(),
        core_name: catalog_entry(kind).name.to_string(),
        version: entry.version.clone(),
        build,
    })
}

pub fn download_default_core_version<F>(
    kind: CoreKind,
    preferred_version: &str,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<InstalledCoreResult, String>
where
    F: FnMut(f32),
{
    on_progress(0.02);
    let versions = fetch_versions(kind)?;
    let chosen = versions
        .iter()
        .find(|v| v.version == preferred_version)
        .or_else(|| versions.first())
        .ok_or_else(|| "Не найдено доступных версий ядра".to_string())?
        .clone();
    download_core_version(kind, &chosen, dest_dir, on_progress)
}

pub fn is_java_installed() -> bool {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("java");
    cmd.arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

pub fn open_url_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let owned = url.to_string();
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
            let target: Vec<u16> = OsStr::new(&owned)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    target.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                );
            }
        });
    }
}

fn extract_build_from_filename(file_name: &str, version: &str) -> Option<String> {
    let stem = file_name.trim_end_matches(".jar").trim_end_matches(".JAR");
    let suffix = stem.split(version).nth(1)?;
    let trimmed = suffix.trim_start_matches('-').trim_start_matches('_');
    let first_tok = trimmed.split(|c| c == '-' || c == '_').next()?;
    if !first_tok.is_empty()
        && first_tok.len() <= 6
        && first_tok.chars().all(|c| c.is_ascii_digit())
    {
        Some(first_tok.to_string())
    } else {
        None
    }
}

fn resolve_download_url(
    agent: &ureq::Agent,
    kind: CoreKind,
    entry: &CoreVersionEntry,
) -> Result<(String, String), String> {
    match kind {
        CoreKind::Vanilla => {
            let meta: serde_json::Value = agent
                .get(&entry.download_hint)
                .call()
                .map_err(|e| format!("Ошибка получения метаданных Vanilla: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора метаданных Vanilla: {}", e))?;
            let url = meta
                .pointer("/downloads/server/url")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Для этой версии Vanilla отсутствует server.jar".to_string())?;
            Ok((url.to_string(), format!("vanilla-{}.jar", entry.version)))
        }
        CoreKind::Paper | CoreKind::Folia | CoreKind::Velocity => {
            let project = &entry.download_hint;
            let builds_url = format!(
                "https://fill.papermc.io/v3/projects/{}/versions/{}/builds",
                project, entry.version
            );
            let val: serde_json::Value = agent
                .get(&builds_url)
                .call()
                .map_err(|e| format!("Ошибка получения билдов {}: {}", project, e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON билдов {}: {}", project, e))?;

            let latest = val
                .as_array()
                .and_then(|arr| arr.first())
                .ok_or_else(|| "Билды для этой версии не найдены".to_string())?;
            let dl_obj = latest
                .pointer("/downloads/server:default")
                .or_else(|| {
                    latest
                        .get("downloads")
                        .and_then(|d| d.as_object())
                        .and_then(|m| m.values().next())
                })
                .ok_or_else(|| "Файл скачивания для этого билда не найден".to_string())?;
            let dl_url = dl_obj
                .get("url")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Ссылка на скачивание не найдена".to_string())?;
            let build_id = latest.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let file_name = dl_obj
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("{}-{}-{}.jar", project, entry.version, build_id));
            Ok((dl_url.to_string(), file_name))
        }
        CoreKind::Purpur => Ok((
            entry.download_hint.clone(),
            format!("purpur-{}.jar", entry.version),
        )),
        CoreKind::Leaf
        | CoreKind::CanvasMC
        | CoreKind::Pufferfish
        | CoreKind::DivineMC
        | CoreKind::BungeeCord => {
            let clean_url = entry
                .download_hint
                .split("#build=")
                .next()
                .unwrap_or(&entry.download_hint)
                .to_string();
            Ok((clean_url, suggested_jar_filename(kind, entry)))
        }
        CoreKind::Patina | CoreKind::Minestom | CoreKind::Forge | CoreKind::NeoForge => {
            let file_name = entry
                .download_hint
                .rsplit('/')
                .next()
                .unwrap_or("server.jar")
                .to_string();
            Ok((entry.download_hint.clone(), file_name))
        }
        CoreKind::PumpkinMC => {
            let assets_url = format!(
                "https://github.com/Pumpkin-MC/Pumpkin/releases/expanded_assets/{}",
                entry.download_hint
            );
            let html = agent
                .get(&assets_url)
                .call()
                .map_err(|e| format!("Ошибка получения файлов PumpkinMC: {}", e))?
                .into_string()
                .map_err(|e| format!("Ошибка чтения файлов PumpkinMC: {}", e))?;

            let mut candidates: Vec<String> = Vec::new();
            let prefix = "/Pumpkin-MC/Pumpkin/releases/download/";
            let mut scan = html.as_str();
            while let Some(idx) = scan.find(prefix) {
                let tail = &scan[idx..];
                let end = tail.find('"').unwrap_or(tail.len());
                candidates.push(format!("https://github.com{}", &tail[..end]));
                scan = &tail[end.max(1)..];
            }

            let chosen = candidates
                .iter()
                .find(|u| {
                    let l = u.to_lowercase();
                    l.ends_with(".exe") && l.contains("x64") && !l.contains("v3")
                })
                .or_else(|| {
                    candidates
                        .iter()
                        .find(|u| u.to_lowercase().ends_with(".exe") && u.to_lowercase().contains("x64"))
                })
                .or_else(|| candidates.iter().find(|u| u.to_lowercase().ends_with(".exe")))
                .ok_or_else(|| "Windows-файл PumpkinMC для этого релиза не найден".to_string())?;

            Ok((chosen.clone(), "pumpkin.exe".to_string()))
        }
        CoreKind::Fabric => {
            let loaders: serde_json::Value = agent
                .get("https://meta.fabricmc.net/v2/versions/loader")
                .call()
                .map_err(|e| format!("Ошибка получения Fabric loader: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON Fabric loader: {}", e))?;
            let loader_ver = loaders
                .as_array()
                .and_then(|arr| {
                    arr.iter()
                        .find(|x| x.get("stable").and_then(|b| b.as_bool()).unwrap_or(false))
                        .or_else(|| arr.first())
                })
                .and_then(|x| x.get("version"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Не удалось определить версию Fabric Loader".to_string())?;

            let installers: serde_json::Value = agent
                .get("https://meta.fabricmc.net/v2/versions/installer")
                .call()
                .map_err(|e| format!("Ошибка получения Fabric installer: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON Fabric installer: {}", e))?;
            let installer_ver = installers
                .as_array()
                .and_then(|arr| {
                    arr.iter()
                        .find(|x| x.get("stable").and_then(|b| b.as_bool()).unwrap_or(false))
                        .or_else(|| arr.first())
                })
                .and_then(|x| x.get("version"))
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Не удалось определить версию Fabric Installer".to_string())?;

            let dl_url = format!(
                "https://meta.fabricmc.net/v2/versions/loader/{}/{}/{}/server/jar",
                entry.version, loader_ver, installer_ver
            );
            let file_name = format!("fabric-server-mc.{}-loader.{}.jar", entry.version, loader_ver);
            Ok((dl_url, file_name))
        }
        CoreKind::Quilt => {
            let xml = agent
                .get("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/maven-metadata.xml")
                .call()
                .map_err(|e| format!("Ошибка получения Quilt installer: {}", e))?
                .into_string()
                .map_err(|e| format!("Ошибка чтения метаданных Quilt: {}", e))?;
            let iv = extract_xml_tags(&xml, "release")
                .into_iter()
                .next()
                .or_else(|| extract_xml_tags(&xml, "version").into_iter().last())
                .ok_or_else(|| "Не удалось определить версию Quilt Installer".to_string())?;
            let dl_url = format!(
                "https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/{}/quilt-installer-{}.jar",
                iv, iv
            );
            Ok((dl_url, format!("quilt-installer-{}.jar", iv)))
        }
        CoreKind::Arclight => {
            let loaders_url = format!(
                "https://files.hypoglycemia.icu/v1/files/arclight/minecraft/{}/loaders",
                entry.version
            );
            let loaders_val: serde_json::Value = agent
                .get(&loaders_url)
                .call()
                .map_err(|e| format!("Ошибка получения загрузчиков Arclight: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON загрузчиков Arclight: {}", e))?;

            let loader_names: Vec<String> = loaders_val
                .get("files")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.get("name").and_then(|s| s.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let loader = ["neoforge", "forge", "fabric"]
                .iter()
                .find_map(|pref| loader_names.iter().find(|n| n.as_str() == *pref))
                .or_else(|| loader_names.first())
                .ok_or_else(|| "Загрузчики Arclight для этой версии не найдены".to_string())?;

            let loader_dir_url = format!(
                "https://files.hypoglycemia.icu/v1/files/arclight/minecraft/{}/loaders/{}",
                entry.version, loader
            );
            let dir_val: serde_json::Value = agent
                .get(&loader_dir_url)
                .call()
                .map_err(|e| format!("Ошибка получения билдов Arclight: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON билдов Arclight: {}", e))?;

            let names: Vec<String> = dir_val
                .get("files")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.get("name").and_then(|s| s.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let target_ref = if names.iter().any(|n| n == "latest-stable") {
                "latest-stable"
            } else if names.iter().any(|n| n == "latest-snapshot") {
                "latest-snapshot"
            } else {
                return Err("Сборки Arclight для этой версии не найдены".to_string());
            };

            let dl_url = format!("{}/{}", loader_dir_url, target_ref);
            let file_name = format!("arclight-{}-{}.jar", loader, entry.version);
            Ok((dl_url, file_name))
        }
        CoreKind::Mohist => {
            let builds_url = format!(
                "https://api.mohistmc.com/project/mohist/{}/builds",
                entry.version
            );
            let val: serde_json::Value = agent
                .get(&builds_url)
                .call()
                .map_err(|e| format!("Ошибка получения билдов Mohist: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка JSON билдов Mohist: {}", e))?;
            let latest = val
                .as_array()
                .and_then(|arr| arr.first())
                .ok_or_else(|| "Для этой версии Mohist пока нет сборок".to_string())?;
            let id = latest
                .get("id")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| "ID сборки Mohist не найден".to_string())?;
            let dl_url = format!(
                "https://api.mohistmc.com/project/mohist/{}/builds/{}/download",
                entry.version, id
            );
            let file_name = format!("mohist-{}-{}.jar", entry.version, id);
            Ok((dl_url, file_name))
        }
    }
}
