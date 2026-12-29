//! Read regular blobs by object ID, never checking out or executing project files.
use crate::language;
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeMap, HashMap},
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

#[derive(PartialEq, Eq)]
pub struct Blob {
    pub lang: &'static str,
    pub html: bool,
    oid: String,
}

fn git(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git").args(args).output()?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args[0],
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

pub fn snapshot(reference: &str) -> Result<BTreeMap<Vec<u8>, Blob>> {
    ensure!(
        !reference.starts_with('-') && !reference.is_empty(),
        "invalid revision"
    );
    let mut files = BTreeMap::new();
    let listing = git(&["ls-tree", "-rz", reference])?;
    for entry in listing.split(|&b| b == 0).filter(|s| s.starts_with(b"100")) {
        let index = entry
            .iter()
            .position(|&b| b == b'\t')
            .context("missing Git path")?;
        let meta = std::str::from_utf8(&entry[..index])?;
        let path = &entry[index + 1..];
        let name = String::from_utf8_lossy(path);
        if let Some(lang) = language::identify(&name, meta.starts_with("100755 ")) {
            let oid = meta
                .split_whitespace()
                .nth(2)
                .context("missing blob ID")?
                .to_owned();
            files.insert(
                path.to_vec(),
                Blob {
                    lang,
                    html: name.to_ascii_lowercase().ends_with(".html"),
                    oid,
                },
            );
        }
    }
    Ok(files)
}

pub fn renames(base: &str, head: &str) -> Result<HashMap<Vec<u8>, Vec<u8>>> {
    let mut map = HashMap::new();
    let data = git(&[
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--name-status",
        "-z",
        "-M",
        base,
        head,
        "--",
    ])?;
    let mut fields = data.split(|&b| b == 0).filter(|f| !f.is_empty());
    while let Some(status) = fields.next() {
        let old = fields.next().context("missing diff path")?;
        if status.starts_with(b"R") {
            let new = fields.next().context("missing rename destination")?;
            map.insert(new.to_vec(), old.to_vec());
        }
    }
    Ok(map)
}

pub struct Batch {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Batch {
    pub fn open() -> Result<Self> {
        let mut child = Command::new("git")
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        })
    }
    pub fn read(&mut self, blob: &Blob) -> Result<Vec<u8>> {
        writeln!(self.input, "{}", blob.oid)?;
        self.input.flush()?;
        let mut header = String::new();
        self.output.read_line(&mut header)?;
        let mut fields = header.split_whitespace();
        ensure!(
            fields.next() == Some(&blob.oid) && fields.next() == Some("blob"),
            "expected regular Git blob"
        );
        let size = fields.next().context("missing size")?.parse::<usize>()?;
        let mut data = vec![0; size];
        self.output.read_exact(&mut data)?;
        let mut end = [0];
        self.output.read_exact(&mut end)?;
        ensure!(end == *b"\n", "incomplete Git blob");
        Ok(data)
    }
    pub fn finish(mut self) -> Result<()> {
        drop(self.input);
        ensure!(self.child.wait()?.success(), "Git blob read failed");
        Ok(())
    }
}
