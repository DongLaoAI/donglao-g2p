//! The whole pipeline against the readings the project stands behind (tests/fixtures/readings.json).
use donglaog2p_native::core::normalizer::Normalizer;

#[test]
fn readings_fixture() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tests/fixtures/readings.json"
    ))
    .unwrap();
    let items: serde_json::Value = serde_json::from_str(&text).unwrap();
    let core = Normalizer::new(None, vec![]).unwrap();
    for item in items.as_array().unwrap() {
        let input = item["text"].as_str().unwrap();
        assert_eq!(
            core.normalize(input).unwrap(),
            item["normalized"].as_str().unwrap(),
            "normalize {input}"
        );
        assert_eq!(
            core.phones(input, false).unwrap(),
            item["phones"].as_str().unwrap(),
            "phones {input}"
        );
    }
}

#[test]
fn the_user_lexicon_wins() {
    let core = Normalizer::new(None, vec![("zalo".into(), "za lo".into())]).unwrap();
    assert_eq!(core.phones("Dùng ZALO", false).unwrap(), "zuŋ2 za lo");
}
