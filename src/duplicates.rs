//! Full-inventory comparison of consecutive code lines across files.
use crate::metrics::Finding;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};

const WINDOW: usize = 15;
#[derive(Default)]
pub struct Index {
    files: Vec<String>,
    first: HashMap<u64, (usize, usize)>,
    hash: RandomState,
}

impl Index {
    pub fn inspect(&mut self, path: &[u8], lang: &str, data: &[u8], rows: &mut Vec<Finding>) {
        if matches!(lang, "lines" | "script" | "asset") {
            return;
        }
        let file = self.files.len();
        self.files.push(String::from_utf8_lossy(path).into_owned());
        let lines: Vec<_> = data
            .split(|&b| b == b'\n')
            .map(|s| s.trim_ascii())
            .collect();
        let mut repeating = false;
        for (line, block) in lines.windows(WINDOW).enumerate() {
            let mut prior = None;
            if block.iter().all(|s| !s.is_empty()) {
                let key = self.hash.hash_one(block);
                let (other, origin) = *self.first.entry(key).or_insert((file, line));
                if file != other || line >= origin + WINDOW {
                    prior = Some((other, origin));
                }
            }
            if let Some((other, origin)) = prior
                && !repeating
            {
                let name = format!("{}:{}", self.files[other], origin + 1);
                rows.push(("duplicate", name, WINDOW, line + 1));
            }
            repeating = prior.is_some();
        }
    }
}
