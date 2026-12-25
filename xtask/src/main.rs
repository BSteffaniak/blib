//! Repository tasks: import, rename and sync the crates blib took over from other repositories.

mod config;
mod git;
mod history;
mod rename;
mod umbrella;

use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use config::{Config, Source};
use history::{Change, Commit, TRAILER, Tree};
use rename::Renamer;

const USAGE: &str = "cargo xtask <command>

  import <branch>  write every source's history to a new branch, one after another
  check <branch>   compare every file's history and contents on it with the sources
  rename <dir>...  rewrite old crate names in files under these folders
  sync             replay new source commits onto the current branch
  verify           list files that differ from their renamed source
  umbrella         write the blib crate's manifest and re-exports
  umbrella --check fail if they are out of date
  lean             check that each blib feature brings in only its own crate

Sources are read from the folders beside this repository, or from $BLIB_SOURCES.
Fetch them first; `origin/<branch>` is what counts.";

/// Files blib generates, which source commits must not touch.
const GENERATED: [&str; 1] = ["packages/blib/Cargo.toml"];

struct Repo {
    root: PathBuf,
    sources: PathBuf,
    config: Config,
}

impl Repo {
    fn source(&self, source: &Source) -> PathBuf {
        self.sources.join(&source.name)
    }
}

fn main() {
    let cwd = std::env::current_dir().unwrap();
    let root = PathBuf::from(git::text(&cwd, &["rev-parse", "--show-toplevel"]));
    let sources = std::env::var_os("BLIB_SOURCES")
        .map_or_else(|| root.parent().unwrap().to_path_buf(), PathBuf::from);
    let config = Config::load(&root);
    let repo = Repo { root, sources, config };
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["import", branch] => import(&repo, branch),
        ["check", branch] => check(&repo, branch),
        ["rename", ref dirs @ ..] if !dirs.is_empty() => rename(&repo, dirs),
        ["sync"] => sync(&repo),
        ["verify"] => verify(&repo),
        ["umbrella"] => umbrella::write(&repo.root),
        ["lean"] => umbrella::lean(&repo.root),
        ["umbrella", "--check"] => umbrella::check(&repo.root),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

fn import(repo: &Repo, branch: &str) {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(&repo.root)
        .args(["fast-import", "--quiet", "--date-format=raw"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("run git fast-import");
    let mut out = BufWriter::new(child.stdin.take().unwrap());
    writeln!(out, "reset refs/heads/{branch}").unwrap();
    for source in &repo.config.sources {
        let from = repo.source(source);
        let head = history::head(&from, source);
        let mut objects = git::Objects::open(&from);
        let commits = history::commits(&from, source, &head, None, &mut Tree::new());
        for Commit { author, committer, message, changes, .. } in &commits {
            write!(out, "commit refs/heads/{branch}\nauthor {author}\ncommitter {committer}\ndata {}\n{message}\n", message.len()).unwrap();
            for path in changes.iter().filter(|(_, c)| c.new.is_none()).map(|(p, _)| p) {
                writeln!(out, "D {path}").unwrap();
            }
            for (path, change) in changes {
                let Some(new) = &change.new else { continue };
                if new.mode == "160000" {
                    writeln!(out, "M 160000 {} {path}", new.id).unwrap();
                } else {
                    let data = objects.read(&new.id);
                    write!(out, "M {} inline {path}\ndata {}\n", new.mode, data.len()).unwrap();
                    out.write_all(&data).unwrap();
                    writeln!(out).unwrap();
                }
            }
        }
        println!("{}: {} commits up to {head}", source.name, commits.len());
    }
    drop(out);
    assert!(child.wait().unwrap().success(), "git fast-import failed");
}

/// `Source-Commit` ids of every commit on `branch`, by the paths each touched.
fn check(repo: &Repo, branch: &str) {
    let raw = git::bytes(
        &repo.root,
        &["log", "--reverse", "--name-only", "--no-renames", "-z", "--format=%x01%(trailers:key=Source-Commit,valueonly)%x03", branch],
    );
    let raw = String::from_utf8(raw).unwrap();
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    for block in raw.split('\u{1}').skip(1) {
        let (id, files) = block.split_once('\u{3}').unwrap();
        let Some((_, id)) = id.trim().rsplit_once('@') else { continue };
        for path in files.split('\0').map(|p| p.trim_start_matches('\n')).filter(|p| !p.is_empty()) {
            found.entry(path).or_default().push(id);
        }
    }
    let (mut files, mut bad) = (0, 0);
    let ours = git::text(&repo.root, &["-c", "core.quotePath=false", "ls-tree", "-r", branch]);
    let ours: HashMap<_, _> = ours
        .lines()
        .map(|l| l.split_once('\t').map(|(m, p)| (p, m.rsplit(' ').next().unwrap())).unwrap())
        .collect();
    for source in &repo.config.sources {
        let from = repo.source(source);
        let head = history::head(&from, source);
        let mut expected: HashMap<String, Vec<String>> = HashMap::new();
        for commit in history::commits(&from, source, &head, None, &mut Tree::new()) {
            for path in commit.changes.into_keys() {
                expected.entry(path).or_default().push(commit.id.clone());
            }
        }
        for (path, entry) in history::tree(&from, source, &head) {
            files += 1;
            let same_history = expected.get(&path).map(|v| v.iter().map(String::as_str).collect::<Vec<_>>()).as_ref() == found.get(path.as_str());
            let same_contents = ours.get(path.as_str()) == Some(&entry.id.as_str());
            if !same_history || !same_contents {
                bad += 1;
                println!("{path}: history {same_history}, contents {same_contents}");
            }
        }
    }
    let extra = ours.len() as i64 - files;
    println!("{files} files checked, {bad} differ, {extra} files not from a source");
    assert_eq!(bad, 0, "history differs");
}

fn tracked(repo: &Repo) -> Vec<String> {
    let raw = git::bytes(&repo.root, &["ls-files", "-z", "packages"]);
    String::from_utf8(raw).unwrap().split_terminator('\0').map(String::from).collect()
}

fn rename(repo: &Repo, dirs: &[&str]) {
    let renamer = Renamer::new(repo.config.renames());
    let mut count = 0;
    for path in tracked(repo) {
        let file = repo.root.join(&path);
        if !dirs.iter().any(|dir| path.starts_with(dir)) || GENERATED.contains(&path.as_str()) {
            continue;
        }
        if !Renamer::applies(&path) || !file.is_file() || file.is_symlink() {
            continue;
        }
        let old = fs::read(&file).unwrap();
        let new = renamer.file(&path, old.clone());
        if new != old {
            fs::write(&file, new).unwrap();
            count += 1;
        }
    }
    println!("renamed crates in {count} files");
}

/// The last source commit already on the current branch.
fn synced(repo: &Repo, source: &Source) -> String {
    let id = git::text(
        &repo.root,
        &["log", "-1", &format!("--grep=^{TRAILER}: {}@", source.name), &format!("--format=%(trailers:key={TRAILER},valueonly)")],
    );
    id.trim().rsplit_once('@').unwrap_or_else(|| panic!("{} was never imported", source.name)).1.to_string()
}

fn sync(repo: &Repo) {
    let dirty = git::text(&repo.root, &["status", "--porcelain", "--untracked-files=no"]);
    assert!(dirty.is_empty(), "commit or stash your changes first:\n{dirty}");
    let renamer = Renamer::new(repo.config.renames());
    for source in &repo.config.sources {
        let from = repo.source(source);
        let (after, head) = (synced(repo, source), history::head(&from, source));
        let mut state = history::tree(&from, source, &after);
        let commits = history::commits(&from, source, &head, Some(&after), &mut state);
        let mut objects = git::Objects::open(&from);
        for commit in &commits {
            for (path, change) in &commit.changes {
                apply(repo, &renamer, &mut objects, path, change, &commit.id);
            }
            commit_as(&repo.root, commit);
        }
        println!("{}: {} new commits up to {head}", source.name, commits.len());
    }
}

fn apply(repo: &Repo, renamer: &Renamer, objects: &mut git::Objects, path: &str, change: &Change, id: &str) {
    if GENERATED.contains(&path) {
        println!("{id}: left {path} alone; check whether links.toml needs the same change");
        return;
    }
    let file = repo.root.join(renamer.path(path));
    let Some(new) = &change.new else {
        let _ = fs::remove_file(&file);
        return;
    };
    assert!(new.mode == "100644" || new.mode == "100755", "{id}: apply {path} (mode {}) by hand", new.mode);
    let theirs = renamer.file(path, objects.read(&new.id));
    let base = change.old.as_ref().map(|old| renamer.file(path, objects.read(&old.id)));
    let ours = fs::read(&file).ok();
    if ours.is_none() && base.is_some() {
        println!("{id}: skipped {path}, which blib deleted");
        return;
    }
    let merged = if ours == base { theirs } else { merge(ours.unwrap_or_default(), &base.unwrap_or_default(), &theirs, path, id) };
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, merged).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if new.mode == "100755" { 0o755 } else { 0o644 };
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    }
}

/// Three-way merge, for the few files blib has changed itself.
fn merge(ours: Vec<u8>, base: &[u8], theirs: &[u8], path: &str, id: &str) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("blib-sync-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, data: &[u8]| {
        let file = dir.join(name);
        fs::write(&file, data).unwrap();
        file
    };
    let files = [write("ours", &ours), write("base", base), write("theirs", theirs)];
    let out = Command::new("git").args(["merge-file", "-p"]).args(&files).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(out.status.success(), "{id} conflicts with blib's own change to {path}; nothing after it was synced");
    out.stdout
}

fn commit_as(root: &Path, commit: &Commit) {
    git::bytes(root, &["add", "--all", "packages"]);
    if git::text(root, &["diff", "--cached", "--name-only"]).is_empty() {
        return;
    }
    // `Name <email> seconds zone`
    let (who, date) = commit.author.split_once("> ").unwrap();
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["commit", "--quiet", "--no-verify", "--cleanup=verbatim", "--file=-"])
        .arg(format!("--author={who}>"))
        .arg(format!("--date=@{date}"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(commit.message.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "commit {}", commit.id);
}

fn verify(repo: &Repo) {
    let renamer = Renamer::new(repo.config.renames());
    let mut expected = BTreeMap::new();
    for source in &repo.config.sources {
        let from = repo.source(source);
        let mut objects = git::Objects::open(&from);
        for (path, entry) in history::tree(&from, source, &synced(repo, source)) {
            if entry.mode.starts_with("100") {
                let data = renamer.file(&path, objects.read(&entry.id));
                expected.insert(renamer.path(&path), data);
            }
        }
    }
    let mut differ = 0;
    for (path, data) in &expected {
        if fs::read(repo.root.join(path)).ok().as_ref() != Some(data) {
            differ += 1;
            println!("{path}");
        }
    }
    println!("{} files, {differ} differ from their source", expected.len());
}
