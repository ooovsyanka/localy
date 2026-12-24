use crate::config::AppConfig;
use crate::cores::api::http_agent;
use crate::cores::is_java_installed;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn recommended_java_for_mc_version(version: &str) -> u32 {
    let nums: Vec<u32> = version
        .trim()
        .split('.')
        .filter_map(|p| {
            let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                None
            } else {
                digits.parse::<u32>().ok()
            }
        })
        .collect();

    if nums.is_empty() {
        return 21;
    }

    if nums[0] >= 26 {
        return 25;
    }

    if nums[0] == 1 && nums.len() >= 2 {
        let minor = nums[1];
        let patch = nums.get(2).copied().unwrap_or(0);
        if minor >= 21 || (minor == 20 && patch >= 5) {
            return 21;
        }
        if minor >= 17 {
            return 17;
        }
        return 8;
    }

    21
}

pub fn normalize_adoptium_major(ver: u32) -> u32 {
    match ver {
        0..=8 => 8,
        9..=11 => 11,
        12..=17 => 17,
        18..=21 => 21,
        _ => 25,
    }
}

pub fn java_root_dir() -> PathBuf {
    AppConfig::data_dir().join("java")
}

pub fn find_managed_java(major: u32) -> Option<PathBuf> {
    let target = normalize_adoptium_major(major);
    let dir = java_root_dir().join(format!("temurin-{}", target));
    find_java_exe_in_dir(&dir)
}

pub fn find_any_managed_java() -> Option<PathBuf> {
    for ver in [25, 21, 17, 11, 8] {
        if let Some(p) = find_managed_java(ver) {
            return Some(p);
        }
    }
    None
}

pub fn is_system_java_64bit() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| {
        let mut cmd = Command::new("java");
        cmd.arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let Ok(out) = cmd.output() else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .to_lowercase();
        combined.contains("64-bit")
    })
}

pub fn has_any_java() -> bool {
    is_java_installed() || find_any_managed_java().is_some()
}

pub fn resolve_java_executable(configured: &str) -> String {
    let trimmed = configured.trim();
    if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("java") {
        if Path::new(trimmed).exists() {
            return trimmed.to_string();
        }
    }
    if is_java_installed() && is_system_java_64bit() {
        return "java".to_string();
    }
    if let Some(managed) = find_any_managed_java() {
        return managed.to_string_lossy().to_string();
    }
    if is_java_installed() {
        return "java".to_string();
    }
    if trimmed.is_empty() {
        "java".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn download_java_runtime<F>(major: u32, mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let target = normalize_adoptium_major(major);
    on_progress(0.02);

    if let Some(existing) = find_managed_java(target) {
        if verify_java_binary(&existing) {
            on_progress(1.0);
            return Ok(existing);
        }
    }

    let root = java_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("Не удалось создать папку Java: {}", e))?;

    let dest_dir = root.join(format!("temurin-{}", target));
    let zip_path = root.join(format!("temurin-{}.zip", target));

    let agent = http_agent()?;
    let jre_url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/windows/x64/jre/hotspot/normal/eclipse",
        target
    );
    let jdk_url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/windows/x64/jdk/hotspot/normal/eclipse",
        target
    );

    let resp = agent
        .get(&jre_url)
        .call()
        .or_else(|_| agent.get(&jdk_url).call())
        .map_err(|e| format!("Ошибка загрузки Java {}: {}", target, e))?;

    let total_bytes: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n > 0);

    let mut reader = resp.into_reader();
    let mut file =
        File::create(&zip_path).map_err(|e| format!("Не удалось создать архив Java: {}", e))?;

    let mut buf = [0u8; 64 * 1024];
    let mut downloaded: u64 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения потока Java: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи Java: {}", e))?;
        downloaded += n as u64;

        let frac = match total_bytes {
            Some(total) => 0.04 + 0.80 * (downloaded as f32 / total as f32).clamp(0.0, 1.0),
            None => 0.04 + 0.78 * (1.0 - (-((downloaded as f32) / (55.0 * 1024.0 * 1024.0))).exp()),
        };
        on_progress(frac);
    }

    file.flush()
        .map_err(|e| format!("Ошибка сохранения архива Java: {}", e))?;
    drop(file);

    on_progress(0.86);

    if dest_dir.exists() {
        let _ = fs::remove_dir_all(&dest_dir);
    }
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Не удалось создать папку распаковки Java: {}", e))?;

    let mut tar_cmd = Command::new("tar");
    tar_cmd
        .args(["-xf"])
        .arg(&zip_path)
        .arg("-C")
        .arg(&dest_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    tar_cmd.creation_flags(CREATE_NO_WINDOW);

    let status = tar_cmd
        .status()
        .map_err(|e| format!("Не удалось распаковать Java: {}", e))?;
    let _ = fs::remove_file(&zip_path);

    if !status.success() {
        let _ = fs::remove_dir_all(&dest_dir);
        return Err("Ошибка распаковки архива Java".to_string());
    }

    on_progress(0.96);

    let java_exe = find_java_exe_in_dir(&dest_dir)
        .ok_or_else(|| "В архиве не найден bin/java.exe".to_string())?;

    on_progress(1.0);
    Ok(java_exe)
}

fn find_java_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("bin").join("java.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let candidate = p.join("bin").join("java.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn verify_java_binary(path: &Path) -> bool {
    let mut cmd = Command::new(path);
    cmd.arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_mc_versions_to_java() {
        assert_eq!(recommended_java_for_mc_version("26.3"), 25);
        assert_eq!(recommended_java_for_mc_version("1.21.4"), 21);
        assert_eq!(recommended_java_for_mc_version("1.20.6"), 21);
        assert_eq!(recommended_java_for_mc_version("1.20.4"), 17);
        assert_eq!(recommended_java_for_mc_version("1.18.2"), 17);
        assert_eq!(recommended_java_for_mc_version("1.16.5"), 8);
        assert_eq!(recommended_java_for_mc_version("1.12.2"), 8);
    }
}
