//! The whole pipeline in Rust: tagging, language assignment, verbalising, pronouncing, and the text form of a normalisation.
//! Ports of `core/normalize.py`, `core/pronounce.py`, `core/codec.py`, `core/lexicon.py` and `languages/detection.py`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use fancy_regex::Regex;

use super::english::English;
use super::numbers::roman_value;
use super::phonemes::NONVERBAL;
use super::tables;
use super::tagger::{Segment, Tagger};
use super::text::{clean, is_alpha, prepare, strip_accents};
use super::verbalize::{Ctx, EN, EnVerbalizer, Lang, VI, ViVerbalizer, Word, spell_word, w, words};
use super::vi;

const SENTENCE_END: [char; 3] = ['.', '!', '?'];
const RANGE_KINDS: [&str; 6] = ["percent", "money", "measure", "magnitude", "slash", "date"];
const VI_ROMAN_CUES: [&str; 20] = [
    "kỷ", "kỉ", "quý", "chương", "phần", "mục", "khóa", "khoá", "lớp", "giai", "đoạn", "lần",
    "tập", "kỳ", "kì", "thế", "lục", "cấp", "hạng", "loại",
];
const EN_ROMAN_CUES: [&str; 15] = [
    "chapter", "part", "section", "act", "volume", "book", "war", "phase", "level", "type",
    "class", "grade", "stage", "episode", "season",
];
const SINGLE_I: [&str; 6] = ["chapter", "volume", "book", "episode", "season", "phase"];
const ORDINAL_CUES: [&str; 18] = [
    "louis",
    "henry",
    "george",
    "edward",
    "charles",
    "james",
    "john",
    "william",
    "richard",
    "pope",
    "king",
    "queen",
    "elizabeth",
    "henri",
    "philip",
    "alexander",
    "peter",
    "napoleon",
];
const TITLES: [(&str, &str); 4] = [
    ("TS", "tiến sĩ"),
    ("BS", "bác sĩ"),
    ("GS", "giáo sư"),
    ("PGS", "phó giáo sư"),
];

pub fn punct_mark(text: &str) -> Option<&'static str> {
    for mark in ["?", "!"] {
        if text.contains(mark) {
            return Some(if mark == "?" { "?" } else { "!" });
        }
    }
    if [".", "…", ";", ":"].iter().any(|m| text.contains(m)) {
        return Some(".");
    }
    if text.contains(',') { Some(",") } else { None }
}

/// Raw text may carry `<en>`, `<vi>` or `<spell>` tags (training transcripts, output of `normalize` passed without
/// `normalized=True`): they are markup, not words or maths. The language is then detected as for any other text, except that a
/// single letter inside `<en>` is an English letter name (`<en>c p u</en>`). Returns the text without tags and the char
/// offsets of those letters.
fn without_language_tags(text: &str) -> (std::borrow::Cow<'_, str>, HashSet<usize>) {
    const TAGS: [&str; 6] = ["<en>", "</en>", "<vi>", "</vi>", "<spell>", "</spell>"];
    let mut letters = HashSet::new();
    if !text.contains('<') {
        return (text.into(), letters);
    }
    let mut out = String::with_capacity(text.len());
    let (mut length, mut english_from) = (0usize, None::<usize>);
    let mut spans: Vec<(usize, usize)> = Vec::new(); // byte ranges of `out` that were inside <en>
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let tag = TAGS.iter().find(|t| {
            rest.get(..t.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(t))
        });
        match tag {
            Some(t) => {
                out.push(' ');
                if *t == "<en>" {
                    english_from = Some(out.len());
                } else if *t == "</en>"
                    && let Some(from) = english_from.take()
                {
                    spans.push((from, out.len()));
                }
                rest = &rest[t.len()..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    let mut counted = 0usize; // bytes of `out` already turned into chars
    for (from, to) in spans {
        length += out[counted..from].chars().count();
        counted = from;
        // (char offset, the letter if the token is one letter)
        let mut tokens: Vec<(usize, Option<char>)> = Vec::new();
        let (mut offset, mut run) = (length, String::new());
        let mut start = offset;
        for c in out[from..to].chars().chain([' ']) {
            if c.is_alphanumeric() {
                if run.is_empty() {
                    start = offset;
                }
                run.push(c);
            } else if !run.is_empty() {
                let mut chars = run.chars();
                let letter = chars
                    .next()
                    .filter(|l| l.is_ascii_alphabetic() && chars.next().is_none());
                tokens.push((start, letter));
                run.clear();
            }
            offset += 1;
        }
        for (i, &(at, letter)) in tokens.iter().enumerate() {
            let Some(letter) = letter else { continue };
            let alone = tokens.len() == 1;
            let spelled = (i > 0 && tokens[i - 1].1.is_some())
                || tokens.get(i + 1).is_some_and(|t| t.1.is_some());
            // "a" between words is the article
            if alone || spelled || !letter.eq_ignore_ascii_case(&'a') {
                letters.insert(at);
            }
        }
    }
    (out.into(), letters)
}

fn nonverbal_pattern() -> String {
    let names: Vec<String> = NONVERBAL
        .iter()
        .flat_map(|t| [t.0, t.1])
        .map(regex::escape)
        .collect();
    format!(r"(?i)\[\s*(?:{})\s*\]", names.join("|"))
}

/// The index in `NONVERBAL` of a written tag: `[cười]`, or `[laugh]`, which is normalized to it.
fn nonverbal_index(tag: &str) -> Option<usize> {
    let name = lower(tag.strip_prefix('[')?.strip_suffix(']')?.trim());
    NONVERBAL.iter().position(|t| name == t.0 || name == t.1)
}

fn tag_word(index: usize, lang: Lang) -> Word {
    Word {
        text: NONVERBAL[index].0.into(),
        lang,
        mode: "tag",
    }
}

/// A listed phrase (`data/en/phrases.tsv`) standing as consecutive words is read in English: `world cup`, `man city`.
fn english_phrases(words: &mut [Word]) {
    static PHRASES: std::sync::OnceLock<HashMap<&str, Vec<Vec<&str>>>> = std::sync::OnceLock::new();
    let phrases = PHRASES.get_or_init(|| {
        let mut by_first: HashMap<&str, Vec<Vec<&str>>> = HashMap::new();
        for line in tables::EN_PHRASES.lines().filter(|l| !l.starts_with('#')) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if let Some(first) = parts.first() {
                by_first.entry(first).or_default().push(parts);
            }
        }
        by_first
    });
    for i in 0..words.len() {
        let Some(candidates) = phrases.get(lower(&words[i].text).as_str()) else {
            continue;
        };
        for phrase in candidates {
            let matches = i + phrase.len() <= words.len()
                && phrase
                    .iter()
                    .zip(&words[i..])
                    .all(|(p, w)| !matches!(w.mode, "punct" | "tag") && lower(&w.text) == *p);
            if matches {
                for word in &mut words[i..i + phrase.len()] {
                    word.lang = EN;
                }
            }
        }
    }
}

/// Words separated by one space, punctuation written against the word before it.
fn join_phones(pieces: &[String]) -> String {
    let mut out = String::new();
    for piece in pieces {
        if !out.is_empty() && !matches!(piece.as_str(), "," | ".") {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out
}

fn rank(mark: &str) -> u8 {
    match mark {
        "," => 0,
        "." => 1,
        "!" => 2,
        _ => 3,
    }
}

fn sentence_end(segs: &[Segment], j: usize) -> bool {
    let seg = &segs[j];
    if seg.0 != "punct" || !seg.1.contains(SENTENCE_END) {
        return false;
    }
    if seg.1.starts_with('.')
        && j > 0
        && segs[j - 1].0 == "word"
        && segs[j - 1].1.chars().count() == 1
        && segs[j - 1].3 == seg.2
    {
        return false;
    }
    true
}

fn lower(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.to_lowercase()
    }
}

fn is_title(text: &str) -> bool {
    TITLES.iter().any(|(k, _)| *k == text)
}

// -- language detection ----------------------------------------------------------------------------------------------------------
const TIE_BIAS: f64 = 0.05;
const SWITCH_COST: f64 = 2.0;
const YIELD_REACH: usize = 6;
const YIELD_MIN: usize = 3;
const YIELD_NEEDED: usize = 2;
const PRIORITY_EN_COST: f64 = 4.5;
const VN_ONLY_LETTERS: &str = "ăâêôơưđ";

#[derive(Clone, Copy)]
struct Scored {
    vi: f64,
    en: f64,
    signal: bool,
    definite_vi: bool,
    multi: bool,
    in_vi_words: bool,
    yields: bool,
}

pub struct Detector {
    function_words: HashSet<String>,
    vi_words: HashSet<String>,
    yielding: HashSet<String>,
    cache: Mutex<HashMap<String, Scored>>,
}

fn readable(low: &str) -> bool {
    for word in [low.to_string(), vi::respell(low)] {
        if let Some(pieces) = vi::split_syllables(&word)
            && !pieces.is_empty()
            && strip_accents(&word).chars().count()
                == pieces.iter().map(|p| p.chars().count()).sum::<usize>()
        {
            return true;
        }
    }
    false
}

impl Detector {
    fn new() -> Detector {
        let function_words = tables::rows(tables::EN_FUNCTION_WORDS)
            .iter()
            .map(|r| r[0].to_lowercase())
            .collect();
        let lid = tables::rows(tables::VI_LID_WORDS);
        let vi_words = lid.iter().map(|r| r[0].to_lowercase()).collect();
        let yielding = lid
            .iter()
            .filter(|r| r.len() > 1 && r[1] == "between")
            .map(|r| r[0].to_lowercase())
            .collect();
        Detector {
            function_words,
            vi_words,
            yielding,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn evidence(&self, en: &English, token: &str) -> (f64, f64, bool) {
        let low = clean(token);
        if low.chars().count() == 1 {
            return if vi::has_vn_marks(&low) {
                (0.0, 8.0, false)
            } else {
                (1.0, 1.0, false)
            };
        }
        let folded = strip_accents(&low);
        let syllable = vi::is_syllable(&low);
        let known = en.dictionary.known(&folded);
        if vi::has_vn_marks(&low) {
            if syllable {
                return (0.0, 8.0, false);
            }
            if vi::split_tone(&low)
                .0
                .chars()
                .any(|c| VN_ONLY_LETTERS.contains(c))
                && readable(&low)
            {
                return (0.5, 6.0, false);
            }
            return if known {
                (5.0, 0.5, true)
            } else {
                (1.0, 5.0, false)
            };
        }
        if !low.is_ascii() {
            return (6.0, if known { 0.5 } else { 1.0 }, known);
        }
        let function = self.function_words.contains(&low);
        if syllable && known {
            return (1.0, if function { 0.7 } else { 1.0 }, function);
        }
        if syllable {
            return (0.3, 3.5, false);
        }
        if known {
            return (6.0, 0.3, true);
        }
        (7.0, 1.0, false)
    }

    fn scored(&self, en: &English, token: &str) -> Scored {
        if let Some(s) = self.cache.lock().unwrap().get(token) {
            return *s;
        }
        let (vi_cost, en_cost, signal) = self.evidence(en, token);
        let low = clean(token);
        let s = Scored {
            vi: vi_cost,
            en: en_cost + TIE_BIAS,
            signal,
            definite_vi: vi_cost <= 0.3 && en_cost >= 3.5,
            multi: low.chars().count() > 1,
            in_vi_words: self.vi_words.contains(&low),
            yields: self.yielding.contains(&low),
        };
        let mut cache = self.cache.lock().unwrap();
        if cache.len() >= 65_536 {
            cache.clear();
        }
        cache.insert(token.to_string(), s);
        s
    }

    fn clear_score(&self, en: &English, text: &str) -> i64 {
        let low = clean(text);
        if low.chars().count() < 2 || !vi::is_syllable(&low) {
            return 0;
        }
        if vi::has_vn_marks(&low) {
            2
        } else {
            i64::from(!en.dictionary.known(&strip_accents(&low)))
        }
    }

    /// `LanguageID.assign`: 0 = vi, 1 = en for each token of one sentence.
    fn assign(&self, en: &English, tokens: &[&str]) -> Vec<usize> {
        let n = tokens.len();
        if n == 0 {
            return vec![];
        }
        let rows: Vec<Scored> = tokens.iter().map(|t| self.scored(en, t)).collect();
        let mut vi_costs: Vec<f64> = rows.iter().map(|r| r.vi).collect();
        let mut en_costs: Vec<f64> = rows.iter().map(|r| r.en).collect();
        let (mut counted, mut signal_count, mut definite_vi) = (0i64, 0i64, 0i64);
        for row in &rows {
            if row.multi {
                counted += 1;
                signal_count += i64::from(row.signal);
                definite_vi += i64::from(row.definite_vi);
            }
        }
        let english_default =
            definite_vi == 0 && counted > 0 && signal_count as f64 / counted as f64 >= 0.7;
        if !self.vi_words.is_empty() && !english_default {
            let english_run = |i: usize, forward: bool| {
                let (mut run, mut strong) = (0usize, 0usize);
                let mut j = i as isize + if forward { 1 } else { -1 };
                while j >= 0
                    && (j as usize) < n
                    && run < YIELD_REACH
                    && !rows[j as usize].definite_vi
                {
                    run += 1;
                    strong += usize::from(rows[j as usize].vi - rows[j as usize].en >= 0.2);
                    j += if forward { 1 } else { -1 };
                }
                let wanted = if !forward && j < 0 {
                    YIELD_MIN - 1
                } else {
                    YIELD_MIN
                };
                run >= wanted && strong >= YIELD_NEEDED
            };
            for (i, row) in rows.iter().enumerate() {
                if row.in_vi_words {
                    if row.yields && english_run(i, false) && english_run(i, true) {
                        continue;
                    }
                    vi_costs[i] = 0.3;
                    en_costs[i] = en_costs[i].max(PRIORITY_EN_COST);
                }
            }
        }
        let mut start: [f64; 2] = [0.0, 0.5];
        if english_default {
            start = [1.5, 0.0];
        }
        let gap: Vec<f64> = vi_costs.iter().zip(&en_costs).map(|(v, e)| v - e).collect();
        let max_gap = gap.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let min_gap = gap.iter().copied().fold(f64::INFINITY, f64::min);
        if max_gap <= 0.0 && start[0] <= start[1] && (start[0] < start[1] || min_gap < 0.0) {
            return vec![0; n];
        }
        if min_gap >= 0.0
            && start[1] - start[0] < gap.iter().sum::<f64>()
            && SWITCH_COST > (start[1] - start[0]).max(0.0)
        {
            return vec![1; n];
        }
        let mut score = [start[0] + vi_costs[0], start[1] + en_costs[0]];
        let mut back: Vec<[usize; 2]> = Vec::with_capacity(n);
        for i in 1..n {
            let (vi_stay, vi_switch) = (score[0], score[1] + SWITCH_COST);
            let (en_stay, en_switch) = (score[1], score[0] + SWITCH_COST);
            back.push([
                if vi_stay <= vi_switch { 0 } else { 1 },
                if en_stay <= en_switch { 1 } else { 0 },
            ]);
            score = [
                vi_stay.min(vi_switch) + vi_costs[i],
                en_stay.min(en_switch) + en_costs[i],
            ];
        }
        let mut state = if score[0] <= score[1] { 0 } else { 1 };
        let mut path = vec![state];
        for pointers in back.iter().rev() {
            state = pointers[state];
            path.push(state);
        }
        path.reverse();
        path
    }
}

// -- the normaliser ---------------------------------------------------------------------------------------------------------------
pub struct Normalizer {
    language: Option<Lang>,
    default_lang: Lang,
    lexicon: HashMap<String, String>,
    tagger: Tagger,
    pub vi_v: ViVerbalizer,
    pub en_v: EnVerbalizer,
    pub english: English,
    acronyms: HashMap<String, (String, bool)>,
    acronym_any: HashSet<String>,
    vi_only_abbreviations: HashSet<String>,
    all_abbreviations: HashSet<String>,
    detector: Detector,
    codec: Option<Regex>,
}

fn lang_of(code: usize) -> Lang {
    if code == 0 { VI } else { EN }
}

impl Normalizer {
    /// `lexicon`: (lower-cased word, phonemes) in insertion order, already validated.
    pub fn new(
        language: Option<&str>,
        lexicon: Vec<(String, String)>,
    ) -> Result<Normalizer, String> {
        let language: Option<Lang> = match language {
            None => None,
            Some("vi") => Some(VI),
            Some("en") => Some(EN),
            Some(other) => {
                return Err(format!(
                    "ValueError: language must be None or one of ('vi', 'en'), got {other:?}"
                ));
            }
        };
        let vi_v = ViVerbalizer::new();
        let en_v = EnVerbalizer::new();
        let mut acronyms: HashMap<String, (String, bool)> = HashMap::new();
        for (k, v) in tables::mapping(tables::ACRONYMS) {
            acronyms.insert(k, (v[0].clone(), v.len() > 1 && v[1] == "any"));
        }
        let acronym_any = acronyms
            .iter()
            .filter(|(_, (_, any))| *any)
            .map(|(k, _)| k.clone())
            .collect();
        let units: Vec<String> = vi_v
            .unit_names
            .iter()
            .chain(en_v.unit_names.iter())
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let abbreviations: Vec<String> = vi_v
            .abbreviations
            .keys()
            .chain(en_v.abbreviations.keys())
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let keys: Vec<String> = lexicon.iter().map(|(k, _)| k.clone()).collect();
        let tagger = Tagger::new(units, abbreviations.clone(), keys)?;
        let all_abbreviations = vi_v
            .abbreviations
            .keys()
            .chain(en_v.abbreviations.keys())
            .map(|k| k.to_lowercase())
            .collect();
        let vi_only_abbreviations = vi_v.abbreviations_only.clone();
        let codec = {
            let keys: Vec<String> = {
                let mut k: Vec<String> = lexicon
                    .iter()
                    .map(|(k, _)| fancy_regex::escape(k).to_string())
                    .collect();
                k.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
                k
            };
            let custom = if keys.is_empty() {
                String::new()
            } else {
                format!(
                    r"(?P<custom>(?<![\p{{L}}\p{{N}}_])(?:{})(?![\p{{L}}\p{{N}}_]))|",
                    keys.join("|")
                )
            };
            let tags = nonverbal_pattern();
            let pattern = format!(
                r"(?i)(?P<tag>{tags})|{custom}(?P<spell><spell>(?P<letters>[^<]*)</spell>)|(?P<open><(?P<lang>vi|en)>)|(?P<close></(?:vi|en)>)|(?P<word>[\p{{L}}\p{{N}}]+(?:['’\-][\p{{L}}\p{{N}}]+)*)|(?P<punct>[.,!?;:…]+)"
            );
            Some(Regex::new(&pattern).map_err(|e| e.to_string())?)
        };
        Ok(Normalizer {
            default_lang: language.unwrap_or(VI),
            language,
            lexicon: lexicon.into_iter().collect(),
            tagger,
            vi_v,
            en_v,
            english: English::new(),
            acronyms,
            acronym_any,
            vi_only_abbreviations,
            all_abbreviations,
            detector: Detector::new(),
            codec,
        })
    }

    // -- evidence for the default language ----------------------------------------------------------------------------------
    fn clear_score(&self, token: &str) -> i64 {
        let low = token.to_lowercase();
        if self.vi_only_abbreviations.contains(&low) {
            return if self.default_lang == VI { 2 } else { 0 };
        }
        if self.all_abbreviations.contains(&low) {
            return 0;
        }
        self.detector.clear_score(&self.english, token)
    }

    fn languages(&self, segs: &[Segment], lows: &[String]) -> Vec<Lang> {
        let n = segs.len();
        if let Some(l) = self.language {
            return vec![l; n];
        }
        let mut known: Vec<Option<usize>> = vec![None; n];
        let mut sentence_of = vec![0usize; n];
        let mut groups: Vec<Vec<usize>> = vec![Vec::new()];
        for (i, seg) in segs.iter().enumerate() {
            sentence_of[i] = groups.len() - 1;
            if seg.0 == "word" {
                if !self.acronym_any.contains(&lows[i]) && !self.lexicon.contains_key(&lows[i]) {
                    groups.last_mut().unwrap().push(i);
                }
            } else if seg.0 == "punct" && sentence_end(segs, i) {
                groups.push(Vec::new());
            }
        }
        for group in &groups {
            if !group.is_empty() {
                let tokens: Vec<&str> = group.iter().map(|&i| segs[i].1.as_str()).collect();
                for (&i, lang) in group
                    .iter()
                    .zip(self.detector.assign(&self.english, &tokens))
                {
                    known[i] = Some(lang);
                }
            }
        }
        let default: usize = if self.default_lang == VI { 0 } else { 1 };
        let mut sure = vec![false; groups.len()];
        let mut score = vec![0i64; groups.len()];
        let neutral: HashSet<usize> = (0..n)
            .filter(|&i| known[i].is_none())
            .map(|i| sentence_of[i])
            .collect();
        if !neutral.is_empty() {
            for (i, seg) in segs.iter().enumerate() {
                let s = sentence_of[i];
                if neutral.contains(&s)
                    && !sure[s]
                    && ((known[i] == Some(default) && seg.0 == "word") || seg.0 == "abbrev")
                {
                    score[s] += self.clear_score(&seg.1);
                    sure[s] = score[s] >= 2;
                }
            }
        }
        let mut resolved: Vec<Lang> = Vec::with_capacity(n);
        let mut previous: Option<usize> = None;
        let mut next_known = 0usize;
        for i in 0..n {
            let lang = if let Some(k) = known[i] {
                k
            } else if sure[sentence_of[i]] {
                default
            } else if let Some(p) = previous {
                p
            } else {
                next_known = next_known.max(i + 1);
                while next_known < n && known[next_known].is_none() {
                    next_known += 1;
                }
                if next_known < n {
                    known[next_known].unwrap_or(default)
                } else {
                    default
                }
            };
            resolved.push(lang_of(lang));
            if segs[i].0 != "punct" {
                previous = Some(lang);
            } else if sentence_end(segs, i) {
                previous = None;
            }
        }
        resolved
    }

    /// The scanner's segments, with each non-verbal tag kept out of its reach as a segment of its own.
    fn segments(&self, text: &str) -> Result<Vec<Segment>, String> {
        static TAGS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let tags = TAGS.get_or_init(|| regex::Regex::new(&nonverbal_pattern()).unwrap());
        let found: Vec<(usize, usize)> =
            tags.find_iter(text).map(|m| (m.start(), m.end())).collect();
        if found.is_empty() {
            return self.tagger.tag_str(text);
        }
        let mut out: Vec<Segment> = Vec::new();
        let (mut byte, mut offset) = (0usize, 0usize);
        for (start, end) in found.into_iter().chain([(text.len(), text.len())]) {
            let before = &text[byte..start];
            for mut seg in self.tagger.tag_str(before)? {
                seg.2 += offset;
                seg.3 += offset;
                out.push(seg);
            }
            offset += before.chars().count();
            if start < end {
                let tag = &text[start..end];
                let next = offset + tag.chars().count();
                out.push(("nonverbal".to_string(), tag.to_string(), offset, next));
                offset = next;
            }
            byte = end;
        }
        Ok(out)
    }

    // -- words ----------------------------------------------------------------------------------------------------------------
    pub fn words(&self, text: &str) -> Result<Vec<Word>, String> {
        let prepared = prepare(text);
        let (prepared, english_letters) = without_language_tags(&prepared);
        let segs = self.segments(&prepared)?;
        let lows: Vec<String> = segs.iter().map(|s| lower(&s.1)).collect();
        let langs = self.languages(&segs, &lows);
        let mut out: Vec<Word> = Vec::with_capacity(segs.len());
        for (i, seg) in segs.iter().enumerate() {
            let lang = langs[i];
            if seg.0 == "nonverbal" {
                out.extend(nonverbal_index(&seg.1).map(|k| tag_word(k, lang)));
            } else if english_letters.contains(&seg.2) && seg.3 == seg.2 + 1 {
                out.push(spell_word(&seg.1, EN));
            } else if seg.0 == "word"
                && !self.acronym_any.contains(&lows[i])
                && !matches!(seg.1.as_str(), "I" | "V" | "X")
            {
                out.push(w(&seg.1, lang));
            } else {
                out.extend(self.segment_words(&segs, &lows, i, lang));
            }
        }
        match self.language {
            Some(fixed) => {
                for word in &mut out {
                    word.lang = fixed;
                }
            }
            None => english_phrases(&mut out),
        }
        Ok(out)
    }

    fn context(&self, segs: &[Segment], i: usize, lang: Lang) -> Ctx<'_> {
        let prev = if i > 0 { segs.get(i - 1) } else { None };
        let nxt = segs.get(i + 1);
        let mut before: Vec<String> = Vec::new();
        if matches!(segs[i].0.as_str(), "number" | "range") {
            let mut j = i as isize - 1;
            let stop = (i as isize - 9).max(-1);
            while j > stop {
                let seg = &segs[j as usize];
                if sentence_end(segs, j as usize) {
                    break;
                }
                if matches!(seg.0.as_str(), "word" | "acronym" | "abbrev") && before.len() < 6 {
                    before.push(seg.1.to_lowercase());
                }
                j -= 1;
            }
        }
        let mut cue = prev.filter(|p| p.0 == "word").map(|p| p.1.to_lowercase());
        if segs[i].0 == "slash"
            && i >= 2
            && prev.is_some_and(|p| {
                p.0 == "punct" && p.1.chars().all(|c| matches!(c, '–' | '—' | '-'))
            })
            && matches!(segs[i - 2].0.as_str(), "slash" | "date")
        {
            cue = Some(if lang == VI { "đến" } else { "until" }.to_string());
        }
        Ctx {
            lang,
            prev: cue,
            nxt: nxt.filter(|n| n.0 == "word").map(|n| n.1.to_lowercase()),
            before,
            english: &self.english,
        }
    }

    fn roman(&self, lang: Lang, text: &str, previous: Option<&str>) -> Option<Vec<Word>> {
        let value = roman_value(text)?;
        if lang == VI {
            if previous.is_some_and(|p| VI_ROMAN_CUES.contains(&p)) {
                return Some(words(&self.vi_v.number_words(&value.to_string(), None), VI));
            }
            return None;
        }
        if text == "I" && !previous.is_some_and(|p| SINGLE_I.contains(&p)) {
            return None;
        }
        let prev = previous?;
        if EN_ROMAN_CUES.contains(&prev) {
            return Some(words(&self.en_v.number_words(&value.to_string()).0, EN));
        }
        if ORDINAL_CUES.contains(&prev) {
            return Some(words(
                &format!("the {}", super::numbers::en_ordinal(u128::from(value))),
                EN,
            ));
        }
        None
    }

    fn segment_words(&self, segs: &[Segment], lows: &[String], i: usize, lang: Lang) -> Vec<Word> {
        let seg = &segs[i];
        if seg.0 == "punct" {
            return Self::punct_words(segs, i, lang);
        }
        if self.lexicon.contains_key(&lows[i]) {
            return vec![w(&seg.1, lang)];
        }
        if lang == VI
            && let Some(special) = self.vietnamese_context(segs, i)
        {
            return special;
        }
        if matches!(seg.0.as_str(), "word" | "acronym") {
            if seg.0 == "word"
                && !self.acronym_any.contains(&lows[i])
                && !matches!(seg.1.as_str(), "I" | "V" | "X")
            {
                return vec![w(&seg.1, lang)];
            }
            let before = if i > 0 && matches!(segs[i - 1].0.as_str(), "word" | "abbrev") {
                Some(segs[i - 1].1.to_lowercase())
            } else {
                None
            };
            if let Some(roman) = self.roman(lang, &seg.1, before.as_deref()) {
                return roman;
            }
            if seg.0 == "word" && !self.acronym_any.contains(&lows[i]) {
                return vec![w(&seg.1, lang)];
            }
            let policy = self.acronyms.get(&lows[i]);
            let len = seg.1.chars().count();
            let readable = len >= 4 || self.english_caps(segs, i);
            let mode: &str = match policy {
                Some((m, _)) => m.as_str(),
                None if readable && self.english.known(&lows[i]) => "word",
                None => "spell",
            };
            return if mode == "word" {
                vec![w(&seg.1, EN)]
            } else {
                vec![Word {
                    text: seg.1.clone(),
                    lang,
                    mode: "spell",
                }]
            };
        }
        if seg.0 == "abbrev" {
            let order: Vec<Lang> = if self.language.is_some() {
                vec![lang]
            } else if lang == VI {
                vec![VI, EN]
            } else {
                vec![EN, VI]
            };
            let key = lows[i].as_str();
            if key == "đc" && i + 1 < segs.len() && segs[i + 1].1 == ":" && lang == VI {
                return words("địa chỉ", lang);
            }
            for code in order {
                let (abbr, only) = if code == VI {
                    (
                        &self.vi_v.abbreviations,
                        Some(&self.vi_v.abbreviations_only),
                    )
                } else {
                    (&self.en_v.abbreviations, None)
                };
                if let Some(expansion) = abbr.get(key) {
                    if code != lang && only.is_some_and(|o| o.contains(key)) {
                        continue;
                    }
                    return words(expansion, code);
                }
            }
            let alpha = seg.1.chars().all(is_alpha) && !seg.1.is_empty();
            return vec![Word {
                text: seg.1.clone(),
                lang,
                mode: if alpha { "word" } else { "spell" },
            }];
        }
        let ctx = self.context(segs, i, lang);
        if lang == VI {
            self.vi_v.verbalize(&seg.0, &seg.1, &ctx)
        } else {
            self.en_v.verbalize(&seg.0, &seg.1, &ctx)
        }
    }

    fn english_neighbour(&self, text: &str) -> bool {
        let low = text.to_lowercase();
        if !(text.is_ascii() && !text.is_empty() && text.chars().all(|c| c.is_ascii_alphabetic()))
            || self.acronyms.contains_key(&low)
        {
            return false;
        }
        if self.detector.function_words.contains(&low) {
            return true;
        }
        low.chars().count() >= 3
            && self.english.known(&low)
            && !vi::is_syllable(&low)
            && !self.detector.vi_words.contains(&low)
    }

    fn english_caps(&self, segs: &[Segment], i: usize) -> bool {
        let low = segs[i].1.to_lowercase();
        if low.chars().count() < 2
            || !low.chars().any(|c| "aeiouy".contains(c))
            || self.acronyms.contains_key(&low)
        {
            return false;
        }
        let near = |f: &dyn Fn(&str) -> bool| {
            [i as isize - 1, i as isize + 1].iter().any(|&j| {
                j >= 0
                    && (j as usize) < segs.len()
                    && matches!(segs[j as usize].0.as_str(), "word" | "acronym")
                    && f(&segs[j as usize].1)
            })
        };
        if self.detector.function_words.contains(&low) {
            return near(&|t| self.english_neighbour(t));
        }
        near(&|t| self.detector.function_words.contains(&t.to_lowercase()))
    }

    fn vietnamese_context(&self, segs: &[Segment], i: usize) -> Option<Vec<Word>> {
        let seg = &segs[i];
        let n = segs.len();
        if matches!(seg.0.as_str(), "word" | "acronym") && is_title(&seg.1) {
            let mut k = i + 1;
            if k < n && segs[k].0 == "punct" && segs[k].1 == "." && segs[k].2 == seg.3 {
                k += 1;
            }
            let target = segs.get(k);
            if let Some(t) = target {
                let gap_ok = t.2 as isize - segs[k - 1].3 as isize <= 1;
                if gap_ok
                    && ((t.0 == "word" && t.1.chars().next().is_some_and(|c| c.is_uppercase()))
                        || (matches!(t.0.as_str(), "word" | "acronym") && is_title(&t.1)))
                {
                    let expansion = TITLES.iter().find(|(k, _)| *k == seg.1).unwrap().1;
                    return Some(words(expansion, VI));
                }
            }
        } else if seg.0 == "symbol"
            && seg.1 == "/"
            && i > 0
            && segs[i - 1].0 == "number"
            && segs[i - 1].3 == seg.2
            && let Some(f) = segs.get(i + 1)
            && f.0 == "word"
            && f.1.chars().next().is_some_and(|c| c.is_uppercase())
            && f.2 > seg.3
        {
            return Some(vec![Word {
                text: ",".into(),
                lang: VI,
                mode: "punct",
            }]);
        }
        None
    }

    fn punct_words(segs: &[Segment], i: usize, lang: Lang) -> Vec<Word> {
        let seg = &segs[i];
        let comma = || {
            vec![Word {
                text: ",".into(),
                lang,
                mode: "punct",
            }]
        };
        if seg.1.chars().all(|c| matches!(c, '–' | '—' | '-')) {
            let before = if i > 0 { segs.get(i - 1) } else { None };
            let after = segs.get(i + 1);
            if let (Some(b), Some(a)) = (before, after)
                && b.0 == a.0
                && RANGE_KINDS.contains(&b.0.as_str())
                && b.3 <= seg.2
                && seg.2 <= b.3 + 1
                && a.2 >= seg.3
                && a.2 <= seg.3 + 1
            {
                return vec![w(if lang == VI { "đến" } else { "to" }, lang)];
            }
            let joined =
                matches!((before, after), (Some(b), Some(a)) if b.3 == seg.2 && a.2 == seg.3);
            return if joined { Vec::new() } else { comma() };
        }
        if seg.1 == "." && i > 0 && i + 1 < segs.len() {
            let (before, after) = (&segs[i - 1], &segs[i + 1]);
            if before.0 == "word"
                && before.1.chars().count() == 1
                && before.3 == seg.2
                && after.0 == "word"
                && after.2 == seg.3
            {
                return Vec::new();
            }
            let title = |s: &Segment| matches!(s.0.as_str(), "word" | "acronym") && is_title(&s.1);
            if title(before) && before.3 == seg.2 && title(after) && after.2 == seg.3 {
                return Vec::new();
            }
        }
        match punct_mark(&seg.1) {
            Some(mark) => vec![Word {
                text: mark.into(),
                lang,
                mode: "punct",
            }],
            None => Vec::new(),
        }
    }

    // -- the text form of a normalisation ------------------------------------------------------------------------------------------
    pub fn serialize(&self, words: &[Word]) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut current = self.default_lang_code();
        for word in words {
            if word.mode == "punct" {
                match out.last_mut() {
                    Some(last) => last.push_str(&word.text),
                    None => out.push(word.text.clone()),
                }
                continue;
            }
            if word.mode == "tag" {
                // A tag has no language: it stays outside `<en>`/`<vi>` changes.
                out.push(format!("[{}]", word.text));
                continue;
            }
            let mut piece = if word.mode == "spell" {
                format!("<spell>{}</spell>", word.text)
            } else {
                word.text.clone()
            };
            if word.lang != current {
                if current != self.default_lang_code()
                    && let Some(last) = out.last_mut()
                {
                    last.push_str(&format!("</{current}>"));
                }
                current = word.lang;
                if current != self.default_lang_code() {
                    piece = format!("<{current}>{piece}");
                }
            }
            out.push(piece);
        }
        if current != self.default_lang_code() && !out.is_empty() {
            let last = out.last_mut().unwrap();
            last.push_str(&format!("</{current}>"));
        }
        out.join(" ")
    }

    fn default_lang_code(&self) -> Lang {
        self.default_lang
    }

    pub fn parse(&self, text: &str) -> Vec<Word> {
        let re = self.codec.as_ref().unwrap();
        let prepared = prepare(text);
        let mut out = Vec::new();
        let mut language = self.default_lang;
        for caps in re.captures_iter(&prepared).flatten() {
            if let Some(tag) = caps.name("tag") {
                out.extend(nonverbal_index(tag.as_str()).map(|k| tag_word(k, language)));
            } else if caps.name("custom").is_some() {
                out.push(w(caps.get(0).unwrap().as_str(), language));
            } else if caps.name("spell").is_some() {
                out.push(spell_word(caps.name("letters").unwrap().as_str(), language));
            } else if caps.name("open").is_some() {
                language = if caps
                    .name("lang")
                    .unwrap()
                    .as_str()
                    .eq_ignore_ascii_case("en")
                {
                    EN
                } else {
                    VI
                };
            } else if caps.name("close").is_some() {
                language = self.default_lang;
            } else if caps.name("word").is_some() {
                out.push(w(caps.get(0).unwrap().as_str(), language));
            } else if let Some(p) = caps.name("punct")
                && let Some(mark) = punct_mark(p.as_str())
            {
                out.push(Word {
                    text: mark.into(),
                    lang: language,
                    mode: "punct",
                });
            }
        }
        if let Some(fixed) = self.language {
            for word in &mut out {
                word.lang = fixed;
            }
        }
        out
    }

    // -- phonemes -----------------------------------------------------------------------------------------------------------------
    pub fn pronounce(&self, words: &[Word]) -> String {
        let mut out: Vec<String> = Vec::with_capacity(words.len());
        let (mut seen_word, mut sentence_start) = (false, true);
        let mut punctuation: Option<&str> = None;
        for (i, word) in words.iter().enumerate() {
            if word.mode == "punct" {
                let mark = if word.text == "," { "," } else { "." };
                match punctuation {
                    None => out.push(mark.to_string()),
                    Some(p) if rank(&word.text) > rank(p) => {
                        if let Some(last) = out.last_mut() {
                            *last = mark.to_string();
                        }
                    }
                    _ => {}
                }
                let current = punctuation.unwrap_or(&word.text);
                punctuation = Some(if rank(&word.text) > rank(current) {
                    &word.text
                } else {
                    current
                });
                sentence_start = matches!(word.text.as_str(), "." | "!" | "?");
                continue;
            }
            punctuation = None;
            if word.mode == "tag" {
                // a sound, not a word: it does not change what follows (sentence start, stress)
                if let Some(t) = NONVERBAL.iter().find(|t| t.0 == word.text) {
                    out.push(t.2.to_string());
                }
                continue;
            }
            let custom = if self.lexicon.is_empty() {
                None
            } else {
                self.lexicon.get(&lower(&word.text))
            };
            let phones: String = if let Some(c) = custom {
                c.clone()
            } else if word.mode == "spell" {
                if word.lang == VI {
                    vi::spell(&word.text)
                } else {
                    self.english.spell(&word.text)
                }
            } else if word.lang == VI {
                vi::read(&word.text)
            } else {
                let neighbour = |j: Option<usize>| -> Option<String> {
                    j.and_then(|j| words.get(j))
                        .filter(|x| x.lang == word.lang && x.mode == "word")
                        .map(|x| lower(&x.text))
                };
                let (previous, following) = (neighbour(i.checked_sub(1)), neighbour(Some(i + 1)));
                let strong = i + 1 == words.len() || words[i + 1].mode == "punct";
                self.english.pronounce(
                    &word.text,
                    previous.as_deref(),
                    following.as_deref(),
                    sentence_start || !seen_word,
                    strong,
                )
            };
            if !phones.is_empty() {
                out.push(phones);
            }
            seen_word = true;
            sentence_start = false;
        }
        join_phones(&out)
    }

    pub fn normalize(&self, text: &str) -> Result<String, String> {
        Ok(self.serialize(&self.words(text)?))
    }

    pub fn phones(&self, text: &str, normalized: bool) -> Result<String, String> {
        if normalized {
            Ok(self.pronounce(&self.parse(text)))
        } else {
            Ok(self.pronounce(&self.words(text)?))
        }
    }
}
