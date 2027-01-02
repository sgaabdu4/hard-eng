//! The local verify judges a changed criteria file from what it holds already, once the files are the ones of HEAD.
//! Only a file that this judgement does not pass is judged again as the host judges it.

use super::{Landing, Trees, Verifying, landed_on, rows_of, rules_named};
use crate::git;
use crate::named_commits;
use crate::origin;
use crate::own_rules;
use crate::project;
use crate::read_already;
use crate::regression_run::plain;
use crate::service;
use crate::stored_proof;
use crate::work::CheckError;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// A settings file that names one of these can make the bytes on the disk other than the ones of the commit.
const CHANGES_BYTES: [&str; 3] = ["filter=", "ident", "working-tree-encoding"];

pub(crate) struct Here<'a> {
    root: PathBuf,
    /// The commit that the base shares with HEAD.
    pub(super) start: &'a str,
    head: &'a str,
    asked: &'a str,
    /// The tree of HEAD.
    tree: &'a str,
    /// The files that differ between `start` and HEAD.
    changed: &'a BTreeSet<String>,
    base_files: BTreeSet<String>,
    head_files: BTreeSet<String>,
}

impl<'a> Here<'a> {
    pub(crate) fn new(
        root: &Path,
        (asked, start, head, tree): (&'a str, &'a str, &'a str, &'a str),
        changed: &'a BTreeSet<String>,
    ) -> Result<Here<'a>, CheckError> {
        let root = root.canonicalize().map_err(crate::work::io)?;
        let base_files = plain(read_already::files(&root, start)?);
        let is_there = |file: &&String| {
            git::name_of(file)
                .is_some_and(|name| git::is_project_file(&root, &name) || is_link(&root, &name))
        };
        let head_files = base_files.union(changed).filter(is_there).cloned();
        let head_files = head_files.collect();
        Ok(Here {
            root,
            start,
            head,
            asked,
            tree,
            changed,
            base_files,
            head_files,
        })
    }

    /// The bytes of a file at `start`. Git is asked only for a file that the work changes, or whose bytes on the
    /// disk can be other than the committed ones.
    pub(super) fn at_start(&self, file: &str) -> Result<Option<Vec<u8>>, CheckError> {
        if !self.base_files.contains(file) {
            return Ok(None);
        }
        let name = git::name_of(file).unwrap_or_default();
        if self.changed.contains(file) {
            Ok(Some(git::blob_at(&self.root, self.start, &name)?))
        } else {
            self.untouched(&name)
        }
    }

    /// Git holds a link as the text that it names. A checkout with other line ends puts a carriage return on the disk.
    fn untouched(&self, name: &str) -> Result<Option<Vec<u8>>, CheckError> {
        if is_link(&self.root, name) {
            let named = fs::read_link(self.root.join(name)).map_err(crate::work::io)?;
            return Ok(Some(named.into_os_string().into_vec()));
        }
        let Some(bytes) = git::read_project_file(&self.root, name) else {
            return Ok(None);
        };
        if bytes.contains(&b'\r') || may_be_converted(&self.root, name)? {
            return Ok(Some(git::blob_at(&self.root, self.start, name)?));
        }
        Ok(Some(bytes))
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
        if stored_proof::is_stored(&self.root, (self.asked, self.head, self.tree), file, text)? {
            return Ok(None);
        }
        let elsewhere = self.landed_elsewhere()?;
        Ok(self.judged(file, text, before, &elsewhere))
    }

    /// The same answer as `landed_elsewhere`, from the refs that the run has read. A branch at `start` or at the
    /// base shares no commit with HEAD that the base lacks.
    fn landed_elsewhere(&self) -> Result<Vec<String>, CheckError> {
        let project = self.at_start(project::FILE)?;
        let Some(refs) = read_already::refs(&self.root) else {
            return landed_on(&self.root, project, self.start, self.head);
        };
        let project = project
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| project::named_base(&text));
        let default = refs.get("refs/remotes/origin/HEAD").and_then(|(_, of)| {
            let branch = of.strip_prefix("refs/remotes/origin/")?;
            Some(branch.to_owned())
        });
        let mut found = Vec::new();
        for branch in default
            .into_iter()
            .chain(origin::default_branch())
            .chain(project)
        {
            let Some((tip, _)) = refs.get(&format!("refs/remotes/origin/{branch}")) else {
                continue;
            };
            if tip == self.start || tip == self.asked {
                continue;
            }
            let Ok(shared) = git::merge_base(&self.root, tip, self.head) else {
                continue;
            };
            let is_in_base = shared == self.start
                || git::merge_base(&self.root, &shared, self.start).is_ok_and(|one| one == shared);
            if !is_in_base && !found.contains(&shared) {
                found.push(shared);
            }
        }
        Ok(found)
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

/// A link that stands under folders only.
fn is_link(root: &Path, name: &str) -> bool {
    let is_one =
        |path: &Path| fs::symlink_metadata(root.join(path)).is_ok_and(|found| found.is_symlink());
    let path = Path::new(name);
    let mut folders = path.ancestors().skip(1);
    is_one(path) && !folders.any(|folder| !folder.as_os_str().is_empty() && is_one(folder))
}

/// Whether a `.gitattributes` on the way to the file, or the one of the clone, names a conversion.
fn may_be_converted(root: &Path, name: &str) -> Result<bool, CheckError> {
    let top = git::repository(root)?;
    let place = root.join(name);
    let folders = place.ancestors().skip(1);
    let settings = folders
        .take_while(|folder| folder.starts_with(&top))
        .map(|folder| folder.join(".gitattributes"))
        .chain([top.join(".git/info/attributes")]);
    Ok(settings.filter_map(|file| fs::read(file).ok()).any(|text| {
        CHANGES_BYTES
            .iter()
            .any(|word| text.windows(word.len()).any(|part| part == word.as_bytes()))
    }))
}

#[test]
fn an_untouched_link_is_read_as_the_text_that_it_names() -> Result<(), Box<dyn std::error::Error>> {
    let folder =
        crate::private::PrivateFolder::create(&std::env::temp_dir(), "hard-eng-here-test")?;
    let root = folder.path();
    let git = |args: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
        let out = crate::work::tool_command(std::path::Path::new("git"), root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    git(&["init", "-q"])?;
    std::os::unix::fs::symlink("price.rb", root.join("link.rb"))?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "link"])?;
    let head = git(&["rev-parse", "HEAD"])?;
    let tree = git(&["rev-parse", "HEAD^{tree}"])?;
    let changed = BTreeSet::new();
    let here = Here::new(root, (&head, &head, &head, &tree), &changed)?;
    assert_eq!(here.at_start("link.rb")?, Some(b"price.rb".to_vec()));
    Ok(())
}

#[test]
fn only_an_attribute_that_changes_bytes_sends_the_read_to_git()
-> Result<(), Box<dyn std::error::Error>> {
    let folder =
        crate::private::PrivateFolder::create(&std::env::temp_dir(), "hard-eng-here-words")?;
    let root = folder.path().canonicalize()?;
    let git = crate::work::tool_command(std::path::Path::new("git"), &root)
        .args(["init", "-q"])
        .status()?;
    assert!(git.success());
    let is_converted = |line: &str| -> Result<bool, Box<dyn std::error::Error>> {
        fs::write(root.join(".gitattributes"), line)?;
        Ok(may_be_converted(&root, "a.py")?)
    };
    for line in [
        "# ident filter=x\n",
        "identity.py text\n",
        "*.py -ident -filter\n",
        "*.py !ident merge=identity\n",
    ] {
        assert!(!is_converted(line)?, "{line}");
    }
    for line in [
        "*.py ident\n",
        "\"a b.py\" filter=x\n",
        "[attr]big filter=lfs\n",
        "*.py working-tree-encoding=UTF-16\n",
    ] {
        assert!(is_converted(line)?, "{line}");
    }
    Ok(())
}

#[test]
fn an_untouched_file_with_carriage_returns_is_read_as_it_is_committed()
-> Result<(), Box<dyn std::error::Error>> {
    let folder = crate::private::PrivateFolder::create(&std::env::temp_dir(), "hard-eng-here-cr")?;
    let root = folder.path();
    let git = |args: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
        let out = crate::work::tool_command(std::path::Path::new("git"), root)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    };
    git(&["init", "-q"])?;
    fs::write(root.join("a.py"), "one\ntwo\n")?;
    git(&["add", "-A"])?;
    git(&["commit", "-q", "-m", "one"])?;
    fs::write(root.join("a.py"), "one\r\ntwo\r\n")?;
    let head = git(&["rev-parse", "HEAD"])?;
    let tree = git(&["rev-parse", "HEAD^{tree}"])?;
    let changed = BTreeSet::new();
    let here = Here::new(root, (&head, &head, &head, &tree), &changed)?;
    assert_eq!(here.at_start("a.py")?, Some(b"one\ntwo\n".to_vec()));
    Ok(())
}
