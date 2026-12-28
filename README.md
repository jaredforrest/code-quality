# Shared code quality

Start with a focused test for the behavior being changed. Keep existing project gates,
including stricter limits, release checks and deployment safeguards.

## Structural checks

| Measure | Limit |
| --- | ---: |
| Physical lines in an authored file, including blanks and comments | 200 |
| Lines in a function, method or closure, including the signature | 60 |
| Decision points per body | 15 |
| Simultaneously nested control structures | 4 |

The check compares Git snapshots. New code must fit the limits. Existing violations
can stay level or shrink. For example, a 260-line file can shrink to 240, after which
241 fails. A new 61-line function fails even if the file shrinks. No baseline file
needs refreshing. Split code by responsibility and give each new unit a meaningful
name. Avoid minification, trivial wrappers and suppressions to meet a number.

The checker matches paths, Git-detected renames, rule and function name.
Overloads and anonymous functions share a group and are compared largest first.
Renaming a function can make its debt appear new. A push checks the net change
since the previous tip. A PR checks the test merge against its target. Manual runs
compare the latest commit with its first parent. A root commit gets an inventory.

Tree-sitter measures Rust, Python, C, C++, C#, Kotlin, Swift, Java, JavaScript,
TypeScript, JSX, TSX, QML functions, Nix functions, Bash, Go, Lua, Ruby, PHP and Scala.
Counts approximate each language's syntax. Branches, loops, case arms, logical
short-circuit operators and Rust error propagation contribute to decisions.
Nested closures contribute to enclosing complexity. Grammar recovery, macros and
embedded languages can miss constructs. Run native compilers and linters too.

Other recognized sources including Nushell, PowerShell, SQL, stylesheets, markup,
workflows and build configuration get file limits. See [metrics.py](metrics.py)
for mappings and exclusions including vendored sources, generated directories,
translation resources and data manifests. Review unrecognized languages manually.

## Review checklist

- Format code with the project formatter. Treat new warnings as failures. Remove
  unused code, debug output, placeholder branches and commented-out implementations.
  Keep exceptions narrow, documented and covered by tests.
- Keep one authoritative representation of each concept. Preserve dependency
  direction. Isolate platform, storage, network and UI adapters from domain logic.
  Retain compatibility paths only when a supported consumer needs them.
- Validate input at boundaries. Check conversions and resource limits. Handle errors
  explicitly with context. Avoid forced unwraps and crashes on recoverable failures.
  Document safety assumptions next to unsafe operations and test them directly.
- Add regression tests for fixes, including malformed input and relevant failure
  paths. Check compatibility of public APIs, schemas and saved data. Keep fixtures
  consumed and reproducible. Exclude build products and temporary results.
- Benchmark changed hot paths against a comparable baseline and verify outputs.
  Use appropriate memory and latency budgets. Reserve broad suites, fuzzing,
  sanitizer runs and release builds for project-specific CI or scheduled checks.

These review items require project tooling and human judgment. The shared job
enforces the four structural limits only.

## Use

Install [the caller](caller.yml) as `.github/workflows/shared-quality.yml` and set
the push branch to the repository default. The next run uses the current policy
from this repository's main branch. Changes here affect every caller. Restrict write
access accordingly. The job requests read-only contents, takes no secrets and reads
tracked blobs without running project code. A failed push check reports a problem
after the push. Branch protection is configured separately.

For local use, clone this repository alongside the project. From this checkout
with Python 3.12 and Git installed, run

```sh
python3.12 -m venv .venv
.venv/bin/python -m pip install --only-binary=:all: --require-hashes -r locked.txt
.venv/bin/python -m unittest
policy=$PWD
cd ../your-project
"$policy/.venv/bin/python" "$policy/check.py" --base HEAD^
"$policy/.venv/bin/python" "$policy/check.py" --json
```

Omit the base for a full inventory with a successful exit code. Supply two committed
revisions with `--base` and `--head` to fail on regressions. Uncommitted edits are
excluded. JSON issues contain path, rule, name, measured value and starting line.
