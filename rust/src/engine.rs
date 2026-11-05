//! The first half of the front-end (mirror of `G2P._words` + `_serialize` without user lexicon, accent restoration or
//! explicit phonemes): text in, language-tagged normalised text out.
use crate::dict::Dict;
use crate::lexicon::Lexicon;
use crate::lid::Lid;
use crate::numbers::{Style, NORTH, SOUTH};
use crate::tables::Tables;
use crate::tagger::Tagger;
use crate::types::*;
use crate::verbal::Verbal;
use std::collections::{HashMap, HashSet};

pub struct Config {
    pub data_dir: String,
    pub extra_dir: Option<String>,
    pub default_lang: Lang,
    pub south_numbers: bool,
    pub switch_cost: f64,
    /// the binary dictionary of the second half (`convert`); without it only `normalize` works
    pub dict_path: Option<String>,
}

pub struct Engine {
    pub tagger: Tagger,
    pub dict: Option<Dict>,
    lexicon: Lexicon,
    lid: Lid,
    verbal: Verbal,
    acronyms: HashMap<String, String>,
    acronym_any: HashSet<String>,
    default_lang: Lang,
}

fn punct_mark(text: &str) -> Option<&'static str> {
    for m in ["?", "!"] {
        if text.contains(m) {
            return Some(m);
        }
    }
    if text.contains('.') || text.contains('…') {
        return Some(".");
    }
    if text.contains(|c| matches!(c, ',' | ';' | ':')) {
        return Some(",");
    }
    None
}

impl Engine {
    pub fn new(cfg: &Config) -> Result<Engine, String> {
        let tables = Tables::new(&cfg.data_dir, cfg.extra_dir.as_deref());
        let lexicon = Lexicon::load(&format!("{}/en/cmudict.dict", cfg.data_dir)).ok_or("cannot read the English dictionary")?;
        let style: Style = if cfg.south_numbers { SOUTH } else { NORTH };
        let first = |m: HashMap<String, Vec<String>>| -> HashMap<String, String> { m.into_iter().map(|(k, v)| (k, v[0].clone())).collect() };
        let names = |name: &str| -> Vec<String> { tables.rows(name).into_iter().filter(|r| r.len() >= 2).map(|r| r[0].clone()).collect() };
        let vi_abbrev = first(tables.mapping("vi/abbreviations.tsv", true));
        let en_abbrev = first(tables.mapping("en/abbreviations.tsv", true));
        let vi_units = first(tables.mapping("vi/units.tsv", true));
        let en_units: HashMap<String, (String, String)> = tables
            .mapping("en/units.tsv", true)
            .into_iter()
            .map(|(k, v)| {
                let plural = if v.len() > 1 { v[1].clone() } else { v[0].clone() };
                (k, (v[0].clone(), plural))
            })
            .collect();
        let vi_unit_names = names("vi/units.tsv");
        let en_unit_names = names("en/units.tsv");
        let mut units: Vec<String> = vi_unit_names.iter().chain(en_unit_names.iter()).cloned().collect();
        units.sort();
        units.dedup();
        let mut abbreviations: Vec<String> = vi_abbrev.keys().chain(en_abbrev.keys()).cloned().collect();
        abbreviations.sort();
        abbreviations.dedup();
        let function_words: HashSet<String> = tables.rows("en/function_words.tsv").into_iter().map(|r| r[0].to_lowercase()).collect();
        let mut acronyms = HashMap::new();
        let mut acronym_any = HashSet::new();
        for (k, row) in tables.mapping("acronyms.tsv", true) {
            if row.len() > 1 && row[1] == "any" {
                acronym_any.insert(k.clone());
            }
            acronyms.insert(k, row[0].clone());
        }
        let dict = match &cfg.dict_path {
            Some(path) => Some(Dict::open(path)?),
            None => None,
        };
        Ok(Engine {
            tagger: Tagger::new(&units, &abbreviations),
            dict,
            lexicon,
            lid: Lid::new(function_words, cfg.default_lang, cfg.switch_cost),
            verbal: Verbal { style, vi_abbrev, vi_units, vi_unit_names, en_abbrev, en_units, en_unit_names },
            acronyms,
            acronym_any,
            default_lang: cfg.default_lang,
        })
    }

    fn languages(&self, segs: &[Seg]) -> Vec<Lang> {
        let n = segs.len();
        let mut known: Vec<Option<Lang>> = vec![None; n];
        let mut lid_index: Vec<usize> = vec![];
        for (i, s) in segs.iter().enumerate() {
            if s.lang.is_some() {
                known[i] = s.lang;
            } else if s.kind == Kind::Word && !self.acronym_any.contains(&s.text.to_lowercase()) {
                lid_index.push(i);
            }
        }
        let tokens: Vec<&str> = lid_index.iter().map(|&i| segs[i].text.as_str()).collect();
        for (i, lang) in lid_index.iter().zip(self.lid.assign(&tokens, &self.lexicon)) {
            known[*i] = Some(lang);
        }
        let mut resolved: Vec<Lang> = Vec::with_capacity(n);
        for i in 0..n {
            if let Some(l) = known[i] {
                resolved.push(l);
                continue;
            }
            let mut lang = None;
            for j in (0..i).rev() {
                if segs[j].kind == Kind::Punct && segs[j].text.contains(|c| matches!(c, '.' | '!' | '?')) {
                    break;
                }
                if segs[j].kind != Kind::Punct {
                    lang = Some(resolved[j]);
                    break;
                }
            }
            let lang = lang.or_else(|| known[i + 1..].iter().find_map(|k| *k)).unwrap_or(self.default_lang);
            resolved.push(lang);
        }
        resolved
    }

    fn acronym_words(&self, text: &str, lang: Lang) -> Vec<Word> {
        let key = text.to_lowercase();
        let mode_word = match self.acronyms.get(&key) {
            Some(m) => m == "word",
            None => text.chars().count() >= 4 && self.lexicon.known(&key),
        };
        if mode_word {
            vec![Word::new(text, Lang::En)]
        } else {
            vec![Word::spell(text, lang)]
        }
    }

    fn abbreviation_words(&self, text: &str, lang: Lang) -> Vec<Word> {
        let key = text.to_lowercase();
        let tables = [(&self.verbal.vi_abbrev, Lang::Vi), (&self.verbal.en_abbrev, Lang::En)];
        let order: Vec<_> = if lang == Lang::En { tables.iter().rev().collect() } else { tables.iter().collect() };
        for (table, table_lang) in order {
            if let Some(exp) = table.get(&key) {
                return words(exp, *table_lang);
            }
        }
        vec![Word::new(text, lang)]
    }

    fn punct_words(&self, segs: &[Seg], i: usize, lang: Lang) -> Vec<Word> {
        let seg = &segs[i];
        if seg.text.chars().all(|c| matches!(c, '–' | '—' | '-')) {
            let joined = i > 0 && i + 1 < segs.len() && segs[i - 1].end == seg.start && segs[i + 1].start == seg.end;
            return if joined { vec![] } else { vec![Word::punct(",", lang)] };
        }
        match punct_mark(&seg.text) {
            Some(m) => vec![Word::punct(m, lang)],
            None => vec![],
        }
    }

    fn verbalize(&self, segs: &[Seg], langs: &[Lang]) -> R<Vec<Word>> {
        let mut out: Vec<Word> = vec![];
        for (i, seg) in segs.iter().enumerate() {
            let lang = langs[i];
            match seg.kind {
                Kind::Punct => out.extend(self.punct_words(segs, i, lang)),
                Kind::Word => {
                    if self.acronym_any.contains(&seg.text.to_lowercase()) {
                        out.extend(self.acronym_words(&seg.text, lang));
                    } else {
                        out.push(Word::new(seg.text.clone(), lang));
                    }
                }
                Kind::Acronym => out.extend(self.acronym_words(&seg.text, lang)),
                Kind::Abbrev => out.extend(self.abbreviation_words(&seg.text, lang)),
                Kind::Spell => out.push(Word::spell(seg.text.clone(), lang)),
                _ => {
                    let lower = |s: &Seg| if s.kind == Kind::Word { Some(s.text.to_lowercase()) } else { None };
                    let prev = if i > 0 { lower(&segs[i - 1]) } else { None };
                    let nxt = if i + 1 < segs.len() { lower(&segs[i + 1]) } else { None };
                    let ctx = Ctx { lang, prev: prev.as_deref(), nxt: nxt.as_deref() };
                    out.extend(if lang == Lang::Vi {
                        self.verbal.vi_verbalize(seg, &ctx, &self.lexicon)?
                    } else {
                        self.verbal.en_verbalize(seg, &ctx, &self.lexicon)?
                    });
                }
            }
        }
        Ok(out)
    }

    fn serialize(&self, words: &[Word]) -> String {
        let other = if self.default_lang == Lang::Vi { Lang::En } else { Lang::Vi };
        let tag = |l: Lang| if l == Lang::En { "en" } else { "vi" };
        let mut out: Vec<String> = vec![];
        let mut run = self.default_lang;
        for w in words {
            if w.mode == Mode::Punct {
                match out.last_mut() {
                    Some(last) => last.push_str(&w.text),
                    None => out.push(w.text.clone()),
                }
                continue;
            }
            let mut piece = if w.mode == Mode::Spell { format!("<spell>{}</spell>", w.text) } else { w.text.clone() };
            if w.lang != run {
                if run == other {
                    out.last_mut().unwrap().push_str(&format!("</{}>", tag(other)));
                }
                run = w.lang;
                if run == other {
                    piece = format!("<{}>{piece}", tag(other));
                }
            }
            out.push(piece);
        }
        if run == other {
            if let Some(last) = out.last_mut() {
                last.push_str(&format!("</{}>", tag(other)));
            }
        }
        out.join(" ")
    }

    /// `text` must already be NFC and `text::supported`.
    pub fn normalize(&self, text: &str) -> R<String> {
        let segs = self.tagger.tag(text)?;
        let langs = self.languages(&segs);
        let words = self.verbalize(&segs, &langs)?;
        Ok(self.serialize(&words))
    }
}
