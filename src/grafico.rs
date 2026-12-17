//! Deterministic SVG chart of the demo preservation risk.
use crate::nucleo::{assess, demo_records};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn chart_svg() -> String {
    let summary = assess(&demo_records()).expect("demo records are valid");
    let row_h = 34;
    let top = 64;
    let width = 860;
    let height = top + summary.items.len() * row_h + 28;
    let mut rows = String::new();
    for (idx, item) in summary.items.iter().enumerate() {
        let y = top + idx * row_h;
        let bw = (item.risk / 100.0 * 420.0).round() as i64;
        let fill = match item.label {
            "urgent" => "#f87171",
            "soon" => "#f5c542",
            _ => "#34d399",
        };
        rows.push_str(&format!(
            "<text x=\"24\" y=\"{}\" fill=\"#dff5e9\" font-size=\"14\">{}</text><rect x=\"380\" y=\"{}\" width=\"{}\" height=\"18\" rx=\"9\" fill=\"{}\"/><text x=\"{}\" y=\"{}\" fill=\"#a3e635\" font-size=\"14\" font-weight=\"bold\">{:.2}</text>\n",
            y + 16,
            esc(&item.record.title),
            y,
            bw,
            fill,
            392 + bw,
            y + 15,
            item.risk,
        ));
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"ARA 1347 preservation risk\">\n<rect width=\"{width}\" height=\"{height}\" rx=\"18\" fill=\"#071a12\"/>\n<text x=\"24\" y=\"38\" fill=\"#f4f1ea\" font-size=\"22\" font-weight=\"bold\">ARA 1347 · Theatre Archive — preservation risk (demo)</text>\n{rows}</svg>\n"
    )
}
