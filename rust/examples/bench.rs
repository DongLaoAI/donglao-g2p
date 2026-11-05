use dgcore::engine::{Config, Engine};
use dgcore::types::Lang;
use std::time::Instant;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg = Config { data_dir: "/server/donglaog2p/src/donglaog2p/data".into(), extra_dir: None, default_lang: Lang::Vi, south_numbers: false, switch_cost: 2.0, dict_path: None };
    let e = Engine::new(&cfg).unwrap();
    let texts: Vec<String> = std::fs::read_to_string(&args[1]).unwrap().lines().map(|s| s.to_string()).collect();
    for t in texts.iter().take(500) { let _ = e.normalize(t); }
    let t = Instant::now(); let mut n = 0usize; let mut tag_only = 0usize;
    for r in 0..3 { for text in &texts { if dgcore::text::supported(text) { if let Ok(s) = e.normalize(text) { n += s.len(); } } } let _ = r; }
    let dt = t.elapsed().as_secs_f64() / 3.0;
    println!("normalize: {} texts in {:.3}s -> {:.0} texts/s ({} bytes out)", texts.len(), dt, texts.len() as f64 / dt, n / 3);
    let t = Instant::now();
    for _ in 0..3 { for text in &texts { if dgcore::text::supported(text) { if let Ok(s) = e.tagger.tag(text) { tag_only += s.len(); } } } }
    let dt = t.elapsed().as_secs_f64() / 3.0;
    println!("tagger only: {:.0} texts/s ({} segments)", texts.len() as f64 / dt, tag_only / 3);
}
