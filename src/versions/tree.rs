use super::dart::Hosted;
use super::rule::order;
use super::tools::Source;
use super::{actions, dart, packages, program, sdk, tools, unread};
use crate::foreign::is_in_skills;
use crate::git;
use crate::version_only::bun_lock::Need;
use crate::version_only::number::fits;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Package,
    Action,
    Tool,
    /// A package of a `pubspec.lock`. Dart and npm have packages of one name.
    Dart,
    /// The Flutter or Dart SDK of `hard-eng.json`.
    Sdk,
}

impl Kind {
    pub(super) fn word(self) -> &'static str {
        match self {
            Kind::Package => "package",
            Kind::Action => "action",
            Kind::Tool => "tool",
            Kind::Dart => "Dart package",
            Kind::Sdk => "SDK",
        }
    }
}

/// How to ask about a name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum From {
    /// A package of a registry, with the folder whose settings name that registry and with the
    /// host when the lock takes it from another registry than the public one.
    Bun {
        folder: String,
        elsewhere: Option<String>,
    },
    /// An action of a repository of the host, pinned to this commit.
    Host { commit: String },
    /// A tool of `tools.lock.json`, or the program of a project.
    Tool(Vec<Source>),
    /// A package that a `pubspec.lock` takes from a registry.
    Pub(Hosted),
    /// The SDK, by the list of releases of its maker.
    Sdk,
}

/// One version in use, with the file that names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Held {
    pub(super) kind: Kind,
    pub(super) name: String,
    pub(super) file: String,
    /// The line of a pin that stands in its file alone.
    pub(super) line: Option<usize>,
    pub(super) version: String,
    pub(super) from: From,
    pub(super) forced: Forced,
}

/// What an override that gives a version cannot leave.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Forced {
    /// What the packages ask for that get this version, when no folder of the project asks for it.
    pub(super) needs: BTreeSet<Need>,
    /// The versions that its key names, or empty for all.
    pub(super) versions: String,
}

/// Why an override does not take a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bar<'a> {
    User(&'a Need),
    Key(&'a str),
}

impl Held {
    /// What keeps this release away. For its users a step inside the sign `^` is free, for the override itself took such
    /// steps.
    pub(super) fn barred_by(&self, release: &str) -> Option<Bar<'_>> {
        let (now, to) = (order(&self.version)?, order(release)?);
        let key = self.forced.versions.as_str();
        if !key.is_empty() && fits(key, &now) == Some(true) && fits(key, &to) == Some(false) {
            return Some(Bar::Key(key));
        }
        if now.stays_in_caret() == to.stays_in_caret() {
            return None;
        }
        let is_out = |need: &&Need| fits(&need.range, &to) == Some(false);
        self.forced.needs.iter().find(is_out).map(Bar::User)
    }

    /// The name of the row in the stored copy.
    pub(super) fn key(&self) -> String {
        format!("{} {}", self.kind.word(), self.name)
    }

    pub(super) fn place(&self) -> String {
        match self.line {
            Some(line) => format!("{}:{line}", self.file),
            None => self.file.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Found {
    pub(super) held: BTreeSet<Held>,
    /// What is there and is not judged, one line each.
    pub(super) notes: Vec<String>,
}

impl Found {
    pub(super) fn leave(&mut self, line: String) {
        self.note(format!("not read {line}"));
    }

    pub(super) fn note(&mut self, line: String) {
        if !self.notes.contains(&line) {
            self.notes.push(line);
        }
    }
}

/// A skill of agents belongs to the tool that installed it, and that tool writes its files again.
fn own(mut files: Vec<String>) -> Vec<String> {
    files.retain(|file| !is_in_skills(file));
    files
}

/// The files of a commit, or the present ones.
pub(super) struct Tree<'a> {
    root: &'a Path,
    commit: Option<String>,
    pub(super) files: Vec<String>,
}

impl<'a> Tree<'a> {
    pub(super) fn present(root: &'a Path) -> Result<Tree<'a>, String> {
        Ok(Tree {
            root,
            commit: None,
            files: own(git::tree_files(root, "").map_err(|error| error.0)?),
        })
    }

    pub(super) fn at(root: &'a Path, commit: String) -> Result<Tree<'a>, String> {
        Ok(Tree {
            root,
            files: own(git::files_at(root, &commit, ".").map_err(|error| error.0)?),
            commit: Some(commit),
        })
    }

    pub(super) fn text(&self, file: &str) -> Result<String, String> {
        let bytes = match &self.commit {
            None => git::read_project_file(self.root, file),
            Some(commit) => git::blob_at(self.root, commit, file).ok(),
        };
        bytes
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| "is no regular UTF-8 file".to_owned())
    }

    pub(super) fn read(&self) -> Found {
        let mut found = Found::default();
        packages::read(self, &mut found);
        dart::read(self, &mut found);
        actions::read(self, &mut found);
        tools::read(self, &mut found);
        program::read(self, &mut found);
        sdk::read(self, &mut found);
        unread::read(self, &mut found);
        found
    }
}
