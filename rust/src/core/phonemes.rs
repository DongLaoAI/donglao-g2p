//! The output notation: the closed set of symbols a result is written in, and how a hand-given word is checked.
//! A Vietnamese word is one syllable with its tone digit last (`ɓaːn5`; the level tone has none: `sin`), an English word its
//! phonemes run together, the primary stressed vowel being one symbol with its mark (`mˈɑːrkət`). `,` and `.` are the only punctuation,
//! written against the word before it.
use super::text;

const VI_ONSETS: &[&str] = &[
    "ɓ", "ɗ", "m", "f", "v", "t", "tʰ", "z", "n", "s", "l", "c", "ɲ", "k", "x", "ɣ", "ŋ", "h", "p",
    "ʔ",
];
const VI_GLIDES: &[&str] = &["w", "j"];
const VI_NUCLEI: &[&str] = &[
    "i", "e", "ɛ", "ɯ", "ɤ", "ɤː", "əː", "ə", "a", "aː", "ɔ", "o", "u", "iə", "ɯə", "uə",
];
const VI_CODAS: &[&str] = &["p", "t", "k", "c", "m", "n", "ŋ", "ɲ"];
pub const VI_TONES: &[&str] = &["2", "1", "3", "4", "5"];
const EN_STRESSED: &[&str] = &[
    "ˈɑː", "ˈæ", "ˈʌ", "ˈə", "ˈɔː", "ˈaʊ", "ˈɛ", "ˈɝː", "ˈɚ", "ˈeɪ", "ˈɪ", "ˈi", "ˈiː", "ˈoʊ",
    "ˈɔɪ", "ˈʊ", "ˈuː", "ˈaɪ",
];
const EN_VOWELS: &[&str] = &[
    "ɑː", "æ", "ʌ", "ə", "ɔː", "aʊ", "ɛ", "ɝː", "ɚ", "eɪ", "ɪ", "i", "iː", "oʊ", "ɔɪ", "ʊ", "uː",
    "aɪ",
];
const EN_CONSONANTS: &[&str] = &[
    "b", "tʃ", "d", "ð", "f", "ɡ", "h", "dʒ", "k", "l", "m", "n", "ŋ", "p", "r", "s", "ʃ", "t",
    "θ", "v", "w", "j", "z", "ʒ",
];
const STRUCTURE: &[&str] = &[" ", ".", ","];

/// Non-verbal sounds: (name written `[name]`, English alias, symbol). Append new ones at the end: a symbol's position in
/// `vocab` is its id in trained models.
pub const NONVERBAL: &[(&str, &str, &str)] = &[
    ("cười", "laugh", "⓪"),
    ("hắt hơi", "sneeze", "①"),
    ("hắng giọng", "throat clearing", "②"),
    ("ngân nga", "hum", "③"),
    ("ợ", "burp", "④"),
    ("ho", "cough", "⑤"),
    ("rên", "moan", "⑥"),
    ("thở dài", "sigh", "⑦"),
];

/// The compact notation: every symbol of two or more chars written as one char, so that one char is one symbol (for models
/// that read a character per token). Capitals and `Ə` are unstressed symbols, Cyrillic letters the stressed vowels.
#[rustfmt::skip]
const COMPACT: &[(&str, char)] = &[
    ("tʰ", 'T'), ("tʃ", 'C'), ("dʒ", 'J'), ("aː", 'A'), ("əː", 'Ə'), ("ɤː", 'G'), ("iə", 'I'), ("ɯə", 'W'), ("uə", 'U'),
    ("ɑː", 'Q'), ("ɔː", 'O'), ("ɝː", 'R'), ("iː", 'E'), ("uː", 'V'), ("eɪ", 'Y'), ("aɪ", 'X'), ("oʊ", 'F'), ("aʊ", 'B'),
    ("ɔɪ", 'Z'),
    ("ˈɑː", 'б'), ("ˈæ", 'г'), ("ˈʌ", 'д'), ("ˈə", 'ж'), ("ˈɔː", 'з'), ("ˈaʊ", 'и'), ("ˈɛ", 'й'), ("ˈɝː", 'л'),
    ("ˈɚ", 'п'), ("ˈeɪ", 'ф'), ("ˈɪ", 'ц'), ("ˈi", 'ч'), ("ˈiː", 'ш'), ("ˈoʊ", 'щ'), ("ˈɔɪ", 'ы'), ("ˈʊ", 'э'),
    ("ˈuː", 'ю'), ("ˈaɪ", 'я'),
];

/// Rewrite a result in the compact notation; spaces and punctuation stay as they are.
pub fn compact(text: &str) -> String {
    // Every symbol of two or more chars is in `COMPACT`, so taking its longest match is the same cut as `tokenize`.
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let found = COMPACT
            .iter()
            .filter(|(s, _)| s.starts_with(c) && rest.starts_with(s))
            .max_by_key(|(s, _)| s.len());
        match found {
            Some((s, alias)) => {
                out.push(*alias);
                rest = &rest[s.len()..];
            }
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// The inverse of `compact`: back to IPA.
pub fn expand(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match COMPACT.iter().find(|(_, a)| *a == c) {
            Some((s, _)) => out.push_str(s),
            None => out.push(c),
        }
    }
    out
}

/// Every char a compact result can hold.
pub fn compact_vocab() -> Vec<String> {
    vocab().iter().map(|s| compact(s)).collect()
}

/// Every symbol, in the order of the groups above, without repeats.
pub fn vocab() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    let nonverbal: Vec<&'static str> = NONVERBAL.iter().map(|t| t.2).collect();
    for group in [
        VI_ONSETS,
        VI_GLIDES,
        VI_NUCLEI,
        VI_CODAS,
        VI_TONES,
        EN_VOWELS,
        EN_CONSONANTS,
        EN_STRESSED,
        STRUCTURE,
        &nonverbal,
    ] {
        for t in group {
            if !out.contains(t) {
                out.push(t);
            }
        }
    }
    out
}

/// The longest symbol starting at `chars[i..]`, as its length in chars.
fn longest(symbols: &[&str], chars: &[char], i: usize) -> Option<usize> {
    let max = symbols
        .iter()
        .map(|s| s.chars().count())
        .max()
        .unwrap_or(1)
        .min(chars.len() - i);
    (1..=max).rev().find(|&size| {
        let s: String = chars[i..i + size].iter().collect();
        symbols.contains(&s.as_str())
    })
}

/// Cut a result (or one word) into symbols, longest match first.
pub fn tokenize(text: &str) -> Result<Vec<String>, String> {
    let symbols = vocab();
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match longest(&symbols, &chars, i) {
            Some(size) => {
                out.push(chars[i..i + size].iter().collect());
                i += size;
            }
            None => {
                return Err(format!(
                    "{:?} is not a symbol of the notation",
                    chars[i].to_string()
                ));
            }
        }
    }
    Ok(out)
}

/// The characters of `text` that are not part of the notation.
pub fn check(text: &str) -> Vec<String> {
    let symbols = vocab();
    let chars: Vec<char> = text.chars().collect();
    let mut bad = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match longest(&symbols, &chars, i) {
            Some(size) => i += size,
            None => {
                bad.push(chars[i].to_string());
                i += 1;
            }
        }
    }
    bad
}

/// The symbols of one written word; a new syllable opens at every stress mark (only the symbols are needed here).
fn parse_word(word: &str) -> Result<(), String> {
    let word = word.trim();
    if word.contains(' ') {
        return Err("one word only: no space".into());
    }
    if word.contains('.') {
        return Err("a dot is punctuation, not a syllable separator: write the syllables of a word run together".into());
    }
    let symbols = tokenize(word)?;
    let is_vowel = |s: &str| {
        let s = s.trim_start_matches('ˈ').trim_end_matches('ː');
        VI_NUCLEI.contains(&s) || EN_VOWELS.contains(&s) || matches!(s, "a" | "e" | "i" | "o" | "u")
    };
    if !symbols.iter().any(|s| is_vowel(s)) {
        return Err("no vowel".into());
    }
    let digits: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| VI_TONES.contains(&s.as_str()))
        .map(|(i, _)| i)
        .collect();
    if !digits.is_empty() && digits != [symbols.len() - 1] {
        return Err("a tone digit can only be the last symbol".into());
    }
    Ok(())
}

/// One or several words written in the notation (`ka0`, `za0 lo0`).
pub fn parse_words(text: &str) -> Result<(), String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Err("empty".into());
    }
    words.into_iter().try_for_each(parse_word)
}

/// Validate a user lexicon and key it the way the pipeline looks words up: `(prepared lower-case word, phonemes)`, a repeated key
/// keeping its first position and its last value.
pub fn validate_lexicon(entries: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (word, phones) in entries {
        if word.trim().is_empty()
            || word.split_whitespace().count() != 1
            || !word.chars().any(text::is_alnum)
            || word.contains('<')
            || word.contains('>')
        {
            return Err(format!(
                "lexicon keys must be single non-empty words, got {}",
                py_repr(word)
            ));
        }
        parse_words(phones).map_err(|e| format!("lexicon[{}]: {e}", py_repr(word)))?;
        let key = text::prepare(word.trim()).to_lowercase();
        let value = phones.split_whitespace().collect::<Vec<_>>().join(" ");
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => out.push((key, value)),
        }
    }
    Ok(out)
}

fn py_repr(s: &str) -> String {
    format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"))
}
