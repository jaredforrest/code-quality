//! Inspect syntax nodes, not source-like text inside strings and comments.
use crate::metrics::Finding;
use tree_sitter::Node;

fn source<'a>(node: Node, data: &'a [u8]) -> &'a str {
    node.utf8_text(data).unwrap_or_default()
}

fn test_item(node: Node, data: &[u8]) -> bool {
    if !matches!(node.kind(), "mod_item" | "function_item") {
        return false;
    }
    let mut prior = node.prev_named_sibling();
    while let Some(attr) = prior.filter(|n| n.kind() == "attribute_item") {
        let text = source(attr, data).replace(' ', "");
        if matches!(
            text.as_str(),
            "#[test]" | "#[cfg(test)]" | "#[tokio::test]" | "#[async_std::test]"
        ) {
            return true;
        }
        prior = attr.prev_named_sibling();
    }
    false
}

fn classification(node: Node, data: &[u8], test: bool) -> Option<&'static str> {
    match node.kind() {
        "unsafe_block" => Some("unsafe"),
        "attribute_item" | "inner_attribute_item" => attr(source(node, data)),
        _ if test => None,
        "use_wildcard" => Some("glob"),
        "macro_invocation" => {
            let name = source(node.child_by_field_name("macro")?, data);
            matches!(name.rsplit("::").next()?, "todo" | "unimplemented" | "dbg")
                .then_some("placeholder")
        }
        "call_expression" => {
            let function = node.child_by_field_name("function")?;
            let field = source(function.child_by_field_name("field")?, data);
            matches!(field, "unwrap" | "expect" | "unwrap_err" | "expect_err").then_some("unwrap")
        }
        _ => None,
    }
}

fn attr(raw: &str) -> Option<&'static str> {
    let text = raw.replace(' ', "");
    if text == "#[ignore]" {
        return Some("ignored-test");
    }
    if text.contains("allow(")
        && ["warnings", "clippy::all", "unused"]
            .iter()
            .any(|lint| text.contains(&format!("allow({lint})")))
    {
        return Some("blanket-allow");
    }
    None
}

fn explained(rule: &str, node: Node, data: &[u8]) -> bool {
    let prefix = match rule {
        "unsafe" => "SAFETY:",
        "unwrap" => "INVARIANT:",
        _ => return false,
    };
    let preceding = &data[..node.start_byte()];
    let start = preceding.len().saturating_sub(768);
    let context = String::from_utf8_lossy(&preceding[start..]);
    context.lines().rev().take(4).any(|line| {
        line.trim()
            .strip_prefix("//")
            .and_then(|s| s.trim().strip_prefix(prefix))
            .is_some_and(|reason| !reason.trim().is_empty())
    })
}

pub fn audit(root: Node, data: &[u8], test: bool, rows: &mut Vec<Finding>) {
    let mut stack = vec![(root, test)];
    let mut cursor = root.walk();
    while let Some((node, inherited)) = stack.pop() {
        let is_test = inherited || test_item(node, data);
        if let Some(rule) = classification(node, data, is_test)
            && !explained(rule, node, data)
        {
            rows.push((rule, String::new(), 1, node.start_position().row + 1));
        }
        stack.extend(node.named_children(&mut cursor).map(|n| (n, is_test)));
    }
}
