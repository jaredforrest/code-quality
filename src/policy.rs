//! Recognize interpreters even for sourced files without an executable bit.
use std::path::Path;

pub fn extra(ext: &str) -> Option<&'static str> {
    Some(match ext.to_ascii_lowercase().as_str() {
        "awk" | "gawk" => "awk",
        "pl" | "pm" | "perl" => "perl",
        "bat" | "cmd" => "batch",
        "ps1" | "psm1" | "psd1" => "powershell",
        "bashrc" | "zsh" | "ksh" | "fish" | "dash" => "bash",
        "nu" => "nushell",
        "zig" | "dart" | "ex" | "exs" | "hs" | "r" | "fs" | "clj" | "m" | "mm" | "vue"
        | "svelte" | "groovy" | "jl" | "vbs" | "coffee" => "unsupported",
        _ => return None,
    })
}

pub fn interpreter(first: &str) -> Option<&'static str> {
    let mut words = first.strip_prefix("#!")?.split_whitespace();
    let mut name = words.next()?.rsplit('/').next()?;
    if name == "env" || name == "busybox" {
        name = words.find(|word| !word.starts_with('-') && !word.contains('='))?;
    }
    let name = Path::new(name).file_name()?.to_str()?;
    runtime(name)
}

fn runtime(name: &str) -> Option<&'static str> {
    Some(
        match name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') {
            "sh" | "bash" | "dash" | "zsh" | "ksh" | "ash" | "fish" => "bash",
            "python" | "pypy" => "python",
            "node" | "nodejs" => "javascript",
            "perl" => "perl",
            "awk" | "gawk" | "mawk" => "awk",
            "pwsh" | "powershell" => "powershell",
            "nu" => "nushell",
            "ruby" | "php" | "lua" => "unsupported",
            _ => return None,
        },
    )
}

pub fn resolve(lang: &'static str, data: &[u8]) -> &'static str {
    let text = String::from_utf8_lossy(&data[..data.len().min(1024)]);
    let first = text.lines().next().unwrap_or_default();
    let detected = interpreter(first);
    if detected == Some("python") {
        return "python";
    }
    if lang != "script" {
        return lang;
    }
    if let Some(kind) = detected {
        return kind;
    }
    let start = text
        .lines()
        .map(str::trim)
        .find(|s| !s.is_empty() && !s.starts_with('#'));
    match start {
        Some("set -eu" | "set -e" | "set -eux" | "set -euo pipefail") => "bash",
        _ if first.starts_with("#!") => "unsupported",
        _ => "data",
    }
}

pub fn grammar(lang: &'static str) -> &'static str {
    match lang {
        "translation" | "awk" | "perl" | "batch" | "powershell" | "unsupported" | "nushell" => {
            "lines"
        }
        other => other,
    }
}

pub fn restriction(lang: &str) -> Option<&'static str> {
    match lang {
        "rust" | "typescript" | "tsx" | "kotlin" | "swift" | "nix" | "qmljs" | "nushell"
        | "translation" | "lines" => None,
        "python" | "c" | "cpp" => Some("rust-required"),
        _ => Some("language"),
    }
}
