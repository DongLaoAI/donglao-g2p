//! Vietnamese orthography helpers (mirror of `vi/orthography.py`).
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

pub const VOWELS: &str = "aăâeêioôơuưy";
const VN_ONLY: &str = "ăâêôơưđ";

pub fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

fn tone_of(c: char) -> Option<u8> {
    match c {
        '\u{0300}' => Some(2),
        '\u{0301}' => Some(3),
        '\u{0309}' => Some(4),
        '\u{0303}' => Some(5),
        '\u{0323}' => Some(6),
        _ => None,
    }
}

/// NFC, lower case, legacy letters repaired.
pub fn clean(word: &str) -> String {
    let fixed: String = word
        .chars()
        .map(|c| match c {
            'ð' => 'đ',
            'Ð' => 'Đ',
            other => other,
        })
        .collect();
    fixed.nfc().collect::<String>().to_lowercase()
}

/// `(letters without the tone mark, tone)`; the last mark written wins, as in the Python loop.
pub fn split_tone(word: &str) -> (String, u8) {
    let mut tone = 1u8;
    let mut kept = String::new();
    for c in clean(word).nfd() {
        match tone_of(c) {
            Some(t) => tone = t,
            None => kept.push(c),
        }
    }
    (kept.nfc().collect(), tone)
}

pub fn has_vn_marks(word: &str) -> bool {
    let w = clean(word);
    w.chars().any(|c| VN_ONLY.contains(c)) || w.nfd().any(|c| tone_of(c).is_some())
}

pub fn strip_accents(word: &str) -> String {
    let s: String = clean(word).nfd().filter(|&c| canonical_combining_class(c) == 0).collect();
    s.replace('đ', "d")
}
