use super::LogLevel;

pub fn decode_bytes(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    let (decoded, _, had_errors) = encoding_rs::WINDOWS_1251.decode(bytes);
    if !had_errors {
        return decoded.into_owned();
    }
    let (decoded_oem, _, _) = encoding_rs::IBM866.decode(bytes);
    decoded_oem.into_owned()
}

pub fn classify_level(line: &str, is_stderr: bool) -> LogLevel {
    let upper = line.to_uppercase();
    if upper.contains("ERROR]")
        || upper.contains("/ERROR")
        || upper.contains("FATAL")
        || upper.contains("EXCEPTION")
        || upper.contains("SEVERE")
    {
        LogLevel::Error
    } else if upper.contains("WARN]") || upper.contains("/WARN") || upper.contains("WARNING") {
        LogLevel::Warn
    } else if is_stderr && !upper.contains("INFO") {
        LogLevel::Error
    } else {
        LogLevel::Info
    }
}

pub fn parse_list_output(line: &str) -> Option<(u32, u32)> {
    let marker = "There are ";
    let idx = line.find(marker)?;
    let rest = &line[idx + marker.len()..];
    let mut nums = rest
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let online = nums.next()?.parse::<u32>().ok()?;
    let max = nums.next()?.parse::<u32>().ok()?;
    Some((online, max))
}

fn parse_first_float(s: &str) -> Option<f32> {
    let mut started = false;
    let mut buf = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() || (ch == '.' && started && !buf.contains('.')) {
            started = true;
            buf.push(ch);
        } else if started {
            break;
        }
    }
    buf.parse::<f32>().ok()
}

pub fn parse_tps_mspt(line: &str) -> Option<(Option<f32>, Option<f32>)> {
    if let Some(idx) = line.find("TPS from last") {
        if let Some(colon) = line[idx..].find(':') {
            if let Some(tps) = parse_first_float(&line[idx + colon + 1..]) {
                return Some((Some(tps.min(20.0)), None));
            }
        }
    }

    if let Some(idx) = line.find("Average time per tick:") {
        if let Some(mspt) = parse_first_float(&line[idx + "Average time per tick:".len()..]) {
            let tps = if mspt <= 50.0 {
                20.0
            } else {
                (1000.0 / mspt).min(20.0)
            };
            return Some((Some(tps), Some(mspt)));
        }
    }

    let lower = line.to_lowercase();
    if lower.contains("tick times") {
        if let Some(colon) = line.rfind(':') {
            if let Some(mspt) = parse_first_float(&line[colon + 1..]) {
                let tps = if mspt <= 50.0 {
                    20.0
                } else {
                    (1000.0 / mspt).min(20.0)
                };
                return Some((Some(tps), Some(mspt)));
            }
        }
    }

    if let Some(idx) = lower.find("mspt") {
        if let Some(mspt) = parse_first_float(&line[idx + 4..]) {
            let tps = if mspt <= 50.0 {
                20.0
            } else {
                (1000.0 / mspt).min(20.0)
            };
            return Some((Some(tps), Some(mspt)));
        }
    }

    if line.contains("Can't keep up!") {
        if let Some(idx) = line.find("Running ") {
            let rest = &line[idx + "Running ".len()..];
            if let Some(ms) = parse_first_float(rest) {
                let ticks = rest
                    .find(" or ")
                    .and_then(|o| parse_first_float(&rest[o + 4..]))
                    .unwrap_or(40.0)
                    .max(1.0);
                let mspt = 50.0 + (ms / ticks);
                let tps = (1000.0 / mspt).clamp(1.0, 20.0);
                return Some((Some(tps), Some(mspt)));
            }
        }
    }

    None
}
