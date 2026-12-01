use crate::cores::api::http_agent;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;

pub const APP_VERSION: &str = "v1.3.1-beta";
const RELEASES_API_URL: &str = "https://api.github.com/repos/ooovsyanka/localy/releases?per_page=5";
const RELEASES_ATOM_URL: &str = "https://github.com/ooovsyanka/localy/releases.atom";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub tag: String,
    pub download_url: String,
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_exe_path(&exe);
        if old.exists() {
            let _ = fs::remove_file(old);
        }
        let part = update_exe_path(&exe);
        if part.exists() {
            let _ = fs::remove_file(part);
        }
    }
}

pub fn check_for_update() -> Option<UpdateInfo> {
    check_for_update_against(APP_VERSION)
}

pub fn check_for_update_against(current_version: &str) -> Option<UpdateInfo> {
    match check_via_releases_atom(current_version) {
        Ok(res) => res,
        Err(()) => check_via_github_api(current_version),
    }
}

fn check_via_github_api(current_version: &str) -> Option<UpdateInfo> {
    let agent = http_agent().ok()?;
    let val: serde_json::Value = agent
        .get(RELEASES_API_URL)
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .into_json()
        .ok()?;

    let releases = val.as_array()?;
    let mut best: Option<UpdateInfo> = None;

    for rel in releases {
        if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(tag) = rel.get("tag_name").and_then(|v| v.as_str()) else {
            continue;
        };
        if !is_newer_version(current_version, tag) {
            continue;
        }
        let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) else {
            continue;
        };
        let exe_url = assets
            .iter()
            .find(|a| {
                a.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n.eq_ignore_ascii_case("localy.exe"))
                    .unwrap_or(false)
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    a.get("name")
                        .and_then(|n| n.as_str())
                        .map(|n| n.to_lowercase().ends_with(".exe"))
                        .unwrap_or(false)
                })
            })
            .and_then(|a| a.get("browser_download_url"))
            .and_then(|u| u.as_str());

        let Some(download_url) = exe_url else {
            continue;
        };

        let should_replace = match &best {
            None => true,
            Some(prev) => is_newer_version(&prev.tag, tag),
        };
        if should_replace {
            best = Some(UpdateInfo {
                tag: tag.to_string(),
                download_url: download_url.to_string(),
            });
        }
    }

    best
}

fn check_via_releases_atom(current_version: &str) -> Result<Option<UpdateInfo>, ()> {
    let agent = http_agent().map_err(|_| ())?;
    let xml = agent
        .get(RELEASES_ATOM_URL)
        .call()
        .map_err(|_| ())?
        .into_string()
        .map_err(|_| ())?;
    if !xml.contains("<feed") {
        return Err(());
    }

    let marker = "/ooovsyanka/localy/releases/tag/";
    let mut best_tag: Option<String> = None;
    let mut scan = xml.as_str();
    while let Some(idx) = scan.find(marker) {
        let tail = &scan[idx + marker.len()..];
        let end = tail.find('"').unwrap_or(tail.len());
        let tag = tail[..end].trim();
        if !tag.is_empty() && is_newer_version(current_version, tag) {
            let replace = match &best_tag {
                None => true,
                Some(prev) => is_newer_version(prev, tag),
            };
            if replace {
                best_tag = Some(tag.to_string());
            }
        }
        scan = &tail[end.max(1)..];
    }

    let Some(tag) = best_tag else {
        return Ok(None);
    };
    let download_url = format!(
        "https://github.com/ooovsyanka/localy/releases/download/{}/localy.exe",
        tag
    );
    let head = agent.head(&download_url).call().map_err(|_| ())?;
    if head.status() == 200 {
        Ok(Some(UpdateInfo { tag, download_url }))
    } else {
        Err(())
    }
}

pub fn download_update_binary<F>(url: &str, mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(f32),
{
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь: {}", e))?;
    let staged_path = update_exe_path(&current_exe);

    let agent = http_agent()?;
    on_progress(0.03);

    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Ошибка скачивания: {}", e))?;

    let total_bytes: Option<u64> = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n > 0);

    let mut reader = resp.into_reader();
    let mut file =
        File::create(&staged_path).map_err(|e| format!("Не удалось создать файл: {}", e))?;

    let mut buf = [0u8; 32 * 1024];
    let mut downloaded: u64 = 0;
    let mut header = [0u8; 2];
    let mut header_len = 0usize;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка чтения потока: {}", e))?;
        if n == 0 {
            break;
        }
        if header_len < 2 {
            let take = (2 - header_len).min(n);
            header[header_len..header_len + take].copy_from_slice(&buf[..take]);
            header_len += take;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Ошибка записи на диск: {}", e))?;
        downloaded += n as u64;

        let frac = match total_bytes {
            Some(total) => 0.03 + 0.94 * (downloaded as f32 / total as f32).clamp(0.0, 1.0),
            None => 0.03 + 0.88 * (1.0 - (-((downloaded as f32) / (5.0 * 1024.0 * 1024.0))).exp()),
        };
        on_progress(frac);
    }

    file.flush()
        .map_err(|e| format!("Ошибка сохранения файла: {}", e))?;
    drop(file);

    if downloaded < 100 * 1024 || &header != b"MZ" {
        let _ = fs::remove_file(&staged_path);
        return Err("Скачанный файл повреждён".to_string());
    }

    on_progress(1.0);
    Ok(staged_path)
}

pub fn apply_staged_update_and_relaunch(staged_path: &PathBuf) -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Не удалось определить путь: {}", e))?;
    let old_exe = old_exe_path(&current_exe);

    if old_exe.exists() {
        let _ = fs::remove_file(&old_exe);
    }

    fs::rename(&current_exe, &old_exe)
        .map_err(|e| format!("Не удалось заменить текущий файл: {}", e))?;

    if let Err(e) = fs::rename(staged_path, &current_exe) {
        let _ = fs::rename(&old_exe, &current_exe);
        return Err(format!("Не удалось установить обновление: {}", e));
    }

    Command::new(&current_exe)
        .spawn()
        .map_err(|e| format!("Не удалось перезапустить приложение: {}", e))?;

    Ok(())
}

fn old_exe_path(exe: &std::path::Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".old");
    PathBuf::from(name)
}

fn update_exe_path(exe: &std::path::Path) -> PathBuf {
    let mut name = exe.as_os_str().to_os_string();
    name.push(".update");
    PathBuf::from(name)
}

fn parse_version(tag: &str) -> Option<(Vec<u32>, bool)> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let (num_part, suffix) = match trimmed.split_once('-') {
        Some((n, s)) => (n, Some(s)),
        None => (trimmed, None),
    };
    let mut nums = Vec::new();
    for seg in num_part.split('.') {
        let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        nums.push(digits.parse::<u32>().ok()?);
    }
    if nums.is_empty() {
        return None;
    }
    while nums.len() > 1 && *nums.last().unwrap() == 0 {
        nums.pop();
    }
    let is_prerelease = suffix.map(|s| !s.is_empty()).unwrap_or(false);
    Some((nums, is_prerelease))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some((cur_nums, cur_pre)), Some((cand_nums, cand_pre))) =
        (parse_version(current), parse_version(candidate))
    else {
        return false;
    };

    let len = cur_nums.len().max(cand_nums.len());
    for i in 0..len {
        let a = cur_nums.get(i).copied().unwrap_or(0);
        let b = cand_nums.get(i).copied().unwrap_or(0);
        if b != a {
            return b > a;
        }
    }

    cur_pre && !cand_pre
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_beta_versions_correctly() {
        assert!(!is_newer_version("v1-beta", "v1-beta"));
        assert!(!is_newer_version("v1-beta", "v1.0-beta"));
        assert!(is_newer_version("v1-beta", "v1.1-beta"));
        assert!(is_newer_version("v1.1-beta", "v1.2-beta"));
        assert!(is_newer_version("v1.2-beta", "v2-beta"));
        assert!(is_newer_version("v1-beta", "v1"));
        assert!(!is_newer_version("v2-beta", "v1.9-beta"));
    }

    #[test]
    #[ignore]
    fn live_updater_detects_newer_release() {
        let atom_res = check_via_releases_atom("v1-beta").expect("GitHub Atom check failed");
        let combined = check_for_update_against("v1-beta");
        println!("atom={:?}, combined={:?}", atom_res, combined);
        let info = combined.expect("Combined updater check failed");
        assert!(atom_res.is_some(), "Expected newer release from Atom");
        assert!(info.download_url.ends_with(".exe"));
        assert!(check_for_update_against(&info.tag).is_none());
    }
}
