"""Compare committed snapshots. Only read regular Git blobs, never the working tree."""

import argparse
import json
import subprocess
from collections import defaultdict

from metrics import LIMITS, findings, language


def git(*args):
    return subprocess.check_output(["git", *args])


def snapshot(ref):
    files = {}
    for entry in git("ls-tree", "-rz", ref).split(b"\0"):
        if not entry.startswith(b"100"):
            continue
        meta, path = entry.split(b"\t", 1)
        path = path.decode("utf8", "surrogateescape")
        mode, _, oid = meta.split()
        lang = language(path, mode == b"100755")
        if lang:
            files[path] = (lang, oid)
    return files


def changes(base, head):
    if not base:
        return {}
    fields = iter(git("diff", "--name-status", "-z", "-M", base, head).split(b"\0"))
    renames = {}
    for status in fields:
        if not status:
            break
        old = next(fields).decode("utf8", "surrogateescape")
        if status.startswith(b"R"):
            renames[next(fields).decode("utf8", "surrogateescape")] = old
    return renames


def compare(old, new):
    prior = defaultdict(list)
    for rule, name, count, _ in old:
        prior[rule, name].append(count)
    for values in prior.values():
        values.sort()
    for row in sorted(new, key=lambda x: -x[2]):
        rule, name, count, _ = row
        values = prior[rule, name]
        if not values or count > values[-1]:
            yield row
        else:
            values.pop()


def read_blob(proc, item):
    if not item:
        return []
    lang, oid = item
    proc.stdin.write(oid + b"\n")
    proc.stdin.flush()
    _, kind, size = proc.stdout.readline().split()
    if kind != b"blob":
        raise ValueError("expected regular file")
    data = proc.stdout.read(int(size))
    if proc.stdout.read(1) != b"\n":
        raise ValueError("incomplete Git blob")
    return list(findings(lang, data))


def audit(base, head):
    before = snapshot(base) if base else {}
    after = snapshot(head)
    renamed = changes(base, head)
    count = 0
    issues = []
    with subprocess.Popen(
        ["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE
    ) as proc:
        for path, current in after.items():
            prior = before.get(renamed.get(path, path))
            if prior == current:
                continue
            count += 1
            for row in compare(read_blob(proc, prior), read_blob(proc, current)):
                issues.append((path, *row))
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError("Git blob read failed")
    return count, issues


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--base")
    args.add_argument("--head", default="HEAD")
    args.add_argument("--json", action="store_true")
    options = args.parse_args()
    count, issues = audit(options.base, options.head)
    if options.json:
        print(json.dumps({"files": count, "issues": issues}))
    else:
        print(f"Checked {count} files. Found {len(issues)} violations.")
        for path, rule, name, value, line in issues:
            print(f"  {path!a}:{line} {name!a} {rule} {value} > {LIMITS[rule]}")
    return int(bool(options.base and issues))


if __name__ == "__main__":
    raise SystemExit(main())
