use super::Repo;

fn body(name: &str, lines: usize) -> String {
    format!("fn {name}() {{\n{}}}", "\n".repeat(lines - 2))
}

#[test]
fn limits_are_inclusive_and_count_unterminated_lines() {
    let repo = Repo::new();
    repo.file("ok.sql", &"x\n".repeat(200));
    repo.file("long.sql", &("x\n".repeat(200) + "x"));
    for n in [60, 61] {
        repo.file(&format!("body-{n}.rs"), &body("f", n));
    }
    for n in [15, 16] {
        let calls = "foo()?;".repeat(n);
        repo.file(&format!("calls-{n}.rs"), &format!("fn f(){{{calls}}}"));
    }
    for n in [4, 5] {
        repo.file(
            &format!("depth-{n}.rs"),
            &format!("fn f(){{{}{}", "if a {".repeat(n), "}".repeat(n + 1)),
        );
    }
    repo.commit();
    let report = repo.scan(&[], 0);
    assert!(
        report.starts_with("Checked 8 files. Found 4 violations."),
        "{report}"
    );
    for expected in [
        "file 201 > 200",
        "body 61 > 60",
        "decisions 16 > 15",
        "depth 5 > 4",
    ] {
        assert!(report.contains(expected), "{report}");
    }
}

#[test]
fn grammar_coverage() {
    let samples = [
        ("rs", "fn f() { %s }"),
        ("kt", "fun f() { %s }"),
        ("swift", "func f() { %s }"),
        ("c", "int f(void) { %s }"),
        ("cpp", "void f() { %s }"),
        ("cs", "class A { void F() { %s } }"),
        ("java", "class A { void f() { %s } }"),
        ("py", "def f():\n%s    pass"),
        ("sh", "f() { %s true; }"),
        ("js", "const f = () => { %s }"),
        ("ts", "function f() { %s }"),
        ("tsx", "function f() { %s return <div/>; }"),
        ("qml", "Item { function f() { %s } }"),
        ("nix", "{ f = x: %s x; }"),
        ("go", "package main\nfunc f() { %s }"),
        ("lua", "function f() %s end"),
        ("rb", "def f %s end"),
        ("php", "<?php function f() { %s }"),
        ("scala", "object A { def f() = { %s } }"),
    ];
    let repo = Repo::new();
    for (ext, template) in samples {
        repo.file(
            &format!("x.{ext}"),
            &template.replace("%s", &"\n".repeat(62)),
        );
    }
    repo.commit();
    let report = repo.scan(&[], 0);
    for (ext, _) in samples {
        let path = format!("'x.{ext}':");
        assert!(
            report
                .lines()
                .any(|line| line.contains(&path) && line.contains(" body ")),
            "{ext}: {report}"
        );
    }
}

#[test]
fn debt_only_follows_matching_functions() {
    let repo = Repo::new();
    repo.file("main.rs", &body("a", 80));
    repo.commit();
    for (name, lines, expected) in [("a", 79, 0), ("a", 81, 1), ("b", 65, 1)] {
        repo.file("main.rs", &body(name, lines));
        repo.commit();
        repo.diff(expected);
    }
}

#[test]
fn rename_with_spaces_preserves_existing_debt() {
    let repo = Repo::new();
    repo.file("old name.py", &"# old\n".repeat(210));
    repo.commit();
    repo.git(&["mv", "old name.py", "new name.py"]);
    for (length, expected) in [(210, 0), (209, 0), (211, 1)] {
        repo.file("new name.py", &("# old\n".repeat(length - 1) + "# edit\n"));
        repo.commit();
        let report = repo.diff(expected);
        assert!(report.contains("Checked 1 files"));
        assert!(!report.contains("use Rust"));
    }
}

#[test]
fn authored_rust_templates_use_the_rust_grammar_and_ordinary_limits() {
    let repo = Repo::new();
    repo.file("ok.rs.in", &body("render", 60));
    repo.file("nested.RS.IN", "fn page() {}");
    repo.commit();
    repo.file("ok.rs.in", &body("render", 61));
    repo.file(
        "nested.RS.IN",
        &format!("fn page() {{ {} }}", "next()?;".repeat(16)),
    );
    repo.file("large.rs.in", &"// blank\n".repeat(201));
    repo.file(
        "deep.rs.in",
        &format!("fn deep(){{{}{}", "if a {".repeat(5), "}".repeat(6)),
    );
    repo.file("generated/ignored.rs.in", &body("skip", 100));
    repo.file(
        "bindings.rs.in",
        &format!("// @generated\n{}", body("skip", 100)),
    );
    repo.file("data.in", &"anything\n".repeat(201));
    repo.commit();
    let report = repo.diff(1);
    for expected in [
        "Checked 4 files. Found 5 violations.",
        "'nested.RS.IN':1 '' width 142 > 120",
        "'ok.rs.in':1 'render' body 61 > 60",
        "'nested.RS.IN':1 'page' decisions 16 > 15",
        "'large.rs.in':1 '' file 201 > 200",
        "'deep.rs.in':1 'deep' depth 5 > 4",
        "Skipped generated file 'bindings.rs.in'",
    ] {
        assert!(report.contains(expected), "{report}");
    }
    repo.file("ok.rs.in", &body("render", 60));
    repo.commit();
    repo.diff(0);
}
