use super::Repo;

#[test]
fn migrations_cover_templates_and_sourced_scripts() {
    let repo = Repo::new();
    repo.file("legacy.cjs", "const a = 1;");
    repo.commit();
    repo.file("legacy.cjs", "const a = 2;");
    repo.file("app.cts", "const n: number = 1;");
    repo.file("a.ts", "#!/usr/bin/env node\nconst n: number = 1;");
    repo.file("a.nu", "#!/usr/bin/env nu");
    repo.file("a.nix", "{}");
    repo.file("a.patch", "+++ b/a.c");
    repo.commit();
    repo.diff(0);
    let names = [
        "a.sh", "a.sh.in", "a.ps1", "a.psm1", "a.pm", "a.awk", "a.java", "a.cmd", "a.bat", "a.js",
        "a.jsx", "a.mjs", "a.cjs.in", "a.rb", "a.go",
    ];
    for path in names {
        repo.file(path, "");
    }
    repo.file("sourced", "# comment\nset -eu");
    repo.file("tool", "#!/usr/bin/env -S bash -eu");
    repo.file("app", "#!/usr/bin/node");
    repo.commit();
    let report = repo.diff(1);
    for name in names.into_iter().chain(["sourced", "tool", "app"]) {
        assert!(report.contains(&format!("'{name}': replace")), "{report}");
    }
}

#[test]
fn embedded_sources_and_data_are_distinct() {
    let repo = Repo::new();
    repo.file(
        "index.html",
        r#"<script type="application/json">{"a":1}</script><script src="built.js"></script>"#,
    );
    repo.file("ok.nix", r#"{ note = "writeShellScript"; }"#);
    repo.commit();
    assert!(repo.scan(&[], 0).contains("Found 0 violations"));
    repo.file("inline.html", "<script type=module>alert(1);</script>");
    repo.file("bad.nix", r#"pkgs.writeShellScript "name" "echo hello""#);
    repo.commit();
    let report = repo.diff(1);
    assert!(
        report.contains("Nix shell builder") && report.contains("inline JavaScript"),
        "{report}"
    );
}

#[test]
fn data_slots_are_not_programs() {
    let repo = Repo::new();
    repo.file("page.html", "<script> /*JS*/ </script>");
    let data = format!(
        r#"<string name="greeting">{}</string>"#,
        "hello ".repeat(30)
    );
    repo.file(
        "docs/localization/drafts/group/values-de/strings.xml",
        &data,
    );
    repo.commit();
    let report = repo.scan(&[], 0);
    assert!(report.contains("Found 0 violations"), "{report}");
    repo.file("page.html", "<script>/*JS*/alert(1)/*JS*/</script>");
    repo.file("example.xml", &data);
    repo.commit();
    let report = repo.diff(1);
    assert!(
        report.contains("inline JavaScript") && report.contains("width"),
        "{report}"
    );
}

#[test]
fn javascript_in_html_and_minified_sources() {
    let repo = Repo::new();
    repo.file(
        "ok.htm",
        r#"<a href="app.js" data-onclick="doit()" once="yes">Open</a>"#,
    );
    repo.commit();
    repo.scan(&[], 0);
    repo.file("client.min.js", "run()");
    repo.file("link.HTM", r#"<a HREF=" JaVa&#x09;script:go()">Go</a>"#);
    repo.file("form.html.in", r#"<button onClick="run()">Run</button>"#);
    repo.file("app.htm.in", "<script type=text/jscript>go()</script>");
    repo.commit();
    let report = repo.diff(1);
    for name in ["client.min.js", "link.HTM", "form.html.in", "app.htm.in"] {
        assert!(report.contains(name), "{report}");
    }
}
