//! Recognize multiline Nu definitions, ignoring quoted braces and comments.
use crate::{metrics::Finding, shape};

#[derive(Default)]
struct Block {
    quote: Option<char>,
    depth: usize,
    started: bool,
}

impl Block {
    fn scan(&mut self, line: &str) {
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match self.quote {
                Some('"') if c == '\\' => {
                    chars.next();
                }
                Some(active) if c == active => self.quote = None,
                Some(_) => {}
                None => match c {
                    '"' | '\'' | '`' => self.quote = Some(c),
                    '#' => break,
                    '{' => {
                        self.started = true;
                        self.depth += 1;
                    }
                    '}' => self.depth = self.depth.saturating_sub(1),
                    _ => {}
                },
            }
        }
    }
}

fn definition(line: &str) -> Option<&str> {
    let command = line
        .trim_start()
        .strip_prefix("export ")
        .unwrap_or(line.trim_start());
    command
        .strip_prefix("def ")?
        .split_whitespace()
        .find(|word| !word.starts_with('-'))
}

pub fn measure(data: &str, rows: &mut Vec<Finding>) {
    let mut block = Block::default();
    let mut current = None;
    for (index, line) in data.lines().enumerate() {
        if current.is_none() && block.quote.is_none() && block.depth == 0 {
            current = definition(line).map(|name| (index, name));
            block.started = false;
        }
        block.scan(line);
        if block.started
            && block.depth == 0
            && let Some((start, name)) = current.take()
        {
            shape::check(rows, "nu-body", name, index - start + 1, start + 1);
        }
    }
}
