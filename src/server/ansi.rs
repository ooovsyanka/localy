fn ansi_256_to_rgb(idx: u8) -> [u8; 3] {
    match idx {
        0 => [20, 20, 20],
        1 => [205, 65, 65],
        2 => [78, 195, 92],
        3 => [225, 190, 75],
        4 => [82, 140, 235],
        5 => [195, 95, 220],
        6 => [72, 195, 210],
        7 => [208, 208, 208],
        8 => [115, 115, 115],
        9 => [255, 95, 95],
        10 => [102, 240, 118],
        11 => [255, 235, 105],
        12 => [112, 175, 255],
        13 => [235, 130, 255],
        14 => [100, 235, 250],
        15 => [248, 248, 248],
        16..=231 => {
            let n = idx - 16;
            let conv = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            [conv(n / 36), conv((n % 36) / 6), conv(n % 6)]
        }
        232..=255 => {
            let v = 8 + (idx - 232) * 10;
            [v, v, v]
        }
    }
}

fn legacy_code_to_rgb(code: char) -> Option<Option<[u8; 3]>> {
    match code.to_ascii_lowercase() {
        '0' => Some(Some([50, 50, 50])),
        '1' => Some(Some([65, 105, 215])),
        '2' => Some(Some([60, 180, 75])),
        '3' => Some(Some([60, 180, 185])),
        '4' => Some(Some([205, 65, 65])),
        '5' => Some(Some([185, 75, 195])),
        '6' => Some(Some([245, 175, 55])),
        '7' => Some(Some([175, 175, 175])),
        '8' => Some(Some([110, 110, 110])),
        '9' => Some(Some([100, 145, 255])),
        'a' => Some(Some([105, 245, 105])),
        'b' => Some(Some([95, 240, 245])),
        'c' => Some(Some([255, 95, 95])),
        'd' => Some(Some([255, 115, 245])),
        'e' => Some(Some([255, 245, 105])),
        'f' => Some(Some([245, 245, 245])),
        'r' => Some(None),
        _ => None,
    }
}

pub fn parse_colored_spans(input: &str) -> (String, Vec<(String, Option<[u8; 3]>)>) {
    let mut clean = String::with_capacity(input.len());
    let mut spans: Vec<(String, Option<[u8; 3]>)> = Vec::new();
    let mut cur_buf = String::new();
    let mut cur_color: Option<[u8; 3]> = None;
    let mut bold = false;

    let flush = |buf: &mut String, color: Option<[u8; 3]>, out: &mut Vec<(String, Option<[u8; 3]>)>| {
        if buf.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if last.1 == color {
                last.0.push_str(buf);
                buf.clear();
                return;
            }
        }
        out.push((std::mem::take(buf), color));
    };

    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(&'[') = chars.peek() {
                chars.next();
                let mut params = String::new();
                let mut final_ch = '\0';
                while let Some(&nc) = chars.peek() {
                    chars.next();
                    if ('@'..='~').contains(&nc) {
                        final_ch = nc;
                        break;
                    }
                    params.push(nc);
                }
                if final_ch == 'm' {
                    flush(&mut cur_buf, cur_color, &mut spans);
                    if params.is_empty() {
                        cur_color = None;
                        bold = false;
                    } else {
                        let nums: Vec<u16> = params
                            .split(';')
                            .map(|s| s.parse::<u16>().unwrap_or(0))
                            .collect();
                        let mut i = 0;
                        while i < nums.len() {
                            match nums[i] {
                                0 => {
                                    cur_color = None;
                                    bold = false;
                                }
                                1 => bold = true,
                                22 => bold = false,
                                39 => cur_color = None,
                                30..=37 => {
                                    let idx = (nums[i] - 30) as u8 + if bold { 8 } else { 0 };
                                    cur_color = Some(ansi_256_to_rgb(idx));
                                }
                                90..=97 => {
                                    cur_color = Some(ansi_256_to_rgb((nums[i] - 90 + 8) as u8));
                                }
                                38 if i + 2 < nums.len() && nums[i + 1] == 5 => {
                                    cur_color = Some(ansi_256_to_rgb(nums[i + 2].min(255) as u8));
                                    i += 2;
                                }
                                38 if i + 4 < nums.len() && nums[i + 1] == 2 => {
                                    cur_color = Some([
                                        nums[i + 2].min(255) as u8,
                                        nums[i + 3].min(255) as u8,
                                        nums[i + 4].min(255) as u8,
                                    ]);
                                    i += 4;
                                }
                                _ => {}
                            }
                            i += 1;
                        }
                    }
                }
            }
        } else if c == '§' {
            if let Some(&next) = chars.peek() {
                let lower = next.to_ascii_lowercase();
                if matches!(
                    lower,
                    '0'..='9' | 'a'..='f' | 'r' | 'k' | 'l' | 'm' | 'n' | 'o'
                ) {
                    chars.next();
                    if let Some(new_col) = legacy_code_to_rgb(lower) {
                        flush(&mut cur_buf, cur_color, &mut spans);
                        cur_color = new_col;
                    }
                } else {
                    clean.push(c);
                    cur_buf.push(c);
                }
            }
        } else if c != '\r' {
            clean.push(c);
            cur_buf.push(c);
        }
    }

    flush(&mut cur_buf, cur_color, &mut spans);
    (clean, spans)
}
