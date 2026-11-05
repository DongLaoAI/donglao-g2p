//! Character classes with the meaning the Python code gives them, and the check that decides whether a text is one this core
//! reads at all.
//!
//! The Python scanner relies on `str.isalpha`, `\w`, `\d`, `\s` and `str.lower`. Rust's definitions differ for some exotic
//! characters (marks, connector punctuation, numeric symbols), so the core accepts only text made of characters on which the two
//! agree: ASCII, Latin letters, and a list of symbols and punctuation that are neither letters, digits, marks nor whitespace.
//! Anything else makes `supported` false and the caller falls back to the Python code.

pub fn is_latin_letter(c: char) -> bool {
    let u = c as u32;
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    ((0xC0..=0x24F).contains(&u) && u != 0xD7 && u != 0xF7 && u != 0x130 && u != 0x131 && u != 0x17F
            && !matches!(u, 0x1C5 | 0x1C8 | 0x1CB | 0x1F2))  // titlecase digraphs: isupper differs between the languages
        || (0x1E00..=0x1EFF).contains(&u)
}

/// Non-ASCII characters that are not letters, digits, marks, connectors or whitespace in either language's definition.
fn is_plain_symbol(c: char) -> bool {
    let u = c as u32;
    matches!(u,
        0xA1..=0xA9 | 0xAB..=0xB1 | 0xB4 | 0xB6..=0xB8 | 0xBB | 0xBF | 0xD7 | 0xF7
        | 0x2010..=0x2027 | 0x2030..=0x203E | 0x2041..=0x2053 | 0x2055..=0x205E
        | 0x20A0..=0x20C0 | 0x2122
        | 0x2190..=0x23FF | 0x2500..=0x2775 | 0x2794..=0x27BF | 0x2B00..=0x2BFF
        | 0x1F300..=0x1FAFF)
        && !c.is_alphanumeric()
        && !c.is_whitespace()
}

/// May this text go through the native code?
pub fn supported(text: &str) -> bool {
    text.chars().all(|c| {
        if c.is_ascii() {
            !(c.is_ascii_control() && !matches!(c, '\t' | '\n' | '\r' | '\u{0b}' | '\u{0c}'))
        } else {
            is_latin_letter(c) || is_plain_symbol(c)
        }
    })
}

/// First-character class used to pick a scanner: 'D' digit, 'L' letter (what `str.isalnum` says), 'O' anything else.
pub fn char_class(c: char) -> usize {
    if c.is_ascii_digit() {
        1
    } else if is_latin_letter(c) {
        0
    } else {
        2
    }
}

pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{0b}' | '\u{0c}')
}

/// Python's `str.isalpha` for the characters `supported` lets through.
pub fn is_alpha(c: char) -> bool {
    is_latin_letter(c)
}

pub fn count(s: &str) -> usize {
    s.chars().count()
}
