//! Verbalisation: a typed segment -> the words a speaker would say (mirror of `vi/verbalize.py` and `en/verbalize.py`).
use crate::lexicon::Lexicon;
use crate::numbers::{self as nw, Style};
use crate::syllable;
use crate::text::{is_latin_letter, is_space};
use crate::types::*;
use std::collections::HashMap;

pub struct Verbal {
    pub style: Style,
    pub vi_abbrev: HashMap<String, String>,
    pub vi_units: HashMap<String, String>,
    pub vi_unit_names: Vec<String>,
    pub en_abbrev: HashMap<String, String>,
    pub en_units: HashMap<String, (String, String)>,
    pub en_unit_names: Vec<String>,
}

// ----------------------------------------------------------------------------------------------------------- tiny scanners
/// Leftmost `\d+(?:[.,]\d+)*`: `(start, end)`.
fn find_num_from(text: &str, from: usize) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let mut i = from;
    while i < b.len() && !b[i].is_ascii_digit() {
        i += 1;
    }
    if i >= b.len() {
        return None;
    }
    let start = i;
    loop {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i + 1 < b.len() && (b[i] == b'.' || b[i] == b',') && b[i + 1].is_ascii_digit() {
            i += 1;
        } else {
            break;
        }
    }
    Some((start, i))
}

fn find_num(text: &str) -> Option<(usize, usize)> {
    find_num_from(text, 0)
}

/// `\d+(?:[.,]\d+)*` anchored at the start.
fn match_num(text: &str) -> Option<usize> {
    match find_num(text) {
        Some((0, e)) => Some(e),
        _ => None,
    }
}

fn all_nums(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut pos = 0;
    while let Some((s, e)) = find_num_from(text, pos) {
        out.push(&text[s..e]);
        pos = e;
    }
    out
}

fn digit_runs(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            out.push(&text[s..i]);
        } else {
            i += 1;
        }
    }
    out
}

/// `[^\W\d_]+|\d+` (letter runs and digit runs) from a code token.
fn letter_or_digit_runs(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut it = text.char_indices().peekable();
    while let Some(&(s, c)) = it.peek() {
        let digit = c.is_ascii_digit();
        let letter = is_latin_letter(c);
        if !digit && !letter {
            it.next();
            continue;
        }
        let mut e = s;
        while let Some(&(i, d)) = it.peek() {
            if (digit && d.is_ascii_digit()) || (!digit && is_latin_letter(d)) {
                e = i + d.len_utf8();
                it.next();
            } else {
                break;
            }
        }
        out.push(&text[s..e]);
    }
    out
}

/// `[^\W\d_]+|[$€£¥₫]` from the rest of a money token.
fn letters_or_currency(text: &str) -> Vec<String> {
    let mut out = vec![];
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if is_latin_letter(chars[i]) {
            let s = i;
            while i < chars.len() && is_latin_letter(chars[i]) {
                i += 1;
            }
            out.push(chars[s..i].iter().collect());
        } else if matches!(chars[i], '$' | '€' | '£' | '¥' | '₫') {
            out.push(chars[i].to_string());
            i += 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Python's `str.isupper` for a run of letters.
fn is_upper(s: &str) -> bool {
    let mut any = false;
    for c in s.chars() {
        if c.is_lowercase() {
            return false;
        }
        if c.is_uppercase() {
            any = true;
        }
    }
    any
}

fn digits_or_cardinal(run: &str, vi: bool, style: Style) -> R<Vec<Word>> {
    let long = run.len() > 4 || (run.starts_with('0') && run.len() > 1);
    Ok(if vi {
        words(&if long { nw::vi_digits(run) } else { nw::vi_cardinal(nw::int(run)?, style) }, Lang::Vi)
    } else {
        words(&if long { nw::en_digits(run) } else { nw::en_cardinal(nw::int(run)?)? }, Lang::En)
    })
}

fn url_name(piece: &str, vi: bool) -> Option<&'static str> {
    Some(match (piece, vi) {
        (".", true) => "chấm", ("/", true) => "gạch chéo", ("-", true) => "gạch ngang", ("_", true) => "gạch dưới",
        ("@", true) => "a còng", ("=", true) => "bằng", ("&", true) => "và",
        (".", false) => "dot", ("/", false) => "slash", ("-", false) => "dash", ("_", false) => "underscore",
        ("@", false) => "at", ("=", false) => "equals", ("&", false) => "and",
        _ => return None,
    })
}

/// `[^\W_]+|[./\-_@=&]` pieces of an address.
fn address_pieces(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut it = text.char_indices().peekable();
    while let Some(&(s, c)) = it.peek() {
        if c.is_ascii_digit() || is_latin_letter(c) {
            let mut e = s;
            while let Some(&(i, d)) = it.peek() {
                if d.is_ascii_digit() || is_latin_letter(d) {
                    e = i + d.len_utf8();
                    it.next();
                } else {
                    break;
                }
            }
            out.push(&text[s..e]);
        } else {
            if matches!(c, '.' | '/' | '-' | '_' | '@' | '=' | '&') {
                out.push(&text[s..s + 1]);
            }
            it.next();
        }
    }
    out
}

fn split_date(text: &str) -> Vec<&str> {
    text.split(|c| matches!(c, '/' | '.' | '-')).collect()
}

struct TimeParts {
    hour: u64,
    minute: Option<String>,
    second: Option<String>,
    meridiem: char, // '\0' none
}

fn parse_time(text: &str) -> R<TimeParts> {
    let c: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < c.len() && i < 2 && c[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= c.len() || !matches!(c[i], 'h' | 'H' | ':') {
        return Err(Bail);
    }
    let hour: u64 = c[..i].iter().collect::<String>().parse().map_err(|_| Bail)?;
    i += 1;
    let two = |c: &[char], i: usize| i + 2 <= c.len() && c[i].is_ascii_digit() && c[i + 1].is_ascii_digit();
    let mut minute = None;
    if two(&c, i) {
        minute = Some(c[i..i + 2].iter().collect::<String>());
        i += 2;
    }
    let mut second = None;
    if i < c.len() && c[i] == ':' && two(&c, i + 1) {
        second = Some(c[i + 1..i + 3].iter().collect::<String>());
        i += 3;
    }
    if i < c.len() && is_space(c[i]) {
        i += 1;
    }
    let meridiem = if i < c.len() && matches!(c[i], 'a' | 'A' | 'p' | 'P') { c[i].to_ascii_lowercase() } else { '\0' };
    Ok(TimeParts { hour, minute, second, meridiem })
}

// -------------------------------------------------------------------------------------------------------------- Vietnamese
fn vi_currency(token: &str) -> Option<&'static str> {
    Some(match token {
        "$" => "đô la", "usd" => "đô la mỹ", "đô la" => "đô la", "đô" => "đô la", "dollar" => "đô la", "dollars" => "đô la",
        "€" => "ơ rô", "eur" => "ơ rô", "euro" => "ơ rô", "euros" => "ơ rô", "£" => "bảng anh", "¥" => "yên",
        "₫" | "đ" | "vnđ" | "vnd" | "đồng" => "đồng",
        _ => return None,
    })
}

fn vi_magnitude(token: &str) -> Option<&'static str> {
    Some(match token {
        "k" | "nghìn" | "ngàn" | "thousand" => "nghìn",
        "tr" | "triệu" | "m" | "million" => "triệu",
        "tỷ" | "tỉ" | "b" | "bn" | "billion" => "tỷ",
        "trillion" => "nghìn tỷ",
        _ => return None,
    })
}

fn vi_symbol(s: &str) -> Option<&'static str> {
    Some(match s {
        "+" => "cộng", "=" => "bằng", "×" | "*" => "nhân", "÷" => "chia", "/" => "trên", "&" => "và", "@" => "a còng",
        "#" => "thăng", "~" => "khoảng", "^" => "mũ", "<" => "nhỏ hơn", ">" => "lớn hơn", "%" => "phần trăm", "°" => "độ",
        _ => return None,
    })
}

// ----------------------------------------------------------------------------------------------------------------- English
fn en_currency(token: &str) -> Option<(&'static str, &'static str)> {
    Some(match token {
        "$" | "usd" | "dollar" | "dollars" => ("dollar", "dollars"),
        "€" | "eur" | "euro" | "euros" => ("euro", "euros"),
        "£" => ("pound", "pounds"),
        "¥" => ("yen", "yen"),
        "₫" | "đ" | "vnđ" | "vnd" | "đồng" => ("dong", "dong"),
        _ => return None,
    })
}

fn en_minor(singular: &str) -> Option<(&'static str, &'static str)> {
    Some(match singular {
        "dollar" | "euro" => ("cent", "cents"),
        "pound" => ("penny", "pence"),
        _ => return None,
    })
}

fn en_magnitude(token: &str) -> Option<&'static str> {
    Some(match token {
        "k" | "thousand" | "nghìn" | "ngàn" => "thousand",
        "m" | "million" | "tr" | "triệu" => "million",
        "b" | "bn" | "billion" | "tỷ" | "tỉ" => "billion",
        "trillion" => "trillion",
        _ => return None,
    })
}

fn en_symbol(s: &str) -> Option<&'static str> {
    Some(match s {
        "+" => "plus", "=" => "equals", "×" | "*" => "times", "÷" => "divided by", "/" => "slash", "&" => "and", "@" => "at",
        "#" => "number", "~" => "about", "^" => "caret", "<" => "less than", ">" => "greater than", "%" => "percent",
        "°" => "degrees",
        _ => return None,
    })
}

const MONTHS: [&str; 12] = [
    "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
];

impl Verbal {
    // ================================================================================================== Vietnamese
    fn vi_month(&self, month: u64) -> String {
        match month {
            1 => "một".to_string(),
            4 => "tư".to_string(),
            _ => nw::vi_cardinal(month, self.style),
        }
    }

    pub fn vi_number_words(&self, text: &str, prev: Option<&str>) -> R<String> {
        let n = nw::parse_number(text, Lang::Vi);
        let sign = if n.negative { "âm " } else { "" };
        let int_len = n.integer.chars().count();
        if n.frac.is_empty() && !n.grouped && ((int_len > 1 && n.integer.starts_with('0')) || int_len >= 10) {
            return Ok(format!("{sign}{}", nw::vi_digits(&n.integer)));
        }
        if int_len > 18 {
            return Ok(format!("{sign}{}", nw::vi_digits(&n.integer)));
        }
        if n.frac.is_empty() {
            let value = nw::int(&n.integer)?;
            if prev == Some("thứ") {
                return Ok(format!("{sign}{}", nw::vi_ordinal(value, self.style)));
            }
            if prev == Some("tháng") && (1..=12).contains(&value) {
                return Ok(self.vi_month(value));
            }
            return Ok(format!("{sign}{}", nw::vi_cardinal(value, self.style)));
        }
        let mark = if n.mark == Some(',') { "phẩy" } else { "chấm" };
        Ok(format!("{sign}{}", nw::vi_decimal(&n.integer, &n.frac, mark, self.style)?))
    }

    fn vi_dotted(&self, text: &str, ctx: &Ctx) -> R<Vec<Word>> {
        if nw::looks_grouped(text) {
            return Ok(words(&self.vi_number_words(text, ctx.prev)?, Lang::Vi));
        }
        let mut spoken = vec![];
        for p in text.split('.') {
            spoken.push(if (p.starts_with('0') && p.len() > 1) || p.len() > 3 {
                nw::vi_digits(p)
            } else {
                nw::vi_cardinal(nw::int(p)?, self.style)
            });
        }
        Ok(words(&spoken.join(" chấm "), Lang::Vi))
    }

    pub fn vi_verbalize(&self, seg: &Seg, ctx: &Ctx, lex: &Lexicon) -> R<Vec<Word>> {
        let text = seg.text.as_str();
        let vi = Lang::Vi;
        let st = self.style;
        Ok(match seg.kind {
            Kind::Number => words(&self.vi_number_words(text, ctx.prev)?, vi),
            Kind::Percent => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                words(&format!("{} phần trăm", self.vi_number_words(&text[s..e], None)?), vi)
            }
            Kind::Magnitude => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                let suffix = text[e..].trim().to_lowercase();
                let _ = s;
                words(&format!("{} {}", self.vi_number_words(&text[s..e], None)?, vi_magnitude(&suffix).ok_or(Bail)?), vi)
            }
            Kind::Range => {
                let nums = all_nums(text);
                if nums.len() != 2 {
                    return Err(Bail);
                }
                words(&format!("{} đến {}", self.vi_number_words(nums[0], None)?, self.vi_number_words(nums[1], None)?), vi)
            }
            Kind::Ordinal => {
                let run = digit_runs(text).first().copied().ok_or(Bail)?;
                words(&format!("thứ {}", nw::vi_ordinal(nw::int(run)?, st)), vi)
            }
            Kind::Dotted => self.vi_dotted(text, ctx)?,
            Kind::Ip => {
                let parts: Vec<String> = text.split('.').map(nw::vi_digits).collect();
                words(&parts.join(" chấm "), vi)
            }
            Kind::Slash => {
                let mut it = text.split('/');
                let top = nw::int(it.next().ok_or(Bail)?)?;
                let bottom = nw::int(it.next().ok_or(Bail)?)?;
                if matches!(ctx.prev, Some("ngày" | "hôm" | "từ" | "đến")) && (1..=31).contains(&top) && (1..=12).contains(&bottom) {
                    let lead = if ctx.prev == Some("ngày") { "" } else { "ngày " };
                    words(&format!("{lead}{} tháng {}", nw::vi_cardinal(top, st), self.vi_month(bottom)), vi)
                } else {
                    let denominator = if bottom == 4 { "tư".to_string() } else { nw::vi_cardinal(bottom, st) };
                    words(&format!("{} phần {denominator}", nw::vi_cardinal(top, st)), vi)
                }
            }
            Kind::Measure => {
                let e = match_num(text).ok_or(Bail)?;
                let unit = text[e..].trim();
                let spoken = self
                    .vi_units
                    .get(&unit.to_lowercase())
                    .filter(|v| !v.is_empty())
                    .or_else(|| self.vi_units.get(unit))
                    .cloned()
                    .unwrap_or_else(|| unit.to_string());
                words(&format!("{} {spoken}", self.vi_number_words(&text[..e], None)?), vi)
            }
            Kind::Money => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                let mut rest = format!("{} {}", &text[..s], &text[e..]).to_lowercase();
                let (mut currency, mut magnitude) = (String::new(), String::new());
                if rest.contains("đô la") {
                    currency = "đô la".to_string();
                    rest = rest.replace("đô la", " ");
                }
                for token in letters_or_currency(&rest) {
                    if let (Some(c), true) = (vi_currency(&token), currency.is_empty()) {
                        currency = c.to_string();
                    } else if let (Some(m), true) = (vi_magnitude(&token), magnitude.is_empty()) {
                        magnitude = m.to_string();
                    }
                }
                let parts = [self.vi_number_words(&text[s..e], None)?, magnitude, currency];
                words(&parts.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" "), vi)
            }
            Kind::Date => {
                let parts = split_date(text);
                let (year, month, day) = if parts[0].len() == 4 {
                    (nw::int(parts[0])?, nw::int(parts[1])?, nw::int(parts[2])?)
                } else {
                    (nw::int(parts[2])?, nw::int(parts[1])?, nw::int(parts[0])?)
                };
                if !((1..=31).contains(&day) && (1..=12).contains(&month)) {
                    let dotted = text.replace('/', ".").replace('-', ".");
                    return self.vi_dotted(&dotted, ctx);
                }
                let lead = if ctx.prev == Some("ngày") { "" } else { "ngày " };
                words(&format!("{lead}{} tháng {} năm {}", nw::vi_cardinal(day, st), self.vi_month(month), nw::vi_cardinal(year, st)), vi)
            }
            Kind::MonthYear => {
                let mut it = text.split('/');
                let month = nw::int(it.next().ok_or(Bail)?)?;
                let year = nw::int(it.next().ok_or(Bail)?)?;
                let lead = if ctx.prev == Some("tháng") { "" } else { "tháng " };
                words(&format!("{lead}{} năm {}", self.vi_month(month), nw::vi_cardinal(year, st)), vi)
            }
            Kind::Time => {
                let t = parse_time(text)?;
                let minute_n = t.minute.as_deref().map(nw::int).transpose()?;
                let second_n = t.second.as_deref().map(nw::int).transpose()?;
                if t.hour > 24 || minute_n.map_or(false, |m| m > 59) || second_n.map_or(false, |s| s > 59) {
                    let parts: Vec<String> = digit_runs(text).iter().map(|p| nw::int(p).map(|n| nw::vi_cardinal(n, st))).collect::<R<_>>()?;
                    return Ok(words(&parts.join(" hai chấm "), vi));
                }
                let mut out = vec![format!("{} giờ", nw::vi_cardinal(t.hour, st))];
                for (value, unit) in [(minute_n, "phút"), (second_n, "giây")] {
                    if let Some(v) = value {
                        if v > 0 {
                            let spoken = nw::vi_cardinal(v, st);
                            out.push(if v < 10 { format!("không {spoken} {unit}") } else { format!("{spoken} {unit}") });
                        }
                    }
                }
                match t.meridiem {
                    'a' => out.push("sáng".to_string()),
                    'p' => out.push(if (6..12).contains(&t.hour) { "tối" } else { "chiều" }.to_string()),
                    _ => {}
                }
                words(&out.join(" "), vi)
            }
            Kind::Phone => {
                let lead = if text.trim_start().starts_with('+') { "cộng " } else { "" };
                words(&format!("{lead}{}", nw::vi_digits(text)), vi)
            }
            Kind::Addr => {
                let c = text.chars().next().ok_or(Bail)?.to_lowercase().next().unwrap();
                words(
                    match c {
                        'q' => "quận",
                        'p' => "phường",
                        'đ' => "đường",
                        _ => return Err(Bail),
                    },
                    vi,
                )
            }
            Kind::Code => {
                let mut out = vec![];
                for run in letter_or_digit_runs(text) {
                    if run.as_bytes()[0].is_ascii_digit() {
                        out.extend(digits_or_cardinal(run, true, st)?);
                    } else if run.chars().count() == 1 || is_upper(run) {
                        out.push(Word::spell(run, ctx.lang));
                    } else {
                        out.push(Word::new(run, ctx.lang));
                    }
                }
                out
            }
            Kind::Email => self.vi_address_like(text, ctx, lex)?,
            Kind::Url => {
                let mut t = text;
                if let Some(r) = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")) {
                    t = r;
                }
                if let Some(i) = t.find(|c| c == '?' || c == '#') {
                    t = &t[..i];
                }
                let mut out = vec![];
                if t.to_lowercase().starts_with("www.") {
                    out.push(Word::spell("www", vi));
                    t = &t[3..];
                }
                out.extend(self.vi_address_like(t.trim_end_matches('/'), ctx, lex)?);
                out
            }
            Kind::Spell => vec![Word::spell(text, vi)],
            Kind::Symbol => vi_symbol(text).map(|n| words(n, vi)).unwrap_or_default(),
            _ => vec![],
        })
    }

    fn vi_piece(&self, piece: &str, ctx: &Ctx, lex: &Lexicon) -> R<Vec<Word>> {
        if piece.chars().all(|c| c.is_ascii_digit()) {
            return digits_or_cardinal(piece, true, self.style);
        }
        let lower = piece.to_lowercase();
        let long = piece.chars().count() >= 3;
        if long && lex.known(&lower) {
            return Ok(vec![Word::new(piece, Lang::En)]);
        }
        if long {
            if let Some(parts) = syllable::split_syllables(&lower) {
                if !parts.is_empty() {
                    return Ok(parts.into_iter().map(|s| Word::new(s, Lang::Vi)).collect());
                }
            }
        }
        let _ = ctx;
        Ok(vec![Word::spell(piece, Lang::Vi)])
    }

    fn vi_address_like(&self, text: &str, ctx: &Ctx, lex: &Lexicon) -> R<Vec<Word>> {
        let mut out = vec![];
        for piece in address_pieces(text) {
            match url_name(piece, true) {
                Some(n) => out.extend(words(n, Lang::Vi)),
                None => out.extend(self.vi_piece(piece, ctx, lex)?),
            }
        }
        Ok(out)
    }

    // ================================================================================================== English
    pub fn en_number_words(&self, text: &str) -> R<(String, bool)> {
        let n = nw::parse_number(text, Lang::En);
        let sign = if n.negative { "minus " } else { "" };
        let int_len = n.integer.chars().count();
        if n.frac.is_empty() && !n.grouped && ((int_len > 1 && n.integer.starts_with('0')) || int_len >= 10) {
            return Ok((format!("{sign}{}", nw::en_digits(&n.integer)), false));
        }
        if int_len > 18 {
            return Ok((format!("{sign}{}", nw::en_digits(&n.integer)), false));
        }
        if !n.frac.is_empty() {
            return Ok((format!("{sign}{} point {}", nw::en_cardinal(nw::int(&n.integer)?)?, nw::en_digits(&n.frac)), false));
        }
        let value = nw::int(&n.integer)?;
        Ok((format!("{sign}{}", nw::en_cardinal(value)?), value == 1 && !n.negative))
    }

    fn en_dotted(&self, text: &str, ctx: &Ctx) -> R<Vec<Word>> {
        if nw::looks_grouped(text) {
            return self.en_number(text, ctx);
        }
        let mut spoken = vec![];
        for p in text.split('.') {
            spoken.push(if (p.starts_with('0') && p.len() > 1) || p.len() > 3 { nw::en_digits(p) } else { nw::en_cardinal(nw::int(p)?)? });
        }
        Ok(words(&spoken.join(" dot "), Lang::En))
    }

    fn en_number(&self, text: &str, ctx: &Ctx) -> R<Vec<Word>> {
        let n = nw::parse_number(text, Lang::En);
        if matches!(ctx.prev, Some("in" | "since" | "year" | "of" | "by" | "until" | "from"))
            && n.frac.is_empty()
            && !n.grouped
            && n.integer.chars().count() == 4
            && !n.negative
        {
            let v = nw::int(&n.integer)?;
            if (1000..=2100).contains(&v) {
                return Ok(words(&nw::en_year(v)?, Lang::En));
            }
        }
        Ok(words(&self.en_number_words(text)?.0, Lang::En))
    }

    pub fn en_verbalize(&self, seg: &Seg, ctx: &Ctx, lex: &Lexicon) -> R<Vec<Word>> {
        let text = seg.text.as_str();
        let en = Lang::En;
        Ok(match seg.kind {
            Kind::Number => self.en_number(text, ctx)?,
            Kind::Percent => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                words(&format!("{} percent", self.en_number_words(&text[s..e])?.0), en)
            }
            Kind::Magnitude => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                let suffix = text[e..].trim().to_lowercase();
                words(&format!("{} {}", self.en_number_words(&text[s..e])?.0, en_magnitude(&suffix).ok_or(Bail)?), en)
            }
            Kind::Range => {
                let nums = all_nums(text);
                if nums.len() != 2 {
                    return Err(Bail);
                }
                words(&format!("{} to {}", self.en_number_words(nums[0])?.0, self.en_number_words(nums[1])?.0), en)
            }
            Kind::Ordinal => {
                let run = digit_runs(text).first().copied().ok_or(Bail)?;
                words(&nw::en_ordinal(nw::int(run)?)?, en)
            }
            Kind::Dotted => self.en_dotted(text, ctx)?,
            Kind::Ip => {
                let parts: Vec<String> = text.split('.').map(nw::en_digits).collect();
                words(&parts.join(" dot "), en)
            }
            Kind::Slash => {
                let mut it = text.split('/');
                let top = nw::int(it.next().ok_or(Bail)?)?;
                let bottom = nw::int(it.next().ok_or(Bail)?)?;
                let date_cue = matches!(ctx.prev, Some("on" | "from" | "until" | "by" | "since" | "before" | "after" | "dated" | "date"));
                if date_cue && (1..=12).contains(&top) && (1..=31).contains(&bottom) {
                    words(&format!("{} {}", MONTHS[top as usize - 1], nw::en_ordinal(bottom)?), en)
                } else if bottom == 0 {
                    words(&format!("{} slash zero", nw::en_cardinal(top)?), en)
                } else {
                    words(&nw::en_fraction(top, bottom)?, en)
                }
            }
            Kind::Measure => {
                let e = match_num(text).ok_or(Bail)?;
                let unit = text[e..].trim();
                let (spoken, is_one) = self.en_number_words(&text[..e])?;
                let (singular, plural) = self
                    .en_units
                    .get(&unit.to_lowercase())
                    .or_else(|| self.en_units.get(unit))
                    .cloned()
                    .unwrap_or_else(|| (unit.to_string(), unit.to_string()));
                words(&format!("{spoken} {}", if is_one { singular } else { plural }), en)
            }
            Kind::Money => {
                let (s, e) = find_num(text).ok_or(Bail)?;
                let rest = format!("{} {}", &text[..s], &text[e..]).to_lowercase();
                let (mut currency, mut magnitude) = (String::new(), "");
                for token in letters_or_currency(&rest) {
                    if en_currency(&token).is_some() && currency.is_empty() {
                        currency = token;
                    } else if let (Some(m), true) = (en_magnitude(&token), magnitude.is_empty()) {
                        magnitude = m;
                    }
                }
                let (singular, plural) = en_currency(&currency).unwrap_or(("dollar", "dollars"));
                let amount = &text[s..e];
                let n = nw::parse_number(amount, Lang::En);
                if !magnitude.is_empty() {
                    return Ok(words(&format!("{} {magnitude} {plural}", self.en_number_words(amount)?.0), en));
                }
                if !n.frac.is_empty() && en_minor(singular).is_some() && n.frac.len() <= 2 && nw::int(&n.frac)? > 0 {
                    let major = nw::int(&n.integer)?;
                    let minor = nw::int(&format!("{}0", n.frac)[..2])?;
                    let (ms, mp) = en_minor(singular).unwrap();
                    let head = format!("{} {}", nw::en_cardinal(major)?, if major == 1 { singular } else { plural });
                    return Ok(words(&format!("{head} {} {}", nw::en_cardinal(minor)?, if minor == 1 { ms } else { mp }), en));
                }
                let (spoken, is_one) = self.en_number_words(amount)?;
                words(&format!("{spoken} {}", if is_one { singular } else { plural }), en)
            }
            Kind::Date => {
                let parts = split_date(text);
                let (year, month, day);
                if parts[0].len() == 4 {
                    year = nw::int(parts[0])?;
                    month = nw::int(parts[1])?;
                    day = nw::int(parts[2])?;
                } else {
                    let first = nw::int(parts[0])?;
                    let second = nw::int(parts[1])?;
                    year = nw::int(parts[2])?;
                    if first > 12 && second <= 12 {
                        month = second;
                        day = first;
                    } else {
                        month = first;
                        day = second;
                    }
                }
                if !((1..=12).contains(&month) && (1..=31).contains(&day)) {
                    let dotted = text.replace('/', ".").replace('-', ".");
                    return self.en_dotted(&dotted, ctx);
                }
                words(&format!("{} {} {}", MONTHS[month as usize - 1], nw::en_ordinal(day)?, nw::en_year(year)?), en)
            }
            Kind::MonthYear => {
                let mut it = text.split('/');
                let month = nw::int(it.next().ok_or(Bail)?)?;
                let year = nw::int(it.next().ok_or(Bail)?)?;
                words(&format!("{} {}", MONTHS[month as usize - 1], nw::en_year(year)?), en)
            }
            Kind::Time => {
                let t = parse_time(text)?;
                let minute_n = t.minute.as_deref().map(nw::int).transpose()?;
                let second_n = t.second.as_deref().map(nw::int).transpose()?;
                if t.hour > 24 || minute_n.map_or(false, |m| m > 59) || second_n.map_or(false, |s| s > 59) {
                    let parts: Vec<String> = digit_runs(text).iter().map(|p| nw::int(p).and_then(nw::en_cardinal)).collect::<R<_>>()?;
                    return Ok(words(&parts.join(" colon "), en));
                }
                let mut out = vec![nw::en_cardinal(t.hour)?];
                match minute_n {
                    None | Some(0) => {
                        if t.meridiem == '\0' && minute_n.is_some() {
                            out.push("o'clock".to_string());
                        }
                    }
                    Some(v) => out.push(if v < 10 { format!("oh {}", nw::en_cardinal(v)?) } else { nw::en_cardinal(v)? }),
                }
                if let Some(s) = second_n {
                    if s > 0 {
                        out.push(format!("and {} seconds", nw::en_cardinal(s)?));
                    }
                }
                let mut spoken = words(&out.join(" "), en);
                if t.meridiem != '\0' {
                    spoken.push(Word::spell(format!("{}m", t.meridiem), en));
                }
                spoken
            }
            Kind::Phone => {
                let lead = if text.trim_start().starts_with('+') { "plus " } else { "" };
                words(&format!("{lead}{}", nw::en_digits(text)), en)
            }
            Kind::Code => {
                let mut out = vec![];
                for run in letter_or_digit_runs(text) {
                    if run.as_bytes()[0].is_ascii_digit() {
                        out.extend(digits_or_cardinal(run, false, self.style)?);
                    } else if run.chars().count() == 1 || is_upper(run) {
                        out.push(Word::spell(run, en));
                    } else {
                        out.push(Word::new(run, en));
                    }
                }
                out
            }
            Kind::Email => self.en_address_like(text, lex)?,
            Kind::Url => {
                let mut t = text;
                if let Some(r) = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")) {
                    t = r;
                }
                if let Some(i) = t.find(|c| c == '?' || c == '#') {
                    t = &t[..i];
                }
                let mut out = vec![];
                if t.to_lowercase().starts_with("www.") {
                    out.push(Word::spell("www", en));
                    t = &t[3..];
                }
                out.extend(self.en_address_like(t.trim_end_matches('/'), lex)?);
                out
            }
            Kind::Spell => vec![Word::spell(text, en)],
            Kind::Symbol => en_symbol(text).map(|n| words(n, en)).unwrap_or_default(),
            _ => vec![],
        })
    }

    fn en_address_like(&self, text: &str, lex: &Lexicon) -> R<Vec<Word>> {
        let mut out = vec![];
        for piece in address_pieces(text) {
            if let Some(n) = url_name(piece, false) {
                out.extend(words(n, Lang::En));
            } else if piece.chars().all(|c| c.is_ascii_digit()) {
                out.extend(digits_or_cardinal(piece, false, self.style)?);
            } else if piece.chars().count() >= 3 && lex.known(&piece.to_lowercase()) {
                out.push(Word::new(piece, Lang::En));
            } else {
                out.push(Word::spell(piece, Lang::En));
            }
        }
        Ok(out)
    }
}
