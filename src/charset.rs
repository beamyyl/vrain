//! What the rain is made of.

/// what `t` steps through: (name, description)
pub const NAMES: &[(&str, &str)] = &[
    ("matrix", "half-width katakana, digits and a few symbols"),
    ("katakana", "half-width katakana ｱｲｳｴｵ"),
    ("hiragana", "あいうえお (double width)"),
    ("kanji", "common kanji 日月火水木 (double width)"),
    ("ascii", "every printable ASCII character"),
    ("letters", "a-z A-Z"),
    ("digits", "0-9"),
    ("binary", "0 1"),
    ("hex", "0-9 A-F"),
    ("braille", "⠁⠂⠃ dots"),
    ("blocks", "░▒▓█ shades and blocks"),
    ("greek", "αβγδ ΑΒΓΔ"),
    ("cyrillic", "абвг АБВГ"),
    ("runes", "ᚠᚢᚦᚨᚱ"),
    ("math", "∀∂∃∑∫√∞≈"),
];

fn range(a: u32, b: u32) -> impl Iterator<Item = char> {
    (a..=b).filter_map(char::from_u32)
}

pub struct Charset {
    pub chars: Vec<char>,
    /// characters two cells wide (CJK): the rain uses every other column
    pub wide: bool,
}

impl Charset {
    /// a name from NAMES, or `custom:<characters>`
    pub fn get(name: &str) -> Option<Charset> {
        if let Some(chars) = name.strip_prefix("custom:") {
            let chars: Vec<char> = chars.chars().filter(|c| !c.is_control()).collect();
            if chars.is_empty() {
                return None;
            }
            let wide = chars.iter().all(|&c| is_wide(c));
            return Some(Charset { chars, wide });
        }
        let mut wide = false;
        let chars: Vec<char> = match name {
            "matrix" => range(0xFF66, 0xFF9D).chain('0'..='9').chain("Z:.\"=*+-<>¦|╌".chars()).collect(),
            "katakana" | "kana" => range(0xFF66, 0xFF9D).collect(),
            "hiragana" => {
                wide = true;
                range(0x3041, 0x3093).collect()
            }
            "kanji" => {
                wide = true;
                "日月火水木金土年時分秒上下左右中大小山川田人口目耳手足力心夢光闇電脳界零壱弐参四五六七八九十百千万円刀龍神鬼雨雪風空海星"
                    .chars()
                    .collect()
            }
            "ascii" => ('!'..='~').collect(),
            "letters" => ('a'..='z').chain('A'..='Z').collect(),
            "digits" => ('0'..='9').collect(),
            "binary" => vec!['0', '1'],
            "hex" => ('0'..='9').chain('A'..='F').collect(),
            "braille" => range(0x2801, 0x28FF).collect(),
            "blocks" => "░▒▓█▀▄▌▐▖▗▘▙▚▛▜▝▞▟■□▪▫".chars().collect(),
            "greek" => range(0x03B1, 0x03C9).chain(range(0x0391, 0x03A9)).filter(|&c| c != '\u{03A2}').collect(),
            "cyrillic" => range(0x0430, 0x044F).chain(range(0x0410, 0x042F)).collect(),
            "runes" => range(0x16A0, 0x16EA).collect(),
            "math" => "∀∂∃∄∅∆∇∈∉∋∏∑−∓∗∘√∛∜∝∞∟∠∡∢∣∥∧∨∩∪∫∬∮∴∵∼≈≠≡≤≥⊂⊃⊆⊇⊕⊗⊥⋅⌈⌉⌊⌋".chars().collect(),
            _ => return None,
        };
        Some(Charset { chars, wide })
    }
}

/// East Asian wide (two cells): the CJK ranges, roughly
pub fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF |
        0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 |
        0xFFE0..=0xFFE6 | 0x1F300..=0x1F64F | 0x1F900..=0x1F9FF | 0x20000..=0x3FFFD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sets() {
        for (name, _) in NAMES {
            let c = Charset::get(name).unwrap_or_else(|| panic!("{name}"));
            assert!(c.chars.len() >= 2, "{name}");
            // a set is all one width, or the columns would go out of line
            assert!(c.chars.iter().all(|&ch| is_wide(ch) == c.wide), "{name}");
        }
        assert!(!Charset::get("katakana").unwrap().wide);
        assert!(Charset::get("custom:愛と").unwrap().wide);
        assert!(Charset::get("custom:").is_none());
        assert!(Charset::get("klingon").is_none());
    }
}
