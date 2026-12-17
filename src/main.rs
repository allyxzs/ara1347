//! CLI + local server of ARA 1347 Theatre Archive (Arquivo de Teatro).
//!   bin/ara1347 demo [--lang en|pt|es]
//!   bin/ara1347 archive exemplo/registros.json [--lang en|pt|es]
//!   bin/ara1347 grafico [file.svg]
//!   bin/ara1347 serve
//!   bin/ara1347 --version
use ara1347::grafico::chart_svg;
use ara1347::nucleo::{assess, demo_records, parse_records, summary_json, Summary};
use ara1347::web::PAGE;
use std::io::{Read, Write};
use std::net::TcpListener;

fn show(s: &Summary, lang: &str) {
    let title = match lang {
        "pt" => "ARA 1347 Arquivo de Teatro — demo (registros fictícios) (2026-12-17)",
        "es" => "ARA 1347 Archivo de Teatro — demo (registros ficticios) (2026-12-17)",
        _ => "ARA 1347 Theatre Archive — demo (fictional records) (2026-12-17)",
    };
    println!("{title}");
    println!(
        "Records: {} · Urgent: {} · Soon: {} · Stable: {} · Mean risk: {:.2}",
        s.count, s.urgent, s.soon, s.stable, s.mean_risk
    );
    println!(
        "Metadata completeness: {:.2}% · Digitized: {:.2}%",
        s.mean_completeness, s.digitized_pct
    );
    println!();
    for i in &s.items {
        println!(
            "  {:<4} {:<36} risk {:>6.2}  {:<7} next: {:<9} {} {}",
            i.record.id, i.record.title, i.risk, i.label, i.action, i.record.format, i.record.year
        );
    }
    println!("\nRiskiest: {} — {}", s.top_id, s.top_title);
}

fn respond(stream: &mut std::net::TcpStream, code: &str, ctype: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {code}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn serve() {
    let listener = TcpListener::bind("127.0.0.1:13470").expect("bind 127.0.0.1:13470");
    println!("ARA 1347 Theatre Archive 1.0.0 at http://127.0.0.1:13470/ (local only)");
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut raw: Vec<u8> = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&raw);
            if let Some(pos) = text.find("\r\n\r\n") {
                let want: usize = text[..pos]
                    .lines()
                    .find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok())
                    })
                    .unwrap_or(0);
                if raw.len() >= pos + 4 + want {
                    break;
                }
            }
            if raw.len() > 1_000_000 {
                break;
            }
        }
        let req = String::from_utf8_lossy(&raw).to_string();
        let first = req.lines().next().unwrap_or("").to_string();
        if first.starts_with("GET /api/health") {
            respond(&mut stream, "200 OK", "application/json",
                    "{\"ok\":true,\"agente\":\"ara1347\",\"porta\":13470}");
        } else if first.starts_with("GET /api/demo") {
            let s = assess(&demo_records()).unwrap();
            respond(&mut stream, "200 OK", "application/json", &summary_json(&s));
        } else if first.starts_with("POST /api/archive") {
            let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
            match parse_records(body).and_then(|r| assess(&r)) {
                Ok(s) => respond(&mut stream, "200 OK", "application/json", &summary_json(&s)),
                Err(e) => respond(
                    &mut stream,
                    "400 Bad Request",
                    "application/json",
                    &format!("{{\"ok\":false,\"error\":\"{}\"}}", ara1347::json::escape(&e)),
                ),
            }
        } else if first.starts_with("GET / ") || first.starts_with("GET /index") {
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE);
        } else {
            respond(&mut stream, "404 Not Found", "application/json",
                    "{\"ok\":false,\"error\":\"not found\"}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lang = args
        .windows(2)
        .find(|w| w[0] == "--lang")
        .map(|w| w[1].as_str())
        .unwrap_or("en");
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("demo");
    match cmd {
        "--version" | "version" => println!("ara1347 1.0.0"),
        "demo" => {
            let s = assess(&demo_records()).unwrap();
            if args.iter().any(|a| a == "--json") {
                println!("{}", summary_json(&s));
            } else {
                show(&s, lang);
            }
        }
        "archive" | "arquivar" => {
            let path = match args.get(1) {
                Some(p) => p,
                None => {
                    eprintln!("usage: ara1347 archive exemplo/registros.json");
                    std::process::exit(2);
                }
            };
            let raw = std::fs::read_to_string(path).unwrap_or_else(|e| {
                eprintln!("error: {e}");
                std::process::exit(1);
            });
            match parse_records(&raw).and_then(|r| assess(&r)) {
                Ok(s) => {
                    if args.iter().any(|a| a == "--json") {
                        println!("{}", summary_json(&s));
                    } else {
                        show(&s, lang);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        "grafico" => {
            let out = args.get(1).map(|s| s.as_str());
            match out {
                Some(path) => {
                    std::fs::write(path, chart_svg()).expect("write chart");
                    println!("wrote {path}");
                }
                None => print!("{}", chart_svg()),
            }
        }
        "serve" => serve(),
        _ => {
            eprintln!("commands: demo | archive <file.json> | grafico [out.svg] | serve | --version [--lang en|pt|es]");
            std::process::exit(2);
        }
    }
}
