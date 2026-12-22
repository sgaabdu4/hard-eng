mod commits;
mod scratch;

use commits::{Commits, File};
use hard_eng::review::{
    Changed, Entry, FileState, Finding, History, Kind, Loop, Origins, Place, Reply, decide,
};
use hard_eng::review_lines::{Commit, Fault, round_lines};
use scratch::scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::num::NonZeroU32;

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
    /// The class in words: a repair needs a second read round, and a line as on the base is base.
    fn class(self, rounds: usize) -> Class {
        match (self, rounds) {
            (Story::Unchanged | Story::OnTheBase | Story::AfterFThenBack, _) => Class::Base,
            (Story::BeforeF, _) => Class::FirstChange,
            (Story::BeforeAndAfterF | Story::BeforeFThenBack, 1) => Class::FirstChange,
            (Story::AfterF, 1) | (Story::BeforeFThenBack, _) => Class::Base,
            (Story::AfterF | Story::BeforeAndAfterF, _) => Class::Repair,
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

    fn classes(&self, rounds: usize, rebased: bool) -> Vec<Class> {
        let above = (rebased && self.pushed_down).then_some(Class::Base);
        let lines = self.lines.iter().map(|story| story.class(rounds));
        above.into_iter().chain(lines).collect()
    }

    fn state(&self, rounds: usize, rebased: bool) -> Option<FileState> {
        let classes = self.classes(rounds, rebased);
        let of = |wanted: &[Class]| -> Vec<u32> {
            (1..)
                .zip(&classes)
                .filter(|(_, class)| wanted.contains(class))
                .map(|(number, _)| number)
                .collect()
        };
        let branch = of(&[Class::FirstChange, Class::Repair]);
        let written = |head| {
            self.lines
                .iter()
                .any(|story| story.written(head, rounds).is_some())
        };
        if !branch.is_empty() {
            Some(changed(&branch, &of(&[Class::Repair])))
        } else if (1..rounds).any(written) {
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
