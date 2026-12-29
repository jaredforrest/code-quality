use super::Repo;
use std::os::unix::fs::symlink;

#[test]
fn excluded_paths_and_symlinks_are_never_followed() {
    let repo = Repo::new();
    for path in [
        "vendor/a.rs",
        "generated/a.c",
        "app/res/values-de/strings.xml",
        "docs/evidence.toml",
        "Cargo.lock",
        "image.png",
    ] {
        repo.file(path, &"x\n".repeat(220));
    }
    symlink("vendor/a.rs", repo.0.join("link.py")).unwrap();
    repo.file("src/build/tool.py", "");
    repo.executable("tools/check", "#!/usr/bin/pypy3");
    repo.commit();
    let report = repo.scan(&[], 0);
    assert!(
        report.starts_with("Checked 2 files. Found 2 violations."),
        "{report}"
    );
    assert!(report.contains("'tools/check': use Rust"));
    assert!(report.contains("'src/build/tool.py': use Rust"));
}

#[test]
fn language_policy_tracks_reintroductions_and_interpreter_changes() {
    let repo = Repo::new();
    repo.file("old.c", "int old;");
    repo.commit();
    repo.file("old.c", "int changed;");
    repo.file("vendor/lib.c", "int lib;");
    repo.file("generated.py", "# @generated");
    repo.file("tool.rs", "fn main() {}");
    repo.executable("run", "#!/bin/sh");
    repo.commit();
    repo.diff(0);
    repo.executable("run", "#!/usr/bin/env -S python3 -B");
    for name in ["a.c", "b.h", "c.py", "d.pyi", "e.pyw"] {
        repo.file(name, "");
    }
    repo.commit();
    let report = repo.diff(1);
    for name in ["a.c", "b.h", "c.py", "d.pyi", "e.pyw", "run"] {
        assert!(report.contains(&format!("'{name}': use Rust")), "{report}");
    }
    assert_eq!(report.matches("use Rust").count(), 6);
    repo.git(&["rm", "-q", "old.c"]);
    repo.commit();
    repo.diff(0);
    repo.file("old.c", "int changed;");
    repo.commit();
    assert!(repo.diff(1).contains("'old.c': use Rust"));
}

#[test]
fn identical_blob_renamed_across_languages_is_still_checked() {
    let repo = Repo::new();
    repo.file("placeholder.rs", "");
    repo.commit();
    repo.git(&["mv", "placeholder.rs", "source.py"]);
    repo.commit();
    assert!(repo.diff(1).contains("'source.py': use Rust"));
}
