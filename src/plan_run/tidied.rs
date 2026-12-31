use super::{CheckError, Verifying};
use crate::regression::{self, BaseFacts, Choice, CommitFacts, Facts};
use crate::regression_run::{Ask, History, Unfixed};
use crate::test_calls;
use std::collections::BTreeSet;

impl Verifying<'_> {
    /// The line of commits of the test under this title.
    fn line_of(
        &self,
        head: &str,
        title: &str,
    ) -> Result<(BaseFacts, Vec<CommitFacts>), CheckError> {
        let history = History::read(self.root, self.base, head, &BTreeSet::from([title]))?;
        history.of(self.root, title)
    }

    /// The commit before the first change of the fix after the test came, followed back through earlier titles of the
    /// test with the same text. There the old code runs whole, with the test as it was.
    pub(super) fn then_ask(&self, head: &str, facts: &Facts) -> Result<Option<Ask>, CheckError> {
        let mut row = facts.clone();
        // Before each place, the title that the test had; the oldest last.
        let mut titles: Vec<(usize, String)> = Vec::new();
        for _ in 0..3 {
            let Some((at, file)) = regression::start(&row) else {
                break;
            };
            let Some(commit) = row.commits.get(at) else {
                break;
            };
            let parent = at.checked_sub(1).and_then(|one| row.commits.get(one));
            let parent = parent.map_or(&row.base.id, |one| &one.id);
            let title = titles.last().map_or(&row.test.name, |(_, title)| title);
            let (Some(now), Some(then)) = (
                self.source_at(&commit.id, file)?,
                self.source_at(parent, file)?,
            ) else {
                break;
            };
            let Some(old) = test_calls::earlier_title(file, &then, &now, title) else {
                break;
            };
            let (base, commits) = self.line_of(head, &old)?;
            let is_same_line = commits.len() == row.commits.len()
                && commits
                    .iter()
                    .zip(&row.commits)
                    .all(|(one, two)| one.id == two.id);
            if !is_same_line {
                break;
            }
            for (one, mine) in commits.into_iter().zip(&mut row.commits).take(at) {
                mine.holders = one.holders;
            }
            row.base.holders = base.holders;
            titles.push((at, old));
        }
        let Choice::Replay {
            commit,
            replay_file,
            ..
        } = regression::choose(&row)
        else {
            return Ok(None);
        };
        let place = row.commits.iter().position(|one| one.id == commit);
        let then = titles
            .iter()
            .rfind(|(at, _)| place.is_none_or(|place| place < *at));
        Ok(Some(Ask {
            commit,
            name: then.map_or(&facts.test.name, |(_, title)| title).clone(),
            replay_file,
            head_file: facts.test.file.clone(),
            // The base, so that a fault that the branch brought and took away again proves nothing.
            unfixed: Some(Unfixed {
                commit: facts.base.id.clone(),
                files: facts.fixes.clone(),
            }),
            is_known_old: false,
            head_name: facts.test.name.clone(),
            is_then: true,
        }))
    }
}
