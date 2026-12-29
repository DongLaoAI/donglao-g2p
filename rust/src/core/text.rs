//! Character classes with Python's `str` semantics, and the text clean-up of `core/text.py`.

use std::collections::HashMap;
use std::sync::OnceLock;

use unicode_general_category::{GeneralCategory as G, get_general_category};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

pub fn is_decimal(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    get_general_category(c) == G::DecimalNumber
}

pub fn is_alpha(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
    )
}

pub fn is_alnum(c: char) -> bool {
    is_alpha(c)
        || matches!(
            get_general_category(c),
            G::DecimalNumber | G::LetterNumber | G::OtherNumber
        )
}

pub fn all_alpha(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_alpha)
}

/// Python `str.isupper()`: at least one cased letter, none lower-case.
pub fn is_upper(s: &str) -> bool {
    let mut cased = false;
    for c in s.chars() {
        match get_general_category(c) {
            G::UppercaseLetter | G::TitlecaseLetter => cased = true,
            G::LowercaseLetter => return false,
            _ => {}
        }
    }
    cased
}

const ALWAYS_PAIRS: &str = "ᴀa ʙb ᴄc ᴅd ᴇe ꜰf ɢg ʜh ɪi ᴊj ᴋk ʟl ᴍm ɴn ᴏo ᴘp ʀr ꜱs ᴛt ᴜu ᴠv ᴡw ʏy ᴢz ɦh ɡg ɩi ɱm ɳn ᵴs ƅb ƈc ƙk ṉn ɑa ɵo ʋv ";
const MIXED_PAIRS: &str = "аa еe оo рp сc уy хx іi ѕs јj ԁd ѵv АA ВB ЕE КK МM НH ОO РP СC ТT ХX αa οo νv ιi τt ρp υu κk ΑA ΒB ΕE ΗH ΙI ΚK ΜM ΝN ΟO ΡP ΤT ΧX ΥY ΖZ";

fn pairs(spec: &str) -> HashMap<char, char> {
    spec.split_whitespace()
        .map(|p| {
            let mut it = p.chars();
            (it.next().unwrap(), it.next().unwrap())
        })
        .collect()
}

fn always() -> &'static HashMap<char, char> {
    static M: OnceLock<HashMap<char, char>> = OnceLock::new();
    M.get_or_init(|| pairs(ALWAYS_PAIRS))
}

fn mixed() -> &'static HashMap<char, char> {
    static M: OnceLock<HashMap<char, char>> = OnceLock::new();
    M.get_or_init(|| pairs(MIXED_PAIRS))
}

/// `text` with lookalike letters replaced; the same length, the same positions.
pub fn fold(text: &str) -> String {
    if text.is_ascii()
        || !text
            .chars()
            .any(|c| always().contains_key(&c) || mixed().contains_key(&c))
    {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_alpha(chars[i]) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && is_alpha(chars[j]) {
            j += 1;
        }
        let word: Vec<char> = chars[i..j]
            .iter()
            .map(|c| *always().get(c).unwrap_or(c))
            .collect();
        let latin = word.iter().any(|c| {
            c.is_ascii()
                || ('\u{00c0}'..='\u{024f}').contains(c)
                || ('\u{1e00}'..='\u{1eff}').contains(c)
        });
        if word.iter().any(|c| mixed().contains_key(c)) && latin {
            out.extend(word.iter().map(|c| *mixed().get(c).unwrap_or(c)));
        } else {
            out.extend(word.iter());
        }
        i = j;
    }
    out
}

pub fn nfc(text: &str) -> String {
    text.nfc().collect()
}

pub fn clean(word: &str) -> String {
    let swapped: String = word
        .chars()
        .map(|c| match c {
            'ð' => 'đ',
            'Ð' => 'Đ',
            c => c,
        })
        .collect();
    swapped.nfc().collect::<String>().to_lowercase()
}

pub fn strip_accents(word: &str) -> String {
    clean(word)
        .nfd()
        .filter(|c| canonical_combining_class(*c) == 0)
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect::<String>()
}

pub fn prepare(text: &str) -> String {
    fold(&nfc(text))
}
