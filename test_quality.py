import subprocess
import tempfile
import unittest
from pathlib import Path

from check import compare
from metrics import findings, language


class Quality(unittest.TestCase):
    def test_limits(self):
        self.assertEqual([], list(findings("lines", b"x\n" * 200)))
        self.assertEqual(
            [("file", "", 201, 1)], list(findings("lines", b"x\n" * 200 + b"x"))
        )
        for n in (60, 61):
            data = b"fn f(){\n" + b"\n" * (n - 2) + b"}"
            self.assertEqual(bool(list(findings("rust", data))), n > 60)
        for n in (15, 16):
            data = b"fn f(){" + b"foo()?;" * n + b"}"
            self.assertEqual(bool(list(findings("rust", data))), n > 15)
        for n in (4, 5):
            data = b"fn f(){" + b"if a {" * n + b"}" * (n + 1)
            self.assertEqual(bool(list(findings("rust", data))), n > 4)

    def test_languages(self):
        templates = {
            "rs": "fn f() { %s }",
            "kt": "fun f() { %s }",
            "swift": "func f() { %s }",
            "c": "int f(void) { %s }",
            "cpp": "void f() { %s }",
            "cs": "class A { void F() { %s } }",
            "java": "class A { void f() { %s } }",
            "py": "def f():\n%s    pass",
            "sh": "f() { %s true; }",
            "js": "const f = () => { %s }",
            "ts": "function f() { %s }",
            "qml": "Item { function f() { %s } }",
            "nix": "{ f = x: %s x; }",
            "go": "package main\nfunc f() { %s }",
            "lua": "function f() %s end",
            "rb": "def f %s end",
            "php": "<?php function f() { %s }",
            "scala": "object A { def f() = { %s } }",
        }
        for ext, template in templates.items():
            with self.subTest(ext=ext):
                data = (template % ("\n" * 62)).encode()
                self.assertIn(
                    "body", [i[0] for i in findings(language("x." + ext), data)]
                )

    def test_exclusions(self):
        for path in (
            "vendor/a.rs",
            "generated/a.c",
            "app/res/values-de/strings.xml",
            "docs/evidence.toml",
            "Cargo.lock",
            "image.png",
        ):
            self.assertIsNone(language(path))
        self.assertTrue(language("src/build/tool.py"))
        self.assertEqual(language("tools/check", True), "script")

    def test_debt(self):
        old = [("body", "a", 80, 10)]
        self.assertFalse(list(compare(old, [("body", "a", 79, 1)])))
        self.assertTrue(list(compare(old, [("body", "a", 81, 1)])))
        self.assertTrue(list(compare(old, [("body", "b", 65, 1)])))

    def test_commits(self):
        with tempfile.TemporaryDirectory() as directory:
            self.exercise(Path(directory))

    def exercise(self, repo):
        import sys

        def git(*args):
            subprocess.run(
                [
                    "git",
                    "-c",
                    "user.email=test@example.org",
                    "-c",
                    "user.name=Test",
                    *args,
                ],
                check=True,
                cwd=repo,
            )

        git("init", "-q")
        source = repo / "old name.py"
        source.write_text("# old\n" * 210)
        git("add", ".")
        git("commit", "-qm", "base")
        target = repo / "new name.py"
        source.rename(target)
        for length, expected in [(210, 0), (209, 0), (211, 1)]:
            target.write_text("# old\n" * (length - 1) + "# edit\n")
            git("add", "-A")
            git("commit", "-qm", "change")
            result = subprocess.run(
                [
                    sys.executable,
                    str(Path(__file__).with_name("check.py")),
                    "--base",
                    "HEAD^",
                ],
                cwd=repo,
                check=False,
                capture_output=True,
            )
            self.assertIn(b"Checked 1 files", result.stdout, result.stderr)
            self.assertEqual(result.returncode, expected)


if __name__ == "__main__":
    unittest.main()
