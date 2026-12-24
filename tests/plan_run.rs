#[path = "command/mod.rs"]
mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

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
        for (key, value) in [("grep.fullName", "true"), ("color.ui", "always")] {
            git(&project.top, &["config", key, value])?;
        }
        project.base = project.commit(&[])?;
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
        &["row 1 (total-is-kept): on the head the test fails, in a clean checkout"],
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
            "the history since the base is not one line: {merge}. Next step: fetch the whole history"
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
    project.plan_from(&landed, "verify")?.says(
        1,
        &["the base holds this row with another test name, file or fixes"],
    );
    Ok(())
}

#[test]
fn a_row_that_only_the_base_branch_changed_later_is_no_fault_of_a_branch_that_is_behind() -> Tested
{
    let project = Project::new("plan-behind")?;
    project.proved_in(&plain_test(), FIXED)?;
    git(&project.top, &["branch", "work"])?;
    let more = regression_row("total-is-kept", TEST, NAME, "note.txt");
    let tip = project.commit(&[("note.txt", "later\n"), (CRITERIA, &criteria(&[more]))])?;
    git(&project.top, &["switch", "-q", "work"])?;
    project.commit(&[("own.txt", "own\n")])?;
    project
        .plan_from(&tip, "verify")?
        .says(0, &["row 1 (total-is-kept): settled"]);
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
fn a_setting_that_hides_the_test_or_its_failure_does_not_reach_the_old_run() -> Tested {
    let project = Project::new("plan-hiding-settings")?;
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (
            "packages/app/bunfig.toml",
            "[test]\npathIgnorePatterns = [\"**\"]\nretry = 3\n[test.reporter]\njunit = \"own.xml\"\n",
        ),
        (TEST, &plain_test()),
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
fn a_file_that_does_not_parse_holds_no_test() -> Tested {
    let project = Project::new("plan-not-parsed")?;
    let broken = format!("{}\ntest(", plain_test());
    let landed = project.commit(&[("packages/app/broken.test.ts", &broken)])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &broken)])?;
    project.commit(&[(TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    project.commit(&[(TEST, &broken)])?;
    project
        .plan_from(&landed, "verify")?
        .says(1, &[&format!("{TEST} does not parse")]);
    Ok(())
}

#[test]
fn a_test_that_changes_after_it_failed_is_not_proved() -> Tested {
    let project = Project::new("plan-changed-test")?;
    let wrong = test_text(NAME, "expect(sum(2, 0)).toBe(99);");
    let easy = test_text(NAME, "expect(sum(2, 0)).toBe(2);");
    let old = project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &wrong)])?;
    let still = format!("{BROKEN}export const more = 1;\n");
    project.commit(&[(FIX, &still), (TEST, &easy)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[
            &format!("the test in {TEST} has another text than at the commit {old}"),
            "owed: the runs of 1 regression tests",
        ],
    );
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_test_file_is_no_fix() -> Tested {
    let project = Project::new("plan-test-as-fix")?;
    let row = regression_row("total-is-kept", TEST, NAME, TEST);
    project.commit(&[(CRITERIA, &criteria(&[row])), (TEST, &plain_test())])?;
    let wanted = format!("proof.fixes names the test file {TEST}");
    project.plan("verify")?.says(1, &[&wanted]);
    project.commit(&[(TEST, &format!("{}// more\n", plain_test()))])?;
    project.plan("verify")?.says(1, &[&wanted]);
    Ok(())
}

#[test]
fn a_fault_that_came_and_went_in_the_branch_is_no_regression() -> Tested {
    let project = Project::new("plan-own-fault")?;
    let landed = project.commit(&[(FIX, FIXED)])?;
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &plain_test()),
        (FIX, BROKEN),
    ])?;
    project.commit(&[(FIX, FIXED)])?;
    project.plan_from(&landed, "verify")?.says(
        1,
        &["row 1 (total-is-kept): no file of proof.fixes differs between the base and the head"],
    );
    Ok(())
}

#[test]
fn both_runs_have_a_clean_checkout_no_install_script_and_the_ci_setting() -> Tested {
    let project = Project::new("plan-same-ground")?;
    let manifest = "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\"],\"scripts\":{\"postinstall\":\"echo x > script-ran\"}}\n";
    let ground = test_text(
        NAME,
        "expect([existsSync(\"script-ran\"), process.env[\"CI\"], sum(2, 3)]).toEqual([false, \"true\", 5]);",
    );
    let ground = format!("import {{ existsSync }} from \"node:fs\";\n{ground}");
    project.commit(&[("package.json", manifest)])?;
    project
        .proved_in(&ground, FIXED)?
        .says(0, &["row 1 (total-is-kept): proved"]);
    let project = Project::new("plan-ignored-file")?;
    let reads = test_text(
        NAME,
        "expect([sum(1, 0), process.env[\"LIMIT\"]]).toEqual([1, \"5\"]);",
    );
    project.commit(&[(".gitignore", "node_modules\n.env\n")])?;
    project.write(&[(".env", "LIMIT=5\n")])?;
    let told = project.proved_in(&reads, FIXED)?;
    told.says(1, &["on the head the test fails"]);
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_landed_row_stays_settled_when_its_fix_file_is_gone() -> Tested {
    let project = Project::new("plan-fix-gone")?;
    project.proved_in(&plain_test(), FIXED)?;
    let moved = "packages/sum/total.ts";
    git(&project.top, &["mv", FIX, moved])?;
    let landed = project.commit(&[(
        "packages/sum/package.json",
        "{\"name\":\"@t/sum\",\"version\":\"1.0.0\",\"main\":\"total.ts\"}\n",
    )])?;
    let settled = "row 1 (total-is-kept): settled; the base holds the same row and the same test";
    project.plan_from(&landed, "verify")?.says(0, &[settled]);
    project.commit(&[("note.txt", "later\n")])?;
    project.plan_from(&landed, "verify")?.says(0, &[settled]);
    let new_row = regression_row("other", TEST, "is other", FIX);
    project.commit(&[(CRITERIA, &criteria(&[total_row(), new_row]))])?;
    project.plan_from(&landed, "verify")?.says(
        1,
        &[&format!(
            "row 2 (other): no commit since the base changes {FIX}"
        )],
    );
    Ok(())
}

#[test]
fn a_settled_row_whose_test_text_changed_says_that_no_run_shows_it() -> Tested {
    let project = Project::new("plan-settled-changed")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    project.commit(&[(TEST, &format!("{}// more\n", plain_test()))])?;
    project.plan_from(&landed, "verify")?.says(
        0,
        &["settled; the base holds the same row and the same test"],
    );
    project.commit(&[(TEST, &test_text(NAME, "expect(1).toBe(1);"))])?;
    project.plan_from(&landed, "verify")?.says(
        0,
        &["The text of the test changed since the base, and no run shows that it still catches the fault"],
    );
    Ok(())
}

#[test]
fn a_landed_row_follows_its_test_to_another_file() -> Tested {
    let project = Project::new("plan-settled-moved")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    let moved = "packages/app/moved.test.ts";
    git(&project.top, &["mv", TEST, moved])?;
    let row = regression_row("total-is-kept", moved, NAME, FIX);
    project.commit(&[(CRITERIA, &criteria(&[row]))])?;
    project.plan_from(&landed, "verify")?.says(
        0,
        &["settled; the base holds the same row and the same test"],
    );
    let row = regression_row("total-is-kept", moved, NAME, "note.txt");
    project.commit(&[(CRITERIA, &criteria(&[row])), ("note.txt", "x\n")])?;
    project.plan_from(&landed, "verify")?.says(
        1,
        &["the base holds this row with another test name, file or fixes"],
    );
    Ok(())
}

#[test]
fn the_line_ends_of_the_working_tree_change_no_answer() -> Tested {
    let project = Project::new("plan-line-ends")?;
    project.commit(&[(".gitattributes", "*.ts text eol=crlf\n")])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    fs::remove_file(project.root.join(TEST))?;
    git(&project.top, &["checkout", "--", TEST])?;
    assert!(fs::read_to_string(project.root.join(TEST))?.contains("\r\n"));
    project
        .plan("verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    Ok(())
}

#[test]
fn a_base_that_cannot_be_read_as_text_or_paths_stops_no_good_branch() -> Tested {
    let project = Project::new("plan-odd-base")?;
    let not_text = |path: &str| -> Tested {
        project.write(&[(path, "")])?;
        fs::write(
            project.root.join(path),
            [plain_test().as_bytes(), b"\xff"].concat(),
        )?;
        Ok(())
    };
    not_text(CRITERIA)?;
    not_text("packages/app/broken.test.ts")?;
    let first = project.commit(&[])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    let proved = "row 1 (total-is-kept): proved";
    project.plan_from(&first, "verify")?.says(0, &[proved]);

    let project = Project::new("plan-odd-fixes")?;
    let odd = regression_row("odd", TEST, NAME, "../x");
    let second = project.commit(&[(CRITERIA, &criteria(&[odd]))])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project.plan_from(&second, "verify")?.says(0, &[proved]);

    let project = Project::new("plan-file-to-folder")?;
    let part = "packages/sum/part";
    let row = regression_row("total-is-kept", TEST, NAME, part);
    project.commit(&[(CRITERIA, &criteria(&[row])), (TEST, &plain_test())])?;
    project.commit(&[(part, "part\n"), (FIX, FIXED)])?;
    project.plan("verify")?.says(0, &[proved]);
    fs::remove_file(project.root.join(part))?;
    let landed = project.commit(&[("packages/sum/part/index.ts", "export {};\n")])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(
        1,
        &["row 1: proof.fixes item 1 names packages/sum/part, which neither"],
    );
    told.lacks(&["report this as a fault of hard-eng"]);
    Ok(())
}

#[test]
fn a_folder_of_a_landed_fix_that_became_a_file_is_a_fault_of_the_row() -> Tested {
    let project = Project::new("plan-folder-to-file")?;
    let part = "packages/sum/part/x.ts";
    let row = regression_row("total-is-kept", TEST, NAME, part);
    project.commit(&[(CRITERIA, &criteria(&[row])), (TEST, &plain_test())])?;
    project.commit(&[(part, "export {};\n"), (FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    fs::remove_dir_all(project.root.join("packages/sum/part"))?;
    let landed = project.commit(&[("packages/sum/part", "part\n")])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(
        1,
        &["row 1: proof.fixes item 1 names packages/sum/part/x.ts"],
    );
    told.lacks(&["report this as a fault of hard-eng"]);
    Ok(())
}

#[test]
fn a_landed_row_stays_settled_when_a_commit_breaks_its_test_and_the_next_repairs_it() -> Tested {
    let project = Project::new("plan-broken-between")?;
    let first = project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    let landed = project.commit(&[(FIX, FIXED)])?;
    project.commit(&[(TEST, "test(\n")])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(1, &["holds no test of this name"]);
    told.lacks(&["settled"]);
    project.commit(&[(TEST, &plain_test())])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): settled"]);
    let before = git(&project.root, &["rev-parse", &format!("{first}^")])?;
    project
        .plan_from(&before, "verify")?
        .says(1, &["join it with the commit that puts the test back"]);
    Ok(())
}

#[test]
fn a_clone_without_the_whole_history_is_told_to_fetch_it() -> Tested {
    let project = Project::new("plan-shallow")?;
    let base = git(&project.root, &["rev-parse", "HEAD"])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    let head = git(&project.root, &["rev-parse", "HEAD"])?;
    let cut = git(&project.root, &["rev-parse", "HEAD^"])?;
    let shallow = project.root.join(".git/shallow");
    for commit in [head, cut] {
        fs::write(&shallow, format!("{commit}\n"))?;
        project
            .plan_from(&base, "verify")?
            .says(1, &["git fetch --unshallow"]);
    }
    fs::remove_file(shallow)?;
    project.plan_from(&base, "verify")?.says(0, &["proved"]);
    Ok(())
}

#[test]
fn a_head_test_that_is_no_plain_call_is_told_one_time() -> Tested {
    let project = Project::new("plan-one-fault")?;
    let turned = plain_test().replace("test(\"", "test.failing(\"");
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED), (TEST, &turned)])?;
    let told = project.plan("verify")?;
    told.says(1, &["marks this test with failing"]);
    told.lacks(&["has another text"]);
    Ok(())
}

#[test]
fn a_criteria_file_that_git_ignores_is_refused() -> Tested {
    let project = Project::new("plan-ignored")?;
    project.commit(&[(".gitignore", "node_modules\nfeatures\n")])?;
    project.write(&[(CRITERIA, &criteria(&[total_row()]))])?;
    for moment in ["plan", "verify"] {
        project
            .plan(moment)?
            .says(1, &[&format!("Git ignores {CRITERIA}")]);
    }
    Ok(())
}

#[test]
fn a_change_outside_the_folder_of_the_project_is_no_fix() -> Tested {
    let project = Project::inside("plan-outside", "site")?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    let outside = project.top.join(FIX);
    fs::create_dir_all(outside.parent().ok_or("a file has a folder")?)?;
    fs::write(&outside, FIXED)?;
    project.commit(&[])?;
    project
        .plan("verify")?
        .says(1, &[&format!("no commit since the base changes {FIX}")]);
    Ok(())
}

#[test]
fn a_test_in_a_modules_folder_is_not_the_test_of_the_row() -> Tested {
    let project = Project::new("plan-modules")?;
    let path = "packages/app/node_modules/x/total.test.ts";
    project.write(&[(path, &plain_test())])?;
    git(&project.top, &["add", "-f", path])?;
    let landed = project.commit(&[])?;
    git(&project.top, &["rm", "-q", "--cached", path])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    Ok(())
}

#[test]
fn a_file_that_the_index_hides_stops_the_plan_moment() -> Tested {
    let project = Project::new("plan-hidden")?;
    project.write(&[(CRITERIA, &criteria(&[total_row()]))])?;
    git(&project.top, &["update-index", "--assume-unchanged", FIX])?;
    project
        .plan("plan")?
        .says(1, &["hidden from the check by the index"]);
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
