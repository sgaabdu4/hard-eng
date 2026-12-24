use super::super::ws::{Repo, git};
use super::{FILE, Fine, Said, WAITS, commit, entries, old, put, row, started, waits, whole};
use std::error::Error;
use std::fs;
use std::path::Path;

const PAGES: &str = "tests/pages.py";
const NO_RUN: &str = "no finished run of hard-eng whole is stored for its last commit";

/// The lines that name a finding, in their order.
fn told(said: &Said) -> Vec<&str> {
    let lines = said.text.lines().map(str::trim_start);
    lines
        .filter(|line| line.starts_with("tests/") && line.contains(WAITS))
        .collect()
}

/// A branch from this commit whose files are these.
fn branch(repo: &Repo, name: &str, from: &str, files: &[(&str, &str)]) -> Fine {
    git(&repo.root, &["switch", "-q", "-c", name, from])?;
    for (file, content) in files {
        put(repo, file, content)?;
    }
    commit(repo)?;
    Ok(())
}

fn switch(repo: &Repo, name: &str, from: &str) -> Fine {
    git(&repo.root, &["switch", "-q", "-c", name, from])?;
    Ok(())
}

fn at(number: usize) -> String {
    format!("{PAGES}:{} {WAITS}", number + 1)
}

fn short(id: &str) -> Result<&str, Box<dyn Error>> {
    Ok(id.get(..12).ok_or("a short id")?)
}

#[test]
fn a_finding_that_another_branch_cleared_is_told_last_and_as_taken() -> Fine {
    let repo = super::plain("old-taken")?;
    put(&repo, PAGES, &waits(1..=30))?;
    let base = started(&repo)?;
    switch(&repo, "two", &base)?;
    let alone = old(&repo, &["--base", &base])?;
    assert_eq!(told(&alone).len(), 20, "{}", alone.text);
    assert_eq!(told(&alone).first(), Some(&&*at(1)), "{}", alone.text);

    branch(&repo, "one", &base, &[(PAGES, &waits(2..=30))])?;
    whole(&repo)?;
    git(&repo.root, &["switch", "-q", "two"])?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on one: 1 finding"), "{}", said.text);
    let list = "the findings that count, those of a rule that owes first and the taken ones after the free ones. 1 of 30 is taken:";
    assert!(said.has(list), "{}", said.text);
    let first: Vec<String> = (2..=21).map(at).collect();
    assert_eq!(told(&said), first, "{}", said.text);
    assert!(said.has("and 10 more"), "{}", said.text);
    assert!(!said.holds("are free"), "{}", said.text);
    assert!(said.has(&row(WAITS, [30, 0, 30, 27, 3])), "{}", said.text);
    let must = "This request must clear 3 findings";
    assert!(alone.has(must) && said.has(must), "{}", said.text);
    assert_eq!((alone.code, said.code), (Some(1), Some(1)));
    for line in alone.text.lines().filter(|line| line.contains("must")) {
        assert!(said.text.lines().any(|one| one == line), "{line}");
    }
    Ok(())
}

#[test]
fn fewer_free_findings_than_must_go_are_told() -> Fine {
    let repo = super::plain("old-few-free")?;
    put(&repo, PAGES, &waits(1..=20))?;
    let base = started(&repo)?;
    branch(&repo, "one", &base, &[(PAGES, &waits(3..=20))])?;
    whole(&repo)?;
    branch(&repo, "two", &base, &[(PAGES, &waits(1..=3))])?;
    whole(&repo)?;
    switch(&repo, "three", &base)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on one: 2 findings"), "{}", said.text);
    assert!(said.has("cleared on two: 17 findings"), "{}", said.text);
    assert!(said.has(&row(WAITS, [20, 0, 20, 18, 2])), "{}", said.text);
    let few = format!(
        "{WAITS}: 1 finding is free, and 2 must go. Clear a taken one only after its branch is in the base or given up"
    );
    assert!(said.has(&few), "{}", said.text);
    let told = told(&said);
    assert_eq!(told.first(), Some(&&*at(3)), "{}", said.text);
    let taken = told.iter().filter(|line| line.ends_with(" (taken)"));
    assert_eq!(taken.count(), 19, "{}", said.text);
    Ok(())
}

#[test]
fn a_finding_that_two_branches_cleared_is_taken_one_time_and_the_own_commit_is_no_other_branch()
-> Fine {
    let repo = super::plain("old-both-cleared")?;
    put(&repo, PAGES, &waits(1..=20))?;
    let base = started(&repo)?;
    for name in ["one", "two"] {
        branch(
            &repo,
            name,
            &base,
            &[(PAGES, &waits(2..=20)), (name, "x\n")],
        )?;
        whole(&repo)?;
    }
    branch(&repo, "own\u{202e}", &base, &[("notes.txt", "x\n")])?;
    whole(&repo)?;
    git(&repo.root, &["switch", "-q", "--detach"])?;
    let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    for name in ["one", "two"] {
        let line = format!("cleared on {name}: 1 finding");
        assert!(said.has(&line), "{}", said.text);
    }
    assert!(said.holds("1 of 20 is taken:"), "{}", said.text);
    assert!(!said.holds("cleared on own"), "{}", said.text);
    git(&repo.root, &["switch", "-q", "-c", "next", &base])?;
    let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    assert!(said.has("cleared on own : 0 findings"), "{}", said.text);
    Ok(())
}

#[test]
fn a_branch_with_no_stored_run_is_not_known_and_takes_nothing() -> Fine {
    let repo = super::plain("old-not-known")?;
    put(&repo, PAGES, &waits(1..=10))?;
    let base = started(&repo)?;
    let folder = repo.root.with_file_name("one more");
    let shown = hard_eng::git::path_text(&folder)?;
    git(&repo.root, &["worktree", "add", "-q", "-b", "one", shown])?;
    fs::write(folder.join(PAGES), waits(2..=10))?;
    git(&folder, &["commit", "-qam", "clear"])?;
    branch(&repo, "none", &base, &[(PAGES, &waits(3..=10))])?;
    switch(&repo, "two", &base)?;
    let said = old(&repo, &["--base", &base])?;
    let one = format!(
        "not known on one: {NO_RUN}. Next step: hard-eng whole --root '{shown}', when each change there is committed"
    );
    assert!(said.has(&one), "{}", said.text);
    let none =
        format!("not known on none: {NO_RUN}. Next step: hard-eng whole in a checkout of it");
    assert!(said.has(&none), "{}", said.text);
    assert_eq!(told(&said).first(), Some(&&*at(1)), "{}", said.text);
    assert!(!said.holds("taken"), "{}", said.text);
    assert_eq!(said.code, Some(1), "{}", said.text);
    Ok(())
}

#[test]
fn a_branch_that_is_in_the_base_and_the_own_one_change_no_byte() -> Fine {
    let repo = super::plain("old-merged")?;
    put(&repo, PAGES, &waits(1..=20))?;
    let base = started(&repo)?;
    git(&repo.root, &["switch", "-q", "--detach", &base])?;
    let names = git(&repo.root, &["branch", "--format=%(refname:short)"])?;
    for name in names.lines().filter(|name| !name.starts_with('(')) {
        git(&repo.root, &["branch", "-q", "-D", name])?;
    }
    let alone = old(&repo, &["--base", &base])?;
    assert!(alone.holds("must clear 2 findings"), "{}", alone.text);
    git(&repo.root, &["branch", "done", &base])?;
    git(&repo.root, &["branch", "older", &format!("{base}~1")])?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.text, alone.text);

    branch(&repo, "own", &base, &[(PAGES, &waits(2..=20))])?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(!said.holds("cleared on"), "{}", said.text);
    // What owes nothing is told nothing about other branches.
    git(&repo.root, &["switch", "-q", "--detach", &base])?;
    let said = old(&repo, &["--base", &base, "--kind", "hotfix"])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(!said.holds("cleared on"), "{}", said.text);
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on own: 1 finding"), "{}", said.text);
    Ok(())
}

#[test]
fn of_two_equal_lines_the_one_that_stays_on_the_other_branch_is_free() -> Fine {
    let repo = super::plain("old-equal-taken")?;
    let (a, b) = ("tests/a.py", "tests/b.py");
    for file in [a, b] {
        put(&repo, file, &waits([7, 7]))?;
    }
    put(&repo, PAGES, &waits(10..=30))?;
    let base = started(&repo)?;
    branch(&repo, "one", &base, &[(a, &waits([7]))])?;
    whole(&repo)?;
    switch(&repo, "two", &base)?;
    let said = old(&repo, &["--base", &base])?;
    let line = |file: &str, line: usize| format!("{file}:{line} {WAITS}");
    let list = told(&said);
    let free = [line(a, 2), line(b, 2), line(b, 3)];
    assert_eq!(list.get(..3), Some(&free.each_ref().map(|one| &**one)[..]));
    assert!(!said.holds("(taken)"), "{}", said.text);
    assert!(said.holds("1 of 25 is taken:"), "{}", said.text);

    // This branch cleared the same one, so nothing that is left is taken.
    put(&repo, a, &waits([7]))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on one: 1 finding"), "{}", said.text);
    assert!(!said.holds("taken"), "{}", said.text);
    // This branch cleared another one, so the one in the first file is still taken.
    put(&repo, a, &waits([7, 7]))?;
    put(&repo, b, &waits([7]))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.holds("1 of 24 is taken:"), "{}", said.text);
    Ok(())
}

#[test]
fn a_file_that_a_branch_only_moved_is_not_taken() -> Fine {
    let repo = super::plain("old-moved-other")?;
    put(&repo, PAGES, &waits(1..=10))?;
    let base = started(&repo)?;
    git(&repo.root, &["switch", "-q", "-c", "one"])?;
    git(&repo.root, &["mv", PAGES, "tests/screens.py"])?;
    commit(&repo)?;
    whole(&repo)?;
    switch(&repo, "two", &base)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on one: 0 findings"), "{}", said.text);
    assert!(!said.holds("taken"), "{}", said.text);
    // Here the file moved, and the other branch cleared a line of it in the old place.
    branch(&repo, "three", &base, &[(PAGES, &waits(2..=10))])?;
    whole(&repo)?;
    git(&repo.root, &["switch", "-q", "one"])?;
    let said = old(&repo, &["--base", &base])?;
    let last = format!("tests/screens.py:2 {WAITS} (taken)");
    assert_eq!(told(&said).last(), Some(&&*last), "{}", said.text);
    Ok(())
}

#[test]
fn a_branch_that_started_before_the_base_is_said_to_lack_and_not_to_clear() -> Fine {
    let repo = super::plain("old-earlier")?;
    put(&repo, PAGES, &waits(1..=9))?;
    let early = started(&repo)?;
    branch(&repo, "one", &early, &[("note.txt", "one\n")])?;
    whole(&repo)?;
    git(&repo.root, &["switch", "-q", "--detach", &early])?;
    put(&repo, PAGES, &waits(1..=10))?;
    put(&repo, FILE, &entries(&[(WAITS, 10, 0)]))?;
    let base = commit(&repo)?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    let line = format!(
        "not there on one: 1 finding. That branch started before {}, so it can also be newer than the branch",
        short(&base)?
    );
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("cleared on one"), "{}", said.text);
    let last = format!("{} (taken)", at(10));
    assert_eq!(told(&said).last(), Some(&&*last), "{}", said.text);
    Ok(())
}

#[test]
fn without_the_findings_of_the_base_no_branch_is_said_to_clear_one() -> Fine {
    let repo = super::plain("old-no-base")?;
    put(&repo, PAGES, &waits(1..=20))?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 0)]))?;
    let base = commit(&repo)?;
    branch(&repo, "one", &base, &[(PAGES, &waits(2..=20))])?;
    whole(&repo)?;
    switch(&repo, "two", &base)?;
    put(&repo, "note.txt", "two\n")?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    let line = "what other branches cleared is not known, because the findings of the base commit are not known";
    assert!(said.has(line), "{}", said.text);
    assert!(!said.holds("cleared on"), "{}", said.text);
    assert!(!said.holds("(taken)"), "{}", said.text);
    Ok(())
}

/// A commit with this time, on a new branch.
fn dated(root: &Path, name: &str, base: &str, second: usize) -> Fine {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(["commit-tree", &format!("{base}^{{tree}}"), "-p", base])
        .args(["-m", name])
        .env("GIT_COMMITTER_DATE", format!("@{second} +0000"))
        .output()?;
    let id = String::from_utf8(out.stdout)?;
    git(root, &["branch", name, id.trim()])?;
    Ok(())
}

#[test]
fn the_newest_twenty_branches_are_read_and_the_rest_is_counted() -> Fine {
    let repo = super::plain("old-twenty")?;
    put(&repo, PAGES, &waits(1..=20))?;
    let base = started(&repo)?;
    for number in 0..22 {
        // The first names are the oldest.
        dated(
            &repo.root,
            &format!("b{number:02}"),
            &base,
            1_700_000_000 + number,
        )?;
    }
    switch(&repo, "two", &base)?;
    let said = old(&repo, &["--base", &base])?;
    let named: Vec<&str> = said
        .text
        .lines()
        .filter_map(|line| line.strip_prefix("cleared on ")?.split_once(':'))
        .map(|(name, _)| name)
        .collect();
    let wanted: Vec<String> = (2..22)
        .rev()
        .map(|number| format!("b{number:02}"))
        .collect();
    assert_eq!(named, wanted, "{}", said.text);
    assert!(
        said.has("2 older branches are not read, because 20 is the limit"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_project_in_a_folder_reads_the_findings_of_that_folder() -> Fine {
    let mut repo = super::plain("old-folder-others")?;
    let top = repo.root.clone();
    put(&repo, "shop/tests/pages.py", &waits(1..=20))?;
    commit(&repo)?;
    repo.root = top.join("shop");
    let base = started(&repo)?;
    branch(&repo, "one", &base, &[(PAGES, &waits(2..=20))])?;
    whole(&repo)?;
    switch(&repo, "two", &base)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has("cleared on one: 1 finding"), "{}", said.text);
    Ok(())
}
