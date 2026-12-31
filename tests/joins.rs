#[path = "command/mod.rs"]
mod command;
mod scratch;
mod sealed;
mod support;

use scratch::scratch;
use sealed::own_git;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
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

/// Stores one clean round of `hard-eng review` for the head of the branch.
fn clean_review(lab: &Lab) -> Tested {
    let start = lab.git(&["merge-base", "main", "HEAD"])?;
    let brief = review(lab)?.out;
    let (_, end) = brief.rsplit_once("\nEnd mark: ").ok_or("no end mark")?;
    let end = end.lines().next().ok_or("no word of the end mark")?;
    let (_, file) = brief
        .split_once("\nChanged files:\n  ")
        .ok_or("no changed file")?;
    let file = file.lines().next().ok_or("no name")?;
    let reply = format!(
        "{{\"diff\":\"{start}..{}\",\"end\":\"{end}\",\"findings\":[],\"checked\":[\"{file}:1\"]}}",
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
fn a_clean_join_of_the_default_branch_owes_no_new_review() -> Tested {
    let lab = Lab::new("join-review")?;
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
    let lab = two_hotfixes("join-hotfixes")?;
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
    let lab = two_hotfixes("join-own-work")?;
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
    let lab = two_hotfixes("join-conflict")?;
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
    let lab = two_hotfixes("join-open-point")?;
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
    let lab = project("join-rows")?;
    lab.commit("own", &[("own.txt", "1\n")])?;
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("rows", &[(CRITERIA, ROWS), (TEST, CHECK)])?;
    lab.commit("fix", &[(FIX, FIXED)])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["merge", "-q", "--no-ff", "-m", "join main", "main"])?;
    let said = verify(&lab)?;
    said.says(0, &["total-is-kept", "pass for 1 rows"]);
    assert!(!said.out.contains("proved"), "{said:?}");
    Ok(())
}
