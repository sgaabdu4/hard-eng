mod commits;
mod scratch;

use commits::{Commits, File, git_starts};
use hard_eng::batch::{
    Answer, Aside, Branch, Cause, Checked, Join, Joined, Move, Possible, Proved, With,
};
use hard_eng::batch_git::{Batch, Commit, Fault, Ready};
use hard_eng::git::{shown, tree_of};
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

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
    let done = hard_eng::work::tool_command(Path::new("git"), root)
        .args(args)
        .output()?;
    assert!(done.status.success(), "{args:?} {done:?}");
    Ok(done.stdout)
}

#[test]
fn a_member_has_the_tree_and_the_paths_of_its_own_base_and_the_base_move_has_its_paths() -> Tested {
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
    root: std::path::PathBuf,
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
        assert_eq!(folders.count(), 1);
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

/// Runs one test of this file again in a child process with more variables.
fn again(test: &str, set: &[(&str, &str)]) -> Tested {
    let child = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", test])
        .envs(set.iter().copied())
        .output()?;
    if child.status.success() && String::from_utf8(child.stdout.clone())?.contains("1 passed") {
        Ok(())
    } else {
        Err(format!("{set:?}: {child:?}").into())
    }
}

/// The same repository in a folder that this process has not read before.
fn not_seen(root: &Path) -> Result<std::path::PathBuf, Box<dyn Error>> {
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
    let person = bare.join("person");
    fs::write(&person, order)?;
    let words = [&shown(&trio.root), &trio.base, &trio.without_b];
    let ids = trio.ids.iter().take(4);
    let given = words.into_iter().chain(ids).map(String::as_str);
    let given = given.collect::<Vec<_>>().join("\n");
    let global = [
        ("CALLER_TRIO", given.as_str()),
        ("GIT_CONFIG_GLOBAL", &shown(&person)),
    ];
    wrong.extend(again(test, &global).err());
    let count = [
        ("CALLER_TRIO", given.as_str()),
        ("GIT_CONFIG_COUNT", "1"),
        ("GIT_CONFIG_KEY_0", "diff.orderFile"),
        ("GIT_CONFIG_VALUE_0", "/absent/order"),
    ];
    wrong.extend(again(test, &count).err());
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn a_repository_that_git_refuses_has_one_fault_of_its_own() -> Tested {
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

#[test]
fn a_cut_history_a_folder_that_cannot_be_made_and_a_missing_git_each_print_their_own_cause()
-> Tested {
    use std::os::unix::fs::PermissionsExt;
    if let (Some(root), Ok(ids)) = (std::env::var_os("PRINT_ROOT"), std::env::var("PRINT_IDS")) {
        let (base, head) = ids.split_once(' ').ok_or("no ids")?;
        let found = Batch::read(Path::new(&root), base, &[ready("a", head)]).err();
        assert_eq!(
            faults(&found.ok_or("no fault")?),
            std::env::var("PRINT_WANTED")?
        );
        return Ok(());
    }
    let dir = scratch("batch-git-printed")?;
    let root = dir.join("repo");
    let mut commits = Commits::new(&root, "sha1")?;
    let before = commit(&mut commits, &[], &files(&[("a", "before\n")]));
    let start = commit(&mut commits, &[before], &files(&[("a", "start\n")]));
    let base = commit(&mut commits, &[start], &files(&[("a", "base\n")]));
    let head = commit(
        &mut commits,
        &[start],
        &files(&[("a", "start\n"), ("b", "b\n")]),
    );
    let ids = commits.ids()?;
    let file = dir.join("file");
    fs::write(&file, "")?;
    let own_git = root.join("git");
    fs::write(&own_git, "#!/bin/sh\n")?;
    fs::set_permissions(&own_git, fs::Permissions::from_mode(0o755))?;
    let (folder, rest) = ids[before].split_at_checked(2).ok_or("short id")?;
    let first = root.join(".git/objects").join(folder).join(rest);
    let no_git = "the program cannot start git here; put a git from outside this folder first on PATH and run again. ";
    let mut wrong = vec![];
    for (cut, name, value, wanted) in [
        (
            true,
            "ROW",
            "cut".to_owned(),
            "git cannot read every commit and tree for the head of member 1; the clone may not hold the whole history or may have lost an object, so fetch the whole history and run again. ",
        ),
        (
            false,
            "TMPDIR",
            shown(&file),
            "the program cannot make its temporary folder; make sure that the folder for temporary files has space and can be written, and run again. ",
        ),
        (false, "PATH", shown(&dir.join("absent")), no_git),
        (false, "PATH", shown(&root), no_git),
    ] {
        if cut {
            fs::write(root.join(".git/shallow"), format!("{}\n", ids[start]))?;
            fs::rename(&first, dir.join("away"))?;
        }
        let set = [
            ("PRINT_ROOT", shown(&root)),
            ("PRINT_IDS", format!("{} {}", ids[base], ids[head])),
            ("PRINT_WANTED", wanted.to_owned()),
            (name, value),
        ];
        let set: Vec<(&str, &str)> = set
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let test = "a_cut_history_a_folder_that_cannot_be_made_and_a_missing_git_each_print_their_own_cause";
        wrong.extend(again(test, &set).err().map(|error| error.to_string()));
        if cut {
            fs::remove_file(root.join(".git/shallow"))?;
            fs::rename(dir.join("away"), &first)?;
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[test]
fn no_attribute_file_of_the_person_or_the_machine_takes_part() -> Tested {
    use std::os::unix::fs::PermissionsExt;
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
    let machine = dir.join("machine");
    let found = std::process::Command::new("sh")
        .args(["-c", "command -v git"])
        .output()?;
    let real = String::from_utf8(found.stdout)?;
    let wrapper = dir.join("git");
    // Git itself says which attribute file of the machine it reads for each join.
    let script = format!(
        "#!/bin/sh\ncase \" $* \" in *' merge-tree '*) echo \"join $('{0}' var GIT_ATTR_SYSTEM)\" >> '{1}';; esac\nexec '{0}' \"$@\"\n",
        real.trim(),
        shown(&machine)
    );
    fs::write(&wrapper, script)?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let child = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "no_attribute_file_of_the_person_or_the_machine_takes_part",
        ])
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

#[test]
fn every_story_of_three_members_ends_with_the_members_the_tree_and_the_causes_of_the_story()
-> Tested {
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
        if answer == wanted {
            Ok(())
        } else {
            Err(format!("{story:?}: {answer:#?}, not {wanted:#?}"))
        }
    };
    let rows: Vec<_> = stories.iter().zip(&places).collect();
    assert_eq!(rows.len(), 216);
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = rows
            .chunks(54)
            .map(|part| {
                scope.spawn(move || -> Vec<String> {
                    part.iter().filter_map(|row| judge(*row).err()).collect()
                })
            })
            .collect();
        runs.into_iter()
            .flat_map(|run| {
                run.join()
                    .unwrap_or_else(|_| vec!["a thread stopped".into()])
            })
            .collect()
    });
    let first = &wrong[..wrong.len().min(2)];
    assert!(wrong.is_empty(), "{} stories: {first:#?}", wrong.len());
    Ok(())
}

/// The next fault in the list; a new fault does not compile here before it has its own row.
fn sentence_and_next(fault: Fault) -> (&'static str, Option<Fault>) {
    let member = Commit::Member(2);
    match fault {
        Fault::NoGit => (
            "the program cannot start git here; put a git from outside this folder first on PATH and run again",
            Some(Fault::NoFolder),
        ),
        Fault::NoFolder => (
            "the program cannot make its temporary folder; make sure that the folder for temporary files has space and can be written, and run again",
            Some(Fault::NoRepository),
        ),
        Fault::NoRepository => (
            "git cannot read a repository in this folder",
            Some(Fault::Refused),
        ),
        Fault::Refused => (
            "git refuses the repository in this folder; `git status` there shows the reason",
            Some(Fault::BadCommit(Commit::Base)),
        ),
        Fault::BadCommit(_) => (
            "the base commit is not named by 40 or 64 lower-case hex digits",
            Some(Fault::NotLocal(member)),
        ),
        Fault::NotLocal(_) => (
            "the local store gives no commit for the head of member 2",
            Some(Fault::NoMergeBase(member)),
        ),
        Fault::NoMergeBase(_) => (
            "the head of member 2 and the base commit share no commit",
            Some(Fault::SeveralMergeBases(member)),
        ),
        Fault::SeveralMergeBases(_) => (
            "the head of member 2 and the base commit have more than one merge base",
            Some(Fault::Unread(member)),
        ),
        Fault::Unread(_) => (
            "git cannot read every commit and tree for the head of member 2; the clone may not hold the whole history or may have lost an object, so fetch the whole history and run again",
            Some(Fault::NotJoined(member)),
        ),
        Fault::NotJoined(_) => (
            "git cannot join the head of member 2; this needs Git 2.45 or later and every object of the commit",
            None,
        ),
    }
}

#[test]
fn each_fault_prints_one_plain_sentence() {
    let mut next = Some(Fault::NoGit);
    let mut rows = 0;
    while let Some(fault) = next {
        let (sentence, after) = sentence_and_next(fault);
        assert_eq!(fault.to_string(), sentence);
        next = after;
        rows += 1;
    }
    assert_eq!(rows, 10);
}
