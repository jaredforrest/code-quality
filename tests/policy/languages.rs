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
