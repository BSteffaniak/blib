//! `sources.toml`: which folders and crates came from where.

use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Config {
    pub migrated_author: MigratedAuthor,
    #[serde(rename = "source")]
    pub sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Source {
    pub name: String,
    pub url: String,
    pub branch: String,
    pub root_files: Option<Dir>,
    pub dirs: Vec<Dir>,
    pub crates: BTreeMap<String, String>,
}

/// The address imported commits carry in place of their author's own.
#[derive(Deserialize)]
pub struct MigratedAuthor {
    pub email: String,
    pub replaces: Vec<String>,
}

impl MigratedAuthor {
    /// Swaps every `<address>`, whether of an author, a committer or a `Co-authored-by`.
    pub fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(start) = rest.find('<') {
            let (before, tail) = rest.split_at(start + 1);
            out.push_str(before);
            rest = tail;
            if let Some((address, _)) = tail.split_once('>')
                && self.replaces.iter().any(|old| old.eq_ignore_ascii_case(address))
            {
                out.push_str(&self.email);
                rest = &tail[address.len()..];
            }
        }
        out + rest
    }
}

#[derive(Deserialize)]
pub struct Dir {
    pub from: String,
    pub to: String,
    /// The last commit at which `from` still held this crate.
    pub until: Option<String>,
}

impl Config {
    pub fn load(root: &Path) -> Self {
        let text = std::fs::read_to_string(root.join("sources.toml")).expect("read sources.toml");
        toml::from_str(&text).expect("parse sources.toml")
    }

    /// Every old crate name with its new one.
    pub fn renames(&self) -> BTreeMap<String, String> {
        self.sources
            .iter()
            .flat_map(|s| s.crates.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::MigratedAuthor;

    #[test]
    fn swaps_only_the_listed_addresses() {
        let author = MigratedAuthor { email: "a+m@x.y".into(), replaces: vec!["a@x.y".into()] };
        assert_eq!(author.apply("A <A@x.y> 1 +0000"), "A <a+m@x.y> 1 +0000");
        assert_eq!(author.apply("Vec<u8> < b <bot@x.y>, a@x.y"), "Vec<u8> < b <bot@x.y>, a@x.y");
        assert_eq!(author.apply("fix\n\nCo-authored-by: A <a@x.y>\n"), "fix\n\nCo-authored-by: A <a+m@x.y>\n");
    }
}
