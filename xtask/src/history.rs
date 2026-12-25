//! A source repository's commits, reduced to the files that belong to blib.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use crate::{
    config::{Dir, MigratedAuthor, Source},
    git,
};

pub const TRAILER: &str = "Source-Commit";

pub struct Commit {
    pub id: String,
    /// `Name <email> seconds zone`, as `git fast-import` takes them.
    pub author: String,
    pub committer: String,
    pub message: String,
    /// New path to its new entry, or `None` when deleted.
    pub changes: BTreeMap<String, Change>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub mode: String,
    pub id: String,
}

pub struct Change {
    pub old: Option<Entry>,
    pub new: Option<Entry>,
}

pub type Tree = HashMap<String, Entry>;

/// Maps source paths onto blib paths, at a position in the source's history.
pub struct Paths<'a> {
    source: &'a Source,
    /// Position of each folder's `until`, `usize::MAX` when it has none.
    until: Vec<usize>,
}

const OWN_FOLDERS: [&str; 5] = ["src", "tests", "examples", "benches", "docs"];

impl<'a> Paths<'a> {
    pub fn new(source: &'a Source, order: &HashMap<String, usize>) -> Self {
        let until = source
            .dirs
            .iter()
            .map(|d| {
                d.until.as_ref().map_or(usize::MAX, |c| {
                    *order
                        .get(c)
                        .unwrap_or_else(|| panic!("{}: no commit {c}", source.name))
                })
            })
            .collect();
        Self { source, until }
    }

    pub fn map(&self, path: &str, at: usize) -> Option<String> {
        if let Some(Dir { from, to, .. }) = &self.source.root_files
            && let Some(rest) = under(path, from)
            && (!rest.contains('/') || OWN_FOLDERS.contains(&rest.split('/').next().unwrap()))
        {
            return Some(format!("{to}/{rest}"));
        }
        self.source
            .dirs
            .iter()
            .zip(&self.until)
            .filter(|(_, until)| at <= **until)
            .filter_map(|(d, _)| Some((d, under(path, &d.from)?)))
            .max_by_key(|(d, _)| d.from.len())
            .map(|(d, rest)| format!("{}/{rest}", d.to))
    }
}

fn under<'p>(path: &'p str, dir: &str) -> Option<&'p str> {
    path.strip_prefix(dir)?.strip_prefix('/')
}

pub fn head(repo: &Path, source: &Source) -> String {
    git::text(repo, &["rev-parse", &format!("origin/{}", source.branch)])
}

fn order(repo: &Path, head: &str) -> HashMap<String, usize> {
    git::text(repo, &["rev-list", "--first-parent", "--reverse", head])
        .lines()
        .enumerate()
        .map(|(i, l)| (l.to_string(), i))
        .collect()
}

/// The source's files at `head`, under their blib paths.
pub fn tree(repo: &Path, source: &Source, head: &str) -> Tree {
    let order = order(repo, head);
    let paths = Paths::new(source, &order);
    let at = order[head];
    let raw = git::bytes(repo, &["ls-tree", "-r", "-z", head]);
    String::from_utf8(raw)
        .unwrap()
        .split_terminator('\0')
        .filter_map(|line| {
            let (meta, path) = line.split_once('\t')?;
            let mut meta = meta.split(' ');
            let (mode, _, id) = (meta.next()?, meta.next()?, meta.next()?);
            let entry = Entry { mode: mode.into(), id: id.into() };
            Some((paths.map(path, at)?, entry))
        })
        .collect()
}

/// Commits after `after` (or all of them) that change any blib file, oldest first.
///
/// `state` is what blib's files were before, and is brought forward. Commits that change
/// nothing once paths are mapped, such as folder moves, are left out.
pub fn commits(
    repo: &Path,
    source: &Source,
    migrated: &MigratedAuthor,
    head: &str,
    after: Option<&str>,
    state: &mut Tree,
) -> Vec<Commit> {
    let order = order(repo, head);
    let paths = Paths::new(source, &order);
    let range = after.map_or_else(|| head.to_string(), |a| format!("{a}..{head}"));
    let mut args = vec![
        "-c", "core.quotePath=false", "log", "--first-parent", "-m", "--reverse", "--raw",
        "--no-abbrev", "--no-renames", "-z", "--date=raw", "--encoding=UTF-8",
        "--format=%x01%H%x02%an <%ae> %ad%x02%cn <%ce> %cd%x02%B%x03", &range, "--",
    ];
    args.extend(source.dirs.iter().map(|d| d.from.as_str()));
    let raw = git::bytes(repo, &args);
    let raw = String::from_utf8_lossy(&raw);
    let mut out = Vec::new();
    for block in raw.split('\u{1}').skip(1) {
        let (head, files) = block.split_once('\u{3}').expect("commit header");
        let mut head = head.splitn(4, '\u{2}');
        let mut next = || head.next().unwrap().to_string();
        let (id, author, committer, message) = (next(), next(), next(), next());
        let at = order[&id];
        let (mut gone, mut set) = (Vec::new(), BTreeMap::new());
        let mut parts = files.split('\0').map(|p| p.trim_start_matches('\n'));
        while let Some(meta) = parts.next() {
            let Some(meta) = meta.strip_prefix(':') else { continue };
            let path = parts.next().expect("path after raw entry");
            let Some(path) = paths.map(path, at) else { continue };
            let meta: Vec<_> = meta.split(' ').collect();
            if meta[4] == "D" {
                gone.push(path);
            } else {
                set.insert(path, Entry { mode: meta[1].into(), id: meta[3].into() });
            }
        }
        let mut changes = BTreeMap::new();
        for path in gone {
            if !set.contains_key(&path)
                && let Some(old) = state.remove(&path)
            {
                changes.insert(path, Change { old: Some(old), new: None });
            }
        }
        for (path, new) in set {
            let old = state.insert(path.clone(), new.clone());
            if old.as_ref() != Some(&new) {
                changes.insert(path, Change { old, new: Some(new) });
            }
        }
        if !changes.is_empty() {
            out.push(Commit { message: with_trailer(&migrated.apply(&message), source, &id),
                author: migrated.apply(&author),
                committer: migrated.apply(&committer),
                id,
                changes,
            });
        }
    }
    out
}

/// The start of the address of any commit of the source, up to its id.
pub fn commit_url(source: &Source) -> String {
    format!("{}/commit/", source.url)
}

fn with_trailer(message: &str, source: &Source, id: &str) -> String {
    let body = message.trim_end();
    let last = body.rsplit("\n\n").next().unwrap_or("");
    let trailers = body.contains("\n\n")
        && last.lines().all(|l| {
            l.split_once(": ")
                .is_some_and(|(k, _)| k.contains('-') && !k.contains(' '))
        });
    let gap = if trailers { "\n" } else { "\n\n" };
    format!("{body}{gap}{TRAILER}: {}{id}\n", commit_url(source))
}
