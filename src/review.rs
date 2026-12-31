//! An acceptance is tied to the literal path, Git blob and exact findings.
//! Git hashes keep private source paths and symbol names out of this registry.
use crate::{git::Blob, metrics::Finding};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Frozen,
    Jni,
    Boot,
    Artwork,
    Evidence,
    Generated,
    AndroidJni,
    VectorOrCapture,
}
use Reason::{AndroidJni, Artwork, Boot, Evidence, Frozen, Generated, Jni, VectorOrCapture};

// Project maintainers review these pins on any content or finding change.
// The second digest includes line, count, symbol and the rule's measured value.
#[rustfmt::skip]
const PINS: &[(&str,&str,Reason)] = &[
    ("c20071e844844936d7d56a6ff11137c1c11801a3", "9bea87c1b70dd1ad053bd4ed8cc7a6d4322e5a5d", VectorOrCapture),
    ("ac8c4ae475d118c4497179127324d70097ffd064", "c13aa7c51ce7c089238197daec2d9310a3003293", AndroidJni),
    ("d29bc6a486fa4a65927e71c0f8b7628c4cce97f2", "116594d21be5e6de8fc1e02052b3c5e2223c1edf", AndroidJni),
    ("2de3bfc3a20c45dcb54123cbddf0faef4c90c82c", "4a48ebe43511dfef94a18ba95e3fd4ee6455a498", VectorOrCapture),
    ("0704f848177eedc31a4a1b03d7a2b4a4e9bd5532", "a64939e6b7e7126acec2c14e33408bd4a25ed1c4", VectorOrCapture),
    ("f77d533e8b5574d28ebb7cc496e582cfd55a3fef", "677fbd2b5909a26b1558192107ab33eeec8b89e4", Generated),
    ("b9599858d1504dedee9a05225032363634b399c6", "6aaa84a2cd59091614221739d87c6dc2e552a0de", VectorOrCapture),
    ("0a5cefdce2686e538b92cd35bc36cadcb5ec7c6d", "787b1252d3fd40e7c29a4857d5fe6e7b5793d143", VectorOrCapture),
    ("5d772d6d009ee887fc6cf707f7e7016ac8291ef5", "46ac0b2fe8e83cba07f4b531168a6f6ef832fbc0", Generated),
    ("c06e7492af21069a07564d87f21a28fb04f8da33", "693bb1565adb6d3ee58cd58f9ac2639b46dcab0c", Generated),
    ("c89ba40926ff65b7ec1241dc78fedfb3d94a61f2", "dec5e8d453dfc61226a3b14484863bacdaccb460", Generated),
    ("1d61c86187c24c78bbddaa7c3ae48c834475d478", "7446f94241a207b17173eeec214268fedc60910e", Generated),
    ("03dd95d87bb9e1345799cc68ad60cefe3cdf58bd", "446ff231fd19227dc8d29c1dad9d39ea397a39f7", Jni),
    ("efc5d07fcbfe27f0826f9d1ea4de99abc0dc0e1d", "2a590aaccc2a31a5ea048af80521bfd9db888d12", Frozen),
    ("c913a8394c083bbb7d5678675973e27e5c88af3b", "aabd734d59efd6287bf6ecaf09b8d7c926e19af9", Frozen),
    ("71d69c3904c37ea025416780b0336108f4f8217c", "57a32a38e694862a9c91a4dab22ac33ca7b98d02", Frozen),
    ("1455f9f120efab67f91da97ddb50e92cf02735fa", "9eb74a8bf94e36a4690081e676ab59d79d6681fc", Frozen),
    ("1fd9aa5c0131c25cb7bb135812782c333f0462e3", "9c122416a5131527a1848d9d3d1db7e093904922", Frozen),
    ("b7b98c8d79fd3eb8e30184b9720e0ce913c1d987", "7a6afdd8736febef29281e334d3d01c4e67c497b", Frozen),
    ("24aada44643a174f73f492aed314c50b0eaac5a7", "ae4a4830b5848a0825e9b1a941b69f1047524728", Frozen),
    ("16ef2799831029dbd683e8b99c25bd0c71b5bbc4", "de440f5ff3a9913bd8c6fd5a195af60c301b8ea1", Evidence),
    ("49530992b61d332eb1c9d1526a0dc22ca7fdd3da", "23949add37704de08d2db7905e5cccfec2faad41", Artwork),
    ("ac1b1b102c4c666698438d62ee3dd8efce19ecb9", "79c0f96186307edaf41d5df6499808c7de7f3e4b", Boot),
    ("af9d45cad653b8b6d3ab3d2c80b545342a9228d1", "6ed2f1b2dc9433cab1d1774e46d05252a2b3da4a", Boot),
    ("875c8a7b365b750961525dfbcd66a94f614a4856", "83ba79024c262fff0ccd9ec4c12f4446599374ec", Boot),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Project {
    Solver,
    System,
    Android,
    Other,
}

pub fn project(files: &BTreeMap<Vec<u8>, Blob>) -> Project {
    let has = |name: &str| files.contains_key(name.as_bytes());
    if has("flake.nix") && has("nixos/cargo-cache.nix") {
        Project::System
    } else if has("settings.gradle.kts") && has("build.gradle.kts") && has("gradlew") {
        Project::Android
    } else if has("Cargo.toml")
        && files
            .get(b"rust-toolchain.toml".as_slice())
            .is_some_and(|f| f.oid == "ef450a16d48659ad36be5b659481d680ca1943a7")
    {
        Project::Solver
    } else {
        Project::Other
    }
}

impl Reason {
    pub fn description(self) -> &'static str {
        match self {
            Frozen => "Frozen benchmark input. Review with the protocol baseline.",
            Jni => "JNI entry point. Review with the JVM signature.",
            Boot => "Measured boot input. Retire during TPM maintenance.",
            Artwork => "Desktop artwork. Review on asset replacement.",
            Evidence => "Retained test output. Review with the evidence set.",
            AndroidJni => "Android JNI entry point. Review with the native signature.",
            Generated => "Generated catalogue or navigation index. Review after regeneration.",
            VectorOrCapture => "Android vector asset or device evidence. Review on replacement.",
        }
    }
    fn project(self) -> Project {
        match self {
            Frozen | Jni => Project::Solver,
            Boot | Artwork | Evidence => Project::System,
            AndroidJni | Generated | VectorOrCapture => Project::Android,
        }
    }
}

fn digest(path: &str, rows: &[Finding]) -> Result<String> {
    let mut rows = rows.to_owned();
    rows.sort_by_key(|row| std::cmp::Reverse(row.2));
    let mut child = Command::new("git")
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().context("missing digest input")?;
    input.write_all(&serde_json::to_vec(&(path, rows))?)?;
    drop(input);
    let output = child.wait_with_output()?;
    ensure!(output.status.success(), "unable to hash review key");
    Ok(String::from_utf8(output.stdout)?.trim_end().to_owned())
}

pub fn accepted(
    project: Project,
    path: &[u8],
    oid: &str,
    rows: &[Finding],
) -> Result<Option<Reason>> {
    let Some((_, key, reason)) = PINS
        .iter()
        .find(|(id, _, reason)| *id == oid && reason.project() == project)
    else {
        return Ok(None);
    };
    let Ok(name) = std::str::from_utf8(path) else {
        return Ok(None);
    };
    Ok((digest(name, rows)? == *key).then_some(*reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_path_and_exact_measurements() -> Result<()> {
        let row = ("parameters", "bridge".to_string(), 6, 15);
        let inputs = [row.clone()];
        let key = digest("src/lib.rs", &inputs)?;
        assert_ne!(key, digest("lib.rs", &inputs)?);
        for other in [
            ("width", "bridge", 6, 15),
            ("parameters", "second", 6, 15),
            ("parameters", "bridge", 7, 15),
            ("parameters", "bridge", 6, 16),
        ] {
            assert_ne!(
                key,
                digest(
                    "src/lib.rs",
                    &[(other.0, other.1.to_string(), other.2, other.3)]
                )?
            );
        }
        assert_ne!(key, digest("src/lib.rs", &[row.clone(), row])?);
        Ok(())
    }

    #[test]
    fn pins_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for &(id, key, _) in PINS {
            assert!(seen.insert(id));
            for s in [id, key] {
                assert_eq!(s.len(), 40);
                assert!(s.bytes().all(|b| b.is_ascii_hexdigit()));
            }
        }
    }
}
