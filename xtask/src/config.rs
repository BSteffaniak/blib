//! `sources.toml`: which folders and crates came from where.

use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Config {
    #[serde(rename = "source")]
    pub sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Source {
    pub name: String,
    pub branch: String,
    pub root_files: Option<Dir>,
    pub dirs: Vec<Dir>,
    pub crates: BTreeMap<String, String>,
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
