//! Look inside HTML scripts and Nix script builders without executing either.
use crate::metrics::Finding;
use html5gum::{DefaultEmitter, Token, Tokenizer};

fn executable(mime: &[u8]) -> bool {
    let key = mime
        .split(|&b| b == b';')
        .next()
        .unwrap_or_default()
        .trim_ascii();
    [
        b"".as_slice(),
        b"module",
        b"text/javascript",
        b"application/javascript",
        b"text/ecmascript",
        b"application/ecmascript",
    ]
    .iter()
    .any(|v| key.eq_ignore_ascii_case(v))
}

pub fn html(data: &[u8], rows: &mut Vec<Finding>) {
    let mut emitter = DefaultEmitter::<()>::default();
    emitter.naively_switch_states(true);
    let mut script = false;
    for token in Tokenizer::new_with_emitter(data, emitter).flatten() {
        match token {
            Token::StartTag(tag) if tag.name.as_slice() == b"script" => {
                let ty = tag
                    .attributes
                    .get(b"type".as_slice())
                    .map(|v| v.value.as_slice())
                    .unwrap_or_default();
                script = executable(ty) && !tag.attributes.contains_key(b"src".as_slice());
            }
            Token::String(s) if script && script_body(&s.value) => {
                rows.push(("language", "inline JavaScript".into(), 1, 1));
                script = false;
            }
            Token::EndTag(tag) if tag.name.as_slice() == b"script" => script = false,
            _ => {}
        }
    }
}

pub fn nix(node: tree_sitter::Node, data: &[u8], rows: &mut Vec<Finding>) {
    if node.kind() != "identifier"
        || !matches!(
            node.parent().map(|p| p.kind()),
            Some("attrpath" | "variable_expression")
        )
    {
        return;
    }
    let key = &data[node.byte_range()];
    let language = match key {
        b"writeShellScript" | b"writeShellScriptBin" | b"writeShellApplication" => {
            "Nix shell builder"
        }
        b"writePython3" | b"writePython3Bin" | b"writePython2" => "Nix Python builder",
        _ => return,
    };
    rows.push((
        "language",
        language.to_owned(),
        1,
        node.start_position().row + 1,
    ));
}

// Empty build substitution slots are comments. A second token after the
// placeholder is authored script and remains subject to the language policy.
fn script_body(bytes: &[u8]) -> bool {
    let mut rest = bytes.trim_ascii();
    while let Some(body) = rest.strip_prefix(b"/*") {
        let Some(end) = body.windows(2).position(|pair| pair == b"*/") else {
            return true;
        };
        rest = body[end + 2..].trim_ascii_start();
    }
    !rest.is_empty()
}
