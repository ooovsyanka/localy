use super::{CoreKind, CoreVersionEntry};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

static HTTP_AGENT: OnceLock<Result<ureq::Agent, String>> = OnceLock::new();

pub(crate) fn http_agent() -> Result<&'static ureq::Agent, String> {
    let res = HTTP_AGENT.get_or_init(|| {
        let tls = native_tls::TlsConnector::new()
            .map_err(|e| format!("Ошибка инициализации TLS: {}", e))?;
        Ok(ureq::AgentBuilder::new()
            .tls_connector(Arc::new(tls))
            .timeout_connect(Duration::from_secs(12))
            .timeout_read(Duration::from_secs(45))
            .user_agent("localy/1.0 (https://github.com/localy-app)")
            .build())
    });
    match res {
        Ok(agent) => Ok(agent),
        Err(e) => Err(e.clone()),
    }
}

pub(crate) fn extract_xml_tags(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(s) = rest.find(&open) {
        let after = &rest[s + open.len()..];
        let Some(e) = after.find(&close) else {
            break;
        };
        let content = after[..e].trim();
        if !content.is_empty() {
            out.push(content.to_string());
        }
        rest = &after[e + close.len()..];
    }
    out
}

pub(crate) fn cmp_mc_version(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u32>()
                    .unwrap_or(0)
            })
            .collect()
    };
    parse(a).cmp(&parse(b))
}

fn fetch_mcjars_versions(
    agent: &ureq::Agent,
    mcjars_type: &str,
    label: &str,
) -> Result<Vec<CoreVersionEntry>, String> {
    let url = format!("https://versions.mcjars.app/api/v2/builds/{}", mcjars_type);
    let val: serde_json::Value = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Ошибка загрузки списка {}: {}", label, e))?
        .into_json()
        .map_err(|e| format!("Ошибка разбора JSON {}: {}", label, e))?;

    let mut items: Vec<(String, String, Option<u64>)> = Vec::new();
    if let Some(builds) = val.get("builds").and_then(|v| v.as_object()) {
        for (ver, info) in builds {
            if ver.contains("-pre") || ver.contains("-rc") || ver.contains("snapshot") {
                continue;
            }
            if let Some(jar_url) = info.pointer("/latest/jarUrl").and_then(|v| v.as_str()) {
                let build_id = info.pointer("/latest/buildNumber").and_then(|v| v.as_u64());
                items.push((ver.clone(), jar_url.to_string(), build_id));
            }
        }
    }
    items.sort_by(|a, b| cmp_mc_version(&b.0, &a.0));

    Ok(items
        .into_iter()
        .map(|(ver, jar_url, build_id)| {
            let hint = match build_id {
                Some(b) => format!("{}#build={}", jar_url, b),
                None => jar_url,
            };
            CoreVersionEntry {
                display: format!("{} {}", label, ver),
                version: ver,
                download_hint: hint,
            }
        })
        .collect())
}

fn fetch_stable_meta_game_versions(
    agent: &ureq::Agent,
    url: &str,
    label: &str,
) -> Result<Vec<CoreVersionEntry>, String> {
    let val: serde_json::Value = agent
        .get(url)
        .call()
        .map_err(|e| format!("Ошибка загрузки списка {}: {}", label, e))?
        .into_json()
        .map_err(|e| format!("Ошибка разбора JSON {}: {}", label, e))?;

    let mut out = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            if !item.get("stable").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            if let Some(ver) = item.get("version").and_then(|v| v.as_str()) {
                out.push(CoreVersionEntry {
                    display: format!("{} {}", label, ver),
                    version: ver.to_string(),
                    download_hint: ver.to_string(),
                });
            }
        }
    }
    Ok(out)
}

pub fn fetch_versions(kind: CoreKind) -> Result<Vec<CoreVersionEntry>, String> {
    let agent = http_agent()?;
    match kind {
        CoreKind::Vanilla => {
            let val: serde_json::Value = agent
                .get("https://launchermeta.mojang.com/mc/game/version_manifest_v2.json")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Vanilla: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON Vanilla: {}", e))?;

            let mut out = Vec::new();
            if let Some(arr) = val.get("versions").and_then(|v| v.as_array()) {
                for item in arr {
                    if item.get("type").and_then(|v| v.as_str()) != Some("release") {
                        continue;
                    }
                    let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
                    if !id.is_empty() && !url.is_empty() {
                        out.push(CoreVersionEntry {
                            display: format!("Vanilla {}", id),
                            version: id.to_string(),
                            download_hint: url.to_string(),
                        });
                    }
                }
            }
            Ok(out)
        }
        CoreKind::Paper | CoreKind::Folia | CoreKind::Velocity => {
            let (project, label) = match kind {
                CoreKind::Paper => ("paper", "Paper"),
                CoreKind::Folia => ("folia", "Folia"),
                CoreKind::Velocity => ("velocity", "Velocity"),
                _ => unreachable!(),
            };
            let url = format!("https://fill.papermc.io/v3/projects/{}", project);
            let val: serde_json::Value = agent
                .get(&url)
                .call()
                .map_err(|e| format!("Ошибка загрузки списка {}: {}", label, e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON {}: {}", label, e))?;

            let mut versions: Vec<String> = Vec::new();
            if let Some(groups) = val.get("versions").and_then(|v| v.as_object()) {
                for list in groups.values() {
                    if let Some(arr) = list.as_array() {
                        for item in arr {
                            if let Some(ver) = item.as_str() {
                                if !ver.contains("-rc")
                                    && !ver.contains("-pre")
                                    && !ver.contains("-SNAPSHOT")
                                {
                                    versions.push(ver.to_string());
                                }
                            }
                        }
                    }
                }
            }
            versions.sort_by(|a, b| cmp_mc_version(b, a));
            versions.dedup();

            Ok(versions
                .into_iter()
                .map(|ver| CoreVersionEntry {
                    display: format!("{} {}", label, ver),
                    version: ver,
                    download_hint: project.to_string(),
                })
                .collect())
        }
        CoreKind::Purpur => {
            let val: serde_json::Value = agent
                .get("https://api.purpurmc.org/v2/purpur")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Purpur: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON Purpur: {}", e))?;

            let mut out = Vec::new();
            if let Some(arr) = val.get("versions").and_then(|v| v.as_array()) {
                for item in arr.iter().rev() {
                    if let Some(ver) = item.as_str() {
                        out.push(CoreVersionEntry {
                            display: format!("Purpur {}", ver),
                            version: ver.to_string(),
                            download_hint: format!(
                                "https://api.purpurmc.org/v2/purpur/{}/latest/download",
                                ver
                            ),
                        });
                    }
                }
            }
            Ok(out)
        }
        CoreKind::Leaf => fetch_mcjars_versions(agent, "LEAF", "Leaf"),
        CoreKind::CanvasMC => fetch_mcjars_versions(agent, "CANVAS", "CanvasMC"),
        CoreKind::Pufferfish => fetch_mcjars_versions(agent, "PUFFERFISH", "Pufferfish"),
        CoreKind::DivineMC => fetch_mcjars_versions(agent, "DIVINEMC", "DivineMC"),
        CoreKind::BungeeCord => fetch_mcjars_versions(agent, "BUNGEECORD", "BungeeCord"),
        CoreKind::Patina => {
            let html = agent
                .get("https://github.com/PatinaMC/Patina")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Patina: {}", e))?
                .into_string()
                .map_err(|e| format!("Ошибка чтения страницы Patina: {}", e))?;

            let mut by_ver: BTreeMap<String, String> = BTreeMap::new();
            let mut scan = html.as_str();
            while let Some(idx) = scan.find("https://github.com/") {
                let tail = &scan[idx..];
                let end = tail
                    .find(|c: char| matches!(c, '"' | '\'' | '<' | '>' | '\\' | ' ' | '\n' | '\r'))
                    .unwrap_or(tail.len());
                let url = &tail[..end];
                if url.ends_with(".jar")
                    && (url.contains("/Patina/raw/") || url.contains("/Patina/raw/refs/"))
                {
                    let is_purpur = url.contains("releasespurpur");
                    let ver_opt = url
                        .split("/releases/")
                        .nth(1)
                        .or_else(|| url.split("/releasespurpur/").nth(1))
                        .and_then(|s| s.split('/').next())
                        .filter(|v| v.contains('.'));
                    if let Some(ver) = ver_opt {
                        if !is_purpur || !by_ver.contains_key(ver) {
                            by_ver.insert(ver.to_string(), url.to_string());
                        }
                    }
                }
                scan = &tail[end.max(1)..];
            }

            let mut list: Vec<(String, String)> = by_ver.into_iter().collect();
            list.sort_by(|a, b| cmp_mc_version(&b.0, &a.0));

            Ok(list
                .into_iter()
                .map(|(ver, url)| CoreVersionEntry {
                    display: format!("Patina {}", ver),
                    version: ver,
                    download_hint: url,
                })
                .collect())
        }
        CoreKind::PumpkinMC => {
            let xml = agent
                .get("https://github.com/Pumpkin-MC/Pumpkin/releases.atom")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка PumpkinMC: {}", e))?
                .into_string()
                .map_err(|e| format!("Ошибка чтения релизов PumpkinMC: {}", e))?;

            let mut seen = HashSet::new();
            let mut out = Vec::new();
            let marker = "/Pumpkin-MC/Pumpkin/releases/tag/";
            let mut scan = xml.as_str();
            while let Some(idx) = scan.find(marker) {
                let tail = &scan[idx + marker.len()..];
                let end = tail.find('"').unwrap_or(tail.len());
                let raw_tag = &tail[..end];
                if !raw_tag.is_empty() && seen.insert(raw_tag.to_string()) {
                    let decoded = raw_tag.replace("%2B", "+").replace("%2b", "+");
                    out.push(CoreVersionEntry {
                        display: format!("PumpkinMC {}", decoded),
                        version: decoded,
                        download_hint: raw_tag.to_string(),
                    });
                }
                scan = &tail[end.max(1)..];
            }
            Ok(out)
        }
        CoreKind::Minestom => {
            let xml = agent
                .get("https://repo1.maven.org/maven2/net/minestom/minestom/maven-metadata.xml")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Minestom: {}", e))?
                .into_string()
                .map_err(|e| format!("Ошибка чтения метаданных Minestom: {}", e))?;

            let versions = extract_xml_tags(&xml, "version");
            Ok(versions
                .into_iter()
                .rev()
                .map(|ver| {
                    let dl = format!(
                        "https://repo1.maven.org/maven2/net/minestom/minestom/{}/minestom-{}.jar",
                        ver, ver
                    );
                    CoreVersionEntry {
                        display: format!("Minestom {}", ver),
                        version: ver,
                        download_hint: dl,
                    }
                })
                .collect())
        }
        CoreKind::Fabric => {
            fetch_stable_meta_game_versions(agent, "https://meta.fabricmc.net/v2/versions/game", "Fabric")
        }
        CoreKind::Quilt => {
            fetch_stable_meta_game_versions(agent, "https://meta.quiltmc.org/v3/versions/game", "Quilt")
        }
        CoreKind::Forge => {
            let val: serde_json::Value = agent
                .get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Forge: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON Forge: {}", e))?;

            let mut by_mc: BTreeMap<String, String> = BTreeMap::new();
            if let Some(obj) = val.get("promos").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let (Some(mc), Some(fver)) = (k.strip_suffix("-latest"), v.as_str()) {
                        by_mc.insert(mc.to_string(), fver.to_string());
                    }
                }
                for (k, v) in obj {
                    if let (Some(mc), Some(fver)) = (k.strip_suffix("-recommended"), v.as_str()) {
                        by_mc.insert(mc.to_string(), fver.to_string());
                    }
                }
            }

            let mut list: Vec<(String, String)> = by_mc.into_iter().collect();
            list.sort_by(|a, b| cmp_mc_version(&b.0, &a.0));

            Ok(list
                .into_iter()
                .map(|(mc, fver)| {
                    let full = format!("{}-{}", mc, fver);
                    CoreVersionEntry {
                        display: format!("Forge {}", mc),
                        version: mc,
                        download_hint: format!(
                            "https://maven.minecraftforge.net/net/minecraftforge/forge/{}/forge-{}-installer.jar",
                            full, full
                        ),
                    }
                })
                .collect())
        }
        CoreKind::NeoForge => {
            let val: serde_json::Value = agent
                .get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка NeoForge: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON NeoForge: {}", e))?;

            let mut out = Vec::new();
            if let Some(arr) = val.get("versions").and_then(|v| v.as_array()) {
                let mut seen = HashSet::new();
                for item in arr.iter().rev() {
                    if let Some(ver) = item.as_str() {
                        if ver.contains("beta")
                            || ver.contains("alpha")
                            || ver.contains("craftmine")
                        {
                            continue;
                        }
                        let parts: Vec<&str> = ver.split('.').collect();
                        if parts.len() >= 2 {
                            let major = parts[0].parse::<u32>().unwrap_or(0);
                            if major == 0 {
                                continue;
                            }
                            let mc = if major >= 26 {
                                if parts.len() >= 4 && parts[2] != "0" {
                                    format!("{}.{}.{}", parts[0], parts[1], parts[2])
                                } else {
                                    format!("{}.{}", parts[0], parts[1])
                                }
                            } else if parts[1] == "0" {
                                format!("1.{}", parts[0])
                            } else {
                                format!("1.{}.{}", parts[0], parts[1])
                            };
                            if seen.insert(mc.clone()) {
                                out.push(CoreVersionEntry {
                                    display: format!("NeoForge {} ({})", mc, ver),
                                    version: mc,
                                    download_hint: format!(
                                        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{}/neoforge-{}-installer.jar",
                                        ver, ver
                                    ),
                                });
                            }
                        }
                    }
                }
            }
            out.sort_by(|a, b| cmp_mc_version(&b.version, &a.version));
            Ok(out)
        }
        CoreKind::Mohist => {
            let val: serde_json::Value = agent
                .get("https://api.mohistmc.com/project/mohist/versions")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Mohist: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON Mohist: {}", e))?;

            let mut versions: Vec<String> = Vec::new();
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(ver) = item.get("name").and_then(|v| v.as_str()) {
                        versions.push(ver.to_string());
                    }
                }
            }
            versions.sort_by(|a, b| cmp_mc_version(b, a));
            Ok(versions
                .into_iter()
                .map(|ver| CoreVersionEntry {
                    display: format!("Mohist {}", ver),
                    version: ver.clone(),
                    download_hint: ver,
                })
                .collect())
        }
        CoreKind::Arclight => {
            let val: serde_json::Value = agent
                .get("https://files.hypoglycemia.icu/v1/files/arclight/minecraft")
                .call()
                .map_err(|e| format!("Ошибка загрузки списка Arclight: {}", e))?
                .into_json()
                .map_err(|e| format!("Ошибка разбора JSON Arclight: {}", e))?;

            let mut versions: Vec<String> = Vec::new();
            if let Some(arr) = val.get("files").and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(ver) = item.get("name").and_then(|v| v.as_str()) {
                        versions.push(ver.to_string());
                    }
                }
            }
            versions.sort_by(|a, b| cmp_mc_version(b, a));
            Ok(versions
                .into_iter()
                .map(|ver| CoreVersionEntry {
                    display: format!("Arclight {}", ver),
                    version: ver.clone(),
                    download_hint: ver,
                })
                .collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cores::CORE_CATALOG;

    #[test]
    #[ignore]
    fn verify_all_core_apis_live() {
        for entry in CORE_CATALOG {
            let list = fetch_versions(entry.kind)
                .unwrap_or_else(|e| panic!("Core {:?} failed: {}", entry.kind, e));
            assert!(!list.is_empty(), "Core {:?} returned empty list", entry.kind);
        }
    }
}
