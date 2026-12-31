mod audit;
mod duplicates;
mod embedded;
mod generated;
mod git;
mod language;
mod metrics;
mod nushell;
mod policy;
mod push;
mod review;
mod rust;
mod shape;
mod syntax;

use anyhow::{Context, Result, bail};
use std::process::ExitCode;

// Keep Git's arbitrary path bytes distinct, including invalid UTF-8.
fn quote(bytes: &[u8], json: bool) -> String {
    let delimiter = if json { '"' } else { '\'' };
    let mut output = delimiter.to_string();
    for chunk in bytes.utf8_chunks() {
        if json {
            // INVARIANT: encoding a valid string to an in-memory JSON string cannot fail.
            let escaped = serde_json::to_string(chunk.valid()).unwrap();
            output.push_str(&escaped[1..escaped.len() - 1]);
        } else {
            output.extend(chunk.valid().chars().flat_map(char::escape_debug));
        }
        for byte in chunk.invalid() {
            if json {
                output.push_str(&format!("\\udc{byte:02x}"));
            } else {
                output.push_str(&format!("\\x{byte:02x}"));
            }
        }
    }
    output.push(delimiter);
    output
}

fn json(report: &audit::Report) {
    let review = review_json(report);
    let issues = report
        .issues
        .iter()
        .map(|(path, (rule, name, value, line))| {
            let name = quote(name.as_bytes(), true);
            format!(
                "[{}, \"{rule}\", {name}, {value}, {line}]",
                quote(path, true)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let generated = report
        .generated
        .iter()
        .map(|path| quote(path, true))
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "{{\"files\": {}, \"issues\": [{issues}], \"generated\": [{generated}]{review}}}",
        report.files
    );
}

fn text(report: &audit::Report) {
    println!(
        "Checked {} files. Found {} violations.",
        report.files,
        report.issues.len()
    );
    for (path, (rule, _, _, line), reason) in &report.accepted {
        println!(
            "  Accepted {}:{line} {rule}. {}",
            quote(path, false),
            reason.description()
        );
    }
    for path in &report.generated {
        println!("  Skipped generated file {}", quote(path, false));
    }
    for (path, (rule, name, value, line)) in &report.issues {
        let path = quote(path, false);
        if *rule == "language" {
            println!(
                "  {path}: replace {name} with Rust, Nix, Nushell or TypeScript as appropriate"
            );
            continue;
        }
        if *rule == "cargo-artifact" {
            println!("  {path}: remove the Cargo build output from Git");
        } else if *rule == "rust-required" {
            let name = if name == "cpp" { "C++" } else { name };
            println!("  {path}: use Rust for new {name} sources and headers");
        } else {
            println!(
                "  {path}:{line} {} {rule} {value} > {}",
                quote(name.as_bytes(), false),
                metrics::limit(rule)
            );
        }
    }
}

fn run() -> Result<ExitCode> {
    let mut args = std::env::args().skip(1);
    let mut base = None;
    let mut head = "HEAD".to_owned();
    let mut as_json = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--pre-push" => return push::check(),
            "--help" | "-h" => {
                println!(
                    "Usage: code-quality [--base REF] [--head REF] [--json] or code-quality --pre-push"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => as_json = true,
            "--base" => base = Some(args.next().context("missing base")?),
            "--head" => head = args.next().context("missing head")?,
            _ if arg.starts_with("--base=") => base = Some(arg[7..].to_owned()),
            _ if arg.starts_with("--head=") => head = arg[7..].to_owned(),
            _ => bail!("unexpected argument {arg:?}"),
        }
    }
    let report = audit::run(base.as_deref(), &head)?;
    if as_json {
        json(&report)
    } else {
        text(&report)
    }
    Ok(ExitCode::from(u8::from(
        base.is_some() && !report.issues.is_empty(),
    )))
}

fn main() -> ExitCode {
    run().unwrap_or_else(|err| {
        eprintln!("code-quality: {err:#}");
        ExitCode::from(2)
    })
}

fn review_json(report: &audit::Report) -> String {
    if report.accepted.is_empty() {
        return String::new();
    }
    let rows = report
        .accepted
        .iter()
        .map(|(path, (rule, name, value, line), reason)| {
            serde_json::json!([
                String::from_utf8_lossy(path),
                rule,
                name,
                value,
                line,
                reason.description()
            ])
        })
        .collect::<Vec<_>>();
    let raw = report.issues.len() + rows.len();
    format!(
        ", \"accepted\": {}, \"raw_count\": {raw}",
        serde_json::Value::Array(rows)
    )
}
