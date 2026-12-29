use crate::{language, syntax::*};
use anyhow::{Context, Result};
use regex::bytes::Regex;
use std::{collections::HashMap, sync::LazyLock};
use tree_sitter::{Node, Parser};

pub type Finding = (&'static str, String, usize, usize);
pub fn limit(rule: &str) -> usize {
    match rule {
        "file" => 200,
        "body" => 60,
        "decisions" => 15,
        "depth" => 4,
        "rust-required" => 0,
        _ => unreachable!("unregistered rule"),
    }
}
pub type Parsers = HashMap<&'static str, Parser>;

static PYTHON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u)(?:^|[/\s])(?:python|pypy)[0-9.]*(?:\s|$)").unwrap());

fn interpreter(data: &[u8]) -> (&'static str, Option<&'static str>) {
    let header = data.split(|&ch| ch == b'\n').next().unwrap_or_default();
    let text = String::from_utf8_lossy(header);
    let grammar = if text.contains("python") {
        "python"
    } else if text.contains("sh") {
        "bash"
    } else {
        "lines"
    };
    (grammar, PYTHON.is_match(header).then_some("python"))
}

pub fn findings(parsers: &mut Parsers, lang: &'static str, data: &[u8]) -> Result<Vec<Finding>> {
    let mut rows = Vec::new();
    let (grammar, restricted) = match lang {
        "script" if !data.starts_with(b"#!") => return Ok(rows),
        _ if data.starts_with(b"#!") && interpreter(data).1.is_some() => ("python", Some("python")),
        "script" => interpreter(data),
        "python" | "c" | "cpp" => (lang, Some(lang)),
        _ => (lang, None),
    };
    let count = data.iter().filter(|&&c| c == b'\n').count()
        + usize::from(!data.is_empty() && !data.ends_with(b"\n"));
    if count > limit("file") {
        rows.push(("file", String::new(), count, 1));
    }
    if grammar != "lines" {
        let parser = parsers.entry(grammar).or_default();
        if parser.language().is_none() {
            parser.set_language(&language::grammar(grammar))?;
        }
        let tree = parser
            .parse(data, None)
            .context("Tree-sitter did not return a syntax tree")?;
        measure(tree.root_node(), data, &mut rows);
    }
    if let Some(name) = restricted {
        rows.push(("rust-required", name.to_owned(), 1, 1));
    }
    Ok(rows)
}

fn measure(root: Node, data: &[u8], rows: &mut Vec<Finding>) {
    let mut stack = vec![root];
    let mut cursor = root.walk();
    while let Some(node) = stack.pop() {
        let index = stack.len();
        stack.extend(node.named_children(&mut cursor));
        stack[index..].reverse();
        if !functions(node.kind()) && !closures(node.kind()) {
            continue;
        }
        let start = node.start_position().row + 1;
        let length = node.end_position().row + 2 - start;
        let (decisions, depth) = complexity(node);
        for (rule, value) in [("body", length), ("decisions", decisions), ("depth", depth)] {
            if value > limit(rule) {
                rows.push((rule, label(node, data), value, start));
            }
        }
    }
}

fn label(node: Node, data: &[u8]) -> String {
    let mut name = node.child_by_field_name("name");
    let mut decl = node.child_by_field_name("declarator");
    while let Some(d) = decl {
        name = Some(d);
        decl = d.child_by_field_name("declarator");
    }
    if name.is_none() && functions(node.kind()) {
        name = node
            .named_children(&mut node.walk())
            .find(|child| child.kind() == "simple_identifier");
    }
    match name {
        Some(n) => {
            let bytes = &data[n.byte_range()];
            String::from_utf8_lossy(&bytes[..bytes.len().min(100)]).into_owned()
        }
        None => "<anonymous>".into(),
    }
}
fn complexity(root: Node) -> (usize, usize) {
    let mut stack = vec![(root, 0)];
    let (mut decisions, mut depth) = (0, 0);
    let mut cursor = root.walk();
    while let Some((node, mut level)) = stack.pop() {
        let kind = node.kind();
        if node != root && functions(kind) {
            continue;
        }
        if blocks(kind) || branches(kind) || matches!(kind, "&&" | "||" | "and" | "or") {
            decisions += 1;
        }
        if blocks(kind) || multi(kind) || closures(kind) {
            level += 1;
            depth = depth.max(level);
        }
        stack.extend(node.children(&mut cursor).map(|c| (c, level)));
    }
    (decisions, depth)
}
