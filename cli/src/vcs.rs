//! Finds the version of a target that a link was last reviewed against.

use crate::graph::ResolvedTarget;
use crate::hash;
use crate::model::Target;
use similar::TextDiff;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const MAX_HISTORY_COMMITS: usize = 200;

#[derive(Debug, Clone)]
pub enum DiffOutcome {
    Diff { rev: String, unified: String },
    Unavailable(String),
}

/// Past versions of the project's files, read from git or jj at most once each.
pub struct History {
    root: PathBuf,
    /// Opened on first use. `None` if the project is in no such repository.
    git: Option<Option<Repository>>,
    jj: Option<Option<Repository>>,
    files: HashMap<(Vcs, String), FileHistory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Vcs {
    Git,
    Jj,
}

/// Versions of one file, newest first. They are read as far back as a search needs.
struct FileHistory {
    revisions: std::vec::IntoIter<String>,
    versions: Vec<Version>,
}

struct Version {
    rev: String,
    body: String,
    hash: String,
    /// Hash and position in `body` of every section.
    sections: HashMap<String, (String, Range<usize>)>,
}

impl History {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            git: None,
            jj: None,
            files: HashMap::new(),
        }
    }

    // @special: docs/L1-cli#cmd-check@a099a3e80cee
    /// Diff between the version of `target` with hash `seen` and its current text.
    pub fn diff_since_seen(
        &mut self,
        target: &Target,
        seen: Option<&str>,
        current: &ResolvedTarget,
    ) -> DiffOutcome {
        let Some(seen) = seen else {
            return DiffOutcome::Unavailable("no seen hash recorded".into());
        };
        let file = current
            .disk_path
            .strip_prefix(&self.root)
            .unwrap_or(current.disk_path)
            .to_string_lossy()
            .replace('\\', "/");

        for vcs in [Vcs::Git, Vcs::Jj] {
            if let Some((rev, old)) = self.find(
                vcs,
                &file,
                target.section.as_deref(),
                current.is_markdown,
                seen,
            ) {
                return DiffOutcome::Diff {
                    rev: rev.chars().take(12).collect(),
                    unified: format_unified_diff(&target.display(), old, current.text),
                };
            }
        }
        DiffOutcome::Unavailable(format!(
            "seen hash {seen} not found in VCS history (outside git/jj or squashed)"
        ))
    }

    fn find(
        &mut self,
        vcs: Vcs,
        file: &str,
        section: Option<&str>,
        is_markdown: bool,
        seen: &str,
    ) -> Option<(&str, &str)> {
        let slot = match vcs {
            Vcs::Git => &mut self.git,
            Vcs::Jj => &mut self.jj,
        };
        let repository = slot
            .get_or_insert_with(|| Repository::open(vcs, &self.root))
            .as_mut()?;
        let history = self
            .files
            .entry((vcs, file.to_string()))
            .or_insert_with(|| FileHistory {
                revisions: revisions(vcs, &self.root, file)
                    .unwrap_or_default()
                    .into_iter(),
                versions: Vec::new(),
            });

        let mut next = 0;
        loop {
            while next < history.versions.len() {
                if history.versions[next]
                    .part(section)
                    .is_some_and(|(hash, _)| hash == seen)
                {
                    let version = &history.versions[next];
                    return Some((&version.rev, version.part(section)?.1));
                }
                next += 1;
            }
            let rev = history.revisions.next()?;
            if let Some(raw) = repository.read(&rev, file) {
                history.versions.push(Version::new(rev, &raw, is_markdown));
            }
        }
    }
}

impl Version {
    fn new(rev: String, raw: &str, is_markdown: bool) -> Self {
        let body = if is_markdown {
            hash::split_frontmatter(raw).body
        } else {
            hash::lf(raw).into_owned()
        };
        let sections = hash::scan_text(&body, is_markdown, 1)
            .sections
            .into_iter()
            .map(|section| (section.id, (section.hash, section.range)))
            .collect();
        Self {
            rev,
            hash: hash::content_hash(&body),
            sections,
            body,
        }
    }

    /// Hash and text of a section, or of the whole file.
    fn part(&self, section: Option<&str>) -> Option<(&str, &str)> {
        match section {
            None => Some((&self.hash, &self.body)),
            Some(id) => {
                let (hash, range) = self.sections.get(id)?;
                Some((hash, &self.body[range.clone()]))
            }
        }
    }
}

/// A running `git cat-file --batch`, which reads any number of files with one process.
struct Repository {
    process: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    /// Path from the top of the repository to the project, empty or ending in `/`.
    prefix: String,
}

impl Repository {
    fn open(vcs: Vcs, root: &Path) -> Option<Self> {
        let mut command = Command::new("git");
        command.current_dir(root);
        let prefix = match vcs {
            Vcs::Git => output(root, "git", &["rev-parse", "--show-prefix"])?,
            // jj stores commits in a git repository, under the same IDs.
            Vcs::Jj => {
                command
                    .arg("--git-dir")
                    .arg(output(root, "jj", &["git", "root"])?);
                let top = PathBuf::from(output(root, "jj", &["root"])?);
                let inside = root.canonicalize().ok()?;
                let inside = inside.strip_prefix(top.canonicalize().ok()?).ok()?;
                let mut prefix = inside.to_string_lossy().replace('\\', "/");
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix
            }
        };
        let mut process = command
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        Some(Self {
            input: process.stdin.take()?,
            output: BufReader::new(process.stdout.take()?),
            process,
            prefix,
        })
    }

    /// The text of a file at a revision, if it exists there and is UTF-8.
    fn read(&mut self, rev: &str, file: &str) -> Option<String> {
        writeln!(self.input, "{rev}:{}{file}", self.prefix).ok()?;
        self.input.flush().ok()?;
        // `<object> <type> <size>`, the content and a newline, or `<request> missing`.
        let mut header = String::new();
        self.output.read_line(&mut header).ok()?;
        let size: usize = match header.split_whitespace().collect::<Vec<_>>()[..] {
            [_, _, size] => size.parse().ok()?,
            _ => return None,
        };
        let mut content = vec![0; size + 1];
        self.output.read_exact(&mut content).ok()?;
        content.pop();
        String::from_utf8(content).ok()
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Commits that changed a file, newest first.
fn revisions(vcs: Vcs, root: &Path, file: &str) -> Option<Vec<String>> {
    let limit = MAX_HISTORY_COMMITS.to_string();
    let log = match vcs {
        Vcs::Git => output(
            root,
            "git",
            &["log", "--format=%H", "-n", &limit, "--", file],
        ),
        Vcs::Jj => {
            let template = "commit_id ++ \"\\n\"";
            let args = [
                "log",
                "--no-graph",
                "-r",
                "::@",
                "-n",
                &limit,
                "-T",
                template,
                file,
            ];
            output(root, "jj", &args)
        }
    }?;
    Some(log.lines().map(str::to_string).collect())
}

/// Trimmed standard output of a command, if it succeeds.
fn output(root: &Path, program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .current_dir(root)
        .args(args)
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim().to_string())
}

fn format_unified_diff(label: &str, old_text: &str, new_text: &str) -> String {
    let old_norm = hash::lf(old_text);
    let new_norm = hash::lf(new_text);
    TextDiff::from_lines(old_norm.as_ref(), new_norm.as_ref())
        .unified_diff()
        .context_radius(3)
        .header(&format!("seen/{label}"), &format!("now/{label}"))
        .to_string()
}
