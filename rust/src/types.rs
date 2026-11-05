//! Shared types: languages, segments, words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Vi,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Word,
    Spell,
    Punct,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Url, Email, Phone, Ip, Date, MonthYear, Time, Money, Magnitude, Percent, Measure, Ordinal, Code, Dotted, Range, Slash,
    Number, Addr, Abbrev, Word, Acronym, Punct, Symbol, Spell,
}

impl Kind {
    pub fn from_name(name: &str) -> Option<Kind> {
        Some(match name {
            "url" => Kind::Url, "email" => Kind::Email, "phone" => Kind::Phone, "ip" => Kind::Ip, "date" => Kind::Date,
            "monthyear" => Kind::MonthYear, "time" => Kind::Time, "money" => Kind::Money, "magnitude" => Kind::Magnitude,
            "percent" => Kind::Percent, "measure" => Kind::Measure, "ordinal" => Kind::Ordinal, "code" => Kind::Code,
            "dotted" => Kind::Dotted, "range" => Kind::Range, "slash" => Kind::Slash, "number" => Kind::Number,
            "addr" => Kind::Addr, "abbrev" => Kind::Abbrev, "word" => Kind::Word, "punct" => Kind::Punct,
            "symbol" => Kind::Symbol,
            _ => return None,
        })
    }
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Url => "url", Kind::Email => "email", Kind::Phone => "phone", Kind::Ip => "ip", Kind::Date => "date",
            Kind::MonthYear => "monthyear", Kind::Time => "time", Kind::Money => "money", Kind::Magnitude => "magnitude",
            Kind::Percent => "percent", Kind::Measure => "measure", Kind::Ordinal => "ordinal", Kind::Code => "code",
            Kind::Dotted => "dotted", Kind::Range => "range", Kind::Slash => "slash", Kind::Number => "number",
            Kind::Addr => "addr", Kind::Abbrev => "abbrev", Kind::Word => "word", Kind::Acronym => "acronym",
            Kind::Punct => "punct", Kind::Symbol => "symbol", Kind::Spell => "spell",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub kind: Kind,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub lang: Option<Lang>,
}

#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    pub lang: Lang,
    pub mode: Mode,
}

impl Word {
    pub fn new(text: impl Into<String>, lang: Lang) -> Word {
        Word { text: text.into(), lang, mode: Mode::Word }
    }
    pub fn spell(text: impl Into<String>, lang: Lang) -> Word {
        Word { text: text.into(), lang, mode: Mode::Spell }
    }
    pub fn punct(mark: &str, lang: Lang) -> Word {
        Word { text: mark.to_string(), lang, mode: Mode::Punct }
    }
}

/// Something the native code does not do exactly as the Python code would: the caller falls back to Python.
#[derive(Debug)]
pub struct Bail;
pub type R<T> = Result<T, Bail>;

/// `text.split()` into words of a language.
pub fn words(text: &str, lang: Lang) -> Vec<Word> {
    text.split_whitespace().map(|w| Word::new(w, lang)).collect()
}

pub struct Ctx<'a> {
    pub lang: Lang,
    pub prev: Option<&'a str>,
    pub nxt: Option<&'a str>,
}
