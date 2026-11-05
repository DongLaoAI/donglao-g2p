//! dgnorm: the first half of the donglaog2p front-end in Rust, behind a small C ABI loaded from Python with ctypes.
//!
//! The Python code is the reference. This core returns exactly what `G2P.normalize` returns for the texts it accepts, and refuses
//! (DGN_BAIL) every text it is not certain about, so the Python code reads it instead.
pub mod engine;
pub mod lexicon;
pub mod lid;
pub mod numbers;
pub mod orth;
pub mod syllable;
pub mod tables;
pub mod tagger;
pub mod text;
pub mod types;
pub mod verbal;

use engine::{Config, Engine};
use std::ffi::{c_char, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use types::Lang;
use unicode_normalization::{is_nfc, UnicodeNormalization};

pub const DGN_OK: i32 = 0;
pub const DGN_BAIL: i32 = 1;
pub const DGN_SMALL: i32 = 2;

static LAST_ERROR: Mutex<String> = Mutex::new(String::new());

fn set_error(msg: &str) {
    if let Ok(mut e) = LAST_ERROR.lock() {
        *e = format!("{msg}\0");
    }
}

fn parse_config(text: &str) -> Result<Config, String> {
    let mut cfg = Config { data_dir: String::new(), extra_dir: None, default_lang: Lang::Vi, south_numbers: false, switch_cost: 2.0 };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "data_dir" => cfg.data_dir = v.to_string(),
            "extra_dir" if !v.is_empty() => cfg.extra_dir = Some(v.to_string()),
            "default_lang" => cfg.default_lang = if v == "en" { Lang::En } else { Lang::Vi },
            "numbers" => cfg.south_numbers = v == "south",
            "switch_cost" => cfg.switch_cost = v.parse().map_err(|_| "bad switch_cost".to_string())?,
            _ => {}
        }
    }
    if cfg.data_dir.is_empty() {
        return Err("data_dir is required".into());
    }
    Ok(cfg)
}

/// Open an engine from `key=value` lines (data_dir, extra_dir, default_lang, numbers, switch_cost). NULL on error.
///
/// # Safety
/// `config` must be a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn dgn_open(config: *const c_char) -> *mut Engine {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let text = CStr::from_ptr(config).to_string_lossy().into_owned();
        parse_config(&text).and_then(|cfg| Engine::new(&cfg))
    }));
    match result {
        Ok(Ok(engine)) => Box::into_raw(Box::new(engine)),
        Ok(Err(e)) => {
            set_error(&e);
            std::ptr::null_mut()
        }
        Err(_) => {
            set_error("panic while opening the engine");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `engine` must come from `dgn_open` and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn dgn_close(engine: *mut Engine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

#[no_mangle]
pub extern "C" fn dgn_error() -> *const c_char {
    // the buffer lives in a static; the pointer stays valid until the next error is set
    match LAST_ERROR.lock() {
        Ok(e) => e.as_ptr() as *const c_char,
        Err(_) => c"error".as_ptr(),
    }
}

/// Prepare the text exactly as `G2P.phonemize` does (NFC) and check the engine may read it.
fn prepare(text: &str) -> Option<String> {
    let nfc: String = if is_nfc(text) { text.to_string() } else { text.nfc().collect() };
    if text::supported(&nfc) {
        Some(nfc)
    } else {
        None
    }
}

unsafe fn write_out(out: *mut u8, cap: usize, out_len: *mut usize, s: &str) -> i32 {
    *out_len = s.len();
    if s.len() > cap {
        return DGN_SMALL;
    }
    std::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len());
    DGN_OK
}

/// `G2P.normalize` for one text. Returns DGN_OK, DGN_BAIL (use the Python code) or DGN_SMALL (`*out_len` is the size needed).
///
/// # Safety
/// `text` points to `n` bytes; `out` to `cap` writable bytes; `out_len` to a usize.
#[no_mangle]
pub unsafe extern "C" fn dgn_normalize(engine: *const Engine, text: *const u8, n: usize, out: *mut u8, cap: usize, out_len: *mut usize) -> i32 {
    *out_len = 0;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let Ok(s) = std::str::from_utf8(std::slice::from_raw_parts(text, n)) else { return None };
        let prepared = prepare(s)?;
        (*engine).normalize(&prepared).ok()
    }));
    match result {
        Ok(Some(s)) => write_out(out, cap, out_len, &s),
        _ => DGN_BAIL,
    }
}

/// Debug: the segments of a text, one per line `kind<TAB>start<TAB>end<TAB>text<TAB>lang`, for comparison with the Python tagger.
///
/// # Safety
/// As for `dgn_normalize`.
#[no_mangle]
pub unsafe extern "C" fn dgn_tag(engine: *const Engine, text: *const u8, n: usize, out: *mut u8, cap: usize, out_len: *mut usize) -> i32 {
    *out_len = 0;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let Ok(s) = std::str::from_utf8(std::slice::from_raw_parts(text, n)) else { return None };
        let prepared = prepare(s)?;
        let segs = (*engine).tagger.tag(&prepared).ok()?;
        // offsets in characters, as in Python
        let char_at = |byte: usize| prepared[..byte].chars().count();
        let lines: Vec<String> = segs
            .iter()
            .map(|g| {
                let lang = match g.lang {
                    Some(Lang::Vi) => "vi",
                    Some(Lang::En) => "en",
                    None => "",
                };
                format!("{}\t{}\t{}\t{}\t{}", g.kind.name(), char_at(g.start), char_at(g.end), g.text, lang)
            })
            .collect();
        Some(lines.join("\n"))
    }));
    match result {
        Ok(Some(s)) => write_out(out, cap, out_len, &s),
        _ => DGN_BAIL,
    }
}

/// The results of `dgn_normalize_batch`: one concatenated output, `n + 1` offsets into it and one status byte per text.
pub struct Batch {
    data: Vec<u8>,
    offsets: Vec<u64>,
    status: Vec<u8>,
}

fn normalize_one(engine: &Engine, bytes: &[u8]) -> Option<String> {
    catch_unwind(AssertUnwindSafe(|| {
        let s = std::str::from_utf8(bytes).ok()?;
        let prepared = prepare(s)?;
        engine.normalize(&prepared).ok()
    }))
    .ok()
    .flatten()
}

/// `G2P.normalize` for `n` texts at once, on `threads` threads (0 or 1: this thread). The texts are `blob[offsets[i]..offsets[i+1]]`.
/// Returns a `Batch` to read with the `dgn_batch_*` functions and free with `dgn_batch_free`; never NULL for valid input.
///
/// # Safety
/// `blob` points to `offsets[n]` bytes and `offsets` to `n + 1` values; `engine` is from `dgn_open`.
#[no_mangle]
pub unsafe extern "C" fn dgn_normalize_batch(engine: *const Engine, blob: *const u8, offsets: *const u64, n: usize, threads: usize) -> *mut Batch {
    let engine = &*engine;
    let offsets = std::slice::from_raw_parts(offsets, n + 1);
    let blob = std::slice::from_raw_parts(blob, offsets[n] as usize);
    let text = |i: usize| &blob[offsets[i] as usize..offsets[i + 1] as usize];
    let mut results: Vec<Option<String>> = vec![None; n];
    let threads = threads.clamp(1, n.max(1));
    if threads == 1 {
        for (i, slot) in results.iter_mut().enumerate() {
            *slot = normalize_one(engine, text(i));
        }
    } else {
        // threads take small runs of texts in turn, so a slow text does not leave the others idle
        const RUN: usize = 32;
        let next = AtomicUsize::new(0);
        let parts: Vec<Vec<(usize, Option<String>)>> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut mine = Vec::new();
                        loop {
                            let start = next.fetch_add(RUN, Ordering::Relaxed);
                            if start >= n {
                                break;
                            }
                            for i in start..(start + RUN).min(n) {
                                mine.push((i, normalize_one(engine, text(i))));
                            }
                        }
                        mine
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        for part in parts {
            for (i, r) in part {
                results[i] = r;
            }
        }
    }
    let mut batch = Batch { data: Vec::new(), offsets: Vec::with_capacity(n + 1), status: Vec::with_capacity(n) };
    batch.offsets.push(0);
    for r in &results {
        match r {
            Some(s) => {
                batch.data.extend_from_slice(s.as_bytes());
                batch.status.push(DGN_OK as u8);
            }
            None => batch.status.push(DGN_BAIL as u8),
        }
        batch.offsets.push(batch.data.len() as u64);
    }
    Box::into_raw(Box::new(batch))
}

/// # Safety
/// `batch` comes from `dgn_normalize_batch`; the returned pointers live until `dgn_batch_free`.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_data(batch: *const Batch) -> *const u8 {
    (*batch).data.as_ptr()
}

/// # Safety
/// As for `dgn_batch_data`.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_offsets(batch: *const Batch) -> *const u64 {
    (*batch).offsets.as_ptr()
}

/// # Safety
/// As for `dgn_batch_data`.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_status(batch: *const Batch) -> *const u8 {
    (*batch).status.as_ptr()
}

/// # Safety
/// `batch` comes from `dgn_normalize_batch` and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_free(batch: *mut Batch) {
    if !batch.is_null() {
        drop(Box::from_raw(batch));
    }
}
