//! Vietnamese syllable rules and pronunciation: ports of `vi/orthography.py`, `vi/syllable.py`, `vi/backend.py`.

use std::collections::HashMap;
use std::sync::OnceLock;

use unicode_normalization::UnicodeNormalization;

use super::numbers::VI_ONES;
use super::text::{all_alpha, clean, is_alnum, is_decimal, strip_accents};

const FREQ: &str = include_str!("../../data/vi/syllable_freq.tsv");
const LETTERS: &str = include_str!("../../data/vi/letters.tsv");

pub const VOWELS: &str = "aăâeêioôơuưy";
const VN_ONLY: &str = "ăâêôơưđ";
const ORTH_ONSETS: [&str; 27] = [
    "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g",
    "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
];
const ORTH_CODAS: [&str; 9] = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
const FRONT: &str = "iyeê";
const STOP_CODAS: [&str; 4] = ["c", "ch", "p", "t"];
const TONES: [&str; 6] = ["0", "2", "1", "3", "4", "5"];

fn tone_mark(c: char) -> Option<usize> {
    match c {
        '\u{0300}' => Some(2),
        '\u{0301}' => Some(3),
        '\u{0309}' => Some(4),
        '\u{0303}' => Some(5),
        '\u{0323}' => Some(6),
        _ => None,
    }
}

/// `(letters without the tone mark, tone number)`.
pub fn split_tone(word: &str) -> (String, usize) {
    let mut tone = 1;
    let mut letters = String::new();
    for ch in clean(word).nfd() {
        if let Some(t) = tone_mark(ch) {
            tone = t;
        } else {
            letters.push(ch);
        }
    }
    (letters.nfc().collect(), tone)
}

pub fn has_vn_marks(word: &str) -> bool {
    let word = clean(word);
    if word.chars().any(|c| VN_ONLY.contains(c)) {
        return true;
    }
    word.nfd().any(|c| tone_mark(c).is_some())
}

pub fn respell(word: &str) -> String {
    let low: Vec<char> = clean(word).replace('z', "d").chars().collect();
    let mut low = low;
    let accentless = |c: char| strip_accents(&c.to_string());
    if low.len() > 2
        && low[low.len() - 1] == 'k'
        && "aeiouy".contains(&accentless(low[low.len() - 2]))
    {
        let n = low.len();
        low[n - 1] = 'c';
    }
    if low.len() > 2 && low[0] == 'k' && "aou".contains(&accentless(low[1])) {
        low[0] = 'c';
    }
    if low.len() > 3 && low[..3] == ['n', 'g', 'h'] && "aou".contains(&accentless(low[3])) {
        low.remove(2);
    }
    low.into_iter().collect()
}

// -- rimes ------------------------------------------------------------------------------------------------------------------
#[derive(Clone, Copy)]
struct Rime {
    glide: &'static str,
    nucleus: &'static str,
    offglide: &'static str,
    codas: &'static str, // "open" | "closed" | "any"
}

const fn r(
    glide: &'static str,
    nucleus: &'static str,
    offglide: &'static str,
    codas: &'static str,
) -> Rime {
    Rime {
        glide,
        nucleus,
        offglide,
        codas,
    }
}

fn rimes() -> &'static HashMap<&'static str, Rime> {
    static M: OnceLock<HashMap<&'static str, Rime>> = OnceLock::new();
    M.get_or_init(|| {
        HashMap::from([
            ("a", r("", "aː", "", "any")),
            ("ă", r("", "a", "", "closed")),
            ("â", r("", "ə", "", "closed")),
            ("e", r("", "ɛ", "", "any")),
            ("ê", r("", "e", "", "any")),
            ("i", r("", "i", "", "any")),
            ("y", r("", "i", "", "any")),
            ("o", r("", "ɔ", "", "any")),
            ("ô", r("", "o", "", "any")),
            ("ơ", r("", "əː", "", "any")),
            ("u", r("", "u", "", "any")),
            ("ư", r("", "ɯ", "", "any")),
            ("oo", r("", "ɔ", "", "closed")),
            ("ai", r("", "aː", "j", "open")),
            ("ay", r("", "a", "j", "open")),
            ("ao", r("", "aː", "w", "open")),
            ("au", r("", "a", "w", "open")),
            ("âu", r("", "ə", "w", "open")),
            ("ây", r("", "ə", "j", "open")),
            ("eo", r("", "ɛ", "w", "open")),
            ("êu", r("", "e", "w", "open")),
            ("iu", r("", "i", "w", "open")),
            ("oi", r("", "ɔ", "j", "open")),
            ("ôi", r("", "o", "j", "open")),
            ("ơi", r("", "əː", "j", "open")),
            ("ui", r("", "u", "j", "open")),
            ("ưi", r("", "ɯ", "j", "open")),
            ("ưu", r("", "ɯ", "w", "open")),
            ("ia", r("", "iə", "", "open")),
            ("iê", r("", "iə", "", "closed")),
            ("yê", r("", "iə", "", "closed")),
            ("ua", r("", "uə", "", "open")),
            ("uô", r("", "uə", "", "closed")),
            ("ưa", r("", "ɯə", "", "open")),
            ("ươ", r("", "ɯə", "", "closed")),
            ("iêu", r("", "iə", "w", "open")),
            ("yêu", r("", "iə", "w", "open")),
            ("uôi", r("", "uə", "j", "open")),
            ("ươi", r("", "ɯə", "j", "open")),
            ("ươu", r("", "ɯə", "w", "open")),
            ("oa", r("w", "aː", "", "any")),
            ("oă", r("w", "a", "", "closed")),
            ("oe", r("w", "ɛ", "", "any")),
            ("uê", r("w", "e", "", "any")),
            ("uy", r("w", "i", "", "any")),
            ("uâ", r("w", "ə", "", "closed")),
            ("uơ", r("w", "əː", "", "any")),
            ("uyê", r("w", "iə", "", "closed")),
            ("uya", r("w", "iə", "", "open")),
            ("oai", r("w", "aː", "j", "open")),
            ("oay", r("w", "a", "j", "open")),
            ("oao", r("w", "aː", "w", "open")),
            ("oeo", r("w", "ɛ", "w", "open")),
            ("uây", r("w", "ə", "j", "open")),
            ("uêu", r("w", "e", "w", "open")),
            ("uyu", r("w", "i", "w", "open")),
        ])
    })
}

fn lenient_rimes() -> &'static HashMap<&'static str, Rime> {
    static M: OnceLock<HashMap<&'static str, Rime>> = OnceLock::new();
    M.get_or_init(|| {
        HashMap::from([
            ("ie", r("", "iə", "", "closed")),
            ("ye", r("", "iə", "", "closed")),
            ("uo", r("", "uə", "", "closed")),
            ("ieu", r("", "iə", "w", "open")),
            ("yeu", r("", "iə", "w", "open")),
            ("uoi", r("", "uə", "j", "open")),
            ("uye", r("w", "iə", "", "closed")),
            ("uu", r("", "ɯ", "w", "open")),
        ])
    })
}

const PALATAL_OK: [&str; 7] = ["a", "ê", "i", "y", "oa", "uê", "uy"];
const VELAR_BAD: [&str; 7] = ["i", "y", "ê", "uê", "uy", "uyê", "uye"];

#[derive(Clone, Debug)]
pub struct Parsed {
    pub onset: &'static str,
    pub glide: &'static str,
    pub nucleus: &'static str,
    pub offglide: &'static str,
    pub coda: String,
}

fn is_vowel(c: char) -> bool {
    VOWELS.contains(c)
}

fn split_onset(base: &str) -> Option<(&'static str, String)> {
    let onset = ORTH_ONSETS
        .iter()
        .find(|o| base.starts_with(**o))
        .copied()
        .unwrap_or("");
    let mut rest: String = base[onset.len()..].to_string();
    if onset == "gi" {
        let first = rest.chars().next();
        if first.is_none_or(|c| !is_vowel(c)) || (first == Some('ê') && rest.chars().count() > 1) {
            rest = format!("i{rest}");
        }
    }
    if onset.is_empty() && base.chars().next().is_some_and(|c| !is_vowel(c)) {
        return None;
    }
    Some((onset, rest))
}

pub fn parse(base: &str, lenient: bool) -> Option<Parsed> {
    if !all_alpha(base) {
        return None;
    }
    let (onset, rest) = split_onset(base)?;
    let chars: Vec<char> = rest.chars().collect();
    let n = chars.iter().take_while(|c| is_vowel(**c)).count();
    let run: String = chars[..n].iter().collect();
    let coda: String = chars[n..].iter().collect();
    if run.is_empty() || !ORTH_CODAS.contains(&coda.as_str()) {
        return None;
    }
    let mut entry = rimes().get(run.as_str()).copied();
    if entry.is_none() && lenient {
        entry = lenient_rimes().get(run.as_str()).copied();
    } else if lenient && run == "ua" && (coda == "n" || coda == "t") && onset != "qu" {
        entry = Some(r("w", "ə", "", "closed")); // accent-free tuan, luat, huan: tuân, luật, huân
    }
    let entry = entry?;
    let Rime {
        glide,
        mut nucleus,
        offglide,
        codas,
    } = entry;
    if onset == "qu" && !glide.is_empty() {
        return None;
    }
    if (codas == "open" && !coda.is_empty()) || (codas == "closed" && coda.is_empty()) {
        return None;
    }
    if !offglide.is_empty() && !coda.is_empty() {
        return None;
    }
    let first = run.chars().next().unwrap();
    if ["k", "gh", "ngh"].contains(&onset) && !FRONT.contains(first) {
        return None;
    }
    if ["c", "g", "ng"].contains(&onset) && FRONT.contains(first) {
        return None;
    }
    if coda == "ch" || coda == "nh" {
        let key = if PALATAL_OK.contains(&run.as_str()) {
            Some(run.as_str())
        } else if lenient && run == "e" {
            Some("e")
        } else {
            None
        };
        let key = key?;
        if run == "a" || run == "oa" {
            nucleus = "ɛ";
        } else if key == "e" {
            nucleus = "e";
        }
    } else if (coda == "c" || coda == "ng") && VELAR_BAD.contains(&run.as_str()) {
        return None;
    }
    Some(Parsed {
        onset,
        glide,
        nucleus,
        offglide,
        coda,
    })
}

pub fn is_syllable(word: &str) -> bool {
    let (base, tone) = split_tone(word);
    let Some(parsed) = parse(&base, true) else {
        return false;
    };
    // A syllable closed by a stop takes only two of the tones (and may be written without one).
    matches!(tone, 1 | 3 | 6) || !STOP_CODAS.contains(&parsed.coda.as_str())
}

fn onset_phones(onset: &str) -> &'static [&'static str] {
    match onset {
        "" => &[],
        "b" => &["ɓ"],
        "c" | "k" => &["k"],
        "ch" | "tr" => &["c"],
        "d" | "gi" | "r" => &["z"],
        "đ" => &["ɗ"],
        "g" | "gh" => &["ɣ"],
        "h" => &["h"],
        "kh" => &["x"],
        "l" => &["l"],
        "m" => &["m"],
        "n" => &["n"],
        "ng" | "ngh" => &["ŋ"],
        "nh" => &["ɲ"],
        "p" => &["p"],
        "ph" => &["f"],
        "qu" => &["k", "w"],
        "s" | "x" => &["s"],
        "t" => &["t"],
        "th" => &["tʰ"],
        "v" => &["v"],
        _ => &[],
    }
}

fn coda_phone(coda: &str) -> &'static str {
    match coda {
        "c" => "k",
        "ch" => "c",
        "m" => "m",
        "n" => "n",
        "ng" => "ŋ",
        "nh" => "ɲ",
        "p" => "p",
        "t" => "t",
        _ => "",
    }
}

pub fn phonemize(word: &str, glottal_onset: bool) -> Option<Vec<String>> {
    let (base, mut tone) = split_tone(word);
    let parsed = parse(&base, true)?;
    if tone == 1 && STOP_CODAS.contains(&parsed.coda.as_str()) {
        tone = 3;
    }
    let mut out: Vec<String> = onset_phones(parsed.onset)
        .iter()
        .map(|s| s.to_string())
        .collect();
    if glottal_onset && out.is_empty() && parsed.glide.is_empty() {
        out.push("ʔ".into());
    }
    if !parsed.glide.is_empty() {
        out.push(parsed.glide.into());
    }
    let mut nucleus = parsed.nucleus.to_string();
    if nucleus == "əː" && parsed.offglide != "j" {
        nucleus = if out.is_empty() {
            "ɤː".into()
        } else {
            "ɤ".into()
        };
    }
    out.push(nucleus);
    if !parsed.offglide.is_empty() {
        out.push(parsed.offglide.into());
    } else if !parsed.coda.is_empty() {
        out.push(coda_phone(&parsed.coda).into());
    }
    if tone != 1 {
        out.push(TONES[tone - 1].into()); // the level tone (ngang) is not written
    }
    Some(out)
}

// -- splitting a run of syllables ---------------------------------------------------------------------------------------------
fn costs() -> &'static (HashMap<String, f64>, f64) {
    static M: OnceLock<(HashMap<String, f64>, f64)> = OnceLock::new();
    M.get_or_init(|| {
        let mut counts: HashMap<String, i64> = HashMap::new();
        for line in FREQ.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('\t') {
                counts.insert(k.to_string(), v.trim().parse().unwrap_or(0));
            }
        }
        let total: i64 = counts.values().sum::<i64>().max(1);
        let map = counts
            .into_iter()
            .map(|(k, v)| (k, -((v as f64) / (total as f64)).ln()))
            .collect();
        (map, -(0.5 / total as f64).ln())
    })
}

pub fn split_syllables(word: &str) -> Option<Vec<String>> {
    let text: Vec<char> = strip_accents(word).chars().collect();
    let n = text.len();
    let (cost, unseen) = costs();
    let mut best: Vec<Option<(f64, Vec<usize>)>> = vec![None; n + 1];
    best[0] = Some((0.0, vec![]));
    for i in 0..n {
        let Some((spent, lengths)) = best[i].clone() else {
            continue;
        };
        for j in (i + 1)..=n.min(i + 7) {
            let piece: String = text[i..j].iter().collect();
            if !is_syllable(&piece) {
                continue;
            }
            let step = cost.get(&piece).copied().unwrap_or(*unseen)
                + if i > 0 && is_vowel(text[i]) { 3.0 } else { 0.0 };
            let total = spent + step;
            let better = match &best[j] {
                None => true,
                Some((b, bl)) => {
                    total < *b - 1e-9
                        || ((total - *b).abs() <= 1e-9 && lengths.len() + 1 < bl.len())
                }
            };
            if better {
                let mut l = lengths.clone();
                l.push(j - i);
                best[j] = Some((total, l));
            }
        }
    }
    let (_, lengths) = best[n].clone()?;
    let mut out = Vec::new();
    let mut pos = 0;
    for len in lengths {
        out.push(text[pos..pos + len].iter().collect());
        pos += len;
    }
    Some(out)
}

// -- backend --------------------------------------------------------------------------------------------------------------------
fn letters() -> &'static HashMap<String, String> {
    static M: OnceLock<HashMap<String, String>> = OnceLock::new();
    M.get_or_init(|| {
        LETTERS
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .filter_map(|l| {
                let cells: Vec<&str> = l.split('\t').map(str::trim).collect();
                (cells.len() >= 2).then(|| (cells[0].to_lowercase(), cells[1].to_string()))
            })
            .collect()
    })
}

pub fn spell_letter(letter: char) -> Option<String> {
    if is_decimal(letter) {
        return letter.to_digit(10).map(|d| VI_ONES[d as usize].to_string());
    }
    letters()
        .get(&letter.to_lowercase().collect::<String>())
        .cloned()
}

fn read_letter(letter: char) -> String {
    let name = spell_letter(letter).unwrap_or_default();
    name.split_whitespace()
        .filter_map(|part| phonemize(part, false).map(|p| p.concat()))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn spell(text: &str) -> String {
    text.chars()
        .filter(|c| is_alnum(*c))
        .map(read_letter)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_run(text: &str) -> Option<String> {
    let pieces = split_syllables(text)?;
    if pieces.is_empty()
        || strip_accents(text).chars().count()
            != pieces.iter().map(|p| p.chars().count()).sum::<usize>()
    {
        return None;
    }
    let written: Vec<char> = clean(text).chars().collect();
    let mut out = Vec::new();
    let mut pos = 0;
    for piece in &pieces {
        let len = piece.chars().count();
        let part: String = written.iter().skip(pos).take(len).collect();
        pos += len;
        let phones = phonemize(&part, false).or_else(|| phonemize(piece, false))?;
        out.push(phones.concat());
    }
    Some(out.join(" "))
}

/// The phonemes of one Vietnamese token (`xin0`, `thôngbáo` -> two words, or its letters spelled).
pub fn read(text: &str) -> String {
    if let Some(phones) = phonemize(text, false)
        && !phones.is_empty()
    {
        return phones.concat();
    }
    for candidate in [text.to_string(), respell(text)] {
        if let Some(read) = read_run(&candidate)
            && !read.is_empty()
        {
            return read;
        }
    }
    spell(text)
}
