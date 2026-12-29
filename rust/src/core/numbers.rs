//! Number words (Vietnamese and English) and the reading of a written number: ports of `numfmt.py`, `vi/numbers.py`, `en/numbers.py`.

#![forbid(unsafe_code)]

pub const VI_ONES: [&str; 10] = [
    "không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub zero_tens: &'static str,
    pub thousand: &'static str,
}

pub const NORTH: Style = Style {
    zero_tens: "lẻ",
    thousand: "nghìn",
};
pub const SOUTH: Style = Style {
    zero_tens: "linh",
    thousand: "ngàn",
};

fn tens_ones(n: u128) -> String {
    if n < 10 {
        return VI_ONES[n as usize].to_string();
    }
    let (tens, ones) = (n / 10, n % 10);
    let head = if tens == 1 {
        "mười".to_string()
    } else {
        format!("{} mươi", VI_ONES[tens as usize])
    };
    match ones {
        0 => head,
        5 => format!("{head} lăm"),
        1 if tens > 1 => format!("{head} mốt"),
        _ => format!("{head} {}", VI_ONES[ones as usize]),
    }
}

fn group(n: u128, leading: bool, style: Style) -> String {
    let (hundreds, rest) = (n / 100, n % 100);
    let mut parts: Vec<String> = Vec::new();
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
        parts.push(tens_ones(rest));
    }
    parts.join(" ")
}

fn below_billion(n: u128, leading: bool, style: Style) -> String {
    let mut parts: Vec<String> = Vec::new();
    let (millions, rest) = (n / 1_000_000, n % 1_000_000);
    let (thousands, units) = (rest / 1000, rest % 1000);
    for (value, name) in [
        (millions, "triệu"),
        (thousands, style.thousand),
        (units, ""),
    ] {
        if value > 0 {
            let words = group(value, leading && parts.is_empty(), style);
            parts.push(format!("{words} {name}").trim().to_string());
        }
    }
    parts.join(" ")
}

pub fn vi_cardinal(n: u128, style: Style) -> String {
    if n == 0 {
        return VI_ONES[0].to_string();
    }
    if n >= 1_000_000_000 {
        let (high, low) = (n / 1_000_000_000, n % 1_000_000_000);
        let words = format!("{} tỷ", vi_cardinal(high, style));
        return if low > 0 {
            format!("{words} {}", below_billion(low, false, style))
        } else {
            words
        };
    }
    below_billion(n, true, style)
}

pub fn vi_digits(text: &str) -> String {
    text.chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| VI_ONES[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

fn vi_fraction_digits(frac: &str) -> String {
    if frac.chars().count() <= 2 && !frac.starts_with('0') {
        return vi_cardinal(frac.parse().unwrap_or(0), NORTH);
    }
    vi_digits(frac)
}

pub fn vi_decimal(integer: &str, frac: &str, mark: &str, style: Style) -> String {
    let words = vi_cardinal(parse_u128(integer), style);
    if frac.is_empty() {
        words
    } else {
        format!("{words} {mark} {}", vi_fraction_digits(frac))
    }
}

pub fn vi_ordinal(n: u128, style: Style) -> String {
    match n {
        1 => "nhất".to_string(),
        4 => "tư".to_string(),
        _ => vi_cardinal(n, style),
    }
}

pub fn parse_u128(s: &str) -> u128 {
    if s.is_empty() {
        0
    } else {
        s.parse().unwrap_or(u128::MAX)
    }
}

// -- English ------------------------------------------------------------------------------------------------------------------
const EN_ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const EN_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const EN_SCALES: [(u128, &str); 4] = [
    (1_000_000_000_000, "trillion"),
    (1_000_000_000, "billion"),
    (1_000_000, "million"),
    (1000, "thousand"),
];

fn en_below_thousand(n: u128) -> String {
    let mut parts: Vec<String> = Vec::new();
    let (hundreds, rest) = (n / 100, n % 100);
    if hundreds > 0 {
        parts.push(format!("{} hundred", EN_ONES[hundreds as usize]));
    }
    if rest >= 20 {
        let (tens, ones) = (rest / 10, rest % 10);
        let mut t = EN_TENS[tens as usize].to_string();
        if ones > 0 {
            t.push(' ');
            t.push_str(EN_ONES[ones as usize]);
        }
        parts.push(t);
    } else if rest > 0 {
        parts.push(EN_ONES[rest as usize].to_string());
    }
    parts.join(" ")
}

pub fn en_cardinal(mut n: u128) -> String {
    if n == 0 {
        return "zero".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for (value, name) in EN_SCALES {
        let count = n / value;
        n %= value;
        if count > 0 {
            let head = if count >= 1000 {
                en_cardinal(count)
            } else {
                en_below_thousand(count)
            }; // Python raised IndexError here
            parts.push(format!("{head} {name}"));
        }
    }
    if n > 0 {
        parts.push(en_below_thousand(n));
    }
    parts.join(" ")
}

pub fn en_ordinal(n: u128) -> String {
    let card = en_cardinal(n);
    let mut words: Vec<String> = card.split(' ').map(str::to_string).collect();
    let last = words.last().cloned().unwrap_or_default();
    let irregular = match last.as_str() {
        "one" => Some("first"),
        "two" => Some("second"),
        "three" => Some("third"),
        "five" => Some("fifth"),
        "eight" => Some("eighth"),
        "nine" => Some("ninth"),
        "twelve" => Some("twelfth"),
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
    words.join(" ")
}

pub fn en_year(n: u128) -> String {
    if !(1000..=9999).contains(&n) || n.is_multiple_of(1000) || (2000..=2009).contains(&n) {
        return en_cardinal(n);
    }
    let (high, low) = (n / 100, n % 100);
    if low == 0 {
        return format!("{} hundred", en_cardinal(high));
    }
    if low < 10 {
        return format!("{} oh {}", en_cardinal(high), EN_ONES[low as usize]);
    }
    format!("{} {}", en_cardinal(high), en_cardinal(low))
}

pub fn en_digits(text: &str) -> String {
    text.chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| EN_ONES[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn en_fraction(top: u128, bottom: u128) -> String {
    let name = match bottom {
        2 => (if top == 1 { "half" } else { "halves" }).to_string(),
        4 => (if top == 1 { "quarter" } else { "quarters" }).to_string(),
        _ => format!("{}{}", en_ordinal(bottom), if top == 1 { "" } else { "s" }),
    };
    format!("{} {name}", en_cardinal(top))
}

// -- numfmt -----------------------------------------------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Num {
    pub negative: bool,
    pub integer: String,
    pub frac: String,
    pub mark: String,
    pub grouped: bool,
}

fn group3(text: &str) -> bool {
    // ^\d{1,3}(?:[.,]\d{3})+$
    let mut parts = text.split(['.', ',']);
    let Some(first) = parts.next() else {
        return false;
    };
    if !(1..=3).contains(&first.chars().count()) || !first.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let rest: Vec<&str> = parts.collect();
    !rest.is_empty()
        && rest
            .iter()
            .all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
}

pub fn looks_grouped(text: &str) -> bool {
    if !group3(text) {
        return false;
    }
    let has_dot = text.contains('.');
    let has_comma = text.contains(',');
    !(has_dot && has_comma)
}

pub fn parse_number(text: &str, lang_vi: bool) -> Num {
    let mut text = text.trim();
    let negative = text.starts_with(['-', '−']);
    if negative {
        text = &text[text.chars().next().unwrap().len_utf8()..];
    }
    let has_comma = text.contains(',');
    let has_dot = text.contains('.');
    let mk = |integer: String, frac: String, mark: &str, grouped: bool| Num {
        negative,
        integer,
        frac,
        mark: mark.to_string(),
        grouped,
    };
    if has_comma && has_dot {
        let last = text.rfind([',', '.']).unwrap();
        let integer: String = text[..last]
            .chars()
            .filter(|c| *c != '.' && *c != ',')
            .collect();
        return mk(
            integer,
            text[last + 1..].to_string(),
            &text[last..last + 1],
            true,
        );
    }
    if has_comma || has_dot {
        let sep = if has_comma { ',' } else { '.' };
        let parts: Vec<&str> = text.split(sep).collect();
        if parts.len() > 2 {
            return mk(parts.concat(), String::new(), "", group3(text));
        }
        let (head, tail) = (parts[0], parts[1]);
        let group_mark = if lang_vi { '.' } else { ',' };
        let head_n = head.chars().count();
        let ok_head = (1..=3).contains(&head_n) && !head.starts_with('0');
        if sep == group_mark && tail.chars().count() == 3 && ok_head {
            return mk(format!("{head}{tail}"), String::new(), "", true);
        }
        if lang_vi
            && sep == ','
            && tail.chars().count() == 3
            && ok_head
            && (tail.ends_with('0') || head_n >= 2)
        {
            return mk(format!("{head}{tail}"), String::new(), "", true);
        }
        return mk(head.to_string(), tail.to_string(), &sep.to_string(), false);
    }
    mk(text.to_string(), String::new(), "", false)
}

pub fn is_code_number(text: &str, before: &[String], strong: &[&str], weak: &str) -> bool {
    let n = text.chars().count();
    if !(text.chars().all(|c| c.is_ascii_digit()) && !text.is_empty() && (4..=9).contains(&n)) {
        return false;
    }
    before.iter().any(|w| strong.contains(&w.as_str())) || before.iter().take(3).any(|w| w == weak)
}

pub fn roman_value(text: &str) -> Option<u32> {
    // (?=[IVXL])(XL|X{0,3})(IX|IV|V?I{0,3}) fullmatch, capitals only, value 1..=49
    if text.is_empty() || !text.chars().all(|c| matches!(c, 'I' | 'V' | 'X' | 'L')) {
        return None;
    }
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    if b[i..].starts_with(&['X', 'L']) {
        // "XL" branch is tried first; fall back to X{0,3} if the rest does not match
        let rest: String = b[i + 2..].iter().collect();
        if units_ok(&rest) {
            return Some(value(&b));
        }
    }
    let mut x = 0;
    while i < b.len() && b[i] == 'X' && x < 3 {
        i += 1;
        x += 1;
    }
    let rest: String = b[i..].iter().collect();
    if units_ok(&rest) {
        Some(value(&b))
    } else {
        None
    }
}

fn units_ok(s: &str) -> bool {
    matches!(
        s,
        "" | "I" | "II" | "III" | "IV" | "V" | "VI" | "VII" | "VIII" | "IX"
    )
}

fn value(b: &[char]) -> u32 {
    let (mut total, mut previous) = (0i32, 0i32);
    for c in b.iter().rev() {
        let v = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            _ => 50,
        };
        total += if v >= previous { v } else { -v };
        previous = previous.max(v);
    }
    total as u32
}
