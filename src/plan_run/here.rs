//! The local verify judges a changed criteria file from what it holds already, once the files are the ones of HEAD.
//! Only a file that this judgement does not pass is judged again as the host judges it.

use super::{Landing, Trees, Verifying, landed_on, rows_of, rules_named};
use crate::base_listing;
use crate::git;
use crate::named_commits;
use crate::own_rules;
use crate::regression_run::plain;
use crate::service;
use crate::stored_proof;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) struct Here<'a> {
    root: PathBuf,
    /// The commit that the base shares with HEAD.
    pub(super) start: &'a str,
    head: &'a str,
    asked: &'a str,
    /// The files that differ between `start` and HEAD.
    changed: &'a BTreeSet<String>,
    base_files: BTreeSet<String>,
    head_files: BTreeSet<String>,
}

impl<'a> Here<'a> {
    pub(crate) fn new(
        root: &Path,
        (asked, start, head): (&'a str, &'a str, &'a str),
        changed: &'a BTreeSet<String>,
    ) -> Result<Here<'a>, CheckError> {
        let root = root.canonicalize().map_err(crate::work::io)?;
        let base_files = plain(base_listing::files(&root, start)?);
        let is_there = |file: &&String| {
            git::name_of(file).is_some_and(|name| git::is_project_file(&root, &name))
        };
        let head_files = base_files.union(changed).filter(is_there).cloned();
        let head_files = head_files.collect();
        Ok(Here {
            root,
            start,
            head,
            asked,
            changed,
            base_files,
            head_files,
        })
    }

    /// The bytes of a file at `start`. Git is asked only for a file that the work changes.
    pub(super) fn at_start(&self, file: &str) -> Result<Option<Vec<u8>>, CheckError> {
        if !self.base_files.contains(file) {
            return Ok(None);
        }
        let name = git::name_of(file).unwrap_or_default();
        if self.changed.contains(file) {
            Ok(Some(git::blob_at(&self.root, self.start, &name)?))
        } else {
            Ok(git::read_project_file(&self.root, &name))
        }
    }

    /// The first line of the refusal of a changed criteria file that the host prints with no test run. A row that
    /// only waits for a run gives none.
    pub(crate) fn fault(&self, file: &str) -> Result<Option<String>, CheckError> {
        let name = git::name_of(file).unwrap_or_default();
        let body = git::read_project_file(&self.root, &name);
        let Some(body) = body.filter(|body| stored_proof::is_criteria(file, body)) else {
            return Ok(None);
        };
        let Ok(text) = std::str::from_utf8(&body) else {
            return Ok(None);
        };
        if !self.head_files.contains(file)
            || service::has_rows(text)
                && service::owed(&self.root, &self.root, self.asked, file)?.is_some()
        {
            return Ok(None);
        }
        // A landed row only excuses a fault, but for a regression row it can also be one.
        let has_regression = rows_of(text)
            .iter()
            .any(|row| row["proof"]["kind"] == "regression");
        if !has_regression && self.judged(file, text, None, &[]).is_none() {
            return Ok(None);
        }
        let before = self.at_start(file)?;
        let is_same = before
            .as_deref()
            .is_some_and(|before| stored_proof::says_the_same(before, &body));
        if is_same || self.judged(file, text, before.clone(), &[]).is_none() {
            return Ok(None);
        }
        if stored_proof::is_stored(&self.root, (self.asked, self.head), file, text)? {
            return Ok(None);
        }
        let project = self.at_start("hard-eng.json")?;
        let elsewhere = landed_on(&self.root, project, self.start, self.head)?;
        Ok(self.judged(file, text, before, &elsewhere))
    }

    /// `before`: the criteria file at `start`, whose rows have landed, as have those at the commits of `elsewhere`.
    fn judged(
        &self,
        file: &str,
        text: &str,
        before: Option<Vec<u8>>,
        elsewhere: &[String],
    ) -> Option<String> {
        let named_rules = rules_named(text);
        let rules = if named_rules.is_empty() {
            BTreeSet::new()
        } else {
            own_rules::read_of(named_rules, Some(&self.head_files)).ok()?
        };
        let mut trees = Trees {
            base: self.base_files.clone(),
            head: self.head_files.clone(),
            rules,
        };
        let mut landings = vec![trees.landing_of(self.start, before, self.base_files.clone())];
        for commit in elsewhere {
            landings.push(trees.landing(&self.root, commit, file).ok()?);
        }
        let named = named_commits::read(&self.root, self.asked, self.head, file, text);
        trees.add_gone(landings.iter().flat_map(Landing::fixes));
        trees.base.extend(landings.iter().flat_map(Landing::tests));
        let verifying = Verifying {
            root: &self.root,
            disk: &self.root,
            base: self.start,
            file,
            text,
            trees: &trees,
            landings: &landings,
            named: &named,
            leaves_service: false,
            runs_tests: false,
            here: Some(self),
        };
        let (summary, _) = verifying.run(|| Err("no test runs here".into())).ok()?;
        (!summary.passed).then(|| summary.lines.into_iter().next().unwrap_or_default())
    }

    pub(super) fn source_at(
        &self,
        commit: &str,
        file: &str,
    ) -> Result<Option<Vec<u8>>, CheckError> {
        if commit == self.start {
            return self.at_start(file);
        }
        let name = git::name_of(file).unwrap_or_default();
        Ok(git::file_at(&self.root, commit, &name)?)
    }

    pub(super) fn head_commit(&self) -> &str {
        self.head
    }

    pub(super) fn changed(&self) -> &BTreeSet<String> {
        self.changed
    }
}
