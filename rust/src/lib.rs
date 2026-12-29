//! donglaog2p: text normalization and phonemes for Vietnamese and English, in Rust. Python (`src/donglaog2p/g2p.py`) only calls it.

pub mod core;

#[cfg(feature = "python")]
mod python;
