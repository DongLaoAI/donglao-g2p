//! Language of each word (mirror of `lid.py`): evidence per word, then the cheapest path with a price per switch.
use crate::lexicon::Lexicon;
use crate::orth;
use crate::syllable::is_syllable;
use crate::types::Lang;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

const TIE_BIAS: f64 = 0.05;

#[derive(Clone, Copy)]
struct Scored {
    vi: f64,
    en: f64,
    signal: bool,
    definite_vi: bool,
    multi: bool,
}

pub struct Lid {
    function_words: HashSet<String>,
    default_lang: Lang,
    switch_cost: f64,
    cache: Mutex<HashMap<String, Scored>>,
}

impl Lid {
    pub fn new(function_words: HashSet<String>, default_lang: Lang, switch_cost: f64) -> Lid {
        Lid { function_words, default_lang, switch_cost, cache: Mutex::new(HashMap::new()) }
    }

    fn evidence(&self, token: &str, lex: &Lexicon) -> (f64, f64, bool) {
        let low = orth::clean(token);
        if low.chars().count() == 1 {
            return (1.0, 1.0, false);
        }
        let folded = orth::strip_accents(&low);
        let syllable = is_syllable(&low);
        let known = lex.known(&folded);
        if orth::has_vn_marks(&low) {
            if syllable {
                return (0.0, 8.0, false);
            }
            return if known { (5.0, 0.5, true) } else { (1.0, 5.0, false) };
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

    fn score(&self, token: &str, lex: &Lexicon) -> Scored {
        let (vi, en, signal) = self.evidence(token, lex);
        let (vi_b, en_b) = if self.default_lang == Lang::Vi { (vi, en + TIE_BIAS) } else { (vi + TIE_BIAS, en) };
        Scored { vi: vi_b, en: en_b, signal, definite_vi: vi <= 0.3 && en >= 3.5, multi: orth::clean(token).chars().count() > 1 }
    }

    pub fn assign(&self, tokens: &[&str], lex: &Lexicon) -> Vec<Lang> {
        let n = tokens.len();
        if n == 0 {
            return vec![];
        }
        let rows: Vec<Scored> = {
            let mut cache = self.cache.lock().unwrap();
            tokens
                .iter()
                .map(|t| match cache.get(*t) {
                    Some(s) => *s,
                    None => {
                        let s = self.score(t, lex);
                        if cache.len() < 1_000_000 {
                            cache.insert((*t).to_string(), s);
                        }
                        s
                    }
                })
                .collect()
        };
        let (mut counted, mut signal_count, mut definite_vi) = (0usize, 0usize, 0usize);
        for r in &rows {
            if r.multi {
                counted += 1;
                signal_count += r.signal as usize;
                definite_vi += r.definite_vi as usize;
            }
        }
        let english_default = definite_vi == 0 && counted > 0 && (signal_count as f64 / counted as f64) >= 0.7;
        let mut start = if self.default_lang == Lang::Vi { [0.0, 0.5] } else { [0.5, 0.0] };
        if english_default {
            start = [1.5, 0.0];
        }
        let gap: Vec<f64> = rows.iter().map(|r| r.vi - r.en).collect();
        let max_gap = gap.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let min_gap = gap.iter().cloned().fold(f64::INFINITY, f64::min);
        let sum_gap: f64 = gap.iter().fold(0.0, |a, g| a + g);
        if max_gap <= 0.0 && start[0] <= start[1] && (start[0] < start[1] || min_gap < 0.0) {
            return vec![Lang::Vi; n];
        }
        if min_gap >= 0.0 && start[1] - start[0] < sum_gap && self.switch_cost > (start[1] - start[0]).max(0.0) {
            return vec![Lang::En; n];
        }
        let mut score = [start[0] + rows[0].vi, start[1] + rows[0].en];
        let mut back: Vec<[usize; 2]> = Vec::with_capacity(n);
        for r in rows.iter().skip(1) {
            let (vi_stay, vi_switch) = (score[0], score[1] + self.switch_cost);
            let (en_stay, en_switch) = (score[1], score[0] + self.switch_cost);
            back.push([if vi_stay <= vi_switch { 0 } else { 1 }, if en_stay <= en_switch { 1 } else { 0 }]);
            score = [vi_stay.min(vi_switch) + r.vi, en_stay.min(en_switch) + r.en];
        }
        let mut state = if score[0] <= score[1] { 0 } else { 1 };
        let mut path = vec![state];
        for ptr in back.iter().rev() {
            state = ptr[state];
            path.push(state);
        }
        path.iter().rev().map(|s| if *s == 0 { Lang::Vi } else { Lang::En }).collect()
    }
}
