//! Bundled tables (`*.tsv`), read the way `core/tables.py` does: tab-separated, `#` comments, cells stripped; `mapping` keys lower-cased,
//! a later row replacing an earlier one with the same key.

use std::collections::HashMap;

pub fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| l.split('\t').map(|c| c.trim().to_string()).collect())
        .collect()
}

pub fn mapping(text: &str) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    for row in rows(text) {
        if row.len() >= 2 {
            out.insert(row[0].to_lowercase(), row[1..].to_vec());
        }
    }
    out
}

pub const VI_ABBREVIATIONS: &str = include_str!("../../data/vi/abbreviations.tsv");
pub const VI_UNITS: &str = include_str!("../../data/vi/units.tsv");
pub const VI_LID_WORDS: &str = include_str!("../../data/vi/lid_words.tsv");
pub const EN_ABBREVIATIONS: &str = include_str!("../../data/en/abbreviations.tsv");
pub const EN_UNITS: &str = include_str!("../../data/en/units.tsv");
pub const EN_FUNCTION_WORDS: &str = include_str!("../../data/en/function_words.tsv");
pub const EN_PHRASES: &str = include_str!("../../data/en/phrases.tsv");
pub const ACRONYMS: &str = include_str!("../../data/core/acronyms.tsv");
