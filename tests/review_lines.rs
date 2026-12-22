mod commits;
mod scratch;

use commits::{Commits, File, git_starts};
use hard_eng::review::{
    Changed, Entry, FileState, Finding, History, Kind, Loop, Origins, Place, Reply, decide,
};
use hard_eng::review_lines::{Commit, Fault, round_lines};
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
}

const STORIES: [Story; 7] = [
    Story::Unchanged,
    Story::BeforeF,
    Story::AfterF,
    Story::BeforeAndAfterF,
    Story::AfterFThenBack,
    Story::BeforeFThenBack,
    Story::OnTheBase,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    FirstChange,
    Repair,
    Base,
}

impl Story {
    /// The class in words: a repair needs a second read round, and it can put a line back as on the base.
    fn class(self, rounds: usize, rebased: bool) -> Class {
        match (self, rounds) {
            (Story::Unchanged | Story::OnTheBase | Story::AfterFThenBack, _) => Class::Base,
            (Story::BeforeF, _) => Class::FirstChange,
            (Story::BeforeAndAfterF | Story::BeforeFThenBack, 1) => Class::FirstChange,
            (Story::AfterF, 1) => Class::Base,
            (Story::BeforeFThenBack, _) if rebased => Class::Base,
            (Story::AfterF | Story::BeforeAndAfterF | Story::BeforeFThenBack, _) => Class::Repair,
        }
    }

    /// The word that the branch wrote on the line, or none while the line is as on the base.
    fn written(self, head: usize, rounds: usize) -> Option<&'static str> {
        let newest = head == rounds;
        match self {
            Story::Unchanged | Story::OnTheBase => None,
            Story::BeforeF => Some("first"),
            Story::AfterF => (head > 1).then_some("second"),
            Story::BeforeAndAfterF if head > 1 && newest => Some("second"),
            Story::BeforeAndAfterF => Some("first"),
            Story::AfterFThenBack => (head > 1 && !newest).then_some("second"),
            Story::BeforeFThenBack => (head == 1 || !newest).then_some("first"),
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
            let written = head.and_then(|(head, rounds)| story.written(head, rounds));
            let word = match written {
                Some(word) => word,
                None if moved && *story == Story::OnTheBase => "moved",
                None => "old",
            };
            text.push_str(&format!("{word} text of line {place}\n"));
        }
        text
    }

    fn written(&self, head: usize, rounds: usize) -> bool {
        let mut lines = self.lines.iter();
        lines.any(|story| story.written(head, rounds).is_some())
    }

    /// A file that is as on the base has left the change, so each line of it is base.
    fn classes(&self, rounds: usize, rebased: bool) -> Vec<Class> {
        let above = (rebased && self.pushed_down).then_some(Class::Base);
        let lines = self.lines.iter().map(|story| {
            if self.written(rounds, rounds) {
                story.class(rounds, rebased)
            } else {
                Class::Base
            }
        });
        above.into_iter().chain(lines).collect()
    }

    fn state(&self, rounds: usize, rebased: bool) -> Option<FileState> {
        let first = if rebased && self.pushed_down { 2 } else { 1 };
        let branch: Vec<u32> = (first..)
            .zip(&self.lines)
            .filter(|(_, story)| story.written(rounds, rounds).is_some())
            .map(|(number, _)| number)
            .collect();
        let repair: Vec<u32> = (1..)
            .zip(self.classes(rounds, rebased))
            .filter(|(_, class)| *class == Class::Repair)
            .map(|(number, _)| number)
            .collect();
        if self.written(rounds, rounds) {
            Some(changed(&branch, &repair))
        } else if (1..rounds).any(|head| self.written(head, rounds)) {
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
    rebased: bool,
) -> Result<Reply, Box<dyn Error>> {
    let mut findings = vec![];
    for case in cases {
        for (number, _) in (1..).zip(case.classes(rounds, rebased)) {
            findings.push(Finding::new(
                None,
                Place::new(case.name.clone(), NonZeroU32::new(number))?,
                vec![],
                Kind::MustFix,
                "c".into(),
                "t".into(),
                "r".into(),
            )?);
        }
    }
    Ok(Reply::new(findings))
}

/// Every pair of stories, each in its own file, read by this number of rounds; then one finding on each line.
fn each_line_has_the_class_of_its_story(rounds: usize) -> Result<(), Box<dyn Error>> {
    let cases = cases();
    assert_eq!(cases.len(), 49);
    for (rebased, format) in [(false, "sha1"), (true, "sha256")] {
        let root = scratch(&format!("review-lines-{rounds}-{rebased}"))?;
        let mut commits = Commits::new(&root, format)?;
        let old = commit(&mut commits, &[], &cases, |case| case.text(false, None));
        let base = commit(&mut commits, &[old], &cases, |case| case.text(true, None));
        let mut heads = vec![];
        for head in 1..=rounds {
            let moved = rebased && head == rounds;
            let below = match heads.last() {
                Some(last) if !moved => *last,
                _ if moved => base,
                _ => old,
            };
            heads.push(commit(&mut commits, &[below], &cases, |case| {
                case.text(moved, Some((head, rounds)))
            }));
        }
        let ids = commits.ids()?;
        let heads: Vec<&str> = heads.iter().map(|head| ids[*head].as_str()).collect();
        let found =
            round_lines(&root, &ids[base], &heads).map_err(|faults| format!("{faults:?}"))?;
        let mut wanted = BTreeMap::new();
        let mut counts = Origins::default();
        for case in &cases {
            if let Some(state) = case.state(rounds, rebased) {
                wanted.insert(case.name.clone(), state);
            }
            for class in case.classes(rounds, rebased) {
                match class {
                    Class::FirstChange => counts.first_change += 1,
                    Class::Repair => counts.repair += 1,
                    Class::Base => counts.base += 1,
                }
            }
        }
        assert_eq!(found.files(), &wanted, "{rounds} rounds, rebased {rebased}");
        assert!(found.unknown().is_empty());
        assert_eq!(found.rebased(), rebased && rounds > 1, "{rounds} rounds");
        let mut history = History::default();
        for _ in 1..rounds {
            history.add(Entry::Read(Reply::new(vec![])))?;
        }
        history.add(Entry::Read(must_fix_on_each_line(&cases, rounds, rebased)?))?;
        let files = found.files().clone();
        let decision = decide(&Loop { history, files })?;
        assert_eq!(
            decision.origins, counts,
            "{rounds} rounds, rebased {rebased}"
        );
    }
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
    assert_eq!(found.files(), &wanted);
    Ok(())
}

/// The file on the first base, the file on the moved base, each read head with a yes when it stands on the moved base.
type SmallHistory = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, bool)],
    &'static str,
    bool,
);

/// Each letter of the text is a line, and each letter of the classes is `R` repair, `F` first change or `b` base.
const SMALL_HISTORIES: [SmallHistory; 11] = [
    (
        "an equal line below",
        "aa",
        "aa",
        &[("aba", false), ("abaa", false)],
        "bFFR",
        false,
    ),
    (
        "an equal line above",
        "a",
        "a",
        &[("xa", false), ("axa", false)],
        "RFF",
        false,
    ),
    (
        "put back",
        "abcd",
        "abcd",
        &[("aXcD", false), ("abcD", false)],
        "bRbF",
        false,
    ),
    (
        "put back where the branch only deletes",
        "abc",
        "abc",
        &[("Xbc", false), ("ac", false)],
        "Rb",
        false,
    ),
    (
        "limit: an equal line below, rebased",
        "aa",
        "taa",
        &[("aba", false), ("tabaa", true)],
        "bbFFb",
        true,
    ),
    (
        "limit: an equal line above, rebased",
        "pqra",
        "tpqra",
        &[("pqrxa", false), ("tpqraxa", true)],
        "bbbbbFF",
        true,
    ),
    (
        "limit: put back, rebased",
        "abcd",
        "tabcd",
        &[("aXcD", false), ("tabcD", true)],
        "bbbbF",
        true,
    ),
    (
        "limit: put back where the branch only deletes, rebased",
        "abc",
        "tabc",
        &[("Xbc", false), ("tac", true)],
        "bbb",
        true,
    ),
    (
        "the base adds an equal line, rebased",
        "abcdef",
        "}abcdef",
        &[("abcde}f", false), ("}abcde}}f", true)],
        "bbbbbbFRb",
        true,
    ),
    (
        "only the middle head stands on the moved base",
        "abcd",
        "tabcd",
        &[("aXcD", false), ("taXcD", true), ("abcD", false)],
        "bRbF",
        false,
    ),
    (
        "one read round on the moved base",
        "abc",
        "tabc",
        &[("taXc", true)],
        "bbFb",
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
    for (_, old, moved, heads, _, _) in SMALL_HISTORIES {
        let first = add(&[], old);
        let base = add(&[first], moved);
        let heads = heads.iter().map(|(text, on_moved)| {
            let below = if *on_moved { base } else { first };
            add(&[below], text)
        });
        places.push((base, heads.collect::<Vec<_>>()));
    }
    let ids = commits.ids()?;
    let mut found = vec![];
    let mut wanted = vec![];
    for ((base, heads), (row, _, _, texts, classes, rebased)) in places.iter().zip(SMALL_HISTORIES)
    {
        let heads: Vec<&str> = heads.iter().map(|head| ids[*head].as_str()).collect();
        let read =
            round_lines(&root, &ids[*base], &heads).map_err(|faults| format!("{faults:?}"))?;
        let Some(FileState::Changed(lines)) = read.files().get("a") else {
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
        found.push((row, letters, read.rebased()));
        wanted.push((row, classes.to_owned(), rebased));
    }
    assert_eq!(found, wanted);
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

/// The next fault in the list; a new fault does not compile here before it has its own row.
fn sentence_and_next(fault: Fault) -> (&'static str, Option<Fault>) {
    let head = Commit::Head(2);
    match fault {
        Fault::NoRepository => (
            "git cannot read a repository in this folder",
            Some(Fault::NoHead),
        ),
        Fault::NoHead => ("no read head is given", Some(Fault::BadName(Commit::Base))),
        Fault::BadName(_) => (
            "the base commit is not named by 40 or 64 lower-case hex digits",
            Some(Fault::NotLocal(head)),
        ),
        Fault::NotLocal(_) => (
            "the local store gives no commit for read head 2",
            Some(Fault::NoMergeBase(head)),
        ),
        Fault::NoMergeBase(_) => (
            "read head 2 and the base commit share no commit",
            Some(Fault::SeveralMergeBases(head)),
        ),
        Fault::SeveralMergeBases(_) => (
            "read head 2 and the base commit have more than one merge base",
            Some(Fault::Unread(head)),
        ),
        Fault::Unread(_) => ("git cannot show the change of read head 2", None),
    }
}

#[test]
fn each_fault_prints_one_plain_sentence() {
    let mut next = Some(Fault::NoRepository);
    let mut rows = 0;
    while let Some(fault) = next {
        let (sentence, after) = sentence_and_next(fault);
        assert_eq!(fault.to_string(), sentence);
        next = after;
        rows += 1;
    }
    assert_eq!(rows, 7);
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
    ]
}

fn plain(name: &[u8]) -> String {
    let text = name.escape_ascii().to_string();
    text.replace('%', "%25")
        .replace(':', "%3A")
        .replace("\\xff", "%FF")
}

/// The base and the two read heads that hold the rows, in this order.
fn row_commits(root: &std::path::Path, rows: &[Row]) -> Result<Vec<String>, Box<dyn Error>> {
    let mut commits = Commits::new(root, "sha1")?;
    let mut below = vec![];
    for side in 0..3 {
        let files = rows.iter().filter_map(|row| {
            let (mode, bytes) = row.sides[side]?;
            Some((mode, row.name, bytes))
        });
        let same: File = (PLAIN, b"same", OLD);
        below = vec![commits.add(&below, &files.chain([same]).collect::<Vec<_>>())];
    }
    commits.ids()
}

#[test]
fn each_kind_of_file_has_its_state_and_a_file_without_lines_is_named_as_unknown()
-> Result<(), Box<dyn Error>> {
    let root = scratch("review-lines-files")?;
    let rows = rows();
    let ids = row_commits(&root, &rows)?;
    let found =
        round_lines(&root, &ids[0], &[&ids[1], &ids[2]]).map_err(|faults| format!("{faults:?}"))?;
    let states = rows.iter().map(|row| (plain(row.name), row.state.clone()));
    assert_eq!(found.files(), &states.collect());
    let unknown = rows.iter().filter(|row| row.unknown);
    assert_eq!(
        found.unknown(),
        &unknown.map(|row| plain(row.name)).collect()
    );
    assert_eq!((found.files().len(), found.unknown().len()), (23, 7));
    let mut history = History::default();
    for _ in 0..2 {
        history.add(Entry::Read(Reply::new(vec![])))?;
    }
    let files = found.files().clone();
    assert_eq!(
        decide(&Loop { history, files })?.origins,
        Origins::default()
    );
    Ok(())
}

#[test]
fn a_file_that_only_the_base_changed_starts_no_read_of_its_text() -> Result<(), Box<dyn Error>> {
    if let Ok(given) = std::env::var("LINES_COMMITS") {
        let root = std::env::var_os("LINES_ROOT").ok_or("no root")?;
        let ids: Vec<&str> = given.split(' ').collect();
        let (base, heads) = ids.split_first().ok_or("no base")?;
        let found = round_lines(std::path::Path::new(&root), base, heads);
        let files = found.map_err(|faults| format!("{faults:?}"))?.files().len();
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
    for (heads, blobs) in [
        (vec![newest], 6),
        (vec![first, newest], 10),
        (vec![first, second, newest], 10),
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
        let fixed = if rounds == 1 { 5 } else { 3 + 3 * rounds };
        assert_eq!(starts.len(), fixed + blobs, "{rounds} rounds: {starts:#?}");
        std::fs::remove_file(dir.join("starts"))?;
    }
    Ok(())
}
