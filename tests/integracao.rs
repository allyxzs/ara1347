use ara1347::grafico::chart_svg;
use ara1347::json::{parse, Value};
use ara1347::nucleo::{
    assess, band, demo_records, format_fragility, next_action, parse_records, risk,
    summary_json, Record,
};
use ara1347::web::PAGE;

fn rec(id: &str) -> Record {
    Record {
        id: id.into(),
        title: format!("Record {id}"),
        year: 1960,
        format: "paper".into(),
        condition: 80.0,
        copies: 3,
        digitized: true,
        metadata_fields: 12,
    }
}

#[test]
fn fragility_order() {
    assert!(format_fragility("tape").unwrap() > format_fragility("photo").unwrap());
    assert!(format_fragility("photo").unwrap() > format_fragility("paper").unwrap());
    assert!(format_fragility("paper").unwrap() > format_fragility("digital").unwrap());
    assert!(format_fragility("stone").is_none());
}

#[test]
fn risk_extremes_and_bands() {
    let mut worst = rec("W");
    worst.format = "tape".into();
    worst.condition = 0.0;
    worst.copies = 0;
    worst.digitized = false;
    // 40 + 23.75 + 20 + 13.5 = 97.25
    assert_eq!(risk(&worst), 97.25);
    assert_eq!(band(risk(&worst)), "urgent");
    let best = rec("B");
    assert!(risk(&best) < 45.0);
    assert_eq!(band(70.0), "urgent");
    assert_eq!(band(45.0), "soon");
    assert_eq!(band(44.9), "stable");
}

#[test]
fn next_action_precedence() {
    let mut tape = rec("T");
    tape.format = "tape".into();
    tape.digitized = false;
    tape.condition = 10.0;
    assert_eq!(next_action(&tape), "digitize");
    let mut fragile = rec("F");
    fragile.condition = 30.0;
    assert_eq!(next_action(&fragile), "conserve");
    let mut single = rec("S");
    single.copies = 1;
    assert_eq!(next_action(&single), "duplicate");
    let mut sparse = rec("M");
    sparse.metadata_fields = 4;
    assert_eq!(next_action(&sparse), "catalog");
}

#[test]
fn assess_sorts_riskiest_first_and_summarizes() {
    let s = assess(&demo_records()).unwrap();
    assert_eq!(s.count, 8);
    for pair in s.items.windows(2) {
        assert!(pair[0].risk >= pair[1].risk);
    }
    assert_eq!(s.urgent + s.soon + s.stable, 8);
    assert_eq!(s.top_id, s.items[0].record.id);
    assert!(s.mean_completeness > 0.0 && s.mean_completeness <= 100.0);
}

#[test]
fn validation_errors() {
    assert!(assess(&[]).is_err());
    assert!(assess(&[rec("A"), rec("A")]).is_err());
    let mut bad = rec("A");
    bad.format = "stone".into();
    assert!(assess(&[bad]).is_err());
    let mut bad = rec("A");
    bad.metadata_fields = 13;
    assert!(assess(&[bad]).is_err());
    let mut bad = rec("A");
    bad.condition = 101.0;
    assert!(assess(&[bad]).is_err());
}

#[test]
fn parse_wrapped_and_bare() {
    let one = r#"{"id":"R1","title":"Programme","year":1957,"format":"paper","condition":48,"copies":1,"digitized":false,"metadataFields":7}"#;
    let wrapped = parse_records(&format!("{{\"records\":[{one}]}}")).unwrap();
    let bare = parse_records(&format!("[{one}]")).unwrap();
    assert_eq!(wrapped.len(), 1);
    assert_eq!(bare[0].title, "Programme");
    assert!(parse_records("{nope").is_err());
    assert!(parse_records("{}").is_err());
}

#[test]
fn json_parser_handles_escapes_and_nesting() {
    let v = parse(r#"{"a":"x\"y é","b":[1,2.5,true,null]}"#).unwrap();
    assert_eq!(v.get("a").and_then(Value::as_str), Some("x\"y é"));
    assert_eq!(v.get("b").and_then(Value::as_arr).unwrap().len(), 4);
    assert!(parse("[1,]").is_err());
}

#[test]
fn summary_json_shape() {
    let s = assess(&demo_records()).unwrap();
    let v = parse(&summary_json(&s)).unwrap();
    assert_eq!(v.get("agente").and_then(Value::as_str), Some("ara1347"));
    let summary = v.get("summary").unwrap();
    assert_eq!(summary.get("count").and_then(Value::as_num), Some(8.0));
    assert!(summary.get("meanScore").is_some());
    assert!(summary.get("topTitle").is_some());
}

#[test]
fn chart_deterministic() {
    let svg = chart_svg();
    assert_eq!(svg, chart_svg());
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("Theatre Archive"));
}

#[test]
fn i18n_dictionaries_same_keys() {
    let start = PAGE.find("<script id=\"i18n-data\" type=\"application/json\">").unwrap()
        + "<script id=\"i18n-data\" type=\"application/json\">".len();
    let end = PAGE[start..].find("</script>").unwrap() + start;
    let data = parse(&PAGE[start..end]).unwrap();
    let keys = |lang: &str| -> Vec<String> {
        match data.get(lang) {
            Some(Value::Obj(map)) => map.keys().cloned().collect(),
            _ => panic!("missing dictionary {lang}"),
        }
    };
    assert_eq!(keys("pt"), keys("en"));
    assert_eq!(keys("es"), keys("en"));
    for lang in ["en", "pt", "es"] {
        if let Some(Value::Obj(map)) = data.get(lang) {
            for (k, v) in map {
                assert!(v.as_str().map(|s| !s.trim().is_empty()).unwrap_or(false),
                        "{lang}.{k} empty");
            }
        }
    }
}

#[test]
fn page_selector_default_localstorage_no_cdn() {
    for lang in ["en", "pt", "es"] {
        assert!(PAGE.contains(&format!("data-lang=\"{lang}\"")));
    }
    assert!(PAGE.contains("localStorage.getItem(\"ara1347-lang\") || \"en\""));
    assert!(PAGE.contains("localStorage.setItem(\"ara1347-lang\""));
    assert!(PAGE.contains("<html lang=\"en\">"));
    assert!(!PAGE.contains("https://"));
    assert!(!PAGE.replace("http://127.0.0.1", "").contains("http://"));
}

#[test]
fn readmes_link_each_other() {
    let root = env!("CARGO_MANIFEST_DIR");
    for name in ["README.md", "README.pt-BR.md", "README.es.md"] {
        let text = std::fs::read_to_string(format!("{root}/{name}")).unwrap();
        let head = &text[..text.len().min(1200)];
        for other in ["README.md", "README.pt-BR.md", "README.es.md"] {
            if other != name {
                assert!(head.contains(other), "{name} must link {other} at the top");
            }
        }
        assert!(text.contains("assets/demo.gif"), "{name} shows demo.gif");
        assert!(text.contains("127.0.0.1:13470"), "{name} documents the port");
    }
}
