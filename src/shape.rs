//! Source-level shape checks. Count declared inputs, excluding Rust receivers.
use crate::metrics::{Finding, limit};
use tree_sitter::Node;

pub fn check(rows: &mut Vec<Finding>, rule: &'static str, name: &str, value: usize, line: usize) {
    if value > limit(rule) {
        rows.push((rule, name.to_owned(), value, line));
    }
}

pub fn lines(kind: &str, data: &[u8], rows: &mut Vec<Finding>) {
    let source = String::from_utf8_lossy(data);
    if kind == "nushell" {
        crate::nushell::measure(&source, rows);
    }
    let mut count = 0;
    for (index, line) in source.lines().enumerate() {
        count += 1;
        if kind == "translation"
            && line.trim_start().starts_with("<string name=")
            && line.trim_end().ends_with("</string>")
        {
            continue;
        }
        if line.len() > limit("width") {
            check(rows, "width", "", line.chars().count(), index + 1);
        }
    }
    let rule = if kind == "nushell" { "nu-file" } else { "file" };
    check(rows, rule, "", count, 1);
}

fn list(kind: &str) -> bool {
    matches!(
        kind,
        "formal_parameters" | "function_value_parameters" | "parameters" | "closure_parameters"
    )
}

fn argument(node: &Node) -> bool {
    !matches!(
        node.kind(),
        "self_parameter" | "line_comment" | "block_comment" | "comment" | "attribute_item"
    )
}

fn boolean(node: Node, data: &[u8]) -> bool {
    let Some(ty) = node.child_by_field_name("type") else {
        return false;
    };
    let text = String::from_utf8_lossy(&data[ty.byte_range()]);
    matches!(
        text.trim_start_matches(':').trim(),
        "bool" | "boolean" | "Bool" | "Boolean"
    )
}

pub fn parameters(node: Node, data: &[u8], name: &str, rows: &mut Vec<Finding>) {
    let mut cursor = node.walk();
    let params = node
        .child_by_field_name("parameters")
        .or_else(|| node.named_children(&mut cursor).find(|n| list(n.kind())));
    let parent = params.unwrap_or(node);
    let declarations_only = params.is_none() || parent.kind() == "function_value_parameters";
    let args = parent
        .named_children(&mut cursor)
        .filter(|n| !declarations_only || n.kind() == "parameter")
        .filter(argument);
    let (mut total, mut flags) = (0, 0);
    for arg in args {
        total += 1;
        flags += usize::from(boolean(arg, data));
    }
    let line = node.start_position().row + 1;
    check(rows, "parameters", name, total, line);
    check(rows, "booleans", name, flags, line);
}

fn receiver(node: Node) -> Option<Node> {
    let callable = node.child_by_field_name("function")?;
    match callable.kind() {
        "field_expression" => callable.child_by_field_name("value"),
        "member_expression" => callable.child_by_field_name("object"),
        _ => None,
    }
}

pub fn chain(mut node: Node, rows: &mut Vec<Finding>) {
    if node.kind() != "call_expression"
        || node.parent().is_some_and(|p| {
            matches!(p.kind(), "member_expression" | "field_expression")
                && p.parent().and_then(receiver) == Some(node)
        })
    {
        return;
    }
    let mut calls = 0;
    let start = node.start_position().row + 1;
    while let Some(inner) = receiver(node) {
        calls += 1;
        node = inner;
    }
    check(rows, "chain", "", calls, start);
}
