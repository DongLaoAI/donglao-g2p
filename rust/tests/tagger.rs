//! The scanner cuts text into the right kinds of span.
use donglaog2p_native::core::tagger::Tagger;

fn tagger() -> Tagger {
    let units = ["km", "kg", "m", "g", "l", "GB", "km/h", "°C", "A", "V"]
        .map(String::from)
        .to_vec();
    let abbreviations = ["tp.hcm", "ubnd", "dr.", "tnhh"].map(String::from).to_vec();
    Tagger::new(units, abbreviations, vec![]).unwrap()
}

fn kinds(text: &str) -> Vec<(String, String)> {
    tagger()
        .tag_str(text)
        .unwrap()
        .into_iter()
        .map(|(k, t, _, _)| (k, t))
        .collect()
}

fn one(kind: &str, text: &str) -> Vec<(String, String)> {
    vec![(kind.to_string(), text.to_string())]
}

#[test]
fn each_kind_is_recognised() {
    let cases = [
        ("number", "4.200,5"),
        ("phone", "0912 345 678"),
        ("phone", "+84 28 3822 1234"),
        ("phone", "1900 1234"),
        ("date", "31/12/2025"),
        ("date", "2025-10-31"),
        ("monthyear", "5/2026"),
        ("quarter", "Q3/2023"),
        ("slash", "3/4"),
        ("time", "10:30"),
        ("time", "9h15"),
        ("money", "100.000đ"),
        ("money", "$1,234.50"),
        ("money", "2 tỷ đồng"),
        ("magnitude", "20k"),
        ("percent", "50%"),
        ("measure", "5km"),
        ("measure", "3,5 m"),
        ("measure", "60 km/h"),
        ("ordinal", "1st"),
        ("range", "10-20"),
        ("ip", "192.168.1.1"),
        ("dotted", "1.2.3"),
        ("code", "SP500"),
        ("code", "A4"),
        ("code", "4G"),
        ("abbrev", "TP.HCM"),
        ("acronym", "OTP"),
        ("email", "a.b@example.com"),
    ];
    for (kind, text) in cases {
        assert_eq!(kinds(text), one(kind, text), "{text}");
    }
}

#[test]
fn a_full_stop_after_a_date_or_url_stays_punctuation() {
    let k = kinds("vào 31/12/2025.");
    assert_eq!(
        k,
        vec![
            ("word".into(), "vào".into()),
            ("date".into(), "31/12/2025".into()),
            ("punct".into(), ".".into())
        ]
    );
    assert_eq!(
        kinds("xem https://example.com/a.")[1],
        ("url".to_string(), "https://example.com/a".to_string())
    );
}

#[test]
fn address_prefix_and_unit_case() {
    assert_eq!(
        kinds("Q.1"),
        vec![
            ("addr".to_string(), "Q.".to_string()),
            ("number".to_string(), "1".to_string())
        ]
    );
    assert_eq!(
        kinds("3 A").last().unwrap(),
        &("word".to_string(), "A".to_string())
    ); // a capital A after a space is a letter
    assert_eq!(kinds("220V"), one("measure", "220V"));
    assert_eq!(kinds("-5"), one("number", "-5"));
}

#[test]
fn unreadable_characters_do_not_become_segments() {
    let words: Vec<String> = kinds("ok 😀 ✓ test").into_iter().map(|(_, t)| t).collect();
    assert_eq!(words, ["ok", "test"]);
}

#[test]
fn spans_point_into_the_text() {
    let text = "Gọi 0912 345 678 lúc 10:30.";
    let chars: Vec<char> = text.chars().collect();
    for (_, t, start, end) in tagger().tag_str(text).unwrap() {
        assert_eq!(chars[start..end].iter().collect::<String>(), t);
    }
}

#[test]
fn a_full_stop_after_pm_is_kept_when_it_ends_the_sentence() {
    assert_eq!(
        kinds("at 3:30 pm.").last().unwrap(),
        &("punct".to_string(), ".".to_string())
    );
    assert_eq!(
        kinds("at 3:30 p.m. ok")[1],
        ("time".to_string(), "3:30 p.m.".to_string())
    );
    assert_eq!(
        kinds("10:30pm")[0],
        ("time".to_string(), "10:30pm".to_string())
    );
}

#[test]
fn a_user_lexicon_word_is_one_span() {
    let t = Tagger::new(vec![], vec![], vec!["sky.phone".into(), "c++".into()]).unwrap();
    let k: Vec<String> = t
        .tag_str("Dùng SKY.PHONE và C++.")
        .unwrap()
        .into_iter()
        .map(|(k, _, _, _)| k)
        .collect();
    assert_eq!(k.iter().filter(|k| *k == "lexicon").count(), 2, "{k:?}");
}
