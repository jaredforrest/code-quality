"""Measure structural debt without executing repository code."""

from functools import cache
from pathlib import PurePosixPath

from tree_sitter_language_pack import get_parser

SUFFIXES = {
    "rust": "rs",
    "python": "py pyi pyw",
    "c": "c h",
    "cpp": "cpp cxx cc hpp hh hxx",
    "csharp": "cs",
    "kotlin": "kt kts",
    "bash": "sh bash",
    "javascript": "js jsx cjs mjs",
    "typescript": "ts mts cts",
    "tsx": "tsx",
    "java": "java",
    "go": "go",
    "swift": "swift",
    "nix": "nix",
    "qmljs": "qml",
    "lua": "lua",
    "ruby": "rb",
    "php": "php",
    "scala": "scala",
    "lines": "nu ps1 yaml yml toml cmake gradle sql vue svelte css scss html dart zig "
    "m mm pl ex exs hs r fs clj asm s bat cmd fish zsh xml",
}
LANG = {ext: lang for lang, group in SUFFIXES.items() for ext in group.split()}
EXCLUDE = {
    "vendor",
    "third_party",
    "third-party",
    "node_modules",
    "generated",
    "dist",
    "target",
}
LIMITS = {"rust-required": 0, "file": 200, "body": 60, "decisions": 15, "depth": 4}
FUNCTIONS = {
    "function_definition",
    "function_item",
    "function_expression",
    "function_declaration",
    "method_declaration",
    "method_definition",
    "constructor_declaration",
    "local_function_statement",
    "generator_function",
    "generator_function_declaration",
    "method",
    "singleton_method",
}
CLOSURES = {
    "lambda",
    "lambda_expression",
    "lambda_literal",
    "arrow_function",
    "anonymous_function",
    "closure_expression",
    "func_literal",
}
BLOCKS = {
    "if_statement",
    "if_expression",
    "if_modifier",
    "while_statement",
    "while_expression",
    "while_modifier",
    "for_statement",
    "for_expression",
    "for_in_statement",
    "for_each_statement",
    "enhanced_for_statement",
    "foreach_statement",
    "do_statement",
    "do_while_statement",
    "loop_expression",
    "until_statement",
    "conditional_expression",
    "ternary_expression",
    "catch_clause",
    "except_clause",
    "elif_clause",
}
BRANCHES = {
    "match_arm",
    "case_clause",
    "case_statement",
    "case_item",
    "switch_case",
    "switch_default",
    "when_entry",
    "switch_label",
    "switch_entry",
    "switch_section",
    "switch_expression_arm",
    "try_expression",
}
MULTI = {
    "match_expression",
    "match_statement",
    "switch_statement",
    "switch_expression",
    "when_expression",
    "case_expression",
    "case",
}


def language(path, executable=False):
    p = PurePosixPath(path)
    if EXCLUDE.intersection(p.parts) or path.endswith((".min.js", ".min.css", ".d.ts")):
        return None
    if p.suffix == ".toml" and p.parts[0] in {"docs", "test-data"}:
        return None
    if p.suffix == ".xml" and (
        "res" in p.parts
        and p.parent.name.startswith("values")
        or p.name.endswith("baseline.xml")
    ):
        return None
    if p.name in ("Makefile", "CMakeLists.txt") or p.name.endswith("Dockerfile"):
        return "lines"
    if executable and not p.suffix:
        return "script"
    return LANG.get(p.suffix[1:].lower())


def label(node):
    name = node.child_by_field_name("name")
    decl = node.child_by_field_name("declarator")
    while decl is not None:
        name = decl
        decl = decl.child_by_field_name("declarator")
    if name is None and node.type in FUNCTIONS:
        name = next(
            (c for c in node.named_children if c.type == "simple_identifier"), None
        )
    if name is None:
        return "<anonymous>"
    return name.text[:100].decode("utf8", "replace")


def walk(root):
    stack = [root]
    while stack:
        node = stack.pop()
        if node.type in FUNCTIONS or node.type in CLOSURES:
            yield node
        stack.extend(reversed(node.named_children))


def complexity(root):
    stack = [(root, 0)]
    decisions = depth = 0
    while stack:
        node, level = stack.pop()
        kind = node.type
        if node != root and kind in FUNCTIONS:
            continue
        if kind in BLOCKS or kind in BRANCHES or kind in ("&&", "||", "and", "or"):
            decisions += 1
        if kind in BLOCKS or kind in MULTI or kind in CLOSURES:
            level += 1
            depth = max(depth, level)
        stack.extend((child, level) for child in node.children)
    return decisions, depth


parser = cache(get_parser)


def findings(lang, data):
    if lang == "script":
        if not data.startswith(b"#!"):
            return
        header = data.partition(b"\n")[0]
        lang = (
            "python" if b"python" in header else "bash" if b"sh" in header else "lines"
        )
    lines = data.count(b"\n") + int(bool(data) and not data.endswith(b"\n"))
    if lines > LIMITS["file"]:
        yield "file", "", lines, 1
    if lang == "lines":
        return
    tree = parser(lang).parse(data)
    for node in walk(tree.root_node):
        start = node.start_point.row + 1
        length = node.end_point.row + 2 - start
        decisions, depth = complexity(node)
        for rule, value in (
            ("body", length),
            ("decisions", decisions),
            ("depth", depth),
        ):
            if value > LIMITS[rule]:
                yield rule, label(node), value, start
