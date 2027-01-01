mod commits;
mod own;
mod program_file;
mod scratch;
mod sealed;

use Newest::{FirstBase, Joined, Rebased};
use commits::{Commits, File, git_starts};
use hard_eng::review::{
    Changed, Entry, FileState, Finding, History, Kind, Loop, Origins, Place, Reply, Step, decide,
};
use hard_eng::review_lines::{Commit, Fault, RoundLines, round_lines};
use scratch::scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::num::NonZeroU32;
use std::path::Path;

const PLAIN: &str = "100644";

fn set(numbers: &[u32]) -> BTreeSet<NonZeroU32> {
    numbers
        .iter()
        .copied()
        .filter_map(NonZeroU32::new)
        .collect()
}

fn changed(branch: &[u32], repair: &[u32]) -> FileState {
    FileState::Changed(Changed {
        branch: set(branch),
        repair: set(repair),
    })
}

/// What happened to one line. F is the first read head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Story {
    Unchanged,
    BeforeF,
    AfterF,
    BeforeAndAfterF,
    AfterFThenBack,
    BeforeFThenBack,
    OnTheBase,
    /// The base cut the line, and a branch that then stands on that base writes it back.
    CutOnTheBaseThenBack,
}

/// Where the newest read head stands: on the first base, rebased onto the moved base, or joined with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Newest {
    FirstBase,
    Rebased,
    Joined,
}

const STORIES: [Story; 8] = [
    Story::Unchanged,
    Story::BeforeF,
    Story::AfterF,
    Story::BeforeAndAfterF,
    Story::AfterFThenBack,
    Story::BeforeFThenBack,
    Story::OnTheBase,
    Story::CutOnTheBaseThenBack,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    FirstChange,
    Repair,
    Base,
}

impl Story {
    /// The class in words: a repair needs a second read round, and it can put a line back as on the base.
    /// Where Git cannot replay the first change on the moved base, no split is claimed, so each line that the branch wrote is a repair.
    fn class(self, rounds: usize, moved: bool, lost: bool) -> Class {
        if lost || rounds == 1 {
            return match self.written(rounds, rounds, moved) {
                None => Class::Base,
                Some(_) if rounds == 1 => Class::FirstChange,
                Some(_) => Class::Repair,
            };
        }
        match self {
            Story::Unchanged
            | Story::OnTheBase
            | Story::AfterFThenBack
            | Story::CutOnTheBaseThenBack => Class::Base,
            Story::BeforeF => Class::FirstChange,
            Story::AfterF | Story::BeforeAndAfterF | Story::BeforeFThenBack => Class::Repair,
        }
    }

    /// The word that the branch wrote on the line, or none while the line is as on the base.
    fn written(self, head: usize, rounds: usize, moved: bool) -> Option<&'static str> {
        let newest = head == rounds;
        match self {
            Story::Unchanged | Story::OnTheBase => None,
            Story::BeforeF => Some("first"),
            Story::AfterF => (head > 1).then_some("second"),
            Story::BeforeAndAfterF if head > 1 && newest => Some("second"),
            Story::BeforeAndAfterF => Some("first"),
            Story::AfterFThenBack => (head > 1 && !newest).then_some("second"),
            Story::BeforeFThenBack => (head == 1 || !newest).then_some("first"),
            Story::CutOnTheBaseThenBack => moved.then_some("old"),
        }
    }
}

struct Case {
    name: String,
    lines: [Story; 6],
    /// The base puts a new line above the file, so a rebase moves every number.
    pushed_down: bool,
}

const PLACES: [(usize, usize); 6] = [(0, 5), (2, 3), (4, 1), (0, 1), (5, 4), (3, 0)];

fn cases() -> Vec<Case> {
    let mut cases = vec![];
    for one in STORIES {
        for two in STORIES {
            let index = cases.len();
            let (first, second) = PLACES[index % PLACES.len()];
            let mut lines = [Story::Unchanged; 6];
            lines[first] = one;
            lines[second] = two;
            cases.push(Case {
                name: format!("src/{one:?}-{two:?}.rs"),
                lines,
                pushed_down: index % 2 == 1,
            });
        }
    }
    cases
}

impl Case {
    /// The text on the old or the moved base, with what the branch wrote until this read head.
    fn text(&self, moved: bool, head: Option<(usize, usize)>) -> String {
        let mut text = String::new();
        if moved && self.pushed_down {
            text.push_str("a new line of the base\n");
        }
        for (place, story) in self.lines.iter().enumerate() {
            let written = head.and_then(|(head, rounds)| story.written(head, rounds, moved));
            let word = match written {
                Some(word) => word,
                None if moved && *story == Story::OnTheBase => "moved",
                None if moved && *story == Story::CutOnTheBaseThenBack => continue,
                None => "old",
            };
            text.push_str(&format!("{word} text of line {place}\n"));
        }
        text
    }

    fn written(&self, head: usize, rounds: usize, moved: bool) -> bool {
        let mut lines = self.lines.iter();
        lines.any(|story| story.written(head, rounds, moved).is_some())
    }

    /// The moved base changes no line that the first read head writes, nor a line next to one.
    fn replays(&self) -> bool {
        let first = |place: usize| self.lines[place].written(1, 2, false).is_some();
        let moves = |story: &Story| [Story::OnTheBase, Story::CutOnTheBaseThenBack].contains(story);
        !self.lines.iter().any(moves) && !(self.pushed_down && first(0))
    }

    /// A file that is as on the base has left the change, so each line of it is base.
    fn classes(&self, rounds: usize, moved: bool, lost: bool) -> Vec<Class> {
        let above = (moved && self.pushed_down).then_some(Class::Base);
        let lines = self.lines.iter().map(|story| {
            if self.written(rounds, rounds, moved) {
                story.class(rounds, moved, lost)
            } else {
                Class::Base
            }
        });
        above.into_iter().chain(lines).collect()
    }

    fn state(&self, rounds: usize, moved: bool, lost: bool) -> Option<FileState> {
        let first = if moved && self.pushed_down { 2 } else { 1 };
        let branch: Vec<u32> = (first..)
            .zip(&self.lines)
            .filter(|(_, story)| story.written(rounds, rounds, moved).is_some())
            .map(|(number, _)| number)
            .collect();
        let repair: Vec<u32> = (1..)
            .zip(self.classes(rounds, moved, lost))
            .filter(|(_, class)| *class == Class::Repair)
            .map(|(number, _)| number)
            .collect();
        if self.written(rounds, rounds, moved) {
            Some(changed(&branch, &repair))
        } else if (1..rounds).any(|head| self.written(head, rounds, false)) {
            Some(FileState::Left)
        } else {
            None
        }
    }
}

fn commit(
    commits: &mut Commits,
    parents: &[usize],
    cases: &[Case],
    text: impl Fn(&Case) -> String,
) -> usize {
    let texts: Vec<String> = cases.iter().map(text).collect();
    let files: Vec<File> = cases
        .iter()
        .zip(&texts)
        .map(|(case, text)| (PLAIN, case.name.as_bytes(), text.as_bytes()))
        .collect();
    commits.add(parents, &files)
}

fn must_fix_on_each_line(
    cases: &[Case],
    rounds: usize,
    moved: bool,
) -> Result<Reply, Box<dyn Error>> {
    let mut findings = vec![];
    for case in cases {
        for (number, _) in (1..).zip(case.classes(rounds, moved, moved)) {
            findings.push(finding(&case.name, number, Kind::MustFix)?);
        }
    }
    Ok(Reply::new(findings))
}

/// Every pair of stories, each in its own file, read by this number of rounds; then one finding on each line.
/// On a moved base, Git replays the first change where no file of the commit has a line that both sides change;
/// with all the stories, some file has such a line, so no split is claimed.
fn each_line_has_the_class_of_its_story(rounds: usize) -> Result<(), Box<dyn Error>> {
    let all = cases();
    assert_eq!(all.len(), 64);
    let quiet: Vec<Case> = cases().into_iter().filter(Case::replays).collect();
    assert!((1..all.len()).contains(&quiet.len()));
    for (stands, format) in [(FirstBase, "sha1"), (Rebased, "sha256"), (Joined, "sha1")] {
        for (set, cases) in [("replayed", &quiet), ("all", &all)] {
            stories_read(rounds, stands, format, set, cases)?;
        }
    }
    Ok(())
}

fn stories_read(
    rounds: usize,
    stands: Newest,
    format: &str,
    set: &str,
    cases: &[Case],
) -> Result<(), Box<dyn Error>> {
    let row = format!("{rounds} rounds, {stands:?}, {set}");
    let moved = stands != FirstBase;
    let lost = moved && set == "all";
    let root = scratch(&format!("review-lines-{rounds}-{stands:?}-{set}"))?;
    let mut commits = Commits::new(&root, format)?;
    let old = commit(&mut commits, &[], cases, |case| case.text(false, None));
    let base = commit(&mut commits, &[old], cases, |case| case.text(true, None));
    let mut heads = vec![];
    for head in 1..=rounds {
        let moved = moved && head == rounds;
        let below = heads.last().copied().unwrap_or(old);
        let parents = match stands {
            Rebased if moved => vec![base],
            Joined if moved => vec![below, base],
            _ => vec![below],
        };
        heads.push(commit(&mut commits, &parents, cases, |case| {
            case.text(moved, Some((head, rounds)))
        }));
    }
    let ids = commits.ids()?;
    let heads: Vec<&str> = heads.iter().map(|head| ids[*head].as_str()).collect();
    let found = round_lines(&root, &ids[base], &heads).map_err(|faults| format!("{faults:?}"))?;
    let mut wanted = BTreeMap::new();
    let mut counts = Origins::default();
    for case in cases {
        if let Some(state) = case.state(rounds, moved, lost) {
            wanted.insert(case.name.clone(), state);
        }
        for class in case.classes(rounds, moved, lost) {
            match class {
                Class::FirstChange => counts.first_change += 1,
                Class::Repair => counts.repair += 1,
                Class::Base => counts.base += 1,
            }
        }
    }
    assert_eq!(&found.files, &wanted, "{row}");
    assert!(found.unknown.is_empty());
    assert_eq!(found.rebased, moved && rounds > 1, "{row}");
    assert_eq!(found.origin_unknown, lost && rounds > 1, "{row}");
    let mut history = History::default();
    for _ in 1..rounds {
        history.add(Entry::Read(Reply::new(vec![])))?;
    }
    history.add(Entry::Read(must_fix_on_each_line(cases, rounds, moved)?))?;
    let files = found.files.clone();
    let decision = decide(&Loop { history, files })?;
    assert_eq!(decision.origins, counts, "{row}");
    Ok(())
}

#[test]
fn with_one_read_round_no_line_is_a_repair() -> Result<(), Box<dyn Error>> {
    each_line_has_the_class_of_its_story(1)
}

#[test]
fn with_two_read_rounds_a_line_changed_after_the_first_is_a_repair() -> Result<(), Box<dyn Error>> {
    each_line_has_the_class_of_its_story(2)
}

#[test]
fn with_three_read_rounds_a_line_of_the_first_repair_is_still_a_repair()
-> Result<(), Box<dyn Error>> {
    each_line_has_the_class_of_its_story(3)
}

#[test]
fn each_number_is_a_number_of_the_newest_head() -> Result<(), Box<dyn Error>> {
    let root = scratch("review-lines-numbers")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let texts = [
        "one\ntwo\nthree\nfour\n",
        "one\ntwo\nfirst\nfour\n",
        "repair\none\nfirst\nnext\nfour\n",
    ];
    let mut below = vec![];
    for text in texts {
        below = vec![commits.add(&below, &[(PLAIN, b"a.rs", text.as_bytes())])];
    }
    let ids = commits.ids()?;
    let found =
        round_lines(&root, &ids[0], &[&ids[1], &ids[2]]).map_err(|faults| format!("{faults:?}"))?;
    let wanted = BTreeMap::from([("a.rs".to_string(), changed(&[1, 3, 4], &[1, 4]))]);
    assert_eq!(&found.files, &wanted);
    Ok(())
}

/// The file on the first base, the file on the moved base, each read head with where it stands;
/// then the classes, whether the base moved, and whether Git cannot replay the first change there.
type SmallHistory = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, Newest)],
    &'static str,
    bool,
    bool,
);

/// Each letter of the text is a line, and each letter of the classes is `R` repair, `F` first change or `b` base.
const SMALL_HISTORIES: [SmallHistory; 19] = [
    (
        "an equal line below",
        "aa",
        "aa",
        &[("aba", FirstBase), ("abaa", FirstBase)],
        "bFFR",
        false,
        false,
    ),
    (
        "an equal line above",
        "a",
        "a",
        &[("xa", FirstBase), ("axa", FirstBase)],
        "RFF",
        false,
        false,
    ),
    (
        "put back",
        "abcd",
        "abcd",
        &[("aXcD", FirstBase), ("abcD", FirstBase)],
        "bRbF",
        false,
        false,
    ),
    (
        "put back where the branch only deletes",
        "abc",
        "abc",
        &[("Xbc", FirstBase), ("ac", FirstBase)],
        "Rb",
        false,
        false,
    ),
    (
        "an equal line below, rebased",
        "aa",
        "taa",
        &[("aba", FirstBase), ("tabaa", Rebased)],
        "bbFFR",
        true,
        false,
    ),
    (
        "an equal line above, rebased",
        "pqra",
        "tpqra",
        &[("pqrxa", FirstBase), ("tpqraxa", Rebased)],
        "bbbbRFF",
        true,
        false,
    ),
    (
        "put back, rebased",
        "abcd",
        "tabcd",
        &[("aXcD", FirstBase), ("tabcD", Rebased)],
        "bbRbF",
        true,
        false,
    ),
    (
        "put back where the branch only deletes, rebased",
        "abc",
        "tabc",
        &[("Xbc", FirstBase), ("tac", Rebased)],
        "bbb",
        true,
        true,
    ),
    (
        "the base adds an equal line, rebased",
        "abcdef",
        "}abcdef",
        &[("abcde}f", FirstBase), ("}abcde}}f", Rebased)],
        "bbbbbbFRb",
        true,
        false,
    ),
    (
        "only the middle head stands on the moved base",
        "abcd",
        "tabcd",
        &[("aXcD", FirstBase), ("taXcD", Rebased), ("abcD", FirstBase)],
        "bRbF",
        false,
        false,
    ),
    (
        "one read round on the moved base",
        "abc",
        "tabc",
        &[("taXc", Rebased)],
        "bbFb",
        false,
        false,
    ),
    (
        "no repair, the base adds an equal line, rebased",
        "x",
        "xa",
        &[("ay", FirstBase), ("aya", Rebased)],
        "bRR",
        true,
        true,
    ),
    (
        "no repair, the base adds the line of the first change, rebased",
        "p",
        "abp",
        &[("a", FirstBase), ("aba", Rebased)],
        "bbR",
        true,
        true,
    ),
    (
        "the repair writes a line back that the base cut, rebased",
        "ap",
        "p",
        &[("apq", FirstBase), ("apq", Rebased)],
        "RbF",
        true,
        false,
    ),
    (
        "the repair writes a line back that the base cut and a new one, rebased",
        "ap",
        "p",
        &[("apq", FirstBase), ("apqr", Rebased)],
        "RbFR",
        true,
        false,
    ),
    (
        "no repair, the base adds an equal line, joined",
        "x",
        "xa",
        &[("ay", FirstBase), ("aya", Joined)],
        "bRR",
        true,
        true,
    ),
    (
        "no repair, the base adds the line of the first change, joined",
        "p",
        "abp",
        &[("a", FirstBase), ("aba", Joined)],
        "bbR",
        true,
        true,
    ),
    (
        "the repair writes a line back that the base cut, joined",
        "ap",
        "p",
        &[("apq", FirstBase), ("apq", Joined)],
        "RbF",
        true,
        false,
    ),
    (
        "the repair writes a line back that the base cut and a new one, joined",
        "ap",
        "p",
        &[("apq", FirstBase), ("apqr", Joined)],
        "RbFR",
        true,
        false,
    ),
];

#[test]
fn each_line_of_a_small_history_has_its_class_and_a_rebase_is_told() -> Result<(), Box<dyn Error>> {
    let root = scratch("review-lines-small")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let mut add = |parents: &[usize], text: &str| {
        let lines: String = text.chars().map(|line| format!("{line}\n")).collect();
        commits.add(parents, &[(PLAIN, b"a", lines.as_bytes())])
    };
    let mut places = vec![];
    for (_, old, moved, heads, _, _, _) in SMALL_HISTORIES {
        let first = add(&[], old);
        let base = add(&[first], moved);
        let mut below = first;
        let mut read = vec![];
        for (text, stands) in heads {
            below = match stands {
                FirstBase => add(&[first], text),
                Rebased => add(&[base], text),
                Joined => add(&[below, base], text),
            };
            read.push(below);
        }
        places.push((base, read));
    }
    let ids = commits.ids()?;
    let mut found = vec![];
    let mut wanted = vec![];
    for ((base, heads), (row, _, _, texts, classes, rebased, unknown)) in
        places.iter().zip(SMALL_HISTORIES)
    {
        let heads: Vec<&str> = heads.iter().map(|head| ids[*head].as_str()).collect();
        let read =
            round_lines(&root, &ids[*base], &heads).map_err(|faults| format!("{faults:?}"))?;
        let Some(FileState::Changed(lines)) = read.files.get("a") else {
            return Err(format!("{row}: {read:?}").into());
        };
        let newest = texts.last().ok_or(row)?.0;
        let letters: String = (1..)
            .map_while(NonZeroU32::new)
            .take(newest.len())
            .map(
                |line| match (lines.repair.contains(&line), lines.branch.contains(&line)) {
                    (true, _) => 'R',
                    (false, true) => 'F',
                    (false, false) => 'b',
                },
            )
            .collect();
        found.push((row, letters, read.rebased, read.origin_unknown));
        wanted.push((row, classes.to_owned(), rebased, unknown));
    }
    assert_eq!(found, wanted);
    Ok(())
}

/// The file on the first base, on the moved base, at round 1 and at the newest head, each in a repository of its own.
fn moved_lines(name: &str, texts: [&str; 4], stands: Newest) -> Result<RoundLines, Box<dyn Error>> {
    let root = scratch(name)?;
    let mut commits = Commits::new(&root, "sha1")?;
    let mut add = |parents: &[usize], text: &str, left: &[u8]| {
        let lines: String = text.chars().map(|line| format!("{line}\n")).collect();
        let files: [File; 2] = [(PLAIN, b"a", lines.as_bytes()), (PLAIN, b"b", left)];
        commits.add(parents, &files)
    };
    let [old, moved, first, newest] = texts;
    let old = add(&[], old, b"p\n");
    let base = add(&[old], moved, b"p\n");
    let first = add(&[old], first, b"p\nq\n");
    let parents = if stands == Joined {
        vec![first, base]
    } else {
        vec![base]
    };
    let newest = add(&parents, newest, b"p\n");
    let ids = commits.ids()?;
    round_lines(&root, &ids[base], &[&ids[first], &ids[newest]])
        .map_err(|faults| format!("{faults:?}").into())
}

#[test]
fn a_rebase_with_a_conflict_in_round_ones_change_leaves_the_origin_unknown()
-> Result<(), Box<dyn Error>> {
    for (texts, unknown) in [
        (["a", "ac", "ab", "acb"], true),
        (["a", "ca", "ab", "cab"], false),
    ] {
        for stands in [Rebased, Joined] {
            let row = format!("{texts:?}, {stands:?}");
            let found = moved_lines(
                &format!("review-lines-conflict-{unknown}-{stands:?}"),
                texts,
                stands,
            )?;
            assert!(found.rebased, "{row}");
            assert_eq!(found.origin_unknown, unknown, "{row}");
            let Some(FileState::Changed(lines)) = found.files.get("a") else {
                return Err(format!("{row}: {found:?}").into());
            };
            assert!(!lines.branch.is_empty(), "{row}");
            assert_eq!(lines.repair == lines.branch, unknown, "{row}: {lines:?}");
            assert_eq!(found.files.get("b"), Some(&FileState::Left), "{row}");
        }
    }
    Ok(())
}

/// Each moved history is read with the replayed classes and with every line of the branch as a repair:
/// the step, the points and the files that left the change are the same.
#[test]
fn the_classes_of_the_lines_change_no_step_and_no_stop() -> Result<(), Box<dyn Error>> {
    let mut histories: Vec<([&str; 4], Newest)> = vec![(["a", "ac", "ab", "acb"], Rebased)];
    for (_, old, moved, heads, _, _, _) in SMALL_HISTORIES {
        if let [(first, FirstBase), (newest, stands @ (Rebased | Joined))] = heads {
            histories.push(([old, moved, first, newest], *stands));
        }
    }
    let mut counted_apart = 0;
    let mut unknown = 0;
    for (place, (texts, stands)) in histories.iter().enumerate() {
        let row = format!("{texts:?}, {stands:?}");
        let found = moved_lines(&format!("review-lines-same-{place}"), *texts, *stands)?;
        unknown += usize::from(found.origin_unknown);
        let all_repair: BTreeMap<String, FileState> = found
            .files
            .iter()
            .map(|(path, state)| {
                let state = match state {
                    FileState::Changed(lines) => FileState::Changed(Changed {
                        branch: lines.branch.clone(),
                        repair: lines.branch.clone(),
                    }),
                    FileState::Left => FileState::Left,
                };
                (path.clone(), state)
            })
            .collect();
        let kept_in = BTreeMap::from([("b".to_string(), FileState::Changed(Changed::default()))]);
        let decided = |files: &BTreeMap<String, FileState>| -> Result<_, Box<dyn Error>> {
            let mut history = History::default();
            let first = vec![
                finding("a", 1, Kind::MustFix)?,
                finding("b", 1, Kind::MustFix)?,
            ];
            history.add(Entry::Read(Reply::new(first)))?;
            let mut newest = vec![finding("b", 1, Kind::MustFix)?];
            for line in 1..=u32::try_from(texts[3].len())? {
                newest.push(finding("a", line, Kind::MustFix)?);
            }
            history.add(Entry::Read(Reply::new(newest)))?;
            let files = files.clone();
            Ok(decide(&Loop { history, files })?)
        };
        let replayed = decided(&found.files)?;
        let every = decided(&all_repair)?;
        assert_eq!(replayed.step, every.step, "{row}");
        assert_eq!(replayed.points, every.points, "{row}");
        let left = |files: &BTreeMap<String, FileState>| -> Vec<String> {
            let left = files.iter().filter(|(_, state)| **state == FileState::Left);
            left.map(|(path, _)| path.clone()).collect()
        };
        assert_eq!(left(&found.files), ["b"], "{row}");
        assert_eq!(left(&found.files), left(&all_repair), "{row}");
        let mut planted = found.files.clone();
        planted.extend(kept_in);
        assert_ne!(decided(&planted)?.step, replayed.step, "{row}");
        counted_apart += usize::from(replayed.origins != every.origins);
    }
    assert!(
        counted_apart > 0 && unknown > 0,
        "{counted_apart} {unknown}"
    );
    Ok(())
}

const MARK: &str = "zq9mark";

#[test]
fn every_fault_of_the_given_commits_is_told_at_once_in_a_fixed_order() -> Result<(), Box<dyn Error>>
{
    use Commit::{Base, Head};
    use Fault::{BadName, NoHead, NoMergeBase, NoRepository, NotLocal, SeveralMergeBases};
    let root = scratch("review-lines-faults")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let first = commits.add(&[], &[]);
    let main = commits.add(&[first], &[]);
    let work = commits.add(&[first], &[]);
    let other = commits.add(&[], &[]);
    let cross = commits.add(&[main, work], &[]);
    let crossed = commits.add(&[work, main], &[]);
    let ids = commits.ids()?;
    let id = |place: usize| ids[place].as_str();
    let tree = hard_eng::git::tree_of(&root, id(first))?;
    let lost = "1".repeat(40);
    let upper = id(main).to_uppercase();
    let short = id(main).get(..39).ok_or("short id")?;
    for (row, base, heads, wanted) in [
        ("no head", id(main), vec![], vec![NoHead]),
        (
            "no head and no base",
            "",
            vec![],
            vec![NoHead, BadName(Base)],
        ),
        ("an empty head", id(main), vec![""], vec![BadName(Head(1))]),
        ("a branch name", "c1", vec![id(work)], vec![BadName(Base)]),
        (
            "an option",
            id(main),
            vec!["--all", id(work)],
            vec![BadName(Head(1))],
        ),
        (
            "a short id",
            id(main),
            vec![id(work), short],
            vec![BadName(Head(2))],
        ),
        ("upper case", &upper, vec![id(work)], vec![BadName(Base)]),
        ("a lost base", &lost, vec![id(work)], vec![NotLocal(Base)]),
        (
            "a lost head",
            id(main),
            vec![id(work), &lost, id(work)],
            vec![NotLocal(Head(2))],
        ),
        ("a tree", id(main), vec![&tree], vec![NotLocal(Head(1))]),
        (
            "no merge base",
            id(main),
            vec![id(work), id(other)],
            vec![NoMergeBase(Head(2))],
        ),
        (
            "two merge bases",
            id(cross),
            vec![id(crossed)],
            vec![SeveralMergeBases(Head(1))],
        ),
        (
            "one of each head",
            id(cross),
            vec![id(work), MARK, &lost, id(other), id(crossed)],
            vec![
                BadName(Head(2)),
                NotLocal(Head(3)),
                NoMergeBase(Head(4)),
                SeveralMergeBases(Head(5)),
            ],
        ),
        (
            "a bad base hides only the merge bases",
            MARK,
            vec![id(other), &lost, "", id(work)],
            vec![BadName(Base), NotLocal(Head(2)), BadName(Head(3))],
        ),
    ] {
        let faults = round_lines(&root, base, &heads);
        assert!(!format!("{faults:?}").contains(MARK), "{row}");
        assert_eq!(faults, Err(wanted), "{row}");
    }
    let absent = root.join("absent");
    let faults = round_lines(&absent, id(main), &["", id(work)]);
    assert_eq!(faults, Err(vec![NoRepository, BadName(Head(1))]));
    let faults = round_lines(&absent, "", &[]);
    assert_eq!(faults, Err(vec![NoRepository, NoHead, BadName(Base)]));
    Ok(())
}

#[test]
fn a_store_with_a_lost_object_names_the_commit_whose_change_git_cannot_show()
-> Result<(), Box<dyn Error>> {
    let root = scratch("review-lines-lost-object")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let start = commits.add(&[], &[(PLAIN, b"a", b"0\n")]);
    let main = commits.add(&[start], &[(PLAIN, b"a", b"0\n"), (PLAIN, b"b", b"0\n")]);
    let before = commits.add(&[start], &[(PLAIN, b"a", b"1\n")]);
    let first = commits.add(&[before], &[(PLAIN, b"a", b"2\n")]);
    let second = commits.add(&[first], &[(PLAIN, b"a", b"3\n")]);
    let newest = commits.add(&[second], &[(PLAIN, b"a", b"4\n")]);
    let ids = commits.ids()?;
    let id = |place: usize| ids[place].as_str();
    let heads = [id(first), id(second), id(newest)];
    let read = |heads: &[&str]| round_lines(&root, id(main), heads);
    let unread = |place| Fault::Unread(Commit::Head(place));
    assert!(read(&heads).is_ok(), "nothing is lost yet");
    for (row, object, heads, wanted) in [
        (
            "a commit before the first head",
            id(before).to_owned(),
            vec![id(start), id(first), id(newest)],
            vec![unread(2), unread(3)],
        ),
        (
            "a text of the newest head",
            format!("{}:a", id(newest)),
            heads.to_vec(),
            vec![unread(3)],
        ),
        (
            "a text of the first head",
            format!("{}:a", id(first)),
            heads.to_vec(),
            vec![unread(3)],
        ),
        (
            "the file list of the second head",
            format!("{}^{{tree}}", id(second)),
            heads.to_vec(),
            vec![unread(2)],
        ),
    ] {
        let shown = hard_eng::work::tool_command(Path::new("git"), &root)
            .args(["rev-parse", "--verify", &object])
            .output()?;
        let name = String::from_utf8(shown.stdout)?;
        let (folder, rest) = name.trim().split_at_checked(2).ok_or(row)?;
        let stored = root.join(".git/objects").join(folder).join(rest);
        let away = root.join("away");
        std::fs::rename(&stored, &away)?;
        assert_eq!(read(&heads), Err(wanted), "{row}");
        std::fs::rename(&away, &stored)?;
        assert!(read(&heads).is_ok(), "{row}: the store is whole again");
    }
    Ok(())
}

#[test]
fn a_cut_name_that_git_can_complete_is_no_name_of_a_commit() -> Result<(), Box<dyn Error>> {
    let root = scratch("review-lines-cut-name")?;
    let mut commits = Commits::new(&root, "sha256")?;
    commits.add(&[], &[]);
    let ids = commits.ids()?;
    let whole = ids[0].as_str();
    let cut = whole.get(..40).ok_or("short id")?;
    assert_eq!(hard_eng::git::resolve(&root, cut)?, whole);
    let not_local = |commit| Err(vec![Fault::NotLocal(commit)]);
    assert_eq!(round_lines(&root, cut, &[whole]), not_local(Commit::Base));
    assert_eq!(
        round_lines(&root, whole, &[cut]),
        not_local(Commit::Head(1))
    );
    Ok(())
}

const LINK: &str = "120000";
const OLD: &[u8] = b"one\ntwo\nthree\n";

type Side = Option<(&'static str, &'static [u8])>;

/// One row: the name, the file on the base, at the first and at the newest read head, and what the reader must say.
struct Row {
    name: &'static [u8],
    sides: [Side; 3],
    state: FileState,
    unknown: bool,
}

fn row(name: &'static [u8], sides: [Side; 3], state: FileState) -> Row {
    Row {
        name,
        sides,
        state,
        unknown: false,
    }
}

fn unknown(name: &'static [u8], sides: [Side; 3]) -> Row {
    Row {
        unknown: true,
        ..row(name, sides, changed(&[], &[]))
    }
}

fn rows() -> Vec<Row> {
    let text = |bytes: &'static [u8]| Some((PLAIN, bytes));
    let link = |bytes: &'static [u8]| Some((LINK, bytes));
    let old = text(OLD);
    let edited = text(b"one\n2\nthree\n");
    let twice = text(b"one\n2\n3\n");
    let not_text = text(b"one\n\xff\n");
    let null = text(b"one\n\0\n");
    vec![
        row(b"added", [None, edited, twice], changed(&[1, 2, 3], &[3])),
        row(
            b"added-later",
            [None, None, old],
            changed(&[1, 2, 3], &[1, 2, 3]),
        ),
        row(b"deleted", [old, None, None], changed(&[], &[])),
        row(b"deleted-later", [old, edited, None], changed(&[], &[])),
        row(b"renamed-from", [old, edited, None], changed(&[], &[])),
        row(
            b"renamed-to",
            [None, None, edited],
            changed(&[1, 2, 3], &[1, 2, 3]),
        ),
        row(
            b"mode",
            [old, old, Some(("100755", OLD))],
            changed(&[], &[]),
        ),
        row(
            b"mode-and-back",
            [old, edited, Some(("100755", OLD))],
            changed(&[], &[2]),
        ),
        row(
            b"line-ends",
            [
                old,
                text(b"one\r\n2\r\nthree\r\n"),
                text(b"one\r\n2\r\n3\r\n"),
            ],
            changed(&[2, 3], &[3]),
        ),
        row(b"left", [old, edited, old], FileState::Left),
        row(b"left-added", [None, old, None], FileState::Left),
        row(b"left-link", [None, link(b"x"), None], FileState::Left),
        row(b"left-deleted", [old, None, old], FileState::Left),
        row(
            b"was-a-link",
            [old, link(b"x"), edited],
            changed(&[2], &[1, 2, 3]),
        ),
        row(b"odd: \xff%.rs", [old, old, edited], changed(&[2], &[2])),
        row(b"odd-left: \xff%.rs", [old, edited, old], FileState::Left),
        unknown(b"link", [None, link(b"x"), link(b"x")]),
        unknown(b"module", [None, None, Some(("160000", &[b'1'; 40]))]),
        unknown(b"not-text", [old, old, not_text]),
        unknown(b"null", [old, null, null]),
        unknown(b"was-not-text", [old, not_text, edited]),
        unknown(b"had-a-null", [old, null, edited]),
        unknown(b"was-not-text-and-cut", [old, not_text, text(b"one\n")]),
        row(
            b"was-a-module",
            [old, Some(("160000", &[b'1'; 40])), edited],
            changed(&[2], &[1, 2, 3]),
        ),
    ]
}

/// The newest read head stands on another base; Git replays the change of the first read head there.
fn rows_after_a_rebase() -> Vec<Row> {
    let text = |bytes: &'static [u8]| Some((PLAIN, bytes));
    let link = |bytes: &'static [u8]| Some((LINK, bytes));
    let old = text(OLD);
    let edited = text(b"one\n2\nthree\n");
    let not_text = text(b"one\n\xff\n");
    vec![
        row(b"deleted", [old, None, None], changed(&[], &[])),
        row(b"deleted-later", [old, edited, None], changed(&[], &[])),
        row(
            b"was-deleted",
            [old, None, edited],
            changed(&[2], &[1, 2, 3]),
        ),
        row(b"left", [old, edited, old], FileState::Left),
        row(b"left-added", [None, old, None], FileState::Left),
        row(b"left-deleted", [old, None, old], FileState::Left),
        row(
            b"was-a-link",
            [old, link(b"x"), edited],
            changed(&[2], &[1, 2, 3]),
        ),
        unknown(b"was-not-text", [old, not_text, edited]),
        unknown(b"was-not-text-and-cut", [old, not_text, text(b"one\n")]),
        unknown(b"link", [None, link(b"x"), link(b"x")]),
        unknown(b"not-text", [old, old, not_text]),
    ]
}

fn plain(name: &[u8]) -> String {
    let text = name.escape_ascii().to_string();
    text.replace('%', "%25")
        .replace(':', "%3A")
        .replace("\\xff", "%FF")
}

/// The base commit and the two read heads that hold the rows; a moved base stands between the heads.
fn row_commits(
    root: &std::path::Path,
    rows: &[Row],
    moved: bool,
) -> Result<[String; 3], Box<dyn Error>> {
    let mut commits = Commits::new(root, "sha1")?;
    let mut add = |parents: &[usize], side: usize, same: &'static [u8]| {
        let files = rows.iter().filter_map(|row| {
            let (mode, bytes) = row.sides[side]?;
            Some((mode, row.name, bytes))
        });
        let same: File = (PLAIN, b"same", same);
        commits.add(parents, &files.chain([same]).collect::<Vec<_>>())
    };
    let old = add(&[], 0, OLD);
    let first = add(&[old], 1, OLD);
    let (base, newest) = if moved {
        let base = add(&[old], 0, b"moved\n");
        (base, add(&[base], 2, b"moved\n"))
    } else {
        (old, add(&[first], 2, OLD))
    };
    let ids = commits.ids()?;
    Ok([base, first, newest].map(|place| ids[place].clone()))
}

#[test]
fn each_kind_of_file_has_its_state_and_a_file_without_lines_is_named_as_unknown()
-> Result<(), Box<dyn Error>> {
    for (rows, moved, counts) in [
        (rows(), false, (24, 7)),
        (rows_after_a_rebase(), true, (11, 4)),
    ] {
        let root = scratch(&format!("review-lines-files-{moved}"))?;
        let [base, first, newest] = row_commits(&root, &rows, moved)?;
        let found = round_lines(&root, &base, &[&first, &newest])
            .map_err(|faults| format!("{faults:?}"))?;
        assert_eq!(found.rebased, moved);
        assert!(!found.origin_unknown);
        let states = rows.iter().map(|row| (plain(row.name), row.state.clone()));
        assert_eq!(&found.files, &states.collect());
        let unknown = rows.iter().filter(|row| row.unknown);
        assert_eq!(found.unknown, unknown.map(|row| plain(row.name)).collect());
        assert_eq!((found.files.len(), found.unknown.len()), counts);
        let mut history = History::default();
        for _ in 0..2 {
            history.add(Entry::Read(Reply::new(vec![])))?;
        }
        let files = found.files.clone();
        assert_eq!(
            decide(&Loop { history, files })?.origins,
            Origins::default()
        );
    }
    Ok(())
}

fn finding(file: &str, line: u32, kind: Kind) -> Result<Finding, Box<dyn Error>> {
    let place = Place::new(file.into(), NonZeroU32::new(line))?;
    let [claim, trigger, remedy] = ["c", "t", "r"].map(String::from);
    Ok(Finding::new(
        None,
        place,
        vec![],
        kind,
        claim,
        trigger,
        remedy,
    )?)
}

#[test]
fn no_class_of_a_line_gives_a_finding_a_heavier_step_than_repair() -> Result<(), Box<dyn Error>> {
    let weight = |step: Step| match step {
        Step::Clean => 0,
        Step::Repair => 1,
        Step::ChangeApproach { .. } => 2,
    };
    let of = |class| Origins {
        repair: usize::from(class == Class::Repair),
        first_change: usize::from(class == Class::FirstChange),
        base: usize::from(class == Class::Base),
        no_place: 0,
    };
    let mut weights = BTreeSet::new();
    for kind in [Kind::MustFix, Kind::WorthFixing] {
        for before in [None, Some(Kind::MustFix), Some(Kind::WorthFixing)] {
            let row = format!("{kind:?} after {before:?}");
            let decided = |branch: &[u32], repair: &[u32]| -> Result<_, Box<dyn Error>> {
                let mut history = History::default();
                let earlier = before.map(|kind| finding("a", 1, kind)).transpose()?;
                history.add(Entry::Read(Reply::new(earlier.into_iter().collect())))?;
                history.add(Entry::Read(Reply::new(vec![finding("a", 2, kind)?])))?;
                let files = BTreeMap::from([("a".to_string(), changed(branch, repair))]);
                let decision = decide(&Loop { history, files })?;
                Ok((weight(decision.step), decision.origins))
            };
            let (heaviest, origins) = decided(&[2], &[2])?;
            let blocks = kind == Kind::MustFix;
            let told = |class| {
                if blocks {
                    of(class)
                } else {
                    Origins::default()
                }
            };
            assert_eq!(origins, told(Class::Repair), "{row}");
            for (branch, repair, class) in [
                (&[][..], &[2][..], Class::Repair),
                (&[2], &[1], Class::FirstChange),
                (&[2], &[], Class::FirstChange),
                (&[1], &[1], Class::Base),
                (&[], &[], Class::Base),
            ] {
                assert_eq!(
                    decided(branch, repair)?,
                    (heaviest, told(class)),
                    "{row}: {class:?}"
                );
            }
            weights.insert(heaviest);
        }
    }
    assert_eq!(weights, BTreeSet::from([0, 1, 2]));
    Ok(())
}

/// Whether the lines stand in the text in this order.
fn stand_in(lines: &[char], text: &str) -> bool {
    let mut text = text.chars();
    lines.iter().all(|line| text.any(|other| other == *line))
}

#[test]
fn after_a_rebase_each_line_is_a_repair_or_stands_on_the_base() -> Result<(), Box<dyn Error>> {
    let short = ["", "a", "b", "ab", "ba", "aba"];
    let mut histories = vec![];
    for moved in short {
        for first in short {
            for newest in short {
                histories.push((format!("f{}", histories.len()), [moved, first, newest]));
            }
        }
    }
    assert_eq!(histories.len(), 216);
    let root = scratch("review-lines-property")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let mut add = |parents: &[usize], side: Option<usize>| {
        let texts: Vec<String> = histories
            .iter()
            .map(|(_, texts)| side.map_or("a", |side| texts[side]))
            .map(|text| text.chars().map(|line| format!("{line}\n")).collect())
            .collect();
        let files = histories.iter().zip(&texts);
        let files = files.map(|((name, _), text)| (PLAIN, name.as_bytes(), text.as_bytes()));
        commits.add(parents, &files.collect::<Vec<_>>())
    };
    let old = add(&[], None);
    let base = add(&[old], Some(0));
    let first = add(&[old], Some(1));
    let rebased = add(&[base], Some(2));
    let joined = add(&[first, base], Some(2));
    let ids = commits.ids()?;
    let read = |newest: usize| {
        round_lines(&root, &ids[base], &[&ids[first], &ids[newest]])
            .map_err(|faults| format!("{faults:?}"))
    };
    let found = read(rebased)?;
    assert!(found.rebased);
    assert!(found.origin_unknown);
    assert_eq!(read(joined)?, found);
    for (name, [moved, first, newest]) in &histories {
        let row = format!("{moved:?}, {first:?}, {newest:?}");
        let lines = match found.files.get(name) {
            Some(FileState::Changed(lines)) if moved != newest => lines,
            Some(FileState::Left) if moved == newest && *first != "a" => continue,
            None if moved == newest && *first == "a" => continue,
            state => return Err(format!("{row}: {state:?}").into()),
        };
        assert_eq!(lines.repair, lines.branch, "{row}");
        let kept: Vec<char> = (1..)
            .zip(newest.chars())
            .filter(|(number, _)| set(&[*number]).is_disjoint(&lines.repair))
            .map(|(_, line)| line)
            .collect();
        assert_eq!(kept.len() + lines.repair.len(), newest.len(), "{row}");
        assert!(stand_in(&kept, moved), "{row}: {lines:?}");
    }
    Ok(())
}

#[test]
fn a_file_that_only_the_base_changed_starts_no_read_of_its_text() -> Result<(), Box<dyn Error>> {
    if let Ok(given) = std::env::var("LINES_COMMITS") {
        let root = std::env::var_os("LINES_ROOT").ok_or("no root")?;
        let ids: Vec<&str> = given.split(' ').collect();
        let (base, heads) = ids.split_first().ok_or("no base")?;
        let found = round_lines(std::path::Path::new(&root), base, heads);
        let files = found.map_err(|faults| format!("{faults:?}"))?.files.len();
        assert_eq!(files, 3);
        return Ok(());
    }
    let dir = scratch("review-lines-starts")?;
    let root = dir.join("repo");
    let mut commits = Commits::new(&root, "sha1")?;
    let names: Vec<String> = (0..30).map(|place| format!("base{place}")).collect();
    let mut add = |parents: &[usize], ours: [&'static [u8]; 3], theirs: &'static [u8]| {
        let others = names.iter().map(|name| (PLAIN, name.as_bytes(), theirs));
        let ours = [
            (PLAIN, &b"a"[..], ours[0]),
            (PLAIN, &b"b"[..], ours[1]),
            (PLAIN, &b"cut"[..], ours[2]),
        ];
        commits.add(parents, &others.chain(ours).collect::<Vec<_>>())
    };
    let old = add(&[], [OLD, OLD, OLD], OLD);
    let base = add(&[old], [OLD, OLD, OLD], b"moved\n");
    let first = add(&[old], [b"1\n", b"1\n", b"1\n"], OLD);
    let second = add(&[first], [b"2\n", b"1\n", b"1\n"], OLD);
    let newest = add(&[base], [b"2\n", b"3\n", b"one\n"], b"moved\n");
    let ids = commits.ids()?;
    for (heads, fixed, blobs) in [
        (vec![newest], 5, 6),
        (vec![first, second], 9, 8),
        (vec![first, newest], 12, 12),
        (vec![first, second, newest], 15, 12),
    ] {
        let rounds = heads.len();
        let given: Vec<&str> = [base]
            .iter()
            .chain(&heads)
            .map(|place| ids[*place].as_str())
            .collect();
        let starts = git_starts(
            "a_file_that_only_the_base_changed_starts_no_read_of_its_text",
            &dir,
            &[
                ("LINES_ROOT", &hard_eng::git::shown(&root)),
                ("LINES_COMMITS", &given.join(" ")),
            ],
        )?;
        let read = starts
            .iter()
            .filter(|start| start.contains(" cat-file blob "));
        assert_eq!(read.count(), blobs, "{rounds} rounds");
        assert_eq!(starts.len(), fixed + blobs, "{rounds} rounds: {starts:#?}");
        std::fs::remove_file(dir.join("starts"))?;
    }
    Ok(())
}

fn again_of(file: &str, line: u32, number: u32) -> Result<Finding, Box<dyn Error>> {
    Ok(finding(file, line, Kind::MustFix)?.with_again_of(NonZeroU32::new(number)))
}

fn step_of(rounds: Vec<Vec<Finding>>) -> Result<Step, Box<dyn Error>> {
    let mut history = History::default();
    for round in rounds {
        history.add(Entry::Read(Reply::new(round)))?;
    }
    let files = ["a.ts", "b.ts"].map(|file| (file.to_string(), changed(&[3, 5], &[3, 5])));
    let files = BTreeMap::from(files);
    Ok(decide(&Loop { history, files })?.step)
}

#[test]
fn a_repaired_point_that_fails_again_in_another_file_changes_the_approach()
-> Result<(), Box<dyn Error>> {
    let first = || finding("a.ts", 3, Kind::MustFix);
    let came_back = step_of(vec![vec![first()?], vec![again_of("b.ts", 5, 1)?]])?;
    let files = BTreeSet::from(["a.ts".to_string(), "b.ts".to_string()]);
    assert_eq!(came_back, Step::ChangeApproach { files });
    let new_fault = step_of(vec![
        vec![first()?],
        vec![finding("b.ts", 5, Kind::MustFix)?],
    ])?;
    assert_eq!(new_fault, Step::Repair);
    Ok(())
}

#[test]
fn again_of_names_a_repaired_point_only() -> Result<(), Box<dyn Error>> {
    use hard_eng::review::Fault as Refused;
    let one = NonZeroU32::MIN;
    let refused = |round: Vec<Finding>| -> Result<Result<(), Refused>, Box<dyn Error>> {
        let mut history = History::default();
        history.add(Entry::Read(Reply::new(vec![finding(
            "a.ts",
            3,
            Kind::MustFix,
        )?])))?;
        Ok(history.add(Entry::Read(Reply::new(round))))
    };
    let nine = NonZeroU32::new(9).ok_or("nine")?;
    assert_eq!(
        refused(vec![again_of("b.ts", 5, 9)?])?,
        Err(Refused::UnknownPoint(nine))
    );
    let still_open = finding("a.ts", 3, Kind::MustFix)?;
    let still_open = Finding::new(
        Some(one),
        still_open.place().clone(),
        vec![],
        Kind::MustFix,
        "c".into(),
        "t".into(),
        "r".into(),
    )?;
    assert_eq!(
        refused(vec![still_open.clone(), again_of("b.ts", 5, 1)?])?,
        Err(Refused::AgainOfOpenPoint(one))
    );
    assert_eq!(
        refused(vec![still_open.with_again_of(Some(one))])?,
        Err(Refused::PointAndAgainOf(one))
    );
    let mut history = History::default();
    history.add(Entry::Read(Reply::new(vec![finding(
        "a.ts",
        3,
        Kind::MustFix,
    )?])))?;
    history.add(Entry::Declined(hard_eng::review::Decline::new(
        one,
        "no".into(),
    )?))?;
    assert_eq!(
        history.add(Entry::Read(Reply::new(vec![again_of("b.ts", 5, 1)?]))),
        Err(Refused::DeclinedPoint(one))
    );
    assert_eq!(refused(vec![again_of("b.ts", 5, 1)?])?, Ok(()));
    let mut history = History::default();
    history.add(Entry::Read(Reply::new(vec![finding(
        "a.ts",
        3,
        Kind::WorthFixing,
    )?])))?;
    assert_eq!(
        history.add(Entry::Read(Reply::new(vec![again_of("b.ts", 5, 1)?]))),
        Err(Refused::AgainOfNoMustFix(one))
    );
    Ok(())
}

#[test]
fn a_finding_without_again_of_is_stored_as_before() -> Result<(), Box<dyn Error>> {
    let plain = serde_json::to_string(&finding("a.ts", 3, Kind::MustFix)?)?;
    assert!(!plain.contains("again_of"), "{plain}");
    let again = serde_json::to_string(&again_of("a.ts", 3, 1)?)?;
    assert!(again.contains("\"again_of\":1"), "{again}");
    Ok(())
}
