//! TSV tables: bundled directory first, an optional extra directory after it (later rows win), as in `tables.py`.
use std::collections::HashMap;
use std::path::PathBuf;

pub struct Tables {
    dirs: Vec<PathBuf>,
}

fn read_tsv(path: &PathBuf) -> Vec<Vec<String>> {
    let Ok(text) = std::fs::read_to_string(path) else { return vec![] };
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| l.split('\t').map(|c| c.trim().to_string()).collect())
        .collect()
}

impl Tables {
    pub fn new(data_dir: &str, extra: Option<&str>) -> Tables {
        let mut dirs = vec![PathBuf::from(data_dir)];
        if let Some(e) = extra {
            dirs.push(PathBuf::from(e));
        }
        Tables { dirs }
    }

    pub fn rows(&self, name: &str) -> Vec<Vec<String>> {
        self.dirs.iter().flat_map(|d| read_tsv(&d.join(name))).collect()
    }

    /// `key -> remaining cells` (keys lower-cased when `lower`), rows with fewer than two cells skipped.
    pub fn mapping(&self, name: &str, lower: bool) -> HashMap<String, Vec<String>> {
        let mut table = HashMap::new();
        for row in self.rows(name) {
            if row.len() >= 2 {
                let key = if lower { row[0].to_lowercase() } else { row[0].clone() };
                table.insert(key, row[1..].to_vec());
            }
        }
        table
    }
}
