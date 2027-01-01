use super::{Change, LAST_ROUND, Life, Refusal, data, line, refuse, told};
use crate::git;
use crate::languages;
use crate::plan_text;
use crate::regression::{Run, Side, State};
use crate::regression_run::{self, Ask, History};
use crate::review::Point;
use crate::test_calls;
use crate::work::Tool;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::num::NonZeroU32;

/// What shows the fault of a must-fix point, so that the next reader does not have to look for it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Case {
    pub point: NonZeroU32,
    pub shown_by: ShownBy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum ShownBy {
    Test {
        /// From the folder of the project.
        file: String,
        title: String,
        /// The test failed on the code before the repair. Set after the first run.
        #[serde(default)]
        has_failed: bool,
        /// The last head on which it passed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        passed: Option<String>,
    },
    /// Why no test can show it. The next reviewer judges these words.
    Words(String),
}

fn case_of(life: &Life, point: NonZeroU32) -> Option<&Case> {
    life.cases.iter().find(|case| case.point == point)
}

/// Keeps the case of an open must-fix point in the place of an earlier one.
pub(super) fn keep(life: &mut Life, case: Case) -> Result<(), Refusal> {
    let is_open = || life.blocking().iter().any(|open| open.number == case.point);
    if case_of(life, case.point).is_none() && !is_open() {
        return refuse(
            format!(
                "point {} is no open must-fix point of the last round",
                case.point
            ),
            "give the number of an open must-fix point.",
        );
    }
    life.cases.retain(|other| other.point != case.point);
    life.cases.push(case);
    Ok(())
}

/// The must-fix points whose files a round read and the change no longer has. After the last round each open one is out.
fn gone(life: &Life, change: &Change) -> Result<BTreeSet<NonZeroU32>, Refusal> {
    let files = |from: &str, to: &str| -> Result<BTreeSet<String>, Refusal> {
        let paths = git::paths_between(&change.top, from, to)?;
        let plain = paths.iter().map(|path| git::plain_path(path.as_bytes()));
        Ok(plain.collect())
    };
    let now = files(&change.start, &change.head)?;
    let mut read = BTreeSet::new();
    for round in &life.rounds {
        read.extend(files(&round.start, &round.head)?);
    }
    let is_last = life.history.blocked_rounds() >= LAST_ROUND;
    let points = [life.history.repaired(), life.blocking()].concat();
    let left = points.into_iter().filter(|Point { finding, open, .. }| {
        let places = || std::iter::once(finding.place()).chain(finding.other_places());
        !places().any(|place| now.contains(place.file()))
            && (*open && is_last || places().any(|place| read.contains(place.file())))
    });
    Ok(left.map(|point| point.number).collect())
}

/// The file can have another name now, so only the writer knows whether the fault went too.
fn told_gone(point: NonZeroU32, again: &str) -> String {
    format!(
        "No file of point {point} is in the change now. When its fault left too, run `{again} --case {point} --reason <text>`, and say that."
    )
}

/// Each open must-fix point needs a case, and the test of each case, also of a round before, passes on HEAD.
pub(super) fn run(
    life: &mut Life,
    change: &Change,
    whole_of: Option<&str>,
    bun: impl FnOnce() -> Result<Tool, String>,
) -> Result<(), Refusal> {
    let bare: Vec<Point> = life
        .blocking()
        .into_iter()
        .filter(|point| case_of(life, point.number).is_none())
        .collect();
    if !bare.is_empty() {
        let named: Vec<String> = bare.iter().map(|point| point.number.to_string()).collect();
        let again = &change.again;
        let gone = gone(life, change)?;
        let (out, here): (Vec<NonZeroU32>, Vec<NonZeroU32>) = bare
            .iter()
            .map(|point| point.number)
            .partition(|number| gone.contains(number));
        let mut steps: String = out
            .iter()
            .map(|point| told_gone(*point, again) + " ")
            .collect();
        steps.push_str(match (out.is_empty(), here.is_empty()) {
            (true, _) => "for each one",
            (_, true) => "Else",
            _ => "For each other point",
        });
        let first = match (here.first(), &out[..]) {
            (Some(point), _) | (None, [point]) => point.to_string(),
            _ => "<point>".to_owned(),
        };
        // The rest of an ended branch lands with no new file.
        let is_last = life.history.blocked_rounds() >= LAST_ROUND;
        let place = if is_last {
            ", in a file that the last round read,"
        } else {
            ""
        };
        return refuse(
            format!(
                "nothing shows yet that the must-fix {} {} is repaired",
                if bare.len() == 1 { "point" } else { "points" },
                named.join(", ")
            ),
            &format!(
                "{steps} commit a test{place} that fails before the repair, then the repair, and run `{again} --case {} --test <file> --title <title of the test>`. When no test can show it, run `{again} --case {} --reason <text>`, and give the command that showed it and what it gave before and after the repair. Then run `{again}`.",
                first, first
            ),
        );
    }
    let new_titles = life.cases.iter().filter_map(|case| match &case.shown_by {
        ShownBy::Test {
            title,
            has_failed: false,
            ..
        } => Some(title.as_str()),
        _ => None,
    });
    let names: BTreeSet<&str> = new_titles.collect();
    let history = |start: &str, head: &str| {
        History::read(&change.root, start, head, &names).map_err(|error| Refusal(error.0))
    };
    let part = if names.is_empty() {
        None
    } else {
        Some(history(&change.start, &change.head)?)
    };
    let mut faults = Vec::new();
    let mut asks = Vec::new();
    for case in &life.cases {
        let ShownBy::Test {
            file,
            title,
            has_failed,
            passed,
        } = &case.shown_by
        else {
            continue;
        };
        if *has_failed && passed.as_ref() == Some(&change.head) {
            continue;
        }
        let source = git::read_project_file(&change.root, file).unwrap_or_default();
        let source = String::from_utf8(source).unwrap_or_default();
        if test_calls::is_of_deno(file, &source, title)
            && !languages::is_of_deno(&change.root, file)
        {
            faults.push((case.point, plan_text::no_deno_settings(file)));
            continue;
        }
        let commit = if *has_failed {
            Some(change.head.clone())
        } else {
            part.as_ref()
                .and_then(|history| history.first_with(title, file))
        };
        match commit {
            Some(commit) => asks.push((
                case.point,
                *has_failed,
                Ask {
                    commit,
                    name: title.clone(),
                    replay_file: file.clone(),
                    head_file: file.clone(),
                    unfixed: None,
                    is_known_old: false,
                },
            )),
            None => faults.push((case.point, format!(
                "no commit of this branch brings the test {} in {}. Next step: commit a new test that fails, and after it the repair. A JavaScript or TypeScript test is found only as a plain `test` or `it` call, not `test.each`, whose title is one plain string, as that of each group around it. Give that title alone, or the titles of its groups and its own with ` > ` between them.",
                data(title),
                data(file)
            ))),
        }
    }
    if !asks.is_empty() {
        let root = fs::canonicalize(&change.root).map_err(|error| Refusal(error.to_string()))?;
        let wanted: Vec<Ask> = asks.iter().map(|(.., ask)| ask.clone()).collect();
        let bun = if wanted.iter().any(Ask::needs_bun) {
            Some(bun().map_err(Refusal)?)
        } else {
            None
        };
        let run = |head: &str, asks: &[Ask]| {
            let answers = regression_run::run(&root, head, bun.as_ref(), asks);
            answers.map_err(|error| Refusal(error.0))
        };
        let mut answers = run(&change.head, &wanted)?;
        // The repair can be in the commit that brings the test, or in one before it, and the test can have been corrected
        // since then. The code that the reader read has the
        // fault. On another start it can also miss what a joined branch brought.
        let read = life.rounds.last();
        let read = read.filter(|round| round.start == change.start);
        let read = read.map(|round| round.head.as_str());
        let read = read.filter(|read| *read != change.head);
        if let Some(read) = read.filter(|read| git::resolve(&change.top, read).is_ok()) {
            let mut late: Vec<_> = asks
                .iter_mut()
                .zip(&mut answers)
                .filter(|((_, is_known, _), answer)| {
                    !is_known && (answer.passes_before() || answer.stops_before())
                })
                .collect();
            for ((.., ask), _) in &mut late {
                ask.commit = read.to_owned();
                ask.is_known_old = true;
            }
            if !late.is_empty() {
                let asks: Vec<Ask> = late.iter().map(|((.., ask), _)| ask.clone()).collect();
                for ((_, answer), found) in late.into_iter().zip(run(&change.head, &asks)?) {
                    *answer = found;
                }
            }
        }
        let stopped: Vec<usize> = (0..answers.len())
            .filter(|index| does_not_start(&answers[*index]))
            .collect();
        let whole = match whole_of {
            Some(name) if !stopped.is_empty() => whole(change, name)?,
            _ => Whole::Not,
        };
        if let Whole::Holds { start, head } = &whole {
            let there = if names.is_empty() {
                None
            } else {
                Some(history(start, head)?)
            };
            let mut moved = Vec::new();
            for index in stopped {
                let (_, is_known, ask) = &asks[index];
                let commit = if *is_known {
                    Some(head.clone())
                } else {
                    there
                        .as_ref()
                        .and_then(|there| there.first_with(&ask.name, &ask.replay_file))
                };
                if let Some(commit) = commit {
                    let ask = Ask {
                        commit,
                        is_known_old: false,
                        ..ask.clone()
                    };
                    moved.push((index, ask));
                }
            }
            let wanted: Vec<Ask> = moved.iter().map(|(_, ask)| ask.clone()).collect();
            if !wanted.is_empty() {
                for ((index, ask), found) in moved.into_iter().zip(run(head, &wanted)?) {
                    asks[index].2 = ask;
                    answers[index] = found;
                }
            }
        }
        for ((point, is_known, ask), answer) in asks.into_iter().zip(answers) {
            let holds = match &answer.state {
                State::Proved => true,
                // The old code is not asked again, so both sides are HEAD here.
                State::Failed(runs) => {
                    is_known && !runs.iter().any(|(side, _)| *side == Side::Head)
                }
                State::Owed(_) => false,
            };
            if !holds {
                let lines = plan_text::run_lines(&answer.state, &ask, &answer.copies);
                let behind = match &whole {
                    Whole::Behind(name) if does_not_start(&answer) => Some(format!(
                        "cherry-pick the commits of this part into {} first: the test runs there, where every part is, once it holds the files of this part as they are here.",
                        data(name)
                    )),
                    _ => None,
                };
                faults.extend(
                    lines
                        .into_iter()
                        .chain(answer.causes)
                        .chain(behind)
                        .map(|line| (point, line)),
                );
                continue;
            }
            for case in &mut life.cases {
                if let ShownBy::Test {
                    has_failed, passed, ..
                } = &mut case.shown_by
                    && case.point == point
                {
                    *has_failed = true;
                    *passed = Some(change.head.clone());
                }
            }
        }
    }
    if faults.is_empty() {
        return Ok(());
    }
    faults.sort();
    faults.dedup();
    let mut out =
        String::from("the cases of the points do not all hold on HEAD, so no reviewer is asked:\n");
    let again = &change.again;
    let gone = gone(life, change)?;
    let failed: BTreeSet<NonZeroU32> = faults.iter().map(|(point, _)| *point).collect();
    for point in failed.intersection(&gone) {
        line(&mut out, &told_gone(*point, again));
    }
    for (point, fault) in faults {
        line(&mut out, &format!("Point {point}: {fault}"));
    }
    Err(Refusal(format!(
        "{out}When no test can show a point on the old code: run `{again} --case <point> --reason <text>`, and give the command that showed the fault and what it gave before and after the repair. Then commit, and run `{again}` again."
    )))
}

/// The words of a brief on what shows the repair of a point.
pub(super) fn told_case(out: &mut String, life: &Life, point: NonZeroU32) {
    match case_of(life, point).map(|case| &case.shown_by) {
        Some(ShownBy::Test { file, title, .. }) => told(
            out,
            "case",
            &format!(
                "the test {title:?} in {file} failed before the repair and passes now. Judge whether it shows this fault"
            ),
        ),
        Some(ShownBy::Words(words)) => told(
            out,
            "no test",
            &format!("{words} (Judge whether a test could show this fault)"),
        ),
        None => {}
    }
}

/// Where the tests of the cases of a part run.
enum Whole {
    /// No part, or a part whose whole branch is not known.
    Not,
    /// The whole branch holds each file of the part as the part has it, so the tests run there, where every part is.
    Holds { start: String, head: String },
    /// The whole branch of this name lacks a file of the part as the part has it.
    Behind(String),
}

fn does_not_start(answer: &regression_run::Answer) -> bool {
    matches!(&answer.state, State::Failed(runs) if runs.contains(&(Side::Head, Run::DidNotStart)))
}

fn whole(change: &Change, name: &str) -> Result<Whole, Refusal> {
    let Change {
        top,
        start,
        head,
        base,
        ..
    } = change;
    let tip = git::resolve(top, &format!("refs/heads/{name}"))?;
    let own = git::paths_between(top, start, head)?;
    let differ = git::paths_between(top, head, &tip)?;
    if differ.iter().any(|path| own.contains(path)) {
        return Ok(Whole::Behind(name.to_owned()));
    }
    Ok(match git::merge_base(top, base, &tip) {
        Ok(start) => Whole::Holds { start, head: tip },
        Err(_) => Whole::Not,
    })
}
