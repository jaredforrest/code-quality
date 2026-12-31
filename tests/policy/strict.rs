use super::Repo;

#[test]
fn shape_limits_and_large_assets_are_inclusive() {
    let repo = Repo::new();
    repo.file(
        "test.rs",
        "fn x(a:bool,b:u8,c:u8,d:u8,e:u8){q.a().b().c().d().e().f().g().h();}",
    );
    repo.file("run.nu", &"\n".repeat(80));
    repo.file("asset.png", &"x".repeat(1_048_576));
    repo.file("text.ts", &"é".repeat(120));
    repo.commit();
    assert!(repo.scan(&[], 0).contains("Found 0 violations"));
    repo.file(
        "test.rs",
        "fn x(a:bool,b:bool,c:u8,d:u8,e:u8,f:u8){q.a().b().c().d().e().f().g().h().i();}",
    );
    repo.file("run.nu", &"\n".repeat(81));
    repo.file("asset.png", &"x".repeat(1_048_577));
    repo.file("text.ts", &"é".repeat(121));
    repo.commit();
    let report = repo.diff(1);
    for check in [
        "parameters 6",
        "booleans 2",
        "chain 9",
        "nu-file 81",
        "size 1048577",
        "width 121",
    ] {
        assert!(report.contains(check), "{report}");
    }
}

#[test]
fn rust_safety_checks_distinguish_tests_comments_and_strings() {
    let repo = Repo::new();
    repo.file(
        "src/lib.rs",
        r#"
#[test]
fn test() { thing().unwrap(); }
fn f(){
    // SAFETY: this fixture contains no operation.
    unsafe {}
    let _text = "dbg!()";
    // INVARIANT: this is a literal Some.
    Some(5).unwrap();
}
"#,
    );
    repo.commit();
    assert!(repo.scan(&[], 0).contains("Found 0 violations"));
    repo.file(
        "src/lib.rs",
        r#"
#![allow(warnings)]
use other::*;
fn demo(){ thing().unwrap(); unsafe {} dbg!(3); }
#[test]
#[ignore]
fn disabled(){ thing().unwrap(); }
"#,
    );
    repo.commit();
    let report = repo.diff(1);
    for check in [
        "glob",
        "blanket-allow",
        "unsafe",
        "placeholder",
        "ignored-test",
        "unwrap",
    ] {
        assert!(report.contains(check), "{report}");
    }
    assert!(report.contains("Found 6 violations"), "{report}");
}

#[test]
fn nu_blocks_ignore_comments_and_nested_literals() {
    let repo = Repo::new();
    let body = |n| {
        format!(
            "export def --env check [] {{\n{}\n}}",
            "if true { print '}' } # }\n".repeat(n)
        )
    };
    repo.file("ok.nu", &body(27).replace("true", "false"));
    repo.file("long.nu", &body(28));
    repo.commit();
    let report = repo.scan(&[], 0);
    assert!(
        report.contains("'long.nu':1 'check' nu-body 31 > 30"),
        "{report}"
    );
    assert!(report.contains("Found 1 violations"));
}

#[test]
fn duplication_audits_report_one_start_and_the_source() {
    let repo = Repo::new();
    let lines = (0..16)
        .map(|i| format!("const N{i}: u32 = {i};\n"))
        .collect::<String>();
    repo.file("one.rs", &lines);
    repo.file("two.rs", &lines);
    repo.commit();
    let report = repo.scan(&[], 0);
    assert!(
        report.contains("'two.rs':1 'one.rs:1' duplicate 15"),
        "{report}"
    );
    assert!(report.contains("Found 1 violations"));
}

#[test]
fn kotlin_defaults_and_modifiers_are_not_extra_parameters() {
    let repo = Repo::new();
    repo.file(
        "Shape.kt",
        "fun draw(a: Int, b: Int, c: Int = 1, d: Int = f(1, 2), vararg e: Int) {}",
    );
    repo.commit();
    assert!(repo.scan(&[], 0).contains("Found 0 violations"));
    repo.file(
        "Shape.kt",
        "fun draw(a: Int, b: Int, c: Int = 1, d: Int = f(1, 2), e: Int, vararg f: Int) {}",
    );
    repo.commit();
    let report = repo.diff(1);
    assert!(report.contains("parameters 6"), "{report}");
}
