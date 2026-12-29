//! The scanner: cuts text into tagged spans (numbers, dates, money, units, urls, words ...).
//!
//! The pattern list is `data/core/segment_patterns.tsv`: one `name<TAB>regex<TAB>class` per line, tried in order. `\w` and `\W` are
//! rewritten to the Unicode classes the patterns mean, so lookbehinds and word edges see the same characters everywhere.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};

use fancy_regex::{Regex, RegexBuilder};
use unicode_general_category::{GeneralCategory as G, get_general_category};

const PATTERNS: &str = include_str!("../../data/core/segment_patterns.tsv");
const NUM: &str = r"\d+(?:[.,]\d+)*";
const NOT_LETTER_AFTER: &str = r"(?![^\W\d_])";
const BACKTRACK_LIMIT: usize = 20_000_000;

// -- Python's str predicates ----------------------------------------------------------------------------------------------
fn is_decimal(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    get_general_category(c) == G::DecimalNumber
}

fn is_alpha(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
    )
}

fn is_alnum(c: char) -> bool {
    is_alpha(c)
        || matches!(
            get_general_category(c),
            G::DecimalNumber | G::LetterNumber | G::OtherNumber
        )
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn is_invisible(c: char) -> bool {
    matches!(c as u32, 0xAD | 0x200B..=0x200F | 0x2028..=0x202F | 0x2060..=0x2064 | 0xFEFF)
}

fn is_cased_upper(c: char) -> Option<bool> {
    match get_general_category(c) {
        G::UppercaseLetter => Some(true),
        G::LowercaseLetter | G::TitlecaseLetter => Some(false),
        _ => None,
    }
}

/// `str.isupper()`: at least one cased character and no lower-case or title-case one.
fn is_upper(s: &str) -> bool {
    let mut any = false;
    for c in s.chars() {
        match is_cased_upper(c) {
            Some(true) => any = true,
            Some(false) => return false,
            None => {}
        }
    }
    any
}

fn char_class(c: char) -> char {
    if is_decimal(c) {
        'D'
    } else if is_alnum(c) {
        'L'
    } else {
        'O'
    }
}

/// Rewrites `\w` and `\W` (Python: letters, digits, numeric symbols and `_`) as explicit Unicode classes.
fn pythonize(pattern: &str) -> String {
    const W: &str = r"\p{L}\p{N}_";
    let mut out = String::with_capacity(pattern.len() + 16);
    let (mut in_class, mut chars) = (0usize, pattern.chars().peekable());
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('w') => out.push_str(&if in_class > 0 {
                    W.to_string()
                } else {
                    format!("[{W}]")
                }),
                Some('W') => out.push_str(&format!("[^{W}]")),
                Some(next) => {
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            },
            '[' => {
                in_class += 1;
                out.push(c);
            }
            ']' if in_class > 0 => {
                in_class -= 1;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn compile(pattern: &str) -> Result<Regex, String> {
    RegexBuilder::new(&format!("(?i){}", pythonize(pattern)))
        .backtrack_limit(BACKTRACK_LIMIT)
        .build()
        .map_err(|e| format!("ValueError: pattern does not compile: {e}"))
}

fn escape(s: &str) -> String {
    fancy_regex::escape(s).into_owned()
}

/// A tagged span: kind, text, and start/end as character offsets (what Python's `Segment` holds).
pub type Segment = (String, String, usize, usize);

pub struct Tagger {
    scans: HashMap<char, (Regex, Vec<(usize, String)>)>,
    custom: Option<Regex>,
    abbrev_keys: HashSet<String>,
    abbrev_heads: HashSet<String>,
}

impl Tagger {
    pub fn new(
        units: Vec<String>,
        abbreviations: Vec<String>,
        lexicon: Vec<String>,
    ) -> Result<Self, String> {
        let mut keys = lexicon;
        keys.sort_by_key(|k| std::cmp::Reverse(k.chars().count()));
        let custom = if keys.is_empty() {
            None
        } else {
            let body = keys.iter().map(|k| escape(k)).collect::<Vec<_>>().join("|");
            Some(compile(&format!(r"(?<!\w)(?:{body})(?!\w)"))?)
        };

        let mut multi: Vec<&String> = units.iter().filter(|u| u.chars().count() > 1).collect();
        multi.sort_by_key(|u| std::cmp::Reverse(u.chars().count()));
        // `u.islower()` / `not u.islower()` exactly as the Python builds them
        let lower: Vec<&String> = units
            .iter()
            .filter(|u| u.chars().count() == 1 && is_lower(u))
            .collect();
        let upper: Vec<&String> = units
            .iter()
            .filter(|u| u.chars().count() == 1 && !is_lower(u))
            .collect();
        let join = |items: &[&String]| {
            items
                .iter()
                .map(|u| escape(u))
                .collect::<Vec<_>>()
                .join("|")
        };
        let mut parts = Vec::new();
        if !multi.is_empty() {
            parts.push(format!(r"\s?(?:{})", join(&multi)));
        }
        if !lower.is_empty() {
            parts.push(format!(r"\s?(?-i:{})", join(&lower)));
        }
        if !upper.is_empty() {
            parts.push(format!(r"(?-i:{})", join(&upper)));
        }
        let measure = if parts.is_empty() {
            "(?!)".to_string()
        } else {
            format!(
                r"(?<![\w.,])(?:[-−](?=\d))?{NUM}(?:{}){NOT_LETTER_AFTER}",
                parts.join("|")
            )
        };
        let multunit = if parts.is_empty() {
            "(?!)".to_string()
        } else {
            format!(
                r"(?<![\w.,])(?!0[xX]){NUM}\s?[x×]\s?{NUM}(?:{}){NOT_LETTER_AFTER}",
                parts.join("|")
            )
        };
        let mut abbrev_sorted: Vec<&String> = abbreviations.iter().collect();
        abbrev_sorted.sort_by_key(|a| std::cmp::Reverse(a.chars().count()));
        let abbrev = if abbrev_sorted.is_empty() {
            "(?!)".to_string()
        } else {
            format!(r"(?<!\w)(?:{})(?!\w)", join(&abbrev_sorted))
        };
        let mut abbrev_classes: Vec<char> = abbreviations
            .iter()
            .filter_map(|k| k.chars().next())
            .map(char_class)
            .collect();
        abbrev_classes.sort_unstable();
        abbrev_classes.dedup();
        if abbrev_classes.is_empty() {
            abbrev_classes.push('L');
        }

        let mut by_class: HashMap<char, Vec<(String, String)>> = HashMap::new();
        for (i, line) in PATTERNS.lines().enumerate() {
            let mut fields = line.splitn(3, '\t');
            let (Some(kind), Some(starts), Some(pattern)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(format!("ValueError: bad pattern line {i}"));
            };
            let pattern = match pattern {
                "@MEASURE@" => measure.clone(),
                "@MULTUNIT@" => multunit.clone(),
                "@ABBREV@" => abbrev.clone(),
                other => other.to_string(),
            };
            let classes: Vec<char> = if starts == "@" {
                abbrev_classes.clone()
            } else {
                starts.chars().collect()
            };
            for class in classes {
                by_class
                    .entry(class)
                    .or_default()
                    .push((kind.to_string(), format!("(?P<g{i}>{pattern})")));
            }
        }
        let mut scans = HashMap::new();
        for (class, pieces) in by_class {
            let regex = compile(
                &pieces
                    .iter()
                    .map(|(_, p)| p.as_str())
                    .collect::<Vec<_>>()
                    .join("|"),
            )?;
            let names: Vec<(usize, String)> = pieces
                .iter()
                .map(|(kind, piece)| {
                    let name = &piece[4..piece.find('>').unwrap_or(4)];
                    let group = regex
                        .capture_names()
                        .position(|n| n == Some(name))
                        .unwrap_or(0);
                    (group, kind.clone())
                })
                .collect();
            scans.insert(class, (regex, names));
        }
        let abbrev_heads = abbreviations
            .iter()
            .filter_map(|k| {
                let head: String = k
                    .chars()
                    .take_while(|c| is_alpha(*c) || (is_alnum(*c) && !is_decimal(*c)))
                    .collect();
                (!head.is_empty()).then(|| head.to_lowercase())
            })
            .collect();
        Ok(Self {
            scans,
            custom,
            abbrev_keys: abbreviations.into_iter().collect(),
            abbrev_heads,
        })
    }

    pub fn tag_str(&self, text: &str) -> Result<Vec<Segment>, String> {
        let ascii = text.is_ascii();
        let starts: Vec<usize> = if ascii {
            Vec::new()
        } else {
            text.char_indices().map(|(i, _)| i).collect()
        };
        let to_char = |byte: usize| -> usize {
            if ascii {
                byte
            } else {
                starts.partition_point(|&s| s < byte)
            }
        };
        let err = |e: fancy_regex::Error| format!("RuntimeError: regex failed: {e}");
        let end = text.len();
        let mut out: Vec<Segment> = Vec::new();
        let mut pos = 0usize;
        // A search from `pos` finds the next match anywhere after it. Remembering where that was (per scanner, `None` for the
        // lexicon) avoids searching the same stretch again at every position, which would make long inputs quadratic.
        let mut next: HashMap<Option<char>, usize> = HashMap::new();
        while pos < end {
            let c = text[pos..].chars().next().unwrap_or(' ');
            let clen = c.len_utf8();
            if c == ' ' {
                pos += 1;
                continue;
            }
            if is_invisible(c) || is_space(c) {
                pos += clen;
                while let Some(n) = text[pos..].chars().next() {
                    if is_invisible(n) || is_space(n) {
                        pos += n.len_utf8();
                    } else {
                        break;
                    }
                }
                continue;
            }
            if let Some(custom) = &self.custom
                && next.get(&None).is_none_or(|&n| n <= pos)
                && let found = custom.find_from_pos(text, pos).map_err(err)?
                && let _ = next.insert(None, found.as_ref().map_or(usize::MAX, |m| m.start()))
                && let Some(m) = found
                && m.start() == pos
            {
                out.push((
                    "lexicon".into(),
                    m.as_str().into(),
                    to_char(pos),
                    to_char(m.end()),
                ));
                pos = m.end();
                continue;
            }
            if let Some((stop, kind)) = super::formula::scan(text, pos) {
                out.push((
                    kind.into(),
                    text[pos..stop].into(),
                    to_char(pos),
                    to_char(stop),
                ));
                pos = stop;
                continue;
            }
            if is_alpha(c) {
                // plain word: letters (with inner apostrophes) that end the text or stand before a space or a plain pause mark
                let mut stop = pos;
                let mut chars = text[pos..].char_indices().peekable();
                while let Some((i, ch)) = chars.next() {
                    if is_alpha(ch) {
                        stop = pos + i + ch.len_utf8();
                    } else if (ch == '\'' || ch == '’')
                        && chars.peek().is_some_and(|&(_, n)| is_alpha(n))
                    {
                        continue;
                    } else {
                        break;
                    }
                }
                if stop < end {
                    let next = text.as_bytes()[stop];
                    // a full stop that ends the text or a word is a plain pause too (`Q.1`, `Đ. 5` and `a.b@c` do not qualify: they continue; two bytes cover every one-letter word)
                    let pause = matches!(next, b' ' | b',' | b'!' | b'?' | b';')
                        || (next == b'.'
                            && stop - pos > 2
                            && (stop + 1 == end || text.as_bytes()[stop + 1] == b' '));
                    if !pause {
                        stop = pos; // something else follows: only the ordered scan can say what this is
                    }
                }
                if stop > pos {
                    let token = &text[pos..stop];
                    // the abbreviation scan starts at the first letter run: "ko" for "ko'x"
                    let first_run = token.split(['\'', '’']).next().unwrap_or(token);
                    let lowered = if token.is_ascii() {
                        first_run.to_ascii_lowercase()
                    } else {
                        first_run.to_lowercase()
                    };
                    if !self.abbrev_heads.contains(lowered.as_str()) {
                        let kind = if token.is_ascii() && token.len() >= 2 && is_upper(token) {
                            "acronym"
                        } else {
                            "word"
                        };
                        out.push((kind.into(), token.into(), to_char(pos), to_char(stop)));
                        pos = stop;
                        continue;
                    }
                }
            }
            let class = char_class(c);
            let Some((regex, names)) = self.scans.get(&class) else {
                pos += clen;
                continue;
            };
            if next.get(&Some(class)).is_some_and(|&n| n > pos) {
                pos += clen;
                continue;
            }
            let found = regex.captures_from_pos(text, pos).map_err(err)?;
            let start = found
                .as_ref()
                .and_then(|caps| caps.get(0))
                .map_or(usize::MAX, |m| m.start());
            next.insert(Some(class), start);
            let Some(caps) = found.filter(|_| start == pos) else {
                pos += clen;
                continue;
            };
            let whole = caps
                .get(0)
                .map(|m| (m.end(), m.as_str()))
                .unwrap_or((pos, ""));
            let kind = names
                .iter()
                .find(|(group, _)| caps.get(*group).is_some())
                .map(|(_, k)| k.as_str())
                .unwrap_or("word");
            let mut token = whole.1.to_string();
            let mut span_end = whole.0;
            if kind == "url" {
                token = token
                    .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '"', '\''])
                    .to_string();
                span_end = pos + token.len();
            }
            let mut kind = kind;
            if kind == "word" {
                if self.abbrev_keys.contains(&token) {
                    kind = "abbrev";
                } else if !token.chars().all(is_alpha) || token.is_empty() {
                    let letters: String = token
                        .chars()
                        .filter(|ch| is_alpha(*ch) || *ch == '\'' || *ch == '’')
                        .collect();
                    if letters != token {
                        token = letters;
                        if token.is_empty() {
                            pos = span_end;
                            continue;
                        }
                    }
                    kind = if is_upper(&token)
                        && token.is_ascii()
                        && token.chars().filter(|ch| is_alpha(*ch)).count() >= 2
                    {
                        "acronym"
                    } else {
                        "word"
                    };
                } else {
                    kind = if is_upper(&token) && token.chars().count() >= 2 && token.is_ascii() {
                        "acronym"
                    } else {
                        "word"
                    };
                }
            }
            out.push((kind.into(), token, to_char(pos), to_char(span_end)));
            pos = span_end;
        }
        Ok(out)
    }
}

/// `str.islower()`: at least one cased character and no upper-case or title-case one.
fn is_lower(s: &str) -> bool {
    let mut any = false;
    for c in s.chars() {
        match get_general_category(c) {
            G::LowercaseLetter => any = true,
            G::UppercaseLetter | G::TitlecaseLetter => return false,
            _ => {}
        }
    }
    any
}
