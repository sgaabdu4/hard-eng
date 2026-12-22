use hard_eng::regression::{
    Base, BaseRow, Choice, Commit, Fault, Line, Row, Run, Side, State, Test, choose, lines, prove,
};
use std::collections::{BTreeMap, BTreeSet};

const NAME: &str = "keeps_the_total";
const FIX: &str = "src/total.rs";
const FIRST: &str = "tests/first.rs";
const SECOND: &str = "tests/second.rs";

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).into()).collect()
}

fn texts(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).into()).collect()
}

fn id(at: usize) -> String {
    match at {
        0 => "base".into(),
        _ => format!("commit-{at}"),
    }
}

/// One `(changed paths, files that hold the test)` for each commit after the base.
fn row(file: &str, base: &[&str], commits: &[(&[&str], &[&str])]) -> Row {
    Row {
        id: "total-is-kept".into(),
        test: Test {
            file: file.into(),
            name: NAME.into(),
        },
        fixes: set(&[FIX]),
        base_row: None,
        base: Base {
            id: id(0),
            holders: set(base),
        },
        commits: commits
            .iter()
            .enumerate()
            .map(|(at, (changes, holders))| Commit {
                id: id(at + 1),
                parents: vec![id(at)],
                changes: set(changes),
                holders: set(holders),
            })
            .collect(),
    }
}

fn base_row(file: &str) -> Option<BaseRow> {
    Some(BaseRow {
        test: Test {
            file: file.into(),
            name: NAME.into(),
        },
        fixes: set(&[FIX]),
    })
}

fn replay(at: usize, file: &str) -> Choice {
    Choice::Replay {
        commit: id(at),
        file: file.into(),
    }
}

#[test]
fn a_test_before_its_fix_replays_on_the_parent_of_the_fix() {
    let row = row(
        FIRST,
        &[],
        &[
            (&[FIRST], &[FIRST]),
            (&["README.md"], &[FIRST]),
            (&[FIX], &[FIRST]),
            (&[FIX], &[FIRST]),
        ],
    );
    assert_eq!(choose(&row), replay(2, FIRST));
}

#[test]
fn a_function_name_in_place_of_a_path_is_named_issue_1611() {
    let commits: &[(&[&str], &[&str])] = &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])];
    let mut beside = row(FIRST, &[], commits);
    beside.fixes = set(&[FIX, "add_total", "drop_total"]);
    assert_eq!(
        choose(&beside),
        Choice::Faulty(vec![Fault::FixNeverChanged(texts(&[
            "add_total",
            "drop_total"
        ]))])
    );
    let mut alone = row(FIRST, &[], commits);
    alone.fixes = set(&["add_total"]);
    assert_eq!(
        choose(&alone),
        Choice::Faulty(vec![
            Fault::FixNeverChanged(texts(&["add_total"])),
            Fault::NoFixAfterStart,
        ])
    );
}

#[test]
fn a_repair_row_for_a_file_that_changed_before_replays_before_the_repair_issue_1614() {
    let row = row(
        SECOND,
        &[],
        &[
            (&[FIRST], &[]),
            (&[FIX], &[]),
            (&[SECOND], &[SECOND]),
            (&[FIX], &[SECOND]),
        ],
    );
    assert_eq!(choose(&row), replay(3, SECOND));
}

#[test]
fn a_moved_old_test_is_settled_issue_1586() {
    let commits: &[(&[&str], &[&str])] = &[(&[FIRST, SECOND], &[SECOND]), (&[FIX], &[SECOND])];
    let mut old = row(SECOND, &[FIRST], commits);
    old.base_row = base_row(FIRST);
    assert_eq!(choose(&old), Choice::Settled);
    old.fixes = set(&["src/not-changed-here.rs"]);
    if let Some(row) = &mut old.base_row {
        row.fixes = old.fixes.clone();
    }
    assert_eq!(choose(&old), Choice::Settled);
    old.base_row = None;
    old.fixes = set(&[FIX]);
    assert_eq!(choose(&old), Choice::Faulty(vec![Fault::TestNotNew]));
}

#[test]
fn a_test_that_moves_after_its_fix_replays_in_its_old_file() {
    let row = row(
        SECOND,
        &[],
        &[
            (&[FIRST], &[FIRST]),
            (&[FIX], &[FIRST]),
            (&[FIRST, SECOND], &[SECOND]),
        ],
    );
    assert_eq!(choose(&row), replay(1, FIRST));
}

#[test]
fn a_test_of_the_same_name_that_stays_in_another_file_is_no_source() {
    let row = row(
        SECOND,
        &[FIRST],
        &[(&[SECOND], &[FIRST, SECOND]), (&[FIX], &[FIRST, SECOND])],
    );
    assert_eq!(choose(&row), replay(1, SECOND));
}

#[test]
fn a_branch_with_no_commit_gets_a_result_from_the_base() {
    let never = Fault::FixNeverChanged(texts(&[FIX]));
    let mut held = row(FIRST, &[FIRST], &[]);
    assert_eq!(
        choose(&held),
        Choice::Faulty(vec![never.clone(), Fault::TestNotNew])
    );
    held.base_row = base_row(FIRST);
    assert_eq!(choose(&held), Choice::Settled);
    assert_eq!(
        choose(&row(FIRST, &[], &[])),
        Choice::Faulty(vec![never, Fault::TestNotInHead])
    );
}

#[test]
fn every_reason_that_can_be_known_is_in_one_result() {
    let mut bad = row(
        FIRST,
        &[],
        &[
            (&["README.md"], &[]),
            (&["README.md"], &[]),
            (&[FIRST], &[FIRST]),
        ],
    );
    bad.fixes = set(&["add_total"]);
    bad.commits[0].parents = vec![id(0), "side".into()];
    bad.commits[1].parents = texts(&["elsewhere"]);
    assert_eq!(
        choose(&bad),
        Choice::Faulty(vec![
            Fault::FixNeverChanged(texts(&["add_total"])),
            Fault::NoFixAfterStart,
            Fault::NotOneParent(vec![id(1)]),
            Fault::OtherParent(vec![id(2)]),
        ])
    );
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    Nothing,
    Add,
    Fix,
    AddAndFix,
    Move,
    Remove,
    AddOther,
    Join,
}

const ACTS: [Act; 8] = [
    Act::Nothing,
    Act::Add,
    Act::Fix,
    Act::AddAndFix,
    Act::Move,
    Act::Remove,
    Act::AddOther,
    Act::Join,
];

#[derive(Debug, Clone, Copy)]
enum Plant {
    None,
    NoFixPath,
    TwoParents(usize),
    NoParent(usize),
    OtherParent(usize),
}

/// What the builder of a history did to the one test that the row names.
#[derive(Clone)]
struct Life {
    made: usize,
    joined: Option<(usize, Vec<String>)>,
    file_at: BTreeMap<usize, String>,
}

struct Story {
    row: Row,
    life: Option<Life>,
    fixed: Vec<usize>,
}

/// `None` when an act has nothing to act on, so the history cannot exist.
fn story(acts: &[Act], held: bool, at_base: bool) -> Option<Story> {
    let mut life = held.then(|| Life {
        made: 0,
        joined: None,
        file_at: BTreeMap::from([(0, FIRST.into())]),
    });
    let mut file = FIRST.to_string();
    let mut others: Vec<String> = Vec::new();
    let mut fixed = Vec::new();
    let mut commits = Vec::new();
    for (at, act) in (1..).zip(acts) {
        let mut changes = BTreeSet::new();
        match act {
            Act::Nothing => {
                changes.insert("README.md".to_string());
            }
            Act::Fix => {}
            Act::Add | Act::AddAndFix => {
                if life.is_some() {
                    return None;
                }
                file = FIRST.into();
                life = Some(Life {
                    made: at,
                    joined: None,
                    file_at: BTreeMap::new(),
                });
            }
            Act::Move => {
                life.as_ref()?;
                changes.insert(file.clone());
                file = if file == FIRST { SECOND } else { FIRST }.into();
            }
            Act::Remove => {
                life.take()?;
                changes.insert(file.clone());
            }
            Act::AddOther => {
                others.push(format!("tests/other-{at}.rs"));
                changes.extend(others.last().cloned());
            }
            Act::Join => {
                let life = life.as_mut()?;
                if others.is_empty() {
                    return None;
                }
                let mut sources = vec![file];
                sources.append(&mut others);
                sources.sort();
                changes.extend(sources.iter().cloned());
                file = format!("tests/joined-{at}.rs");
                life.joined = Some((at, sources));
            }
        }
        if matches!(act, Act::Fix | Act::AddAndFix) {
            fixed.push(at);
            changes.insert(FIX.into());
        }
        let mut holders: BTreeSet<String> = others.iter().cloned().collect();
        if let Some(life) = &mut life {
            life.file_at.insert(at, file.clone());
            holders.insert(file.clone());
            if !matches!(act, Act::Nothing | Act::Fix | Act::AddOther) {
                changes.insert(file.clone());
            }
        }
        commits.push(Commit {
            id: id(at),
            parents: vec![id(at - 1)],
            changes,
            holders,
        });
    }
    let mut row = row(&file, if held { &[FIRST] } else { &[] }, &[]);
    row.base_row = if at_base { base_row(FIRST) } else { None };
    row.commits = commits;
    Some(Story { row, life, fixed })
}

fn plant(row: &mut Row, plant: Plant) {
    match plant {
        Plant::None => {}
        Plant::NoFixPath => {
            row.fixes.clear();
            if let Some(row) = &mut row.base_row {
                row.fixes.clear();
            }
        }
        Plant::TwoParents(at) => row.commits[at - 1].parents.push("side".into()),
        Plant::NoParent(at) => row.commits[at - 1].parents.clear(),
        Plant::OtherParent(at) => row.commits[at - 1].parents = vec!["side".into()],
    }
}

fn expected(story: &Story, plant: Plant) -> Choice {
    let fixed: &[usize] = match plant {
        Plant::NoFixPath => &[],
        _ => &story.fixed,
    };
    let broken = match plant {
        Plant::TwoParents(at) | Plant::NoParent(at) | Plant::OtherParent(at) => at,
        Plant::None | Plant::NoFixPath => 0,
    };
    let mut faults = Vec::new();
    if fixed.is_empty() && !matches!(plant, Plant::NoFixPath) {
        faults.push(Fault::FixNeverChanged(texts(&[FIX])));
    }
    let mut answer = None;
    match &story.life {
        None => faults.push(Fault::TestNotInHead),
        Some(life) => {
            let event = life.joined.as_ref().map_or(life.made, |(at, _)| *at);
            let reached = broken == 0 || broken < event;
            match &life.joined {
                _ if !reached => {}
                Some((_, sources)) => faults.push(Fault::SourceNotKnown(sources.clone())),
                None if life.made == 0 && story.row.base_row.is_some() => {
                    answer = Some(Choice::Settled);
                }
                None if life.made == 0 => faults.push(Fault::TestNotNew),
                None => match fixed.iter().find(|at| **at > life.made) {
                    Some(at) => answer = Some(replay(at - 1, &life.file_at[&(at - 1)])),
                    None => faults.push(Fault::NoFixAfterStart),
                },
            }
        }
    }
    match plant {
        Plant::None => {}
        Plant::NoFixPath => faults.push(Fault::NoFixPath),
        Plant::TwoParents(at) | Plant::NoParent(at) => {
            faults.push(Fault::NotOneParent(vec![id(at)]));
        }
        Plant::OtherParent(at) => faults.push(Fault::OtherParent(vec![id(at)])),
    }
    let blocks = |fault: &Fault| !matches!(fault, Fault::FixNeverChanged(_));
    match answer {
        Some(Choice::Settled) if !faults.iter().any(blocks) => Choice::Settled,
        Some(answer) if faults.is_empty() => answer,
        _ => {
            faults.sort();
            Choice::Faulty(faults)
        }
    }
}

fn histories(longest: usize) -> Vec<Vec<Act>> {
    let mut all: Vec<Vec<Act>> = Vec::new();
    let mut last = vec![Vec::new()];
    for _ in 0..longest {
        last = last
            .iter()
            .flat_map(|acts: &Vec<Act>| ACTS.map(|act| [acts.as_slice(), &[act]].concat()))
            .collect();
        all.extend(last.iter().cloned());
    }
    all
}

fn plants(commits: usize) -> Vec<Plant> {
    let mut plants = vec![Plant::None];
    if commits <= 3 {
        plants.push(Plant::NoFixPath);
        for at in 1..=commits {
            plants.extend([
                Plant::TwoParents(at),
                Plant::NoParent(at),
                Plant::OtherParent(at),
            ]);
        }
    }
    plants
}

fn words(choice: &Choice) -> Vec<&'static str> {
    match choice {
        Choice::Replay { .. } => vec!["replay"],
        Choice::Settled => vec!["settled"],
        Choice::Faulty(faults) => std::iter::once("faulty")
            .chain(faults.iter().map(|fault| match fault {
                Fault::FixNeverChanged(_) => "fix never changed",
                Fault::TestNotInHead => "test not in head",
                Fault::TestNotNew => "test not new",
                Fault::NoFixAfterStart => "no fix after start",
                Fault::NotOneParent(_) => "not one parent",
                Fault::OtherParent(_) => "other parent",
                Fault::SourceNotKnown(_) => "source not known",
                Fault::NoFixPath => "no fix path",
            }))
            .collect(),
    }
}

#[test]
fn every_short_history_gets_the_result_that_its_builder_knows() {
    let mut size = 0;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for acts in histories(4) {
        for (held, at_base) in [(false, false), (false, true), (true, false), (true, true)] {
            let Some(mut told) = story(&acts, held, at_base) else {
                continue;
            };
            let parents: Vec<_> = told.row.commits.iter().map(|c| c.parents.clone()).collect();
            for planted in plants(acts.len()) {
                let (fixes, before) = (told.row.fixes.clone(), told.row.base_row.clone());
                plant(&mut told.row, planted);
                let want = expected(&told, planted);
                let got = choose(&told.row);
                size += 1;
                for word in words(&want) {
                    *counts.entry(word).or_default() += 1;
                }
                if got != want {
                    wrong.push(format!(
                        "{acts:?} held={held} at_base={at_base} {planted:?}: got {got:?}, want {want:?}"
                    ));
                }
                told.row.fixes = fixes;
                told.row.base_row = before;
                for (commit, parents) in told.row.commits.iter_mut().zip(&parents) {
                    commit.parents = parents.clone();
                }
            }
        }
    }
    println!("choice table: {size} rows, {counts:?}");
    assert_eq!(counts.len(), 11, "{counts:?}");
    assert!(
        wrong.is_empty(),
        "{} of {size} differ, first: {}",
        wrong.len(),
        wrong[0]
    );
}

const RUNS: [Run; 7] = [
    Run::FailedByTest,
    Run::Passed,
    Run::DidNotStart,
    Run::NotListed,
    Run::Skipped,
    Run::TimedOut,
    Run::NotRun,
];

#[test]
fn every_pair_of_runs_has_one_stated_meaning() {
    let sides = [(Side::Replay, Run::FailedByTest), (Side::Head, Run::Passed)];
    let mut counts = [0; 3];
    for replay in RUNS {
        for head in RUNS {
            let got = prove(replay, head);
            let runs = [replay, head];
            let faults: Vec<_> = sides
                .iter()
                .zip(runs)
                .filter(|((_, wanted), run)| ![*wanted, Run::NotRun].contains(run))
                .map(|((side, _), run)| (*side, run))
                .collect();
            let (count, want) = match (replay, head) {
                (Run::FailedByTest, Run::Passed) => (0, State::Proved),
                (Run::NotRun, Run::NotRun) => (2, State::Owed(vec![Side::Replay, Side::Head])),
                (Run::NotRun, Run::Passed) => (2, State::Owed(vec![Side::Replay])),
                (Run::FailedByTest, Run::NotRun) => (2, State::Owed(vec![Side::Head])),
                _ => (1, State::Failed(faults)),
            };
            counts[count] += 1;
            assert_eq!(
                got, want,
                "{replay:?} at the replay tree, {head:?} at the head"
            );
        }
    }
    assert_eq!(counts, [1, 45, 3], "proved, failed, owed");
}

#[test]
fn a_test_that_did_not_start_before_the_fix_is_no_proof() {
    assert_eq!(
        prove(Run::DidNotStart, Run::Passed),
        State::Failed(vec![(Side::Replay, Run::DidNotStart)])
    );
}

fn line(id: &str, choice: Choice) -> Line {
    Line {
        id: id.into(),
        choice,
    }
}

#[test]
fn a_bad_row_leaves_the_line_of_the_good_row_unchanged_issue_1634() {
    let mut good = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    good.id = "good".into();
    let mut bad = good.clone();
    bad.id = "bad".into();
    bad.fixes = set(&["add_total"]);
    let mut old = row(FIRST, &[FIRST], &[]);
    old.id = "old".into();
    old.base_row = base_row(FIRST);
    let good_line = line("good", replay(1, FIRST));
    let bad_line = line(
        "bad",
        Choice::Faulty(vec![
            Fault::FixNeverChanged(texts(&["add_total"])),
            Fault::NoFixAfterStart,
        ]),
    );
    let old_line = line("old", Choice::Settled);
    assert_eq!(lines(&[]), vec![]);
    assert_eq!(
        lines(&[bad.clone(), good.clone(), old.clone(), bad.clone()]),
        vec![
            bad_line.clone(),
            good_line.clone(),
            old_line.clone(),
            bad_line.clone()
        ]
    );
    assert_eq!(
        lines(&[old, good, bad]),
        vec![old_line, good_line, bad_line]
    );
}
