//! If a change only moves versions, from the content of its files.

pub mod number;

use crate::git::Edit;
use std::fmt;

/// One file of the change with its text on both sides. A lock that stands for a changed package
/// file is one too when it does not change.
#[derive(Debug, Clone)]
pub struct File {
    pub edit: Edit,
    pub before: String,
    pub after: String,
}

/// With no old version the package came, and with no new one it went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub file: String,
    pub package: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl fmt::Display for Move {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: {}", self.file, self.package)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Yes(Vec<Move>),
    No { file: String, why: String },
}

/// If the files hold a move of versions and nothing else.
pub fn judge(files: &[File]) -> Answer {
    Answer::No {
        file: files.first().map_or(".", |file| &file.edit.path).to_owned(),
        why: "is not judged yet".into(),
    }
}
