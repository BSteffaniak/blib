//! Rewrites old crate names to blib's, and nothing else.
//!
//! Names match whole tokens. A one-word name such as `switchy` is also an ordinary word, so it
//! is rewritten only where it can only mean the crate: before `::`, as a dependency key or
//! package name, or in a feature string. Environment variables, on-disk names and wire
//! strings are left alone.

use std::collections::BTreeMap;

const TEXT: [&str; 20] = [
    "rs", "toml", "md", "yml", "yaml", "sh", "py", "json", "stderr", "expanded", "input", "args",
    "kt", "kts", "java", "swift", "dart", "h", "xcconfig", "xml",
];

const BIN: &str = "CARGO_BIN_EXE_";

pub struct Renamer(BTreeMap<String, String>);

impl Renamer {
    pub const fn new(names: BTreeMap<String, String>) -> Self {
        Self(names)
    }

    pub fn applies(path: &str) -> bool {
        !path.contains("/fixtures/")
            && !path.contains("/frozen/")
            && path.rsplit_once('.').is_some_and(|(_, ext)| TEXT.contains(&ext))
    }

    /// The file's contents under blib's names.
    pub fn file(&self, path: &str, data: Vec<u8>) -> Vec<u8> {
        if !Self::applies(path) {
            return data;
        }
        match String::from_utf8(data) {
            Ok(text) => self.text(&text, path.ends_with(".toml")).into_bytes(),
            Err(e) => e.into_bytes(),
        }
    }

    /// The file's path under blib's names: insta puts the crate's into a snapshot's.
    pub fn path(&self, path: &str) -> String {
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
        match file.split_once("__").and_then(|(name, rest)| Some((self.0.get(name)?, rest))) {
            Some((new, rest)) if path.ends_with(".snap") => format!("{dir}/{new}__{rest}"),
            _ => path.to_string(),
        }
    }

    pub fn text(&self, text: &str, toml: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        // A file with its own `mod switchy;` or `mod switchy {` means that one.
        let local = |name: &str| {
            !name.contains('_')
                && [";", " {"].iter().any(|end| text.contains(&format!("mod {name}{end}")))
        };
        let mut rest = text;
        while let Some(start) = rest.find(word) {
            let (before, tail) = rest.split_at(start);
            out.push_str(before);
            let end = tail.find(|c| !word(c)).unwrap_or(tail.len());
            let (token, after) = tail.split_at(end);
            // Cargo's variable for a binary, which is named after its crate, and
            // a crate's library file, `libbmux_image.so`.
            let token = [BIN, "lib"]
                .iter()
                .find_map(|prefix| {
                    let name = token.strip_prefix(prefix).filter(|name| self.0.contains_key(*name))?;
                    out.push_str(prefix);
                    Some(name)
                })
                .unwrap_or(token);
            match self.0.get(token) {
                Some(new)
                    if !names_file(after)
                        && !names_stream(&out)
                        && !local(token)
                        && (token.contains('_') || names_crate(&out, after, toml)) =>
                {
                    out.push_str(new);
                }
                _ => out.push_str(token),
            }
            rest = after;
        }
        out.push_str(rest);
        out
    }
}

/// Whether the token is the stem of a file name, such as `bmux_web_renderer.js`.
///
/// Also a generator's own id, such as `opus_test_vectors/build.rs:v2`: the files it writes
/// are checked against hashes.
fn names_file(after: &str) -> bool {
    if after.starts_with("/build.rs:v") {
        return true;
    }
    [".js", ".wasm", ".css", ".so", ".dll", ".dylib"].iter().any(|ext| {
        after
            .strip_prefix(ext)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

/// Whether the token starts the name of a simulation's random stream. A stream's draws come from
/// its name, so a new one would stop recorded seeds from replaying.
fn names_stream(before: &str) -> bool {
    before.strip_suffix('"').is_some_and(|line| {
        let line = line.trim_end();
        ["stream(", "draw(", "STREAM: &str ="].iter().any(|start| line.ends_with(start))
    })
}

fn names_crate(before: &str, after: &str, toml: bool) -> bool {
    if !toml {
        // `use switchy as x;`, `extern crate switchy;` and every path.
        let line = before.rsplit('\n').next().unwrap_or("").trim_start();
        // Printed tokens have spaces: `switchy :: unsync`.
        return after.starts_with("::")
            || after.starts_with(" :: ")
            || ((line == "use " || line == "pub use " || line == "extern crate ")
                && (after.starts_with(" as ") || after.starts_with(';')));
    }
    let line = before.rsplit('\n').next().unwrap_or("").trim();
    let key = line.is_empty() && after.trim_start_matches(' ').starts_with(['=', '.']);
    let table = line.starts_with('[') && line.ends_with("ependencies.") && after.starts_with(']');
    let package = line.ends_with('"')
        && line.trim_end_matches('"').trim_end().ends_with('=')
        && line.trim_end_matches(['"', '=', ' ']).ends_with(['e'])
        && (line.contains("name") || line.contains("package"))
        && after.starts_with('"');
    let feature = (line.ends_with('"') && (after.starts_with('/') || after.starts_with("?/")))
        || line.ends_with("\"dep:");
    key || table || package || feature
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, toml: bool) -> String {
        let names = [("switchy", "blib"), ("switchy_async", "blib_async"), ("bmux_image", "blib_terminal_image")];
        Renamer::new(names.map(|(a, b)| (a.into(), b.into())).into()).text(text, toml)
    }

    #[test]
    fn renames_crates_and_leaves_words() {
        assert_eq!(run("use switchy::unsync; // switchy is", false), "use blib::unsync; // switchy is");
        assert_eq!(run("$crate::x ::switchy_async::y my_switchy_async SWITCHY_LOG", false), "$crate::x ::blib_async::y my_switchy_async SWITCHY_LOG");
        assert_eq!(run("switchy :: unsync", false), "blib :: unsync");
        assert_eq!(run("let bmux_image_path = \"bmux-image\";", false), "let bmux_image_path = \"bmux-image\";");
    }

    #[test]
    fn renames_libraries_and_snapshots() {
        assert_eq!(run("libswitchy_async.a librarian", false), "libblib_async.a librarian");
        let names = [("switchy_async".to_string(), "blib_async".to_string())];
        let path = Renamer::new(names.into()).path("packages/a/snapshots/switchy_async__b__c.snap");
        assert_eq!(path, "packages/a/snapshots/blib_async__b__c.snap");
    }

    #[test]
    fn leaves_random_streams() {
        assert_eq!(run("stream(\"switchy_async::yields\")", false), "stream(\"switchy_async::yields\")");
        assert_eq!(run("const STREAM: &str = \"switchy_async\";", false), "const STREAM: &str = \"switchy_async\";");
    }

    #[test]
    fn renames_binaries() {
        assert_eq!(run("env!(\"CARGO_BIN_EXE_switchy_async\")", false), "env!(\"CARGO_BIN_EXE_blib_async\")");
    }

    #[test]
    fn leaves_local_modules() {
        assert_eq!(run("mod switchy;\npub use switchy::Store;", false), "mod switchy;\npub use switchy::Store;");
    }

    #[test]
    fn leaves_file_names() {
        assert_eq!(run("\"/bmux_image.js\" bmux_image.json()", false), "\"/bmux_image.js\" blib_terminal_image.json()");
    }

    #[test]
    fn renames_manifests() {
        assert_eq!(run("switchy = { workspace = true, package = \"switchy\" }", true), "blib = { workspace = true, package = \"blib\" }");
        assert_eq!(run("x = [\"switchy?/time\", \"dep:switchy\", \"switchy_async/fs\"]", true), "x = [\"blib?/time\", \"dep:blib\", \"blib_async/fs\"]");
        assert_eq!(run("name = \"switchy\"\nkeywords = [\"switchy\"]\ngroup = \"switchy\"", true), "name = \"blib\"\nkeywords = [\"switchy\"]\ngroup = \"switchy\"");
    }
}
