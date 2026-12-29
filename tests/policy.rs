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
#[path = "policy/metrics.rs"]
mod metrics;
#[path = "policy/migration.rs"]
mod migration;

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
        let python = std::env::var_os("PYTHON").unwrap_or_else(|| "python3".into());
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("check.py");
        run(self.command(python).arg(path).args(args), expected)
    }

    fn diff(&self, expected: i32) -> String {
        self.scan(&["--base", "HEAD^"], expected)
    }
}
