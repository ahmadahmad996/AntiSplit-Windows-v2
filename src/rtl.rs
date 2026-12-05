//! Arabic / Persian shaping and simple bidi reordering for egui (which lays out text left to right only).

#[derive(Clone, Copy, PartialEq)]
enum J {
    Dual,
    Right,
    None,
}

/// (isolated form, joining type). Forms: iso, fin, ini, med are consecutive (Right-joining: iso, fin).
fn info(c: char) -> Option<(u32, J, bool)> {
    // bool = forms are in Presentation Forms A ordering (same layout iso/fin/ini/med)
    let (b, j) = match c as u32 {
        0x0621 => (0xFE80, J::None),
        0x0622 => (0xFE81, J::Right),
        0x0623 => (0xFE83, J::Right),
        0x0624 => (0xFE85, J::Right),
        0x0625 => (0xFE87, J::Right),
        0x0626 => (0xFE89, J::Dual),
        0x0627 => (0xFE8D, J::Right),
        0x0628 => (0xFE8F, J::Dual),
        0x0629 => (0xFE93, J::Right),
        0x062A => (0xFE95, J::Dual),
        0x062B => (0xFE99, J::Dual),
        0x062C => (0xFE9D, J::Dual),
        0x062D => (0xFEA1, J::Dual),
        0x062E => (0xFEA5, J::Dual),
        0x062F => (0xFEA9, J::Right),
        0x0630 => (0xFEAB, J::Right),
        0x0631 => (0xFEAD, J::Right),
        0x0632 => (0xFEAF, J::Right),
        0x0633 => (0xFEB1, J::Dual),
        0x0634 => (0xFEB5, J::Dual),
        0x0635 => (0xFEB9, J::Dual),
        0x0636 => (0xFEBD, J::Dual),
        0x0637 => (0xFEC1, J::Dual),
        0x0638 => (0xFEC5, J::Dual),
        0x0639 => (0xFEC9, J::Dual),
        0x063A => (0xFECD, J::Dual),
        0x0641 => (0xFED1, J::Dual),
        0x0642 => (0xFED5, J::Dual),
        0x0643 => (0xFED9, J::Dual),
        0x0644 => (0xFEDD, J::Dual),
        0x0645 => (0xFEE1, J::Dual),
        0x0646 => (0xFEE5, J::Dual),
        0x0647 => (0xFEE9, J::Dual),
        0x0648 => (0xFEED, J::Right),
        0x0649 => (0xFEEF, J::Right),
        0x064A => (0xFEF1, J::Dual),
        0x067E => (0xFB56, J::Dual),
        0x0686 => (0xFB7A, J::Dual),
        0x0698 => (0xFB8A, J::Right),
        0x06A9 => (0xFB8E, J::Dual),
        0x06AF => (0xFB92, J::Dual),
        0x06CC => (0xFBFC, J::Dual),
        _ => return None,
    };
    Some((b, j, false))
}

fn transparent(c: char) -> bool {
    matches!(c as u32, 0x064B..=0x065F | 0x0670)
}

fn joins_next(c: Option<char>) -> bool {
    // can this char connect to the following letter?
    match c {
        Some('\u{0640}') => true,
        Some(c) => matches!(info(c), Some((_, J::Dual, _))),
        None => false,
    }
}

fn joins_prev(c: Option<char>) -> bool {
    match c {
        Some('\u{0640}') => true,
        Some(c) => matches!(info(c), Some((_, J::Dual | J::Right, _))),
        None => false,
    }
}

pub fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

pub fn has_rtl(s: &str) -> bool {
    s.chars().any(is_rtl_char)
}

/// Replaces Arabic letters with their contextual presentation forms.
pub fn shape(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let prev_letter = |i: usize| -> Option<char> { chars[..i].iter().rev().find(|c| !transparent(**c)).copied() };
    let next_letter = |i: usize| -> Option<char> { chars[i + 1..].iter().find(|c| !transparent(**c)).copied() };
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let Some((base, j, _)) = info(c) else {
            out.push(c);
            i += 1;
            continue;
        };
        let p = joins_next(prev_letter(i));
        // lam + alef ligature
        if c == '\u{0644}' {
            if let Some(ni) = (i + 1..chars.len()).find(|&k| !transparent(chars[k])) {
                let lig = match chars[ni] {
                    '\u{0622}' => Some(0xFEF5),
                    '\u{0623}' => Some(0xFEF7),
                    '\u{0625}' => Some(0xFEF9),
                    '\u{0627}' => Some(0xFEFB),
                    _ => None,
                };
                if let Some(l) = lig {
                    out.push(char::from_u32(if p { l + 1 } else { l }).unwrap());
                    i = ni + 1;
                    continue;
                }
            }
        }
        let n = joins_prev(next_letter(i));
        let form = match j {
            J::None => 0,
            J::Right => {
                if p { 1 } else { 0 }
            }
            J::Dual => match (p, n) {
                (true, true) => 3,
                (true, false) => 1,
                (false, true) => 2,
                _ => 0,
            },
        };
        out.push(char::from_u32(base + form).unwrap_or(c));
        i += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    L,
    R,
    N,
}

fn dir(c: char) -> Dir {
    if is_rtl_char(c) {
        Dir::R
    } else if c.is_alphanumeric() {
        Dir::L
    } else {
        Dir::N
    }
}

fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

/// Shapes and reorders one line for display, with an RTL paragraph direction when `rtl_para`.
fn line(s: &str, rtl_para: bool) -> String {
    let shaped = shape(s);
    let chars: Vec<char> = shaped.chars().collect();
    let dirs: Vec<Dir> = chars.iter().map(|c| dir(*c)).collect();
    // resolve neutrals: between two strong chars of the same direction take it, else paragraph direction
    let para = if rtl_para { Dir::R } else { Dir::L };
    let mut res = dirs.clone();
    let mut i = 0;
    while i < chars.len() {
        if dirs[i] != Dir::N {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && dirs[i] == Dir::N {
            i += 1;
        }
        let before = if start == 0 { para } else { res[start - 1] };
        let after = if i >= chars.len() { para } else { dirs[i] };
        // ".apk", "-v2": punctuation glued to a following Latin word belongs to it
        let d = if before == after { before } else { para };
        for r in res.iter_mut().take(i).skip(start) {
            *r = d;
        }
        if after == Dir::L {
            let mut k = i;
            while k > start && matches!(chars[k - 1], '.' | '-' | '_' | '+' | '#' | '@' | '/' | '\\') {
                k -= 1;
                res[k] = Dir::L;
            }
        }
    }
    // build runs
    let mut runs: Vec<(Dir, Vec<char>)> = vec![];
    for (k, c) in chars.iter().enumerate() {
        match runs.last_mut() {
            Some((d, v)) if *d == res[k] => v.push(*c),
            _ => runs.push((res[k], vec![*c])),
        }
    }
    if rtl_para {
        runs.reverse();
    } else {
        // LTR paragraph: only RTL runs flip internally, order stays
    }
    let mut out = String::with_capacity(shaped.len());
    for (d, v) in runs {
        if d == Dir::R {
            out.extend(v.into_iter().rev().map(mirror));
        } else {
            out.extend(v);
        }
    }
    out
}

/// Prepares text for egui. RTL UI: every line uses RTL direction. Otherwise only lines with Arabic are reordered.
pub fn vis(s: &str, rtl_ui: bool) -> String {
    if !rtl_ui && !has_rtl(s) {
        return s.to_string();
    }
    s.split('\n')
        .map(|l| {
            let para = rtl_ui || l.chars().find(|c| dir(*c) != Dir::N).map_or(false, is_rtl_char);
            line(l, para)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lam_alef_and_order() {
        // "لا" -> isolated lam-alef ligature
        assert_eq!(shape("لا"), "\u{FEFB}");
        // Arabic word followed by number: number stays left-to-right
        let v = vis("ملف 12", true);
        assert!(v.starts_with("12"));
        // file extensions keep their dot in front
        assert!(vis("ملف .apk", true).starts_with(".apk"));
        // brackets around Latin text stay balanced
        assert!(vis("تثبيت (ADB)", true).starts_with("(ADB)"));
    }
}
