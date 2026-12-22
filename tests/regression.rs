use hard_eng::regression::{
    self, BaseFacts, BaseRowFacts, Choice, CommitFacts, CommitId, Facts, Fault, Line, Place,
    PlainPath, Refused, Row, RowId, Run, Runs, Side, State, TestFacts, TestName, Why, lines, prove,
};
use std::collections::{BTreeMap, BTreeSet};

const NAME: &str = "keeps_the_total";
const FIX: &str = "src/total.rs";
const FIRST: &str = "tests/first.rs";
const SECOND: &str = "tests/second.rs";
const OTHER: &str = "tests/other.rs";
const EARLY: &str = "src/early.rs";
const SIDE: &str = "5555555555555555555555555555555555555555";
const ELSEWHERE: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn set(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).into()).collect()
}

fn texts(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).into()).collect()
}

fn id(at: usize) -> String {
    format!("{at:040x}")
}

fn choose(facts: &Facts) -> Choice {
    match Row::new(facts) {
        Ok(row) => regression::choose(&row),
        Err(refused) => Choice::Faulty(vec![Fault::Refused(refused)]),
    }
}

/// One `(changed paths, files that hold the test)` for each commit after the base.
fn row(file: &str, base: &[&str], commits: &[(&[&str], &[&str])]) -> Facts {
    Facts {
        id: "total-is-kept".into(),
        test: TestFacts {
            file: file.into(),
            name: NAME.into(),
        },
        fixes: set(&[FIX]),
        base_row: None,
        base: BaseFacts {
            id: id(0),
            holders: set(base),
        },
        commits: commits
            .iter()
            .enumerate()
            .map(|(at, (changes, holders))| CommitFacts {
                id: id(at + 1),
                parents: vec![id(at)],
                changes: set(changes),
                holders: set(holders),
            })
            .collect(),
    }
}

fn base_row(file: &str) -> Option<BaseRowFacts> {
    Some(BaseRowFacts {
        test: TestFacts {
            file: file.into(),
            name: NAME.into(),
        },
        fixes: set(&[FIX]),
    })
}

fn replay(at: usize, file: &str, head_file: &str) -> Choice {
    Choice::Replay {
        commit: id(at),
        name: NAME.into(),
        replay_file: file.into(),
        head_file: head_file.into(),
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
    assert_eq!(choose(&row), replay(2, FIRST, FIRST));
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
    assert_eq!(choose(&row), replay(3, SECOND, SECOND));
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
    assert_eq!(choose(&row), replay(1, FIRST, SECOND));
}

#[test]
fn a_test_of_the_same_name_that_stays_in_another_file_is_no_source() {
    let row = row(
        SECOND,
        &[FIRST],
        &[(&[SECOND], &[FIRST, SECOND]), (&[FIX], &[FIRST, SECOND])],
    );
    assert_eq!(choose(&row), replay(1, SECOND, SECOND));
}

#[test]
fn a_branch_with_no_commit_gets_a_result_from_the_base() {
    let never = Fault::FixNeverChanged(texts(&[FIX]));
    let mut held = row(FIRST, &[FIRST], &[]);
    assert_eq!(choose(&held), Choice::Faulty(vec![Fault::TestNotNew]));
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
    bad.commits[0].parents = vec![id(0), SIDE.into()];
    bad.commits[1].parents = texts(&[ELSEWHERE]);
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

#[test]
fn a_changed_base_row_does_not_settle_an_old_test() {
    let other_fix = "src/other.rs";
    let mut old = row(
        FIRST,
        &[FIRST],
        &[(&[FIRST], &[FIRST]), (&[other_fix], &[FIRST])],
    );
    old.base_row = base_row(FIRST);
    assert_eq!(choose(&old), Choice::Settled);
    let not_new = Choice::Faulty(vec![Fault::TestNotNew]);
    let mut other_path = old.clone();
    other_path.fixes = set(&[other_fix]);
    assert_eq!(choose(&other_path), not_new);
    let mut function_name = old.clone();
    function_name.fixes = set(&["add_total"]);
    assert_eq!(
        choose(&function_name),
        Choice::Faulty(vec![Fault::TestNotNew])
    );
    let mut other_name = other_path.clone();
    other_name.base_row = other_name.base_row.map(|mut row| {
        row.test.name = "keeps_another_total".into();
        row.fixes = set(&[other_fix]);
        row
    });
    assert_eq!(choose(&other_name), not_new);
    let mut other_file = other_path;
    other_file.base_row = base_row(SECOND).map(|mut row| {
        row.fixes = set(&[other_fix]);
        row
    });
    assert_eq!(choose(&other_file), not_new);
}

#[test]
fn a_move_in_the_commit_of_the_fix_replays_in_the_file_before_the_move() {
    let row = row(
        SECOND,
        &[],
        &[(&[FIRST], &[FIRST]), (&[FIRST, SECOND, FIX], &[SECOND])],
    );
    assert_eq!(choose(&row), replay(1, FIRST, SECOND));
}

#[test]
fn the_first_change_of_any_fix_path_is_the_fix() {
    for (first, then) in [(EARLY, FIX), (FIX, EARLY)] {
        let mut row = row(
            FIRST,
            &[],
            &[
                (&[FIRST], &[FIRST]),
                (&[first], &[FIRST]),
                (&[then], &[FIRST]),
            ],
        );
        row.fixes = set(&[EARLY, FIX]);
        assert_eq!(choose(&row), replay(1, FIRST, FIRST), "{first} first");
    }
}

fn with_parents(parents: &[&[&str]]) -> Choice {
    let mut commits: Vec<(&[&str], &[&str])> = vec![(&["README.md"], &[]); parents.len()];
    commits.extend([(&[FIRST][..], &[FIRST][..]), (&[FIX], &[FIRST])]);
    let mut row = row(FIRST, &[], &commits);
    for (commit, parents) in row.commits.iter_mut().zip(parents) {
        commit.parents = texts(parents);
    }
    choose(&row)
}

#[test]
fn two_parents_that_are_both_wrong_are_not_one_parent() {
    assert_eq!(
        with_parents(&[&[SIDE, ELSEWHERE]]),
        Choice::Faulty(vec![Fault::NotOneParent(vec![id(1)])])
    );
}

#[test]
fn every_commit_with_a_bad_link_is_named() {
    let named = |choice| match choice {
        Choice::Faulty(faults) => faults
            .into_iter()
            .map(|fault| match fault {
                Fault::NotOneParent(ids) => ("not one", ids.into_iter().collect()),
                Fault::OtherParent(ids) => ("other", ids.into_iter().collect()),
                _ => ("more", BTreeSet::new()),
            })
            .collect(),
        _ => BTreeMap::new(),
    };
    assert_eq!(
        named(with_parents(&[&[], &[SIDE], &[SIDE], &[]])),
        BTreeMap::from([
            ("not one", BTreeSet::from([id(1), id(4)])),
            ("other", BTreeSet::from([id(2), id(3)])),
        ])
    );
}

#[test]
fn commits_with_a_bad_link_are_in_the_order_of_the_branch() {
    assert_eq!(
        with_parents(&[&[], &[SIDE], &[SIDE], &[]]),
        Choice::Faulty(vec![
            Fault::NotOneParent(vec![id(1), id(4)]),
            Fault::OtherParent(vec![id(2), id(3)]),
        ])
    );
}

#[test]
fn a_base_row_with_one_more_or_one_less_fix_path_is_another_row() {
    let other_fix = "src/other.rs";
    let mut more = row(FIRST, &[FIRST], &[(&[FIX, other_fix], &[FIRST])]);
    more.fixes = set(&[FIX, other_fix]);
    more.base_row = base_row(FIRST);
    assert_eq!(choose(&more), Choice::Faulty(vec![Fault::TestNotNew]));
    let mut less = row(FIRST, &[FIRST], &[(&[FIX], &[FIRST])]);
    less.base_row = more.base_row.map(|mut old| {
        old.fixes = set(&[FIX, other_fix]);
        old
    });
    assert_eq!(choose(&less), Choice::Faulty(vec![Fault::TestNotNew]));
}

#[test]
fn another_old_test_in_the_file_of_the_base_row_does_not_settle() {
    let mut row = row(
        FIRST,
        &[FIRST, SECOND],
        &[
            (&[FIRST], &[SECOND]),
            (&[FIRST, SECOND], &[FIRST]),
            (&[FIX], &[FIRST]),
        ],
    );
    row.base_row = base_row(FIRST);
    assert_eq!(choose(&row), Choice::Faulty(vec![Fault::TestNotNew]));
}

#[test]
fn a_replay_has_the_name_of_its_own_row() {
    let mut row = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    row.test.name = "keeps_another_total".into();
    assert_eq!(
        choose(&row),
        Choice::Replay {
            commit: id(1),
            name: "keeps_another_total".into(),
            replay_file: FIRST.into(),
            head_file: FIRST.into(),
        }
    );
}

#[test]
fn every_fix_path_with_no_change_is_named() {
    let words = ["add_total", "drop_total", "keep_total", "move_total"];
    let mut row = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    row.fixes.extend(texts(&words));
    assert_eq!(
        choose(&row),
        Choice::Faulty(vec![Fault::FixNeverChanged(texts(&words))])
    );
}

const JOINED: &str = "tests/joined.rs";

#[test]
fn a_join_of_two_base_tests_is_not_new_from_every_source() {
    let row = row(
        JOINED,
        &[FIRST, SECOND],
        &[(&[FIRST, SECOND, JOINED], &[JOINED]), (&[FIX], &[JOINED])],
    );
    assert_eq!(
        choose(&row),
        Choice::Faulty(vec![
            Fault::TestNotNew,
            Fault::SourceNotKnown(texts(&[FIRST, SECOND])),
        ])
    );
}

#[test]
fn a_join_of_two_tests_of_one_commit_has_no_fix_after_the_start_from_every_source() {
    let made: (&[&str], &[&str]) = (&[FIRST, SECOND, FIX], &[FIRST, SECOND]);
    let joined: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[JOINED]);
    let sources = Fault::SourceNotKnown(texts(&[FIRST, SECOND]));
    assert_eq!(
        choose(&row(JOINED, &[], &[made, joined])),
        Choice::Faulty(vec![Fault::NoFixAfterStart, sources.clone()])
    );
    let fixed_between = [made, (&[FIX], &[FIRST, SECOND]), joined];
    let fixed_in_the_join = [made, (&[FIRST, SECOND, JOINED, FIX], &[JOINED])];
    let fixed_after = [made, joined, (&[FIX], &[JOINED])];
    for commits in [
        fixed_between.as_slice(),
        fixed_in_the_join.as_slice(),
        fixed_after.as_slice(),
    ] {
        assert_eq!(
            choose(&row(JOINED, &[], commits)),
            Choice::Faulty(vec![sources.clone()])
        );
    }
}

#[test]
fn a_fault_that_only_one_source_proves_is_not_reported() {
    let sources = Choice::Faulty(vec![Fault::SourceNotKnown(texts(&[FIRST, SECOND]))]);
    let join: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[JOINED]);
    let one_at_base = row(
        JOINED,
        &[FIRST],
        &[(&[SECOND, FIX], &[FIRST, SECOND]), join],
    );
    let fixed_between_the_starts = row(
        JOINED,
        &[],
        &[
            (&[FIRST], &[FIRST]),
            (&[SECOND, FIX], &[FIRST, SECOND]),
            join,
        ],
    );
    let made_again = row(
        JOINED,
        &[FIRST, SECOND],
        &[
            (&[FIRST, FIX], &[SECOND]),
            (&[FIRST], &[FIRST, SECOND]),
            join,
        ],
    );
    let mut other_parent_below = row(
        JOINED,
        &[FIRST, SECOND],
        &[(&[FIX], &[FIRST, SECOND]), join],
    );
    assert_eq!(choose(&one_at_base), sources);
    assert_eq!(choose(&fixed_between_the_starts), sources);
    assert_eq!(choose(&made_again), sources);
    other_parent_below.commits[0].parents = texts(&[ELSEWHERE]);
    assert_eq!(
        choose(&other_parent_below),
        Choice::Faulty(vec![
            Fault::OtherParent(vec![id(1)]),
            Fault::SourceNotKnown(texts(&[FIRST, SECOND])),
        ])
    );
}

#[test]
fn two_sources_with_no_fix_after_the_earliest_start_have_no_fix() {
    let join: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[JOINED]);
    let two_starts = row(
        JOINED,
        &[],
        &[
            (&[FIRST, FIX], &[FIRST]),
            (&[SECOND], &[FIRST, SECOND]),
            join,
        ],
    );
    assert_eq!(
        choose(&two_starts),
        Choice::Faulty(vec![
            Fault::NoFixAfterStart,
            Fault::SourceNotKnown(texts(&[FIRST, SECOND])),
        ])
    );
}

#[test]
fn a_base_test_that_moves_before_a_join_is_not_new() {
    let row = row(
        JOINED,
        &[FIRST, OTHER],
        &[
            (&[FIRST, SECOND], &[SECOND, OTHER]),
            (&[SECOND, OTHER, JOINED], &[JOINED]),
            (&[FIX], &[JOINED]),
        ],
    );
    assert_eq!(
        choose(&row),
        Choice::Faulty(vec![
            Fault::TestNotNew,
            Fault::SourceNotKnown(texts(&[OTHER, SECOND])),
        ])
    );
}

#[test]
fn a_past_that_may_be_settled_does_not_owe_a_change_of_the_fix_path() {
    let old_fix = "src/old.rs";
    let settled = |mut row: Facts| {
        row.fixes = set(&[old_fix]);
        row.base_row = base_row(FIRST).map(|old| BaseRowFacts {
            fixes: set(&[old_fix]),
            ..old
        });
        row
    };
    let every = settled(row(
        JOINED,
        &[FIRST],
        &[
            (&[FIRST, SECOND, OTHER], &[SECOND, OTHER]),
            (&[SECOND, OTHER, JOINED], &[JOINED]),
        ],
    ));
    assert_eq!(
        choose(&every),
        Choice::Faulty(vec![Fault::SourceNotKnown(texts(&[OTHER, SECOND]))])
    );
    let one = settled(row(
        JOINED,
        &[FIRST, SECOND],
        &[(&[FIRST, SECOND, JOINED], &[JOINED])],
    ));
    assert_eq!(
        choose(&one),
        Choice::Faulty(vec![Fault::SourceNotKnown(texts(&[FIRST, SECOND]))])
    );
    let mut merged = settled(row(FIRST, &[FIRST], &[(&["README.md"], &[FIRST])]));
    merged.commits[0].parents.push(SIDE.into());
    assert_eq!(
        choose(&merged),
        Choice::Faulty(vec![Fault::NotOneParent(vec![id(1)])])
    );
    merged.commits[0].parents = texts(&[SIDE]);
    assert_eq!(
        choose(&merged),
        Choice::Faulty(vec![Fault::OtherParent(vec![id(1)])])
    );
}

#[test]
fn only_a_start_on_the_branch_owes_a_change_of_the_fix_path() {
    let never = Fault::FixNeverChanged(texts(&[FIX]));
    let made: (&[&str], &[&str]) = (&[FIRST], &[FIRST]);
    assert_eq!(
        choose(&row(FIRST, &[], &[made])),
        Choice::Faulty(vec![never, Fault::NoFixAfterStart])
    );
    assert_eq!(
        choose(&row(FIRST, &[FIRST], &[made])),
        Choice::Faulty(vec![Fault::TestNotNew])
    );
    let mut cut_off = row(FIRST, &[], &[made]);
    cut_off.commits[0].parents.clear();
    assert_eq!(
        choose(&cut_off),
        Choice::Faulty(vec![
            Fault::NoFixAfterStart,
            Fault::NotOneParent(vec![id(1)]),
        ])
    );
    let joined = row(
        JOINED,
        &[],
        &[
            (&[FIRST, SECOND], &[FIRST, SECOND]),
            (&[FIRST, SECOND, JOINED], &[JOINED]),
        ],
    );
    assert_eq!(
        choose(&joined),
        Choice::Faulty(vec![
            Fault::NoFixAfterStart,
            Fault::SourceNotKnown(texts(&[FIRST, SECOND])),
        ])
    );
}

#[test]
fn a_source_that_is_the_unchanged_base_row_is_not_an_old_test_of_a_new_row() {
    let mut one = row(
        JOINED,
        &[FIRST, SECOND],
        &[(&[FIRST, SECOND, JOINED], &[JOINED]), (&[FIX], &[JOINED])],
    );
    one.base_row = base_row(FIRST);
    assert_eq!(
        choose(&one),
        Choice::Faulty(vec![Fault::SourceNotKnown(texts(&[FIRST, SECOND]))])
    );
    let mut every = row(
        JOINED,
        &[FIRST],
        &[
            (&[FIRST, SECOND, OTHER], &[SECOND, OTHER]),
            (&[SECOND, OTHER, JOINED], &[JOINED]),
            (&[FIX], &[JOINED]),
        ],
    );
    every.base_row = base_row(FIRST);
    assert_eq!(
        choose(&every),
        Choice::Faulty(vec![Fault::SourceNotKnown(texts(&[OTHER, SECOND]))])
    );
}

#[test]
fn an_outer_base_source_does_not_hide_a_new_source_of_an_inner_join() {
    let last = "tests/last.rs";
    for outer in ["tests/a.rs", "tests/z.rs"] {
        let row = row(
            last,
            &[FIRST, outer],
            &[
                (&[SECOND], &[FIRST, SECOND, outer]),
                (&[FIRST, SECOND, JOINED], &[JOINED, outer]),
                (&[JOINED, outer, last], &[last]),
                (&[FIX], &[last]),
            ],
        );
        let mut sources = texts(&[JOINED, outer]);
        sources.sort();
        assert_eq!(
            choose(&row),
            Choice::Faulty(vec![Fault::SourceNotKnown(sources)])
        );
    }
}

#[test]
fn a_joined_source_counts_as_all_of_its_own_sources() {
    let last = "tests/last.rs";
    let sources = Fault::SourceNotKnown(texts(&[JOINED, OTHER]));
    let first_join: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[JOINED, OTHER]);
    let second_join: (&[&str], &[&str]) = (&[JOINED, OTHER, last], &[last]);
    let fix: (&[&str], &[&str]) = (&[FIX], &[last]);
    let all: &[&str] = &[FIRST, SECOND, OTHER];
    assert_eq!(
        choose(&row(last, all, &[first_join, second_join, fix])),
        Choice::Faulty(vec![Fault::TestNotNew, sources.clone()])
    );
    let made: (&[&str], &[&str]) = (&[FIRST, SECOND, OTHER, FIX], all);
    assert_eq!(
        choose(&row(last, &[], &[made, first_join, second_join])),
        Choice::Faulty(vec![Fault::NoFixAfterStart, sources.clone()])
    );
    let made: (&[&str], &[&str]) = (&[SECOND, OTHER, FIX], all);
    assert_eq!(
        choose(&row(last, &[FIRST], &[made, first_join, second_join])),
        Choice::Faulty(vec![sources])
    );
}

#[test]
fn a_long_chain_of_joins_is_read_one_time() {
    let split: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[FIRST, SECOND]);
    let join: (&[&str], &[&str]) = (&[FIRST, SECOND, JOINED], &[JOINED]);
    let mut commits = [split, join].repeat(30);
    commits.push((&[FIX], &[JOINED]));
    assert_eq!(
        choose(&row(JOINED, &[JOINED], &commits)),
        Choice::Faulty(vec![
            Fault::TestNotNew,
            Fault::SourceNotKnown(texts(&[FIRST, SECOND])),
        ])
    );
}

#[test]
fn a_test_starts_at_a_commit_with_no_parent() {
    let mut alone = row(FIRST, &[], &[(&[FIRST, FIX], &[FIRST])]);
    alone.commits[0].parents.clear();
    assert_eq!(
        choose(&alone),
        Choice::Faulty(vec![
            Fault::NoFixAfterStart,
            Fault::NotOneParent(vec![id(1)]),
        ])
    );
    let mut fixed = row(FIRST, &[], &[(&[FIRST, FIX], &[FIRST]), (&[FIX], &[FIRST])]);
    fixed.commits[0].parents.clear();
    assert_eq!(
        choose(&fixed),
        Choice::Faulty(vec![Fault::NotOneParent(vec![id(1)])])
    );
}

#[test]
fn another_parent_or_a_second_parent_proves_nothing_more() {
    let commits: &[(&[&str], &[&str])] = &[(&[FIRST, FIX], &[FIRST])];
    let mut merged = row(FIRST, &[], commits);
    merged.commits[0].parents.push(SIDE.into());
    assert_eq!(
        choose(&merged),
        Choice::Faulty(vec![Fault::NotOneParent(vec![id(1)])])
    );
    let mut elsewhere = row(FIRST, &[], commits);
    elsewhere.commits[0].parents = texts(&[SIDE]);
    assert_eq!(
        choose(&elsewhere),
        Choice::Faulty(vec![Fault::OtherParent(vec![id(1)])])
    );
}

const LONG_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Puts the text into the field of the place and gives the place with its real position.
fn put(facts: &mut Facts, place: Place, text: &str) -> Place {
    let into = |set: &mut BTreeSet<String>| {
        set.insert(text.into());
        set.iter().take_while(|held| held.as_str() < text).count()
    };
    let mut no_row = BaseRowFacts {
        test: facts.test.clone(),
        fixes: BTreeSet::new(),
    };
    let old = facts.base_row.as_mut().unwrap_or(&mut no_row);
    match place {
        Place::RowId => facts.id = text.into(),
        Place::TestFile => facts.test.file = text.into(),
        Place::TestName => facts.test.name = text.into(),
        Place::Fix(_) => return Place::Fix(into(&mut facts.fixes)),
        Place::BaseRowFile => old.test.file = text.into(),
        Place::BaseRowName => old.test.name = text.into(),
        Place::BaseRowFix(_) => return Place::BaseRowFix(into(&mut old.fixes)),
        Place::BaseId => facts.base.id = text.into(),
        Place::BaseHolder(_) => return Place::BaseHolder(into(&mut facts.base.holders)),
        Place::CommitId(commit) => facts.commits[commit].id = text.into(),
        Place::Parent { commit, .. } => {
            let parents = &mut facts.commits[commit].parents;
            parents.push(text.into());
            let at = parents.len() - 1;
            return Place::Parent { commit, at };
        }
        Place::Change { commit, .. } => {
            let at = into(&mut facts.commits[commit].changes);
            return Place::Change { commit, at };
        }
        Place::Holder { commit, .. } => {
            let at = into(&mut facts.commits[commit].holders);
            return Place::Holder { commit, at };
        }
    }
    place
}

fn places(commits: usize) -> Vec<Place> {
    let at = 0;
    let mut places = vec![
        Place::RowId,
        Place::TestFile,
        Place::TestName,
        Place::Fix(at),
        Place::BaseRowFile,
        Place::BaseRowName,
        Place::BaseRowFix(at),
        Place::BaseId,
        Place::BaseHolder(at),
    ];
    for commit in 0..commits {
        places.extend([
            Place::CommitId(commit),
            Place::Parent { commit, at },
            Place::Change { commit, at },
            Place::Holder { commit, at },
        ]);
    }
    places
}

fn ill_formed(place: Place) -> Vec<String> {
    match place {
        Place::RowId => texts(&[
            "",
            " ",
            "\n",
            "-a",
            "/a",
            "a b",
            "a:b",
            "a\u{7f}",
            "é",
            "\u{200b}",
            "\u{feff}a",
            "a".repeat(129).as_str(),
        ]),
        Place::TestName | Place::BaseRowName => texts(&[
            "",
            " ",
            "\n",
            " a",
            "a ",
            "--",
            "a\tb",
            "a\0",
            "a\u{7f}",
            "\u{85}a",
            "é a",
            "\u{200b}",
            "\u{feff}a",
            "\u{202e}abc",
            "a\u{2028}b",
            "a\u{2029}b",
            "a".repeat(513).as_str(),
        ]),
        Place::BaseId | Place::CommitId(_) | Place::Parent { .. } => {
            let mut ids: Vec<String> = [0, 1, 39, 41, 63, 65]
                .map(|length| "a".repeat(length))
                .into();
            for bad in ["A", "g", " ", "\n", "é", "/"] {
                ids.push(format!("{}{bad}", "a".repeat(39)));
                ids.push(format!("{bad}{}", "a".repeat(63)));
            }
            ids
        }
        _ => texts(&[
            "", ".", "..", "/", "/a", "a/", "a//b", "./a", "a/.", "../a", "a/../b", " ", " a",
            "a ", "a /b", "a/ b", "a\\b", "a:b", "a\"b", "a*b", "a\nb", "a\0b", "é", "a/é",
        ]),
    }
}

/// Old and faulty: its base row differs, and no commit changes its second fix path.
fn faulty_facts() -> Facts {
    let mut facts = row(
        FIRST,
        &[FIRST],
        &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST]), (&[FIX], &[FIRST])],
    );
    facts.fixes.insert(EARLY.into());
    facts.base_row = base_row(FIRST);
    facts
}

fn refusal(place: Place, why: Why) -> Refused {
    Refused { place, why }
}

#[test]
fn an_ill_formed_text_of_any_field_builds_no_row() {
    let mut good = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    good.base_row = base_row(FIRST);
    good.commits.push(CommitFacts {
        id: LONG_ID.into(),
        parents: vec![id(2)],
        changes: set(&["docs/a b (1).md"]),
        holders: set(&[FIRST]),
    });
    assert_eq!(choose(&good), replay(1, FIRST, FIRST));
    let mut size = 0;
    for facts in [good, faulty_facts()] {
        for place in places(facts.commits.len()) {
            for text in ill_formed(place) {
                let mut facts = facts.clone();
                let place = put(&mut facts, place, &text);
                size += 1;
                assert_eq!(
                    Row::new(&facts),
                    Err(vec![refusal(place, Why::Form)]),
                    "{place:?} {text:?}"
                );
            }
        }
    }
    println!("door: {size} rows");
}

#[test]
fn every_refused_field_is_in_one_fault() {
    let mut facts = faulty_facts();
    let mut want = Vec::new();
    for place in places(facts.commits.len()) {
        want.push(refusal(put(&mut facts, place, "\n"), Why::Form));
    }
    assert_eq!(choose(&facts), Choice::Faulty(vec![Fault::Refused(want)]));
}

#[test]
fn two_commits_or_the_base_with_one_id_are_refused() {
    let good = row(
        FIRST,
        &[],
        &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST]), (&[FIX], &[FIRST])],
    );
    for (from, to) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        let mut facts = good.clone();
        facts.commits[to - 1].id = id(from);
        assert_eq!(
            Row::new(&facts),
            Err(vec![refusal(Place::CommitId(to - 1), Why::SameId)])
        );
    }
    let mut facts = good;
    for commit in &mut facts.commits {
        commit.id = id(0);
    }
    assert_eq!(
        Row::new(&facts),
        Err((0..3)
            .map(|at| refusal(Place::CommitId(at), Why::SameId))
            .collect())
    );
}

#[test]
fn a_shared_id_is_refused_beside_an_ill_formed_base_id() {
    let mut facts = faulty_facts();
    facts.base.id = "base".into();
    facts.commits[2].id = id(1);
    assert_eq!(
        Row::new(&facts),
        Err(vec![
            refusal(Place::BaseId, Why::Form),
            refusal(Place::CommitId(2), Why::SameId),
        ])
    );
}

#[test]
fn every_ill_formed_parent_is_refused_at_its_own_position() {
    let good = id(0);
    for (parents, positions) in [
        (["bad", &good, &good], vec![0]),
        ([&good, "bad", &good], vec![1]),
        (["bad", "worse", &good], vec![0, 1]),
        (["bad", &good, "worse"], vec![0, 2]),
    ] {
        let mut facts = faulty_facts();
        facts.commits[0].parents = texts(&parents);
        let want: Vec<Refused> = positions
            .into_iter()
            .map(|at| refusal(Place::Parent { commit: 0, at }, Why::Form))
            .collect();
        assert_eq!(Row::new(&facts), Err(want), "{parents:?}");
    }
}

#[test]
fn every_ill_formed_path_of_one_set_is_refused_at_its_own_position() {
    let paths = set(&["/first", "good", "sub//last"]);
    let mut facts = faulty_facts();
    facts.fixes = paths.clone();
    facts.base_row = base_row(FIRST).map(|old| BaseRowFacts {
        fixes: paths.clone(),
        ..old
    });
    facts.base.holders = paths.clone();
    facts.commits[1].changes = paths.clone();
    facts.commits[1].holders = paths;
    let commit = 1;
    let mut want = Vec::new();
    for at in [0, 2] {
        want.extend([
            Place::Fix(at),
            Place::BaseRowFix(at),
            Place::BaseHolder(at),
            Place::Change { commit, at },
            Place::Holder { commit, at },
        ]);
    }
    want.sort();
    let want = want
        .into_iter()
        .map(|place| refusal(place, Why::Form))
        .collect();
    assert_eq!(Row::new(&facts), Err(want));
}

#[test]
fn every_commit_id_may_have_64_digits() {
    let long = |at: usize| format!("{at:064x}");
    let mut facts = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    facts.base.id = long(0);
    for (at, commit) in (1..).zip(&mut facts.commits) {
        commit.id = long(at);
        commit.parents = vec![long(at - 1)];
    }
    assert_eq!(
        choose(&facts),
        Choice::Replay {
            commit: long(1),
            name: NAME.into(),
            replay_file: FIRST.into(),
            head_file: FIRST.into(),
        }
    );
}

#[test]
fn a_refused_row_with_a_good_id_keeps_the_id_on_its_line() {
    let mut facts = faulty_facts();
    facts.test.name = "\n".into();
    let refused = vec![refusal(Place::TestName, Why::Form)];
    assert_eq!(
        lines(&[facts]),
        vec![line(
            0,
            Some("total-is-kept"),
            Choice::Faulty(vec![Fault::Refused(refused)])
        )]
    );
}

#[test]
fn a_checked_text_reads_as_it_was_given() {
    let read = [
        RowId::new("area/7").map(|checked| checked.as_str().to_string()),
        TestName::new("keeps (it)").map(|checked| checked.as_str().to_string()),
        PlainPath::new(FIX).map(|checked| checked.as_str().to_string()),
        CommitId::new(SIDE).map(|checked| checked.as_str().to_string()),
    ];
    assert_eq!(
        read.map(Option::unwrap_or_default),
        ["area/7", "keeps (it)", FIX, SIDE]
    );
}

#[test]
fn a_refused_row_has_its_line_beside_a_good_row() {
    let good = row(FIRST, &[], &[(&[FIRST], &[FIRST]), (&[FIX], &[FIRST])]);
    let mut bad = good.clone();
    bad.id = "\n".into();
    let refused = refusal(Place::RowId, Why::Form);
    let good_id = good.id.clone();
    let good_line = |row| line(row, Some(&good_id), replay(1, FIRST, FIRST));
    assert_eq!(
        lines(&[good.clone(), bad, good]),
        vec![
            good_line(0),
            line(1, None, Choice::Faulty(vec![Fault::Refused(vec![refused])])),
            good_line(2),
        ]
    );
}

const MARK: &str = "cafe0123";

/// A well-formed or an ill-formed text of the place, with the mark in it.
fn marked(place: Place, well_formed: bool) -> String {
    match (place, well_formed) {
        (_, false) => format!("{MARK}\n"),
        (Place::BaseId | Place::CommitId(_) | Place::Parent { .. }, true) => MARK.repeat(5),
        (_, true) => MARK.into(),
    }
}

#[test]
fn no_text_of_a_refused_row_is_in_its_result() {
    let good = faulty_facts();
    let places = places(good.commits.len());
    let mut rows = Vec::new();
    let mut all = good.clone();
    for place in &places {
        put(&mut all, *place, &marked(*place, false));
    }
    rows.push(all);
    for bad in &places {
        let mut facts = good.clone();
        for place in &places {
            if *place != Place::RowId {
                put(&mut facts, *place, &marked(*place, true));
            }
        }
        put(&mut facts, *bad, &marked(*bad, false));
        rows.push(facts);
    }
    for (facts, line) in rows.iter().zip(lines(&rows)) {
        assert!(format!("{facts:?}").contains(MARK));
        let result = format!("{:?} {line:?}", Row::new(facts));
        assert!(result.contains("Refused"), "{result}");
        assert!(!result.contains(MARK), "{result}");
    }
}

/// The texts that the form judges wrongly, with every character alone, at the start, at the end and in the middle.
fn judged_wrongly(takes: fn(&str) -> bool, want: fn(char) -> [bool; 4]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut text = String::new();
    for c in '\0'..=char::MAX {
        let places = [("", ""), ("", "b"), ("b", ""), ("b", "b")];
        for ((before, after), want) in places.into_iter().zip(want(c)) {
            text.clear();
            text.push_str(before);
            text.push(c);
            text.push_str(after);
            if takes(&text) != want {
                wrong.push(text.clone());
            }
        }
    }
    wrong
}

fn is_letter_or_digit(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9')
}

#[test]
fn a_path_takes_only_the_listed_characters() {
    let wrong = judged_wrongly(
        |text| PlainPath::new(text).is_some(),
        |c| {
            let marks = [
                ' ', '.', '_', '-', '+', '@', '~', '#', '%', '=', ',', '(', ')', '[', ']', '{',
                '}', '!', '$', '&', '\'',
            ];
            let listed = is_letter_or_digit(c) || marks.contains(&c);
            let edge = listed && c != ' ';
            [edge && c != '.', edge, edge, listed || c == '/']
        },
    );
    assert!(
        wrong.is_empty(),
        "{} wrong, first {:?}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn a_row_id_takes_only_the_listed_characters() {
    let wrong = judged_wrongly(
        |text| RowId::new(text).is_some(),
        |c| {
            let first = is_letter_or_digit(c);
            let listed = first || ['.', '_', '-', '/', '+', '@', '#', '='].contains(&c);
            [first, first, listed, listed]
        },
    );
    assert!(
        wrong.is_empty(),
        "{} wrong, first {:?}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn a_test_name_takes_only_printable_ascii() {
    let wrong = judged_wrongly(
        |text| TestName::new(text).is_some(),
        |c| {
            let printable = ('\u{20}'..='\u{7e}').contains(&c);
            let edge = printable && c != ' ';
            [is_letter_or_digit(c), edge, edge, printable]
        },
    );
    assert!(
        wrong.is_empty(),
        "{} wrong, first {:?}",
        wrong.len(),
        wrong[0]
    );
}

#[test]
fn each_checked_text_takes_its_own_form() {
    for path in ["a", ".a", "a.", "...", "a b/c", "a/..b", "[id]/(x)/{y}.ts"] {
        assert!(PlainPath::new(path).is_some(), "{path:?}");
    }
    for name in [
        "a",
        "a/b::c",
        "(1) keeps the total!",
        "a".repeat(512).as_str(),
    ] {
        assert!(TestName::new(name).is_some(), "{name:?}");
    }
    for row_id in ["a", "7", "area/total-is-kept", "a".repeat(128).as_str()] {
        assert!(RowId::new(row_id).is_some(), "{row_id:?}");
    }
    for id in [SIDE, LONG_ID] {
        assert!(CommitId::new(id).is_some(), "{id:?}");
    }
    for (place, new) in [
        (
            Place::TestName,
            (|text| TestName::new(text).is_some()) as fn(&str) -> bool,
        ),
        (Place::RowId, |text| RowId::new(text).is_some()),
        (Place::BaseId, |text| CommitId::new(text).is_some()),
        (Place::Fix(0), |text| PlainPath::new(text).is_some()),
    ] {
        for text in ill_formed(place) {
            assert!(!new(&text), "{place:?} {text:?}");
        }
    }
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
    MoveAndFix,
    AddTwo,
}

const ACTS: [Act; 10] = [
    Act::Nothing,
    Act::Add,
    Act::Fix,
    Act::AddAndFix,
    Act::Move,
    Act::Remove,
    Act::AddOther,
    Act::Join,
    Act::MoveAndFix,
    Act::AddTwo,
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Link {
    SecondParent,
    NoParent,
    OtherParent,
    TwoOtherParents,
}

const LINKS: [Link; 4] = [
    Link::SecondParent,
    Link::NoParent,
    Link::OtherParent,
    Link::TwoOtherParents,
];

#[derive(Debug, Clone, Default)]
struct Plant {
    no_fix_path: bool,
    links: Vec<(usize, Link)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Old {
    NoRow,
    SameRow,
    OtherFile,
    OtherName,
    OtherFixes,
}

/// What the builder of a history did to one test.
#[derive(Clone)]
struct Life {
    made: usize,
    joined_from: Vec<Life>,
    file_at: BTreeMap<usize, String>,
}

struct Story {
    row: Facts,
    life: Option<Life>,
    fixed: Vec<(usize, &'static str)>,
}

enum Fate<'a> {
    AtBase,
    Made(usize),
    CutOff(usize),
    Joined(&'a [Life]),
    NotKnown,
}

fn born(at: usize, file: &str) -> Life {
    Life {
        made: at,
        joined_from: Vec::new(),
        file_at: BTreeMap::from([(at, file.into())]),
    }
}

/// `None` when an act has nothing to act on, so the history cannot exist.
fn story(acts: &[Act], held: &[&str], paths: &[&'static str]) -> Option<Story> {
    let mut life = held.contains(&FIRST).then(|| born(0, FIRST));
    let mut others = Vec::new();
    if held.contains(&OTHER) {
        others.push(born(0, OTHER));
    }
    let mut file = FIRST.to_string();
    let mut told = row(FIRST, held, &[]);
    told.fixes = set(paths);
    let mut before = told.base.holders.clone();
    let mut fixed = Vec::new();
    for (at, act) in (1..).zip(acts) {
        match act {
            Act::Nothing | Act::Fix => {}
            Act::Add | Act::AddAndFix | Act::AddTwo => {
                if life.is_some() {
                    return None;
                }
                file = FIRST.into();
                life = Some(born(at, FIRST));
            }
            Act::Move | Act::MoveAndFix => {
                life.as_ref()?;
                file = if file == FIRST { SECOND } else { FIRST }.into();
            }
            Act::Remove => {
                life.take()?;
            }
            Act::AddOther => {}
            Act::Join => {
                let mut sources = vec![life.take()?];
                if others.is_empty() {
                    return None;
                }
                sources.append(&mut others);
                file = format!("tests/joined-{at}.rs");
                life = Some(Life {
                    joined_from: sources,
                    ..born(at, &file)
                });
            }
        }
        if matches!(act, Act::AddOther | Act::AddTwo) {
            others.push(born(at, &format!("tests/other-{at}.rs")));
        }
        let mut changes = set(&["README.md"]);
        if matches!(act, Act::Fix | Act::AddAndFix | Act::MoveAndFix) {
            let path = paths[at % paths.len()];
            fixed.push((at, path));
            changes = set(&[path]);
        }
        let mut holders = BTreeSet::new();
        for other in &mut others {
            let file = other.file_at[&(at - 1).max(other.made)].clone();
            holders.insert(file.clone());
            other.file_at.insert(at, file);
        }
        if let Some(life) = &mut life {
            life.file_at.insert(at, file.clone());
            holders.insert(file.clone());
        }
        changes.extend(before.symmetric_difference(&holders).cloned());
        before = holders.clone();
        told.commits.push(CommitFacts {
            id: id(at),
            parents: vec![id(at - 1)],
            changes,
            holders,
        });
    }
    told.test.file = file;
    Some(Story {
        row: told,
        life,
        fixed,
    })
}

fn planted(row: &Facts, plant: &Plant, old: Old) -> Facts {
    let mut row = row.clone();
    if plant.no_fix_path {
        row.fixes.clear();
    }
    for (at, link) in &plant.links {
        row.commits[at - 1].parents = match link {
            Link::SecondParent => vec![id(at - 1), SIDE.into()],
            Link::NoParent => Vec::new(),
            Link::OtherParent => texts(&[SIDE]),
            Link::TwoOtherParents => texts(&[SIDE, ELSEWHERE]),
        };
    }
    let mut at_base = BaseRowFacts {
        test: TestFacts {
            file: FIRST.into(),
            name: NAME.into(),
        },
        fixes: row.fixes.clone(),
    };
    match old {
        Old::NoRow | Old::SameRow => {}
        Old::OtherFile => at_base.test.file = OTHER.into(),
        Old::OtherName => at_base.test.name = "keeps_another_total".into(),
        Old::OtherFixes => {
            at_base.fixes.insert("src/another.rs".into());
        }
    }
    row.base_row = (old != Old::NoRow).then_some(at_base);
    row
}

/// A test that is in a commit with no parent was made there; any other bad link hides its past.
fn fate<'a>(life: &'a Life, plant: &Plant, newest: usize) -> Fate<'a> {
    let bad = plant
        .links
        .iter()
        .filter(|(at, _)| *at <= newest)
        .max_by_key(|(at, _)| *at);
    match bad {
        Some((at, Link::NoParent)) if *at >= life.made => Fate::CutOff(*at),
        Some((at, _)) if *at >= life.made => Fate::NotKnown,
        _ if !life.joined_from.is_empty() => Fate::Joined(&life.joined_from),
        _ if life.made == 0 => Fate::AtBase,
        _ => Fate::Made(life.made),
    }
}

fn expected(story: &Story, plant: &Plant, old: Old, row: &Facts) -> Choice {
    let fixed: &[(usize, &str)] = if plant.no_fix_path { &[] } else { &story.fixed };
    let fix_after = |made: usize| fixed.iter().map(|(at, _)| *at).find(|at| *at > made);
    let mut never = BTreeSet::new();
    if !plant.no_fix_path {
        never.clone_from(&story.row.fixes);
        never.retain(|path| !fixed.iter().any(|(_, fix)| fix == path));
    }
    let mut faults = BTreeSet::new();
    let mut answer = None;
    let last = story.row.commits.len();
    match story
        .life
        .as_ref()
        .map(|life| (life, fate(life, plant, last)))
    {
        None => {
            faults.insert(Fault::TestNotInHead);
            faults.extend(never_changed(never));
        }
        Some((_, Fate::NotKnown)) => {}
        Some((_, Fate::AtBase)) if old == Old::SameRow => answer = Some(Choice::Settled),
        Some((_, Fate::AtBase)) => {
            faults.insert(Fault::TestNotNew);
        }
        Some((_, Fate::CutOff(at))) => {
            faults.extend(fix_after(at).is_none().then_some(Fault::NoFixAfterStart));
        }
        Some((_, Fate::Made(made))) if fix_after(made).is_none() => {
            faults.insert(Fault::NoFixAfterStart);
            faults.extend(never_changed(never));
        }
        Some((life, Fate::Made(made))) => {
            faults.extend(never_changed(never));
            if let Some(at) = fix_after(made) {
                answer = Some(replay(
                    at - 1,
                    &life.file_at[&(at - 1)],
                    &life.file_at[&last],
                ));
            }
        }
        Some((life, Fate::Joined(sources))) => {
            let parent = life.made - 1;
            let mut files: Vec<String> = sources
                .iter()
                .map(|source| source.file_at[&parent].clone())
                .collect();
            files.sort();
            faults.extend(proved_by_every_reading(row, &readings(row)));
            faults.insert(Fault::SourceNotKnown(files));
        }
    }
    if plant.no_fix_path {
        faults.insert(Fault::NoFixPath);
    }
    let linked = |other: bool| -> Vec<String> {
        (1..=last)
            .filter(|at| {
                plant
                    .links
                    .iter()
                    .any(|(bad, link)| bad == at && (*link == Link::OtherParent) == other)
            })
            .map(id)
            .collect()
    };
    let (not_one, other) = (linked(false), linked(true));
    if !not_one.is_empty() {
        faults.insert(Fault::NotOneParent(not_one));
    }
    if !other.is_empty() {
        faults.insert(Fault::OtherParent(other));
    }
    match answer {
        Some(answer) if faults.is_empty() => answer,
        _ => Choice::Faulty(faults.into_iter().collect()),
    }
}

fn never_changed(paths: BTreeSet<String>) -> Option<Fault> {
    (!paths.is_empty()).then(|| Fault::FixNeverChanged(paths.into_iter().collect()))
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

fn single_plants(commits: usize) -> Vec<Plant> {
    let mut plants = vec![Plant::default()];
    plants.push(Plant {
        no_fix_path: true,
        links: Vec::new(),
    });
    for at in 1..=commits {
        plants.extend(LINKS.map(|link| Plant {
            no_fix_path: false,
            links: vec![(at, link)],
        }));
    }
    plants
}

/// One planted fault up to three commits, and each pair of bad links up to two commits.
fn plants(commits: usize) -> Vec<Plant> {
    let mut plants = vec![Plant::default()];
    if commits > 3 {
        return plants;
    }
    plants = single_plants(commits);
    if commits == 2 {
        for first in LINKS {
            plants.extend(LINKS.map(|second| Plant {
                no_fix_path: false,
                links: vec![(1, first), (2, second)],
            }));
        }
    }
    plants
}

fn old_rows(commits: usize) -> &'static [Old] {
    let all = &[
        Old::NoRow,
        Old::SameRow,
        Old::OtherFile,
        Old::OtherName,
        Old::OtherFixes,
    ];
    if commits > 2 { &all[..2] } else { all }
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
                Fault::Refused(_) => "refused",
            }))
            .collect(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Base,
    Commit(usize),
    NoParent(usize),
    Hidden,
}

/// One possible past of the test: where it begins, its file at each commit from there (0 is the base),
/// and the files that ended together at the last join that it goes through.
#[derive(Clone)]
struct Reading<'a> {
    origin: Origin,
    files: BTreeMap<usize, &'a String>,
    joined: Vec<&'a String>,
}

/// Every past that ends in the file of the row, listed forward from the base with no result used twice.
fn readings(row: &Facts) -> Vec<Reading<'_>> {
    let begin = |origin, at, file| Reading {
        origin,
        files: BTreeMap::from([(at, file)]),
        joined: Vec::new(),
    };
    let mut open: Vec<Reading> = Vec::new();
    for file in &row.base.holders {
        open.push(begin(Origin::Base, 0, file));
    }
    let (mut parent, mut before) = (&row.base.id, &row.base.holders);
    for (at, commit) in (1..).zip(&row.commits) {
        let mut next = Vec::new();
        if commit.parents.len() == 1 && commit.parents[0] == *parent {
            let ended: Vec<&String> = before.difference(&commit.holders).collect();
            for reading in &open {
                for file in &commit.holders {
                    let was = reading.files[&(at - 1)];
                    let stays = file == was;
                    let moves = ended.contains(&was) && !before.contains(file);
                    if stays || moves {
                        let mut longer = reading.clone();
                        longer.files.insert(at, file);
                        if moves && ended.len() > 1 {
                            longer.joined.clone_from(&ended);
                        }
                        next.push(longer);
                    }
                }
            }
            if ended.is_empty() {
                for file in commit.holders.difference(before) {
                    next.push(begin(Origin::Commit(at), at, file));
                }
            }
        } else {
            let origin = if commit.parents.is_empty() {
                Origin::NoParent(at)
            } else {
                Origin::Hidden
            };
            for file in &commit.holders {
                next.push(begin(origin, at, file));
            }
        }
        open = next;
        (parent, before) = (&commit.id, &commit.holders);
    }
    open.retain(|reading| reading.files[&row.commits.len()] == &row.test.file);
    open
}

fn fix_after(row: &Facts, start: usize) -> Option<usize> {
    (1..)
        .zip(&row.commits)
        .filter(|(_, commit)| commit.changes.iter().any(|path| row.fixes.contains(path)))
        .map(|(at, _)| at)
        .find(|at| *at > start)
}

/// The faults of the branch that hold for every past.
fn of_the_branch(row: &Facts) -> BTreeSet<Fault> {
    let (mut not_one, mut other) = (Vec::new(), Vec::new());
    let mut parent = &row.base.id;
    for commit in &row.commits {
        if commit.parents.len() != 1 {
            not_one.push(commit.id.clone());
        } else if commit.parents[0] != *parent {
            other.push(commit.id.clone());
        }
        parent = &commit.id;
    }
    let mut faults = BTreeSet::new();
    if !not_one.is_empty() {
        faults.insert(Fault::NotOneParent(not_one));
    }
    if !other.is_empty() {
        faults.insert(Fault::OtherParent(other));
    }
    if row.fixes.is_empty() {
        faults.insert(Fault::NoFixPath);
    }
    faults
}

fn owed_changes(row: &Facts) -> Option<Fault> {
    let mut owed = Vec::new();
    for path in &row.fixes {
        if row
            .commits
            .iter()
            .all(|commit| !commit.changes.contains(path))
        {
            owed.push(path.clone());
        }
    }
    (!owed.is_empty()).then_some(Fault::FixNeverChanged(owed))
}

fn proved_by(row: &Facts, reading: &Reading) -> BTreeSet<Fault> {
    let mut faults = of_the_branch(row);
    if !reading.joined.is_empty() {
        let files = reading.joined.iter().map(|file| (*file).clone()).collect();
        faults.insert(Fault::SourceNotKnown(files));
    }
    match reading.origin {
        Origin::Base => {
            let same = BaseRowFacts {
                test: TestFacts {
                    file: reading.files[&0].clone(),
                    name: row.test.name.clone(),
                },
                fixes: row.fixes.clone(),
            };
            if row.base_row != Some(same) {
                faults.insert(Fault::TestNotNew);
            }
        }
        Origin::Commit(at) | Origin::NoParent(at) => {
            if fix_after(row, at).is_none() {
                faults.insert(Fault::NoFixAfterStart);
            }
        }
        Origin::Hidden => {}
    }
    if matches!(reading.origin, Origin::Commit(_)) && reading.joined.is_empty() {
        faults.extend(owed_changes(row));
    }
    faults
}

fn proved_by_every_reading(row: &Facts, readings: &[Reading]) -> BTreeSet<Fault> {
    readings
        .iter()
        .map(|reading| proved_by(row, reading))
        .reduce(|all, one| &all & &one)
        .unwrap_or_else(|| {
            let mut faults = of_the_branch(row);
            faults.insert(Fault::TestNotInHead);
            faults.extend(owed_changes(row));
            faults
        })
}

fn from_every_reading(row: &Facts) -> Choice {
    let readings = readings(row);
    let faults = proved_by_every_reading(row, &readings);
    match readings.as_slice() {
        [reading] if faults.is_empty() => match reading.origin {
            Origin::Commit(start) => {
                let before_fix = fix_after(row, start).map_or(0, |fix| fix - 1);
                Choice::Replay {
                    commit: id(before_fix),
                    name: row.test.name.clone(),
                    replay_file: reading.files[&before_fix].clone(),
                    head_file: row.test.file.clone(),
                }
            }
            _ => Choice::Settled,
        },
        _ => Choice::Faulty(faults.into_iter().collect()),
    }
}

#[derive(Default)]
struct Compared {
    rows: usize,
    counts: BTreeMap<&'static str, usize>,
    wrong: Vec<String>,
}

impl Compared {
    fn row(&mut self, row: &Facts) {
        let want = from_every_reading(row);
        let got = choose(row);
        self.rows += 1;
        for word in words(&want) {
            *self.counts.entry(word).or_default() += 1;
        }
        if got != want {
            self.wrong
                .push(format!("{row:?}: got {got:?}, want {want:?}"));
        }
    }

    fn end(&self, table: &str) {
        println!("{table}: {} rows, {:?}", self.rows, self.counts);
        assert!(
            self.wrong.is_empty(),
            "{} of {} differ, first: {}",
            self.wrong.len(),
            self.rows,
            self.wrong[0]
        );
    }
}

/// `holders` is the files that hold the test at the base and at each commit; `fixed` has one bit for each commit.
fn graph(file: &str, holders: &[BTreeSet<String>], fixed: usize) -> Facts {
    let mut row = row(file, &[], &[]);
    row.base.holders = holders[0].clone();
    for (at, held) in (1..).zip(&holders[1..]) {
        let fix = fixed & (1 << (at - 1)) != 0;
        row.commits.push(CommitFacts {
            id: id(at),
            parents: vec![id(at - 1)],
            changes: set(&[if fix { FIX } else { "README.md" }]),
            holders: held.clone(),
        });
    }
    row
}

const OLD_ROWS: [Old; 3] = [Old::NoRow, Old::SameRow, Old::OtherFixes];

#[test]
fn every_holder_graph_of_three_commits_agrees_with_its_readings() {
    let files = [FIRST, SECOND, OTHER];
    let held: Vec<BTreeSet<String>> = (0..8)
        .map(|bits| {
            (0..3)
                .filter(|at| bits & (1 << at) != 0)
                .map(|at| files[at].into())
                .collect()
        })
        .collect();
    let links = [
        vec![],
        vec![(1, Link::NoParent)],
        vec![(2, Link::NoParent)],
        vec![(1, Link::OtherParent)],
        vec![(2, Link::SecondParent)],
    ];
    let mut graphs = 0;
    let mut compared = Compared::default();
    for shape in 0..8 * 8 * 8 * 8 {
        let holders = [0, 3, 6, 9].map(|bits| held[(shape >> bits) & 7].clone());
        for fixed in [0, 1, 2, 4] {
            let row = graph(SECOND, &holders, fixed);
            for links in &links {
                graphs += 1;
                for old in OLD_ROWS {
                    let plant = Plant {
                        no_fix_path: false,
                        links: links.clone(),
                    };
                    compared.row(&planted(&row, &plant, old));
                }
            }
        }
    }
    assert_eq!(graphs, 81_920);
    compared.end("holder graphs");
}

#[test]
fn chosen_graphs_of_four_to_six_commits_agree_with_their_readings() {
    let last = "tests/last.rs";
    let graphs: [&[&[&str]]; 7] = [
        &[&[FIRST], &[SECOND, OTHER], &[JOINED], &[JOINED], &[last]],
        &[&[], &[FIRST], &[SECOND, OTHER], &[JOINED], &[last]],
        &[
            &[FIRST, SECOND],
            &[JOINED],
            &[FIRST, OTHER],
            &[FIRST, OTHER],
            &[last],
        ],
        &[
            &[FIRST, OTHER],
            &[FIRST, SECOND, OTHER],
            &[JOINED, OTHER],
            &[JOINED, OTHER],
            &[last],
        ],
        &[
            &[FIRST, SECOND],
            &[OTHER, JOINED],
            &[OTHER, JOINED],
            &[last],
            &[last],
        ],
        &[
            &[],
            &[FIRST, SECOND],
            &[JOINED],
            &[OTHER, SECOND],
            &[OTHER, JOINED],
            &[last],
        ],
        &[
            &[FIRST, SECOND, OTHER],
            &[JOINED, OTHER],
            &[FIRST, SECOND, OTHER],
            &[JOINED, SECOND],
            &[OTHER, FIRST],
            &[OTHER, FIRST],
            &[last],
        ],
    ];
    let mut compared = Compared::default();
    for held in graphs {
        let holders: Vec<BTreeSet<String>> = held.iter().map(|files| set(files)).collect();
        let commits = holders.len() - 1;
        for fixed in 0..1 << commits {
            let row = graph(last, &holders, fixed);
            for plant in single_plants(commits) {
                for old in OLD_ROWS {
                    compared.row(&planted(&row, &plant, old));
                }
            }
        }
    }
    compared.end("chosen graphs");
}

#[test]
fn every_short_history_gets_the_result_that_its_builder_knows() {
    let mut size = 0;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for acts in histories(4) {
        for held in [&[][..], &[FIRST], &[OTHER], &[FIRST, OTHER]] {
            for paths in [&[FIX][..], &[EARLY, FIX]] {
                let Some(told) = story(&acts, held, paths) else {
                    continue;
                };
                for plant in plants(acts.len()) {
                    for old in old_rows(acts.len()) {
                        let row = planted(&told.row, &plant, *old);
                        let want = expected(&told, &plant, *old, &row);
                        let got = choose(&row);
                        assert_eq!(from_every_reading(&row), want, "{row:?}");
                        size += 1;
                        for word in words(&want) {
                            *counts.entry(word).or_default() += 1;
                        }
                        if got != want {
                            wrong.push(format!(
                                "{acts:?} held={held:?} {paths:?} {plant:?} {old:?}: got {got:?}, want {want:?}"
                            ));
                        }
                    }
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
            let got = prove(Runs { replay, head });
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
        prove(Runs {
            replay: Run::DidNotStart,
            head: Run::Passed
        }),
        State::Failed(vec![(Side::Replay, Run::DidNotStart)])
    );
}

fn line(row: usize, id: Option<&str>, choice: Choice) -> Line {
    Line {
        row,
        id: id.and_then(RowId::new),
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
    let good_line = |row| line(row, Some("good"), replay(1, FIRST, FIRST));
    let bad_line = |row| {
        let faults = vec![
            Fault::FixNeverChanged(texts(&["add_total"])),
            Fault::NoFixAfterStart,
        ];
        line(row, Some("bad"), Choice::Faulty(faults))
    };
    let old_line = |row| line(row, Some("old"), Choice::Settled);
    assert_eq!(lines(&[]), vec![]);
    assert_eq!(
        lines(&[bad.clone(), good.clone(), old.clone(), bad.clone()]),
        vec![bad_line(0), good_line(1), old_line(2), bad_line(3)]
    );
    assert_eq!(
        lines(&[old, good, bad]),
        vec![old_line(0), good_line(1), bad_line(2)]
    );
}
