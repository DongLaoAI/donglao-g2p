//! Number words and number parsing (mirror of `vi/numbers.py`, `en/numbers.py`, `numfmt.py`).
use crate::types::{Bail, Lang, R};

// ---------------------------------------------------------------------------------------------------------------- parsing
pub struct Num {
    pub negative: bool,
    pub integer: String,
    pub frac: String,
    pub mark: Option<char>,
    pub grouped: bool,
}

/// `^\d{1,3}(?:[.,]\d{3})+$`
fn group3(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if !(1..=3).contains(&i) {
        return false;
    }
    let mut groups = 0;
    while i < b.len() {
        if !(b[i] == b'.' || b[i] == b',') || i + 4 > b.len() || !b[i + 1..i + 4].iter().all(|c| c.is_ascii_digit()) {
            return false;
        }
        i += 4;
        groups += 1;
    }
    groups >= 1
}

pub fn looks_grouped(text: &str) -> bool {
    let mut seps = text.chars().filter(|c| *c == '.' || *c == ',').collect::<Vec<_>>();
    seps.sort();
    seps.dedup();
    group3(text) && seps.len() == 1
}

pub fn parse_number(text: &str, lang: Lang) -> Num {
    let mut text = text.trim();
    let negative = text.starts_with('-') || text.starts_with('−');
    if negative {
        text = &text[text.chars().next().unwrap().len_utf8()..];
    }
    let has_comma = text.contains(',');
    let has_dot = text.contains('.');
    if has_comma && has_dot {
        let last = text.rfind(',').max(text.rfind('.')).unwrap();
        let integer: String = text[..last].chars().filter(|c| *c != '.' && *c != ',').collect();
        return Num { negative, integer, frac: text[last + 1..].to_string(), mark: text[last..].chars().next(), grouped: true };
    }
    if has_comma || has_dot {
        let sep = if has_comma { ',' } else { '.' };
        let parts: Vec<&str> = text.split(sep).collect();
        if parts.len() > 2 {
            return Num { negative, integer: parts.concat(), frac: String::new(), mark: None, grouped: group3(text) };
        }
        let (head, tail) = (parts[0], parts[1]);
        let group_mark = if lang == Lang::Vi { '.' } else { ',' };
        if sep == group_mark && tail.len() == 3 && (1..=3).contains(&head.len()) && !head.starts_with('0') {
            return Num { negative, integer: format!("{head}{tail}"), frac: String::new(), mark: None, grouped: true };
        }
        return Num { negative, integer: head.to_string(), frac: tail.to_string(), mark: Some(sep), grouped: false };
    }
    Num { negative, integer: text.to_string(), frac: String::new(), mark: None, grouped: false }
}

/// `int(s)` for the digit strings the callers guarantee to be short; longer ones make the caller bail.
pub fn int(s: &str) -> R<u64> {
    if s.is_empty() {
        return Ok(0);
    }
    if s.len() > 18 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Bail);
    }
    s.parse::<u64>().map_err(|_| Bail)
}

// ------------------------------------------------------------------------------------------------------------ Vietnamese
pub const VI_ONES: [&str; 10] = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];

#[derive(Clone, Copy)]
pub struct Style {
    pub zero_tens: &'static str,
    pub thousand: &'static str,
}
pub const NORTH: Style = Style { zero_tens: "lẻ", thousand: "nghìn" };
pub const SOUTH: Style = Style { zero_tens: "linh", thousand: "ngàn" };

fn vi_tens_ones(n: u64) -> String {
    if n < 10 {
        return VI_ONES[n as usize].to_string();
    }
    let (tens, ones) = (n / 10, n % 10);
    let head = if tens == 1 { "mười".to_string() } else { format!("{} mươi", VI_ONES[tens as usize]) };
    match ones {
        0 => head,
        5 => format!("{head} lăm"),
        1 if tens > 1 => format!("{head} mốt"),
        _ => format!("{head} {}", VI_ONES[ones as usize]),
    }
}

fn vi_group(n: u64, leading: bool, style: Style) -> String {
    let (hundreds, rest) = (n / 100, n % 100);
    let mut parts: Vec<String> = vec![];
    if hundreds > 0 {
        parts.push(format!("{} trăm", VI_ONES[hundreds as usize]));
    } else if !leading {
        parts.push("không trăm".to_string());
    }
    if rest == 0 {
    } else if rest < 10 {
        if hundreds > 0 || !leading {
            parts.push(format!("{} {}", style.zero_tens, VI_ONES[rest as usize]));
        } else {
            parts.push(VI_ONES[rest as usize].to_string());
        }
    } else {
        parts.push(vi_tens_ones(rest));
    }
    parts.join(" ")
}

fn vi_below_billion(n: u64, leading: bool, style: Style) -> String {
    let mut parts: Vec<String> = vec![];
    let (millions, rest) = (n / 1_000_000, n % 1_000_000);
    let (thousands, units) = (rest / 1000, rest % 1000);
    for (value, name) in [(millions, "triệu"), (thousands, style.thousand), (units, "")] {
        if value > 0 {
            let words = vi_group(value, leading && parts.is_empty(), style);
            parts.push(format!("{words} {name}").trim().to_string());
        }
    }
    parts.join(" ")
}

pub fn vi_cardinal(n: u64, style: Style) -> String {
    if n == 0 {
        return VI_ONES[0].to_string();
    }
    if n >= 1_000_000_000 {
        let (high, low) = (n / 1_000_000_000, n % 1_000_000_000);
        let words = format!("{} tỷ", vi_cardinal(high, style));
        return if low > 0 { format!("{words} {}", vi_below_billion(low, false, style)) } else { words };
    }
    vi_below_billion(n, true, style)
}

pub fn vi_digits(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_digit()).map(|c| VI_ONES[c as usize - '0' as usize]).collect::<Vec<_>>().join(" ")
}

fn vi_fraction_digits(frac: &str, style: Style) -> R<String> {
    if frac.len() <= 2 && !frac.starts_with('0') {
        Ok(vi_cardinal(int(frac)?, style))
    } else {
        Ok(vi_digits(frac))
    }
}

pub fn vi_decimal(integer: &str, frac: &str, mark: &str, style: Style) -> R<String> {
    let words = vi_cardinal(int(integer)?, style);
    if frac.is_empty() {
        Ok(words)
    } else {
        Ok(format!("{words} {mark} {}", vi_fraction_digits(frac, style)?))
    }
}

pub fn vi_ordinal(n: u64, style: Style) -> String {
    match n {
        1 => "nhất".to_string(),
        4 => "tư".to_string(),
        _ => vi_cardinal(n, style),
    }
}

// --------------------------------------------------------------------------------------------------------------- English
const EN_ONES: [&str; 20] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen",
    "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
];
const EN_TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn en_below_thousand(n: u64) -> R<String> {
    let mut parts: Vec<String> = vec![];
    let (hundreds, rest) = (n / 100, n % 100);
    if hundreds > 0 {
        parts.push(format!("{} hundred", EN_ONES.get(hundreds as usize).ok_or(Bail)?));
    }
    if rest >= 20 {
        let (tens, ones) = (rest / 10, rest % 10);
        parts.push(EN_TENS[tens as usize].to_string() + &if ones > 0 { format!(" {}", EN_ONES[ones as usize]) } else { String::new() });
    } else if rest > 0 {
        parts.push(EN_ONES[rest as usize].to_string());
    }
    Ok(parts.join(" "))
}

pub fn en_cardinal(mut n: u64) -> R<String> {
    if n == 0 {
        return Ok(EN_ONES[0].to_string());
    }
    let mut parts: Vec<String> = vec![];
    for (value, name) in [(1_000_000_000_000u64, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand")] {
        let count = n / value;
        n %= value;
        if count > 0 {
            parts.push(format!("{} {name}", en_below_thousand(count)?));
        }
    }
    if n > 0 {
        parts.push(en_below_thousand(n)?);
    }
    Ok(parts.join(" "))
}

pub fn en_ordinal(n: u64) -> R<String> {
    let cardinal = en_cardinal(n)?;
    let mut words: Vec<String> = cardinal.split(' ').map(|s| s.to_string()).collect();
    let last = words.last().cloned().unwrap();
    let irregular = match last.as_str() {
        "one" => Some("first"), "two" => Some("second"), "three" => Some("third"), "five" => Some("fifth"),
        "eight" => Some("eighth"), "nine" => Some("ninth"), "twelve" => Some("twelfth"),
        _ => None,
    };
    let new = if let Some(w) = irregular {
        w.to_string()
    } else if let Some(stem) = last.strip_suffix('y') {
        format!("{stem}ieth")
    } else {
        format!("{last}th")
    };
    *words.last_mut().unwrap() = new;
    Ok(words.join(" "))
}

pub fn en_year(n: u64) -> R<String> {
    if !(1000..=9999).contains(&n) || n % 1000 == 0 || (2000..=2009).contains(&n) {
        return en_cardinal(n);
    }
    let (high, low) = (n / 100, n % 100);
    if low == 0 {
        return Ok(format!("{} hundred", en_cardinal(high)?));
    }
    if low < 10 {
        return Ok(format!("{} oh {}", en_cardinal(high)?, EN_ONES[low as usize]));
    }
    Ok(format!("{} {}", en_cardinal(high)?, en_cardinal(low)?))
}

pub fn en_digits(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_digit()).map(|c| EN_ONES[c as usize - '0' as usize]).collect::<Vec<_>>().join(" ")
}

pub fn en_fraction(top: u64, bottom: u64) -> R<String> {
    let name = if bottom == 2 {
        (if top == 1 { "half" } else { "halves" }).to_string()
    } else if bottom == 4 {
        (if top == 1 { "quarter" } else { "quarters" }).to_string()
    } else {
        en_ordinal(bottom)? + if top == 1 { "" } else { "s" }
    };
    Ok(format!("{} {}", en_cardinal(top)?, name))
}
