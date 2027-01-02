//! What the landings of a plan say on its rows: which test a row had, and whether it stands.

use super::{Kept, Landing, Verifying, test_facts, text_of};
use crate::criteria::NamedTest;
use crate::git;
use crate::origin;
use crate::plan_text;
use crate::regression::{BaseRowFacts, Facts, TestFacts};
use crate::test_calls::{self, Calls};
use crate::work::{CheckError, has_modules_folder};
use std::collections::BTreeSet;
use std::path::Path;

/// The newest commits of the default branch and of the base branch of the project that `head` holds and the
/// base lacks. What they hold has passed its own request, so a release or a join does not prove it again.
/// The project file of the base names the branch, so a change cannot name one for itself.
pub(crate) fn landed_elsewhere(
    root: &Path,
    base: &str,
    head: &str,
) -> Result<Vec<String>, CheckError> {
    let project = git::file_at(root, base, "hard-eng.json")?;
    landed_on(root, project, base, head)
}

/// `project`: the project file at `base`.
pub(super) fn landed_on(
    root: &Path,
    project: Option<Vec<u8>>,
    base: &str,
    head: &str,
) -> Result<Vec<String>, CheckError> {
    let project = project
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| crate::project::named_base(&text));
    let mut found = Vec::new();
    for branch in git::origin_default(root)?
        .into_iter()
        .chain(origin::default_branch())
        .chain(project)
    {
        let Ok(tip) = git::resolve(root, &format!("refs/remotes/origin/{branch}")) else {
            continue;
        };
        let Ok(shared) = git::merge_base(root, &tip, head) else {
            continue;
        };
        let is_in_base =
            shared == base || git::merge_base(root, &shared, base).is_ok_and(|one| one == shared);
        if !is_in_base && !found.contains(&shared) {
            found.push(shared);
        }
    }
    Ok(found)
}

impl Verifying<'_> {
    pub(super) fn base_row(&self, id: &str) -> Option<&BaseRowFacts> {
        let row = self.landings.first()?.rows.get(id)?;
        (!row.fixes.is_empty()).then_some(row)
    }

    /// The fault of a landed row with the same fixes and another test.
    pub(super) fn other_test(&self, row: &Facts) -> Result<Option<&'static str>, CheckError> {
        let landed = self.landings.iter().filter_map(|one| {
            let old = one.rows.get(&row.id)?;
            (old.fixes == row.fixes && old.test != row.test).then_some((&one.commit, &old.test))
        });
        let mut first = None;
        for (commit, old) in landed {
            if self.stands(commit, old, &row.test)? {
                return Ok(Some(plan_text::OLD_TEST_STANDS));
            }
            first.get_or_insert(old);
        }
        Ok(first
            .filter(|old| old.name != row.test.name)
            .map(|_| plan_text::OTHER_TEST))
    }

    /// `None`: no landing holds this row with this test. A test is the same one when only its title or its file is new.
    pub(super) fn kept(
        &self,
        id: &str,
        test: &NamedTest,
        fixes: &[String],
    ) -> Result<Option<Kept>, CheckError> {
        let fixes: BTreeSet<String> = fixes.iter().cloned().collect();
        let head = test_facts(test);
        let now = text_of(self.root, &test.file)
            .ok()
            .and_then(|source| test_calls::untitled(&test.file, &source, &test.name));
        for Landing { commit, rows } in self.landings {
            let Some(old) = rows.get(id).filter(|old| old.fixes == fixes) else {
                continue;
            };
            let then = self.untitled_at(commit, &old.test)?;
            let is_same = now.is_some() && then == now;
            if old.test != head && self.stands(commit, &old.test, &head)? {
                continue;
            }
            if old.test == head {
                if self.holds(commit, &old.test)? {
                    return Ok(Some(if is_same || now.is_none() {
                        Kept::Same
                    } else {
                        Kept::OtherText
                    }));
                }
            } else if is_same {
                return Ok(Some(if old.test.name == test.name {
                    Kept::Same
                } else {
                    Kept::OtherTitle
                }));
            } else if now.is_some() && !self.holds(commit, &old.test)? {
                let title = test_calls::own_title(&old.test.name);
                let file = git::name_of(&old.test.file).unwrap_or_default();
                for change in git::commits_with(self.root, commit, title, &file)? {
                    if let Some(last) = self.untitled_at(&format!("{change}^"), &old.test)? {
                        if Some(last) == now {
                            return Ok(Some(Kept::OtherTitle));
                        }
                        break;
                    }
                }
            }
        }
        Ok(None)
    }

    /// Whether the working tree, which is the head here, still has the test `old` of `commit` at its place, beside
    /// the test that the row names `now`.
    pub(super) fn stands(
        &self,
        commit: &str,
        old: &TestFacts,
        now: &TestFacts,
    ) -> Result<bool, CheckError> {
        let Ok(source) = text_of(self.root, &old.file) else {
            return Ok(false);
        };
        let path = self
            .source_at(commit, &old.file)?
            .and_then(|source| test_calls::path_of(&old.file, &source, &old.name));
        let own = (now.file == old.file).then_some(now.name.as_str());
        let old_name = (old.name.as_str(), path.as_deref());
        Ok(test_calls::still_has(&old.file, &source, old_name, own))
    }

    pub(super) fn source_at(&self, commit: &str, file: &str) -> Result<Option<String>, CheckError> {
        let name = git::name_of(file).unwrap_or_default();
        if has_modules_folder(&name) {
            return Ok(None);
        }
        let bytes = match self.here {
            Some(here) => here.source_at(commit, file)?,
            None => git::file_at(self.root, commit, &name)?,
        };
        Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
    }

    pub(super) fn untitled_at(
        &self,
        commit: &str,
        test: &TestFacts,
    ) -> Result<Option<String>, CheckError> {
        let source = self.source_at(commit, &test.file)?;
        Ok(source.and_then(|source| test_calls::untitled(&test.file, &source, &test.name)))
    }

    pub(super) fn holds(&self, commit: &str, test: &TestFacts) -> Result<bool, CheckError> {
        let source = self.source_at(commit, &test.file)?;
        Ok(source.is_some_and(|source| {
            if test_calls::is_unread(&test.file) {
                return test_calls::has_name(&source, &test.name);
            }
            test_calls::named(&test.file, &source, &test.name)
                .is_ok_and(|calls| calls != Calls::None)
        }))
    }
}
