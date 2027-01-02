use super::{Asked, CheckError, Verifying};
use crate::regression::{self, BaseFacts, Choice, CommitFacts, Facts};
use crate::regression_run::{self as run, Answer};
use crate::regression_run::{Ask, History, Unfixed};
use crate::test_calls;
use crate::work::Tool;
use std::collections::BTreeSet;

impl Verifying<'_> {
    /// For each told answer that did not prove its row, the run of the test's older form where that form caught the
    /// fault: a test then keeps that proof after a later title, helper or change.
    pub(super) fn older_forms(
        &self,
        head: &str,
        bun: Option<&Tool>,
        told: &[(&Asked, &Ask, Answer)],
    ) -> Result<Vec<(usize, Ask, Answer)>, CheckError> {
        let mut thens = Vec::new();
        for (at, (one, ask, answer)) in told.iter().enumerate() {
            if !answer.passes_before() && !answer.stops_before() {
                continue;
            }
            if let Some(then) = self.then_ask(head, &one.facts)?
                && (then.commit != ask.commit || ask.has_test_of_head())
            {
                thens.push((at, then));
            }
        }
        if thens.is_empty() {
            return Ok(Vec::new());
        }
        let wanted: Vec<Ask> = thens.iter().map(|(_, then)| then.clone()).collect();
        let answers = run::run(self.disk, head, bun, &wanted)?;
        Ok(thens
            .into_iter()
            .zip(answers)
            .map(|((at, then), answer)| (at, then, answer))
            .collect())
    }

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
