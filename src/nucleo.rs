//! Core of ARA 1347 Theatre Archive: preservation risk, priority bands,
//! next-action rules and metadata completeness for theatre records.
use crate::json::{escape, Value};

#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub title: String,
    pub year: i64,
    pub format: String,
    pub condition: f64,
    pub copies: i64,
    pub digitized: bool,
    pub metadata_fields: i64,
}

#[derive(Debug, Clone)]
pub struct Assessed {
    pub record: Record,
    pub risk: f64,
    pub label: &'static str,
    pub action: &'static str,
    pub completeness: f64,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub items: Vec<Assessed>,
    pub count: usize,
    pub urgent: usize,
    pub soon: usize,
    pub stable: usize,
    pub mean_risk: f64,
    pub mean_completeness: f64,
    pub digitized_pct: f64,
    pub top_id: String,
    pub top_title: String,
}

fn round2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

pub fn format_fragility(format: &str) -> Option<f64> {
    match format {
        "tape" => Some(95.0),
        "photo" => Some(85.0),
        "textile" => Some(80.0),
        "paper" => Some(70.0),
        "other" => Some(60.0),
        "digital" => Some(30.0),
        _ => None,
    }
}

fn copies_risk(copies: i64) -> f64 {
    match copies {
        0 => 100.0,
        1 => 70.0,
        2 => 40.0,
        _ => 15.0,
    }
}

/// Preservation risk 0–100: condition 40, format fragility 25,
/// copies 20, not-yet-digitized 15.
pub fn risk(record: &Record) -> f64 {
    let fragility = format_fragility(&record.format).unwrap_or(60.0);
    round2(
        0.40 * (100.0 - record.condition)
            + 0.25 * fragility
            + 0.20 * copies_risk(record.copies)
            + 0.15 * if record.digitized { 10.0 } else { 90.0 },
    )
}

pub fn band(risk: f64) -> &'static str {
    if risk >= 70.0 {
        "urgent"
    } else if risk >= 45.0 {
        "soon"
    } else {
        "stable"
    }
}

/// Next action from the weakest factor, in a fixed precedence.
pub fn next_action(record: &Record) -> &'static str {
    if !record.digitized && matches!(record.format.as_str(), "tape" | "photo") {
        "digitize"
    } else if record.condition < 50.0 {
        "conserve"
    } else if record.copies < 2 {
        "duplicate"
    } else if record.metadata_fields < 9 {
        "catalog"
    } else if !record.digitized {
        "digitize"
    } else {
        "catalog"
    }
}

pub fn assess(records: &[Record]) -> Result<Summary, String> {
    if records.is_empty() {
        return Err("records must be a non-empty array".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for r in records {
        if r.id.trim().is_empty() {
            return Err("record id is required".into());
        }
        if !seen.insert(r.id.clone()) {
            return Err(format!("duplicate id: {}", r.id));
        }
        if r.title.trim().is_empty() {
            return Err(format!("record {}: title is required", r.id));
        }
        if !(1500..=2026).contains(&r.year) {
            return Err(format!("record {}: year must be 1500..2026", r.id));
        }
        if format_fragility(&r.format).is_none() {
            return Err(format!(
                "record {}: format must be paper/photo/tape/textile/digital/other",
                r.id
            ));
        }
        if !(0.0..=100.0).contains(&r.condition) {
            return Err(format!("record {}: condition must be 0..100", r.id));
        }
        if r.copies < 0 {
            return Err(format!("record {}: copies must be >= 0", r.id));
        }
        if !(0..=12).contains(&r.metadata_fields) {
            return Err(format!("record {}: metadataFields must be 0..12", r.id));
        }
    }
    let mut items: Vec<Assessed> = records
        .iter()
        .map(|record| {
            let risk = risk(record);
            let completeness = round2(record.metadata_fields as f64 / 12.0 * 100.0);
            let action = next_action(record);
            Assessed {
                detail: format!(
                    "{} · {} · condition {} · copies {} · {} · metadata {}/12 · next: {}",
                    record.format,
                    record.year,
                    fmt_num(record.condition),
                    record.copies,
                    if record.digitized { "digitized" } else { "not digitized" },
                    record.metadata_fields,
                    action
                ),
                record: record.clone(),
                risk,
                label: band(risk),
                action,
                completeness,
            }
        })
        .collect();
    items.sort_by(|a, b| {
        b.risk
            .partial_cmp(&a.risk)
            .unwrap()
            .then_with(|| a.record.id.cmp(&b.record.id))
    });
    let count = items.len();
    let mean = |xs: &[f64]| round2(xs.iter().sum::<f64>() / xs.len() as f64);
    Ok(Summary {
        urgent: items.iter().filter(|i| i.label == "urgent").count(),
        soon: items.iter().filter(|i| i.label == "soon").count(),
        stable: items.iter().filter(|i| i.label == "stable").count(),
        mean_risk: mean(&items.iter().map(|i| i.risk).collect::<Vec<_>>()),
        mean_completeness: mean(&items.iter().map(|i| i.completeness).collect::<Vec<_>>()),
        digitized_pct: round2(
            items.iter().filter(|i| i.record.digitized).count() as f64 / count as f64 * 100.0,
        ),
        top_id: items[0].record.id.clone(),
        top_title: items[0].record.title.clone(),
        count,
        items,
    })
}

pub fn fmt_num(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n:.2}")
    }
}

fn req_str(obj: &Value, key: &str) -> Result<String, String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing string field: {key}"))
}
fn req_num(obj: &Value, key: &str) -> Result<f64, String> {
    obj.get(key)
        .and_then(Value::as_num)
        .ok_or_else(|| format!("missing numeric field: {key}"))
}

pub fn parse_records(input: &str) -> Result<Vec<Record>, String> {
    let value = crate::json::parse(input)?;
    let arr = match &value {
        Value::Arr(a) => a.clone(),
        Value::Obj(_) => value
            .get("records")
            .and_then(Value::as_arr)
            .cloned()
            .ok_or("input must be an array or {records:[...]}")?,
        _ => return Err("input must be an array or {records:[...]}".into()),
    };
    arr.iter()
        .map(|obj| {
            Ok(Record {
                id: req_str(obj, "id")?,
                title: req_str(obj, "title")?,
                year: req_num(obj, "year")? as i64,
                format: req_str(obj, "format")?,
                condition: req_num(obj, "condition")?,
                copies: req_num(obj, "copies")? as i64,
                digitized: obj
                    .get("digitized")
                    .and_then(Value::as_bool)
                    .ok_or("missing boolean field: digitized")?,
                metadata_fields: req_num(obj, "metadataFields")? as i64,
            })
        })
        .collect()
}

pub fn demo_records() -> Vec<Record> {
    let mk = |id: &str, title: &str, year: i64, format: &str, condition: f64,
              copies: i64, digitized: bool, metadata_fields: i64| Record {
        id: id.into(),
        title: title.into(),
        year,
        format: format.into(),
        condition,
        copies,
        digitized,
        metadata_fields,
    };
    vec![
        mk("R1", "Programme, opening night 1957", 1957, "paper", 48.0, 1, false, 7),
        mk("R2", "Rehearsal tape, reel 3", 1974, "tape", 35.0, 0, false, 4),
        mk("R3", "Cast photograph, silver print", 1963, "photo", 72.0, 2, true, 10),
        mk("R4", "Costume sketch, ink", 1981, "paper", 88.0, 3, true, 12),
        mk("R5", "Velvet curtain fragment", 1938, "textile", 41.0, 1, false, 5),
        mk("R6", "Digital prompt book (PDF)", 2019, "digital", 96.0, 4, true, 11),
        mk("R7", "Poster, street theatre 1983", 1983, "paper", 67.0, 2, false, 8),
        mk("R8", "Radio drama master tape", 1952, "tape", 29.0, 1, false, 6),
    ]
}

pub fn summary_json(s: &Summary) -> String {
    let items: Vec<String> = s
        .items
        .iter()
        .map(|i| {
            format!(
                "{{\"id\":\"{}\",\"title\":\"{}\",\"year\":{},\"format\":\"{}\",\"condition\":{},\"copies\":{},\"digitized\":{},\"metadataFields\":{},\"score\":{},\"label\":\"{}\",\"action\":\"{}\",\"completeness\":{},\"detail\":\"{}\"}}",
                escape(&i.record.id),
                escape(&i.record.title),
                i.record.year,
                escape(&i.record.format),
                fmt_num(i.record.condition),
                i.record.copies,
                i.record.digitized,
                i.record.metadata_fields,
                fmt_num(i.risk),
                i.label,
                i.action,
                fmt_num(i.completeness),
                escape(&i.detail),
            )
        })
        .collect();
    format!(
        "{{\"agente\":\"ara1347\",\"referenceDate\":\"2026-12-17\",\"items\":[{}],\"summary\":{{\"count\":{},\"urgent\":{},\"soon\":{},\"stable\":{},\"meanScore\":{},\"meanCompleteness\":{},\"digitizedPct\":{},\"topId\":\"{}\",\"topTitle\":\"{}\"}}}}",
        items.join(","),
        s.count,
        s.urgent,
        s.soon,
        s.stable,
        fmt_num(s.mean_risk),
        fmt_num(s.mean_completeness),
        fmt_num(s.digitized_pct),
        escape(&s.top_id),
        escape(&s.top_title),
    )
}
