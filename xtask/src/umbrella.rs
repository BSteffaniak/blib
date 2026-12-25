//! Writes the `blib` crate: one feature per crate, and one per feature of every crate.
//!
//! `http` enables `blib_http`; `http-json` also enables its `json`. Features reach a crate
//! through `blib_http?/json`, so nothing pulls in a crate that was not asked for.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::Path,
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use serde::Deserialize;
use toml::{Table, Value};

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Links {
    hand_written: Vec<String>,
    aliases: BTreeMap<String, String>,
    links: BTreeMap<String, Vec<String>>,
}

/// Features that reach every enabled crate at once.
const SHARED: [&str; 2] = ["fail-on-warnings", "simulator"];

fn table(path: &Path) -> Table {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The library crates the umbrella covers, with each one's features.
fn crates(root: &Path) -> BTreeMap<String, Vec<String>> {
    let workspace = table(&root.join("Cargo.toml"));
    let members = workspace["workspace"]["members"].as_array().unwrap();
    let mut out = BTreeMap::new();
    for member in members {
        let dir = root.join(member.as_str().unwrap());
        let manifest = table(&dir.join("Cargo.toml"));
        let package = &manifest["package"];
        let name = package["name"].as_str().unwrap();
        let unpublished = package.get("publish").and_then(Value::as_bool) == Some(false);
        let Some(module) = name.strip_prefix("blib_") else { continue };
        // `clock_probe` is only a C library, loaded into the process it watches.
        let loadable_only = manifest
            .get("lib")
            .and_then(|lib| lib.get("crate-type"))
            .and_then(Value::as_array)
            .is_some_and(|types| !types.iter().any(|t| matches!(t.as_str(), Some("lib" | "rlib"))));
        if loadable_only || unpublished || name.contains("_example") || !dir.join("src/lib.rs").is_file() {
            continue;
        }
        let uses_umbrella = manifest.get("dependencies").is_some_and(|d| d.get("blib").is_some());
        assert!(!uses_umbrella, "{name} must depend on the crates it uses, not on blib");
        let features = manifest
            .get("features")
            .and_then(Value::as_table)
            .map(|t| t.keys().filter(|f| *f != "default" && !f.starts_with('_')).cloned().collect())
            .unwrap_or_default();
        out.insert(module.to_string(), features);
    }
    out
}

/// The umbrella's `Cargo.toml` and `src/crates.rs`.
fn generate(root: &Path) -> (String, String) {
    let dir = root.join("packages/blib");
    let links: Links = table(&dir.join("links.toml")).try_into().expect("parse links.toml");
    let crates = crates(root);
    let mut features: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (module, own) in &crates {
        let toggle = module.replace('_', "-");
        features.entry(toggle.clone()).or_default().insert(format!("dep:blib_{module}"));
        for feature in own {
            let target = format!("blib_{module}?/{feature}");
            if SHARED.contains(&feature.as_str()) {
                features.entry(feature.clone()).or_default().insert(target.clone());
            }
            if feature != "fail-on-warnings" {
                let name = if feature.starts_with(&format!("{toggle}-")) {
                    feature.clone()
                } else {
                    format!("{toggle}-{feature}")
                };
                // `ui-actions` is the crate `blib_ui_actions` before it is a feature of
                // `blib_ui`: it must not bring in all of `blib_ui`.
                let is_crate = crates.contains_key(&name.replace('-', "_"));
                let entry = features.entry(name).or_default();
                entry.insert(target);
                if !is_crate {
                    entry.insert(toggle.clone());
                }
            }
        }
    }
    for (name, extra) in links.links {
        features.entry(name).or_default().extend(extra);
    }
    for (alias, module) in &links.aliases {
        features.entry(alias.clone()).or_default().insert(module.replace('_', "-"));
    }
    for (name, values) in &features {
        for value in values {
            let known = value.contains([':', '/']) || features.contains_key(value);
            assert!(known, "feature {name} enables unknown {value}");
        }
    }

    let mut manifest = String::from(HEAD);
    for module in crates.keys() {
        writeln!(manifest, "blib_{module} = {{ workspace = true, optional = true }}").unwrap();
    }
    manifest.push_str(MIDDLE);
    for (name, values) in &features {
        writeln!(manifest, "{name} = [").unwrap();
        for value in values.iter().filter(|v| *v != name) {
            writeln!(manifest, "    \"{value}\",").unwrap();
        }
        manifest.push_str("]\n");
    }

    let mut code = String::from("//! Every blib crate, each behind the feature of the same name.\n//!\n//! Written by `cargo xtask umbrella`; do not edit.\n");
    let own = crates.keys().map(|m| (m, m)).chain(&links.aliases);
    let modules: BTreeMap<_, _> = own.filter(|(m, _)| !links.hand_written.contains(m)).collect();
    for (module, target) in modules {
        let feature = module.replace('_', "-");
        write!(code, "\n#[cfg(feature = \"{feature}\")]\npub use blib_{target} as {module};\n").unwrap();
    }
    (manifest, code)
}

pub fn write(root: &Path) {
    let (manifest, code) = generate(root);
    let features = manifest.lines().filter(|l| l.ends_with(" = [")).count();
    fs::write(root.join("packages/blib/Cargo.toml"), manifest).unwrap();
    fs::write(root.join("packages/blib/src/crates.rs"), code).unwrap();
    println!("blib has {features} features");
}

/// Fails when the committed files are not what [`write`] would write.
pub fn check(root: &Path) {
    let (manifest, code) = generate(root);
    for (file, text) in [("Cargo.toml", manifest), ("src/crates.rs", code)] {
        let old = fs::read_to_string(root.join("packages/blib").join(file)).unwrap();
        assert!(old == text, "packages/blib/{file} is out of date; run `cargo xtask umbrella`");
    }
}

/// Fails when a feature of the umbrella brings in a blib crate that its own crate does not need.
///
/// Compares `cargo tree` for `blib` with one crate's feature against that crate alone.
pub fn lean(root: &Path) {
    let tree = |args: &[&str]| -> BTreeSet<String> {
        let out = Command::new("cargo")
            .current_dir(root)
            .args(["tree", "--locked", "--quiet", "--edges", "normal", "--prefix", "none", "--format", "{p}"])
            .args(args)
            .output()
            .expect("run cargo tree");
        assert!(out.status.success(), "cargo tree {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        let names = String::from_utf8(out.stdout).unwrap();
        names
            .lines()
            .filter_map(|l| l.split(' ').next())
            .filter(|n| !n.is_empty() && *n != "blib")
            .map(String::from)
            .collect()
    };
    let none = tree(&["--package", "blib"]);
    assert!(none.is_empty(), "blib with no features depends on {none:?}");
    let links: Links = table(&root.join("packages/blib/links.toml")).try_into().unwrap();
    let modules: Vec<_> = crates(root)
        .into_keys()
        .filter(|m| !links.links.contains_key(&m.replace('_', "-")))
        .collect();
    let next = AtomicUsize::new(0);
    let failures = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(module) = modules.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let feature = module.replace('_', "-");
                    let ours = tree(&["--package", "blib", "--features", &feature]);
                    let alone = tree(&["--package", &format!("blib_{module}"), "--no-default-features"]);
                    let extra: Vec<_> = ours.difference(&alone).cloned().collect();
                    if !extra.is_empty() {
                        failures.lock().unwrap().push(format!("{feature} also brings in {extra:?}"));
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let checked = modules.len();
    println!("{checked} features bring in only their own crate's dependencies");
}

const HEAD: &str = r#"# Written by `cargo xtask umbrella` from the workspace's crates and links.toml; do not edit.
[package]
authors     = { workspace = true }
categories  = ["development-tools"]
description = "General-purpose libraries, each behind its own feature"
edition     = { workspace = true }
keywords    = ["async", "database", "http", "simulation", "ui"]
license     = { workspace = true }
name        = "blib"
readme      = "README.md"
repository  = { workspace = true }
version     = { workspace = true }

[dependencies]
"#;

const MIDDLE: &str = r#"
tokio = { workspace = true, optional = true, features = ["macros"] }

[dev-dependencies]
blib_async = { workspace = true, features = ["macros", "time", "tokio"] }
tokio      = { workspace = true, features = ["macros"] }

[package.metadata.docs.rs]
features = ["async", "database", "fs", "http", "log", "time"]

[features]
default = []

"#;
