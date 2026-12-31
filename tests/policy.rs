//! Black-box checks of the same Git snapshots and command-line contract used by CI.
use std::{
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

#[path = "policy/generated.rs"]
mod generated;
#[path = "policy/languages.rs"]
mod languages;
#[path = "policy/metrics.rs"]
mod metrics;
#[path = "policy/migration.rs"]
mod migration;
#[path = "policy/strict.rs"]
mod strict;

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(command: &mut Command, expected: i32) -> String {
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().unwrap();
    assert_eq!(
        status.code(),
        Some(expected),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    String::from_utf8(stdout).unwrap()
}

impl Repo {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "quality-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let repo = Self(root);
        repo.git(&["init", "-q"]);
        repo
    }

    fn command(&self, bin: OsString) -> Command {
        let mut command = Command::new(bin);
        command
            .current_dir(&self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        for var in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
        ] {
            command.env_remove(var);
        }
        command
    }

    fn git(&self, args: &[&str]) {
        let mut git = self.command("git".into());
        git.args(["-c", "user.name=Test", "-c", "user.email=test@example.org"]);
        run(git.args(args), 0);
    }

    fn file(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn executable(&self, name: &str, text: &str) {
        self.file(name, text);
        fs::set_permissions(self.0.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "snapshot"]);
    }

    fn scan(&self, args: &[&str], expected: i32) -> String {
        run(
            self.command(env!("CARGO_BIN_EXE_code-quality").into())
                .args(args),
            expected,
        )
    }

    fn diff(&self, expected: i32) -> String {
        self.scan(&["--base", "HEAD^"], expected)
    }
}

#[test]
fn invalid_input_is_distinct_from_a_policy_failure() {
    let repo = Repo::new();
    repo.file("main.rs", "");
    repo.commit();
    for args in [
        ["--head", "missing"],
        ["--base", "-h"],
        ["--head", "--help"],
    ] {
        assert!(repo.scan(&args, 2).is_empty());
    }
}

#[test]
fn raw_git_paths_round_trip_through_json() {
    use std::os::unix::ffi::OsStrExt;
    let repo = Repo::new();
    let path = std::ffi::OsStr::from_bytes(b"tab\t\xff\n.py");
    fs::write(repo.0.join(path), "").unwrap();
    repo.commit();
    let output = repo.scan(&["--json"], 0);
    assert!(output.contains(r#""tab\t\udcff\n.py""#), "{output}");
    assert_eq!(repo.scan(&[], 0).lines().count(), 2);
}

#[path = "policy/push.rs"]
mod push;
