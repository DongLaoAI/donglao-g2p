//! English: dictionary, ARPAbet to output symbols, letter-to-sound rules, heteronyms and the backend reading of one word.
//! Ports of `en/arpabet.py`, `en/lexicon.py`, `en/lts.py`, `en/heteronyms.py`, `en/weak.py`, `en/backend.py`.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use fancy_regex::Regex;

use super::heteronym_data as hd;
use super::oov::Model;
use super::text::{is_alnum, is_decimal, strip_accents};

const CMUDICT: &str = include_str!("../../data/en/cmudict.dict");
const LTS: &str = include_str!("../../data/en/lts.tsv");
const WEAK: &str = include_str!("../../data/en/weak_forms.tsv");
const OOV_CACHE: &str = include_str!("../../data/en/oov_cache.tsv");

// -- ARPAbet -------------------------------------------------------------------------------------------------------------------
const VOWELS: [&str; 15] = [
    "AA", "AE", "AH", "AO", "AW", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "OY", "UH", "UW",
];

fn is_vowel(sym: &str) -> bool {
    VOWELS.contains(&sym)
}

fn ipa_of(sym: &str) -> Option<&'static str> {
    Some(match sym {
        "AA" => "ɑ",
        "AE" => "æ",
        "AH" => "ʌ",
        "AO" => "ɔ",
        "AW" => "aʊ",
        "AY" => "aɪ",
        "EH" => "ɛ",
        "ER" => "ɝ",
        "EY" => "eɪ",
        "IH" => "ɪ",
        "IY" => "i",
        "OW" => "oʊ",
        "OY" => "ɔɪ",
        "UH" => "ʊ",
        "UW" => "u",
        "B" => "b",
        "CH" => "tʃ",
        "D" => "d",
        "DH" => "ð",
        "F" => "f",
        "G" => "ɡ",
        "HH" => "h",
        "JH" => "dʒ",
        "K" => "k",
        "L" => "l",
        "M" => "m",
        "N" => "n",
        "NG" => "ŋ",
        "P" => "p",
        "R" => "r",
        "S" => "s",
        "SH" => "ʃ",
        "T" => "t",
        "TH" => "θ",
        "V" => "v",
        "W" => "w",
        "Y" => "j",
        "Z" => "z",
        "ZH" => "ʒ",
        _ => return None,
    })
}

fn onset2(a: &str, b: &str) -> bool {
    matches!(
        (a, b),
        ("P", "L")
            | ("P", "R")
            | ("B", "L")
            | ("B", "R")
            | ("T", "R")
            | ("T", "W")
            | ("D", "R")
            | ("D", "W")
            | ("K", "L")
            | ("K", "R")
            | ("K", "W")
            | ("G", "L")
            | ("G", "R")
            | ("G", "W")
            | ("F", "L")
            | ("F", "R")
            | ("TH", "R")
            | ("TH", "W")
            | ("SH", "R")
            | ("S", "P")
            | ("S", "T")
            | ("S", "K")
            | ("S", "M")
            | ("S", "N")
            | ("S", "F")
            | ("S", "L")
            | ("S", "W")
    ) || (b == "Y"
        && [
            "P", "B", "T", "D", "K", "G", "F", "V", "M", "N", "L", "HH", "S", "TH", "Z",
        ]
        .contains(&a))
}

fn onset3(a: &str, b: &str, c: &str) -> bool {
    matches!(
        (a, b, c),
        ("S", "P", "L")
            | ("S", "P", "R")
            | ("S", "P", "Y")
            | ("S", "T", "R")
            | ("S", "T", "Y")
            | ("S", "K", "R")
            | ("S", "K", "W")
            | ("S", "K", "L")
            | ("S", "K", "Y")
    )
}

type Phone = (String, i32);

pub fn parse_pron(pron: &str) -> Vec<Phone> {
    pron.split_whitespace()
        .map(|s| {
            let last = s.chars().last().unwrap();
            if is_decimal(last) {
                (
                    s[..s.len() - last.len_utf8()].to_string(),
                    last.to_digit(10).unwrap_or(0) as i32,
                )
            } else {
                (s.to_string(), -1)
            }
        })
        .collect()
}

fn legal_onset(cluster: &[&str]) -> bool {
    match cluster.len() {
        1 => cluster[0] != "NG",
        2 => onset2(cluster[0], cluster[1]),
        3 => onset3(cluster[0], cluster[1], cluster[2]),
        _ => false,
    }
}

fn split_phones(phones: &[Phone]) -> Vec<&[Phone]> {
    let nuclei: Vec<usize> = phones
        .iter()
        .enumerate()
        .filter(|(_, (p, _))| is_vowel(p))
        .map(|(i, _)| i)
        .collect();
    if nuclei.len() <= 1 {
        return vec![phones];
    }
    let mut starts = vec![0usize];
    for w in nuclei.windows(2) {
        let (left, right) = (w[0], w[1]);
        let cluster: Vec<&str> = phones[left + 1..right]
            .iter()
            .map(|(p, _)| p.as_str())
            .collect();
        let mut take = 0;
        for size in (1..=3.min(cluster.len())).rev() {
            if legal_onset(&cluster[cluster.len() - size..]) {
                take = size;
                break;
            }
        }
        starts.push(right - take);
    }
    starts.push(phones.len());
    starts.windows(2).map(|w| &phones[w[0]..w[1]]).collect()
}

fn ipa(symbol: &str, stress: i32) -> &'static str {
    if symbol == "AH" && stress == 0 {
        return "ə";
    }
    if symbol == "ER" && stress == 0 {
        return "ɚ";
    }
    ipa_of(symbol).unwrap_or("")
}

/// The output symbols of an ARPAbet pronunciation, joined as one word.
pub fn arpabet_word(pron: &str) -> String {
    let phones = parse_pron(pron);
    let split = split_phones(&phones);
    let alone = split.len() == 1;
    let mut out = String::new();
    for syllable in split {
        let stress = syllable
            .iter()
            .find(|(p, _)| is_vowel(p))
            .map(|(_, s)| *s)
            .unwrap_or(0);
        let marked = !alone && (stress == 1 || stress == 2);
        for (p, s) in syllable {
            let symbol = ipa(p, *s);
            let tense = match symbol {
                "i" if !(marked || alone) => "i",
                "i" => "iː",
                "u" => "uː",
                "ɑ" => "ɑː",
                "ɔ" => "ɔː",
                "ɝ" => "ɝː",
                other => other,
            };
            // primary stress sits on the vowel it belongs to (one symbol: `ˈeɪ`); secondary stress is not written
            if marked && stress == 1 && is_vowel(p) {
                out.push('ˈ');
            }
            out.push_str(tense);
        }
    }
    out
}

fn demote_primary(pron: &str) -> String {
    pron.split_whitespace()
        .map(|s| match s.strip_suffix('1') {
            Some(stem) => format!("{stem}2"),
            None => s.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn letter_pron(letter: char) -> Option<&'static str> {
    Some(match letter.to_ascii_lowercase() {
        'a' => "EY1",
        'b' => "B IY1",
        'c' => "S IY1",
        'd' => "D IY1",
        'e' => "IY1",
        'f' => "EH1 F",
        'g' => "JH IY1",
        'h' => "EY1 CH",
        'i' => "AY1",
        'j' => "JH EY1",
        'k' => "K EY1",
        'l' => "EH1 L",
        'm' => "EH1 M",
        'n' => "EH1 N",
        'o' => "OW1",
        'p' => "P IY1",
        'q' => "K Y UW1",
        'r' => "AA1 R",
        's' => "EH1 S",
        't' => "T IY1",
        'u' => "Y UW1",
        'v' => "V IY1",
        'w' => "D AH1 B AH0 L Y UW0",
        'x' => "EH1 K S",
        'y' => "W AY1",
        'z' => "Z IY1",
        _ => return None,
    })
}

// -- lexicon -------------------------------------------------------------------------------------------------------------------
fn short_pieces() -> &'static HashSet<&'static str> {
    static S: OnceLock<HashSet<&'static str>> = OnceLock::new();
    S.get_or_init(|| {
        "a i an as at be by do go he if in is it me my no of on or so to up us we"
            .split(' ')
            .collect()
    })
}

fn us_rules() -> &'static Vec<(Regex, &'static str)> {
    static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    R.get_or_init(|| {
        [
            (r"our", "or"),
            (r"is(?=e$|ed$|es$|ing$|ation$|ations$|er$|ers$)", "iz"),
            (r"ys(?=e$|ed$|es$|ing$)", "yz"),
            (r"(ae|oe)", "e"),
            (r"ll(?=ed$|ing$|er$|ers$|or$)", "l"),
            (r"(?<=[^aeiou])re(?=s?$|d$)", "er"),
            (r"ogue", "og"),
            (r"ence$", "ense"),
        ]
        .into_iter()
        .map(|(p, r)| (Regex::new(p).unwrap(), r))
        .collect()
    })
}

fn us_spellings(word: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (pattern, replacement) in us_rules() {
        let candidate = pattern.replace(word, *replacement).to_string();
        if candidate != word && !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

fn last_symbol(pron: &str) -> String {
    parse_pron(pron)
        .last()
        .map(|(s, _)| s.clone())
        .unwrap_or_default()
}

fn suffix_s(pron: &str) -> &'static str {
    let last = last_symbol(pron);
    if ["S", "Z", "SH", "ZH", "CH", "JH"].contains(&last.as_str()) {
        " IH0 Z"
    } else if ["P", "T", "K", "F", "TH"].contains(&last.as_str()) {
        " S"
    } else {
        " Z"
    }
}

fn suffix_ed(pron: &str) -> &'static str {
    let last = last_symbol(pron);
    if last == "T" || last == "D" {
        " IH0 D"
    } else if ["P", "T", "K", "F", "TH", "S", "SH", "CH"].contains(&last.as_str()) {
        " T"
    } else {
        " D"
    }
}

fn build_suffix(suffix: &str, pron: &str) -> String {
    match suffix {
        "'s" | "es" | "s" => suffix_s(pron).to_string(),
        "ing" => " IH0 NG".into(),
        "ed" => suffix_ed(pron).to_string(),
        "ly" => " L IY0".into(),
        "est" => " IH0 S T".into(),
        _ => " ER0".into(), // "er"
    }
}

const SUFFIXES: [&str; 8] = ["'s", "ing", "ed", "es", "s", "ly", "est", "er"];

fn stems(word: &str, suffix: &str) -> Vec<String> {
    let chars: Vec<char> = word.chars().collect();
    let base: String = chars[..chars.len() - suffix.chars().count()]
        .iter()
        .collect();
    let mut out = vec![base.clone()];
    if ["ing", "ed", "er", "est", "es"].contains(&suffix) {
        out.push(format!("{base}e"));
        let b: Vec<char> = base.chars().collect();
        if b.len() > 2 && b[b.len() - 1] == b[b.len() - 2] {
            out.push(b[..b.len() - 1].iter().collect());
        }
    }
    if ["ed", "es", "s"].contains(&suffix) && base.ends_with('i') {
        out.push(format!("{}y", &base[..base.len() - 1]));
    }
    if suffix == "ly" && base.ends_with('i') {
        out.push(format!("{}y", &base[..base.len() - 1]));
    }
    if suffix == "s" && word.ends_with("ies") {
        out.push(format!("{}y", &word[..word.len() - 3]));
    }
    out
}

pub struct Lexicon {
    pub entries: HashMap<String, String>,
    segments: Mutex<HashMap<String, Option<String>>>,
}

impl Lexicon {
    pub fn load() -> Lexicon {
        let variant = Regex::new(r"\(\d+\)$").unwrap();
        let mut entries: HashMap<String, String> = HashMap::with_capacity(140_000);
        for line in CMUDICT.lines() {
            let line = line.split('#').next().unwrap().trim();
            if line.is_empty() {
                continue;
            }
            let (word, pron) = line.split_once(' ').unwrap_or((line, ""));
            let word = variant.replace(word, "").to_string();
            let pron = pron.trim();
            match entries.get_mut(&word) {
                Some(existing) => {
                    existing.push('|');
                    existing.push_str(pron);
                }
                None => {
                    entries.insert(word, pron.to_string());
                }
            }
        }
        Lexicon {
            entries,
            segments: Mutex::new(HashMap::new()),
        }
    }

    pub fn variants(&self, word: &str) -> Vec<&str> {
        self.entries
            .get(word)
            .map(|j| j.split('|').collect())
            .unwrap_or_default()
    }

    fn first(&self, word: &str) -> Option<&str> {
        self.entries.get(word).map(|j| j.split('|').next().unwrap())
    }

    /// `(ARPAbet, source)` for a word the dictionary covers directly or by one regular suffix.
    pub fn lookup(&self, word: &str, variant: usize) -> Option<String> {
        if let Some(joined) = self.entries.get(word)
            && !joined.is_empty()
        {
            let prons: Vec<&str> = joined.split('|').collect();
            return Some(prons[variant.min(prons.len() - 1)].to_string());
        }
        self.inflected(word)
    }

    pub fn lookup_us(&self, word: &str) -> Option<String> {
        for candidate in us_spellings(word) {
            if let Some(found) = self.lookup(&candidate, 0) {
                return Some(found);
            }
        }
        None
    }

    pub fn inflected(&self, word: &str) -> Option<String> {
        let len = word.chars().count();
        if word.ends_with("ily") && len > 4 {
            let stem = format!("{}y", &word[..word.len() - 3]);
            if let Some(first) = self.first(&stem)
                && let Some(head) = first.strip_suffix(" IY0")
            {
                return Some(format!("{head} AH0 L IY0"));
            }
        }
        for suffix in SUFFIXES {
            if len > suffix.chars().count() + 1 && word.ends_with(suffix) {
                for stem in stems(word, suffix) {
                    if let Some(first) = self.first(&stem)
                        && stem.chars().count() >= 2
                    {
                        return Some(format!("{first}{}", build_suffix(suffix, first)));
                    }
                }
            }
        }
        None
    }

    pub fn known(&self, word: &str) -> bool {
        self.entries.contains_key(word) || self.inflected(word).is_some()
    }

    pub fn segment(&self, word: &str) -> Option<String> {
        if let Some(found) = self.segments.lock().unwrap().get(word) {
            return found.clone();
        }
        let result = self.segment_uncached(word);
        let mut cache = self.segments.lock().unwrap();
        if cache.len() >= 20_000 {
            cache.clear();
        }
        cache.insert(word.to_string(), result.clone());
        result
    }

    fn segment_uncached(&self, word: &str) -> Option<String> {
        let chars: Vec<char> = word.chars().collect();
        let n = chars.len();
        let mut best: Vec<Option<(i64, i64, Vec<usize>)>> = vec![None; n + 1];
        best[0] = Some((0, 0, vec![]));
        for i in 0..n {
            let Some((pieces, neg_squares, lengths)) = best[i].clone() else {
                continue;
            };
            for j in (i + 1)..=n {
                let piece: String = chars[i..j].iter().collect();
                if !self.entries.contains_key(&piece)
                    || (j - i < 3 && !short_pieces().contains(piece.as_str()))
                {
                    continue;
                }
                let cand = (pieces + 1, neg_squares - ((j - i) * (j - i)) as i64);
                if cand.0 <= 3
                    && best[j]
                        .as_ref()
                        .is_none_or(|b| (cand.0, cand.1) < (b.0, b.1))
                {
                    let mut l = lengths.clone();
                    l.push(j - i);
                    best[j] = Some((cand.0, cand.1, l));
                }
            }
        }
        let (pieces, _, lengths) = best[n].clone()?;
        if pieces < 2 {
            return None;
        }
        let mut parts = Vec::new();
        let mut pos = 0;
        for (index, length) in lengths.iter().enumerate() {
            let piece: String = chars[pos..pos + length].iter().collect();
            let pron = self.first(&piece).unwrap().to_string();
            parts.push(if index == 0 {
                pron
            } else {
                demote_primary(&pron)
            });
            pos += length;
        }
        Some(parts.join(" "))
    }
}

// -- letter-to-sound rules ------------------------------------------------------------------------------------------------------
const WINDOWS: [(usize, usize); 11] = [
    (2, 3),
    (1, 3),
    (2, 2),
    (1, 2),
    (2, 1),
    (1, 1),
    (0, 3),
    (0, 2),
    (0, 1),
    (1, 0),
    (0, 0),
];
const KEEP: [&str; 11] = [
    "IH", "IY", "ER", "OW", "UW", "AW", "AY", "EY", "OY", "AA", "AO",
];
const PENULT: [&str; 15] = [
    "tion", "sion", "tions", "sions", "ic", "ics", "ical", "ically", "ian", "ians", "ial", "ious",
    "eous", "ient", "iar",
];
const ANTEPENULT: [&str; 11] = [
    "ity", "ities", "ify", "ogy", "ology", "graphy", "ular", "etry", "omy", "ography", "ability",
];
const FINAL: [&str; 7] = ["ee", "eer", "ese", "oon", "ade", "ette", "esque"];

pub struct Rules {
    table: HashMap<(char, String, String), Vec<String>>,
}

impl Rules {
    pub fn load() -> Rules {
        let mut table = HashMap::new();
        for line in LTS.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            if cells.len() != 4 {
                continue;
            }
            let letter = cells[1].chars().next().unwrap();
            let phones: Vec<String> = if cells[3] == "-" {
                vec![]
            } else {
                cells[3].split(' ').map(str::to_string).collect()
            };
            table.insert(
                (letter, format!("{}|{}", cells[0], cells[2]), String::new()),
                phones,
            );
        }
        Rules { table }
    }

    fn chunks(&self, word: &str) -> Vec<Vec<String>> {
        let padded: Vec<char> = format!("^^{word}$$$").chars().collect();
        let letters: Vec<char> = word.chars().collect();
        let mut out = Vec::new();
        for (i, letter) in letters.iter().enumerate() {
            let p = i + 2;
            let mut chunk = None;
            for (left, right) in WINDOWS {
                let l: String = padded[p - left..p].iter().collect();
                let r: String = padded[p + 1..(p + 1 + right).min(padded.len())]
                    .iter()
                    .collect();
                if let Some(c) = self
                    .table
                    .get(&(*letter, format!("{l}|{r}"), String::new()))
                {
                    chunk = Some(c.clone());
                    break;
                }
            }
            out.push(chunk.unwrap_or_default());
        }
        out
    }

    pub fn arpabet(&self, word: &str) -> String {
        let phones: Vec<String> = self.chunks(word).into_iter().flatten().collect();
        stress(word, &phones).join(" ")
    }
}

fn main_vowel(word: &str, count: usize) -> usize {
    if count <= 2 {
        return 0;
    }
    if PENULT.iter().any(|s| word.ends_with(s)) {
        return count - 2;
    }
    if ANTEPENULT.iter().any(|s| word.ends_with(s)) {
        return count - 3;
    }
    if FINAL.iter().any(|s| word.ends_with(s)) {
        return count - 1;
    }
    match count {
        3 => 0,
        4 => 1,
        _ => 2,
    }
}

fn stress(word: &str, phones: &[String]) -> Vec<String> {
    let nuclei: Vec<usize> = phones
        .iter()
        .enumerate()
        .filter(|(_, p)| is_vowel(p))
        .map(|(i, _)| i)
        .collect();
    if nuclei.is_empty() {
        return phones.to_vec();
    }
    let main = nuclei[main_vowel(word, nuclei.len()).min(nuclei.len() - 1)];
    let mut out = phones.to_vec();
    for i in nuclei {
        out[i] = if i == main {
            format!("{}1", phones[i])
        } else {
            format!(
                "{}0",
                if KEEP.contains(&phones[i].as_str()) {
                    phones[i].as_str()
                } else {
                    "AH"
                }
            )
        };
    }
    out
}

// -- heteronyms -----------------------------------------------------------------------------------------------------------------
fn has(list: &[&str], w: Option<&str>) -> bool {
    w.is_some_and(|w| list.contains(&w))
}

pub fn is_heteronym(word: &str) -> bool {
    hd::NOUN_VERB.iter().any(|e| e.0 == word)
        || matches!(
            word,
            "live"
                | "lives"
                | "close"
                | "read"
                | "lead"
                | "wound"
                | "tear"
                | "bass"
                | "bow"
                | "sow"
                | "minute"
                | "polish"
                | "resume"
                | "invalid"
                | "content"
                | "contents"
        )
}

pub fn choose(word: &str, prev: Option<&str>, nxt: Option<&str>, first: bool, cap: bool) -> usize {
    match word {
        "live" => {
            if has(hd::VERB_PREV, prev) {
                1
            } else if has(hd::LIVE_ADJ_PREV, prev) || has(hd::LIVE_ADJ_NEXT, nxt) {
                0
            } else {
                1
            }
        }
        "lives" => {
            if has(hd::LIFE_VERB_PREV, prev) {
                0
            } else {
                1
            }
        }
        "close" => {
            if has(hd::VERB_PREV, prev) || has(hd::CLOSE_VERB_NEXT, nxt) {
                1
            } else {
                0
            }
        }
        "read" => {
            if has(hd::PAST_PREV, prev) || has(hd::PAST_NEXT, nxt) {
                0
            } else {
                1
            }
        }
        "lead" => {
            if has(hd::LEAD_METAL_NEXT, nxt) {
                0
            } else {
                1
            }
        }
        "wound" => {
            if has(hd::WOUND_WIND_NEXT, nxt) {
                0
            } else {
                1
            }
        }
        "tear" => {
            if has(hd::TEAR_NOUN_PREV, prev) && !has(hd::TEAR_VERB_NEXT, nxt) {
                1
            } else {
                0
            }
        }
        "bass" => {
            if has(hd::BASS_FISH_NEXT, nxt) || has(hd::BASS_FISH_PREV, prev) {
                0
            } else {
                1
            }
        }
        "bow" => {
            if has(hd::BOW_RIBBON_NEXT, nxt) || has(hd::BOW_RIBBON_PREV, prev) {
                1
            } else {
                0
            }
        }
        "sow" => 1,
        "minute" => {
            if has(hd::MINUTE_TINY_NEXT, nxt) {
                1
            } else {
                0
            }
        }
        "polish" => {
            if (cap && !first) || has(hd::POLISH_NEXT, nxt) {
                1
            } else {
                0
            }
        }
        "resume" => {
            if has(hd::RESUME_CV_PREV, prev) {
                2
            } else {
                0
            }
        }
        "invalid" => 2,
        "content" | "contents" => {
            if has(hd::BE, prev) {
                1
            } else {
                0
            }
        }
        _ => {
            let Some(e) = hd::NOUN_VERB.iter().find(|e| e.0 == word) else {
                return 0;
            };
            let (noun, verb, default_noun, opening_noun) = (e.1, e.2, e.3, e.4);
            if has(hd::VERB_PREV, prev) {
                verb
            } else if has(hd::NOUN_PREV, prev) || (if first { opening_noun } else { default_noun })
            {
                noun
            } else {
                verb
            }
        }
    }
}

// -- backend --------------------------------------------------------------------------------------------------------------------
const DIGITS: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];

pub struct English {
    pub dictionary: Lexicon,
    weak: HashMap<String, String>,
    rules: OnceLock<Rules>,
    model: OnceLock<Option<Model>>,
    shipped: OnceLock<HashMap<String, String>>,
    predicted: Mutex<HashMap<String, Option<String>>>,
}

fn pieces_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[A-Z]+(?![a-z])|[A-Z]?[a-z]+").unwrap())
}

fn camel_trigger() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[a-z][A-Z]").unwrap())
}

impl English {
    pub fn new() -> English {
        let mut weak = HashMap::new();
        for line in WEAK.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let cells: Vec<&str> = line.split('\t').collect();
            if cells.len() >= 2 {
                weak.insert(cells[0].to_lowercase(), cells[1].to_string());
            }
        }
        English {
            dictionary: Lexicon::load(),
            weak,
            rules: OnceLock::new(),
            model: OnceLock::new(),
            shipped: OnceLock::new(),
            predicted: Mutex::new(HashMap::new()),
        }
    }

    pub fn known(&self, text: &str) -> bool {
        self.dictionary.known(text)
    }

    pub fn segmentable(&self, text: &str) -> bool {
        self.dictionary.segment(text).is_some()
    }

    fn model(&self) -> Option<&Model> {
        self.model.get_or_init(Model::load).as_ref()
    }

    fn rules(&self) -> &Rules {
        self.rules.get_or_init(Rules::load)
    }

    fn shipped(&self) -> &HashMap<String, String> {
        self.shipped.get_or_init(|| {
            let mut m = HashMap::new();
            for (i, line) in OOV_CACHE.lines().enumerate() {
                if i == 0 {
                    continue;
                }
                if let Some((w, p)) = line.split_once('\t')
                    && !p.is_empty()
                {
                    m.insert(w.to_string(), p.to_string());
                }
            }
            m
        })
    }

    pub fn context_free(&self, text: &str) -> bool {
        let low = strip_accents(text).replace(['’', '‘'], "'");
        !(is_heteronym(&low) || is_heteronym(&low.replace('\'', "")))
    }

    pub fn pronounce(
        &self,
        text: &str,
        previous: Option<&str>,
        following: Option<&str>,
        first: bool,
        strong: bool,
    ) -> String {
        let low = strip_accents(text).replace(['’', '‘'], "'");
        if is_heteronym(&low) || is_heteronym(&low.replace('\'', "")) {
            return self.read(text, &low, previous, following, first, strong);
        }
        self.read(text, &low, None, None, false, strong)
    }

    fn read(
        &self,
        text: &str,
        low: &str,
        previous: Option<&str>,
        following: Option<&str>,
        first: bool,
        strong: bool,
    ) -> String {
        let cap = text.chars().next().is_some_and(|c| c.is_uppercase());
        let mut pron = self.lookup(low, previous, following, first, cap);
        if pron.is_none() && low.contains('\'') {
            pron = self.lookup(&low.replace('\'', ""), previous, following, first, cap);
        }
        if pron.is_none() {
            if let Some(camel) = self.camel(text, strong) {
                return camel;
            }
            pron = self.guess(low);
        }
        let Some(pron) = pron else {
            return self.spell(text);
        };
        if !strong && let Some(w) = self.weak.get(low) {
            return w.clone();
        }
        arpabet_word(&pron)
    }

    fn read_cached(&self, text: &str, strong: bool) -> String {
        let low = strip_accents(text).replace(['’', '‘'], "'");
        self.read(text, &low, None, None, false, strong)
    }

    fn camel(&self, text: &str, strong: bool) -> Option<String> {
        if !camel_trigger().is_match(text).unwrap_or(false)
            || !text.is_ascii()
            || !text.chars().all(|c| c.is_ascii_alphabetic())
        {
            return None;
        }
        let pieces: Vec<String> = pieces_re()
            .find_iter(text)
            .filter_map(|m| m.ok())
            .map(|m| m.as_str().to_string())
            .collect();
        if pieces.len() < 2 || pieces.concat() != text {
            return None;
        }
        let mut out = Vec::new();
        for (index, piece) in pieces.iter().enumerate() {
            if piece.chars().all(|c| c.is_ascii_uppercase()) {
                out.push(self.spell(piece));
            } else {
                out.push(self.read_cached(piece, strong || index + 1 < pieces.len()));
            }
        }
        Some(
            out.into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    fn pronounceable(word: &str) -> bool {
        word.is_ascii()
            && !word.is_empty()
            && word.chars().all(|c| c.is_ascii_alphabetic())
            && word.len() > 2
            && word.chars().any(|c| "aeiou".contains(c))
    }

    fn guess(&self, low: &str) -> Option<String> {
        let word = low.replace('\'', "");
        if !Self::pronounceable(&word) {
            return None;
        }
        if let Some(found) = self.predicted.lock().unwrap().get(&word) {
            return found.clone();
        }
        let mut result = None;
        let mut decided = false;
        if let Some(model) = self.model() {
            if let Some(p) = self.shipped().get(&word) {
                return Some(p.clone());
            }
            if let Some(phones) = model.predict(&word)
                && phones
                    .iter()
                    .any(|p| p.chars().last().is_some_and(is_decimal))
            {
                result = Some(phones.join(" "));
                decided = true;
            }
            if decided {
                let mut cache = self.predicted.lock().unwrap();
                if cache.len() >= 200_000 {
                    cache.clear();
                }
                cache.insert(word, result.clone());
                return result;
            }
        }
        let arp = self.rules().arpabet(&word);
        if arp.is_empty() { None } else { Some(arp) }
    }

    fn lookup(
        &self,
        text: &str,
        previous: Option<&str>,
        following: Option<&str>,
        first: bool,
        capitalized: bool,
    ) -> Option<String> {
        let variants = self.dictionary.variants(text);
        if variants.len() > 1 && is_heteronym(text) {
            let index = choose(text, previous, following, first, capitalized);
            return Some(variants[index.min(variants.len() - 1)].to_string());
        }
        self.dictionary
            .lookup(text, 0)
            .or_else(|| self.dictionary.lookup_us(text))
            .or_else(|| self.dictionary.segment(text))
    }

    pub fn spell(&self, text: &str) -> String {
        text.chars()
            .filter(|c| is_alnum(*c))
            .map(|c| self.read_letter(c))
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn read_letter(&self, letter: char) -> String {
        let pron = if is_decimal(letter) {
            letter
                .to_digit(10)
                .and_then(|d| self.dictionary.lookup(DIGITS[d as usize], 0))
        } else if letter.is_ascii() {
            letter_pron(letter).map(str::to_string)
        } else {
            None
        };
        pron.map(|p| arpabet_word(&p)).unwrap_or_default()
    }
}

impl Default for English {
    fn default() -> Self {
        English::new()
    }
}
