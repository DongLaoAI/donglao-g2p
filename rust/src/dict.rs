//! The binary dictionary written by `dictbuild.py` (format DGD1): a vocabulary table and two sorted indexes (English words,
//! Vietnamese syllable spellings) over a blob of keys and records. Read once into memory; every access is bounds-checked and a
//! corrupt file gives "not found", never a panic or an out-of-range read.
use std::fs;

const HEADER_SIZE: usize = 72;

pub struct Dict {
    data: Vec<u8>,
    n_vocab: u32,
    en_count: u32,
    vi_count: u32,
    vocab_off: usize,
    en_off: usize,
    vi_off: usize,
    blob_off: usize,
    boundary_id: i64,
}

#[derive(Clone, Copy)]
pub enum Index {
    English,
    Vietnamese,
}

fn rd32(data: &[u8], at: usize) -> Option<u32> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl Dict {
    pub fn open(path: &str) -> Result<Dict, String> {
        let data = fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        if data.len() < HEADER_SIZE {
            return Err(format!("not a dictionary (too small): {path}"));
        }
        if &data[..4] != b"DGD1" || rd32(&data, 36) != Some(data.len() as u32) {
            return Err(format!("not a dictionary (magic or size): {path}"));
        }
        let field = |at| rd32(&data, at).unwrap_or(0);
        let (n_vocab, en_count, vi_count) = (field(8), field(12), field(16));
        let (vocab_off, en_off, vi_off, blob_off) = (field(20) as usize, field(24) as usize, field(28) as usize, field(32) as usize);
        let size = data.len() as u64;
        if vocab_off as u64 + 4 * n_vocab as u64 > size
            || en_off as u64 + 8 * en_count as u64 > size
            || vi_off as u64 + 8 * vi_count as u64 > size
            || blob_off as u64 > size
        {
            return Err(format!("corrupt dictionary (offsets): {path}"));
        }
        let mut dict = Dict { data, n_vocab, en_count, vi_count, vocab_off, en_off, vi_off, blob_off, boundary_id: -1 };
        for id in 0..n_vocab {
            if dict.token(id) == Some("·".as_bytes()) {
                dict.boundary_id = id as i64;
            }
        }
        Ok(dict)
    }

    /// `len` bytes of the blob at `off`.
    fn blob(&self, off: u32, len: usize) -> Option<&[u8]> {
        let start = self.blob_off.checked_add(off as usize)?;
        self.data.get(start..start.checked_add(len)?)
    }

    /// A length-prefixed string of the blob (a key or a vocabulary token).
    fn pascal(&self, off: u32) -> Option<&[u8]> {
        let len = *self.blob(off, 1)?.first()? as usize;
        self.blob(off.checked_add(1)?, len)
    }

    pub fn n_vocab(&self) -> u32 {
        self.n_vocab
    }

    pub fn is_boundary(&self, id: u8) -> bool {
        id as i64 == self.boundary_id
    }

    /// The phoneme token with this id.
    pub fn token(&self, id: u32) -> Option<&[u8]> {
        if id >= self.n_vocab {
            return None;
        }
        self.pascal(rd32(&self.data, self.vocab_off + 4 * id as usize)?)
    }

    /// The record of `key`: the vocabulary ids of its phonemes, or None.
    pub fn lookup(&self, which: Index, key: &[u8]) -> Option<&[u8]> {
        let (base, count) = match which {
            Index::English => (self.en_off, self.en_count),
            Index::Vietnamese => (self.vi_off, self.vi_count),
        };
        let (mut lo, mut hi) = (0u32, count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let entry = base + 8 * mid as usize;
            let found = self.pascal(rd32(&self.data, entry)?)?;
            match found.cmp(key) {
                std::cmp::Ordering::Equal => {
                    let rec = rd32(&self.data, entry + 4)?;
                    let n = *self.blob(rec, 1)?.first()? as usize;
                    return self.blob(rec.checked_add(1)?, n);
                }
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        None
    }
}
