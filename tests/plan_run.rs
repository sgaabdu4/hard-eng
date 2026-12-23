#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Tested = Result<(), Box<dyn Error>>;

const CRITERIA: &str = "features/total/criteria.json";
const TEST: &str = "packages/app/total.test.ts";
const FIX: &str = "packages/sum/index.ts";
const NAME: &str = "keeps the total";
const BROKEN: &str = "export const sum = (a: number, b: number): number => a - b;\n";
const FIXED: &str = "export const sum = (a: number, b: number): number => a + b;\n";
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

struct Project {
    root: PathBuf,
    top: PathBuf,
    base: String,
}

struct Told {
    code: Option<i32>,
    out: String,
}

impl Told {
    fn says(&self, code: i32, texts: &[&str]) {
        assert_eq!(self.code, Some(code), "{}", self.out);
        for text in texts {
            assert!(self.out.contains(text), "no {text:?} in:\n{}", self.out);
        }
    }

    fn lacks(&self, texts: &[&str]) {
        for text in texts {
            assert!(!self.out.contains(text), "{text:?} in:\n{}", self.out);
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn test_text(name: &str, check: &str) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ sum }} from \"@t/sum\";\ntest(\"{name}\", () => {{\n  {check}\n}});\n"
    )
}

fn plain_test() -> String {
    test_text(NAME, "expect(sum(2, 3)).toBe(5);")
}

fn regression_row(id: &str, file: &str, name: &str, fix: &str) -> String {
    format!(
        r#"{{"id":"{id}","text":"The total is the sum","proof":{{"kind":"regression","file":"{file}","test":"{name}","fixes":["{fix}"],"same_cause":["secret-words"]}}}}"#
    )
}

fn test_row(id: &str, kind: &str, file: &str, name: &str) -> String {
    format!(
        r#"{{"id":"{id}","text":"The total is shown","proof":{{"kind":"{kind}","file":"{file}","test":"{name}"}}}}"#
    )
}

fn criteria(rows: &[String]) -> String {
    format!(
        r#"{{"schema_version":1,"outcome":"The total is right","scope":"sum","undo":"revert","criteria":[{}]}}"#,
        rows.join(",")
    )
}

fn total_row() -> String {
    regression_row("total-is-kept", TEST, NAME, FIX)
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        Project::inside(name, "")
    }

    fn inside(name: &str, folder: &str) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?.join("repo");
        let mut project = Project {
            root: top.join(folder),
            top,
            base: String::new(),
        };
        project.write(&[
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
            (
                "packages/app/old.test.ts",
                "import { test } from \"bun:test\";\ntest(\"is old\", () => {});\n",
            ),
        ])?;
        git(&project.top, &["init", "-q", "-b", "main"])?;
        project.base = project.commit(&[])?;
        let version = fs::read_dir(command::bun_dir()?)?
            .next()
            .ok_or("bun is not installed: run hard-eng tools install")??;
        let done = Command::new(version.path().join("bun"))
            .args(["install", "--frozen-lockfile", "--ignore-scripts"])
            .current_dir(&project.root)
            .output()?;
        if !done.status.success() {
            return Err(format!("bun install: {}", done.stderr.escape_ascii()).into());
        }
        Ok(project)
    }

    fn write(&self, files: &[(&str, &str)]) -> Tested {
        for (path, text) in files {
            let path = self.root.join(path);
            fs::create_dir_all(path.parent().ok_or("a file has a folder")?)?;
            fs::write(path, text)?;
        }
        Ok(())
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        self.write(files)?;
        git(&self.top, &["add", "-A"])?;
        git(
            &self.top,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        git(&self.top, &["rev-parse", "HEAD"])
    }

    fn plan(&self, moment: &str) -> Result<Told, Box<dyn Error>> {
        self.plan_from(&self.base, moment)
    }

    fn plan_from(&self, base: &str, moment: &str) -> Result<Told, Box<dyn Error>> {
        self.ask(&["--base", base, "--file", CRITERIA, "--moment", moment])
    }

    fn ask(&self, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        let out = command::program()?
            .arg("plan")
            .args(words)
            .current_dir(&self.root)
            .output()?;
        Ok(Told {
            code: out.status.code(),
            out: String::from_utf8([out.stdout, out.stderr].concat())?,
        })
    }

    fn proved_in(&self, test: &str, fix: &str) -> Result<Told, Box<dyn Error>> {
        self.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, test)])?;
        self.commit(&[(FIX, fix)])?;
        self.plan("verify")
    }
}

#[test]
fn a_plan_may_name_files_that_the_work_adds_and_a_fault_stops_it() -> Tested {
    let project = Project::new("plan-moment")?;
    let new_test = test_row("shown", "test", "packages/app/new.test.ts", "is shown");
    let old_test = test_row("old", "pin", "packages/app/old.test.ts", "is old");
    project.write(&[(CRITERIA, &criteria(&[new_test, old_test.clone()]))])?;
    project.plan("plan")?.says(
        0,
        &[
            "row 1: waiting: proof.file names packages/app/new.test.ts; this tree does not hold it yet",
            "2 rows, 1 wait for files",
        ],
    );
    let no_rule = r#"{"id":"r","text":"t","proof":{"kind":"rule","rule":"no-such-rule"}}"#;
    let bad = r#"{"id":"old","text":"","proof":{"kind":"test","file":"../x","test":"a"}}"#;
    project.write(&[(CRITERIA, &criteria(&[old_test, no_rule.into(), bad.into()]))])?;
    let told = project.plan("plan")?;
    told.says(
        1,
        &[
            "row 2: proof.rule names the rule no-such-rule, which the program does not hold",
            "row 3: id is also the ID of row 1",
            "row 3: text is empty",
            "row 3: proof.file is not a plain path",
        ],
    );
    let rule = r#"{"id":"r","text":"t","proof":{"kind":"rule","rule":"fixed-waits-tests"}}"#;
    project.write(&[(CRITERIA, &criteria(&[rule.into()]))])?;
    project.plan("plan")?.says(0, &["1 rows, 0 wait"]);
    Ok(())
}

#[test]
fn a_test_that_fails_on_the_old_code_and_passes_on_the_head_is_proved() -> Tested {
    let project = Project::new("plan-proved")?;
    let before = git(&project.top, &["worktree", "list"])?;
    let told = project.proved_in(&plain_test(), FIXED)?;
    let old = git(&project.top, &["rev-parse", "HEAD~1"])?;
    told.says(
        0,
        &[
            &format!(
                "row 1 (total-is-kept): proved; the test of {TEST} fails on the old code (commit {old}) and passes on the head"
            ),
            "verified 1 rows of features/total/criteria.json",
        ],
    );
    told.lacks(&["secret-words", NAME]);
    let worktrees = |text: &str| text.lines().count();
    let after = git(&project.top, &["worktree", "list"])?;
    assert_eq!(worktrees(&after), worktrees(&before), "{after}");
    Ok(())
}

#[test]
fn a_project_in_a_folder_of_the_repository_is_proved_too() -> Tested {
    let project = Project::inside("plan-folder", "site one")?;
    project
        .proved_in(&plain_test(), FIXED)?
        .says(0, &["row 1 (total-is-kept): proved"]);
    Ok(())
}

#[test]
fn a_test_that_does_not_fail_by_its_own_check_on_the_old_code_is_not_proved() -> Tested {
    let old_code = "on the old code (commit ";
    let cases = [
        (
            "passes",
            test_text(NAME, "expect(sum(2, 0)).toBe(2);"),
            "the test passes, so it does not catch the fault",
        ),
        (
            "throws",
            test_text(NAME, "if (sum(2, 3) !== 5) throw new Error(\"no\");"),
            "the test stops on an error before its own check fails",
        ),
        (
            "load",
            format!(
                "import {{ sum as first }} from \"@t/sum\";\nif (first(2, 3) !== 5) throw new Error(\"no\");\n{}",
                plain_test()
            ),
            "the test stops on an error before its own check fails",
        ),
        (
            "skipped",
            plain_test().replace("test(\"", "test.skipIf(sum(2, 3) !== 5)(\""),
            "the test is skipped",
        ),
        (
            "slow",
            plain_test()
                .replace(
                    "() => {",
                    "async () => {\n  if (sum(2, 3) !== 5) await new Promise(() => {});",
                )
                .replace("});\n", "}, 50);\n"),
            "the test runs out of time",
        ),
    ];
    for (name, test, wanted) in cases {
        let project = Project::new(&format!("plan-not-red-{name}"))?;
        let told = project.proved_in(&test, FIXED)?;
        told.says(1, &["row 1 (total-is-kept): ", old_code, wanted]);
        told.lacks(&["proved;", "on the head"]);
    }
    Ok(())
}

#[test]
fn a_test_that_still_fails_on_the_head_is_not_proved() -> Tested {
    let project = Project::new("plan-head-red")?;
    let still = "export const sum = (a: number, b: number): number => a * b;\n";
    let told = project.proved_in(&plain_test(), still)?;
    told.says(
        1,
        &["row 1 (total-is-kept): on the head the test fails. Next step: finish the fix."],
    );
    told.lacks(&["on the old code"]);
    Ok(())
}

#[test]
fn every_fault_of_the_rows_is_told_in_one_run_and_no_test_starts() -> Tested {
    let project = Project::new("plan-all-faults")?;
    let twice = "import { test } from \"bun:test\";\ntest(\"two\", () => {});\ntest(\"two\", () => {});\ntest.failing(\"wrong\", () => {});\n";
    let rows = [
        total_row(),
        test_row("absent", "test", "packages/app/more.test.ts", "one"),
        test_row("double", "journey", "packages/app/more.test.ts", "two"),
        test_row("turned", "test", "packages/app/more.test.ts", "wrong"),
        test_row("other", "test", "packages/sum/index.ts", "x"),
        test_row("gone", "test", "packages/app/gone.test.ts", "x"),
        regression_row("late", "packages/app/late.test.ts", "is late", "bun.lock"),
        regression_row("was", "packages/app/old.test.ts", "is old", FIX),
    ];
    project.commit(&[
        (CRITERIA, &criteria(&rows)),
        (TEST, &plain_test()),
        ("packages/app/more.test.ts", twice),
    ])?;
    project.commit(&[
        (FIX, FIXED),
        ("packages/app/late.test.ts", &test_text("is late", "")),
    ])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[
            "row 2 (absent): packages/app/more.test.ts holds no test of this name",
            "row 3 (double): packages/app/more.test.ts holds this test name more than one time",
            "row 4 (turned): packages/app/more.test.ts marks this test with failing",
            "row 5 (other): packages/sum/index.ts is not a test file that this command can read",
            "row 6: proof.file names packages/app/gone.test.ts, which this tree does not hold",
            "row 7 (late): no commit since the base changes bun.lock",
            "row 7 (late): no commit after the one that adds the test changes a file of proof.fixes",
            "row 8 (was): the base already holds this test",
            "owed: the runs of 1 regression tests",
        ],
    );
    told.lacks(&["proved;", "row 1 "]);
    Ok(())
}

#[test]
fn a_change_that_is_not_committed_is_refused() -> Tested {
    let project = Project::new("plan-dirty")?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.write(&[(FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(1, &["the working tree is not the tree of HEAD"]);
    Ok(())
}

#[test]
fn a_history_with_a_merge_is_refused_by_its_commit() -> Tested {
    let project = Project::new("plan-merge")?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    git(&project.top, &["checkout", "-q", "-b", "side"])?;
    project.commit(&[("side.txt", "side\n")])?;
    git(&project.top, &["checkout", "-q", "main"])?;
    project.commit(&[(FIX, FIXED)])?;
    git(&project.top, &["merge", "-q", "--no-edit", "side"])?;
    let merge = git(&project.top, &["rev-parse", "HEAD"])?;
    project.plan("verify")?.says(
        1,
        &[&format!(
            "the history since the base is not one line: {merge}. Next step: rebase"
        )],
    );
    Ok(())
}

#[test]
fn a_row_that_the_base_holds_with_its_test_is_settled_and_starts_no_test() -> Tested {
    let project = Project::new("plan-settled")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    project.commit(&[("note.txt", "later\n")])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(0, &["row 1 (total-is-kept): settled"]);
    told.lacks(&["proved;"]);
    let more = regression_row("total-is-kept", TEST, NAME, "note.txt");
    project.commit(&[(CRITERIA, &criteria(&[more]))])?;
    project
        .plan_from(&landed, "verify")?
        .says(1, &["the base already holds this test"]);
    Ok(())
}

#[test]
fn a_test_that_moved_to_another_file_runs_from_its_old_file_on_the_old_code() -> Tested {
    let project = Project::new("plan-moved")?;
    let old = "packages/app/[id] first.test.ts";
    project.commit(&[(old, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    git(&project.top, &["mv", old, TEST])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()]))])?;
    project
        .plan("verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    Ok(())
}

#[test]
fn a_package_with_its_own_settings_runs_its_test_with_them() -> Tested {
    let project = Project::new("plan-own-settings")?;
    let preload = "packages/app/ready.ts";
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (
            "packages/app/bunfig.toml",
            "[test]\npreload = \"./ready.ts\"\n",
        ),
        (preload, "Object.assign(globalThis, { ready: 5 });\n"),
        (
            TEST,
            &test_text(
                NAME,
                "expect(sum(2, 3)).toBe(Reflect.get(globalThis, \"ready\"));",
            ),
        ),
    ])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    Ok(())
}

#[test]
fn an_old_commit_whose_packages_cannot_be_installed_leaves_its_row_owed() -> Tested {
    let project = Project::new("plan-no-install")?;
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &plain_test()),
        ("bun.lock", "{\n"),
    ])?;
    let old = git(&project.top, &["rev-parse", "HEAD"])?;
    project.commit(&[(FIX, FIXED), ("bun.lock", LOCK)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[
            "on the old code (commit ",
            "the test has no result",
            &format!("the packages of the commit {old} cannot be installed from its lock file"),
        ],
    );
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_test_name_that_stands_twice_in_the_report_gives_no_result() -> Tested {
    let project = Project::new("plan-twice-in-report")?;
    let looped = plain_test().replace("test(\"", "for (const _ of [1, 2]) test(\"");
    project.proved_in(&looped, FIXED)?.says(
        1,
        &["the test report names this test 2 times, so its result is not known"],
    );
    Ok(())
}

#[test]
fn an_old_commit_with_a_test_file_that_does_not_parse_is_named() -> Tested {
    let project = Project::new("plan-not-parsed")?;
    let broken = format!("{}\ntest(", plain_test());
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &broken)])?;
    let old = git(&project.top, &["rev-parse", "HEAD"])?;
    project.commit(&[(TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(1, &[&format!("{TEST} does not parse at the commit {old}")]);
    Ok(())
}

#[test]
fn wrong_words_print_the_usage_of_plan_and_exit_with_2() -> Tested {
    let project = Project::new("plan-usage")?;
    let base = project.base.as_str();
    let good = ["--base", base, "--file", CRITERIA, "--moment", "plan"];
    for (at, word, wanted) in [
        (0, "--bases", "--bases is not a flag of plan"),
        (2, "--base", "--base is given twice"),
        (
            3,
            "../c.json",
            "--file must be the path of the criteria file",
        ),
        (
            5,
            "now",
            "--moment is \"now\", and only plan or verify is known",
        ),
    ] {
        let mut words = good;
        if let Some(slot) = words.get_mut(at) {
            *slot = word;
        }
        project
            .ask(&words)?
            .says(2, &[wanted, "usage: hard-eng plan --base <commit>"]);
    }
    let mut missing = good;
    if let Some(slot) = missing.get_mut(3) {
        *slot = "features/none.json";
    }
    project.ask(&missing)?.says(
        1,
        &["features/none.json is not a regular file of the project"],
    );
    Ok(())
}
