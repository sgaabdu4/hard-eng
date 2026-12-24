//! What a change makes of the ways to start a production deploy. The jobs of all CI files are judged, because a file can call another one.

use crate::deploy_start::{self, Found, Judged, Project, is_pipeline};
use crate::git::{self, Change, Texts};
use crate::own_rules::Fresh;
use crate::project;
use crate::work::CheckError;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const SHOWN: usize = 10;
const WORKFLOWS: &str = ".github/workflows";

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
    unknown: Vec<Found>,
    pub(crate) unread: BTreeMap<String, String>,
    apart: BTreeMap<String, BTreeSet<String>>,
}

pub(crate) struct Before {
    root: std::path::PathBuf,
    base: String,
    changed: BTreeMap<String, Option<String>>,
}

type Asked<'a> = dyn Fn(&str) -> Result<Option<String>, CheckError> + 'a;

fn text(bytes: Option<Vec<u8>>) -> Option<String> {
    bytes.and_then(|bytes| String::from_utf8(bytes).ok())
}

/// The CI files and each file that they include.
fn gathered(start: Vec<String>, read: &Asked<'_>) -> Result<BTreeMap<String, String>, CheckError> {
    let mut texts = BTreeMap::new();
    let mut waiting = start;
    let mut seen = BTreeSet::new();
    while let Some(path) = waiting.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Some(text) = read(&path)? {
            waiting.extend(deploy_start::includes(&path, &text));
            texts.insert(path, text);
        }
    }
    Ok(texts)
}

fn pipelines(root: &Path) -> Vec<String> {
    let named = fs::read_dir(root.join(WORKFLOWS)).into_iter().flatten();
    let workflows = named.filter_map(|entry| {
        let name = entry.ok()?.file_name();
        Some(format!("{WORKFLOWS}/{}", name.to_str()?))
    });
    workflows
        .chain([deploy_start::GITLAB_FILE.to_owned()])
        .filter(|path| is_pipeline(path))
        .collect()
}

impl Before {
    /// Taken before the texts go to the rules.
    pub(crate) fn of(
        root: &Path,
        base: &str,
        changes: &[Change],
        texts: &BTreeMap<String, Texts>,
    ) -> Before {
        let is_yaml = |path: &str| path.ends_with(".yml") || path.ends_with(".yaml");
        let changed = changes.iter().map(|change| change.path.as_str());
        let known = changed
            .filter(|path| is_yaml(path) || *path == project::FILE)
            .map(|path| {
                let text = texts.get(path).and_then(|both| both.before.clone());
                (path.to_owned(), text)
            });
        Before {
            root: root.to_path_buf(),
            base: base.to_owned(),
            changed: known.collect(),
        }
    }

    fn read(&self, path: &str) -> Result<Option<String>, CheckError> {
        match self.changed.get(path) {
            None => Ok(text(git::read_project_file(&self.root, path))),
            Some(Some(before)) => Ok(Some(before.clone())),
            Some(None) => Ok(text(git::file_at(&self.root, &self.base, path)?)),
        }
    }

    pub(crate) fn weigh(&self, fresh: &Fresh) -> Result<Weighed, CheckError> {
        if self.changed.is_empty() {
            return Ok(Weighed::default());
        }
        let now = gathered(pipelines(&self.root), &|path| {
            Ok(text(git::read_project_file(&self.root, path)))
        })?;
        if !self
            .changed
            .keys()
            .any(|path| path == project::FILE || is_pipeline(path) || now.contains_key(path))
        {
            return Ok(Weighed::default());
        }
        let named = |text: Option<String>| text.and_then(|text| project::named_base(&text));
        let base_branch = named(text(git::read_project_file(&self.root, project::FILE)));
        let judged = deploy_start::judge(&Project {
            texts: &now,
            base_branch: base_branch.as_deref(),
        });
        let was = if judged.refused.is_empty() && judged.unknown.is_empty() {
            Judged::default()
        } else {
            let changed = self.changed.keys().filter(|path| is_pipeline(path));
            let start = pipelines(&self.root).into_iter().chain(changed.cloned());
            let texts = gathered(start.collect(), &|path| self.read(path))?;
            let base_branch = named(self.read(project::FILE)?);
            deploy_start::judge(&Project {
                texts: &texts,
                base_branch: base_branch.as_deref(),
            })
        };
        Ok(self.compared(judged, &was, fresh))
    }

    fn compared(&self, judged: Judged, was: &Judged, fresh: &Fresh) -> Weighed {
        // A file that moved keeps its old places.
        let is_same = |one: &Found, old: &Found| {
            (&one.job, one.rule) == (&old.job, old.rule)
                && one.is_within(old)
                && (one.file == old.file || !self.root.join(&old.file).exists())
        };
        let mut weighed = Weighed::default();
        for one in judged.refused {
            // The lines of a moved file all count as added.
            let is_old = was.refused.iter().any(|old| {
                is_same(&one, old) && (one.file != old.file || !fresh.has(&one.file, one.line))
            });
            if is_old {
                weighed.old += 1;
            } else {
                weighed.new.push(one);
            }
        }
        weighed.unknown = judged
            .unknown
            .into_iter()
            .filter(|one| !was.unknown.iter().any(|old| is_same(one, old)))
            .collect();
        weighed.unread = judged
            .unread
            .into_iter()
            .filter(|(path, _)| self.changed.contains_key(path))
            .collect();
        weighed.apart = judged
            .apart
            .into_iter()
            .filter(|(path, _)| self.changed.contains_key(path))
            .collect();
        weighed
    }
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let refused = self.new.iter().map(|one| {
            if one.rule == deploy_start::MIXED {
                return format!("{}: job `{}`: {}", one.file, one.job, one.by);
            }
            format!(
                "{}: job `{}` goes to production on {}",
                one.file, one.job, one.by
            )
        });
        let unknown = self.unknown.iter().map(|one| {
            if one.rule == deploy_start::MIXED {
                let (file, job, by) = (&one.file, &one.job, &one.by);
                return format!("{file}: not known for job `{job}` if {by}");
            }
            format!(
                "{}: not known if job `{}` can go to production on {}",
                one.file, one.job, one.by
            )
        });
        let unread = self
            .unread
            .iter()
            .map(|(path, why)| format!("{path}: not judged for deploys, {why}"));
        let apart = self.apart.iter().map(|(path, all)| {
            let all: Vec<String> = all.iter().map(|one| format!("`{one}`")).collect();
            let all = all.join(", ");
            format!("{path}: its deploys are judged without {all}, which this check does not read")
        });
        let mut all: Vec<String> = refused.chain(unknown).chain(unread).chain(apart).collect();
        let more = all.len().saturating_sub(SHOWN);
        if more > 0 {
            all.drain(SHOWN..);
            all.push(format!(
                "{more} more lines about deploys, listed in the evidence"
            ));
        }
        all
    }

    pub(crate) fn body(&self) -> Value {
        let list = |found: &[Found]| -> Vec<Value> {
            let shown = |one: &Found| json!({ "file": one.file, "job": one.job, "by": one.by });
            found.iter().map(shown).collect()
        };
        json!({
            "refused": list(&self.new),
            "not_known": list(&self.unknown),
            "unread": self.unread,
            "without": self.apart,
        })
    }
}
