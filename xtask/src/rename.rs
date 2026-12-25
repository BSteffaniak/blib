//! Rewrites old crate names to blib's, and nothing else.
//!
//! Names match whole tokens. A one-word name such as `switchy` is also an ordinary word, so it
//! is rewritten only where it can only mean the crate: before `::`, as a dependency key or
//! package name, or in a feature string. Environment variables, on-disk names and wire
//! strings are left alone.

use std::collections::BTreeMap;

const TEXT: [&str; 9] = ["rs", "toml", "md", "yml", "yaml", "sh", "py", "json", "stderr"];

pub struct Renamer(BTreeMap<String, String>);

impl Renamer {
    pub const fn new(names: BTreeMap<String, String>) -> Self {
        Self(names)
    }

    pub fn applies(path: &str) -> bool {
        !path.contains("/fixtures/")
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

    pub fn text(&self, text: &str, toml: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let mut rest = text;
        while let Some(start) = rest.find(word) {
            let (before, tail) = rest.split_at(start);
            out.push_str(before);
            let end = tail.find(|c| !word(c)).unwrap_or(tail.len());
            let (token, after) = tail.split_at(end);
            match self.0.get(token) {
                Some(new)
                    if !names_file(after)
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
fn names_file(after: &str) -> bool {
    [".js", ".wasm", ".css", ".so", ".dll", ".dylib"].iter().any(|ext| {
        after
            .strip_prefix(ext)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

fn names_crate(before: &str, after: &str, toml: bool) -> bool {
    if !toml {
        // `use switchy as x;`, `extern crate switchy;` and every path.
        let line = before.rsplit('\n').next().unwrap_or("").trim_start();
        return after.starts_with("::")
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
        assert_eq!(run("let bmux_image_path = \"bmux-image\";", false), "let bmux_image_path = \"bmux-image\";");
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
