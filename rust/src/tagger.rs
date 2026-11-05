//! Text -> typed segments (mirror of `segment.py`): the same patterns, built the same way, tried in the same order.
use crate::text::{char_class, is_alpha, is_space};
use crate::types::*;
use fancy_regex::Regex;
use std::collections::HashSet;

const PATTERNS: &str = include_str!("../patterns.tsv");
const NUM: &str = r"\d+(?:[.,]\d+)*";
const NOT_LETTER_AFTER: &str = r"(?![^\W\d_])";

struct Scanner {
    re: Regex,
    /// (capture group index, kind) in pattern order
    groups: Vec<(usize, Kind)>,
}

pub struct Tagger {
    scans: [Scanner; 3],
    tags: Regex,
    abbrev_keys: HashSet<String>,
    /// lower-case leading letter run of every abbreviation key: a word equal to one of these goes through the regex
    abbrev_heads: HashSet<String>,
}

fn escape(s: &str) -> String {
    fancy_regex::escape(s).to_string()
}

impl Tagger {
    /// `units` and `abbreviations` are the sorted, de-duplicated lists the Python code passes.
    pub fn new(units: &[String], abbreviations: &[String]) -> Tagger {
        let n = |s: &String| s.chars().count();
        let mut multi: Vec<&String> = units.iter().filter(|u| n(u) > 1).collect();
        multi.sort_by_key(|u| std::cmp::Reverse(n(u)));
        let is_lower = |u: &String| u.chars().all(|c| c.is_lowercase() && !c.is_uppercase());
        let lower: Vec<&String> = units.iter().filter(|u| n(u) == 1 && is_lower(u)).collect();
        let upper: Vec<&String> = units.iter().filter(|u| n(u) == 1 && !is_lower(u)).collect();
        let mut parts: Vec<String> = vec![];
        if !multi.is_empty() {
            parts.push(format!(r"\s?(?:{})", multi.iter().map(|u| escape(u)).collect::<Vec<_>>().join("|")));
        }
        if !lower.is_empty() {
            parts.push(format!(r"\s?(?-i:{})", lower.iter().map(|u| escape(u)).collect::<Vec<_>>().join("|")));
        }
        if !upper.is_empty() {
            parts.push(format!(r"(?-i:{})", upper.iter().map(|u| escape(u)).collect::<Vec<_>>().join("|")));
        }
        let measure = if parts.is_empty() {
            "(?!)".to_string()
        } else {
            format!(r"(?<![\w.,]){NUM}(?:{}){NOT_LETTER_AFTER}", parts.join("|"))
        };
        let mut keys: Vec<&String> = abbreviations.iter().collect();
        keys.sort_by_key(|k| std::cmp::Reverse(n(k)));
        let abbrev = if keys.is_empty() {
            "(?!)".to_string()
        } else {
            format!(r"(?<!\w)(?:{})(?!\w)", keys.iter().map(|k| escape(k)).collect::<Vec<_>>().join("|"))
        };
        let mut classes: Vec<char> = abbreviations
            .iter()
            .filter_map(|k| k.chars().next())
            .map(|c| ['L', 'D', 'O'][char_class(c)])
            .collect();
        classes.sort();
        classes.dedup();
        let abbrev_classes: String = if classes.is_empty() { "L".to_string() } else { classes.into_iter().collect() };

        let mut by_class: [Vec<(String, String)>; 3] = [vec![], vec![], vec![]];
        for (i, line) in PATTERNS.lines().enumerate() {
            let mut it = line.splitn(3, '\t');
            let (kind, starts, pattern) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            let pattern = match pattern {
                "@MEASURE@" => measure.clone(),
                "@ABBREV@" => abbrev.clone(),
                p => p.to_string(),
            };
            let name = format!("{kind}{i}");
            let starts = if starts == "@" { abbrev_classes.as_str() } else { starts };
            for c in starts.chars() {
                let idx = match c {
                    'L' => 0,
                    'D' => 1,
                    _ => 2,
                };
                by_class[idx].push((name.clone(), pattern.clone()));
            }
        }
        let build = |list: &Vec<(String, String)>| -> Scanner {
            let body = list.iter().map(|(name, p)| format!("(?P<{name}>{p})")).collect::<Vec<_>>().join("|");
            let re = Regex::new(&format!("(?i){body}")).expect("tagger pattern");
            let mut groups = vec![];
            for (idx, name) in re.capture_names().enumerate() {
                if let Some(name) = name {
                    let kind_name: String = name.chars().take_while(|c| !c.is_ascii_digit()).collect();
                    groups.push((idx, Kind::from_name(&kind_name).expect("kind")));
                }
            }
            Scanner { re, groups }
        };
        // one alternative per tag name (a backreference would not be case-insensitive here, as it is in Python)
        let alternatives: Vec<String> = ["en", "vi", "spell", "sub", "phoneme"]
            .iter()
            .map(|n| format!(r#"<({n})(?:\s+\w+="[^"]*")*\s*>(.*?)</{n}\s*>"#))
            .collect();
        let tags = Regex::new(&format!("(?is){}", alternatives.join("|"))).expect("tag pattern");
        Tagger {
            scans: [build(&by_class[0]), build(&by_class[1]), build(&by_class[2])],
            tags,
            abbrev_keys: abbreviations.iter().cloned().collect(),
            abbrev_heads: abbreviations
                .iter()
                .map(|k| k.chars().take_while(|c| is_alpha(*c)).collect::<String>().to_lowercase())
                .collect(),
        }
    }

    pub fn tag(&self, text: &str) -> R<Vec<Seg>> {
        let mut out = vec![];
        self.tag_range(text, 0, text.len(), None, &mut out)?;
        Ok(out)
    }

    fn tag_range(&self, text: &str, start: usize, end: usize, lang: Option<Lang>, out: &mut Vec<Seg>) -> R<()> {
        if !text[start..end].contains('<') {
            return self.scan_plain(text, start, end, lang, out);
        }
        let sub = &text[start..end];
        let mut pos = start;
        for caps in self.tags.captures_iter(sub) {
            let caps = caps.map_err(|_| Bail)?;
            let whole = caps.get(0).unwrap();
            let (ms, me) = (start + whole.start(), start + whole.end());
            self.scan_plain(text, pos, ms, lang, out)?;
            // groups come in pairs (name, inner), one pair per alternative
            let which = (0..5).find(|k| caps.get(1 + 2 * k).is_some()).ok_or(Bail)?;
            let name = caps.get(1 + 2 * which).unwrap().as_str().to_lowercase();
            let inner = caps.get(2 + 2 * which).unwrap();
            match name.as_str() {
                "en" => self.tag_range(text, start + inner.start(), start + inner.end(), Some(Lang::En), out)?,
                "vi" => self.tag_range(text, start + inner.start(), start + inner.end(), Some(Lang::Vi), out)?,
                "spell" => out.push(Seg { kind: Kind::Spell, text: inner.as_str().to_string(), start: ms, end: me, lang }),
                _ => return Err(Bail), // <sub> and <phoneme> are left to the Python code
            }
            pos = me;
        }
        self.scan_plain(text, pos, end, lang, out)
    }

    fn scan_plain(&self, text: &str, start: usize, end: usize, lang: Option<Lang>, out: &mut Vec<Seg>) -> R<()> {
        let hay = &text[..end];
        let mut pos = start;
        while pos < end {
            let c = hay[pos..].chars().next().unwrap();
            if c == ' ' || is_space(c) {
                pos += c.len_utf8();
                continue;
            }
            if let Some((kind, end_pos)) = self.fast(hay, pos, c) {
                out.push(Seg { kind, text: hay[pos..end_pos].to_string(), start: pos, end: end_pos, lang });
                pos = end_pos;
                continue;
            }
            let scanner = &self.scans[char_class(c)];
            let found = scanner.re.captures_from_pos(hay, pos).map_err(|_| Bail)?;
            let Some(caps) = found else {
                pos += c.len_utf8();
                continue;
            };
            let m0 = caps.get(0).unwrap();
            if m0.start() != pos {
                pos += c.len_utf8(); // the leftmost match is further on: nothing reads this character
                continue;
            }
            let mut kind = Kind::Word;
            for (idx, k) in &scanner.groups {
                if caps.get(*idx).is_some() {
                    kind = *k;
                    break;
                }
            }
            let mut token = m0.as_str();
            if kind == Kind::Url {
                token = token.trim_end_matches(|ch| matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"' | '\''));
            }
            let span_end = pos + token.len();
            let mut text_out = token.to_string();
            if kind == Kind::Word {
                if self.abbrev_keys.contains(token) {
                    kind = Kind::Abbrev;
                } else if !token.chars().all(is_alpha) {
                    // \w also matches numeric symbols; the allow-list keeps them out, so only apostrophes reach here
                    let letters: String = token.chars().filter(|&ch| is_alpha(ch) || ch == '\'' || ch == '’').collect();
                    if letters != token {
                        text_out = letters;
                        if text_out.is_empty() {
                            pos = span_end;
                            continue;
                        }
                    }
                    kind = word_kind(&text_out);
                } else {
                    kind = if token.chars().count() >= 2 && token.is_ascii() && token.chars().all(|ch| ch.is_ascii_uppercase()) {
                        Kind::Acronym
                    } else {
                        Kind::Word
                    };
                }
            }
            out.push(Seg { kind, text: text_out, start: pos, end: span_end, lang });
            pos = span_end;
        }
        Ok(())
    }
}

impl Tagger {
    /// The common cases without the regex: a plain word, a run of punctuation, a single symbol. Returns None whenever another
    /// pattern could match at this position (then the regex decides), so the result is the one the regex would give.
    fn fast(&self, hay: &str, pos: usize, c: char) -> Option<(Kind, usize)> {
        if is_alpha(c) {
            // a run of letters and digits: with a digit it may be a code
            let mut j = pos;
            let mut chars = hay[pos..].char_indices().peekable();
            while let Some(&(i, d)) = chars.peek() {
                if is_alpha(d) {
                    j = pos + i + d.len_utf8();
                    chars.next();
                } else if d.is_ascii_digit() {
                    return None;
                } else {
                    break;
                }
            }
            let run = &hay[pos..j];
            let lower = run.to_lowercase();
            if lower.starts_with("http") || lower.starts_with("www") || self.abbrev_heads.contains(&lower) {
                return None;
            }
            let next = hay[j..].chars().next();
            if run.chars().count() == 1 && next == Some('.') {
                return None; // Q. P. Đ. before a number
            }
            // an e-mail address: letters, digits and . + - _ up to an @
            let mut k = j;
            for d in hay[j..].chars() {
                if d.is_ascii_alphanumeric() || is_alpha(d) || matches!(d, '_' | '.' | '+' | '-') {
                    k += d.len_utf8();
                } else {
                    break;
                }
            }
            if hay[k..].starts_with('@') {
                return None;
            }
            // apostrophes inside the word: LETTER+ ( ['’] LETTER+ )*
            let mut end = j;
            loop {
                let rest = &hay[end..];
                let apo = if rest.starts_with('\'') { 1 } else if rest.starts_with('’') { 3 } else { 0 };
                if apo == 0 {
                    break;
                }
                let after = &rest[apo..];
                let mut n = 0;
                for d in after.chars() {
                    if is_alpha(d) {
                        n += d.len_utf8();
                    } else {
                        break;
                    }
                }
                if n == 0 || after[..n].chars().any(|d| d.is_ascii_digit()) {
                    break;
                }
                end += apo + n;
            }
            if end != j && hay[end..].chars().next().map_or(false, |d| d.is_ascii_digit()) {
                return None; // letters, an apostrophe, letters and then a digit: leave it to the regex
            }
            let token = &hay[pos..end];
            if self.abbrev_keys.contains(token) {
                return None;
            }
            let kind = if token.chars().count() >= 2 && token.is_ascii() && token.chars().all(|ch| ch.is_ascii_uppercase()) {
                Kind::Acronym
            } else if !token.chars().all(is_alpha) {
                word_kind(token)
            } else {
                Kind::Word
            };
            return Some((kind, end));
        }
        match c {
            ',' | '!' | '?' | ';' | ':' | '…' => {
                let mut end = pos;
                for d in hay[pos..].chars() {
                    if matches!(d, '.' | ',' | '!' | '?' | ';' | ':' | '…') {
                        end += d.len_utf8();
                    } else {
                        break;
                    }
                }
                Some((Kind::Punct, end))
            }
            '.' => {
                // a full stop is also how an e-mail or a decimal can start: only when it ends the run
                let mut end = pos;
                for d in hay[pos..].chars() {
                    if matches!(d, '.' | ',' | '!' | '?' | ';' | ':' | '…') {
                        end += d.len_utf8();
                    } else {
                        break;
                    }
                }
                match hay[end..].chars().next() {
                    None => Some((Kind::Punct, end)),
                    Some(d) if is_space(d) => Some((Kind::Punct, end)),
                    _ => None,
                }
            }
            '"' | '\'' | '“' | '”' | '‘' | '’' | '«' | '»' | ')' | '[' | ']' | '{' | '}' => Some((Kind::Punct, pos + c.len_utf8())),
            '=' | '×' | '÷' | '*' | '/' | '&' | '@' | '#' | '~' | '^' | '<' | '>' | '%' | '°' | '|' | '\\' => {
                Some((Kind::Symbol, pos + c.len_utf8()))
            }
            _ => None,
        }
    }
}

/// `acronym` for a run of capitals ("OTP"), else `word`.
fn word_kind(token: &str) -> Kind {
    let alpha = token.chars().filter(|c| is_alpha(*c)).count();
    let upper = token.chars().any(|c| c.is_ascii_uppercase()) && !token.chars().any(|c| c.is_lowercase());
    if upper && token.is_ascii() && alpha >= 2 {
        Kind::Acronym
    } else {
        Kind::Word
    }
}
