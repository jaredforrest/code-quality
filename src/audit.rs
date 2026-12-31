use crate::{
    generated,
    git::{self, Batch, Blob},
    metrics::{self, Finding, Parsers},
};
use anyhow::Result;
use std::{cmp::Reverse, collections::HashMap};

#[derive(Default)]
pub struct Report {
    pub files: usize,
    pub issues: Vec<(Vec<u8>, Finding)>,
    pub generated: Vec<Vec<u8>>,
}

// Match each previous violation only once, even for overloads and anonymous functions.
fn compare(old: Vec<Finding>, mut new: Vec<Finding>) -> Vec<Finding> {
    let mut prior = HashMap::new();
    for (rule, name, count, _) in old {
        prior
            .entry((rule, name))
            .or_insert_with(Vec::new)
            .push(count);
    }
    for values in prior.values_mut() {
        values.sort_unstable();
    }
    new.sort_by_key(|row| Reverse(row.2));
    new.retain(|(rule, name, count, _)| {
        let Some(values) = prior.get_mut(&(*rule, name.clone())) else {
            return true;
        };
        if values.last().is_some_and(|max| count <= max) {
            values.pop();
            return false;
        }
        true
    });
    new
}

fn scan(
    batch: &mut Batch,
    parsers: &mut Parsers,
    item: &Blob,
    index: Option<&mut crate::duplicates::Index>,
    path: &[u8],
) -> Result<Option<Vec<Finding>>> {
    if item.gradle_launcher(path) {
        return Ok(None);
    }
    if item.size > metrics::limit("size") {
        return Ok(Some(vec![("size", String::new(), item.size, 1)]));
    }
    if item.lang == "cargo-artifact" {
        return Ok(Some(vec![("cargo-artifact", String::new(), 1, 1)]));
    }
    let data = batch.read(item)?;
    if generated::skip(&data, item.html) {
        return Ok(None);
    }
    let mut rows = metrics::findings(parsers, item.lang, &data, item.test)?;
    if item.html {
        crate::embedded::html(&data, &mut rows);
    }
    if let Some(index) = index {
        index.inspect(path, item.lang, &data, &mut rows);
    }
    Ok(Some(rows))
}

pub fn run(base: Option<&str>, head: &str) -> Result<Report> {
    let after = git::snapshot(head)?;
    let (before, renamed) = match base {
        Some(reference) => (git::snapshot(reference)?, git::renames(reference, head)?),
        None => Default::default(),
    };
    let mut batch = Batch::open()?;
    let mut report = Report::default();
    let mut parsers = Parsers::new();
    let mut index = base.is_none().then(crate::duplicates::Index::default);
    for (path, current) in after {
        let prior = before.get(renamed.get(&path).unwrap_or(&path));
        if prior == Some(&current) {
            continue;
        }
        let old = match prior {
            Some(blob) => scan(&mut batch, &mut parsers, blob, None, &path)?,
            None => None,
        };
        let Some(rows) = scan(&mut batch, &mut parsers, &current, index.as_mut(), &path)? else {
            if old.is_some() && !current.gradle_launcher(&path) {
                report
                    .issues
                    .push((path.clone(), ("generated-transition", String::new(), 1, 1)));
            }
            report.generated.push(path);
            continue;
        };
        report.files += 1;
        report.issues.extend(
            compare(old.unwrap_or_default(), rows)
                .into_iter()
                .map(|row| (path.clone(), row)),
        );
    }
    batch.finish()?;
    Ok(report)
}
