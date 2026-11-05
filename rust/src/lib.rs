//! dgcore: the native core of donglaog2p in Rust, behind a small C ABI loaded from Python with ctypes.
//!
//! Both halves: `normalize` (tagger, language detection, verbalisers) and `convert` (lookups in the binary dictionary). The Python code
//! is the reference. This core returns exactly what the Python code returns for the texts it accepts, and refuses (DGN_BAIL) every text
//! it is not certain about, so the Python code reads it instead.
pub mod convert;
pub mod dict;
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
    let mut cfg = Config { data_dir: String::new(), extra_dir: None, default_lang: Lang::Vi, south_numbers: false, switch_cost: 2.0, dict_path: None };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "data_dir" => cfg.data_dir = v.to_string(),
            "extra_dir" if !v.is_empty() => cfg.extra_dir = Some(v.to_string()),
            "default_lang" => cfg.default_lang = if v == "en" { Lang::En } else { Lang::Vi },
            "numbers" => cfg.south_numbers = v == "south",
            "dict_path" if !v.is_empty() => cfg.dict_path = Some(v.to_string()),
            "switch_cost" => cfg.switch_cost = v.parse().map_err(|_| "bad switch_cost".to_string())?,
            _ => {}
        }
    }
    if cfg.data_dir.is_empty() {
        return Err("data_dir is required".into());
    }
    Ok(cfg)
}

/// Open an engine from `key=value` lines (data_dir, extra_dir, default_lang, numbers, switch_cost, dict_path). NULL on error.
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

/// Modes of `dgn_run_batch`: bit 1 reads the first half (`normalize`), bit 2 the second (`convert`); 3 is both (`phones`).
pub const MODE_NORMALIZE: i32 = 1;
pub const MODE_CONVERT: i32 = 2;

/// Status of one text of a batch.
pub const ST_DONE: u8 = 0; // the answer is ready: the tagged text (mode 1) or the phoneme stream without misses
pub const ST_REFUSED: u8 = 1; // `normalize` refused the text: the Python code reads all of it
pub const ST_MISSES: u8 = 2; // the stream has placeholders and `misses` says what to read; with mode 3 the tagged text is there too
pub const ST_NO_CONVERT: u8 = 3; // `convert` refused: the tagged text (mode 3) is there, the Python code reads the second half

/// The results of `dgn_run_batch`, three concatenated outputs with `n + 1` offsets each and one status byte per text.
pub struct Batch {
    status: Vec<u8>,
    tagged: Vec<u8>,
    tagged_off: Vec<u64>,
    stream: Vec<u8>,
    stream_off: Vec<u64>,
    misses: Vec<i32>,
    miss_off: Vec<u64>,
}

struct Item {
    status: u8,
    tagged: Vec<u8>,
    stream: Vec<u8>,
    misses: Vec<i32>,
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

fn run_item(engine: &Engine, bytes: &[u8], mode: i32, default_lang: u8, flags: i32) -> Item {
    let mut item = Item { status: ST_DONE, tagged: Vec::new(), stream: Vec::new(), misses: Vec::new() };
    let tagged: Vec<u8>;
    let text: &[u8] = if mode & MODE_NORMALIZE != 0 {
        match normalize_one(engine, bytes) {
            Some(s) => tagged = s.into_bytes(),
            None => {
                item.status = ST_REFUSED;
                return item;
            }
        }
        &tagged
    } else {
        bytes
    };
    if mode & MODE_CONVERT == 0 {
        item.tagged = text.to_vec();
        return item;
    }
    let converted = engine.dict.as_ref().and_then(|d| catch_unwind(AssertUnwindSafe(|| convert::convert(d, text, default_lang, flags))).ok().flatten());
    if mode & MODE_NORMALIZE != 0 {
        item.tagged = text.to_vec();
    }
    match converted {
        Some(done) => {
            item.status = if done.misses.is_empty() { ST_DONE } else { ST_MISSES };
            item.stream = done.stream;
            item.misses = done.misses;
        }
        None => item.status = ST_NO_CONVERT,
    }
    item
}

/// Read `n` texts at once, on `threads` threads (0 or 1: this thread). The texts are `blob[offsets[i]..offsets[i+1]]`. `mode` is
/// `MODE_NORMALIZE`, `MODE_CONVERT` or both; `default_lang` and `flags` are those of `dgn_convert`. Returns a `Batch` to read with
/// `dgn_batch_status` / `dgn_batch_part` and free with `dgn_batch_free`.
///
/// # Safety
/// `blob` points to `offsets[n]` bytes and `offsets` to `n + 1` values; `engine` is from `dgn_open`.
#[no_mangle]
pub unsafe extern "C" fn dgn_run_batch(
    engine: *const Engine,
    blob: *const u8,
    offsets: *const u64,
    n: usize,
    threads: usize,
    mode: i32,
    default_lang: i32,
    flags: i32,
) -> *mut Batch {
    let engine = &*engine;
    let offsets = std::slice::from_raw_parts(offsets, n + 1);
    let blob = std::slice::from_raw_parts(blob, offsets[n] as usize);
    let work = |i: usize| run_item(engine, &blob[offsets[i] as usize..offsets[i + 1] as usize], mode, default_lang as u8, flags);
    let mut items: Vec<Option<Item>> = (0..n).map(|_| None).collect();
    let threads = threads.clamp(1, n.max(1));
    if threads == 1 {
        for (i, slot) in items.iter_mut().enumerate() {
            *slot = Some(work(i));
        }
    } else {
        // threads take small runs of texts in turn, so a slow text does not leave the others idle
        const RUN: usize = 32;
        let next = AtomicUsize::new(0);
        let parts: Vec<Vec<(usize, Item)>> = std::thread::scope(|scope| {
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
                                mine.push((i, work(i)));
                            }
                        }
                        mine
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        for part in parts {
            for (i, item) in part {
                items[i] = Some(item);
            }
        }
    }
    let mut b = Batch {
        status: Vec::with_capacity(n),
        tagged: Vec::new(),
        tagged_off: vec![0],
        stream: Vec::new(),
        stream_off: vec![0],
        misses: Vec::new(),
        miss_off: vec![0],
    };
    for item in items {
        // a thread that panicked outside `catch_unwind` leaves its slot empty: the Python code reads that text
        let item = item.unwrap_or(Item { status: ST_REFUSED, tagged: Vec::new(), stream: Vec::new(), misses: Vec::new() });
        b.status.push(item.status);
        b.tagged.extend_from_slice(&item.tagged);
        b.tagged_off.push(b.tagged.len() as u64);
        b.stream.extend_from_slice(&item.stream);
        b.stream_off.push(b.stream.len() as u64);
        b.misses.extend_from_slice(&item.misses);
        b.miss_off.push(b.misses.len() as u64);
    }
    Box::into_raw(Box::new(b))
}

/// One status byte per text.
///
/// # Safety
/// `batch` comes from `dgn_run_batch`; the pointers live until `dgn_batch_free`.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_status(batch: *const Batch) -> *const u8 {
    (*batch).status.as_ptr()
}

/// The data of one output: `part` 1 the tagged texts (bytes), 2 the phoneme streams (bytes), 3 the misses (i32 values). With
/// `offsets` non-zero, its `n + 1` offsets instead (in bytes for 1 and 2, in i32 values for 3).
///
/// # Safety
/// As for `dgn_batch_status`.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_part(batch: *const Batch, part: i32, offsets: i32) -> *const u8 {
    let b = &*batch;
    match (part, offsets != 0) {
        (1, false) => b.tagged.as_ptr(),
        (1, true) => b.tagged_off.as_ptr() as *const u8,
        (2, false) => b.stream.as_ptr(),
        (2, true) => b.stream_off.as_ptr() as *const u8,
        (3, false) => b.misses.as_ptr() as *const u8,
        (3, true) => b.miss_off.as_ptr() as *const u8,
        _ => std::ptr::null(),
    }
}

/// # Safety
/// `batch` comes from `dgn_run_batch` and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn dgn_batch_free(batch: *mut Batch) {
    if !batch.is_null() {
        drop(Box::from_raw(batch));
    }
}

/// `convert` for one text: normalised, language-tagged UTF-8 in, phoneme stream out, and the words left to the Python code as `miss`
/// (`convert::MISS_FIELDS` i32 each). `default_lang` is 0 (Vietnamese) or 1 (English), `flags` as in `convert.rs`. Returns DGN_OK,
/// DGN_BAIL (the Python code reads the text) or DGN_SMALL (`*out_len` / `*miss_n` say what is needed).
///
/// # Safety
/// `text` points to `n` bytes, `out` to `out_cap` and `miss` to `miss_cap` i32 values, writable; `out_len`, `miss_n` to a usize each.
#[no_mangle]
pub unsafe extern "C" fn dgn_convert(
    engine: *const Engine,
    text: *const u8,
    n: usize,
    default_lang: i32,
    flags: i32,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
    miss: *mut i32,
    miss_cap: usize,
    miss_n: *mut usize,
) -> i32 {
    *out_len = 0;
    *miss_n = 0;
    let result = catch_unwind(AssertUnwindSafe(|| {
        let dict = (*engine).dict.as_ref()?;
        convert::convert(dict, std::slice::from_raw_parts(text, n), default_lang as u8, flags)
    }));
    let Ok(Some(done)) = result else { return DGN_BAIL };
    let count = done.misses.len() / convert::MISS_FIELDS;
    *out_len = done.stream.len();
    *miss_n = count;
    if done.stream.len() > out_cap || done.misses.len() > miss_cap {
        return DGN_SMALL;
    }
    std::ptr::copy_nonoverlapping(done.stream.as_ptr(), out, done.stream.len());
    std::ptr::copy_nonoverlapping(done.misses.as_ptr(), miss, done.misses.len());
    DGN_OK
}
