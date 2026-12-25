//! Thin wrappers over the `git` command line.

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

pub fn bytes(repo: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .stderr(Stdio::inherit())
        .output()
        .expect("run git");
    assert!(out.status.success(), "git {args:?} failed in {}", repo.display());
    out.stdout
}

pub fn text(repo: &Path, args: &[&str]) -> String {
    String::from_utf8(bytes(repo, args))
        .expect("git output is UTF-8")
        .trim_end()
        .to_string()
}

/// Reads objects from one long-lived `git cat-file --batch`.
pub struct Objects {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Objects {
    pub fn open(repo: &Path) -> Self {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("run git cat-file");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self { child, input, output }
    }

    pub fn read(&mut self, id: &str) -> Vec<u8> {
        writeln!(self.input, "{id}").unwrap();
        self.input.flush().unwrap();
        let mut head = String::new();
        self.output.read_line(&mut head).unwrap();
        let size = head
            .split_whitespace()
            .nth(2)
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or_else(|| panic!("no object {id}: {head}"));
        let mut data = vec![0; size + 1];
        self.output.read_exact(&mut data).unwrap();
        data.pop();
        data
    }
}

impl Drop for Objects {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
