use super::{Repo, run};

fn push(repo: &Repo, refs: &str, status: i32) -> String {
    let input = repo.0.join(".git/refs-input");
    std::fs::write(&input, refs).unwrap();
    run(
        repo.command(env!("CARGO_BIN_EXE_code-quality").into())
            .args(["--pre-push", "origin", "test"])
            .stdin(std::fs::File::open(input).unwrap()),
        status,
    )
}

#[test]
fn checks_outgoing_commits_and_handles_missing_bases() {
    let repo = Repo::new();
    let zero = "0".repeat(40);
    repo.file("lib.rs", "fn clean() {}");
    repo.commit();
    let tip = || {
        run(repo.command("git".into()).args(["rev-parse", "HEAD"]), 0)
            .trim()
            .to_string()
    };
    let clean = tip();
    repo.file("old.cpp", "int legacy;");
    repo.commit();
    let bad = tip();
    repo.git(&["checkout", "-q", &clean]);
    let feature = format!("HEAD {bad} refs/heads/feature {clean}\n");
    push(&repo, &feature, 0);
    push(&repo, &format!("HEAD {clean} refs/heads/main {zero}\n"), 0);
    push(
        &repo,
        &format!("(delete) {zero} refs/heads/main {bad}\n"),
        0,
    );
    for base in [&zero, &clean, &"1".repeat(40)] {
        let refs = format!("{feature}HEAD {bad} refs/heads/master {base}\n");
        assert!(push(&repo, &refs, 1).contains("old.cpp"));
    }
    push(&repo, "bogus\n", 2);
}
