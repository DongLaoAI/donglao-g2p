//! The second half of the front-end: normalised, language-tagged UTF-8 in, phoneme stream out, by lookup in the binary dictionary.
//!
//! Words it cannot read with certainty (heteronyms, words outside the dictionary, spelled words, digits, explicit phonemes) are left
//! as placeholders `\x01<n>\x02` in the stream and described in `misses`, nine i32 each: kind, lang, start, end, prev_start, prev_end,
//! next_start, next_end, first. Offsets are bytes of the input; prev/next are the neighbouring English words (-1 if none) and
//! `first` is 1 at the start of a sentence. Text it does not scan (characters outside ASCII, Latin letters and the ellipsis) is
//! refused, and the Python code reads it.
use crate::dict::{Dict, Index};

pub const SYLLABLES: i32 = 1;
pub const LANG_MARKS: i32 = 2;
pub const WORD_MARKS: i32 = 4;
pub const MISS_FIELDS: usize = 9;

const LANG_VI: u8 = 0;
const LANG_EN: u8 = 1;
const LANG_SYM: u8 = 2;

const K_WORD: u8 = 0;
const K_PUNCT: u8 = 1;
const K_SPELL: u8 = 2;
const K_PHONEME: u8 = 3;
const K_DIGITS: u8 = 4;

#[derive(Clone, Copy)]
struct Elem {
    kind: u8,
    lang: u8,
    mark: u8,
    s: usize,
    e: usize,
}

pub struct Converted {
    pub stream: Vec<u8>,
    /// `MISS_FIELDS` values per miss
    pub misses: Vec<i32>,
}

fn is_ascii_alpha(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

/// the bytes C's `isspace`-like set that Python's `str.isspace` accepts in ASCII: 9..13 and 0x1c..0x20
fn is_ascii_space(c: u8) -> bool {
    (9..=13).contains(&c) || (0x1c..=0x20).contains(&c)
}

fn is_letter_cp(cp: u32) -> bool {
    ((0xC0..=0x24F).contains(&cp) && cp != 0xD7 && cp != 0xF7) || (0x1E00..=0x1EFF).contains(&cp)
}

/// Decode one non-ASCII character of up to three bytes: `(code point, length)`, None if invalid or longer.
fn decode(t: &[u8], i: usize) -> Option<(u32, usize)> {
    let c = *t.get(i)?;
    let cont = |k: usize| t.get(i + k).filter(|b| **b & 0xC0 == 0x80).map(|b| (*b & 0x3F) as u32);
    if (0xC2..=0xDF).contains(&c) {
        return Some((((c & 0x1F) as u32) << 6 | cont(1)?, 2));
    }
    if (0xE0..=0xEF).contains(&c) {
        return Some((((c & 0x0F) as u32) << 12 | cont(1)? << 6 | cont(2)?, 3));
    }
    None
}

fn starts_ci(t: &[u8], i: usize, lit: &str) -> bool {
    let lit = lit.as_bytes();
    match t.get(i..i + lit.len()) {
        Some(s) => s.iter().zip(lit).all(|(a, b)| a.to_ascii_lowercase() == *b),
        None => false,
    }
}

/// A tag at `t[i] == '<'`: `(length, what)` with what 1 open vi, 2 open en, 3 close, 4 spell, 5 phoneme; None if there is none.
fn match_tag(t: &[u8], i: usize) -> Option<(usize, u8)> {
    let n = t.len();
    if starts_ci(t, i, "<spell>") {
        let mut j = i + 7;
        while j < n && t[j] != b'<' {
            j += 1;
        }
        return if j < n && starts_ci(t, j, "</spell>") { Some((j + 8 - i, 4)) } else { None };
    }
    if starts_ci(t, i, "<phoneme") && i + 8 < n && is_ascii_space(t[i + 8]) {
        let mut j = i + 8;
        while j < n && is_ascii_space(t[j]) {
            j += 1;
        }
        if !starts_ci(t, j, "ph=\"") {
            return None;
        }
        j += 4;
        while j < n && t[j] != b'"' {
            j += 1;
        }
        if j >= n {
            return None;
        }
        j += 1;
        if j < n && is_ascii_space(t[j]) {
            let mut k = j;
            while k < n && is_ascii_space(t[k]) {
                k += 1;
            }
            if starts_ci(t, k, "src=\"user\"") {
                j = k + 10;
            }
        }
        if j >= n || t[j] != b'>' {
            return None;
        }
        j += 1;
        while j < n && t[j] != b'<' {
            j += 1;
        }
        return if j < n && starts_ci(t, j, "</phoneme>") { Some((j + 10 - i, 5)) } else { None };
    }
    if starts_ci(t, i, "<en>") {
        return Some((4, 2));
    }
    if starts_ci(t, i, "<vi>") {
        return Some((4, 1));
    }
    if starts_ci(t, i, "</en>") || starts_ci(t, i, "</vi>") {
        return Some((5, 3));
    }
    None
}

fn letter_at(t: &[u8], j: usize) -> Option<usize> {
    let c = *t.get(j)?;
    if is_ascii_alpha(c) {
        return Some(1);
    }
    if c >= 0x80 {
        if let Some((cp, len)) = decode(t, j) {
            if is_letter_cp(cp) {
                return Some(len);
            }
        }
    }
    None
}

/// End of the word starting at `i`, which is a letter: letters, with an apostrophe between two letters kept inside.
fn scan_word(t: &[u8], i: usize) -> usize {
    let n = t.len();
    let mut j = i;
    loop {
        while let Some(len) = letter_at(t, j) {
            j += len;
        }
        let apo = if j < n && t[j] == b'\'' {
            1
        } else if t.get(j..j + 3) == Some(&[0xE2, 0x80, 0x99]) {
            3
        } else {
            0
        };
        if apo == 0 || j + apo >= n || letter_at(t, j + apo).is_none() {
            return j;
        }
        j += apo;
    }
}

/// The elements of a text, or None when the text has characters this scanner does not handle.
fn scan(t: &[u8], default_lang: u8) -> Option<Vec<Elem>> {
    let n = t.len();
    let mut out: Vec<Elem> = Vec::with_capacity(n / 4 + 4);
    let mut lang = default_lang;
    let mut i = 0;
    while i < n {
        let c = t[i];
        if c < 0x80 {
            if c == b'<' {
                if let Some((len, what)) = match_tag(t, i) {
                    match what {
                        1 => lang = LANG_VI,
                        2 => lang = LANG_EN,
                        3 => lang = default_lang,
                        _ => out.push(Elem { kind: if what == 4 { K_SPELL } else { K_PHONEME }, lang, mark: 0, s: i, e: i + len }),
                    }
                    i += len;
                } else {
                    i += 1;
                }
                continue;
            }
            if is_ascii_alpha(c) {
                let e = scan_word(t, i);
                out.push(Elem { kind: K_WORD, lang, mark: 0, s: i, e });
                i = e;
                continue;
            }
            if c.is_ascii_digit() {
                let mut j = i;
                while j < n && t[j].is_ascii_digit() {
                    j += 1;
                }
                out.push(Elem { kind: K_DIGITS, lang, mark: 0, s: i, e: j });
                i = j;
                continue;
            }
            if !matches!(c, b'.' | b',' | b'!' | b'?' | b';' | b':') {
                i += 1; // blank or a symbol: not read
                continue;
            }
        } else {
            let (cp, len) = decode(t, i)?;
            if is_letter_cp(cp) {
                let e = scan_word(t, i);
                out.push(Elem { kind: K_WORD, lang, mark: 0, s: i, e });
                i = e;
                continue;
            } else if !(len == 3 && cp == 0x2026) {
                return None;
            }
        }
        {
            let (mut j, mut q, mut ex, mut dot) = (i, false, false, false);
            loop {
                match t.get(j) {
                    Some(b'.') => {
                        dot = true;
                        j += 1;
                    }
                    Some(b'?') => {
                        q = true;
                        j += 1;
                    }
                    Some(b'!') => {
                        ex = true;
                        j += 1;
                    }
                    Some(b',') | Some(b';') | Some(b':') => j += 1,
                    _ if t.get(j..j + 3) == Some(&[0xE2, 0x80, 0xA6]) => {
                        dot = true;
                        j += 3;
                    }
                    _ => break,
                }
            }
            let mark = if q { b'?' } else if ex { b'!' } else if dot { b'.' } else { b',' };
            out.push(Elem { kind: K_PUNCT, lang: LANG_SYM, mark, s: i, e: j });
            i = j;
        }
    }
    Some(out)
}

struct Writer {
    buf: Vec<u8>,
    started: bool,
}

impl Writer {
    fn put(&mut self, s: &[u8]) {
        if self.started {
            self.buf.push(b' ');
        }
        self.buf.extend_from_slice(s);
        self.started = true;
    }
}

fn rank(mark: u8) -> u8 {
    match mark {
        b'?' => 3,
        b'!' => 2,
        b'.' => 1,
        _ => 0,
    }
}

/// Lower case for the Vietnamese table: ASCII, Latin-1 letters, A-breve, D-stroke, O-horn, U-horn and the Latin Extended Additional
/// block, as `str.lower()` maps them; anything else is copied (and then simply not found). Writes into `out` and returns the length;
/// None if the word is too long or invalid.
fn lower_utf8(s: &[u8], out: &mut [u8; 256]) -> Option<usize> {
    let mut o = 0;
    let mut i = 0;
    while i < s.len() {
        if o + 4 > out.len() {
            return None;
        }
        let c = s[i];
        if c < 0x80 {
            out[o] = c.to_ascii_lowercase();
            o += 1;
            i += 1;
            continue;
        }
        let (mut cp, len) = decode(s, i)?;
        if (0xC0..=0xDE).contains(&cp) && cp != 0xD7 {
            cp += 32;
        } else if matches!(cp, 0x102 | 0x110 | 0x1A0 | 0x1AF) {
            cp += 1;
        } else if (0x1EA0..=0x1EF8).contains(&cp) && cp % 2 == 0 {
            cp += 1;
        }
        if cp < 0x80 {
            out[o] = cp as u8;
            o += 1;
        } else if cp < 0x800 {
            out[o] = (0xC0 | (cp >> 6)) as u8;
            out[o + 1] = (0x80 | (cp & 0x3F)) as u8;
            o += 2;
        } else {
            out[o] = (0xE0 | (cp >> 12)) as u8;
            out[o + 1] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
            out[o + 2] = (0x80 | (cp & 0x3F)) as u8;
            o += 3;
        }
        i += len;
    }
    Some(o)
}

fn find_word<'a>(d: &'a Dict, t: &[u8], e: &Elem) -> Option<&'a [u8]> {
    let w = &t[e.s..e.e];
    let mut key = [0u8; 256];
    if e.lang == LANG_EN {
        if w.len() > 255 {
            return None;
        }
        let mut o = 0;
        let mut i = 0;
        while i < w.len() {
            if w[i] >= 0x80 {
                if w.get(i..i + 3) == Some(&[0xE2, 0x80, 0x99]) {
                    key[o] = b'\'';
                    o += 1;
                    i += 3;
                    continue;
                }
                return None; // accents are folded by the Python side
            }
            key[o] = w[i].to_ascii_lowercase();
            o += 1;
            i += 1;
        }
        return d.lookup(Index::English, &key[..o]);
    }
    let n = lower_utf8(w, &mut key)?;
    d.lookup(Index::Vietnamese, &key[..n])
}

fn put_record(d: &Dict, w: &mut Writer, rec: &[u8], flags: i32) {
    for &id in rec {
        if d.is_boundary(id) && flags & SYLLABLES == 0 {
            continue;
        }
        if let Some(token) = d.token(id as u32) {
            w.put(token);
        }
    }
}

/// `default_lang` 0 (Vietnamese) or 1 (English). None: the text has to be read by the Python code.
pub fn convert(d: &Dict, t: &[u8], default_lang: u8, flags: i32) -> Option<Converted> {
    if t.len() >= 0x7fff_ffff {
        return None;
    }
    let elems = scan(t, default_lang)?;
    let mut w = Writer { buf: Vec::with_capacity(t.len() * 3), started: false };
    let mut misses: Vec<i32> = Vec::new();
    let (mut prev_kind, mut prev_lang) = (0u8, LANG_SYM); // kind: 0 nothing yet, 1 punctuation, 2 a word
    let (mut seen_word, mut sentence_start) = (false, true);
    let mut pending = 0u8;
    let count = elems.len();
    for k in 0..=count {
        let e = elems.get(k);
        if let Some(e) = e.filter(|e| e.kind == K_PUNCT) {
            sentence_start = matches!(e.mark, b'.' | b'!' | b'?');
            if pending == 0 || rank(e.mark) > rank(pending) {
                pending = e.mark;
            }
            continue;
        }
        if pending != 0 {
            w.put(&[pending]);
            prev_kind = 1;
            prev_lang = LANG_SYM;
            pending = 0;
        }
        let Some(e) = e else { break };
        if prev_kind == 2 && flags & WORD_MARKS != 0 {
            w.put(b"|");
        }
        if flags & LANG_MARKS != 0 && (prev_kind == 0 || prev_lang != e.lang) {
            match e.lang {
                LANG_VI => w.put(b"<vi>"),
                LANG_EN => w.put(b"<en>"),
                _ => {}
            }
        }
        match if e.kind == K_WORD { find_word(d, t, e) } else { None } {
            Some(rec) => put_record(d, &mut w, rec, flags),
            None => {
                let index = misses.len() / MISS_FIELDS;
                let prev = if k > 0 { elems.get(k - 1) } else { None };
                let next = elems.get(k + 1);
                let en_word = |x: Option<&Elem>| x.filter(|x| x.kind == K_WORD && x.lang == LANG_EN).map(|x| (x.s as i32, x.e as i32));
                let (ps, pe) = en_word(prev).unwrap_or((-1, -1));
                let (ns, ne) = en_word(next).unwrap_or((-1, -1));
                misses.extend_from_slice(&[
                    if e.kind == K_WORD { 0 } else { e.kind as i32 },
                    e.lang as i32,
                    e.s as i32,
                    e.e as i32,
                    ps,
                    pe,
                    ns,
                    ne,
                    (sentence_start || !seen_word) as i32,
                ]);
                w.put(format!("\u{1}{index}\u{2}").as_bytes());
            }
        }
        prev_kind = 2;
        prev_lang = e.lang;
        seen_word = true;
        sentence_start = false;
    }
    Some(Converted { stream: w.buf, misses })
}
