//! Map tracked paths to a grammar, an executable script or line counting only.
use std::path::Path;
use tree_sitter::Language;

const EXCLUDED: &[&str] = &[
    "vendor",
    "third_party",
    "third-party",
    "node_modules",
    "generated",
    "dist",
    "target",
];
const LINES: &str = concat!(
    "nu ps1 yaml yml toml cmake gradle sql vue svelte css scss html htm dart zig ",
    "m mm pl ex exs hs r fs clj asm s bat cmd fish zsh xml"
);
type Grammar = (&'static str, &'static str, fn() -> Language);
const LANGUAGES: &[Grammar] = &[
    ("rust", "rs", || tree_sitter_rust::LANGUAGE.into()),
    ("python", "py pyi pyw", || {
        tree_sitter_python::LANGUAGE.into()
    }),
    ("c", "c h", || tree_sitter_c::LANGUAGE.into()),
    (
        "cpp",
        "cpp cxx cc c++ cp hpp hh hxx h++ ipp tpp tcc txx inl cppm ccm cxxm c++m ixx",
        || tree_sitter_cpp::LANGUAGE.into(),
    ),
    ("csharp", "cs", || tree_sitter_c_sharp::LANGUAGE.into()),
    ("kotlin", "kt kts", || {
        tree_sitter_kotlin_ng::LANGUAGE.into()
    }),
    ("bash", "sh bash", || tree_sitter_bash::LANGUAGE.into()),
    ("javascript", "js jsx cjs mjs", || {
        tree_sitter_javascript::LANGUAGE.into()
    }),
    ("typescript", "ts mts cts", || {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    }),
    ("tsx", "tsx", || tree_sitter_typescript::LANGUAGE_TSX.into()),
    ("java", "java", || tree_sitter_java::LANGUAGE.into()),
    ("go", "go", || tree_sitter_go::LANGUAGE.into()),
    ("swift", "swift", || tree_sitter_swift::LANGUAGE.into()),
    ("nix", "nix", || tree_sitter_nix::LANGUAGE.into()),
    ("qmljs", "qml", || tree_sitter_qmljs::LANGUAGE.into()),
    ("lua", "lua", || tree_sitter_lua::LANGUAGE.into()),
    ("ruby", "rb", || tree_sitter_ruby::LANGUAGE.into()),
    ("php", "php", || tree_sitter_php::LANGUAGE_PHP.into()),
    ("scala", "scala", || tree_sitter_scala::LANGUAGE.into()),
];
pub fn identify(path: &str, executable: bool) -> Option<&'static str> {
    let p = Path::new(path);
    let name = p.file_name()?.to_str()?;
    if cargo_artifact(path, name) {
        return Some("cargo-artifact");
    }
    if exclude(path, name) {
        return None;
    }
    if matches!(name, "Makefile" | "CMakeLists.txt") || name.ends_with("Dockerfile") {
        return Some("lines");
    }
    let suffix = p
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    // Keep authored templates under the same checks as their source language.
    // An arbitrary .in data file must not be mistaken for code.
    if suffix.eq_ignore_ascii_case("in") {
        return template(p, path);
    }
    if name == "strings.xml" && path.starts_with("docs/localization/drafts/") {
        return Some("translation");
    }
    if suffix.is_empty() {
        return Some("script");
    }
    if let Some(kind) = crate::policy::extra(suffix) {
        return Some(kind);
    }
    if LINES
        .split_whitespace()
        .any(|ext| ext.eq_ignore_ascii_case(suffix))
    {
        return Some("lines");
    }
    source_language(suffix).or_else(|| executable.then_some("script"))
}

fn source_language(suffix: &str) -> Option<&'static str> {
    // Unix toolchains conventionally use an uppercase C for C++ sources.
    if suffix == "C" {
        return Some("cpp");
    }
    LANGUAGES.iter().find_map(|&(lang, list, _)| {
        list.split_whitespace()
            .any(|ext| ext.eq_ignore_ascii_case(suffix))
            .then_some(lang)
    })
}
fn exclude(path: &str, name: &str) -> bool {
    if path.split('/').any(|p| EXCLUDED.contains(&p)) {
        return true;
    }
    if [".min.css", ".d.ts"].iter().any(|s| name.ends_with(s)) {
        return true;
    }
    if name.ends_with(".toml") && matches!(path.split('/').next(), Some("docs" | "test-data")) {
        return true;
    }
    let values = path
        .rsplit('/')
        .nth(1)
        .is_some_and(|p| p.starts_with("values"));
    name.ends_with(".xml")
        && (name.ends_with("baseline.xml") || values && path.split('/').any(|p| p == "res"))
}

pub fn grammar(name: &str) -> Language {
    // INVARIANT: parser requests use keys from this same grammar registry.
    let (_, _, make) = LANGUAGES
        .iter()
        .find(|(lang, _, _)| *lang == name)
        .expect("registered grammar");
    make()
}

fn cargo_artifact(path: &str, name: &str) -> bool {
    let mut parts = path.split('/');
    if !parts.any(|p| p == "target") {
        return false;
    }
    let vendored = path
        .split('/')
        .any(|p| p != "target" && EXCLUDED.contains(&p));
    !vendored && (name == ".rustc_info.json" || name.ends_with(".rlib") || name.ends_with(".rmeta"))
}

pub fn html(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let base = lower.strip_suffix(".in").unwrap_or(&lower);
    base.ends_with(".html") || base.ends_with(".htm")
}

fn template(p: &Path, path: &str) -> Option<&'static str> {
    if html(path) {
        return Some("lines");
    }
    let inner = p.file_stem()?.to_str()?.rsplit_once('.')?.1;
    source_language(inner).or_else(|| crate::policy::extra(inner))
}
