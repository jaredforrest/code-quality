use crate::{
    language,
    syntax::{blocks, branches, closures, functions, multi},
};
use anyhow::{Context, Result};
use std::collections::HashMap;
use tree_sitter::{Node, Parser};

pub type Finding = (&'static str, String, usize, usize);
pub fn limit(rule: &str) -> usize {
    match rule {
        "file" => 200,
        "width" => 120,
        "parameters" => 5,
        "booleans" => 1,
        "chain" => 8,
        "nu-file" => 80,
        "nu-body" => 30,
        "size" => 1_048_576,
        "duplicate" => 14,
        "body" => 60,
        "decisions" => 15,
        "depth" => 4,
        "unwrap" | "placeholder" | "unsafe" | "glob" | "ignored-test" | "blanket-allow" => 0,
        "rust-required" | "generated-transition" => 0,
        _ => unreachable!("unregistered rule"),
    }
}
pub type Parsers = HashMap<&'static str, Parser>;

pub fn findings(
    parsers: &mut Parsers,
    lang: &'static str,
    data: &[u8],
    test: bool,
) -> Result<Vec<Finding>> {
    let mut rows = Vec::new();
    let kind = crate::policy::resolve(lang, data);
    if kind == "data" {
        return Ok(rows);
    }
    let grammar = crate::policy::grammar(kind);
    crate::shape::lines(kind, data, &mut rows);
    if grammar != "lines" {
        let parser = parsers.entry(grammar).or_default();
        if parser.language().is_none() {
            parser.set_language(&language::grammar(grammar))?;
        }
        let tree = parser
            .parse(data, None)
            .context("Tree-sitter did not return a syntax tree")?;
        measure(tree.root_node(), data, &mut rows, kind);
        if kind == "rust" {
            crate::rust::audit(tree.root_node(), data, test, &mut rows);
        }
    }
    if let Some(rule) = crate::policy::restriction(kind) {
        rows.push((rule, kind.to_owned(), 1, 1));
    }
    Ok(rows)
}

fn measure(root: Node, data: &[u8], rows: &mut Vec<Finding>, kind: &str) {
    let mut stack = vec![root];
    let mut cursor = root.walk();
    while let Some(node) = stack.pop() {
        let index = stack.len();
        stack.extend(node.named_children(&mut cursor));
        stack[index..].reverse();
        crate::shape::chain(node, rows);
        if kind == "nix" {
            crate::embedded::nix(node, data, rows);
        }
        if !functions(node.kind()) && !closures(node.kind()) {
            continue;
        }
        let start = node.start_position().row + 1;
        crate::shape::parameters(node, data, &label(node, data), rows);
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
