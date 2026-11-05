//! Vietnamese syllable validity and toneless-run splitting (mirror of the checks in `vi/syllable.py`; the sounds are not needed
//! here, only whether a spelling is a syllable).
use crate::orth;
use std::collections::HashMap;
use std::sync::OnceLock;

const ONSETS: [&str; 27] = [
    "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g", "h", "k", "l", "m", "n", "p", "r",
    "s", "t", "v", "x",
];
const CODAS: [&str; 9] = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

#[derive(Clone, Copy, PartialEq)]
enum Codas {
    Any,
    Open,
    Closed,
}

#[derive(Clone, Copy)]
struct Rime {
    glide: bool,
    offglide: bool,
    codas: Codas,
}

fn rimes() -> &'static (HashMap<&'static str, Rime>, HashMap<&'static str, Rime>) {
    static T: OnceLock<(HashMap<&'static str, Rime>, HashMap<&'static str, Rime>)> = OnceLock::new();
    T.get_or_init(|| {
        use Codas::*;
        let r = |g: bool, o: bool, c: Codas| Rime { glide: g, offglide: o, codas: c };
        let mut strict = HashMap::new();
        // (glide, off-glide, codas) per vowel run; the nucleus itself does not matter for validity
        for (k, v) in [
            ("a", r(false, false, Any)), ("ă", r(false, false, Closed)), ("â", r(false, false, Closed)), ("e", r(false, false, Any)),
            ("ê", r(false, false, Any)), ("i", r(false, false, Any)), ("y", r(false, false, Any)), ("o", r(false, false, Any)),
            ("ô", r(false, false, Any)), ("ơ", r(false, false, Any)), ("u", r(false, false, Any)), ("ư", r(false, false, Any)),
            ("oo", r(false, false, Closed)),
            ("ai", r(false, true, Open)), ("ay", r(false, true, Open)), ("ao", r(false, true, Open)), ("au", r(false, true, Open)),
            ("âu", r(false, true, Open)), ("ây", r(false, true, Open)), ("eo", r(false, true, Open)), ("êu", r(false, true, Open)),
            ("iu", r(false, true, Open)), ("oi", r(false, true, Open)), ("ôi", r(false, true, Open)), ("ơi", r(false, true, Open)),
            ("ui", r(false, true, Open)), ("ưi", r(false, true, Open)), ("ưu", r(false, true, Open)),
            ("ia", r(false, false, Open)), ("iê", r(false, false, Closed)), ("yê", r(false, false, Closed)),
            ("ua", r(false, false, Open)), ("uô", r(false, false, Closed)), ("ưa", r(false, false, Open)), ("ươ", r(false, false, Closed)),
            ("iêu", r(false, true, Open)), ("yêu", r(false, true, Open)), ("uôi", r(false, true, Open)),
            ("ươi", r(false, true, Open)), ("ươu", r(false, true, Open)),
            ("oa", r(true, false, Any)), ("oă", r(true, false, Closed)), ("oe", r(true, false, Any)), ("uê", r(true, false, Any)),
            ("uy", r(true, false, Any)), ("uâ", r(true, false, Closed)), ("uơ", r(true, false, Any)),
            ("uyê", r(true, false, Closed)), ("uya", r(true, false, Open)),
            ("oai", r(true, true, Open)), ("oay", r(true, true, Open)), ("oao", r(true, true, Open)),
            ("oeo", r(true, true, Open)), ("uây", r(true, true, Open)), ("uêu", r(true, true, Open)),
            ("uyu", r(true, true, Open)),
        ] {
            strict.insert(k, v);
        }
        let mut lenient = HashMap::new();
        for (k, v) in [
            ("ie", r(false, false, Closed)), ("ye", r(false, false, Closed)), ("uo", r(false, false, Closed)),
            ("ieu", r(false, true, Open)), ("yeu", r(false, true, Open)), ("uoi", r(false, true, Open)),
            ("uye", r(true, false, Closed)), ("uu", r(false, true, Open)),
        ] {
            lenient.insert(k, v);
        }
        (strict, lenient)
    })
}

const PALATAL_OK: [&str; 7] = ["a", "ê", "i", "y", "oa", "uê", "uy"];
const VELAR_BAD: [&str; 7] = ["i", "y", "ê", "uê", "uy", "uyê", "uye"];

/// Coda spelling of a parsed syllable, or None if `base` is not a syllable.
fn parse(base: &str) -> Option<&'static str> {
    if base.is_empty() || !base.chars().all(|c| c.is_alphabetic()) {
        return None;
    }
    let mut onset = ONSETS.iter().copied().find(|o| base.starts_with(o)).unwrap_or("");
    let mut rest: String = base[onset.len()..].to_string();
    if onset == "gi" {
        let first = rest.chars().next();
        match first {
            None => rest = format!("i{rest}"),
            Some(c) if !orth::is_vowel(c) => rest = format!("i{rest}"),
            Some('ê') if rest.chars().count() > 1 => rest = format!("i{rest}"),
            _ => {}
        }
    } else if onset.is_empty() && !base.chars().next().map_or(false, orth::is_vowel) {
        return None;
    }
    if onset == "gi" {
        onset = "gi";
    }
    let rest_chars: Vec<char> = rest.chars().collect();
    let mut n = 0;
    while n < rest_chars.len() && orth::is_vowel(rest_chars[n]) {
        n += 1;
    }
    let run: String = rest_chars[..n].iter().collect();
    let coda: String = rest_chars[n..].iter().collect();
    if run.is_empty() {
        return None;
    }
    let coda_static = CODAS.iter().copied().find(|c| *c == coda)?;
    let (strict, lenient) = rimes();
    let entry = strict.get(run.as_str()).or_else(|| lenient.get(run.as_str())).copied()?;
    if onset == "qu" && entry.glide {
        return None;
    }
    if (entry.codas == Codas::Open && !coda.is_empty()) || (entry.codas == Codas::Closed && coda.is_empty()) {
        return None;
    }
    if entry.offglide && !coda.is_empty() {
        return None;
    }
    let first_run = run.chars().next().unwrap();
    let front = "iyeê".contains(first_run);
    if matches!(onset, "k" | "gh" | "ngh") && !front {
        return None;
    }
    if matches!(onset, "c" | "g" | "ng") && front {
        return None;
    }
    if coda == "ch" || coda == "nh" {
        let ok = PALATAL_OK.contains(&run.as_str()) || run == "e";
        if !ok {
            return None;
        }
    } else if (coda == "c" || coda == "ng") && VELAR_BAD.contains(&run.as_str()) {
        return None;
    }
    Some(coda_static)
}

/// Could this token be one Vietnamese syllable (accent-free spellings included)?
pub fn is_syllable(word: &str) -> bool {
    let (base, tone) = orth::split_tone(word);
    match parse(&base) {
        None => false,
        Some(coda) => !(tone != 1 && matches!(coda, "c" | "ch" | "p" | "t") && tone != 3 && tone != 6),
    }
}

/// Cut an accent-free run into syllables: fewest, then fewest vowel-initial after the first, then longest first.
pub fn split_syllables(word: &str) -> Option<Vec<String>> {
    let text: Vec<char> = orth::strip_accents(word).chars().collect();
    let n = text.len();
    type Cost = (usize, usize, Vec<i64>);
    let mut best: Vec<Option<(Cost, Vec<usize>)>> = vec![None; n + 1];
    best[0] = Some(((0, 0, vec![]), vec![]));
    for i in 0..n {
        let Some(((count, vowel_initial, neg), lengths)) = best[i].clone() else { continue };
        for j in (i + 1)..=(n.min(i + 7)) {
            let piece: String = text[i..j].iter().collect();
            if !is_syllable(&piece) {
                continue;
            }
            let inner_vowel = (i > 0 && orth::is_vowel(text[i])) as usize;
            let mut neg2 = neg.clone();
            neg2.push(i as i64 - j as i64);
            let cost: Cost = (count + 1, vowel_initial + inner_vowel, neg2);
            let better = match &best[j] {
                None => true,
                Some((old, _)) => cost < *old,
            };
            if better {
                let mut l2 = lengths.clone();
                l2.push(j - i);
                best[j] = Some((cost, l2));
            }
        }
    }
    let (_, lengths) = best[n].clone()?;
    let mut out = vec![];
    let mut pos = 0;
    for l in lengths {
        out.push(text[pos..pos + l].iter().collect());
        pos += l;
    }
    Some(out)
}
