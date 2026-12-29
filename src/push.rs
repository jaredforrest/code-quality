//! Check the actual outgoing tips, including pushes from detached HEAD.
use crate::{audit, text};
use anyhow::{Result, ensure};
use std::{
    io,
    process::{Command, ExitCode},
};

fn available(id: &str) -> Result<bool> {
    Ok(!id.bytes().all(|b| b == b'0')
        && Command::new("git")
            .args(["cat-file", "-e", &format!("{id}^{{commit}}")])
            .output()?
            .status
            .success())
}

pub fn check() -> Result<ExitCode> {
    for line in io::stdin().lines() {
        let line = line?;
        let parts: Vec<_> = line.split_whitespace().collect();
        ensure!(parts.len() == 4, "invalid pre-push input");
        let (head, branch, old) = (parts[1], parts[2], parts[3]);
        if !matches!(branch, "refs/heads/main" | "refs/heads/master") {
            continue;
        }
        for id in [head, old] {
            ensure!(
                matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid object ID"
            );
        }
        if head.bytes().all(|b| b == b'0') {
            continue;
        }
        let base = available(old)?.then_some(old);
        let report = audit::run(base, head)?;
        if !report.issues.is_empty() {
            eprintln!("Quality check failed for {branch}");
            text(&report);
            return Ok(ExitCode::FAILURE);
        }
    }
    Ok(ExitCode::SUCCESS)
}
