//! What the language detector needs from the English dictionary: is this a word (directly or by one regular suffix).
use std::collections::HashMap;

pub struct Lexicon {
    /// word -> whether its first pronunciation ends in " IY0" (needed by the -ily rule)
    entries: HashMap<String, bool>,
}

const SUFFIXES: [&str; 8] = ["'s", "ing", "ed", "es", "s", "ly", "est", "er"];

fn strip_variant(word: &str) -> &str {
    if word.ends_with(')') {
        if let Some(open) = word.rfind('(') {
            let inner = &word[open + 1..word.len() - 1];
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                return &word[..open];
            }
        }
    }
    word
}

impl Lexicon {
    pub fn load(path: &str) -> Option<Lexicon> {
        let bytes = std::fs::read(path).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let mut entries: HashMap<String, bool> = HashMap::with_capacity(130_000);
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (word, pron) = match line.find(' ') {
                Some(i) => (&line[..i], line[i + 1..].trim()),
                None => (line, ""),
            };
            let word = strip_variant(word);
            // the first pronunciation listed is the one `inflected` looks at
            entries.entry(word.to_string()).or_insert_with(|| pron.ends_with(" IY0"));
        }
        Some(Lexicon { entries })
    }

    pub fn contains(&self, word: &str) -> bool {
        self.entries.contains_key(word)
    }

    pub fn known(&self, word: &str) -> bool {
        self.contains(word) || self.inflected(word)
    }

    fn inflected(&self, word: &str) -> bool {
        let chars: Vec<char> = word.chars().collect();
        let n = chars.len();
        if word.ends_with("ily") && n > 4 {
            let stem: String = chars[..n - 3].iter().collect::<String>() + "y";
            if self.entries.get(&stem) == Some(&true) {
                return true;
            }
        }
        for suffix in SUFFIXES {
            let sl = suffix.chars().count();
            if n > sl + 1 && word.ends_with(suffix) {
                for stem in stems(&chars, suffix, sl) {
                    if stem.chars().count() >= 2 && self.entries.contains_key(&stem) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn stems(word: &[char], suffix: &str, sl: usize) -> Vec<String> {
    let n = word.len();
    let base: Vec<char> = word[..n - sl].to_vec();
    let s = |v: &[char]| v.iter().collect::<String>();
    let mut out = vec![s(&base)];
    if matches!(suffix, "ing" | "ed" | "er" | "est" | "es") {
        out.push(s(&base) + "e");
        if base.len() > 2 && base[base.len() - 1] == base[base.len() - 2] {
            out.push(s(&base[..base.len() - 1]));
        }
    }
    if matches!(suffix, "ed" | "es" | "s") && base.last() == Some(&'i') {
        out.push(s(&base[..base.len() - 1]) + "y");
    }
    if suffix == "ly" && base.last() == Some(&'i') {
        out.push(s(&base[..base.len() - 1]) + "y");
    }
    if suffix == "s" && word.len() >= 3 && s(&word[n - 3..]) == "ies" {
        out.push(s(&word[..n - 3]) + "y");
    }
    out
}
