#[path = "command/mod.rs"]
mod command;
mod scratch;
mod sealed;
mod support;

use scratch::scratch;
use sealed::own_git;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

struct Lab {
    root: PathBuf,
    top: PathBuf,
}

#[derive(Debug)]
struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Said {
    fn says(&self, code: i32, texts: &[&str]) {
        assert_eq!(self.code, Some(code), "{self:?}");
        let all = format!("{}{}", self.out, self.err);
        for text in texts {
            assert!(all.contains(text), "{text:?} is not in {self:?}");
        }
    }
}

impl Lab {
    /// `main` with one commit, and the branch `work` at it.
    fn new(name: &str) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let lab = Lab {
            root: top.join("project"),
            top,
        };
        fs::create_dir_all(&lab.root)?;
        lab.git(&["init", "-q", "-b", "main"])?;
        lab.commit("base", &[("base.txt", "one\n")])?;
        lab.git(&["switch", "-q", "-c", "work"])?;
        Ok(lab)
    }

    fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = own_git(&self.root).args(args).output()?;
        if !out.status.success() {
            return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn commit(&self, message: &str, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        for (path, text) in files {
            write(&self.root, path, text)?;
        }
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", message])?;
        self.head()
    }

    /// A commit object written byte by byte, so that a test can give it any header.
    fn raw_commit(&self, header: &str, message: &str) -> Result<String, Box<dyn Error>> {
        let tree = self.git(&["write-tree"])?;
        let parent = self.head()?;
        let who = "Sealed Tester <sealed@example.invalid> 1700000000 +0000";
        let object = format!(
            "tree {tree}\nparent {parent}\nauthor {who}\ncommitter {who}\n{header}\n{message}\n"
        );
        let mut child = own_git(&self.root)
            .args(["hash-object", "-t", "commit", "-w", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child
            .stdin
            .take()
            .ok_or("no input")?
            .write_all(object.as_bytes())?;
        let out = child.wait_with_output()?;
        assert!(out.status.success());
        let id = String::from_utf8(out.stdout)?.trim().to_owned();
        self.git(&["update-ref", "HEAD", &id])?;
        Ok(id)
    }

    fn head(&self) -> Result<String, Box<dyn Error>> {
        self.git(&["rev-parse", "HEAD"])
    }

    fn start(&self, args: &[&str]) -> Result<Said, Box<dyn Error>> {
        let out = command::program()?
            .args(args)
            .env_remove("XDG_CONFIG_HOME")
            .env("HOME", "/absent/home")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .current_dir(&self.root)
            .output()?;
        Ok(Said {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn fold(&self, max: &str) -> Result<Said, Box<dyn Error>> {
        self.start(&["fold", "--base", "main", "--max", max])
    }

    fn count(&self) -> Result<usize, Box<dyn Error>> {
        Ok(self.git(&["rev-list", "--count", "main..HEAD"])?.parse()?)
    }

    fn subjects(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let text = self.git(&["log", "--reverse", "--format=%s", "main..HEAD"])?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    fn trees(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let text = self.git(&["log", "--reverse", "--format=%T", "main..HEAD"])?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// The same refusal leaves every branch and HEAD where they were.
    fn refuses(&self, max: &str, part: &str) -> Tested {
        let before = (self.head()?, self.git(&["show-ref"])?);
        let said = self.fold(max)?;
        said.says(1, &[part, "Next step: "]);
        assert_eq!((self.head()?, self.git(&["show-ref"])?), before);
        Ok(())
    }
}

#[test]
fn commits_of_the_same_files_are_joined_first_with_every_message_and_the_same_tree() -> Tested {
    let lab = Lab::new("fold-join")?;
    let trailer = "Reviewed-by: R <r@example.invalid>";
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit(
        &format!("two\n\nbody of two\n\n{trailer}"),
        &[("b.txt", "1\n")],
    )?;
    let third = lab.commit(
        &format!("three\n\nbody of three\n\n{trailer}"),
        &[("b.txt", "2\n")],
    )?;
    lab.commit("four", &[("c.txt", "1\n")])?;
    let old = lab.head()?;
    let tree = lab.git(&["rev-parse", "HEAD^{tree}"])?;
    let third_tree = lab.git(&["rev-parse", &format!("{third}^{{tree}}")])?;
    let dates = lab.git(&["log", "-1", "--format=%an %ae %ad %cn %ce %cd", &third])?;
    write(&lab.root, "dirty.txt", "not committed\n")?;

    let said = lab.fold("3")?;
    said.says(
        0,
        &[
            "folded 4 commits into 3",
            &old,
            "update-ref",
            "plan --moment verify",
        ],
    );
    assert_eq!(lab.count()?, 3);
    assert_eq!(lab.subjects()?, ["one", "two", "four"]);
    assert_eq!(lab.git(&["rev-parse", "HEAD^{tree}"])?, tree);
    assert_eq!(lab.trees()?.get(1), Some(&third_tree));
    let joined = lab.git(&["log", "-1", "--format=%B", "HEAD~1"])?;
    assert_eq!(
        joined,
        format!("two\n\nbody of two\n\nthree\n\nbody of three\n\n{trailer}")
    );
    let kept = lab.git(&["log", "-1", "--format=%an %ae %ad %cn %ce %cd", "HEAD~1"])?;
    assert_eq!(kept, dates);
    let log = lab.git(&["reflog", "show", "--format=%H %gs", "refs/heads/work"])?;
    assert!(
        log.starts_with(&format!("{} hard-eng fold", lab.head()?)),
        "{log}"
    );
    assert_eq!(
        fs::read_to_string(lab.root.join("dirty.txt"))?,
        "not committed\n"
    );

    let new = lab.head()?;
    lab.git(&["update-ref", "refs/heads/work", &old, &new])?;
    lab.fold("3")?.says(0, &["folded"]);
    assert_eq!(lab.head()?, new);
    Ok(())
}

#[test]
fn a_branch_at_or_under_the_count_is_not_changed() -> Tested {
    let lab = Lab::new("fold-under")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    let old = lab.head()?;
    lab.fold("2")?.says(0, &["2 commits", "nothing changed"]);
    lab.start(&["fold", "--base", "main"])?
        .says(0, &["nothing changed"]);
    assert_eq!(lab.head()?, old);
    Ok(())
}

#[test]
fn what_cannot_be_folded_is_refused_by_name_and_nothing_moves() -> Tested {
    let lab = Lab::new("fold-refused")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    let old = lab.head()?;
    lab.refuses("0", "--max is 0")?;

    lab.git(&["switch", "-q", "--detach"])?;
    lab.refuses("1", "HEAD is detached")?;
    lab.git(&["switch", "-q", "work"])?;

    write(&lab.root, ".git/CHERRY_PICK_HEAD", &format!("{old}\n"))?;
    lab.refuses("1", "a cherry-pick is in progress")?;
    fs::remove_file(lab.root.join(".git/CHERRY_PICK_HEAD"))?;

    lab.git(&["update-ref", "refs/remotes/origin/other", &old])?;
    lab.refuses("1", "origin/other")?;
    lab.git(&["update-ref", "-d", "refs/remotes/origin/other"])?;

    lab.git(&["update-ref", "refs/remotes/origin/work", &old])?;
    lab.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/work",
    ])?;
    lab.refuses("1", "default branch")?;
    lab.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;

    lab.git(&["remote", "add", "origin", "/absent/origin"])?;
    lab.git(&["config", "branch.work.remote", "origin"])?;
    lab.git(&["config", "branch.work.merge", "refs/heads/work"])?;
    lab.fold("2")?.says(0, &["nothing changed"]);
    lab.git(&["update-ref", "-d", "refs/remotes/origin/work"])?;

    lab.raw_commit("encoding ISO-8859-1\n", "encoded")?;
    lab.refuses("1", "encoding")?;
    lab.git(&["reset", "-q", "--soft", &old])?;

    lab.git(&["switch", "-q", "-c", "side", "main"])?;
    lab.commit("side", &[("s.txt", "1\n")])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["merge", "-q", "--no-ff", "-m", "merge side", "side"])?;
    lab.refuses("1", "merge commit")?;
    Ok(())
}

#[test]
fn a_change_of_author_stays_a_boundary_and_more_than_100_names_the_split() -> Tested {
    let lab = Lab::new("fold-authors")?;
    for at in 0..101 {
        let who = if at % 2 == 0 { "Ann" } else { "Bob" };
        let author = format!("--author={who} <{who}@example.invalid>");
        lab.git(&["commit", "-q", "--allow-empty", &author, "-m", "turn"])?;
    }
    lab.commit("last of Ann", &[("a.txt", "1\n")])?;
    let old = lab.head()?;
    let said = lab.fold("1")?;
    said.says(1, &["102", "1 was asked", "author", "Next step: ", "git"]);
    assert_eq!(lab.head()?, old);
    lab.git(&["reset", "-q", "--soft", "HEAD~1"])?;
    lab.git(&[
        "commit",
        "-q",
        "-m",
        "same author",
        "--author=Ann <Ann@example.invalid>",
    ])?;
    let said = lab.fold("1")?;
    said.says(
        1,
        &[
            "folded 102 commits into 101",
            "1 was asked",
            "branch work-first",
        ],
    );
    assert_eq!(lab.count()?, 101);
    Ok(())
}

const CRITERIA: &str = "features/total/criteria.json";
const TEST: &str = "packages/app/total.test.ts";
const FIX: &str = "packages/sum/index.ts";
const BROKEN: &str = "export const sum = (a: number, b: number): number => a - b;\n";
const FIXED: &str = "export const sum = (a: number, b: number): number => a + b;\n";
const CHECK: &str = "import { expect, test } from \"bun:test\";\nimport { sum } from \"@t/sum\";\ntest(\"keeps the total\", () => {\n  expect(sum(2, 3)).toBe(5);\n});\n";
const ROWS: &str = r#"{"schema_version":1,"outcome":"The total is right","scope":"sum","undo":"revert","criteria":[{"id":"total-is-kept","text":"The total is the sum","proof":{"kind":"regression","file":"packages/app/total.test.ts","test":"keeps the total","fixes":["packages/sum/index.ts"],"same_cause":["none"]}}]}"#;
const LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "t",
    },
    "packages/app": {
      "name": "@t/app",
      "version": "1.0.0",
      "dependencies": {
        "@t/sum": "workspace:*",
      },
    },
    "packages/sum": {
      "name": "@t/sum",
      "version": "1.0.0",
    },
  },
  "packages": {
    "@t/app": ["@t/app@workspace:packages/app"],

    "@t/sum": ["@t/sum@workspace:packages/sum"],
  }
}
"#;

/// A workspace whose `main` holds the broken sum.
fn project(name: &str) -> Result<Lab, Box<dyn Error>> {
    project_in(name, "")
}

/// The same workspace in a folder of the repository; `folder` is empty or ends with `/`.
fn project_in(name: &str, folder: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    lab.git(&["switch", "-q", "main"])?;
    let files = [
        (".gitignore", "node_modules\n"),
        (
            "package.json",
            "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\"]}\n",
        ),
        ("bun.lock", LOCK),
        (
            "packages/sum/package.json",
            "{\"name\":\"@t/sum\",\"version\":\"1.0.0\",\"main\":\"index.ts\"}\n",
        ),
        (FIX, BROKEN),
        (
            "packages/app/package.json",
            "{\"name\":\"@t/app\",\"version\":\"1.0.0\",\"dependencies\":{\"@t/sum\":\"workspace:*\"}}\n",
        ),
    ];
    let files = files.map(|(path, text)| (format!("{folder}{path}"), text));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), *text))
        .collect();
    lab.commit("project", &files)?;
    lab.git(&["switch", "-q", "-C", "work"])?;
    Ok(lab)
}

fn verify(lab: &Lab) -> Result<Said, Box<dyn Error>> {
    lab.start(&[
        "plan", "--base", "main", "--file", CRITERIA, "--moment", "verify",
    ])
}

#[test]
fn the_commit_before_the_first_fix_of_a_row_keeps_its_tree_and_the_proof_still_runs() -> Tested {
    let lab = project("fold-row")?;
    lab.commit("rows", &[(CRITERIA, ROWS)])?;
    lab.commit("test first", &[(TEST, CHECK)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.commit("more", &[("notes.txt", "1\n")])?;
    let before = lab.trees()?;
    let said = lab.fold("1")?;
    said.says(
        0,
        &[
            "folded 4 commits into 2",
            "1 was asked",
            "total-is-kept",
            CRITERIA,
        ],
    );
    assert_eq!(lab.subjects()?, ["rows", "fix"]);
    assert_eq!(lab.trees()?, [before[1].clone(), before[3].clone()]);
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_row_whose_test_came_after_its_fix_keeps_the_commit_that_its_proof_runs_on() -> Tested {
    let lab = project("fold-late-test")?;
    let near = CHECK.replace("@t/sum", "./near");
    assert_ne!(near, CHECK);
    let place = "packages/app/near.ts";
    lab.commit("near", &[(place, "export { sum } from \"@t/sum\";\n")])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.commit("test", &[(CRITERIA, ROWS), (TEST, &near)])?;
    verify(&lab)?.says(0, &["proved"]);
    lab.fold("1")?
        .says(0, &["folded 3 commits into 2", "total-is-kept"]);
    lab.commit("more", &[("notes.txt", "1\n")])?;
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_row_whose_test_text_changed_keeps_the_commit_that_its_proof_runs_on() -> Tested {
    let lab = project("fold-changed-test")?;
    let near = CHECK.replace("@t/sum", "./near");
    let first = near.replace("toBe(", "not.toBe(");
    assert_ne!(first, near);
    let part = format!("{BROKEN}// A first part.\n");
    lab.commit(
        "near",
        &[("packages/app/near.ts", "export { sum } from \"@t/sum\";\n")],
    )?;
    lab.commit("part", &[(FIX, &part)])?;
    lab.commit("test", &[(CRITERIA, ROWS), (TEST, &first)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.commit("last text", &[(TEST, &near)])?;
    verify(&lab)?.says(0, &["proved"]);
    lab.fold("1")?
        .says(0, &["folded 5 commits into 2", "total-is-kept"]);
    lab.commit("more", &[("notes.txt", "1\n")])?;
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_fix_that_a_later_commit_takes_back_stays_apart_from_it() -> Tested {
    let lab = project("fold-taken-back")?;
    lab.commit("rows", &[(CRITERIA, ROWS), (TEST, CHECK)])?;
    lab.commit("try", &[(FIX, FIXED)])?;
    lab.commit("take back", &[(FIX, BROKEN), ("notes.txt", "1\n")])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    let before = lab.trees()?;
    lab.fold("3")?.says(0, &["folded 4 commits into 3"]);
    let after = lab.trees()?;
    assert_eq!(after.get(..2), before.get(..2), "{after:?}");
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

/// Stores one clean round of `hard-eng review` for the head of the branch.
fn clean_review(lab: &Lab) -> Tested {
    let start = lab.git(&["merge-base", "main", "HEAD"])?;
    let brief = review(lab)?.out;
    let (_, end) = brief.rsplit_once("\nEnd mark: ").ok_or("no end mark")?;
    let end = end.lines().next().ok_or("no word of the end mark")?;
    let reply = format!(
        "{{\"diff\":\"{start}..{}\",\"end\":\"{end}\",\"findings\":[]}}",
        lab.head()?
    );
    let file = lab.top.join("reply.json");
    fs::write(&file, reply)?;
    let file = hard_eng::git::path_text(&file)?;
    lab.start(&["review", "--base", "main", "--reply", file])?
        .says(0, &["hard-eng review: clean"]);
    Ok(())
}

fn review(lab: &Lab) -> Result<Said, Box<dyn Error>> {
    lab.start(&["review", "--base", "main"])
}

#[test]
fn a_stored_review_holds_after_commits_were_joined() -> Tested {
    let lab = Lab::new("fold-review")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    clean_review(&lab)?;
    lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
    review(&lab)?.says(0, &["hard-eng review: clean"]);
    Ok(())
}

#[test]
fn a_clean_join_of_the_default_branch_owes_no_new_review() -> Tested {
    let lab = Lab::new("fold-join-review")?;
    lab.commit("own", &[("a.txt", "1\n")])?;
    clean_review(&lab)?;
    for hotfix in ["x.txt", "y.txt"] {
        lab.git(&["switch", "-q", "main"])?;
        lab.commit("hotfix", &[(hotfix, "1\n")])?;
        lab.git(&["switch", "-q", "work"])?;
    }
    lab.git(&["merge", "-q", "--no-ff", "-m", "join main", "main"])?;
    review(&lab)?.says(0, &["hard-eng review: clean"]);
    lab.commit("late own work", &[("a.txt", "2\n")])?;
    let said = review(&lab)?;
    said.says(0, &["Review brief: round 2"]);
    Ok(())
}

/// `develop` with a commit of its own, `main` with two merged hotfixes that `origin` holds, and `work` at `develop`.
fn two_hotfixes(name: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    let shared: String = (0..40).map(|line| format!("line {line}\n")).collect();
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("shared", &[("shared.txt", &shared)])?;
    lab.git(&["switch", "-q", "-c", "develop"])?;
    let ours = shared.replace("line 0\n", "line zero\n");
    lab.commit("of develop", &[("shared.txt", &ours)])?;
    for (branch, line) in [("first", "line 20\n"), ("second", "line 39\n")] {
        lab.git(&["switch", "-q", "-c", branch, "main"])?;
        let now = fs::read_to_string(lab.root.join("shared.txt"))?;
        let now = now.replace(line, "repaired\n");
        lab.commit(branch, &[("shared.txt", &now), (branch, "1\n")])?;
        lab.git(&["switch", "-q", "main"])?;
        lab.git(&["merge", "-q", "--no-ff", "-m", "land", branch])?;
    }
    lab.git(&["update-ref", "refs/remotes/origin/main", "main"])?;
    lab.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    lab.git(&["switch", "-q", "-C", "work", "develop"])?;
    Ok(lab)
}

fn review_for_develop(lab: &Lab) -> Result<Said, Box<dyn Error>> {
    lab.start(&["review", "--base", "develop"])
}

const JOIN: [&str; 6] = ["merge", "-q", "--no-ff", "-m", "join main", "main"];
const NOT_NEEDED: &str = "hard-eng review: not needed";

#[test]
fn a_clean_join_of_two_landed_hotfixes_into_another_branch_owes_no_review() -> Tested {
    let lab = two_hotfixes("fold-join-hotfixes")?;
    lab.git(&JOIN)?;
    review_for_develop(&lab)?.says(0, &[NOT_NEEDED, "origin/main"]);
    // The base went on, and the branch took it in with a second join.
    lab.git(&["switch", "-q", "develop"])?;
    lab.commit("more of develop", &[("more.txt", "1\n")])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["merge", "-q", "--no-ff", "-m", "join develop", "develop"])?;
    review_for_develop(&lab)?.says(0, &[NOT_NEEDED]);
    Ok(())
}

#[test]
fn a_join_with_work_that_the_default_branch_lacks_keeps_its_review() -> Tested {
    let lab = two_hotfixes("fold-join-own-work")?;
    let from = lab.head()?;
    let brief = "Review brief: round 1";

    lab.git(&JOIN)?;
    let join = lab.head()?;
    lab.commit("own", &[("own.txt", "1\n")])?;
    review_for_develop(&lab)?.says(0, &[brief]);

    lab.git(&["reset", "-q", "--hard", &join])?;
    write(&lab.root, "slipped-in.txt", "1\n")?;
    lab.git(&["add", "-A"])?;
    lab.git(&["commit", "-q", "--amend", "--no-edit"])?;
    review_for_develop(&lab)?.says(0, &[brief]);

    // A hotfix that is on `main` here and not on the remote has landed nowhere.
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("not pushed", &[("late.txt", "1\n")])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["reset", "-q", "--hard", &from])?;
    lab.git(&JOIN)?;
    review_for_develop(&lab)?.says(0, &[brief]);
    lab.git(&["update-ref", "refs/remotes/origin/main", "main"])?;
    review_for_develop(&lab)?.says(0, &[NOT_NEEDED]);
    lab.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
    review_for_develop(&lab)?.says(0, &[brief]);
    Ok(())
}

#[test]
fn a_join_whose_conflict_was_solved_by_hand_keeps_its_review() -> Tested {
    let lab = two_hotfixes("fold-join-conflict")?;
    lab.git(&["switch", "-q", "develop"])?;
    lab.commit("same place", &[("first", "2\n")])?;
    lab.git(&["switch", "-q", "-C", "work", "develop"])?;
    assert!(lab.git(&JOIN).is_err(), "the join has no conflict");
    lab.commit("join main", &[("first", "1\n")])?;
    assert_eq!(
        lab.git(&["rev-list", "--count", "--merges", "-1", "HEAD"])?,
        "1"
    );
    review_for_develop(&lab)?.says(0, &["Review brief: round 1"]);
    Ok(())
}

#[test]
fn an_open_point_on_a_join_of_landed_hotfixes_still_counts() -> Tested {
    let lab = two_hotfixes("fold-join-open-point")?;
    lab.git(&JOIN)?;
    let join = lab.head()?;
    lab.commit("own", &[("own.txt", "1\n")])?;
    let brief = review_for_develop(&lab)?.out;
    let end = brief.rsplit_once("\nEnd mark: ").ok_or("no end mark")?.1;
    let end = end.lines().next().ok_or("no word of the end mark")?;
    let start = lab.git(&["rev-parse", "develop"])?;
    let finding = r#"{"place":{"file":"first"},"kind":"must_fix","claim":"wrong","trigger":"a call","remedy":"repair it"}"#;
    let reply = format!(
        "{{\"diff\":\"{start}..{}\",\"end\":\"{end}\",\"findings\":[{finding}]}}",
        lab.head()?
    );
    let file = lab.top.join("reply.json");
    fs::write(&file, reply)?;
    let file = hard_eng::git::path_text(&file)?;
    lab.start(&["review", "--base", "develop", "--reply", file])?
        .says(1, &["hard-eng review: repair"]);
    lab.git(&["reset", "-q", "--hard", &join])?;
    let said = review_for_develop(&lab)?;
    assert!(!said.out.contains(NOT_NEEDED), "{said:?}");
    Ok(())
}

#[test]
fn a_clean_join_of_the_default_branch_judges_no_landed_row_again() -> Tested {
    let lab = project("fold-join-rows")?;
    lab.commit("own", &[("own.txt", "1\n")])?;
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("rows", &[(CRITERIA, ROWS), (TEST, CHECK)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["merge", "-q", "--no-ff", "-m", "join main", "main"])?;
    let said = verify(&lab)?;
    said.says(0, &["total-is-kept", "verified 1 rows"]);
    assert!(!said.out.contains("proved"), "{said:?}");
    Ok(())
}

#[test]
fn a_base_after_the_rows_still_keeps_the_boundary_before_their_first_fix() -> Tested {
    let lab = project("fold-late-base")?;
    let main = lab.git(&["rev-parse", "main"])?;
    lab.git(&["update-ref", "refs/remotes/origin/main", &main])?;
    lab.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    let from = lab.commit("rows and test", &[(CRITERIA, ROWS), (TEST, CHECK)])?;
    lab.commit("other", &[("notes.txt", "1\n")])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.commit("more", &[("notes.txt", "2\n")])?;
    let before = lab.trees()?;
    lab.start(&["fold", "--base", &from, "--max", "1"])?
        .says(0, &["folded 3 commits into 2", "total-is-kept"]);
    assert_eq!(
        lab.trees()?,
        [before[0].clone(), before[1].clone(), before[3].clone()]
    );
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_signed_commit_that_is_written_new_loses_its_signature_and_is_counted() -> Tested {
    let lab = Lab::new("fold-signed")?;
    let signature =
        "gpgsig -----BEGIN PGP SIGNATURE-----\n \n fake\n -----END PGP SIGNATURE-----\n";
    let first = lab.raw_commit(signature, "kept as it is")?;
    for (text, message) in [("1\n", "joined"), ("2\n", "joined too")] {
        write(&lab.root, "b.txt", text)?;
        lab.git(&["add", "-A"])?;
        lab.raw_commit(signature, message)?;
    }
    lab.commit("last", &[("a.txt", "1\n")])?;
    lab.fold("3")?.says(
        0,
        &[
            "folded 4 commits into 3",
            "2 signed commits lost their signature",
        ],
    );
    assert_eq!(lab.git(&["rev-parse", "HEAD~2"])?, first);
    Ok(())
}

#[test]
fn rows_of_a_project_in_a_folder_keep_their_boundary_from_any_start() -> Tested {
    let lab = project_in("fold-folder", "app/")?;
    let at = |path: &str| format!("app/{path}");
    lab.commit("rows", &[(&at(CRITERIA), ROWS)])?;
    lab.commit("test first", &[(&at(TEST), CHECK)])?;
    lab.commit("fix", &[(&at(FIX), FIXED)])?;
    lab.commit("more", &[("notes.txt", "1\n")])?;
    let before = lab.trees()?;
    let old = lab.head()?;
    for root in [".", "app"] {
        lab.git(&["reset", "-q", "--soft", &old])?;
        lab.start(&["fold", "--base", "main", "--max", "1", "--root", root])?
            .says(0, &["folded 4 commits into 2", "total-is-kept"]);
        assert_eq!(lab.trees()?, [before[1].clone(), before[3].clone()]);
    }
    Ok(())
}

#[test]
fn a_row_whose_test_or_fix_is_not_found_is_refused_by_name() -> Tested {
    let lab = project("fold-not-found")?;
    lab.commit("rows", &[(CRITERIA, ROWS)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.refuses("1", "row total-is-kept of features/total/criteria.json")?;
    let elsewhere = ROWS.replace("packages/sum/index.ts", "packages/sum/absent.ts");
    lab.commit("test", &[(TEST, CHECK), (CRITERIA, &elsewhere)])?;
    lab.refuses("1", "packages/sum/absent.ts")?;
    Ok(())
}

#[test]
fn main_and_master_are_refused_when_the_remote_names_no_default() -> Tested {
    for name in ["main", "master"] {
        let lab = Lab::new(&format!("fold-unnamed-{name}"))?;
        lab.git(&["switch", "-q", "-C", name])?;
        let base = lab.head()?;
        lab.git(&["remote", "add", "origin", "/absent/origin"])?;
        lab.commit("one", &[("a.txt", "1\n")])?;
        lab.commit("two", &[("a.txt", "2\n")])?;
        let old = lab.head()?;
        lab.start(&["fold", "--base", &base, "--max", "1"])?
            .says(1, &["default branch", "Next step: "]);
        assert_eq!(lab.head()?, old);
    }
    Ok(())
}

#[test]
fn a_new_commit_with_another_tree_than_the_old_one_moves_nothing() -> Tested {
    let lab = Lab::new("fold-other-tree")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    write(&lab.root, "a.txt", "2\n")?;
    lab.git(&["add", "-A"])?;
    let other = lab.git(&["rev-parse", "main^{tree}"])?;
    lab.raw_commit(&format!("tree {other}\n"), "two tree lines")?;
    lab.refuses("1", "another tree")?;
    Ok(())
}

#[test]
fn a_last_part_that_git_reads_as_trailers_only_in_part_stays_whole() -> Tested {
    let lab = Lab::new("fold-part-trailers")?;
    let last = "prose of the last part\nSigned-off-by: A <a@example.invalid>";
    let trailer = "Reviewed-by: R <r@example.invalid>";
    lab.commit(&format!("one\n\n{last}"), &[("a.txt", "1\n")])?;
    lab.commit(&format!("two\n\n{trailer}"), &[("a.txt", "2\n")])?;
    lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
    let joined = lab.git(&["log", "-1", "--format=%B"])?;
    assert_eq!(joined, format!("one\n\n{last}\n\ntwo\n\n{trailer}"));
    Ok(())
}

fn with_remote(lab: &Lab) -> Result<PathBuf, Box<dyn Error>> {
    let bare = lab.top.join("origin.git");
    let path = hard_eng::git::path_text(&bare)?;
    lab.git(&["init", "-q", "--bare", "-b", "main", path])?;
    lab.git(&["remote", "add", "origin", path])?;
    Ok(bare)
}

#[test]
fn an_upstream_with_a_commit_that_the_branch_lacks_refuses() -> Tested {
    let lab = Lab::new("fold-behind")?;
    with_remote(&lab)?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    let two = lab.commit("two", &[("a.txt", "2\n")])?;
    let theirs = lab.commit("theirs", &[("x.txt", "1\n")])?;
    lab.git(&["push", "-q", "-u", "origin", "work"])?;
    lab.git(&["update-ref", "refs/heads/work", &two])?;
    lab.git(&["reflog", "expire", "--expire=all", "--all"])?;
    lab.refuses("1", "git pull")?;
    lab.git(&["merge", "-q", "--ff-only", &theirs])?;
    lab.fold("1")?.says(0, &["folded 3 commits into 1"]);
    lab.commit("after the fold", &[("a.txt", "3\n")])?;
    lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
    Ok(())
}

#[test]
fn an_upstream_of_another_name_refuses_with_a_step_that_ends_the_refusal() -> Tested {
    for remote in ["origin", "my/up"] {
        let lab = Lab::new(&format!("fold-other-name-{}", remote.len()))?;
        with_remote(&lab)?;
        if remote != "origin" {
            lab.git(&["remote", "rename", "origin", remote])?;
        }
        lab.commit("one", &[("a.txt", "1\n")])?;
        lab.commit("two", &[("a.txt", "2\n")])?;
        lab.git(&["push", "-q", "-u", remote, "work:feature-x"])?;
        lab.refuses("1", "git branch -m feature-x")?;
        lab.git(&["branch", "-q", "-m", "feature-x"])?;
        lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
    }
    Ok(())
}

#[test]
fn a_subject_is_not_taken_as_a_trailer_when_a_branch_is_folded_again() -> Tested {
    let lab = Lab::new("fold-again")?;
    lab.commit("feat: total", &[("a.txt", "1\n")])?;
    lab.commit("chore: format", &[("a.txt", "2\n")])?;
    lab.commit("feat: tax", &[("b.txt", "1\n")])?;
    lab.commit("chore: format", &[("b.txt", "2\n")])?;
    lab.fold("2")?.says(0, &["folded 4 commits into 2"]);
    lab.commit("last", &[("c.txt", "1\n")])?;
    lab.fold("1")?.says(0, &["folded 3 commits into 1"]);
    let joined = lab.git(&["log", "-1", "--format=%B"])?;
    let kept: Vec<&str> = joined
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('('))
        .collect();
    assert_eq!(
        kept,
        [
            "feat: total",
            "chore: format",
            "feat: tax",
            "chore: format",
            "last"
        ],
        "{joined}"
    );
    assert_eq!(joined.matches("(commits joined").count(), 0, "{joined}");
    Ok(())
}

#[test]
fn a_co_author_ends_the_joined_message_past_comments_line_ends_and_settings() -> Tested {
    let who = "Co-authored-by: B <b@example.invalid>";
    let with_comments = format!("one\n\n{who}\n\n# Conflicts:\n#\ta.txt\n");
    let with_returns = format!("one\r\n\r\n{who}\r\n");
    let plain = format!("one\n\n{who}\n");
    for (at, (message, separators)) in [(with_comments, ":"), (with_returns, ":"), (plain, "#")]
        .into_iter()
        .enumerate()
    {
        let lab = Lab::new(&format!("fold-co-author-{at}"))?;
        lab.git(&["config", "trailer.separators", separators])?;
        lab.raw_commit("", &message)?;
        lab.commit("two", &[("a.txt", "1\n")])?;
        lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
        let joined = lab.git(&["log", "-1", "--format=%B"])?;
        assert!(
            joined.ends_with(&format!("two\n\n{who}")),
            "{at}: {joined:?}"
        );
    }
    Ok(())
}

#[test]
fn a_tag_a_branch_and_a_note_on_a_joined_commit_are_told() -> Tested {
    let lab = Lab::new("fold-names")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.git(&["tag", "-a", "-m", "tag", "v1"])?;
    lab.git(&["branch", "stacked"])?;
    lab.git(&["notes", "add", "-m", "a note"])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    lab.fold("1")?.says(
        0,
        &[
            "branch stacked and tag v1 stay on the old commits",
            "1 notes",
        ],
    );
    Ok(())
}

#[test]
fn a_base_that_git_does_not_know_is_refused_with_a_step() -> Tested {
    let lab = Lab::new("fold-no-base")?;
    lab.start(&["fold", "--base", "nosuch"])?
        .says(1, &["nosuch", "Next step: "]);
    Ok(())
}

/// The title of the row stands in two files; later one is deleted and the other takes the row's path.
fn moved_test(name: &str) -> Result<(Lab, String), Box<dyn Error>> {
    let lab = project(name)?;
    let (one, two) = ("packages/app/one.test.ts", "packages/app/two.test.ts");
    lab.commit("rows", &[(CRITERIA, ROWS)])?;
    let came = lab.commit("tests", &[(one, CHECK), (two, CHECK)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    for at in 0..6 {
        lab.commit("more", &[("notes.txt", &format!("{at}\n"))])?;
    }
    fs::remove_file(lab.root.join(two))?;
    lab.commit("one test goes", &[])?;
    fs::rename(lab.root.join(one), lab.root.join(TEST))?;
    lab.commit("the other moves", &[])?;
    Ok((lab, came))
}

#[test]
fn a_boundary_that_a_moved_test_needs_is_the_only_one_added() -> Tested {
    let (lab, _) = moved_test("fold-moved")?;
    lab.fold("1")?.says(0, &["folded 11 commits into 3"]);
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_late_base_keeps_the_proof_of_a_moved_test() -> Tested {
    let (lab, came) = moved_test("fold-moved-late")?;
    let main = lab.git(&["rev-parse", "main"])?;
    lab.git(&["update-ref", "refs/remotes/origin/main", &main])?;
    lab.git(&[
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ])?;
    lab.start(&["fold", "--base", &came, "--max", "1"])?
        .says(0, &["folded"]);
    verify(&lab)?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn of_equal_neighbours_the_groups_with_the_fewest_commits_are_joined_first() -> Tested {
    let lab = Lab::new("fold-fewest")?;
    for name in ["one", "two", "three", "four"] {
        lab.commit(name, &[(&format!("{name}.txt"), "1\n")])?;
    }
    lab.fold("2")?.says(0, &["folded 4 commits into 2"]);
    assert_eq!(lab.subjects()?, ["one", "three"]);
    Ok(())
}

#[test]
fn a_criteria_file_that_cannot_be_read_is_refused() -> Tested {
    let lab = project("fold-bad-rows")?;
    lab.commit("rows", &[(CRITERIA, "{")])?;
    lab.commit("more", &[("notes.txt", "1\n")])?;
    lab.refuses("1", "is not JSON")?;
    let without = ROWS.replace("\"test\":\"keeps the total\",", "");
    lab.commit("rows", &[(CRITERIA, &without)])?;
    lab.refuses("1", "has no id, file, test or fixes")?;
    Ok(())
}

#[test]
fn a_row_that_landed_before_the_branch_holds_no_boundary() -> Tested {
    let lab = project("fold-landed")?;
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("landed", &[(CRITERIA, ROWS), (TEST, CHECK), (FIX, FIXED)])?;
    lab.git(&["switch", "-q", "-C", "work"])?;
    let edited = ROWS.replace("The total is right", "The total stays right");
    lab.commit("words", &[(CRITERIA, &edited)])?;
    lab.commit("again", &[(FIX, BROKEN)])?;
    lab.fold("1")?.says(0, &["folded 2 commits into 1"]);
    Ok(())
}

#[test]
fn a_commit_made_while_fold_runs_stays_the_head_of_the_branch() -> Tested {
    let lab = Lab::new("fold-raced")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    let bin = lab.top.join("bin");
    let real = std::env::var("PATH")?;
    let once = lab.top.join("raced");
    let script = format!(
        "#!/bin/sh\nPATH='{real}'\ncase \"$*\" in *hash-object*) [ -e '{once}' ] || {{ : > '{once}'; git -c user.name=o -c user.email=o@example.invalid commit -q --allow-empty -m other; }};; esac\nexec git \"$@\"\n",
        once = hard_eng::git::path_text(&once)?
    );
    write(&lab.top, "bin/git", &script)?;
    std::fs::set_permissions(
        bin.join("git"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )?;
    let out = command::program()?
        .args(["fold", "--base", "main", "--max", "1"])
        .env(
            "PATH",
            format!("{}:{real}", hard_eng::git::path_text(&bin)?),
        )
        .env("HOME", "/absent/home")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .current_dir(&lab.root)
        .output()?;
    let err = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("update-ref"), "{err}");
    assert_eq!(lab.subjects()?, ["one", "two", "other"]);
    Ok(())
}

#[test]
fn a_preview_tells_the_count_and_the_boundaries_and_moves_nothing() -> Tested {
    let lab = Lab::new("fold-preview")?;
    lab.commit("one", &[("a.txt", "1\n")])?;
    lab.commit("two", &[("a.txt", "2\n")])?;
    let bob = "--author=Bob <bob@example.invalid>";
    lab.git(&["commit", "-q", "--allow-empty", bob, "-m", "three"])?;
    let held = || -> Result<[String; 2], Box<dyn Error>> {
        Ok([
            lab.git(&["for-each-ref"])?,
            lab.git(&["reflog", "show", "--all", "--format=%H %gs"])?,
        ])
    };
    let before = held()?;

    let said = lab.start(&["fold", "--base", "main", "--preview", "--max", "1"])?;
    said.says(
        0,
        &[
            "preview",
            "3 commits since the merge base would become 2",
            "1 was asked",
            "1 changes of author",
            "(three)",
            "Nothing moved",
        ],
    );
    assert!(!said.out.contains("update-ref"), "{said:?}");
    assert_eq!(held()?, before);

    let said = lab.start(&["fold", "--base", "main", "--preview"])?;
    said.says(
        0,
        &[
            "3 commits since the merge base would stay 3",
            "Nothing moved",
        ],
    );
    let said = lab.start(&["fold", "--preview", "--preview", "--base", "main"])?;
    said.says(2, &["usage"]);
    assert_eq!(held()?, before);
    Ok(())
}
