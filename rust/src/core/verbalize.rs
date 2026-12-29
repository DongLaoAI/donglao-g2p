//! Verbalisers: a typed segment -> the words a speaker says. Ports of `vi/verbalize.py` and `en/verbalize.py`.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

use super::english::English;
use super::formula::{self, Say};
use super::numbers as nw;
use super::tables;
use super::text::{all_alpha, is_alpha, is_decimal, is_upper};
use super::vi;

pub type Lang = &'static str;
pub const VI: Lang = "vi";
pub const EN: Lang = "en";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub lang: Lang,
    pub mode: &'static str, // "word" | "spell" | "punct"
}

pub fn w(text: &str, lang: Lang) -> Word {
    Word {
        text: text.to_string(),
        lang,
        mode: "word",
    }
}

pub fn spell_word(text: &str, lang: Lang) -> Word {
    Word {
        text: text.to_string(),
        lang,
        mode: "spell",
    }
}

pub fn words(text: &str, lang: Lang) -> Vec<Word> {
    text.split_whitespace().map(|t| w(t, lang)).collect()
}

/// What a verbaliser knows about the neighbourhood of a segment.
pub struct Ctx<'a> {
    pub lang: Lang,
    pub prev: Option<String>,
    pub nxt: Option<String>,
    pub before: Vec<String>,
    pub english: &'a English,
}

impl Ctx<'_> {
    fn prev_is(&self, set: &[&str]) -> bool {
        self.prev.as_deref().is_some_and(|p| set.contains(&p))
    }
    fn prev_eq(&self, s: &str) -> bool {
        self.prev.as_deref() == Some(s)
    }
}

macro_rules! re {
    ($pat:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($pat).unwrap())
    }};
}

fn num_re() -> &'static Regex {
    re!(r"\d+(?:[.,]\d+)*")
}
fn signed_re() -> &'static Regex {
    re!(r"[-−]?\d+(?:[.,]\d+)*")
}

fn int(s: &str) -> u128 {
    nw::parse_u128(s)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_decimal)
}

fn starts_zero_long(s: &str) -> bool {
    s.starts_with('0') && s.chars().count() > 1
}

fn digits_or_cardinal_vi(piece: &str, style: nw::Style) -> String {
    if piece.chars().count() > 4 || starts_zero_long(piece) {
        nw::vi_digits(piece)
    } else {
        nw::vi_cardinal(int(piece), style)
    }
}

fn digits_or_cardinal_en(piece: &str) -> String {
    if piece.chars().count() > 4 || starts_zero_long(piece) {
        nw::en_digits(piece)
    } else {
        nw::en_cardinal(int(piece))
    }
}

fn letter_runs(text: &str) -> Vec<String> {
    // re.findall(r"[^\W\d_]+|\d+", text)
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_alpha(c) || is_decimal(c) {
            let digit = is_decimal(c);
            let mut j = i;
            while j < chars.len()
                && (if digit {
                    is_decimal(chars[j])
                } else {
                    is_alpha(chars[j])
                })
            {
                j += 1;
            }
            out.push(chars[i..j].iter().collect());
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn split_x(text: &str, maxsplit1: bool) -> Vec<String> {
    let r = re!(r"(?i)\s?[x×]\s?");
    if maxsplit1 {
        r.splitn(text, 2).map(str::to_string).collect()
    } else {
        r.split(text).map(str::to_string).collect()
    }
}

fn split_dash(text: &str) -> Vec<String> {
    re!(r"\s?[–-]\s?").split(text).map(str::to_string).collect()
}

// =============================================================================================================================
// Vietnamese
// =============================================================================================================================
const VI_OTP_STRONG: [&str; 8] = [
    "otp", "pin", "cvv", "captcha", "passcode", "password", "token", "khẩu",
];
const PLACE_CUES: [&str; 22] = [
    "tầng", "phòng", "số", "căn", "lầu", "block", "tòa", "ngõ", "hẻm", "kiệt", "lô", "ô", "dãy",
    "khu", "lớp", "nhóm", "hạng", "loại", "ngách", "thửa", "tờ", "mã",
];
const DATE_CUES: [&str; 9] = [
    "ngày", "hôm", "từ", "đến", "vào", "trước", "sau", "hạn", "hết",
];
const SCORE_CUES: [&str; 6] = ["thắng", "thua", "hòa", "hoà", "vs", "versus"];
const SCORE_NOT_FOLLOWED_BY: [&str; 11] = [
    "trận", "lần", "ngày", "tháng", "năm", "tuổi", "người", "điểm", "giờ", "phút", "bàn",
];

fn vi_symbol(t: &str) -> Option<&'static str> {
    Some(match t {
        "+" => "cộng",
        "=" => "bằng",
        "×" => "nhân",
        "*" => "nhân",
        "÷" => "chia",
        "/" => "trên",
        "&" => "và",
        "@" => "a còng",
        "#" => "thăng",
        "~" => "khoảng",
        "^" => "mũ",
        "<" => "nhỏ hơn",
        ">" => "lớn hơn",
        "%" => "phần trăm",
        "°" => "độ",
        "≤" => "nhỏ hơn hoặc bằng",
        "≥" => "lớn hơn hoặc bằng",
        "≠" => "khác",
        "≈" => "xấp xỉ",
        "≡" => "bằng",
        "±" => "cộng trừ",
        "∓" => "trừ cộng",
        "√" => "căn bậc hai",
        "∛" => "căn bậc ba",
        "∑" => "xích ma",
        "∏" => "tích",
        "∫" => "tích phân",
        "∂" => "đạo hàm riêng",
        "∞" => "vô cùng",
        "∈" => "thuộc",
        "∉" => "không thuộc",
        "⊂" | "⊆" => "là tập con của",
        "∪" => "hợp",
        "∩" => "giao",
        "∀" => "với mọi",
        "∃" => "tồn tại",
        "⇒" => "suy ra",
        "⇔" => "tương đương",
        "→" => "đến",
        "∝" => "tỷ lệ với",
        "⊥" => "vuông góc với",
        "∥" => "song song với",
        "∠" => "góc",
        _ => return None,
    })
}

fn url_name_vi(p: &str) -> Option<&'static str> {
    Some(match p {
        "." => "chấm",
        "/" => "gạch chéo",
        "-" => "gạch ngang",
        "_" => "gạch dưới",
        "@" => "a còng",
        "=" => "bằng",
        "&" => "và",
        _ => return None,
    })
}

fn url_name_en(p: &str) -> Option<&'static str> {
    Some(match p {
        "." => "dot",
        "/" => "slash",
        "-" => "dash",
        "_" => "underscore",
        "@" => "at",
        "=" => "equals",
        "&" => "and",
        _ => return None,
    })
}

fn vi_currency(t: &str) -> Option<&'static str> {
    Some(match t {
        "$" => "đô la",
        "usd" => "đô la mỹ",
        "đô la" => "đô la",
        "đô" => "đô la",
        "dollar" => "đô la",
        "dollars" => "đô la",
        "€" => "ơ rô",
        "eur" => "ơ rô",
        "euro" => "ơ rô",
        "euros" => "ơ rô",
        "£" => "bảng anh",
        "¥" => "yên",
        "₫" => "đồng",
        "đ" => "đồng",
        "vnđ" => "đồng",
        "vnd" => "đồng",
        "đồng" => "đồng",
        _ => return None,
    })
}

fn vi_magnitude(t: &str) -> Option<&'static str> {
    Some(match t {
        "k" => "nghìn",
        "nghìn" => "nghìn",
        "ngàn" => "nghìn",
        "thousand" => "nghìn",
        "tr" => "triệu",
        "triệu" => "triệu",
        "m" => "triệu",
        "million" => "triệu",
        "tỷ" => "tỷ",
        "tỉ" => "tỷ",
        "b" => "tỷ",
        "bn" => "tỷ",
        "billion" => "tỷ",
        "trillion" => "nghìn tỷ",
        _ => return None,
    })
}

pub struct ViVerbalizer {
    pub style: nw::Style,
    pub abbreviations: HashMap<String, String>,
    pub abbreviations_only: std::collections::HashSet<String>,
    pub units: HashMap<String, String>,
    pub english_units: HashMap<String, (String, String)>,
    pub unit_names: Vec<String>,
}

fn abbreviation_tables(text: &str) -> (HashMap<String, String>, std::collections::HashSet<String>) {
    let m = tables::mapping(text);
    let only = m
        .iter()
        .filter(|(_, v)| v.len() > 1 && v[1] == "only")
        .map(|(k, _)| k.clone())
        .collect();
    (
        m.into_iter().map(|(k, v)| (k, v[0].clone())).collect(),
        only,
    )
}

impl ViVerbalizer {
    pub fn new() -> Self {
        let (abbreviations, abbreviations_only) = abbreviation_tables(tables::VI_ABBREVIATIONS);
        let rows = tables::mapping(tables::VI_UNITS);
        let units = rows
            .iter()
            .map(|(k, v)| (k.clone(), v[0].clone()))
            .collect();
        let english_units = rows
            .iter()
            .filter(|(_, v)| v.len() > 1 && v[1] == "en")
            .map(|(k, v)| {
                (
                    k.clone(),
                    (
                        v[0].clone(),
                        if v.len() > 2 {
                            v[2].clone()
                        } else {
                            v[0].clone()
                        },
                    ),
                )
            })
            .collect();
        let unit_names = tables::rows(tables::VI_UNITS)
            .into_iter()
            .filter(|r| r.len() >= 2)
            .map(|r| r[0].clone())
            .collect();
        ViVerbalizer {
            style: nw::NORTH,
            abbreviations,
            abbreviations_only,
            units,
            english_units,
            unit_names,
        }
    }

    fn card(&self, n: u128) -> String {
        nw::vi_cardinal(n, self.style)
    }

    fn month(&self, m: u128) -> String {
        match m {
            1 => "một".into(),
            4 => "tư".into(),
            _ => self.card(m),
        }
    }

    pub fn number_words(&self, text: &str, ctx: Option<&Ctx>) -> String {
        let n = nw::parse_number(text, true);
        let sign = if n.negative { "âm " } else { "" };
        if let Some(c) = ctx
            && nw::is_code_number(text, &c.before, &VI_OTP_STRONG, "mã")
        {
            return nw::vi_digits(text);
        }
        let len = n.integer.chars().count();
        if n.frac.is_empty() && !n.grouped && ((len > 1 && n.integer.starts_with('0')) || len >= 10)
        {
            return format!("{sign}{}", nw::vi_digits(&n.integer));
        }
        if len > 18 {
            return format!("{sign}{}", nw::vi_digits(&n.integer));
        }
        let prev = ctx.and_then(|c| c.prev.as_deref());
        if n.frac.is_empty() {
            let value = int(&n.integer);
            if prev == Some("thứ") {
                return format!("{sign}{}", nw::vi_ordinal(value, self.style));
            }
            if prev == Some("tháng") && (1..=12).contains(&value) {
                return self.month(value);
            }
            return format!("{sign}{}", self.card(value));
        }
        let mark = if n.mark == "," { "phẩy" } else { "chấm" };
        format!(
            "{sign}{}",
            nw::vi_decimal(&n.integer, &n.frac, mark, self.style)
        )
    }

    fn nw0(&self, text: &str) -> String {
        self.number_words(text, None)
    }

    pub fn verbalize(&self, kind: &str, text: &str, ctx: &Ctx) -> Vec<Word> {
        let l = VI;
        match kind {
            "number" => words(&self.number_words(text, Some(ctx)), l),
            "percent" => words(
                &format!(
                    "{} phần trăm",
                    self.nw0(signed_re().find(text).unwrap().as_str())
                ),
                l,
            ),
            "magnitude" => {
                let m = num_re().find(text).unwrap();
                let mut number = m.as_str().to_string();
                if re!(r"^\d+\.\d{1,2}$").is_match(&number) {
                    number = number.replace('.', ",");
                }
                let suffix = text[m.as_str().len()..].trim().to_lowercase();
                words(
                    &format!(
                        "{} {}",
                        self.nw0(&number),
                        vi_magnitude(&suffix).unwrap_or("")
                    ),
                    l,
                )
            }
            "range" => self.range(text, ctx),
            "dayrange" => self.dayrange(text, ctx),
            "ratio" => {
                let (a, b) = text.split_once(':').unwrap();
                words(&format!("{} trên {}", self.nw0(a), self.nw0(b)), l)
            }
            "ordinal" => {
                let v = int(re!(r"^\d+").find(text).unwrap().as_str());
                words(&format!("thứ {}", nw::vi_ordinal(v, self.style)), l)
            }
            "dotted" => self.dotted(text, ctx),
            "ip" => words(
                &text
                    .split('.')
                    .map(nw::vi_digits)
                    .collect::<Vec<_>>()
                    .join(" chấm "),
                l,
            ),
            "slash" => self.slash(text, ctx),
            "slashcode" => self.slashcode(text, ctx),
            "timerange" => {
                let parts = split_dash(text);
                let mut out = if ctx.prev_eq("từ") {
                    vec![]
                } else {
                    words("từ", l)
                };
                out.extend(self.time(&parts[0]));
                out.extend(words("đến", l));
                out.extend(self.time(&parts[1]));
                out
            }
            "mult" => {
                let p = split_x(text, false);
                words(&format!("{} nhân {}", self.nw0(&p[0]), self.nw0(&p[1])), l)
            }
            "multunit" => {
                let p = split_x(text, true);
                let mut out = words(&format!("{} nhân ", self.nw0(&p[0])), l);
                out.extend(self.measure(&p[1], ctx));
                out
            }
            "decade" => {
                let v = int(re!(r"\d+").find(text).unwrap().as_str());
                words(
                    &format!(
                        "thập niên {}",
                        self.card(if v.is_multiple_of(100) { v } else { v % 100 })
                    ),
                    l,
                )
            }
            "version" => {
                let parts: Vec<String> = text
                    .chars()
                    .skip(1)
                    .collect::<String>()
                    .split('.')
                    .map(|p| self.card(int(p)))
                    .collect();
                words(&format!("phiên bản {}", parts.join(" chấm ")), l)
            }
            "measure" => self.measure(text, ctx),
            "money" => self.money(text),
            "date" => self.date(text, ctx),
            "monthyear" => self.monthyear(text, ctx),
            "quarter" => {
                let nums: Vec<&str> = re!(r"\d+").find_iter(text).map(|m| m.as_str()).collect();
                words(
                    &format!(
                        "quý {} năm {}",
                        self.month(int(nums[0])),
                        self.card(int(nums[1]))
                    ),
                    l,
                )
            }
            "time" => self.time(text),
            "phone" => {
                let plus = text.trim_start().starts_with('+');
                words(
                    &format!("{}{}", if plus { "cộng " } else { "" }, nw::vi_digits(text)),
                    l,
                )
            }
            "addr" => {
                let c = text.chars().next().unwrap().to_lowercase().to_string();
                words(
                    match c.as_str() {
                        "q" => "quận",
                        "p" => "phường",
                        _ => "đường",
                    },
                    l,
                )
            }
            "code" => self.code(text, ctx),
            "email" => self.address_like(text, ctx),
            "domain" => self.address_like(text.trim_end_matches('/'), ctx),
            "url" => self.url(text, ctx),
            "spell" => vec![spell_word(text, VI)],
            "symbol" => vi_symbol(text).map(|n| words(n, l)).unwrap_or_default(),
            "math" => self.formula(formula::say_math(text), formula::letter_vi),
            "chem" => self.formula(formula::say_chem(text), formula::letter_chem_vi),
            _ => vec![],
        }
    }

    fn formula(&self, said: Vec<Say>, letter: fn(char) -> Option<&'static str>) -> Vec<Word> {
        let mut out = Vec::new();
        for item in said {
            match item {
                Say::Words(s) => out.extend(words(&s, VI)),
                Say::Number(n) if n == "4" && out.last().is_some_and(|w| w.text == "phần") => {
                    out.push(w("tư", VI))
                }
                Say::Number(n) => out.extend(words(&self.nw0(&n), VI)),
                Say::Letters(s) => {
                    out.extend(s.chars().filter_map(letter).flat_map(|n| words(n, VI)))
                }
                Say::Pause => out.push(Word {
                    text: ",".into(),
                    lang: VI,
                    mode: "punct",
                }),
            }
        }
        out
    }

    fn range(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let nums: Vec<&str> = num_re().find_iter(text).map(|m| m.as_str()).collect();
        let (low, high) = (nums[0], nums[1]);
        if is_digits(low)
            && is_digits(high)
            && low.chars().count() <= 2
            && high.chars().count() <= 2
        {
            let (lo, hi) = (int(low), int(high));
            if ctx.prev_eq("ngày") && (1..=31).contains(&lo) && (1..=12).contains(&hi) {
                return words(&format!("{} tháng {}", self.card(lo), self.month(hi)), VI);
            }
            let before4: Vec<&String> = ctx.before.iter().take(4).collect();
            let next_blocked = ctx
                .nxt
                .as_deref()
                .is_some_and(|n| SCORE_NOT_FOLLOWED_BY.contains(&n));
            if !next_blocked
                && (SCORE_CUES
                    .iter()
                    .any(|cue| before4.iter().any(|b| b.as_str() == *cue))
                    || (ctx.before.len() >= 2 && ctx.before[0] == "số" && ctx.before[1] == "tỷ"))
            {
                return words(&format!("{} {}", self.nw0(low), self.nw0(high)), VI);
            }
        }
        words(&format!("{} đến {}", self.nw0(low), self.nw0(high)), VI)
    }

    fn dayrange(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let caps = re!(r"^(\d{1,2})\s?[–-]\s?(\d{1,2})/(\d{1,2})(?:/(\d{4}))?$")
            .captures(text)
            .unwrap();
        let (low, high, month) = (int(&caps[1]), int(&caps[2]), int(&caps[3]));
        let year = caps.get(4).map(|m| int(m.as_str()));
        let tail = year
            .map(|y| format!(" năm {}", self.card(y)))
            .unwrap_or_default();
        if low < high
            && high <= 31
            && (1..=12).contains(&month)
            && (ctx.prev_is(&DATE_CUES) || high > 12)
        {
            let lead = if ctx.prev_eq("ngày") { "" } else { "ngày " };
            return words(
                &format!(
                    "{lead}{} đến {} tháng {}{tail}",
                    self.card(low),
                    self.card(high),
                    self.month(month)
                ),
                VI,
            );
        }
        if year.is_none() && high < month {
            let den = if month == 4 {
                "tư".to_string()
            } else {
                self.card(month)
            };
            return words(
                &format!("{} và {} phần {den}", self.card(low), self.card(high)),
                VI,
            );
        }
        let mut s = format!(
            "{} đến {} trên {}",
            self.card(low),
            self.card(high),
            self.card(month)
        );
        if let Some(y) = year {
            s.push_str(&format!(" trên {}", self.card(y)));
        }
        words(&s, VI)
    }

    fn dotted(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        if nw::looks_grouped(text) {
            return words(&self.number_words(text, Some(ctx)), VI);
        }
        let spoken: Vec<String> = text
            .split('.')
            .map(|p| {
                if starts_zero_long(p) || p.chars().count() > 3 {
                    nw::vi_digits(p)
                } else {
                    self.card(int(p))
                }
            })
            .collect();
        words(&spoken.join(" chấm "), VI)
    }

    fn slash(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let (a, b) = text.split_once('/').unwrap();
        let (top, bottom) = (int(a), int(b));
        if (top, bottom) == (24, 7) {
            return words("hai mươi bốn trên bảy", VI);
        }
        if (1..=31).contains(&top)
            && (1..=12).contains(&bottom)
            && (ctx.prev_is(&DATE_CUES) || top > 12)
        {
            let lead = if ctx.prev_eq("ngày") { "" } else { "ngày " };
            return words(
                &format!("{lead}{} tháng {}", self.card(top), self.month(bottom)),
                VI,
            );
        }
        if top >= 10 && bottom >= 100 {
            return words(
                &format!("{} trên {}", self.card(top), self.card(bottom)),
                VI,
            );
        }
        let den = if bottom == 4 {
            "tư".to_string()
        } else {
            self.card(bottom)
        };
        words(&format!("{} phần {den}", self.card(top)), VI)
    }

    fn slashcode(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let mut out = Vec::new();
        for (k, piece) in text.split('/').enumerate() {
            if k > 0 {
                out.extend(words("trên", VI));
            }
            if is_digits(piece) {
                out.extend(words(&digits_or_cardinal_vi(piece, self.style), VI));
            } else {
                out.extend(self.code(piece, ctx));
            }
        }
        out
    }

    fn measure(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let m = signed_re().find(text).filter(|m| m.start() == 0).unwrap();
        let number = m.as_str();
        let unit = text[number.len()..].trim();
        if unit.chars().count() == 1 && is_upper(unit) && ctx.prev_is(&PLACE_CUES) {
            return self.code(text, ctx);
        }
        let english = self
            .english_units
            .get(unit)
            .or_else(|| self.english_units.get(&unit.to_lowercase()));
        if let Some((plural, singular)) = english {
            let spoken = self.nw0(number);
            let mut out = words(&spoken, VI);
            out.extend(words(if spoken == "một" { singular } else { plural }, EN));
            return out;
        }
        let spoken = self
            .units
            .get(&unit.to_lowercase())
            .or_else(|| self.units.get(unit))
            .cloned()
            .unwrap_or_else(|| unit.to_string());
        words(&format!("{} {spoken}", self.nw0(number)), VI)
    }

    fn money(&self, text: &str) -> Vec<Word> {
        let amount = num_re().find(text).unwrap();
        let rest = format!("{} {}", &text[..amount.start()], &text[amount.end()..]).to_lowercase();
        let (mut currency, mut magnitude) = (String::new(), String::new());
        let mut rest = rest;
        if rest.contains("đô la") {
            currency = "đô la".to_string();
            rest = rest.replace("đô la", " ");
        }
        for m in re!(r"[^\W\d_]+|[$€£¥₫]").find_iter(&rest) {
            let token = m.as_str();
            if currency.is_empty()
                && let Some(c) = vi_currency(token)
            {
                currency = c.to_string();
                continue;
            }
            if magnitude.is_empty()
                && let Some(mg) = vi_magnitude(token)
            {
                magnitude = mg.to_string();
            }
        }
        let mut number = amount.as_str().to_string();
        if !magnitude.is_empty() && re!(r"^\d+\.\d{1,2}$").is_match(&number) {
            number = number.replace('.', ",");
        }
        let parts: Vec<String> = [self.nw0(&number), magnitude, currency]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        words(&parts.join(" "), VI)
    }

    fn date(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let parts: Vec<&str> = text.split(['/', '.', '-']).collect();
        let (day, month, year) = if parts[0].chars().count() == 4 {
            (int(parts[2]), int(parts[1]), int(parts[0]))
        } else {
            (int(parts[0]), int(parts[1]), int(parts[2]))
        };
        if !((1..=31).contains(&day) && (1..=12).contains(&month)) {
            let dotted = text.replace(['/', '-'], ".");
            return self.dotted(&dotted, ctx);
        }
        let lead = if ctx.prev_eq("ngày") { "" } else { "ngày " };
        words(
            &format!(
                "{lead}{} tháng {} năm {}",
                self.card(day),
                self.month(month),
                self.card(year)
            ),
            VI,
        )
    }

    fn monthyear(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let parts: Vec<&str> = text.split(['/', '-']).collect();
        let (month, year) = (int(parts[0]), int(parts[1]));
        if ctx.prev_eq("quý") && month <= 4 {
            return words(
                &format!("{} năm {}", self.month(month), self.card(year)),
                VI,
            );
        }
        let lead = if ctx.prev_eq("tháng") { "" } else { "tháng " };
        words(
            &format!("{lead}{} năm {}", self.month(month), self.card(year)),
            VI,
        )
    }

    fn time(&self, text: &str) -> Vec<Word> {
        let caps = re!(r"(?i)^(\d{1,2})(?:h|:)(\d{2})?(?::(\d{2}))?\s?([AaPp])?")
            .captures(text)
            .unwrap();
        let hour = int(&caps[1]);
        let minute = caps.get(2).map(|m| m.as_str());
        let second = caps.get(3).map(|m| m.as_str());
        let meridiem = caps
            .get(4)
            .map(|m| m.as_str().to_lowercase())
            .unwrap_or_default();
        if hour > 24 || minute.is_some_and(|m| int(m) > 59) || second.is_some_and(|s| int(s) > 59) {
            let parts: Vec<String> = re!(r"\d+")
                .find_iter(text)
                .map(|m| self.card(int(m.as_str())))
                .collect();
            return words(&parts.join(" hai chấm "), VI);
        }
        let mut out = vec![format!("{} giờ", self.card(hour))];
        for (value, unit) in [(minute, "phút"), (second, "giây")] {
            if let Some(v) = value
                && int(v) > 0
            {
                let spoken = self.card(int(v));
                out.push(if int(v) < 10 {
                    format!("không {spoken} {unit}")
                } else {
                    format!("{spoken} {unit}")
                });
            }
        }
        if meridiem == "a" {
            out.push("sáng".into());
        } else if meridiem == "p" {
            out.push(if (6..12).contains(&hour) {
                "tối".into()
            } else {
                "chiều".into()
            });
        }
        words(&out.join(" "), VI)
    }

    fn code(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let mut out = Vec::new();
        for run in letter_runs(text) {
            if run.chars().all(is_decimal) {
                out.extend(words(&digits_or_cardinal_vi(&run, self.style), VI));
            } else if run.chars().count() == 1 || is_upper(&run) {
                out.push(spell_word(&run, ctx.lang));
            } else {
                out.push(w(&run, ctx.lang));
            }
        }
        out
    }

    fn piece(&self, piece: &str, ctx: &Ctx, path: bool) -> Vec<Word> {
        if is_digits(piece) {
            return words(&digits_or_cardinal_vi(piece, self.style), VI);
        }
        let runs = re!(r"\d+|[^\W\d_]+")
            .find_iter(piece)
            .map(|m| m.as_str().to_string())
            .collect::<Vec<_>>();
        if !all_alpha(piece) && !(runs.len() == 1 && runs[0] == piece) {
            return runs.iter().flat_map(|r| self.piece(r, ctx, path)).collect();
        }
        let lower = piece.to_lowercase();
        let len = piece.chars().count();
        if path
            && len >= 2
            && let Some(s) = vi::split_syllables(&lower)
        {
            return s.iter().map(|x| w(x, VI)).collect();
        }
        if len >= 3 && ctx.english.known(&lower) {
            return vec![w(piece, EN)];
        }
        if len >= 3
            && let Some(s) = vi::split_syllables(&lower)
        {
            return s.iter().map(|x| w(x, VI)).collect();
        }
        if len >= 6 && ctx.english.segmentable(&lower) {
            return vec![w(piece, EN)];
        }
        if len >= 5 && piece.is_ascii() {
            return vec![w(piece, EN)];
        }
        vec![spell_word(piece, VI)]
    }

    fn address_like(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let mut out = Vec::new();
        let mut path = false;
        for m in re!(r"[\p{L}\p{N}]+|[./\-_@=&]").find_iter(text) {
            let piece = m.as_str();
            if let Some(name) = url_name_vi(piece) {
                out.extend(words(name, VI));
                path = path || piece == "/";
            } else {
                out.extend(self.piece(piece, ctx, path));
            }
        }
        out
    }

    fn url(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let mut text = re!(r"^https?://").replace(text, "").to_string();
        text = re!(r"[?#].*$").replace(&text, "").to_string();
        let mut out = Vec::new();
        if text.to_lowercase().starts_with("www.") {
            out.push(spell_word("www", VI));
            text = text.chars().skip(3).collect();
        }
        out.extend(self.address_like(text.trim_end_matches('/'), ctx));
        out
    }

    pub fn spell_letter(&self, letter: char) -> Option<String> {
        vi::spell_letter(letter)
    }
}

impl Default for ViVerbalizer {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================================================================
// English
// =============================================================================================================================
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const DATE_PREV: [&str; 9] = [
    "on", "from", "until", "by", "since", "before", "after", "dated", "date",
];
const EN_OTP_STRONG: [&str; 7] = [
    "otp", "pin", "cvv", "captcha", "passcode", "password", "token",
];

fn en_currency(t: &str) -> Option<(&'static str, &'static str)> {
    Some(match t {
        "$" | "usd" | "dollar" | "dollars" => ("dollar", "dollars"),
        "€" | "eur" | "euro" | "euros" => ("euro", "euros"),
        "£" => ("pound", "pounds"),
        "¥" => ("yen", "yen"),
        "₫" | "đ" | "vnđ" | "vnd" | "đồng" => ("dong", "dong"),
        _ => return None,
    })
}

fn en_minor(singular: &str) -> Option<(&'static str, &'static str)> {
    match singular {
        "dollar" | "euro" => Some(("cent", "cents")),
        "pound" => Some(("penny", "pence")),
        _ => None,
    }
}

fn en_magnitude(t: &str) -> Option<&'static str> {
    Some(match t {
        "k" | "thousand" | "nghìn" | "ngàn" => "thousand",
        "m" | "million" | "tr" | "triệu" => "million",
        "b" | "bn" | "billion" | "tỷ" | "tỉ" => "billion",
        "trillion" => "trillion",
        _ => return None,
    })
}

fn en_symbol(t: &str) -> Option<&'static str> {
    Some(match t {
        "+" => "plus",
        "=" => "equals",
        "×" => "times",
        "*" => "times",
        "÷" => "divided by",
        "/" => "slash",
        "&" => "and",
        "@" => "at",
        "#" => "number",
        "~" => "about",
        "^" => "caret",
        "<" => "less than",
        ">" => "greater than",
        "%" => "percent",
        "°" => "degrees",
        "≤" => "less than or equal to",
        "≥" => "greater than or equal to",
        "≠" => "not equal to",
        "≈" => "approximately",
        "±" => "plus or minus",
        "√" => "square root of",
        "∞" => "infinity",
        "∈" => "in",
        "→" => "to",
        "⇒" => "implies",
        _ => return None,
    })
}

fn en_tens(v: u128) -> &'static str {
    match v {
        10 => "tens",
        20 => "twenties",
        30 => "thirties",
        40 => "forties",
        50 => "fifties",
        60 => "sixties",
        70 => "seventies",
        80 => "eighties",
        _ => "nineties",
    }
}

pub struct EnVerbalizer {
    pub abbreviations: HashMap<String, String>,
    pub units: HashMap<String, (String, String)>,
    pub unit_names: Vec<String>,
}

impl EnVerbalizer {
    pub fn new() -> Self {
        let (abbreviations, _) = abbreviation_tables(tables::EN_ABBREVIATIONS);
        let units = tables::mapping(tables::EN_UNITS)
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    (
                        v[0].clone(),
                        if v.len() > 1 {
                            v[1].clone()
                        } else {
                            v[0].clone()
                        },
                    ),
                )
            })
            .collect();
        let unit_names = tables::rows(tables::EN_UNITS)
            .into_iter()
            .filter(|r| r.len() >= 2)
            .map(|r| r[0].clone())
            .collect();
        EnVerbalizer {
            abbreviations,
            units,
            unit_names,
        }
    }

    /// `(words, is_one)`
    pub fn number_words(&self, text: &str) -> (String, bool) {
        let n = nw::parse_number(text, false);
        let sign = if n.negative { "minus " } else { "" };
        let len = n.integer.chars().count();
        if n.frac.is_empty() && !n.grouped && ((len > 1 && n.integer.starts_with('0')) || len >= 10)
        {
            return (format!("{sign}{}", nw::en_digits(&n.integer)), false);
        }
        if len > 18 {
            return (format!("{sign}{}", nw::en_digits(&n.integer)), false);
        }
        if !n.frac.is_empty() {
            return (
                format!(
                    "{sign}{} point {}",
                    nw::en_cardinal(int(&n.integer)),
                    nw::en_digits(&n.frac)
                ),
                false,
            );
        }
        let value = int(&n.integer);
        (
            format!("{sign}{}", nw::en_cardinal(value)),
            value == 1 && !n.negative,
        )
    }

    fn n0(&self, t: &str) -> String {
        self.number_words(t).0
    }

    fn formula(&self, said: Vec<Say>) -> Vec<Word> {
        let mut out = Vec::new();
        for item in said {
            match item {
                Say::Words(s) => {
                    // the shared reading is Vietnamese: put digits through, translate the fixed phrases
                    for (vi, en) in formula::ENGLISH {
                        if s == *vi {
                            out.extend(words(en, EN));
                        }
                    }
                    if !formula::ENGLISH.iter().any(|(vi, _)| s == *vi) {
                        out.extend(words(&s, EN));
                    }
                }
                Say::Number(n) => out.extend(words(&self.n0(&n), EN)),
                Say::Letters(s) => out.push(spell_word(&s, EN)),
                Say::Pause => out.push(Word {
                    text: ",".into(),
                    lang: EN,
                    mode: "punct",
                }),
            }
        }
        out
    }

    pub fn verbalize(&self, kind: &str, text: &str, ctx: &Ctx) -> Vec<Word> {
        let l = EN;
        match kind {
            "math" => self.formula(formula::say_math(text)),
            "chem" => self.formula(formula::say_chem(text)),
            "number" => self.number(text, ctx),
            "percent" => words(
                &format!(
                    "{} percent",
                    self.n0(signed_re().find(text).unwrap().as_str())
                ),
                l,
            ),
            "magnitude" => {
                let m = num_re().find(text).unwrap();
                let suffix = text[m.as_str().len()..].trim().to_lowercase();
                words(
                    &format!(
                        "{} {}",
                        self.n0(m.as_str()),
                        en_magnitude(&suffix).unwrap_or("")
                    ),
                    l,
                )
            }
            "range" => {
                let nums: Vec<&str> = num_re().find_iter(text).map(|m| m.as_str()).collect();
                words(&format!("{} to {}", self.n0(nums[0]), self.n0(nums[1])), l)
            }
            "ordinal" => words(
                &nw::en_ordinal(int(re!(r"^\d+").find(text).unwrap().as_str())),
                l,
            ),
            "dotted" => {
                if nw::looks_grouped(text) {
                    return self.number(text, ctx);
                }
                let spoken: Vec<String> = text
                    .split('.')
                    .map(|p| {
                        if starts_zero_long(p) || p.chars().count() > 3 {
                            nw::en_digits(p)
                        } else {
                            nw::en_cardinal(int(p))
                        }
                    })
                    .collect();
                words(&spoken.join(" dot "), l)
            }
            "ip" => words(
                &text
                    .split('.')
                    .map(nw::en_digits)
                    .collect::<Vec<_>>()
                    .join(" dot "),
                l,
            ),
            "slash" => {
                let (a, b) = text.split_once('/').unwrap();
                let (top, bottom) = (int(a), int(b));
                if ctx.prev_is(&DATE_PREV) && (1..=12).contains(&top) && (1..=31).contains(&bottom)
                {
                    return words(
                        &format!("{} {}", MONTHS[top as usize - 1], nw::en_ordinal(bottom)),
                        l,
                    );
                }
                if bottom == 0 {
                    return words(&format!("{} slash zero", nw::en_cardinal(top)), l);
                }
                words(&nw::en_fraction(top, bottom), l)
            }
            "slashcode" => {
                let mut out = Vec::new();
                for (k, piece) in text.split('/').enumerate() {
                    if k > 0 {
                        out.extend(words("slash", l));
                    }
                    if is_digits(piece) {
                        out.extend(words(&digits_or_cardinal_en(piece), l));
                    } else {
                        out.extend(self.code(piece, ctx));
                    }
                }
                out
            }
            "timerange" => {
                let p = split_dash(text);
                let mut out = self.time(&p[0]);
                out.extend(words("to", l));
                out.extend(self.time(&p[1]));
                out
            }
            "mult" => {
                let p = split_x(text, false);
                let joiner = if text.chars().any(char::is_whitespace) {
                    "times"
                } else {
                    "by"
                };
                words(
                    &format!("{} {joiner} {}", self.n0(&p[0]), self.n0(&p[1])),
                    l,
                )
            }
            "multunit" => {
                let p = split_x(text, true);
                let mut out = words(&format!("{} by ", self.n0(&p[0])), l);
                out.extend(self.measure(&p[1]));
                out
            }
            "dayrange" => {
                let c = re!(r"^(\d{1,2})\s?[–-]\s?(\d{1,2})/(\d{1,2})(?:/(\d{4}))?$")
                    .captures(text)
                    .unwrap();
                let (low, high, month) = (int(&c[1]), int(&c[2]), int(&c[3]));
                let year = c.get(4).map(|m| int(m.as_str()));
                if year.is_none() && high < month {
                    return words(
                        &format!(
                            "{} and {}",
                            nw::en_cardinal(low),
                            nw::en_fraction(high, month)
                        ),
                        l,
                    );
                }
                let mut s = format!(
                    "{} to {} slash {}",
                    nw::en_cardinal(low),
                    nw::en_cardinal(high),
                    nw::en_cardinal(month)
                );
                if let Some(y) = year {
                    s.push_str(&format!(" slash {}", nw::en_cardinal(y)));
                }
                words(&s, l)
            }
            "ratio" => {
                let (a, b) = text.split_once(':').unwrap();
                words(&format!("{} to {}", self.n0(a), self.n0(b)), l)
            }
            "domain" => self.address_like(text.trim_end_matches('/'), ctx),
            "decade" => {
                let v = int(re!(r"\d+").find(text).unwrap().as_str());
                if v < 100 {
                    return words(en_tens(v), l);
                }
                if v.is_multiple_of(1000) {
                    return words(&format!("{} thousands", nw::en_cardinal(v / 1000)), l);
                }
                if v.is_multiple_of(100) {
                    return words(&format!("{} hundreds", nw::en_cardinal(v / 100)), l);
                }
                words(
                    &format!("{} {}", nw::en_cardinal(v / 100), en_tens(v % 100)),
                    l,
                )
            }
            "version" => {
                let parts: Vec<String> = text
                    .chars()
                    .skip(1)
                    .collect::<String>()
                    .split('.')
                    .map(|p| nw::en_cardinal(int(p)))
                    .collect();
                words(&format!("version {}", parts.join(" point ")), l)
            }
            "measure" => self.measure(text),
            "money" => self.money(text),
            "date" => self.date(text, ctx),
            "quarter" => {
                let nums: Vec<&str> = re!(r"\d+").find_iter(text).map(|m| m.as_str()).collect();
                words(
                    &format!(
                        "{} quarter {}",
                        nw::en_ordinal(int(nums[0])),
                        nw::en_year(int(nums[1]))
                    ),
                    l,
                )
            }
            "monthyear" => {
                let parts: Vec<&str> = text.split(['/', '-']).collect();
                words(
                    &format!(
                        "{} {}",
                        MONTHS[int(parts[0]) as usize - 1],
                        nw::en_year(int(parts[1]))
                    ),
                    l,
                )
            }
            "time" => self.time(text),
            "phone" => {
                let plus = text.trim_start().starts_with('+');
                words(
                    &format!("{}{}", if plus { "plus " } else { "" }, nw::en_digits(text)),
                    l,
                )
            }
            "code" => self.code(text, ctx),
            "email" => self.address_like(text, ctx),
            "url" => {
                let mut text = re!(r"^https?://").replace(text, "").to_string();
                text = re!(r"[?#].*$").replace(&text, "").to_string();
                let mut out = Vec::new();
                if text.to_lowercase().starts_with("www.") {
                    out.push(spell_word("www", EN));
                    text = text.chars().skip(3).collect();
                }
                out.extend(self.address_like(text.trim_end_matches('/'), ctx));
                out
            }
            "spell" => vec![spell_word(text, EN)],
            "symbol" => en_symbol(text).map(|n| words(n, l)).unwrap_or_default(),
            _ => vec![],
        }
    }

    fn number(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        if nw::is_code_number(text, &ctx.before, &EN_OTP_STRONG, "code") {
            return words(&nw::en_digits(text), EN);
        }
        let n = nw::parse_number(text, false);
        let years = ["in", "since", "year", "of", "by", "until", "from"];
        if ctx.prev_is(&years)
            && n.frac.is_empty()
            && !n.grouped
            && n.integer.chars().count() == 4
            && (1000..=2100).contains(&int(&n.integer))
            && !n.negative
        {
            return words(&nw::en_year(int(&n.integer)), EN);
        }
        words(&self.number_words(text).0, EN)
    }

    fn measure(&self, text: &str) -> Vec<Word> {
        let m = signed_re().find(text).filter(|m| m.start() == 0).unwrap();
        let number = m.as_str();
        let unit = text[number.len()..].trim();
        let (spoken, is_one) = self.number_words(number);
        let (singular, plural) = self
            .units
            .get(&unit.to_lowercase())
            .or_else(|| self.units.get(unit))
            .cloned()
            .unwrap_or_else(|| (unit.to_string(), unit.to_string()));
        words(
            &format!("{spoken} {}", if is_one { singular } else { plural }),
            EN,
        )
    }

    fn money(&self, text: &str) -> Vec<Word> {
        let amount = num_re().find(text).unwrap();
        let rest = format!("{} {}", &text[..amount.start()], &text[amount.end()..]).to_lowercase();
        let (mut currency, mut magnitude) = (String::new(), "");
        for m in re!(r"[^\W\d_]+|[$€£¥₫]").find_iter(&rest) {
            let token = m.as_str();
            if en_currency(token).is_some() && currency.is_empty() {
                currency = token.to_string();
            } else if magnitude.is_empty()
                && let Some(mg) = en_magnitude(token)
            {
                magnitude = mg;
            }
        }
        let (singular, plural) = en_currency(&currency).unwrap_or(("dollar", "dollars"));
        let n = nw::parse_number(amount.as_str(), false);
        if !magnitude.is_empty() {
            return words(
                &format!("{} {magnitude} {plural}", self.n0(amount.as_str())),
                EN,
            );
        }
        if !n.frac.is_empty()
            && en_minor(singular).is_some()
            && n.frac.chars().count() <= 2
            && int(&n.frac) > 0
        {
            let major = int(&n.integer);
            let minor = int(&format!("{}0", n.frac)[..2]);
            let (ms, mp) = en_minor(singular).unwrap();
            let head = format!(
                "{} {}",
                nw::en_cardinal(major),
                if major == 1 { singular } else { plural }
            );
            return words(
                &format!(
                    "{head} {} {}",
                    nw::en_cardinal(minor),
                    if minor == 1 { ms } else { mp }
                ),
                EN,
            );
        }
        let (spoken, is_one) = self.number_words(amount.as_str());
        words(
            &format!("{spoken} {}", if is_one { singular } else { plural }),
            EN,
        )
    }

    fn date(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let parts: Vec<&str> = text.split(['/', '.', '-']).collect();
        let (month, day, year);
        if parts[0].chars().count() == 4 {
            year = int(parts[0]);
            month = int(parts[1]);
            day = int(parts[2]);
        } else {
            let (first, second) = (int(parts[0]), int(parts[1]));
            year = int(parts[2]);
            if first > 12 && second <= 12 {
                month = second;
                day = first;
            } else {
                month = first;
                day = second;
            }
        }
        if !((1..=12).contains(&month) && (1..=31).contains(&day)) {
            let dotted = text.replace(['/', '-'], ".");
            return self.verbalize("dotted", &dotted, ctx);
        }
        words(
            &format!(
                "{} {} {}",
                MONTHS[month as usize - 1],
                nw::en_ordinal(day),
                nw::en_year(year)
            ),
            EN,
        )
    }

    fn time(&self, text: &str) -> Vec<Word> {
        let caps = re!(r"(?i)^(\d{1,2})(?:h|:)(\d{2})?(?::(\d{2}))?\s?([AaPp])?")
            .captures(text)
            .unwrap();
        let hour = int(&caps[1]);
        let minute = caps.get(2).map(|m| m.as_str());
        let second = caps.get(3).map(|m| m.as_str());
        let meridiem = caps
            .get(4)
            .map(|m| m.as_str().to_lowercase())
            .unwrap_or_default();
        if hour > 24 || minute.is_some_and(|m| int(m) > 59) || second.is_some_and(|s| int(s) > 59) {
            let parts: Vec<String> = re!(r"\d+")
                .find_iter(text)
                .map(|m| nw::en_cardinal(int(m.as_str())))
                .collect();
            return words(&parts.join(" colon "), EN);
        }
        let mut out = vec![nw::en_cardinal(hour)];
        match minute {
            None => {}
            Some(m) if int(m) == 0 => {
                if meridiem.is_empty() {
                    out.push("o'clock".into());
                }
            }
            Some(m) => {
                let v = int(m);
                out.push(if v < 10 {
                    format!("oh {}", nw::en_cardinal(v))
                } else {
                    nw::en_cardinal(v)
                });
            }
        }
        if let Some(s) = second
            && int(s) > 0
        {
            out.push(format!("and {} seconds", nw::en_cardinal(int(s))));
        }
        let mut spoken = words(&out.join(" "), EN);
        if !meridiem.is_empty() {
            spoken.push(spell_word(&format!("{meridiem}m"), EN));
        }
        spoken
    }

    fn code(&self, text: &str, _ctx: &Ctx) -> Vec<Word> {
        let mut out = Vec::new();
        for run in letter_runs(text) {
            if run.chars().all(is_decimal) {
                out.extend(words(&digits_or_cardinal_en(&run), EN));
            } else if run.chars().count() == 1 || is_upper(&run) {
                out.push(spell_word(&run, EN));
            } else {
                out.push(w(&run, EN));
            }
        }
        out
    }

    fn piece(&self, piece: &str, ctx: &Ctx) -> Vec<Word> {
        if is_digits(piece) {
            return words(&digits_or_cardinal_en(piece), EN);
        }
        let runs = re!(r"\d+|[^\W\d_]+")
            .find_iter(piece)
            .map(|m| m.as_str().to_string())
            .collect::<Vec<_>>();
        if !all_alpha(piece) && !(runs.len() == 1 && runs[0] == piece) {
            return runs.iter().flat_map(|r| self.piece(r, ctx)).collect();
        }
        let len = piece.chars().count();
        let lower = piece.to_lowercase();
        if len >= 3 && ctx.english.known(&lower) {
            return vec![w(piece, EN)];
        }
        if len >= 6 && ctx.english.segmentable(&lower) {
            return vec![w(piece, EN)];
        }
        if len >= 5 && piece.is_ascii() {
            return vec![w(piece, EN)];
        }
        vec![spell_word(piece, EN)]
    }

    fn address_like(&self, text: &str, ctx: &Ctx) -> Vec<Word> {
        let mut out = Vec::new();
        for m in re!(r"[\p{L}\p{N}]+|[./\-_@=&]").find_iter(text) {
            let piece = m.as_str();
            match url_name_en(piece) {
                Some(n) => out.extend(words(n, EN)),
                None => out.extend(self.piece(piece, ctx)),
            }
        }
        out
    }
}

impl Default for EnVerbalizer {
    fn default() -> Self {
        Self::new()
    }
}
