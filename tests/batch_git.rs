mod commits;
mod own;
mod program_file;
mod scratch;
mod sealed;

use commits::{Commits, File, child, git_starts};
use hard_eng::batch::{
    Answer, Aside, Branch, Cause, Checked, Join, Joined, Move, Possible, Proved, With,
};
use hard_eng::batch_git::{Batch, Commit, Fault, Ready};
use hard_eng::git::{shown, tree_of};
use hard_eng::work::TempFolder;
use program_file::program_file;
use sealed::own_git;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;
type Files = BTreeMap<String, String>;
/// A member, its paths in conflict, the members that wrote them, and whether the base wrote one.
type Out = (usize, Vec<String>, Vec<usize>, bool);

const PLAIN: &str = "100644";

fn files(list: &[(&str, &str)]) -> Files {
    list.iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect()
}

fn changed(from: &Files, list: &[(&str, &str)]) -> Files {
    let mut all = from.clone();
    all.extend(files(list));
    all
}

/// Nine lines; each given one has its own word.
fn nine(words: &[(usize, &str)]) -> String {
    let word = |line: usize| {
        let own = words.iter().find(|(place, _)| *place == line);
        own.map_or(line.to_string(), |(_, word)| (*word).to_owned())
    };
    (1..=9).map(|line| word(line) + "\n").collect()
}

fn commit(commits: &mut Commits, parents: &[usize], files: &Files) -> usize {
    let list: Vec<File> = files
        .iter()
        .map(|(path, text)| (PLAIN, path.as_bytes(), text.as_bytes()))
        .collect();
    commits.add(parents, &list)
}

fn ready<'a>(name: &'a str, head: &'a str) -> Ready<'a> {
    Ready {
        name,
        head,
        passed_alone: true,
    }
}

/// Notes a wrong row, so that one run shows each wrong row of a table.
fn note<T: PartialEq + std::fmt::Debug>(wrong: &mut Vec<String>, row: &str, found: T, wanted: T) {
    if found != wanted {
        wrong.push(format!("{row}: {found:?}, not {wanted:?}"));
    }
}

fn faults(list: &[Fault]) -> String {
    list.iter().map(|one| format!("{one}. ")).collect()
}

fn read(root: &Path, base: &str, members: &[Ready]) -> Result<Batch, Box<dyn Error>> {
    Batch::read(root, base, members).map_err(|found| faults(&found).into())
}

fn aside(name: &str, head: &str, paths: &[&str], with: With) -> Aside {
    Aside {
        member: Branch {
            name: name.into(),
            head: head.into(),
        },
        cause: Cause::Paths(paths.iter().map(|path| (*path).into()).collect()),
        with,
    }
}

fn one_of(members: &[&str], base: bool) -> Result<With, Box<dyn Error>> {
    let names = members.iter().map(|name| (*name).into()).collect();
    Ok(With::OneOf(
        Possible::new(names, base).ok_or("no possible cause")?,
    ))
}

fn review(base: &str, tree: &str, kept: &[Ready], aside: Vec<Aside>) -> Answer {
    Answer::Review {
        base: base.into(),
        tree: tree.into(),
        kept: kept
            .iter()
            .map(|one| Branch {
                name: one.name.into(),
                head: one.head.into(),
            })
            .collect(),
        aside,
    }
}

fn check(base: &str, tree: &str) -> Answer {
    Answer::Check {
        base: base.into(),
        tree: tree.into(),
    }
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, Box<dyn Error>> {
    let done = own_git(root).args(args).output()?;
    assert!(done.status.success(), "{args:?} {done:?}");
    Ok(done.stdout)
}

#[test]
fn a_member_has_the_tree_and_the_paths_of_its_own_base_and_the_base_move_has_its_paths() -> Tested {
    if !sealed(
        "a_member_has_the_tree_and_the_paths_of_its_own_base_and_the_base_move_has_its_paths",
    )? {
        return Ok(());
    }
    for format in ["sha1", "sha256"] {
        let root = scratch(&format!("batch-git-read-{format}"))?;
        let mut commits = Commits::new(&root, format)?;
        let old: [File; 4] = [
            (PLAIN, b"cut.ts", b"cut\n"),
            (PLAIN, b"kept.ts", b"kept\n"),
            (PLAIN, b"old.ts", b"one\ntwo\nthree\n"),
            (PLAIN, b"text.ts", b"text\n"),
        ];
        let first = commits.add(&[], &old);
        let base = commits.add(
            &[first],
            &[&old[..], &[(PLAIN, b"100%.ts", b"new\n")]].concat(),
        );
        let member: [File; 5] = [
            old[1],
            (PLAIN, b"new.ts", b"one\ntwo\nthree\n"),
            (PLAIN, b"text.ts", b"more\n"),
            (PLAIN, b"caf\xe9 .ts", b"byte\n"),
            (PLAIN, b" edge/a b", b"space\n"),
        ];
        let older = commits.add(&[first], &member);
        let second = commits.add(&[first], &old[1..]);
        let here = commits.add(&[base], &old);
        let ids = commits.ids()?;
        let tree = |place: usize| tree_of(&root, &ids[place]);
        let mut unproved = ready("here", &ids[here]);
        unproved.passed_alone = false;
        let given = [
            ready("older", &ids[older]),
            ready("second", &ids[second]),
            unproved,
        ];
        let batch = read(&root, &ids[base], &given)?;
        assert_eq!(batch.base().commit, ids[base]);
        assert_eq!(batch.base().tree, tree(base)?);
        let found: Vec<_> = batch
            .members()
            .iter()
            .map(|one| (one.branch.clone(), one.passed_alone))
            .collect();
        let wanted = given.map(|one| {
            let branch = Branch {
                name: one.name.into(),
                head: one.head.into(),
            };
            (branch, one.passed_alone)
        });
        assert_eq!(found, wanted);
        let trees: Vec<_> = batch
            .members()
            .iter()
            .map(|one| (one.tree.clone(), one.own_base.clone()))
            .collect();
        let wanted = [
            (tree(older)?, tree(first)?),
            (tree(second)?, tree(first)?),
            (tree(here)?, tree(base)?),
        ];
        assert_eq!(trees, wanted);
        let mut paths = batch.members()[0].paths.clone();
        paths.sort();
        let wanted = [
            "%20edge/a b",
            "caf%E9 .ts",
            "cut.ts",
            "new.ts",
            "old.ts",
            "text.ts",
        ];
        assert_eq!(paths, wanted);
        assert_eq!(batch.members()[1].paths, ["cut.ts"]);
        assert_eq!(batch.members()[2].paths, ["100%25.ts"]);
        let moved = Move {
            from: tree(first)?,
            to: tree(base)?,
        };
        let wanted = BTreeMap::from([(moved, vec!["100%25.ts".to_owned()])]);
        assert_eq!(batch.facts().moves, wanted);
        assert!(batch.facts().joins.is_empty() && batch.facts().checks.is_empty());
    }
    Ok(())
}

const MARK: &str = "zq9mark";

#[test]
fn every_fault_of_the_given_commits_is_told_at_once_in_a_fixed_order() -> Tested {
    if !sealed("every_fault_of_the_given_commits_is_told_at_once_in_a_fixed_order")? {
        return Ok(());
    }
    use Commit::{Base, Member};
    use Fault::{BadCommit, NoMergeBase, NoRepository, NotLocal, SeveralMergeBases};
    let root = scratch("batch-git-faults")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let first = commits.add(&[], &[]);
    let main = commits.add(&[first], &[]);
    let work = commits.add(&[first], &[]);
    let other = commits.add(&[], &[]);
    let cross = commits.add(&[main, work], &[]);
    let crossed = commits.add(&[work, main], &[]);
    let ids = commits.ids()?;
    let id = |place: usize| ids[place].as_str();
    let tree = tree_of(&root, id(first))?;
    let own = ["-c", "user.name=f", "-c", "user.email=f@example.invalid"];
    let make = ["tag", "-a", "-m", "own", "release", id(work)];
    git(&root, &[&own[..], &make[..]].concat())?;
    let tag = String::from_utf8(git(&root, &["rev-parse", "release"])?)?;
    let tag = tag.trim();
    assert_ne!(tag, id(work));
    let lost = "1".repeat(40);
    let short = id(main).get(..39).ok_or("short id")?;
    for (row, base, heads, wanted) in [
        ("a branch name", "c1", vec![id(work)], vec![BadCommit(Base)]),
        ("a lost base", &lost, vec![id(work)], vec![NotLocal(Base)]),
        ("a tree", id(main), vec![&tree], vec![NotLocal(Member(1))]),
        ("a tag", id(main), vec![tag], vec![NotLocal(Member(1))]),
        (
            "one of each",
            id(cross),
            vec![id(work), MARK, &lost, id(other), id(crossed), "", short],
            vec![
                BadCommit(Member(2)),
                NotLocal(Member(3)),
                NoMergeBase(Member(4)),
                SeveralMergeBases(Member(5)),
                BadCommit(Member(6)),
                BadCommit(Member(7)),
            ],
        ),
        (
            "a bad base hides only the merge bases",
            MARK,
            vec![id(other), &lost, "", id(work)],
            vec![BadCommit(Base), NotLocal(Member(2)), BadCommit(Member(3))],
        ),
    ] {
        let given: Vec<_> = heads.iter().map(|head| ready("a", head)).collect();
        let found = Batch::read(&root, base, &given).err();
        assert!(!format!("{found:?}").contains(MARK), "{row}");
        assert_eq!(found, Some(wanted), "{row}");
    }
    let absent = root.join("absent");
    let found = Batch::read(&absent, "", &[ready("a", id(main)), ready("b", "")]).err();
    let wanted = Some(vec![NoRepository, BadCommit(Base), BadCommit(Member(2))]);
    assert_eq!(found, wanted);
    fs::create_dir(&absent)?;
    fs::write(absent.join(".git"), "gitdir: /absent/repository\n")?;
    let found = Batch::read(&absent, "", &[ready("a", id(main)), ready("b", "")]).err();
    assert_eq!(found, wanted, "the repository of the folder is not there");
    Ok(())
}

#[test]
fn a_store_with_a_lost_object_names_the_member_that_git_cannot_show_or_join() -> Tested {
    if !sealed("a_store_with_a_lost_object_names_the_member_that_git_cannot_show_or_join")? {
        return Ok(());
    }
    let root = scratch("batch-git-lost")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("a.ts", &nine(&[])), ("b.ts", "b\n")]);
    let base = commit(&mut commits, &[], &old);
    let mut heads = vec![];
    for (line, word) in [(1, "one"), (9, "two")] {
        let own = changed(&old, &[("a.ts", &nine(&[(line, word)]))]);
        heads.push(commit(&mut commits, &[base], &own));
    }
    let ids = commits.ids()?;
    let given = [ready("a", &ids[heads[0]]), ready("b", &ids[heads[1]])];
    for (row, object, at_read, at_next) in [
        (
            "the file list of the second member",
            format!("{}^{{tree}}", given[1].head),
            Some(vec![Fault::Unread(Commit::Member(2))]),
            None,
        ),
        (
            "a text of the second member",
            format!("{}:a.ts", given[1].head),
            None,
            Some(Fault::NotJoined(Commit::Member(2))),
        ),
    ] {
        let name = git(&root, &["rev-parse", "--verify", &object])?;
        let name = String::from_utf8(name)?;
        let (folder, rest) = name.trim().split_at_checked(2).ok_or(row)?;
        let stored = root.join(".git/objects").join(folder).join(rest);
        let away = root.join("away");
        fs::rename(&stored, &away)?;
        let batch = Batch::read(&root, &ids[base], &given);
        assert_eq!(batch.as_ref().err(), at_read.as_ref(), "{row}");
        if let Ok(mut batch) = batch {
            assert_eq!(batch.answer().err(), at_next, "{row}");
            fs::rename(&away, &stored)?;
            assert!(batch.answer().is_ok(), "{row}: the store is whole again");
        } else {
            fs::rename(&away, &stored)?;
        }
    }
    Ok(())
}

#[test]
fn every_lost_object_of_the_given_commits_is_told_at_once_with_the_base_first() -> Tested {
    if !sealed("every_lost_object_of_the_given_commits_is_told_at_once_with_the_base_first")? {
        return Ok(());
    }
    use Commit::{Base, Member};
    use Fault::{BadCommit, NoMergeBase, NotLocal, Unread};
    let root = scratch("batch-git-lost-all")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("a.ts", "a\n"), ("dir/b.ts", "b\n")]);
    let before = commit(&mut commits, &[], &old);
    let start = commit(&mut commits, &[before], &changed(&old, &[("s.ts", "s\n")]));
    let old = changed(&old, &[("s.ts", "s\n")]);
    let base = commit(
        &mut commits,
        &[start],
        &changed(&old, &[("dir/b.ts", "base\n")]),
    );
    let a = commit(&mut commits, &[start], &changed(&old, &[("a.ts", "one\n")]));
    let b = commit(&mut commits, &[start], &changed(&old, &[("a.ts", "two\n")]));
    let between = commit(&mut commits, &[start], &changed(&old, &[("a.ts", "way\n")]));
    let c = commit(
        &mut commits,
        &[between],
        &changed(&old, &[("a.ts", "three\n")]),
    );
    let own = changed(&old, &[("dir/b.ts", "head\n")]);
    let inside = commit(&mut commits, &[start], &own);
    let other = commit(&mut commits, &[], &files(&[("o.ts", "o\n")]));
    let ids = commits.ids()?;
    let id = |place: usize| ids[place].as_str();
    let tree = |place: usize| format!("{}^{{tree}}", ids[place]);
    let absent = "1".repeat(40);
    let whole = [id(a), id(b)];
    let mut wrong = vec![];
    for (row, lost, shallow, base_id, heads, wanted) in [
        (
            "the files of the base",
            vec![tree(base)],
            None,
            id(base),
            &whole[..],
            vec![Unread(Base)],
        ),
        (
            "a folder that only the base changed",
            vec![format!("{}:dir", ids[base])],
            None,
            id(base),
            &whole,
            vec![Unread(Base)],
        ),
        (
            "the same folder and the files of the only head",
            vec![format!("{}:dir", ids[base]), tree(a)],
            None,
            id(base),
            &whole[..1],
            vec![Unread(Base), Unread(Member(1))],
        ),
        (
            "a folder that only a head changed",
            vec![format!("{}:dir", ids[inside])],
            None,
            id(base),
            &[id(a), id(inside)],
            vec![Unread(Member(2))],
        ),
        (
            "a commit between the merge base and a head",
            vec![ids[between].clone()],
            None,
            id(base),
            &[id(a), id(c)],
            vec![Unread(Member(2))],
        ),
        (
            "the history ends at the merge base",
            vec![ids[before].clone()],
            Some(id(start)),
            id(base),
            &[id(a)],
            vec![Unread(Member(1))],
        ),
        (
            "one of each",
            vec![
                tree(base),
                tree(a),
                tree(b),
                tree(other),
                ids[between].clone(),
            ],
            None,
            id(base),
            &[id(b), "", id(a), &absent, id(c), id(other)],
            vec![
                Unread(Base),
                Unread(Member(1)),
                BadCommit(Member(2)),
                Unread(Member(3)),
                NotLocal(Member(4)),
                Unread(Member(5)),
                NoMergeBase(Member(6)),
                Unread(Member(6)),
            ],
        ),
        (
            "a bad base does not hide a lost object of a head",
            vec![tree(a)],
            None,
            MARK,
            &whole,
            vec![BadCommit(Base), Unread(Member(1))],
        ),
    ] {
        let mut away = vec![];
        for (place, object) in lost.iter().enumerate() {
            let name = String::from_utf8(git(&root, &["rev-parse", "--verify", object])?)?;
            let (folder, rest) = name.trim().split_at_checked(2).ok_or(row)?;
            let stored = root.join(".git/objects").join(folder).join(rest);
            away.push((root.join(format!("away-{place}")), stored));
        }
        for (away, stored) in &away {
            fs::rename(stored, away)?;
        }
        if let Some(end) = shallow {
            fs::write(root.join(".git/shallow"), format!("{end}\n"))?;
        }
        let given: Vec<_> = heads.iter().map(|head| ready("a", head)).collect();
        let found = Batch::read(&root, base_id, &given).err();
        for (away, stored) in &away {
            fs::rename(away, stored)?;
        }
        if shallow.is_some() {
            fs::remove_file(root.join(".git/shallow"))?;
        }
        note(&mut wrong, row, found, Some(wanted));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// The two done-line stories: `b` conflicts with `a` in one file; `c` shares nothing with them.
struct Trio {
    root: PathBuf,
    ids: Vec<String>,
    base: String,
    /// The tree with the changes of `a` and `c`, and the one with all three.
    without_b: String,
}

impl Trio {
    fn new(name: &str, b_line: usize) -> Result<Trio, Box<dyn Error>> {
        let root = scratch(name)?;
        let mut commits = Commits::new(&root, "sha1")?;
        let old = files(&[("c.ts", "c\n"), ("shared.ts", &nine(&[]))]);
        let start = commit(&mut commits, &[], &old);
        let a = changed(&old, &[("shared.ts", &nine(&[(1, "a")]))]);
        let b = changed(&old, &[("shared.ts", &nine(&[(b_line, "b")]))]);
        let c = changed(&old, &[("c.ts", "more\n")]);
        for own in [&a, &b, &c] {
            commit(&mut commits, &[start], own);
        }
        commit(&mut commits, &[start], &changed(&a, &[("c.ts", "more\n")]));
        commit(
            &mut commits,
            &[start],
            &changed(
                &c,
                &[("shared.ts", &nine(&[(1, "a"), (b_line.max(2), "b")]))],
            ),
        );
        let ids = commits.ids()?;
        Ok(Trio {
            base: tree_of(&root, &ids[0])?,
            without_b: tree_of(&root, &ids[4])?,
            root,
            ids,
        })
    }

    fn given(&self) -> [Ready<'_>; 3] {
        [
            ready("a", &self.ids[1]),
            ready("b", &self.ids[2]),
            ready("c", &self.ids[3]),
        ]
    }
}

#[test]
fn two_members_that_conflict_in_one_file_are_found_before_the_review_and_the_third_stays() -> Tested
{
    if !sealed(
        "two_members_that_conflict_in_one_file_are_found_before_the_review_and_the_third_stays",
    )? {
        return Ok(());
    }
    let trio = Trio::new("batch-git-conflict", 1)?;
    let given = trio.given();
    let mut batch = read(&trio.root, &trio.ids[0], &given)?;
    assert_eq!(batch.answer()?, check(&trio.base, &trio.without_b));
    assert_eq!(batch.answer()?, check(&trio.base, &trio.without_b), "again");
    batch.checked(&trio.without_b, Checked::Passed);
    let found = aside("b", given[1].head, &["shared.ts"], With::Member("a".into()));
    let wanted = review(
        &trio.base,
        &trio.without_b,
        &[given[0], given[2]],
        vec![found],
    );
    assert_eq!(batch.answer()?, wanted);
    Ok(())
}

#[test]
fn two_members_that_fail_one_job_together_are_found_before_the_review_and_the_third_stays() -> Tested
{
    if !sealed(
        "two_members_that_fail_one_job_together_are_found_before_the_review_and_the_third_stays",
    )? {
        return Ok(());
    }
    let trio = Trio::new("batch-git-fails", 9)?;
    let given = trio.given();
    let all = tree_of(&trio.root, &trio.ids[5])?;
    let mut batch = read(&trio.root, &trio.ids[0], &given)?;
    assert_eq!(batch.answer()?, check(&trio.base, &all));
    let failed = || Checked::Failed {
        jobs: vec!["types".into()],
    };
    batch.checked(&all, failed());
    let mut asked = vec![];
    let end = loop {
        match batch.answer()? {
            Answer::Check { base, tree } => {
                assert_eq!(base, trio.base);
                assert!(!asked.contains(&tree) && asked.len() < 5, "{asked:?}");
                let own: Vec<_> = given
                    .iter()
                    .map(|one| tree_of(&trio.root, one.head))
                    .collect::<Result<_, _>>()?;
                let passes = tree == trio.base || tree == trio.without_b || own.contains(&tree);
                let result = if passes { Checked::Passed } else { failed() };
                batch.checked(&tree, result);
                asked.push(tree);
            }
            end => break end,
        }
    };
    let found = Aside {
        member: batch.members()[1].branch.clone(),
        cause: Cause::Jobs(vec!["types".into()]),
        with: With::Member("a".into()),
    };
    let kept = [given[0], given[2]];
    let wanted = review(&trio.base, &trio.without_b, &kept, vec![found]);
    assert_eq!(end, wanted);
    Ok(())
}

/// Adds the heads on one base and gives the first answer that is no join, with the checks of its trees passed.
fn end_of(root: &Path, base: &str, given: &[Ready]) -> Result<(Answer, Batch), Box<dyn Error>> {
    let mut batch = read(root, base, given)?;
    let mut answer = batch.answer()?;
    if let Answer::Check { tree, .. } = answer {
        batch.checked(&tree, Checked::Passed);
        answer = batch.answer()?;
    }
    Ok((answer, batch))
}

fn asides(answer: &Answer) -> Vec<Aside> {
    match answer {
        Answer::Review { aside, .. } | Answer::Nothing { aside } => aside.clone(),
        Answer::Refused(_) | Answer::Join(_) | Answer::Check { .. } | Answer::BaseFails { .. } => {
            Vec::new()
        }
    }
}

#[test]
fn a_setting_of_a_member_that_makes_the_conflict_is_a_possible_cause() -> Tested {
    if !sealed("a_setting_of_a_member_that_makes_the_conflict_is_a_possible_cause")? {
        return Ok(());
    }
    let root = scratch("batch-git-attributes")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("shared.ts", &nine(&[]))]);
    let base = commit(&mut commits, &[], &old);
    let whole_file = files(&[(".gitattributes", "shared.ts -merge\n")]);
    let owns = [
        changed(&old, &[("shared.ts", &nine(&[(1, "a")]))]),
        old.iter()
            .chain(&whole_file)
            .map(|(path, text)| (path.clone(), text.clone()))
            .collect(),
        changed(&old, &[("shared.ts", &nine(&[(9, "c")]))]),
    ];
    for own in &owns {
        commit(&mut commits, &[base], own);
    }
    let ids = commits.ids()?;
    let given = [
        ready("a", &ids[1]),
        ready("b", &ids[2]),
        ready("c", &ids[3]),
    ];
    let (answer, batch) = end_of(&root, &ids[base], &given)?;
    let wanted = aside("c", &ids[3], &["shared.ts"], one_of(&["a", "b"], false)?);
    assert_eq!(asides(&answer), [wanted]);
    let after_a = Join {
        onto: tree_of(&root, &ids[1])?,
        member: batch.members()[2].branch.clone(),
    };
    let joined = batch.facts().joins.get(&after_a);
    assert!(matches!(joined, Some(Joined::Tree(_))), "{joined:?}");
    let (answer, _) = end_of(&root, &ids[base], &[given[0], given[2]])?;
    assert_eq!(asides(&answer), [], "with no setting there is no conflict");
    Ok(())
}

#[test]
fn a_conflict_names_the_base_that_changed_the_file_and_each_path_in_the_path_form() -> Tested {
    if !sealed("a_conflict_names_the_base_that_changed_the_file_and_each_path_in_the_path_form")? {
        return Ok(());
    }
    let root = scratch("batch-git-base")?;
    let mut commits = Commits::new(&root, "sha256")?;
    let name: &[u8] = b"100% caf\xe9.ts";
    let start = commits.add(&[], &[(PLAIN, name, b"old\n"), (PLAIN, b"plain", b"x\n")]);
    let base = commits.add(
        &[start],
        &[(PLAIN, name, b"base\n"), (PLAIN, b"plain", b"x\n")],
    );
    let own = commits.add(
        &[start],
        &[(PLAIN, name, b"own\n"), (PLAIN, b"plain", b"x\n")],
    );
    let ids = commits.ids()?;
    let (answer, _) = end_of(&root, &ids[base], &[ready("a", &ids[own])])?;
    let found = aside("a", &ids[own], &["100%25 caf%E9.ts"], With::Base);
    assert_eq!(answer, Answer::Nothing { aside: vec![found] });
    Ok(())
}

#[test]
fn a_file_in_the_place_of_a_folder_names_the_member_that_changed_the_folder() -> Tested {
    if !sealed("a_file_in_the_place_of_a_folder_names_the_member_that_changed_the_folder")? {
        return Ok(());
    }
    let root = scratch("batch-git-folder")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("dir/x.ts", "x\n"), ("other.ts", "o\n")]);
    let base = commit(&mut commits, &[], &old);
    let inside = changed(&old, &[("dir/x.ts", "more\n")]);
    let file = files(&[("dir", "file\n"), ("other.ts", "o\n")]);
    let other = changed(&old, &[("other.ts", "more\n")]);
    let [inside, file, other] =
        [&inside, &file, &other].map(|own| commit(&mut commits, &[base], own));
    let ids = commits.ids()?;
    let other = ready("other", &ids[other]);
    for (row, first, last) in [
        (
            "the file comes last",
            ready("a", &ids[inside]),
            ready("b", &ids[file]),
        ),
        (
            "the file comes first",
            ready("a", &ids[file]),
            ready("b", &ids[inside]),
        ),
    ] {
        let (answer, _) = end_of(&root, &ids[base], &[first, other, last])?;
        let found = asides(&answer);
        let [one] = found.as_slice() else {
            return Err(format!("{row}: {answer:?}").into());
        };
        let mut wanted = aside(
            "b",
            last.head,
            &["dir", "dir/x.ts"],
            With::Member("a".into()),
        );
        if let (Cause::Paths(found), Cause::Paths(wanted)) = (&one.cause, &mut wanted.cause) {
            let mut sorted = found.clone();
            sorted.sort();
            assert_eq!(&sorted, wanted, "{row}");
            wanted.clone_from(found);
        }
        assert_eq!(*one, wanted, "{row}");
    }
    Ok(())
}

#[test]
fn a_conflict_for_which_git_lists_no_file_names_the_folder_of_its_message() -> Tested {
    if !sealed("a_conflict_for_which_git_lists_no_file_names_the_folder_of_its_message")? {
        return Ok(());
    }
    let root = scratch("batch-git-split")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let text = |place: usize| format!("file {place}\n").repeat(5);
    let at = |folders: [&str; 4]| -> Files {
        let own = folders.iter().enumerate();
        own.map(|(place, folder)| (format!("{folder}/f{place}.ts"), text(place)))
            .collect()
    };
    let old = changed(&at(["x"; 4]), &[("both.ts", &nine(&[]))]);
    let base = commit(&mut commits, &[], &old);
    let moved = changed(
        &at(["y", "y", "z", "z"]),
        &[("both.ts", &nine(&[(1, "a")]))],
    );
    let split = commit(&mut commits, &[base], &moved);
    let other = commit(&mut commits, &[base], &changed(&old, &[("k.ts", "k\n")]));
    let adds = commit(
        &mut commits,
        &[base],
        &changed(
            &old,
            &[("x/new.ts", "new\n"), ("both.ts", &nine(&[(9, "c")]))],
        ),
    );
    let ids = commits.ids()?;
    for (first, last) in [(split, adds), (adds, split)] {
        let given = [
            ready("a", &ids[first]),
            ready("b", &ids[other]),
            ready("c", &ids[last]),
        ];
        let (answer, _) = end_of(&root, &ids[base], &given)?;
        let wanted = aside("c", &ids[last], &["x"], With::Member("a".into()));
        assert_eq!(asides(&answer), [wanted], "{answer:?}");
    }
    Ok(())
}

#[test]
fn a_conflict_for_which_git_lists_no_file_names_each_path_of_its_message() -> Tested {
    if !sealed("a_conflict_for_which_git_lists_no_file_names_each_path_of_its_message")? {
        return Ok(());
    }
    let root = scratch("batch-git-two-to-one")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let text = |place: usize| format!("file {place}\n").repeat(5);
    let at = |first: &str, second: &str| -> Files {
        let own = [first, first, second, second].into_iter().enumerate();
        own.map(|(place, folder)| (format!("{folder}/f{place}.ts"), text(place)))
            .collect()
    };
    let old = at("w", "x");
    let base = commit(&mut commits, &[], &old);
    let moves = commit(&mut commits, &[base], &at("y", "y"));
    let other = commit(&mut commits, &[base], &changed(&old, &[("k.ts", "k\n")]));
    let two = [("w/new.ts", "1\n"), ("x/new.ts", "2\n")];
    let adds = commit(&mut commits, &[base], &changed(&old, &two));
    let ids = commits.ids()?;
    for (first, last) in [(adds, moves), (moves, adds)] {
        let given = [
            ready("a", &ids[first]),
            ready("b", &ids[other]),
            ready("c", &ids[last]),
        ];
        let (answer, _) = end_of(&root, &ids[base], &given)?;
        let paths = ["w/new.ts", "x/new.ts", "y/new.ts"];
        // No member lists `y/new.ts`, so no cause is proved.
        let with = one_of(&["a", "b"], false)?;
        let wanted = aside("c", &ids[last], &paths, with);
        assert_eq!(asides(&answer), [wanted], "{answer:?}");
    }
    Ok(())
}

#[test]
fn a_conflict_has_every_path_that_git_lists_or_names_in_the_path_form() -> Tested {
    if !sealed("a_conflict_has_every_path_that_git_lists_or_names_in_the_path_form")? {
        return Ok(());
    }
    let mut wrong = vec![];
    let text = nine(&[]);
    let (one, two) = ("one\n".repeat(9), "two\n".repeat(9));
    let file = ("k.ts", "k\n");
    let moved = files(&[file, ("new.ts", &text)]);
    let gone = files(&[file]);
    let there = files(&[file, ("old.ts", &text)]);
    let at_x = files(&[("x/1.ts", &one), ("x/2.ts", &two)]);
    let at_y = files(&[("y/1.ts", &one), ("y/2.ts", &two)]);
    let plus = |from: &Files, path: &str| changed(from, &[(path, "own\n")]);
    let member = |name: &str| With::Member(name.into());
    let each = Proved::new(vec!["a".into(), "b".into()], false).ok_or("no cause")?;
    let own = |place: usize| format!("file {place}\n").repeat(5);
    let at = |folders: [&str; 4]| -> Files {
        let four = folders.iter().enumerate();
        four.map(|(place, folder)| (format!("{folder}/f{place}.ts"), own(place)))
            .chain([("both.ts".to_owned(), nine(&[]))])
            .collect()
    };
    let line = |from: &Files, word: &str| changed(from, &[("both.ts", &nine(&[(1, word)]))]);
    let both_new = [("w/new.ts", "1\n"), ("x/new.ts", "2\n")];
    let (two_folders, one_folder) = (at(["w", "w", "x", "x"]), at(["y"; 4]));
    let (whole, split) = (at(["x"; 4]), at(["y", "y", "z", "z"]));
    for (place, (old, a, b, c, paths, with)) in [
        // `a` deletes the file, `b` adds a file at its new name, `c` renames it. Git names the new
        // name also with `a` alone, so `b` is not proved.
        (
            &there,
            gone.clone(),
            plus(&there, "new.ts"),
            moved.clone(),
            vec!["new.ts", "old.ts"],
            one_of(&["a", "b"], false)?,
        ),
        // `a` renames the file, `c` deletes it.
        (
            &there,
            moved,
            plus(&there, "b.ts"),
            gone,
            vec!["new.ts", "old.ts"],
            member("a"),
        ),
        // `a` renames the folder, `b` adds a file at the new place, `c` adds it at the old place.
        (
            &at_x,
            at_y.clone(),
            plus(&at_x, "y/new.ts"),
            changed(&at_x, &[("x/new.ts", "c\n")]),
            vec!["x/new.ts", "y/new.ts"],
            one_of(&["a", "b"], false)?,
        ),
        (
            &at_x,
            at_y,
            plus(&at_x, "b.ts"),
            plus(&at_x, "x/new "),
            vec!["x/new%20", "y/new%20"],
            one_of(&["a", "b"], false)?,
        ),
        // `a` moves two folders into one, `b` and `c` change the same line, `c` adds a file to each folder.
        (
            &two_folders,
            one_folder.clone(),
            line(&two_folders, "b"),
            changed(&line(&two_folders, "c"), &both_new),
            vec!["both.ts", "w/new.ts", "x/new.ts", "y/new.ts"],
            one_of(&["a", "b"], false)?,
        ),
        // `a` splits a folder; the rest is as in the row before, in both orders of `a` and `b`.
        (
            &whole,
            split.clone(),
            line(&whole, "b"),
            changed(&line(&whole, "c"), &[("x/new.ts", "new\n")]),
            vec!["both.ts", "x"],
            With::Each(each.clone()),
        ),
        (
            &two_folders,
            line(&two_folders, "b"),
            one_folder,
            changed(&line(&two_folders, "c"), &both_new),
            vec!["both.ts", "w/new.ts", "x/new.ts", "y/new.ts"],
            one_of(&["a", "b"], false)?,
        ),
        (
            &whole,
            line(&whole, "b"),
            split,
            changed(&line(&whole, "c"), &[("x/new.ts", "new\n")]),
            vec!["both.ts", "x"],
            With::Each(each.clone()),
        ),
        // `a` adds a file, `c` adds a folder with the same name.
        (
            &there,
            plus(&there, "t "),
            plus(&there, "b.ts"),
            plus(&there, "t /1.ts"),
            vec!["t%20"],
            member("a"),
        ),
        (
            &there,
            plus(&there, "t /1.ts"),
            plus(&there, "b.ts"),
            plus(&there, "t "),
            vec!["t%20"],
            member("a"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let root = scratch(&format!("batch-git-named-{place}"))?;
        let mut commits = Commits::new(&root, "sha1")?;
        let base = commit(&mut commits, &[], old);
        for own in [a, b, c] {
            commit(&mut commits, &[base], &own);
        }
        let ids = commits.ids()?;
        let given = [
            ready("a", &ids[1]),
            ready("b", &ids[2]),
            ready("c", &ids[3]),
        ];
        let (answer, _) = end_of(&root, &ids[base], &given)?;
        let wanted = aside("c", &ids[3], &paths, with);
        let row = format!("row {place}");
        note(&mut wrong, &row, asides(&answer), vec![wanted]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_file_and_a_link_or_a_submodule_with_a_space_at_the_end_of_the_name_are_one_conflict_path()
-> Tested {
    if !sealed(
        "a_file_and_a_link_or_a_submodule_with_a_space_at_the_end_of_the_name_are_one_conflict_path",
    )? {
        return Ok(());
    }
    let root = scratch("batch-git-link")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let rest = (PLAIN, b"k".as_slice(), b"k\n".as_slice());
    let base = commits.add(&[], &[rest]);
    let file = commits.add(&[base], &[rest, (PLAIN, b"kind ", b"file\n")]);
    let link = commits.add(&[base], &[rest, ("120000", b"kind ", b"k")]);
    let commit = "1".repeat(40);
    let module = commits.add(&[base], &[rest, ("160000", b"kind ", commit.as_bytes())]);
    let ids = commits.ids()?;
    for (first, last) in [(file, link), (link, file), (file, module), (module, file)] {
        let given = [ready("a", &ids[first]), ready("c", &ids[last])];
        let (answer, _) = end_of(&root, &ids[base], &given)?;
        let wanted = aside("c", &ids[last], &["kind%20"], With::Member("a".into()));
        assert_eq!(asides(&answer), [wanted], "{answer:?}");
    }
    Ok(())
}

#[test]
fn a_folder_of_a_linked_checkout_gives_the_answer_of_the_repository() -> Tested {
    if !sealed("a_folder_of_a_linked_checkout_gives_the_answer_of_the_repository")? {
        return Ok(());
    }
    let trio = Trio::new("batch-git-linked", 1)?;
    let linked = scratch("batch-git-linked-checkout")?;
    fs::remove_dir(&linked)?;
    let target = shown(&linked);
    let add = ["worktree", "add", "-q", "--detach", &target, &trio.ids[0]];
    git(&trio.root, &add)?;
    let folder = linked.join("folder");
    fs::create_dir(&folder)?;
    let (from_folder, _) = end_of(&folder, &trio.ids[0], &trio.given())?;
    let (from_root, _) = end_of(&trio.root, &trio.ids[0], &trio.given())?;
    assert_eq!(asides(&from_root).len(), 1);
    assert_eq!(from_folder, from_root);
    Ok(())
}

fn every_file(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, Box<dyn Error>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.ends_with(".git/objects") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(shown(&path), fs::read(&path)?);
            }
        }
    }
    Ok(found)
}

#[test]
fn no_setting_and_no_file_of_the_clone_takes_part_and_none_changes() -> Tested {
    if !sealed("no_setting_and_no_file_of_the_clone_takes_part_and_none_changes")? {
        return Ok(());
    }
    let root = scratch("batch-git-settings")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[
        ("driver.ts", &nine(&[])),
        ("moved.ts", &nine(&[])),
        ("union.ts", &nine(&[])),
        (".gitattributes", "driver.ts merge=mine\n"),
    ]);
    let base = commit(&mut commits, &[], &old);
    let mut a = changed(
        &old,
        &[
            ("driver.ts", &nine(&[(5, "a")])),
            ("union.ts", &nine(&[(5, "a")])),
        ],
    );
    a.remove("moved.ts");
    a.insert("new.ts".into(), nine(&[]));
    let b = changed(&old, &[("moved.ts", &nine(&[(5, "b")]))]);
    let c = changed(&old, &[("driver.ts", &nine(&[(5, "c")]))]);
    let d = changed(&old, &[("union.ts", &nine(&[(5, "d")]))]);
    let mut both = a.clone();
    both.insert("new.ts".into(), nine(&[(5, "b")]));
    for own in [&a, &b, &c, &d, &both] {
        commit(&mut commits, &[base], own);
    }
    let ids = commits.ids()?;
    let given = [
        ready("a", &ids[1]),
        ready("b", &ids[2]),
        ready("c", &ids[3]),
        ready("d", &ids[4]),
    ];
    git(&root, &["reset", "-q", "--hard", &ids[base]])?;
    let ran = root.join("driver-ran");
    let driver = format!("touch '{}'", shown(&ran));
    for (key, value) in [
        ("merge.mine.driver", driver.as_str()),
        ("merge.renames", "false"),
        ("merge.renormalize", "true"),
        ("core.attributesFile", ".git/more-attributes"),
        ("core.hooksPath", ".git/own-hooks"),
    ] {
        git(&root, &["config", key, value])?;
    }
    fs::write(root.join(".git/more-attributes"), "union.ts merge=union\n")?;
    fs::create_dir_all(root.join(".git/info"))?;
    fs::write(root.join(".git/info/attributes"), "union.ts merge=union\n")?;
    fs::write(root.join(".gitattributes"), "union.ts merge=union\n")?;
    fs::write(root.join("driver.ts"), "not saved\n")?;
    fs::write(root.join("not-tracked.ts"), "own\n")?;
    let before = every_file(&root)?;
    let (answer, _) = end_of(&root, &ids[base], &given)?;
    let by_a = |name, head: &str, path| aside(name, head, &[path], With::Member("a".into()));
    let wanted = review(
        &tree_of(&root, &ids[base])?,
        &tree_of(&root, &ids[5])?,
        &given[..2],
        vec![
            by_a("c", &ids[3], "driver.ts"),
            by_a("d", &ids[4], "union.ts"),
        ],
    );
    assert_eq!(answer, wanted);
    assert!(!ran.exists(), "a command of the clone ran");
    let after = every_file(&root)?;
    assert!(before.keys().eq(after.keys()), "{:?}", after.keys());
    assert!(before == after, "a file of the clone changed");
    Ok(())
}

#[test]
fn a_batch_starts_one_join_for_each_member_and_leaves_no_folder_behind() -> Tested {
    if !sealed("a_batch_starts_one_join_for_each_member_and_leaves_no_folder_behind")? {
        return Ok(());
    }
    if let (Some(root), Ok(given)) = (std::env::var_os("BATCH_ROOT"), std::env::var("BATCH_IDS")) {
        let ids: Vec<&str> = given.split(' ').collect();
        let names: Vec<String> = (1..ids.len()).map(|place| format!("m{place}")).collect();
        let given: Vec<_> = names
            .iter()
            .zip(&ids[1..])
            .map(|(name, head)| ready(name, head))
            .collect();
        let mut batch = read(Path::new(&root), ids[0], &given)?;
        assert!(matches!(batch.answer()?, Answer::Check { .. }));
        return Ok(());
    }
    for count in [2, 5] {
        let dir = scratch(&format!("batch-git-starts-{count}"))?;
        let root = dir.join("repo");
        let mut commits = Commits::new(&root, "sha1")?;
        let old = commit(&mut commits, &[], &files(&[("a", "a\n")]));
        commit(&mut commits, &[old], &files(&[("a", "new\n")]));
        for place in 0..count {
            let own = files(&[("a", "a\n"), (&format!("m{place}"), "own\n")]);
            commit(&mut commits, &[old], &own);
        }
        let ids = commits.ids()?;
        let temp = dir.join("temp");
        fs::create_dir(&temp)?;
        let starts = git_starts(
            "a_batch_starts_one_join_for_each_member_and_leaves_no_folder_behind",
            &dir,
            &[
                ("BATCH_ROOT", &shown(&root)),
                ("BATCH_IDS", &ids[1..].join(" ")),
                ("TMPDIR", &shown(&temp)),
            ],
        )?;
        let joins = starts.iter().filter(|start| start.contains(" merge-tree "));
        assert_eq!(joins.count(), count);
        let folders = starts.iter().filter(|start| start.contains(" init "));
        let folders: Vec<_> = folders.collect();
        assert_eq!(folders.len(), 1);
        assert!(folders[0].contains(" --template= "), "{folders:?}");
        let changes = starts.iter().filter(|start| start.contains(" diff "));
        assert_eq!(changes.count(), count + 1, "the base move is read once");
        assert_eq!(fs::read_dir(&temp)?.count(), 0, "a folder is left");
    }
    Ok(())
}

/// Answers each check with a failure when the tree has all files of one group of `fails`, and gives the names that go out.
fn out_of(mut batch: Batch, root: &Path, fails: &str) -> Result<String, Box<dyn Error>> {
    for _ in 0..12 {
        let answer = batch.answer()?;
        let Answer::Check { tree, .. } = answer else {
            let out = asides(&answer).into_iter().map(|one| one.member.name);
            return Ok(out.collect::<Vec<_>>().join(" "));
        };
        let names = String::from_utf8(git(root, &["ls-tree", "--name-only", &tree])?)?;
        let has = |file: &str| names.lines().any(|one| one == file);
        let result = if fails.split('|').any(|group| group.split(' ').all(has)) {
            Checked::Failed {
                jobs: vec!["types".into()],
            }
        } else {
            Checked::Passed
        };
        batch.checked(&tree, result);
    }
    Err("the batch does not end".into())
}

/// One batch: the files of the older base and of the base, then each member with `true` for the older base.
struct Walk {
    row: &'static str,
    old: Files,
    base: Files,
    members: Vec<(bool, Files)>,
    fails: &'static str,
    out: &'static str,
    /// The member at this place, from 1, joins exactly these trees.
    seen: usize,
    onto: Vec<Files>,
}

fn walks() -> [Walk; 4] {
    let old = files(&[("shared", "old\n")]);
    let with = |list: &[(&str, &str)]| changed(&old, list);
    let (a, b, d, e) = (("shared", "a\n"), ("b", "b\n"), ("d", "d\n"), ("e", "e\n"));
    let both = (".gitattributes", "shared merge=union\n");
    let (one, two, three) = (
        files(&[("shared", "one\n")]),
        files(&[("shared", "two\n")]),
        files(&[("shared", "three\n")]),
    );
    [
        Walk {
            row: "a failed check starts the walk again without the third member",
            old: old.clone(),
            base: old.clone(),
            members: [a, b, d, e, ("shared", "c\n")]
                .map(|own| (false, with(&[own])))
                .to_vec(),
            fails: "b d",
            out: "m3 m5",
            seen: 5,
            onto: vec![
                old.clone(),
                with(&[a]),
                with(&[a, b]),
                with(&[a, b, d]),
                with(&[a, b, d, e]),
                with(&[a, b, e]),
            ],
        },
        Walk {
            row: "the last member conflicts only after the second one is out",
            old: old.clone(),
            base: old.clone(),
            members: [a, both, e, ("shared", "c\n")]
                .map(|own| (false, with(&[own])))
                .to_vec(),
            fails: ".gitattributes",
            out: "m2 m4",
            seen: 4,
            onto: vec![old.clone(), with(&[a]), with(&[a, both, e]), with(&[a, e])],
        },
        Walk {
            row: "the second member brings back the tree of the base",
            old: one.clone(),
            base: two.clone(),
            members: vec![(false, one.clone()), (true, two.clone()), (true, three)],
            fails: "no such file",
            out: "m3",
            seen: 3,
            onto: vec![one, two],
        },
        Walk {
            row: "a member after the one in conflict brought back the tree that it joins",
            old: files(&[("shared", "a\nc\n"), both]),
            base: old.clone(),
            members: vec![
                (false, with(&[a])),
                (false, with(&[both])),
                (false, with(&[("shared", "c\n")])),
                (true, with(&[a])),
                (false, with(&[e])),
            ],
            fails: ".gitattributes|e",
            out: "m2 m3 m5",
            seen: 3,
            onto: vec![old.clone(), with(&[a]), with(&[a, both])],
        },
    ]
}

#[test]
fn each_join_is_made_one_time_and_only_onto_a_tree_of_the_present_walk() -> Tested {
    if !sealed("each_join_is_made_one_time_and_only_onto_a_tree_of_the_present_walk")? {
        return Ok(());
    }
    if let (Some(root), Ok(given)) = (std::env::var_os("WALK_ROOT"), std::env::var("WALK_IDS")) {
        let root = Path::new(&root);
        let ids: Vec<&str> = given.split(' ').collect();
        let names: Vec<String> = (1..ids.len()).map(|place| format!("m{place}")).collect();
        let given: Vec<_> = names
            .iter()
            .zip(&ids[1..])
            .map(|(name, head)| ready(name, head))
            .collect();
        let batch = read(root, ids[0], &given)?;
        let out = out_of(batch, root, &std::env::var("WALK_FAILS")?)?;
        assert_eq!(out, std::env::var("WALK_OUT")?);
        return Ok(());
    }
    for (place, walk) in walks().into_iter().enumerate() {
        let dir = scratch(&format!("batch-git-walk-{place}"))?;
        let root = dir.join("repo");
        let mut commits = Commits::new(&root, "sha1")?;
        let old = commit(&mut commits, &[], &walk.old);
        let base = commit(&mut commits, &[old], &walk.base);
        for (on_old, own) in &walk.members {
            let parent = if *on_old { old } else { base };
            commit(&mut commits, &[parent], own);
        }
        let count = walk.members.len();
        let onto = walk.onto.iter().map(|tree| commit(&mut commits, &[], tree));
        let onto: Vec<usize> = onto.collect();
        let ids = commits.ids()?;
        let starts = git_starts(
            "each_join_is_made_one_time_and_only_onto_a_tree_of_the_present_walk",
            &dir,
            &[
                ("WALK_ROOT", &shown(&root)),
                ("WALK_IDS", &ids[base..=base + count].join(" ")),
                ("WALK_FAILS", walk.fails),
                ("WALK_OUT", walk.out),
            ],
        )?;
        let joins: Vec<&str> = starts
            .iter()
            .filter_map(|start| start.split_once(" merge-tree "))
            .map(|(_, join)| join)
            .collect();
        let row = walk.row;
        let different: std::collections::BTreeSet<_> = joins.iter().collect();
        assert_eq!(different.len(), joins.len(), "{row}: {joins:?}");
        let seen = tree_of(&root, &ids[base + walk.seen])?;
        let mut found: Vec<&str> = joins
            .iter()
            .filter_map(|join| join.strip_suffix(&seen)?.trim_end().rsplit(' ').next())
            .collect();
        found.sort_unstable();
        let mut wanted: Vec<String> = onto
            .iter()
            .map(|tree| tree_of(&root, &ids[*tree]))
            .collect::<Result<_, _>>()?;
        wanted.sort();
        assert_eq!(found, wanted, "{row}");
    }
    Ok(())
}

/// Runs one test of this file again in a sealed process with more variables.
fn again(test: &str, set: &[(&str, &str)]) -> Tested {
    let done = child(test)?.envs(set.iter().copied()).output()?;
    let text = String::from_utf8(done.stdout)?;
    if done.status.success() && text.contains("1 passed") {
        return Ok(());
    }
    println!("{text}{}", String::from_utf8(done.stderr)?);
    Err(format!("{test} with {set:?}: {}", done.status).into())
}

/// Whether this process is sealed. When it is not, the test ran in a sealed one and is done.
fn sealed(test: &str) -> Result<bool, Box<dyn Error>> {
    let name = own::name(module_path!(), test);
    let thread = std::thread::current();
    let own = thread.name().filter(|name| *name != "main");
    assert!(own.is_none_or(|own| own == name), "{own:?} is not {test}");
    if std::env::var("SEALED_TEST").is_ok_and(|own| own == name) {
        return Ok(true);
    }
    again(test, &[]).map(|()| false)
}

fn scratch(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    assert!(
        std::env::var_os("SEALED_TEST").is_some(),
        "{name}: not sealed"
    );
    scratch::scratch(name)
}

/// The settings of a person, in a new file.
fn person(file: &Path, text: &str) -> Result<(&'static str, String), Box<dyn Error>> {
    fs::write(file, text)?;
    Ok(("GIT_CONFIG_GLOBAL", shown(file)))
}

/// A setting that comes only from variables.
fn variable(name: &str, value: &str) -> [(&'static str, String); 3] {
    [
        ("GIT_CONFIG_COUNT", "1".into()),
        ("GIT_CONFIG_KEY_0", name.into()),
        ("GIT_CONFIG_VALUE_0", value.into()),
    ]
}

/// The same repository in a folder that this process has not read before.
fn not_seen(root: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let place = scratch(&format!(
        "{}-moved",
        root.file_name().and_then(|n| n.to_str()).ok_or("name")?
    ))?;
    fs::remove_dir(&place)?;
    fs::rename(root, &place)?;
    Ok(place)
}

#[test]
fn no_setting_that_git_reads_for_a_clone_changes_a_read() -> Tested {
    if !sealed("no_setting_that_git_reads_for_a_clone_changes_a_read")? {
        return Ok(());
    }
    let story = |root: &Path, trio: &Trio, row: &str| -> Tested {
        let given = trio.given();
        let (answer, _) = end_of(root, &trio.ids[0], &given).map_err(|e| format!("{row}: {e}"))?;
        let found = aside("b", given[1].head, &["shared.ts"], With::Member("a".into()));
        let kept = [given[0], given[2]];
        let wanted = review(&trio.base, &trio.without_b, &kept, vec![found]);
        if answer == wanted {
            Ok(())
        } else {
            Err(format!("{row}: {answer:?}").into())
        }
    };
    if let Ok(given) = std::env::var("CALLER_TRIO") {
        let words: Vec<&str> = given.split('\n').collect();
        let [root, base, without_b, ids @ ..] = words.as_slice() else {
            return Err("no story is given".into());
        };
        let trio = Trio {
            root: root.into(),
            ids: ids.iter().map(|id| (*id).to_owned()).collect(),
            base: (*base).to_owned(),
            without_b: (*without_b).to_owned(),
        };
        return story(&trio.root, &trio, "the caller");
    }
    let mut wrong = vec![];
    let order = "[diff]\n\torderFile = /absent/order\n";
    for (row, config, own) in [
        ("order", order, ""),
        (
            "order-of-the-checkout",
            "[core]\n\trepositoryformatversion = 1\n[extensions]\n\tworktreeConfig = true\n",
            order,
        ),
        ("bare-setting", "[core]\n\tbare = true\n", ""),
    ] {
        let trio = Trio::new(&format!("batch-git-setting-{row}"), 1)?;
        let file = trio.root.join(".git/config");
        fs::write(&file, fs::read_to_string(&file)? + config)?;
        fs::write(trio.root.join(".git/config.worktree"), own)?;
        wrong.extend(story(&not_seen(&trio.root)?, &trio, row).err());
    }
    let trio = Trio::new("batch-git-bare", 1)?;
    let bare = scratch("batch-git-bare-clone")?;
    git(&trio.root, &["clone", "-q", "--bare", ".", &shown(&bare)])?;
    wrong.extend(story(&bare, &trio, "a bare repository").err());
    let test = "no_setting_that_git_reads_for_a_clone_changes_a_read";
    let of_person = person(&bare.join("person"), order)?;
    let words = [&shown(&trio.root), &trio.base, &trio.without_b];
    let ids = trio.ids.iter().take(4);
    let given = words.into_iter().chain(ids).map(String::as_str);
    let given = given.collect::<Vec<_>>().join("\n");
    let global = [("CALLER_TRIO", given.as_str()), (of_person.0, &of_person.1)];
    wrong.extend(again(test, &global).err());
    let of_variable = variable("diff.orderFile", "/absent/order");
    let mut count = vec![("CALLER_TRIO", given.as_str())];
    count.extend(
        of_variable
            .iter()
            .map(|(name, value)| (*name, value.as_str())),
    );
    wrong.extend(again(test, &count).err());
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_repository_that_git_refuses_has_one_fault_of_its_own() -> Tested {
    if !sealed("a_repository_that_git_refuses_has_one_fault_of_its_own")? {
        return Ok(());
    }
    let mut wrong = vec![];
    for (row, config) in [
        ("worktree", "[core]\n\tworktree = /absent/checkout\n"),
        ("version", "[core]\n\trepositoryformatversion = 99\n"),
        ("broken", "[core\n"),
    ] {
        let trio = Trio::new(&format!("batch-git-refused-{row}"), 1)?;
        let file = trio.root.join(".git/config");
        fs::write(&file, fs::read_to_string(&file)? + config)?;
        let root = not_seen(&trio.root)?;
        let found = Batch::read(&root, &trio.ids[0], &trio.given()).err();
        note(&mut wrong, row, found, Some(vec![Fault::Refused]));
        let found = Batch::read(&root, MARK, &[ready("a", ""), trio.given()[0]]).err();
        let wanted = vec![
            Fault::Refused,
            Fault::BadCommit(Commit::Base),
            Fault::BadCommit(Commit::Member(1)),
        ];
        note(&mut wrong, row, found, Some(wanted));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_repository_with_a_path_that_is_not_text_is_read() -> Tested {
    if !sealed("a_repository_with_a_path_that_is_not_text_is_read")? {
        return Ok(());
    }
    use std::os::unix::ffi::OsStrExt;
    let trio = Trio::new("batch-git-bytes", 1)?;
    let folder = scratch("batch-git-bytes-folder")?;
    let given = trio.given();
    let found = aside("b", given[1].head, &["shared.ts"], With::Member("a".into()));
    let kept = [given[0], given[2]];
    let wanted = review(&trio.base, &trio.without_b, &kept, vec![found]);
    let mut wrong = vec![];
    for (row, name) in [
        ("not UTF-8", b"repo-\xff".as_slice()),
        ("a new line at the end", b"repo\n"),
    ] {
        for bare in [false, true] {
            let place = folder.join(if bare { "bare" } else { "whole" });
            fs::create_dir_all(&place)?;
            let to = place.join(std::ffi::OsStr::from_bytes(name));
            let mut clone = own_git(&trio.root);
            clone.args(["clone", "-q", "--no-checkout"]);
            if bare {
                clone.arg("--bare");
            }
            assert!(clone.arg(".").arg(&to).status()?.success(), "{row}");
            let found = end_of(&to, &trio.ids[0], &given).map(|(answer, _)| answer);
            if found.as_ref().ok() != Some(&wanted) {
                wrong.push(format!(
                    "{row}, bare {bare}: {:?}",
                    found.map_err(|e| e.to_string())
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// `with` is the change that lets the last two members conflict. The two alone have no conflict.
struct Pair {
    row: &'static str,
    base: Files,
    with: Files,
    first: Files,
    last: Files,
    path: &'static str,
}

fn clean_pairs() -> [Pair; 4] {
    let without = |from: &Files, path: &str| {
        let mut all = from.clone();
        all.remove(path);
        all
    };
    let line = |place: usize, word: &str| nine(&[(place, word)]);
    let union = files(&[
        ("shared.ts", &nine(&[])),
        (".gitattributes", "shared.ts merge=union\n"),
    ]);
    let inside = files(&[
        ("sub/shared.ts", &nine(&[])),
        ("sub/.gitattributes", "shared.ts merge=union\n"),
    ]);
    let plain = files(&[("shared.ts", &nine(&[]))]);
    let moved = files(&[("k.ts", "k\n"), ("x.ts", &nine(&[]))]);
    [
        Pair {
            row: "a setting that joins both texts goes away",
            with: without(&union, ".gitattributes"),
            first: changed(&union, &[("shared.ts", &line(5, "b"))]),
            last: changed(&union, &[("shared.ts", &line(5, "c"))]),
            base: union,
            path: "shared.ts",
        },
        Pair {
            row: "a new setting takes the file as a whole",
            with: changed(&plain, &[(".gitattributes", "shared.ts merge=binary\n")]),
            first: changed(&plain, &[("shared.ts", &line(1, "b"))]),
            last: changed(&plain, &[("shared.ts", &line(9, "c"))]),
            base: plain,
            path: "shared.ts",
        },
        Pair {
            row: "a setting inside a folder goes away",
            with: without(&inside, "sub/.gitattributes"),
            first: changed(&inside, &[("sub/shared.ts", &line(5, "b"))]),
            last: changed(&inside, &[("sub/shared.ts", &line(5, "c"))]),
            base: inside,
            path: "sub/shared.ts",
        },
        Pair {
            row: "one member deletes the file and the next one adds a file like it",
            with: without(&moved, "x.ts"),
            first: changed(&moved, &[("y.ts", &line(5, "b"))]),
            last: changed(&moved, &[("x.ts", &line(5, "c"))]),
            base: moved,
            path: "y.ts",
        },
    ]
}

#[test]
fn a_member_that_has_no_conflict_alone_with_the_last_one_is_not_the_proved_cause() -> Tested {
    if !sealed("a_member_that_has_no_conflict_alone_with_the_last_one_is_not_the_proved_cause")? {
        return Ok(());
    }
    let mut wrong = vec![];
    for (place, pair) in clean_pairs().into_iter().enumerate() {
        let root = scratch(&format!("batch-git-pair-{place}"))?;
        let mut commits = Commits::new(&root, "sha1")?;
        let base = commit(&mut commits, &[], &pair.base);
        let other = changed(&pair.base, &[("other.ts", "other\n")]);
        let after = changed(&pair.base, &[("after.ts", "after\n")]);
        for own in [&pair.with, &other, &pair.first, &pair.last, &after] {
            commit(&mut commits, &[base], own);
        }
        let ids = commits.ids()?;
        let given = [
            ready("with", &ids[1]),
            ready("other", &ids[2]),
            ready("first", &ids[3]),
            ready("last", &ids[4]),
            ready("after", &ids[5]),
        ];
        let (answer, _) = end_of(&root, &ids[base], &given)?;
        let with = one_of(&["with", "other", "first"], false)?;
        let wanted = vec![aside("last", &ids[4], &[pair.path], with)];
        note(&mut wrong, pair.row, asides(&answer), wanted);
        let (alone, _) = end_of(&root, &ids[base], &given[2..])?;
        note(&mut wrong, pair.row, asides(&alone), vec![]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// `first` conflicts with the base alone. Only the setting of `with` lets it join.
#[test]
fn a_member_that_cannot_stand_alone_on_the_base_is_not_the_proved_cause() -> Tested {
    if !sealed("a_member_that_cannot_stand_alone_on_the_base_is_not_the_proved_cause")? {
        return Ok(());
    }
    let root = scratch("batch-git-pair-none")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("shared", "old\n"), ("z", &nine(&[]))]);
    let here = changed(&old, &[("shared", "base\n")]);
    let start = commit(&mut commits, &[], &old);
    let base = commit(&mut commits, &[start], &here);
    let with = changed(&here, &[(".gitattributes", "shared merge=union\n")]);
    let first = changed(&old, &[("shared", "b\n"), ("z", &nine(&[(5, "b")]))]);
    let last = changed(&here, &[("z", &nine(&[(5, "c")]))]);
    for (parent, own) in [(base, with), (start, first), (base, last)] {
        commit(&mut commits, &[parent], &own);
    }
    let ids = commits.ids()?;
    let given = [
        ready("with", &ids[2]),
        ready("first", &ids[3]),
        ready("last", &ids[4]),
    ];
    let (answer, _) = end_of(&root, &ids[base], &given)?;
    let wanted = aside("last", &ids[4], &["z"], one_of(&["with", "first"], false)?);
    assert_eq!(asides(&answer), [wanted]);
    Ok(())
}

/// The base, then `other`, `first` and `last`; `first` can start from the older base.
fn true_pair(root: &Path, older: bool) -> Result<Vec<String>, Box<dyn Error>> {
    let mut commits = Commits::new(root, "sha1")?;
    let old = files(&[("shared", &nine(&[])), ("z", "old\n")]);
    let here = changed(&old, &[("z", "base\n")]);
    let start = commit(&mut commits, &[], &old);
    let base = commit(&mut commits, &[start], &here);
    let (from, own) = if older { (start, &old) } else { (base, &here) };
    let line = |word: &str| nine(&[(5, word)]);
    commit(&mut commits, &[base], &changed(&here, &[("other", "o\n")]));
    commit(
        &mut commits,
        &[from],
        &changed(own, &[("shared", &line("b"))]),
    );
    commit(
        &mut commits,
        &[base],
        &changed(&here, &[("shared", &line("c"))]),
    );
    commit(
        &mut commits,
        &[base],
        &changed(&here, &[("shared", &line("b"))]),
    );
    Ok(commits.ids()?.split_off(1))
}

#[test]
fn a_true_pair_keeps_its_proved_cause_and_costs_one_join_more_or_two_from_an_older_base() -> Tested
{
    if !sealed(
        "a_true_pair_keeps_its_proved_cause_and_costs_one_join_more_or_two_from_an_older_base",
    )? {
        return Ok(());
    }
    let test =
        "a_true_pair_keeps_its_proved_cause_and_costs_one_join_more_or_two_from_an_older_base";
    if let (Some(root), Ok(ids)) = (std::env::var_os("PAIR_ROOT"), std::env::var("PAIR_IDS")) {
        let ids: Vec<&str> = ids.split(' ').collect();
        let given = [
            ready("other", ids[1]),
            ready("first", ids[2]),
            ready("last", ids[3]),
        ];
        let (answer, mut batch) = end_of(Path::new(&root), ids[0], &given)?;
        let wanted = aside("last", ids[3], &["shared"], With::Member("first".into()));
        assert_eq!(asides(&answer), [wanted]);
        assert_eq!(batch.answer()?, answer, "again");
        assert_eq!(
            batch.facts().joins.len(),
            5,
            "the decision sees no join of a pair"
        );
        return Ok(());
    }
    for (older, more) in [(false, 1), (true, 2)] {
        let dir = scratch(&format!("batch-git-pair-true-{older}"))?;
        let root = dir.join("repo");
        let ids = true_pair(&root, older)?;
        let set = [
            ("PAIR_ROOT", &*shown(&root)),
            ("PAIR_IDS", &ids[..4].join(" ")),
        ];
        let starts = git_starts(test, &dir, &set)?;
        let joins: Vec<_> = starts
            .iter()
            .filter(|start| start.contains(" merge-tree "))
            .collect();
        // The walk makes three joins, and `last` joins the base and the tree with `other`.
        assert_eq!(joins.len(), 5 + more, "{joins:#?}");
        let tree = |place: usize| tree_of(&root, &ids[place]);
        let pair = format!(" {} {}", tree(4)?, tree(3)?);
        assert!(joins[4 + more].ends_with(&pair), "{joins:#?}");
    }
    Ok(())
}

#[test]
fn a_join_of_a_pair_that_git_cannot_make_is_a_fault_of_the_last_member() -> Tested {
    if !sealed("a_join_of_a_pair_that_git_cannot_make_is_a_fault_of_the_last_member")? {
        return Ok(());
    }
    let root = scratch("batch-git-pair-lost")?;
    let ids = true_pair(&root, false)?;
    let given = [
        ready("other", &ids[1]),
        ready("first", &ids[2]),
        ready("last", &ids[3]),
    ];
    let mut batch = read(&root, &ids[0], &given)?;
    let Answer::Check { tree, .. } = batch.answer()? else {
        return Err("no check".into());
    };
    batch.checked(&tree, Checked::Passed);
    let first = tree_of(&root, &ids[2])?;
    let (folder, rest) = first.split_at_checked(2).ok_or("short id")?;
    let stored = root.join(".git/objects").join(folder).join(rest);
    fs::rename(&stored, root.join("away"))?;
    assert_eq!(
        batch.answer().err(),
        Some(Fault::NotJoined(Commit::Member(3)))
    );
    fs::rename(root.join("away"), &stored)?;
    let wanted = aside("last", &ids[3], &["shared"], With::Member("first".into()));
    assert_eq!(asides(&batch.answer()?), [wanted]);
    Ok(())
}

/// The ids of the base and of each member; a member with `true` starts from the older base.
fn batch_ids(
    root: &Path,
    old: &Files,
    base: &Files,
    members: &[(bool, Files)],
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut commits = Commits::new(root, "sha1")?;
    let start = commit(&mut commits, &[], old);
    let here = commit(&mut commits, &[start], base);
    for (older, own) in members {
        commit(&mut commits, &[if *older { start } else { here }], own);
    }
    Ok(commits.ids()?.split_off(here))
}

/// In `p` and `q` a setting of the base keeps both texts. In `r` and `s` two texts are a conflict.
fn with_setting() -> Files {
    let plain = nine(&[]);
    files(&[
        (".gitattributes", "p merge=union\nq merge=union\n"),
        ("k", "k\n"),
        ("p", &plain),
        ("q", &plain),
        ("r", &plain),
        ("s", &plain),
    ])
}

fn edits(from: &Files, paths: &[&str], word: &str) -> Files {
    let text = nine(&[(5, word)]);
    let list: Vec<(&str, &str)> = paths.iter().map(|path| (*path, text.as_str())).collect();
    changed(from, &list)
}

#[test]
fn no_cause_is_proved_when_an_earlier_setting_makes_a_part_of_the_conflict() -> Tested {
    if !sealed("no_cause_is_proved_when_an_earlier_setting_makes_a_part_of_the_conflict")? {
        return Ok(());
    }
    let old = with_setting();
    let mut without = old.clone();
    without.remove(".gitattributes");
    let away = |base: &Files| {
        let mut own = base.clone();
        own.remove(".gitattributes");
        own
    };
    let moved = changed(&old, &[("k", "base\n")]);
    let base_r = edits(&old, &["r"], "base");
    let base_p = edits(&old, &["p"], "base");
    let base_s = edits(&old, &["s"], "base");
    let mut no_r = base_r.clone();
    no_r.remove("r");
    let base_pr = edits(&old, &["p", "r"], "base");
    let base_ps = edits(&old, &["p", "s"], "base");
    let with_sub = changed(&old, &[("sub/r", &nine(&[]))]);
    let mut wrong = vec![];
    for (place, (row, base, members, paths, names, with_base)) in [
        (
            "two members, and no pair has a conflict alone",
            &old,
            vec![
                (false, without.clone()),
                (false, edits(&old, &["p"], "b")),
                (false, edits(&old, &["q"], "c")),
                (false, edits(&old, &["p", "q"], "last")),
            ],
            vec!["p", "q"],
            vec!["m1", "m2", "m3"],
            false,
        ),
        (
            "two members, and only the first pair has a conflict alone",
            &old,
            vec![
                (false, without.clone()),
                (false, edits(&old, &["r"], "b")),
                (false, edits(&old, &["q"], "c")),
                (false, edits(&old, &["r", "q"], "last")),
            ],
            vec!["q", "r"],
            vec!["m1", "m2", "m3"],
            false,
        ),
        (
            "the base in one file, and a member that has no conflict of its own",
            &base_r,
            vec![
                (false, away(&base_r)),
                (false, edits(&base_r, &["p"], "b")),
                (true, edits(&old, &["p", "r"], "last")),
            ],
            vec!["p", "r"],
            vec!["m1", "m2"],
            true,
        ),
        (
            "the base alone, and it has no conflict of its own",
            &base_p,
            vec![(false, away(&base_p)), (true, edits(&old, &["p"], "last"))],
            vec!["p"],
            vec!["m1"],
            true,
        ),
        (
            "one member, and the base moved in another file",
            &moved,
            vec![
                (false, away(&moved)),
                (false, edits(&moved, &["p"], "b")),
                (true, edits(&old, &["p"], "last")),
            ],
            vec!["p"],
            vec!["m1", "m2"],
            true,
        ),
        (
            "one member, and its pair has only the conflict of the base",
            &base_s,
            vec![
                (false, without.clone()),
                (false, edits(&base_s, &["p"], "b")),
                (true, edits(&old, &["p", "s"], "last")),
            ],
            vec!["p"],
            vec!["m1", "m2"],
            true,
        ),
        (
            "one member, and its pair has a conflict only in a path that is not reported",
            &with_sub,
            vec![
                (false, away(&with_sub)),
                (false, edits(&with_sub, &["p", "sub/r"], "b")),
                (
                    false,
                    changed(&with_sub, &[("sub/.gitattributes", "r merge=union\n")]),
                ),
                (false, edits(&with_sub, &["p", "sub/r"], "last")),
            ],
            vec!["p"],
            vec!["m1", "m2", "m3"],
            false,
        ),
        (
            "one member, and its pair has a conflict in one of the two reported paths",
            &old,
            vec![
                (false, without.clone()),
                (false, edits(&old, &["p", "r"], "b")),
                (false, edits(&old, &["p", "r"], "last")),
            ],
            vec!["p", "r"],
            vec!["m1", "m2"],
            false,
        ),
        (
            "two members, each with a conflict alone, and no pair has the one in `p`",
            &old,
            vec![
                (false, without.clone()),
                (false, edits(&old, &["p", "r"], "b")),
                (false, edits(&old, &["s"], "c")),
                (false, edits(&old, &["p", "r", "s"], "last")),
            ],
            vec!["p", "r", "s"],
            vec!["m1", "m2", "m3"],
            false,
        ),
        (
            "one member that has a conflict with the base in the reported path",
            &base_r,
            vec![
                (
                    false,
                    changed(&base_r, &[(".gitattributes", "r merge=union\n")]),
                ),
                (true, edits(&old, &["r"], "b")),
                (false, no_r),
            ],
            vec!["r"],
            vec!["m1", "m2"],
            false,
        ),
        (
            "the base alone, and it has a conflict in one of the two reported paths",
            &base_pr,
            vec![
                (false, away(&base_pr)),
                (true, edits(&old, &["p", "r"], "last")),
            ],
            vec!["p", "r"],
            vec!["m1"],
            true,
        ),
        (
            "the base alone, and it has a conflict only in a path that is not reported",
            &base_ps,
            vec![
                (false, edits(&away(&base_ps), &["s"], "last")),
                (true, edits(&old, &["p", "s"], "last")),
            ],
            vec!["p"],
            vec!["m1"],
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let root = scratch(&format!("batch-git-setting-cause-{place}"))?;
        let ids = batch_ids(&root, &old, base, &members)?;
        let own_names: Vec<String> = (1..ids.len()).map(|own| format!("m{own}")).collect();
        let given: Vec<_> = own_names
            .iter()
            .zip(&ids[1..])
            .map(|(name, head)| ready(name, head))
            .collect();
        let (answer, _) = end_of(&root, &ids[0], &given)?;
        let last = given.last().ok_or("no member")?;
        let wanted = aside(last.name, last.head, &paths, one_of(&names, with_base)?);
        note(&mut wrong, row, asides(&answer), vec![wanted]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// Each row has a named member with no reported path of its own: its pair has no conflict, only one
/// in a path that is not reported, or only the one that the base alone has.
#[test]
fn a_member_with_no_reported_path_of_its_own_is_no_proved_cause() -> Tested {
    if !sealed("a_member_with_no_reported_path_of_its_own_is_no_proved_cause")? {
        return Ok(());
    }
    let setting = |words: &[(usize, &str)]| (".gitattributes", nine(words));
    let union = (1, "r merge=union");
    let texts = |own: &[(&str, String)]| -> Files {
        let list = own.iter().map(|(path, text)| (*path, text.as_str()));
        files(&list.collect::<Vec<_>>())
    };
    let start = |z: bool| {
        let mut all = texts(&[setting(&[union]), ("p", nine(&[])), ("r", nine(&[]))]);
        all.extend(z.then(|| ("z".to_owned(), nine(&[]))));
        all
    };
    let line = |from: &Files, path: &str, words: &[(usize, &str)]| {
        let mut all = from.clone();
        all.insert(path.into(), nine(words));
        all
    };
    let probe = |z: bool| {
        let old = start(z);
        let mut base = line(&old, "r", &[(1, "base")]);
        let mut second = line(&base, "r", &[(1, "base"), (9, "m2")]);
        let mut last = line(&line(&old, "p", &[(5, "last")]), "r", &[(9, "last")]);
        let mut late = "r merge".to_owned();
        if z {
            base = line(&base, "z", &[(1, "base")]);
            second = line(&second, "z", &[(1, "base"), (9, "m2")]);
            last = line(&last, "z", &[(9, "last")]);
            late += "\nz merge=union";
        }
        let binary = [union, (5, "r merge=binary")];
        let members = vec![
            (false, line(&base, ".gitattributes", &[union, (9, &late)])),
            (
                false,
                line(&line(&base, ".gitattributes", &binary), "p", &[(5, "m1")]),
            ),
            (false, second),
            (true, last),
        ];
        (old, base, members)
    };
    let renamed = |from: &Files, to: &str| {
        let mut all = from.clone();
        all.remove("a");
        all.insert(to.into(), nine(&[]));
        all
    };
    let old = texts(&[
        (".gitattributes", "b merge=union\n".into()),
        ("a", nine(&[])),
        ("s", nine(&[])),
    ]);
    let base = line(&old, "s", &[(5, "base")]);
    let members = vec![
        (false, changed(&base, &[(".gitattributes", "")])),
        (false, changed(&base, &[("b", "own\n")])),
        (false, renamed(&base, "c")),
        (true, line(&renamed(&old, "b"), "s", &[(5, "last")])),
    ];
    let (plain, other) = (probe(false), probe(true));
    let mut wrong = vec![];
    for (place, (row, (old, base, members), paths, with_base)) in [
        ("no conflict", plain, vec!["p", "r"], false),
        ("only a path not reported", other, vec!["p", "r"], false),
        (
            "only the path of the base",
            (old, base, members),
            vec!["a", "b", "c", "s"],
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let root = scratch(&format!("batch-git-no-share-{place}"))?;
        let ids = batch_ids(&root, &old, &base, &members)?;
        let names = ["m0", "m1", "m2", "last"];
        let given: Vec<_> = names
            .iter()
            .zip(&ids[1..])
            .map(|(name, head)| ready(name, head))
            .collect();
        let (_, mut batch) = end_of(&root, &ids[0], &given)?;
        let on_base = Join {
            onto: tree_of(&root, &ids[0])?,
            member: batch.members()[3].branch.clone(),
        };
        if let Some(Joined::Tree(tree)) = batch.facts().joins.get(&on_base).cloned() {
            batch.checked(&tree, Checked::Passed);
        }
        let wanted = aside("last", &ids[4], &paths, one_of(&names[..3], with_base)?);
        note(&mut wrong, row, asides(&batch.answer()?), vec![wanted]);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// The decision leaves out a base on which the member passed alone. So does the reader.
#[test]
fn a_base_on_which_the_last_member_passed_alone_is_no_possible_cause() -> Tested {
    if !sealed("a_base_on_which_the_last_member_passed_alone_is_no_possible_cause")? {
        return Ok(());
    }
    let old = with_setting();
    let moved = changed(&old, &[("k", "base\n")]);
    let mut away = moved.clone();
    away.remove(".gitattributes");
    let root = scratch("batch-git-setting-passed")?;
    let members = [
        (false, away),
        (false, edits(&moved, &["p"], "b")),
        (true, edits(&old, &["p"], "last")),
        (false, edits(&moved, &["p"], "last")),
    ];
    let ids = batch_ids(&root, &old, &moved, &members)?;
    let given = [
        ready("m1", &ids[1]),
        ready("m2", &ids[2]),
        ready("m3", &ids[3]),
    ];
    for (result, with_base) in [
        (Checked::Passed, false),
        (
            Checked::Failed {
                jobs: vec!["types".into()],
            },
            true,
        ),
    ] {
        let mut batch = read(&root, &ids[0], &given)?;
        batch.checked(&tree_of(&root, &ids[4])?, result);
        let mut answer = batch.answer()?;
        if let Answer::Check { tree, .. } = answer {
            batch.checked(&tree, Checked::Passed);
            answer = batch.answer()?;
        }
        let with = one_of(&["m1", "m2"], with_base)?;
        assert_eq!(asides(&answer), [aside("m3", &ids[3], &["p"], with)]);
    }
    Ok(())
}

#[test]
fn a_true_list_of_causes_stays_and_costs_one_join_more_for_each_member_in_it() -> Tested {
    if !sealed("a_true_list_of_causes_stays_and_costs_one_join_more_for_each_member_in_it")? {
        return Ok(());
    }
    let test = "a_true_list_of_causes_stays_and_costs_one_join_more_for_each_member_in_it";
    let old = with_setting();
    let other = |base: &Files| (false, changed(base, &[("other", "o\n")]));
    let base_s = edits(&old, &["s"], "base");
    let deep = changed(&old, &[("sub/x/s", &nine(&[]))]);
    let base_deep = edits(&deep, &["sub/x/s"], "base");
    let with_r = edits(&base_deep, &["r"], "b");
    let rows = [
        (
            &old,
            vec![
                other(&old),
                (false, edits(&old, &["r"], "b")),
                (false, edits(&old, &["s"], "c")),
                (false, edits(&old, &["r", "s"], "last")),
            ],
            ["r", "s"],
            Proved::new(vec!["m2".into(), "m3".into()], false).ok_or("no cause")?,
            // Four joins of the walk and three of the last member onto the trees before.
            7 + 2,
        ),
        (
            &base_s,
            vec![
                other(&base_s),
                (false, edits(&base_s, &["r"], "b")),
                (true, edits(&old, &["r", "s"], "last")),
            ],
            ["r", "s"],
            Proved::new(vec!["m2".into()], true).ok_or("no cause")?,
            // Three joins of the walk and two of the last member. The base needs no more.
            5 + 1,
        ),
        // The setting of m2 hides the conflict of the base from the pair, and m1 stops that setting.
        (
            &base_deep,
            vec![
                (
                    false,
                    changed(&base_deep, &[("sub/x/.gitattributes", "s merge\n")]),
                ),
                (
                    false,
                    changed(&with_r, &[("sub/.gitattributes", "x/s merge=union\n")]),
                ),
                (true, edits(&deep, &["r", "sub/x/s"], "last")),
            ],
            ["r", "sub/x/s"],
            Proved::new(vec!["m2".into()], true).ok_or("no cause")?,
            5 + 1,
        ),
    ];
    for (place, (base, members, paths, cause, count)) in rows.into_iter().enumerate() {
        if let (Some(root), Ok(ids), Ok(row)) = (
            std::env::var_os("LIST_ROOT"),
            std::env::var("LIST_IDS"),
            std::env::var("LIST_ROW"),
        ) {
            if row != place.to_string() {
                continue;
            }
            let ids: Vec<&str> = ids.split(' ').collect();
            let names: Vec<String> = (1..ids.len()).map(|own| format!("m{own}")).collect();
            let given: Vec<_> = names
                .iter()
                .zip(&ids[1..])
                .map(|(name, head)| ready(name, head))
                .collect();
            let (answer, mut batch) = end_of(Path::new(&root), ids[0], &given)?;
            let last = given.last().ok_or("no member")?;
            let wanted = aside(last.name, last.head, &paths, With::Each(cause));
            assert_eq!(asides(&answer), [wanted]);
            assert_eq!(batch.answer()?, answer, "again");
            return Ok(());
        }
        let dir = scratch(&format!("batch-git-list-true-{place}"))?;
        let root = dir.join("repo");
        let ids = batch_ids(&root, &old, base, &members)?;
        let set = [
            ("LIST_ROOT", &*shown(&root)),
            ("LIST_IDS", &ids.join(" ")),
            ("LIST_ROW", &place.to_string()),
        ];
        let starts = git_starts(test, &dir, &set)?;
        let joins = starts.iter().filter(|start| start.contains(" merge-tree "));
        assert_eq!(joins.count(), count, "row {place}");
    }
    Ok(())
}

/// m1 to m5 go `T1`, `T2`, `T3`, `T1`, `T2`. In `T3` both lines of `shared` stay, so m1 is not proved.
#[test]
fn a_walk_that_repeats_a_step_joins_the_tree_between_and_proves_no_cause() -> Tested {
    if !sealed("a_walk_that_repeats_a_step_joins_the_tree_between_and_proves_no_cause")? {
        return Ok(());
    }
    let root = scratch("batch-git-repeat")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = files(&[("shared", "old\n")]);
    let both = (".gitattributes", "shared merge=union\n");
    let (a, b) = (("shared", "a\n"), ("b", "b\n"));
    let third = commit(&mut commits, &[], &changed(&old, &[a, b, both]));
    let base = commit(&mut commits, &[third], &old);
    for (parent, own) in [
        (base, changed(&old, &[a])),
        (base, changed(&old, &[b])),
        (base, changed(&old, &[both])),
        (third, changed(&old, &[a])),
        (base, changed(&old, &[b])),
        (base, changed(&old, &[("shared", "c\n")])),
    ] {
        commit(&mut commits, &[parent], &own);
    }
    let ids = commits.ids()?;
    let names = ["m1", "m2", "m3", "m4", "m5", "m6"];
    let given: Vec<_> = names
        .iter()
        .zip(&ids[base + 1..])
        .map(|(name, head)| ready(name, head))
        .collect();
    let (answer, batch) = end_of(&root, &ids[base], &given)?;
    let wanted = aside(
        "m6",
        given[5].head,
        &["shared"],
        one_of(&names[..5], false)?,
    );
    assert_eq!(asides(&answer), [wanted]);
    let between = Join {
        onto: tree_of(&root, &ids[third])?,
        member: batch.members()[5].branch.clone(),
    };
    let joined = batch.facts().joins.get(&between);
    assert!(matches!(joined, Some(Joined::Tree(_))), "{joined:?}");
    Ok(())
}

#[test]
fn no_attribute_file_of_the_person_or_the_machine_takes_part() -> Tested {
    if !sealed("no_attribute_file_of_the_person_or_the_machine_takes_part")? {
        return Ok(());
    }
    if let (Some(root), Ok(given)) = (std::env::var_os("OWN_ROOT"), std::env::var("OWN_IDS")) {
        let ids: Vec<&str> = given.split(' ').collect();
        let given = [ready("a", ids[1]), ready("c", ids[2])];
        let (answer, _) = end_of(Path::new(&root), ids[0], &given)?;
        let wanted = aside("c", ids[2], &["union.ts"], With::Member("a".into()));
        assert_eq!(asides(&answer), [wanted]);
        return Ok(());
    }
    let dir = scratch("batch-git-person")?;
    let root = dir.join("repo");
    let mut commits = Commits::new(&root, "sha1")?;
    let base = commit(&mut commits, &[], &files(&[("union.ts", "old\n")]));
    for word in ["a\n", "c\n"] {
        commit(&mut commits, &[base], &files(&[("union.ts", word)]));
    }
    let ids = commits.ids()?;
    fs::create_dir_all(dir.join(".config/git"))?;
    fs::write(dir.join(".config/git/attributes"), "* merge=union\n")?;
    let template = dir.join("template");
    fs::create_dir_all(template.join("info"))?;
    fs::write(template.join("info/attributes"), "* merge=union\n")?;
    let machine = dir.join("machine");
    let found = std::process::Command::new("sh")
        .args(["-c", "command -v git"])
        .output()?;
    let real = String::from_utf8(found.stdout)?;
    let wrapper = dir.join("git");
    // Git itself says which attribute file of the machine it reads for each join.
    let script = format!(
        "#!/bin/sh\nexport GIT_TEMPLATE_DIR='{2}'\ncase \" $* \" in *' merge-tree '*) echo \"join $('{0}' var GIT_ATTR_SYSTEM)\" >> '{1}';; esac\nexec '{0}' \"$@\"\n",
        real.trim(),
        shown(&machine),
        shown(&template)
    );
    program_file(&wrapper, &script)?;
    let child = child("no_attribute_file_of_the_person_or_the_machine_takes_part")?
        .env(
            "PATH",
            format!("{}:{}", shown(&dir), std::env::var("PATH")?),
        )
        .env("HOME", &dir)
        .env("OWN_ROOT", &root)
        .env("OWN_IDS", ids.join(" "))
        .output()?;
    assert!(child.status.success(), "{child:?}");
    let machine = fs::read_to_string(machine)?;
    assert!(
        !machine.is_empty() && machine.lines().all(|line| line == "join "),
        "{machine}"
    );
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Own {
    ThisBase,
    OlderBase,
    OlderBaseInConflict,
}

const OWN: [Own; 3] = [Own::ThisBase, Own::OlderBase, Own::OlderBaseInConflict];
const PAIRS: [(usize, usize); 3] = [(0, 1), (0, 2), (1, 2)];

/// Three members. Each pair changes one file of its own, in the same line or far apart; so does each member with the base.
#[derive(Debug, Clone, Copy)]
struct Story {
    own: [Own; 3],
    pairs: [bool; 3],
}

impl Story {
    fn all() -> Vec<Story> {
        let mut all = vec![];
        for own in 0..27 {
            for pairs in 0..8 {
                all.push(Story {
                    own: [OWN[own / 9], OWN[own / 3 % 3], OWN[own % 3]],
                    pairs: [0, 1, 2].map(|bit| pairs >> bit & 1 == 1),
                });
            }
        }
        all
    }

    /// The text of each file when the base moved or not, and when the given members are in.
    fn files(&self, moved: bool, inside: &[usize]) -> Files {
        let words = ["a", "b", "c"];
        let mut all = Files::new();
        for ((first, last), same_line) in PAIRS.into_iter().zip(self.pairs) {
            let mut lines = vec![];
            if inside.contains(&first) {
                lines.push((1, words[first]));
            }
            if inside.contains(&last) {
                lines.push((if same_line { 1 } else { 9 }, words[last]));
            }
            all.insert(format!("pair-{first}-{last}.ts"), nine(&lines));
        }
        for (place, own) in self.own.into_iter().enumerate() {
            let mut lines = vec![];
            if moved {
                lines.push((1, "base"));
            }
            if inside.contains(&place) {
                let same_line = own == Own::OlderBaseInConflict;
                lines.push((if same_line { 1 } else { 9 }, words[place]));
            }
            all.insert(format!("base-{place}.ts"), nine(&lines));
        }
        all
    }

    /// The members that stay, and the members that go out.
    fn end(&self) -> (Vec<usize>, Vec<Out>) {
        let (mut kept, mut out) = (vec![], vec![]);
        for last in 0..3 {
            let clash = |first: &usize| {
                let pair = PAIRS.iter().position(|pair| *pair == (*first, last));
                pair.is_some_and(|place| self.pairs[place])
            };
            let by: Vec<usize> = kept.iter().copied().filter(clash).collect();
            let base = self.own[last] == Own::OlderBaseInConflict;
            if by.is_empty() && !base {
                kept.push(last);
                continue;
            }
            let own = base.then(|| format!("base-{last}.ts"));
            let pairs = by.iter().map(|first| format!("pair-{first}-{last}.ts"));
            out.push((last, own.into_iter().chain(pairs).collect(), by, base));
        }
        (kept, out)
    }
}

/// A join that Git makes for the test, not for the reader.
fn joined_by_git(
    root: &Path,
    base: &str,
    onto: &str,
    head: &str,
) -> Result<Joined, Box<dyn Error>> {
    let from = String::from_utf8(git(root, &["merge-base", base, head])?)?;
    let done = own_git(root)
        .args(["merge-tree", "--write-tree", "--name-only", "--no-messages"])
        .args(["-z", &format!("--merge-base={}", from.trim()), onto, head])
        .output()?;
    let text = String::from_utf8(done.stdout.clone())?;
    let mut parts = text.split_terminator('\0').map(str::to_owned);
    match (done.status.code(), parts.next()) {
        (Some(0), Some(tree)) => Ok(Joined::Tree(tree)),
        (Some(1), Some(_)) => Ok(Joined::Conflict {
            paths: parts.filter(|path| !path.is_empty()).collect(),
        }),
        _ => Err(format!("{done:?}").into()),
    }
}

/// Whether each named cause has a reported path of its own and each reported path is of a named
/// cause. `None` for an answer that names no proved cause of a conflict.
fn stands(
    root: &Path,
    base: &str,
    given: &[Ready],
    one: &Aside,
) -> Result<Option<bool>, Box<dyn Error>> {
    let (names, with_base) = match &one.with {
        With::Base => (vec![], true),
        With::Member(name) => (vec![name.clone()], false),
        With::Each(causes) => (causes.members().to_vec(), causes.base()),
        With::OneOf(_) => return Ok(None),
    };
    let Cause::Paths(reported) = &one.cause else {
        return Ok(None);
    };
    let in_conflict = |onto: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(match joined_by_git(root, base, onto, &one.member.head)? {
            Joined::Tree(_) => vec![],
            Joined::Conflict { paths } => paths,
        })
    };
    let of_base = in_conflict(base)?;
    let mut shares = vec![];
    for name in names {
        let cause = given.iter().find(|own| own.name == name).ok_or("no name")?;
        let mut share = match joined_by_git(root, base, base, cause.head)? {
            Joined::Tree(tree) => in_conflict(&tree)?,
            Joined::Conflict { .. } => vec![],
        };
        share.retain(|path| !of_base.contains(path));
        shares.push(share);
    }
    shares.extend(with_base.then_some(of_base));
    let of_cause = |path: &String| shares.iter().any(|share| share.contains(path));
    let has_own = |share: &Vec<String>| share.iter().any(|path| reported.contains(path));
    Ok(Some(
        shares.iter().all(has_own) && reported.iter().all(of_cause),
    ))
}

#[test]
fn every_story_of_three_members_ends_with_the_members_the_tree_and_the_causes_of_the_story()
-> Tested {
    if !sealed(
        "every_story_of_three_members_ends_with_the_members_the_tree_and_the_causes_of_the_story",
    )? {
        return Ok(());
    }
    let names = ["a", "b", "c"];
    let root = scratch("batch-git-stories")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let stories = Story::all();
    let mut places = vec![];
    for story in &stories {
        let old = commit(&mut commits, &[], &story.files(false, &[]));
        let base = commit(&mut commits, &[old], &story.files(true, &[]));
        let heads = [0, 1, 2].map(|place| {
            let here = story.own[place] == Own::ThisBase;
            let parent = if here { base } else { old };
            commit(&mut commits, &[parent], &story.files(here, &[place]))
        });
        let (kept, _) = story.end();
        let whole = commit(&mut commits, &[base], &story.files(true, &kept));
        places.push((base, heads, whole));
    }
    let ids = commits.ids()?;
    let judge = |(story, (base, heads, whole)): (&Story, &(usize, [usize; 3], usize))| {
        let given: Vec<_> = names
            .iter()
            .zip(heads)
            .map(|(name, head)| ready(name, &ids[*head]))
            .collect();
        let (answer, _) = end_of(&root, &ids[*base], &given).map_err(|error| error.to_string())?;
        let (kept, out) = story.end();
        let mut set_aside = vec![];
        for (last, paths, by, with_base) in out {
            let members: Vec<String> = by.iter().map(|place| names[*place].into()).collect();
            let with = match (members.as_slice(), with_base) {
                ([], _) => With::Base,
                ([one], false) => With::Member(one.clone()),
                _ => With::Each(Proved::new(members, with_base).ok_or("no cause")?),
            };
            let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
            set_aside.push(aside(names[last], given[last].head, &paths, with));
        }
        let kept: Vec<_> = kept.iter().map(|place| given[*place]).collect();
        let tree = |place: usize| tree_of(&root, &ids[place]).map_err(|error| error.to_string());
        let wanted = if kept.is_empty() {
            Answer::Nothing { aside: set_aside }
        } else {
            review(&tree(*base)?, &tree(*whole)?, &kept, set_aside)
        };
        let mut judged = 0;
        for one in asides(&answer) {
            match stands(&root, &ids[*base], &given, &one).map_err(|error| error.to_string())? {
                Some(false) => return Err(format!("{story:?}: no proof of {one:#?}")),
                Some(true) => judged += 1,
                None => {}
            }
        }
        if answer == wanted {
            Ok(judged)
        } else {
            Err(format!("{story:?}: {answer:#?}, not {wanted:#?}"))
        }
    };
    let rows: Vec<_> = stories.iter().zip(&places).collect();
    assert_eq!(rows.len(), 216);
    let ends: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let runs: Vec<_> = rows
            .chunks(54)
            .map(|part| {
                scope.spawn(move || -> Vec<Result<usize, String>> {
                    part.iter().map(|row| judge(*row)).collect()
                })
            })
            .collect();
        runs.into_iter()
            .flat_map(|run| {
                run.join()
                    .unwrap_or_else(|_| vec![Err("a thread stopped".into())])
            })
            .collect()
    });
    let wrong: Vec<_> = ends.iter().filter_map(|end| end.as_ref().err()).collect();
    let first = &wrong[..wrong.len().min(2)];
    assert!(wrong.is_empty(), "{} stories: {first:#?}", wrong.len());
    let judged: usize = ends.iter().flatten().sum();
    assert_eq!(judged, 336, "each proved cause is judged");
    Ok(())
}

/// The whole text of a fault and the next kind; a new kind does not compile here before it has its text.
fn sentence_and_next(fault: Fault) -> (String, Option<Fault>) {
    let member = Commit::Member(1);
    let who = |commit: Commit| match commit {
        Commit::Base => "the base commit".to_owned(),
        Commit::Member(place) => format!("the head of member {place}"),
    };
    match fault {
        Fault::NoGit => (
            "the program cannot start git; put a git that starts, from outside this folder, first on PATH and run again".into(),
            Some(Fault::NoFolder),
        ),
        Fault::NoFolder => (
            "the program cannot make its temporary folder; set TMPDIR to a folder with space that the program can write to, and run again".into(),
            Some(Fault::NotPrepared),
        ),
        Fault::NotPrepared => (
            "git cannot make an empty repository in the folder for temporary files; `git init --bare --object-format=sha1` in a new folder there shows the reason".into(),
            Some(Fault::NoRepository),
        ),
        Fault::NoRepository => (
            "there is no git repository here that the program can open; give the folder of a repository, with the rights to enter and read it, and run again".into(),
            Some(Fault::Refused),
        ),
        Fault::Refused => (
            "git refuses the repository in this folder; `git status` there shows the reason, or no fault when git trusts the folder only through an environment variable: then put safe.directory into a settings file of git and run again".into(),
            Some(Fault::BadCommit(Commit::Base)),
        ),
        Fault::BadCommit(commit) => (
            format!("{} is not named by 40 or 64 lower-case hex digits", who(commit)),
            Some(Fault::NotLocal(member)),
        ),
        Fault::NotLocal(commit) => (
            format!("git reads no commit by the id of {}; if the id is not the whole id of a commit, give that id; if the clone does not have the commit, fetch it; if the object is damaged, make a new whole clone; then run again", who(commit)),
            Some(Fault::NoMergeBase(member)),
        ),
        Fault::NoMergeBase(commit) => (
            format!("{} and the base commit share no commit", who(commit)),
            Some(Fault::SeveralMergeBases(member)),
        ),
        Fault::SeveralMergeBases(commit) => (
            format!("{} and the base commit have more than one merge base", who(commit)),
            Some(Fault::Unread(member)),
        ),
        Fault::Unread(commit) => (
            format!("git cannot read every commit and tree for {}; if the clone does not hold the whole history, fetch it; if an object is missing or damaged, make a new whole clone; then run again", who(commit)),
            Some(Fault::NotJoined(member)),
        ),
        Fault::NotJoined(commit) => (
            format!("git cannot join {}; if git is older than 2.45, update it; if an object is missing or damaged, make a new whole clone; if git cannot write to the objects of the clone, give it the rights and the space; then run again", who(commit)),
            None,
        ),
    }
}

/// A repository, two commits to read in it, and what a row does to them.
struct Broken {
    dir: PathBuf,
    root: PathBuf,
    ids: BTreeMap<&'static str, String>,
    base: String,
    head: String,
    set: Vec<(&'static str, String)>,
    locked: Vec<PathBuf>,
    outside: TempFolder,
}

impl Broken {
    /// `start` is the merge base of `base` and `head`; `late` has one commit more on the way.
    fn new(name: &str) -> Result<Broken, Box<dyn Error>> {
        let dir = scratch(name)?;
        let root = dir.join("repo");
        let mut commits = Commits::new(&root, "sha1")?;
        let own = |a: &str, both: &str, d: &str, e: &str| {
            files(&[("a", a), ("both", both), ("d/x", d), ("e/y", e)])
        };
        let old = nine(&[]);
        let before = commit(&mut commits, &[], &own("before\n", &old, "x\n", "y\n"));
        let start = commit(&mut commits, &[before], &own("a\n", &old, "x\n", "y\n"));
        let of_base = own("base\n", &nine(&[(1, "base")]), "base\n", "y\n");
        let base = commit(&mut commits, &[start], &of_base);
        let of_head = own("a\n", &nine(&[(9, "head")]), "x\n", "head\n");
        let head = commit(&mut commits, &[start], &of_head);
        let between = commit(&mut commits, &[start], &own("way\n", &old, "x\n", "y\n"));
        let late = commit(&mut commits, &[between], &of_head);
        let other = commit(&mut commits, &[], &of_head);
        let cross = commit(&mut commits, &[base, head], &of_head);
        let crossed = commit(&mut commits, &[head, base], &of_base);
        let ids = commits.ids()?;
        let named = [
            ("before", before),
            ("start", start),
            ("base", base),
            ("head", head),
            ("between", between),
            ("late", late),
            ("other", other),
            ("cross", cross),
            ("crossed", crossed),
        ];
        let ids: BTreeMap<_, _> = named.map(|(name, place)| (name, ids[place].clone())).into();
        let outside = TempFolder::create("hard-eng-outside").map_err(|error| error.0)?;
        let above = outside.path().ancestors();
        let above = above.filter(|folder| folder.join(".git").exists());
        assert_eq!(above.count(), 0, "set TMPDIR to a folder in no repository");
        Ok(Broken {
            base: ids["base"].clone(),
            head: ids["head"].clone(),
            dir,
            root,
            ids,
            set: vec![],
            locked: vec![],
            outside,
        })
    }

    fn head(&mut self, name: &str) {
        self.head = self.ids[name].clone();
    }

    /// The file of an object, such as `start:d` or `between`.
    fn stored(&self, object: &str) -> Result<PathBuf, Box<dyn Error>> {
        let (commit, path) = object.split_once(':').unwrap_or((object, ""));
        let name = match (object.contains(':'), path) {
            (false, _) => self.ids[commit].clone(),
            (true, "") => format!("{}^{{tree}}", self.ids[commit]),
            (true, path) => format!("{}:{path}", self.ids[commit]),
        };
        let id = String::from_utf8(git(&self.root, &["rev-parse", "--verify", &name])?)?;
        let (folder, rest) = id.trim().split_at_checked(2).ok_or("short id")?;
        Ok(self.root.join(".git/objects").join(folder).join(rest))
    }

    fn lose(&mut self, object: &str) -> Tested {
        Ok(fs::remove_file(self.stored(object)?)?)
    }

    fn damage(&mut self, object: &str) -> Tested {
        let file = self.stored(object)?;
        fs::remove_file(&file)?;
        Ok(fs::write(file, "no object")?)
    }

    fn lock(&mut self, path: PathBuf, mode: u32) -> Tested {
        fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
        self.locked.push(path);
        Ok(())
    }

    fn setting(&self, text: &str) -> Tested {
        let file = self.root.join(".git/config");
        Ok(fs::write(&file, fs::read_to_string(&file)? + text)?)
    }

    /// A git that fails the question for the repository with the given words of another version.
    fn says(&mut self, words: &str) -> Tested {
        self.program(&format!(
            "#!/bin/sh\ncase \" $* \" in *' --git-common-dir '*) echo \"fatal: {words}\" >&2; exit 128;; esac\nexec 'GIT' \"$@\"\n"
        ))
    }

    /// A git first on PATH, from outside the repository.
    fn program(&mut self, script: &str) -> Tested {
        let found = std::process::Command::new("sh")
            .args(["-c", "command -v git"])
            .output()?;
        let bin = self.dir.join("bin");
        fs::create_dir(&bin)?;
        let file = bin.join("git");
        let real = String::from_utf8(found.stdout)?;
        program_file(
            &file,
            &script.replace("'GIT'", &format!("'{}'", real.trim())),
        )?;
        let path = format!("{}:{}", shown(&bin), std::env::var("PATH")?);
        self.set.push(("PATH", path));
        Ok(())
    }
}

struct Place {
    step: &'static str,
    failure: &'static str,
    fault: Fault,
    make: fn(&mut Broken) -> Tested,
}

/// One row for each place that turns an error into a fault, and for each cause that it cannot tell apart.
fn places() -> Vec<Place> {
    let row = |step, failure, fault, make| Place {
        step,
        failure,
        fault,
        make,
    };
    let (base, member) = (Commit::Base, Commit::Member(1));
    let enter = "enter the folder";
    let find = "find git";
    let ask = "ask git for the repository";
    let commits = "find the commits";
    let read = "read the commits";
    let join = "join";
    vec![
        row(enter, "it is absent", Fault::NoRepository, |own| {
            own.root = own.dir.join("absent");
            Ok(())
        }),
        row(enter, "the path is empty", Fault::NoRepository, |own| {
            own.root = PathBuf::new();
            Ok(())
        }),
        row(enter, "it is a file", Fault::NoRepository, |own| {
            own.root = own.dir.join("file");
            Ok(fs::write(&own.root, "")?)
        }),
        row(
            enter,
            "it is a link to a file",
            Fault::NoRepository,
            |own| {
                fs::write(own.dir.join("file"), "")?;
                own.root = own.dir.join("link");
                Ok(std::os::unix::fs::symlink("file", &own.root)?)
            },
        ),
        row(enter, "it is a pipe", Fault::NoRepository, |own| {
            own.root = own.dir.join("pipe");
            let made = std::process::Command::new("mkfifo")
                .arg(&own.root)
                .status()?;
            assert!(made.success());
            Ok(())
        }),
        row(enter, "no right to enter it", Fault::NoRepository, |own| {
            own.lock(own.root.clone(), 0o600)
        }),
        row(find, "no git on PATH", Fault::NoGit, |own| {
            own.set.push(("PATH", shown(&own.dir.join("absent"))));
            Ok(())
        }),
        row(find, "it is inside the folder", Fault::NoGit, |own| {
            let file = own.root.join("git");
            fs::write(&file, "#!/bin/sh\n")?;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
            own.set.push(("PATH", shown(&own.root)));
            Ok(())
        }),
        row(ask, "git cannot start", Fault::NoGit, |own| {
            own.program("#!/absent/program\n")
        }),
        row(ask, "no repository", Fault::NoRepository, |own| {
            own.root = own.outside.path().to_owned();
            Ok(())
        }),
        row(ask, "the repository is gone", Fault::NoRepository, |own| {
            own.root = own.dir.join("checkout");
            fs::create_dir(&own.root)?;
            Ok(fs::write(
                own.root.join(".git"),
                "gitdir: /absent/repository\n",
            )?)
        }),
        row(
            ask,
            "no right to read the repository",
            Fault::NoRepository,
            |own| {
                own.root = own.outside.path().to_owned();
                git(&own.root, &["init", "-q"])?;
                own.lock(own.root.join(".git"), 0o000)
            },
        ),
        row(
            ask,
            "the repository is gone below another one, in the words of git 2.56.1",
            Fault::NoRepository,
            |own| {
                own.root = own.root.join("checkout");
                fs::create_dir(&own.root)?;
                let file = own.root.join(".git");
                fs::write(&file, "gitdir: /absent/repository\n")?;
                own.says(&format!(
                    "gitfile does not point to a valid repository: {}",
                    shown(&file)
                ))
            },
        ),
        row(
            ask,
            "a pipe has the name of the repository, in the words of git 2.56.1",
            Fault::NoRepository,
            |own| {
                own.root = own.outside.path().to_owned();
                let pipe = own.root.join(".git");
                let made = std::process::Command::new("mkfifo").arg(&pipe).status()?;
                assert!(made.success());
                own.says(&format!("not a regular file: '{}'", shown(&pipe)))
            },
        ),
        row(
            ask,
            "a link to itself has the name of the repository, in the words of git 2.56.1",
            Fault::NoRepository,
            |own| {
                own.root = own.outside.path().to_owned();
                let link = own.root.join(".git");
                std::os::unix::fs::symlink(".git", &link)?;
                own.says(&format!("error reading '{}'", shown(&link)))
            },
        ),
        row(
            ask,
            "a refused repository above the folder of a link, in the words for no repository",
            Fault::Refused,
            |own| {
                let inside = own.root.join("inside");
                fs::create_dir(&inside)?;
                own.root = own.outside.path().join("link");
                std::os::unix::fs::symlink(&inside, &own.root)?;
                own.says("not a git repository (or any of the parent directories): .git")
            },
        ),
        row(
            ask,
            "no repository, and a setting of the person prints other lines first",
            Fault::NoRepository,
            |own| {
                own.set.push(person(
                    &own.dir.join("settings"),
                    "[trace2]\n\tnormalTarget = 2\n",
                )?);
                own.root = own.outside.path().to_owned();
                Ok(())
            },
        ),
        row(
            ask,
            "a file names a repository with a broken setting",
            Fault::Refused,
            |own| {
                own.setting("[core\n")?;
                let text = format!("gitdir: {}\n", shown(&own.root.join(".git")));
                own.root = own.outside.path().to_owned();
                Ok(fs::write(own.root.join(".git"), text)?)
            },
        ),
        row(
            ask,
            "a bare repository is not permitted",
            Fault::Refused,
            |own| {
                own.set.push(person(
                    &own.dir.join("settings"),
                    "[safe]\n\tbareRepository = explicit\n",
                )?);
                own.root = own.outside.path().to_owned();
                git(&own.root, &["init", "-q", "--bare"]).map(drop)
            },
        ),
        row(
            ask,
            "a broken setting of the person",
            Fault::Refused,
            |own| {
                own.set.push(person(&own.dir.join("settings"), "[core\n")?);
                Ok(())
            },
        ),
        row(ask, "the checkout is gone", Fault::Refused, |own| {
            own.setting("[core]\n\tworktree = /absent/checkout\n")
        }),
        row(ask, "a new form of repository", Fault::Refused, |own| {
            own.setting("[core]\n\trepositoryformatversion = 99\n")
        }),
        row(ask, "a broken setting", Fault::Refused, |own| {
            own.setting("[core\n")
        }),
        row(ask, "trust only from a variable", Fault::Refused, |own| {
            own.set.extend(variable("safe.directory", "*"));
            own.program("#!/bin/sh\nGIT_TEST_ASSUME_DIFFERENT_OWNER=1 exec 'GIT' \"$@\"\n")
        }),
        row(
            "make the folder",
            "TMPDIR is a file",
            Fault::NoFolder,
            |own| {
                let file = own.dir.join("file");
                fs::write(&file, "")?;
                own.set.push(("TMPDIR", shown(&file)));
                Ok(())
            },
        ),
        row(
            "make the folder",
            "no right to write",
            Fault::NoFolder,
            |own| {
                let folder = own.dir.join("temporary");
                fs::create_dir(&folder)?;
                own.set.push(("TMPDIR", shown(&folder)));
                own.lock(folder, 0o500)
            },
        ),
        row(
            "prepare the folder",
            "git init fails",
            Fault::NotPrepared,
            |own| {
                own.program(
                    "#!/bin/sh\ncase \" $* \" in *' init '*) exit 1;; esac\nexec 'GIT' \"$@\"\n",
                )
            },
        ),
        row(
            commits,
            "the base is a name",
            Fault::BadCommit(base),
            |own| {
                own.base = "main".into();
                Ok(())
            },
        ),
        row(
            commits,
            "the head is a short id",
            Fault::BadCommit(member),
            |own| {
                own.head = own.head.chars().take(39).collect();
                Ok(())
            },
        ),
        row(
            commits,
            "the base is absent",
            Fault::NotLocal(base),
            |own| {
                own.base = "1".repeat(40);
                Ok(())
            },
        ),
        row(
            commits,
            "the head is a tree",
            Fault::NotLocal(member),
            |own| {
                own.head = tree_of(&own.root, &own.head)?;
                Ok(())
            },
        ),
        row(
            commits,
            "the head is a tag",
            Fault::NotLocal(member),
            |own| {
                let who = ["-c", "user.name=f", "-c", "user.email=f@example.invalid"];
                let make = ["tag", "-a", "-m", "own", "release", &own.head];
                git(&own.root, &[&who[..], &make[..]].concat())?;
                let tag = git(&own.root, &["rev-parse", "release"])?;
                own.head = String::from_utf8(tag)?.trim().to_owned();
                Ok(())
            },
        ),
        row(
            commits,
            "the head is damaged",
            Fault::NotLocal(member),
            |own| own.damage("head"),
        ),
        row(
            "find the merge base",
            "none",
            Fault::NoMergeBase(member),
            |own| {
                own.head("other");
                Ok(())
            },
        ),
        row(
            "find the merge base",
            "two",
            Fault::SeveralMergeBases(member),
            |own| {
                own.base = own.ids["cross"].clone();
                own.head("crossed");
                Ok(())
            },
        ),
        row(
            "find the merge base",
            "a cut history",
            Fault::Unread(member),
            |own| {
                let shallow = own.root.join(".git/shallow");
                fs::write(shallow, format!("{}\n", own.ids["start"]))?;
                own.lose("before")
            },
        ),
        row(
            "find the merge base",
            "a missing commit",
            Fault::Unread(member),
            |own| {
                own.head("late");
                own.lose("between")
            },
        ),
        row(
            read,
            "no files of the merge base",
            Fault::Unread(member),
            |own| own.lose("start:"),
        ),
        row(
            read,
            "a damaged folder of the head",
            Fault::Unread(member),
            |own| own.damage("head:e"),
        ),
        row(read, "no files of the head", Fault::Unread(member), |own| {
            own.lose("head:")
        }),
        row(read, "no files of the base", Fault::Unread(base), |own| {
            own.lose("base:")
        }),
        row(read, "no folder of the base", Fault::Unread(base), |own| {
            own.lose("base:d")
        }),
        row(
            read,
            "no folder that the base changed",
            Fault::Unread(base),
            |own| own.lose("start:d"),
        ),
        row(join, "an old git", Fault::NotJoined(member), |own| {
            own.program(
                "#!/bin/sh\ncase \" $* \" in *' merge-tree '*) exit 129;; esac\nexec 'GIT' \"$@\"\n",
            )
        }),
        row(
            join,
            "no text of the head",
            Fault::NotJoined(member),
            |own| own.lose("head:both"),
        ),
        row(
            join,
            "a damaged text of the merge base",
            Fault::NotJoined(member),
            |own| own.damage("start:both"),
        ),
        row(
            join,
            "no right to write objects",
            Fault::NotJoined(member),
            |own| {
                let objects = own.root.join(".git/objects");
                for folder in fs::read_dir(&objects)? {
                    own.lock(folder?.path(), 0o500)?;
                }
                own.lock(objects, 0o500)
            },
        ),
    ]
}

/// Reads the repository of a row in a new process, and gives what is wrong with its text.
fn judge(name: &str, row: &Place) -> Result<Option<String>, Box<dyn Error>> {
    let mut own = Broken::new(name)?;
    (row.make)(&mut own)?;
    let root = shown(&own.root);
    let ids = format!("{} {}", own.base, own.head);
    let wanted = sentence_and_next(row.fault).0 + ". ";
    let mut set = vec![
        ("PRINT_ROOT", root.as_str()),
        ("PRINT_IDS", &ids),
        ("PRINT_WANTED", &wanted),
    ];
    set.extend(own.set.iter().map(|(name, value)| (*name, value.as_str())));
    let test = "each_place_that_gives_a_fault_prints_only_what_it_proved";
    let found = again(test, &set).err();
    for path in &own.locked {
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    Ok(found.map(|error| format!("{}, {}: {error}", row.step, row.failure)))
}

#[test]
fn each_place_that_gives_a_fault_prints_only_what_it_proved() -> Tested {
    if !sealed("each_place_that_gives_a_fault_prints_only_what_it_proved")? {
        return Ok(());
    }
    if let (Some(root), Ok(ids)) = (std::env::var_os("PRINT_ROOT"), std::env::var("PRINT_IDS")) {
        let (base, head) = ids.split_once(' ').ok_or("no ids")?;
        let found = match Batch::read(Path::new(&root), base, &[ready("a", head)]) {
            Err(found) => found,
            Ok(mut batch) => vec![batch.answer().err().ok_or("no fault")?],
        };
        assert_eq!(faults(&found), std::env::var("PRINT_WANTED")?);
        return Ok(());
    }
    let mut wrong = vec![];
    let places = places();
    for (place, row) in places.iter().enumerate() {
        wrong.extend(judge(&format!("batch-git-fault-{place}"), row)?);
    }
    let mut next = Some(Fault::NoGit);
    while let Some(fault) = next {
        let kind = std::mem::discriminant(&fault);
        let found = places
            .iter()
            .any(|row| std::mem::discriminant(&row.fault) == kind);
        assert!(found, "{fault:?} has no row");
        next = sentence_and_next(fault).1;
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

/// The rows whose answer comes from the settings that say which repository Git trusts.
#[test]
fn a_repository_that_no_settings_file_trusts_is_refused() -> Tested {
    if !sealed("a_repository_that_no_settings_file_trusts_is_refused")? {
        return Ok(());
    }
    let trust = [
        "trust only from a variable",
        "a bare repository is not permitted",
    ];
    let own = format!("batch-git-trust-{}", std::process::id());
    let mut wrong = vec![];
    let places = places();
    let rows = places.iter().filter(|row| trust.contains(&row.failure));
    let rows: Vec<_> = rows.collect();
    assert_eq!(rows.len(), trust.len());
    for row in rows {
        wrong.extend(judge(&own, row)?);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(fs::remove_dir_all(scratch(&own)?)?)
}

/// A machine whose own places are hostile, one in each row. A git on PATH stands for the places that
/// are a part of Git: its system settings and its template folder.
#[test]
fn the_trust_rows_do_not_read_the_settings_of_the_machine() -> Tested {
    let test = "the_trust_rows_do_not_read_the_settings_of_the_machine";
    if !sealed(test)? {
        return Ok(());
    }
    let dir = scratch("batch-git-machine")?;
    // Git makes no new repository with this name of a branch.
    let text = "[safe]\n\tdirectory = *\n\tbareRepository = all\n[init]\n\tdefaultBranch = a..b\n";
    fs::create_dir(dir.join("git"))?;
    for file in ["settings", ".gitconfig", "git/config"] {
        fs::write(dir.join(file), text)?;
    }
    let home = dir.join("home");
    fs::create_dir(&home)?;
    fs::write(home.join(".gitconfig"), "[init]\n\tdefaultBranch = a..b\n")?;
    fs::create_dir(dir.join("template"))?;
    fs::write(dir.join("template/config"), "[core\n")?;
    let path = std::env::var("PATH")?;
    let with_git = |place: &str, line: &str| -> Result<String, Box<dyn Error>> {
        let found = std::process::Command::new("sh")
            .args(["-c", "command -v git"])
            .output()?;
        let real = String::from_utf8(found.stdout)?;
        let bin = dir.join(place);
        fs::create_dir(&bin)?;
        let script = format!("#!/bin/sh\n{line}\nexec '{}' \"$@\"\n", real.trim());
        program_file(&bin.join("git"), &script)?;
        Ok(format!("{}:{path}", shown(&bin)))
    };
    let settings = shown(&dir.join("settings"));
    let system = with_git("system", &format!("export GIT_CONFIG_SYSTEM='{settings}'"))?;
    let template = shown(&dir.join("template"));
    let template = with_git(
        "with-template",
        &format!("export GIT_TEMPLATE_DIR=\"${{GIT_TEMPLATE_DIR-{template}}}\""),
    )?;
    let mut wrong = vec![];
    let start = "the home folder at each Git start of a test";
    for (row, name, value) in [
        (start, "HOME", shown(&home)),
        ("the system settings", "PATH", system),
        ("the template folder", "PATH", template),
        ("the settings of the person", "GIT_CONFIG_GLOBAL", settings),
        ("the home folder", "HOME", shown(&dir)),
        ("the folder for settings", "XDG_CONFIG_HOME", shown(&dir)),
    ] {
        let mut machine = child("a_repository_that_no_settings_file_trusts_is_refused")?;
        if row != start {
            machine.env_remove("SEALED_TEST");
        }
        let done = machine.env(name, value).output()?;
        if !String::from_utf8(done.stdout.clone())?.contains("1 passed") {
            wrong.push(format!("{row}: {done:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}
