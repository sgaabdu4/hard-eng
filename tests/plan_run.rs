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
        r#"{{"schema_version":1,"outcome":"The total is right","scope":"sum","undo":"revert","flow":"The same way","criteria":[{}]}}"#,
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
fn a_rule_that_check_prints_proves_a_row_and_a_wrong_name_lists_them() -> Tested {
    let project = Project::new("plan-printed-rules")?;
    let rows = |names: &[&str]| {
        let row = |name: &&str| {
            format!(r#"{{"id":"{name}","text":"t","proof":{{"kind":"rule","rule":"{name}"}}}}"#)
        };
        criteria(&names.iter().map(row).collect::<Vec<_>>())
    };
    let held = ["secrets", "doc-link", "doc-not-named"];
    project.write(&[(CRITERIA, &rows(&held))])?;
    project.plan("plan")?.says(0, &["3 rows, 0 wait"]);
    project.commit(&[(CRITERIA, &rows(&["secrets"]))])?;
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    project.commit(&[(CRITERIA, &rows(&["doc-link"]))])?;
    let unread = "names the rule doc-link, which no check reads";
    project.plan("verify")?.says(1, &[unread]);
    project.write(&[("node_modules/a/README.md", "# A\n")])?;
    git(&project.top, &["add", "-f", "node_modules/a/README.md"])?;
    project.commit(&[])?;
    project.plan("verify")?.says(1, &[unread]);
    project.commit(&[("README.md", "# App\n")])?;
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    project.write(&[(CRITERIA, &rows(&["own-rules", "no-such-rule"]))])?;
    let told = project.plan("plan")?;
    told.says(
        1,
        &[
            "row 1: proof.rule names the job own-rules, which is no rule. Next step: name one of these",
            "row 2: proof.rule names the rule no-such-rule, which the program does not hold",
            "doc-not-named",
        ],
    );
    Ok(())
}

#[test]
fn verify_counts_apart_the_rows_that_only_name_a_test_and_names_a_test_of_many_rows() -> Tested {
    let project = Project::new("plan-counts")?;
    let file = "functions/total.test.ts";
    let code = "Deno.test(\"adds a price\", () => {});\nDeno.test(\"adds two\", () => {});\n";
    let row = |id: &str, name: &str| test_row(id, "test", file, name);
    let rows = criteria(&[row("one", "adds a price"), row("two", "adds two")]);
    project.commit(&[
        (file, code),
        ("functions/deno.json", "{}\n"),
        (CRITERIA, &rows),
    ])?;
    let told = project.plan("verify")?;
    told.says(
        0,
        &[
            "pass for 2 rows",
            "0 backed by a run, now or before, and 2 only name",
            "2 only name a test or a rule",
        ],
    );
    assert!(!told.out.contains("verified"), "{}", told.out);
    assert!(!told.out.contains("stands for"), "{}", told.out);
    let shared = [
        row("one", "adds a price"),
        row("two", "adds a price"),
        row("three", "adds two"),
    ];
    project.commit(&[(CRITERIA, &criteria(&shared))])?;
    let line = "functions/total.test.ts \"adds a price\" stands for 2 rows (one, two): check that it shows each";
    project.plan("verify")?.says(0, &["pass for 3 rows", line]);
    Ok(())
}

#[test]
fn a_test_of_deno_proves_a_row() -> Tested {
    let project = Project::new("plan-deno-test")?;
    let file = "functions/total.test.ts";
    let code = "Deno.test(\"adds a price\", () => {});\nDeno.test({\n  name: \"adds two\",\n  fn() {},\n});\n";
    let row = |id: &str, name: &str| test_row(id, "test", file, name);
    let rows = criteria(&[row("one", "adds a price"), row("two", "adds two")]);
    project.commit(&[(file, code), (CRITERIA, &rows)])?;
    let untold =
        "row 1 (one): not run: functions/total.test.ts holds a test of Deno, and no deno.json";
    project.plan("verify")?.says(0, &[untold]);
    project.commit(&[("functions/deno.json", "{}\n")])?;
    let told = project.plan("verify")?;
    told.says(0, &["pass for 2 rows"]);
    assert!(!told.out.contains("not run"), "{}", told.out);

    project.commit(&[(CRITERIA, &criteria(&[row("one", "adds three")]))])?;
    let gone = "row 1 (one): functions/total.test.ts holds no test of this name";
    project.plan("verify")?.says(1, &[gone]);
    Ok(())
}

const DENO_FIX: &str = "functions/total.ts";
const DENO_TEST: &str = "functions/total.test.ts";

fn deno_test(fault: &str) -> String {
    format!(
        "import {{ total }} from \"./total.ts\";\n\nclass AssertionError extends Error {{\n  constructor(message: string) {{\n    super(message);\n    this.name = \"AssertionError\";\n  }}\n}}\n\nDeno.test(\"adds\", () => {{\n  if (total(2, 3) !== 5) {{\n    throw new {fault}(\"expected 5\");\n  }}\n}});\n"
    )
}

/// #2127: the test runs from the folder of its `deno.json`, or below supabase/functions with none; with no such file,
/// or a package.json beside it, no command starts it.
#[test]
fn a_regression_row_may_name_a_deno_test_with_settings() -> Tested {
    for (name, folder, settings, later) in [
        (
            "plan-deno-replay",
            "functions",
            &["functions/deno.json"][..],
            false,
        ),
        ("plan-deno-bare", "functions", &[][..], false),
        ("plan-deno-later", "functions", &[][..], true),
        (
            "plan-deno-supabase",
            "supabase/functions/calc",
            &[][..],
            false,
        ),
        (
            "plan-deno-package-beside",
            "functions",
            &["functions/deno.json", "functions/package.json"][..],
            false,
        ),
    ] {
        let project = Project::new(name)?;
        let fix = format!("{folder}/total.ts");
        let test_file = format!("{folder}/total.test.ts");
        let broken = BROKEN.replace("sum", "total");
        let mut files = vec![(fix.as_str(), broken.as_str())];
        files.extend(settings.iter().map(|file| (*file, "{}\n")));
        project.commit(&files)?;
        let row = regression_row("red", &test_file, "adds", &fix);
        let test = deno_test("AssertionError");
        project.commit(&[(CRITERIA, &criteria(&[row])), (test_file.as_str(), &test)])?;
        project.commit(&[(fix.as_str(), &FIXED.replace("sum", "total"))])?;
        if later {
            project.commit(&[("functions/deno.json", "{}\n")])?;
        }
        let told = project.plan("verify")?;
        let is_deno = later || folder.starts_with("supabase/") || settings.len() == 1;
        if is_deno {
            let proved =
                format!("row 1 (red): proved; the test of {test_file} fails on the old code");
            told.says(0, &[proved.as_str()]);
        } else {
            let refused = format!(
                "row 1 (red): {test_file} holds a test of Deno, and no deno.json or deno.jsonc stands nearer to it than a package.json"
            );
            told.says(1, &[refused.as_str()]);
            told.lacks(&["proved;"]);
        }
    }
    Ok(())
}

/// #2127: the old code runs with the import map that the head's settings name, also when the head moved it.
#[test]
fn a_deno_test_runs_on_the_old_code_with_the_import_map_that_the_head_names() -> Tested {
    for (name, map) in [
        ("plan-deno-map", "deps.json"),
        ("plan-deno-no-map", "gone.json"),
    ] {
        let project = Project::new(name)?;
        let broken = BROKEN.replace("sum", "total");
        let old_map = r#"{"importMap":"./imports.json"}"#;
        project.commit(&[
            (DENO_FIX, broken.as_str()),
            ("functions/deno.json", old_map),
            ("functions/imports.json", "{\"imports\":{}}\n"),
        ])?;
        let row = regression_row("red", DENO_TEST, "adds", DENO_FIX);
        let test = deno_test("AssertionError");
        project.commit(&[(CRITERIA, &criteria(&[row])), (DENO_TEST, &test)])?;
        project.commit(&[(DENO_FIX, &FIXED.replace("sum", "total"))])?;
        let settings = format!(r#"{{"importMap":"./{map}"}}"#);
        project.commit(&[
            ("functions/deno.json", settings.as_str()),
            ("functions/deps.json", "{\"imports\":{}}\n"),
        ])?;
        let told = project.plan("verify")?;
        let proved =
            "row 1 (red): proved; the test of functions/total.test.ts fails on the old code";
        if map == "deps.json" {
            told.says(0, &[proved]);
        } else {
            told.lacks(&["proved;"]);
        }
    }
    Ok(())
}

/// #2127: a row of the kind test keeps what its fix was, checked as on a regression row, and it proves no regression.
#[test]
fn a_test_row_keeps_its_fixes_and_same_cause() -> Tested {
    let project = Project::new("plan-test-fixes")?;
    let row = |fixes: &str| {
        format!(
            r#"{{"id":"kept","text":"The total is shown","proof":{{"kind":"test","file":"{TEST}","test":"{NAME}","fixes":["{fixes}"],"same_cause":["secret-words"]}}}}"#
        )
    };
    project.commit(&[(CRITERIA, &criteria(&[row(FIX)])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    let told = project.plan("verify")?;
    told.says(0, &["pass for 1 rows"]);
    told.lacks(&["proved;", "old code"]);
    project.commit(&[(CRITERIA, &criteria(&[row(TEST)]))])?;
    let wanted = format!("row 1 (kept): proof.fixes names the test file {TEST}");
    project.plan("verify")?.says(1, &[&wanted]);
    project.commit(&[(CRITERIA, &criteria(&[row("packages/sum/gone.ts")]))])?;
    project
        .plan("verify")?
        .says(1, &["row 1: proof.fixes item 1 names packages/sum/gone.ts"]);
    Ok(())
}

#[test]
fn a_plan_names_each_test_that_its_file_does_not_hold_yet() -> Tested {
    let project = Project::new("plan-test-waits")?;
    let old = "packages/app/old.test.ts";
    let no_test = "docs/total_test.md";
    let rows = [
        test_row("there", "test", old, "is old"),
        test_row("absent", "test", old, "is shown"),
        regression_row("red", old, "keeps the total", FIX),
    ];
    project.write(&[(CRITERIA, &criteria(&rows))])?;
    let told = project.plan("plan")?;
    told.says(
        0,
        &[
            "row 2 (absent): waiting: packages/app/old.test.ts holds no test of this name",
            "row 3 (red): waiting: packages/app/old.test.ts holds no test of this name",
            "3 rows, 2 wait for",
        ],
    );
    told.lacks(&["row 1 ", "is shown"]);
    let rows = [
        test_row("other", "test", no_test, "x"),
        test_row("pinned", "pin", old, "is new"),
    ];
    project.write(&[(CRITERIA, &criteria(&rows))])?;
    project.plan("plan")?.says(
        1,
        &[
            &format!("row 1: {no_test} is not a test file that this command can read"),
            "row 2 (pinned): the base holds no test of this name in packages/app/old.test.ts",
        ],
    );
    Ok(())
}

/// Rust, Swift, Go and each other language with no reader: such a plan can hold, and says what nobody saw.
#[test]
fn a_test_in_a_language_that_no_command_reads_is_told_as_not_read_and_stops_no_plan() -> Tested {
    let mut project = Project::new("plan-other-language")?;
    let file = "tests/total.rs";
    let old = "#[test]\nfn is_old() {}\n";
    project.base = project.commit(&[(file, old)])?;
    let rows = [
        test_row("new", "test", file, "is_new"),
        test_row("way", "journey", "app/Tests/WayTests.swift", "testWay"),
        test_row("kept", "pin", file, "is_old"),
    ];
    project.write(&[(CRITERIA, &criteria(&rows))])?;
    project.plan("plan")?.says(
        0,
        &[
            "row 1 (new): waiting: tests/total.rs does not hold the name of this test",
            "3 rows, 2 wait for",
        ],
    );
    project.commit(&[
        (file, &format!("{old}#[test]\nfn is_new() {{}}\n")),
        ("app/Tests/WayTests.swift", "func testWay() {}\n"),
    ])?;
    let told = project.plan("verify")?;
    told.says(
        0,
        &[
            "row 1 (new): not read and not run: no command of hard-eng reads the tests of tests/total.rs",
            "row 2 (way): not read and not run: ",
            "row 3 (kept): not read and not run: ",
            "but not the rows that are told as not run",
        ],
    );
    let rows = [
        test_row("part", "test", file, "is_ne"),
        test_row("late", "pin", file, "is_new"),
        regression_row("fault", file, "is_new", FIX),
    ];
    project.commit(&[(CRITERIA, &criteria(&rows)), (FIX, FIXED)])?;
    let regression =
        "row 3 (fault): no command of hard-eng runs the tests of tests/total.rs on the old code";
    let told = project.plan("verify")?;
    told.says(
        1,
        &[
            "row 1 (part): tests/total.rs does not hold the name of this test",
            "row 2 (late): the base holds no test of this name in tests/total.rs",
            regression,
            "give this row the kind test",
        ],
    );
    project.plan("plan")?.says(1, &[regression]);
    Ok(())
}

#[test]
fn a_pin_needs_its_test_at_the_base_and_not_only_the_file() -> Tested {
    let project = Project::new("plan-pin")?;
    let old = "packages/app/old.test.ts";
    let both = "import { test } from \"bun:test\";\ntest(\"is old\", () => {});\ntest(\"is late\", () => {});\n";
    let rows = [
        test_row("old", "pin", old, "is old"),
        test_row("late", "pin", old, "is late"),
    ];
    project.commit(&[(CRITERIA, &criteria(&rows)), (old, both)])?;
    let told = project.plan("verify")?;
    told.says(1, &["row 2 (late): the base holds no test of this name in"]);
    told.lacks(&["row 1 "]);
    let landed = project.commit(&[])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["pass for 2 rows"]);
    let renamed = [
        test_row("old", "pin", old, "is older"),
        test_row("late", "pin", old, "is late"),
    ];
    project.commit(&[
        (CRITERIA, &criteria(&renamed)),
        (old, &both.replace("is old", "is older")),
    ])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["pass for 2 rows"]);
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
            "pass for 1 rows of features/total/criteria.json",
            "1 backed by a run, now or before, and 0 only name",
        ],
    );
    let again = project.plan("verify")?;
    again.says(
        0,
        &[
            "pass for 1 rows",
            "1 backed by a run, now or before, and 0 only name",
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
fn every_fault_of_the_rows_is_told_in_one_run_and_the_good_row_is_proved() -> Tested {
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
            "row 8 (was): the base already holds this test, so it did not catch the fault. Next step: add a new test that fails on the old code, or use the kind test",
            "row 1 (total-is-kept): proved;",
        ],
    );
    told.lacks(&["owed: "]);
    Ok(())
}

#[test]
fn a_change_that_is_not_committed_is_refused() -> Tested {
    let project = Project::new("plan-dirty")?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.write(&[(FIX, FIXED)])?;
    let refused = || {
        let answer = project.plan("verify")?;
        answer.says(1, &["the working tree is not the tree of HEAD"]);
        Ok::<_, Box<dyn Error>>(())
    };
    refused()?;
    git(&project.top, &["checkout", "-q", "--", FIX])?;
    std::fs::remove_file(project.top.join(TEST))?;
    refused()?;
    git(&project.top, &["checkout", "-q", "--", TEST])?;
    project.write(&[("other.ts", "export const other = 1;\n")])?;
    refused()
}

#[test]
fn a_row_is_proved_through_a_merge_from_either_side() -> Tested {
    let project = Project::new("plan-merge")?;
    let old = project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    git(&project.top, &["checkout", "-q", "-b", "side"])?;
    let side = project.commit(&[("side.txt", "side\n")])?;
    git(&project.top, &["checkout", "-q", "main"])?;
    project.commit(&[(FIX, FIXED)])?;
    git(&project.top, &["branch", "fixed"])?;
    git(&project.top, &["merge", "-q", "--no-edit", "side"])?;
    let red = |commit: &str| {
        format!("proved; the test of {TEST} fails on the old code (commit {commit})")
    };
    project.plan("verify")?.says(0, &[&red(&old)]);
    git(&project.top, &["checkout", "-q", "side"])?;
    git(&project.top, &["merge", "-q", "--no-edit", "fixed"])?;
    project.commit(&[("later.txt", "later\n")])?;
    project.plan("verify")?.says(0, &[&red(&side)]);
    Ok(())
}

#[test]
fn a_merge_that_brings_the_test_and_its_fix_together_is_proved_by_a_run_before_it() -> Tested {
    let project = Project::new("plan-merge-late")?;
    git(&project.top, &["checkout", "-q", "-b", "side"])?;
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &plain_test()),
        (FIX, FIXED),
    ])?;
    git(&project.top, &["checkout", "-q", "main"])?;
    project.commit(&[("own.txt", "own\n")])?;
    git(&project.top, &["merge", "-q", "--no-edit", "side"])?;
    project
        .plan("verify")?
        .says(0, &[&proved_at(&project.base)]);
    Ok(())
}

fn proved_at(old: &str) -> String {
    format!(
        "row 1 (total-is-kept): proved; the test of {TEST} fails with its text of the head on the old code (commit {old}) and on the head without the fix, and passes on the head"
    )
}

/// A proved test keeps its proof when a later commit gives it another title or a helper, beside a change of the fixed
/// file that has nothing to do with the fault. A test that catches no fault stays refused.
#[test]
fn a_proved_test_that_is_tidied_later_stays_proved() -> Tested {
    let later = |text: &str| format!("{text}export const later = 1;\n");
    type Case = fn(&Project, &dyn Fn(&str) -> String) -> Result<Option<String>, Box<dyn Error>>;
    let cases: [(&str, Case); 7] = [
        // A fixture taken out of the test after its proof, and a change of the fixed file before the test.
        ("helper", |project, _| {
            project.commit(&[(FIX, &format!("{BROKEN}export const early = 1;\n"))])?;
            let red =
                project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
            project.commit(&[(FIX, &format!("{FIXED}export const early = 1;\n"))])?;
            let check = "expect(sum(two, 3)).toBe(5);";
            let test = format!(
                "import {{ two }} from \"./two.ts\";\n{}",
                test_text(NAME, check)
            );
            project.commit(&[
                ("packages/app/two.ts", "export const two = 2;\n"),
                (TEST, &test),
            ])?;
            Ok(Some(red))
        }),
        // Another title after the fix, then a change of the fixed file that has nothing to do with the fault.
        ("title", |project, later| {
            let old = plain_test().replace(NAME, "adds");
            let row = criteria(&[regression_row("total-is-kept", TEST, "adds", FIX)]);
            let red = project.commit(&[(CRITERIA, &row), (TEST, &old)])?;
            project.commit(&[(FIX, FIXED)])?;
            project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
            project.commit(&[(FIX, &later(FIXED))])?;
            Ok(Some(red))
        }),
        // The same, and then the check of the renamed test gets weaker.
        ("title-weaker", |project, later| {
            let old = plain_test().replace(NAME, "adds");
            let row = criteria(&[regression_row("total-is-kept", TEST, "adds", FIX)]);
            project.commit(&[(CRITERIA, &row), (TEST, &old)])?;
            project.commit(&[(FIX, FIXED)])?;
            project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
            project.commit(&[(FIX, &later(FIXED))])?;
            project.commit(&[(TEST, &test_text(NAME, "expect(sum(2, 3)).toBeDefined();"))])?;
            Ok(None)
        }),
        // A helper that holds the answer.
        ("helper-easy", |project, later| {
            project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
            project.commit(&[(FIX, FIXED)])?;
            let test = format!(
                "import {{ two }} from \"./two.ts\";\n{}",
                test_text(NAME, "expect(sum(two, 3)).toBe(sum(two, 3));")
            );
            project.commit(&[
                ("packages/app/two.ts", "export const two = 2;\n"),
                (TEST, &test),
            ])?;
            project.commit(&[(FIX, &later(FIXED))])?;
            Ok(None)
        }),
        // Another form of the call is no fault, also when the fixed file changes once more after its test.
        ("new-form", |project, later| {
            let form = FIXED.replace("a: number, b: number", "{ a, b }: { a: number; b: number }");
            project.commit(&[(FIX, FIXED)])?;
            project.commit(&[(FIX, &form)])?;
            let called = test_text(NAME, "expect(sum({ a: 2, b: 3 })).toBe(5);");
            project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &called)])?;
            project.commit(&[(FIX, &later(&form))])?;
            Ok(None)
        }),
        // A copy under another title of a test that passed on the old code.
        ("title-of-a-pass", |project, later| {
            let form = FIXED.replace("a: number, b: number", "{ a, b }: { a: number; b: number }");
            let old = test_text("adds", "expect(sum({ a: 2, b: 3 })).toBe(5);");
            project.commit(&[(FIX, FIXED)])?;
            project.commit(&[(FIX, &form), (TEST, &old)])?;
            let called = test_text(NAME, "expect(sum({ a: 2, b: 3 })).toBe(5);");
            project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &called)])?;
            project.commit(&[(FIX, &later(&form))])?;
            Ok(None)
        }),
        // New code that calls the fixed code was never faulty.
        ("new-code", |project, _| {
            let calls = "import { sum } from \"@t/sum\";\nexport const total = (a: number, b: number) => sum({ a, b });\n";
            let with_total = test_text(NAME, "expect(total(2, 3)).toBe(5);");
            project.commit(&[(FIX, FIXED)])?;
            project.commit(&[
                (CRITERIA, &criteria(&[total_row()])),
                (
                    FIX,
                    &FIXED.replace("a: number, b: number", "{ a, b }: { a: number; b: number }"),
                ),
                ("packages/app/total.ts", calls),
                (
                    TEST,
                    &format!("import {{ total }} from \"./total.ts\";\n{with_total}"),
                ),
            ])?;
            Ok(None)
        }),
    ];
    let mut wrong = Vec::new();
    for (name, case) in cases {
        let project = Project::new(&format!("plan-tidied-{name}"))?;
        let red = case(&project, &later)?;
        let told = project.plan("verify")?;
        // A refused row may give either answer of the old code: it passes, or it stops before its check.
        let is_right = match &red {
            Some(red) => {
                let said =
                    format!("proved; the test of {TEST} fails on the old code (commit {red})");
                told.code == Some(0) && told.out.contains(&said)
            }
            None => told.code == Some(1) && !told.out.contains("proved;"),
        };
        if !is_right {
            wrong.push(format!("{name}: {}", told.out));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_test_in_the_commit_of_its_fix_or_after_it_is_run_on_the_code_before_the_fix() -> Tested {
    let row = criteria(&[total_row()]);
    let project = Project::new("plan-test-with-fix")?;
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test()), (FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(0, &[&proved_at(&project.base)]);

    let project = Project::new("plan-test-after-fix")?;
    project.commit(&[(FIX, FIXED)])?;
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test())])?;
    project
        .plan("verify")?
        .says(0, &[&proved_at(&project.base)]);

    let project = Project::new("plan-test-with-fix-easy")?;
    let easy = test_text(NAME, "expect(sum(2, 0)).toBe(2);");
    project.commit(&[(CRITERIA, &row), (TEST, &easy), (FIX, FIXED)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[&format!(
            "on the old code (commit {}) the test passes, so it does not catch the fault",
            project.base
        )],
    );
    told.lacks(&["proved;"]);

    let project = Project::new("plan-test-with-fix-new-name")?;
    let new = "import { expect, test } from \"bun:test\";\nimport { total } from \"@t/sum\";\ntest(\"keeps the total\", () => {\n  expect(total(2, 3)).toBe(5);\n});\n";
    let new = new.replace("keeps the total", NAME);
    let fixed = format!("{FIXED}export const total = sum;\n");
    project.commit(&[(CRITERIA, &row), (TEST, &new), (FIX, &fixed)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &["the test stops on an error before its own check fails"],
    );
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_later_change_of_the_fixed_file_takes_no_proof_away() -> Tested {
    let row = criteria(&[total_row()]);
    let later = format!("{FIXED}export const later = 1;\n");
    let project = Project::new("plan-fix-then-later")?;
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test()), (FIX, FIXED)])?;
    project.commit(&[(FIX, &later)])?;
    project
        .plan("verify")?
        .says(0, &[&proved_at(&project.base)]);

    let project = Project::new("plan-fix-then-later-easy")?;
    let easy = test_text(NAME, "expect(sum(2, 0)).toBe(2);");
    project.commit(&[(CRITERIA, &row), (TEST, &easy), (FIX, FIXED)])?;
    project.commit(&[(FIX, &later)])?;
    let told = project.plan("verify")?;
    let passes = format!("on the old code (commit {}) the test passes", project.base);
    told.says(1, &[&passes]);
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_row_that_the_default_branch_or_the_base_branch_of_the_project_holds_is_settled() -> Tested {
    let project = Project::new("plan-landed-elsewhere")?;
    git(&project.top, &["checkout", "-q", "-b", "develop"])?;
    project.commit(&[("own.txt", "own\n")])?;
    git(&project.top, &["checkout", "-q", "main"])?;
    let hotfix = project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &plain_test()),
        (FIX, FIXED),
    ])?;
    git(&project.top, &["checkout", "-q", "develop"])?;
    let develop = git(&project.top, &["rev-parse", "HEAD"])?;
    git(&project.top, &["merge", "-q", "--no-edit", "main"])?;
    let settled = "row 1 (total-is-kept): settled";
    let owed = "row 1 (total-is-kept): proved; ";
    project.plan_from(&develop, "verify")?.says(0, &[owed]);
    git(
        &project.top,
        &["update-ref", "refs/remotes/origin/mine", &hotfix],
    )?;
    project.commit(&[(
        "hard-eng.json",
        "{\"schema_version\":1,\"base_branch\":\"mine\",\"deploy_units\":[]}\n",
    )])?;
    project.plan_from(&develop, "verify")?.says(0, &[owed]);
    git(&project.top, &["reset", "-q", "--hard", "HEAD~1"])?;
    project.commit(&[("own.txt", "own again\n")])?;
    let main = "refs/remotes/origin/main";
    git(&project.top, &["update-ref", main, &hotfix])?;
    git(
        &project.top,
        &["symbolic-ref", "refs/remotes/origin/HEAD", main],
    )?;
    project.plan_from(&develop, "verify")?.says(0, &[settled]);

    let own = regression_row("own", "packages/app/own.test.ts", "is own", FIX);
    project.commit(&[
        (CRITERIA, &criteria(&[total_row(), own])),
        (
            "packages/app/own.test.ts",
            &test_text("is own", "expect(sum(1, 1)).toBe(2);"),
        ),
        (FIX, &format!("{FIXED}// again\n")),
    ])?;
    let told = project.plan_from(&develop, "verify")?;
    let own_owed = "row 2 (own): proved; ";
    told.says(0, &[settled, own_owed]);

    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    project
        .plan_from(&project.base, "verify")?
        .says(0, &[own_owed]);
    git(
        &project.top,
        &["update-ref", "refs/remotes/origin/develop", &landed],
    )?;
    project
        .plan_from(&project.base, "verify")?
        .says(0, &[own_owed]);
    git(&project.top, &["checkout", "-q", "--detach", &project.base])?;
    let base = project.commit(&[(
        "hard-eng.json",
        "{\"schema_version\":1,\"base_branch\":\"develop\",\"deploy_units\":[]}\n",
    )])?;
    git(&project.top, &["checkout", "-q", "develop"])?;
    git(&project.top, &["merge", "-q", "--no-edit", &base])?;
    project
        .plan_from(&base, "verify")?
        .says(0, &[settled, "row 2 (own): settled"]);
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
fn a_test_that_needs_no_fix_file_to_pass_proves_nothing() -> Tested {
    let row = criteria(&[total_row()]);
    let useless = "the test passes, so these files did not repair a fault of the base";
    let project = Project::new("plan-other-expected-value")?;
    let golden = "packages/app/golden.json";
    let test = "import { expect, test } from \"bun:test\";\nimport { sum } from \"@t/sum\";\nimport golden from \"./golden.json\";\ntest(\"NAME\", () => {\n  expect(sum(5, 3)).toBe(golden.sum);\n});\n".replace("NAME", NAME);
    project.commit(&[(golden, "{\"sum\":4}\n")])?;
    let still = format!("{BROKEN}// One more word.\n");
    project.commit(&[
        (CRITERIA, &row),
        (TEST, &test),
        (golden, "{\"sum\":2}\n"),
        (FIX, &still),
    ])?;
    let told = project.plan("verify")?;
    told.says(1, &[useless]);
    told.lacks(&["proved;"]);

    let other = "packages/sum/other.ts";
    let named = criteria(&[regression_row("total-is-kept", TEST, NAME, other)]);
    for (name, first) in [("comment", BROKEN), ("came", FIXED)] {
        let mut project = Project::new(&format!("plan-wrong-fix-{name}"))?;
        project.base = project.commit(&[(other, "export {};\n"), (FIX, first)])?;
        project.commit(&[(other, "export {}; // a\n"), (FIX, BROKEN)])?;
        project.commit(&[(CRITERIA, &named), (TEST, &plain_test()), (FIX, FIXED)])?;
        let told = project.plan("verify")?;
        told.says(1, &["the test passes, so "]);
        told.lacks(&["proved;"]);
    }
    Ok(())
}

#[test]
fn a_fault_of_the_branch_is_not_proved_by_a_test_with_a_new_text() -> Tested {
    let mut project = Project::new("plan-own-fault-new-text")?;
    project.base = project.commit(&[(FIX, FIXED)])?;
    let row = criteria(&[total_row()]);
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test()), (FIX, BROKEN)])?;
    project.commit(&[(FIX, &format!("{FIXED}// One more word.\n"))])?;
    project.commit(&[(TEST, &test_text(NAME, "expect(sum(4, 4)).toBe(8);"))])?;
    let told = project.plan("verify")?;
    told.says(1, &["the test passes, so it does not catch the fault"]);
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_repair_that_a_merge_brought_from_the_base_is_not_proved_as_one_of_the_branch() -> Tested {
    let mut project = Project::new("plan-merged-repair")?;
    git(&project.top, &["checkout", "-q", "-b", "side"])?;
    project.commit(&[("own.txt", "own\n")])?;
    git(&project.top, &["checkout", "-q", "main"])?;
    project.base = project.commit(&[(FIX, FIXED)])?;
    git(&project.top, &["checkout", "-q", "side"])?;
    git(&project.top, &["merge", "-q", "--no-edit", "main"])?;
    let row = criteria(&[total_row()]);
    let more = format!("{FIXED}// One more word.\n");
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test()), (FIX, &more)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[&format!(
            "as at the commit {} the test passes, so these files did not repair a fault of the base",
            project.base
        )],
    );
    told.lacks(&["proved;"]);
    Ok(())
}

#[test]
fn a_test_file_of_the_head_is_not_written_through_a_link_of_the_old_code() -> Tested {
    let mut project = Project::new("plan-test-link")?;
    let outside = project.top.with_file_name("outside.ts");
    fs::write(&outside, "kept\n")?;
    std::os::unix::fs::symlink(&outside, project.root.join(TEST))?;
    project.base = project.commit(&[])?;
    fs::remove_file(project.root.join(TEST))?;
    let row = criteria(&[total_row()]);
    project.commit(&[(CRITERIA, &row), (TEST, &plain_test()), (FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(1, &["a link or a folder stands at"]);
    assert_eq!(fs::read_to_string(&outside)?, "kept\n");
    Ok(())
}

#[test]
fn a_test_that_changes_after_it_failed_is_run_on_the_old_code_with_its_last_text() -> Tested {
    let wrong = test_text(NAME, "expect(sum(2, 0)).toBe(99);");
    let easy = test_text(NAME, "expect(sum(2, 0)).toBe(2);");
    let still = format!("{BROKEN}export const more = 1;\n");
    let row = criteria(&[total_row()]);
    let project = Project::new("plan-changed-test")?;
    let old = project.commit(&[(CRITERIA, &row), (TEST, &wrong)])?;
    project.commit(&[(FIX, &still), (TEST, &easy)])?;
    let told = project.plan("verify")?;
    told.says(
        1,
        &[&format!(
            "on the old code (commit {old}) the test passes, so it does not catch the fault"
        )],
    );
    told.lacks(&["proved;"]);

    let project = Project::new("plan-changed-test-good")?;
    let old = project.commit(&[(CRITERIA, &row), (TEST, &wrong)])?;
    project.commit(&[(FIX, FIXED)])?;
    project.commit(&[(TEST, &plain_test())])?;
    project.plan("verify")?.says(0, &[&proved_at(&old)]);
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
fn a_stored_snapshot_or_a_mock_alone_is_no_fix() -> Tested {
    let project = Project::new("plan-snapshot-as-fix")?;
    let stored = "packages/app/__snapshots__/total.test.ts.snap";
    let mock = "packages/app/__mocks__/rate.ts";
    let row = |fixes: &[&str]| {
        let row = regression_row("total-is-kept", TEST, NAME, "FIXES");
        criteria(&[row.replace("FIXES", &fixes.join("\",\""))])
    };
    project.commit(&[(CRITERIA, &row(&[stored, mock])), (TEST, &plain_test())])?;
    project.commit(&[(stored, "// one\n"), (mock, "export {};\n")])?;
    let wanted = "proof.fixes names only stored snapshots, mocks and fixtures";
    for moment in ["plan", "verify"] {
        project.plan(moment)?.says(1, &[wanted]);
    }
    project.commit(&[(CRITERIA, &row(&[stored, FIX])), (FIX, FIXED)])?;
    project.plan("verify")?.says(0, &["proved;"]);
    Ok(())
}

#[test]
fn a_regression_row_that_no_work_can_prove_is_told_before_the_work() -> Tested {
    let project = Project::new("plan-hopeless-row")?;
    let old = "packages/app/old.test.ts";
    let landed = project.commit(&[(
        old,
        "import { test } from \"bun:test\";\ntest(\"is old\", () => {});\n// more\n",
    )])?;
    let told = |row: String| -> Result<Told, Box<dyn Error>> {
        project.write(&[(CRITERIA, &criteria(&[row]))])?;
        project.plan_from(&landed, "plan")
    };
    told(regression_row("new", TEST, NAME, FIX))?.says(0, &["waiting"]);
    told(regression_row("new", old, "is old", FIX))?
        .says(1, &["row 1 (new): the base already holds this test"]);
    told(regression_row("new", TEST, NAME, old))?.says(
        1,
        &[&format!("row 1: proof.fixes names the test file {old}")],
    );
    let manifest = "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\"],\"devDependencies\":{\"@playwright/test\":\"1.0.0\"}}\n";
    let page = "packages/app/pay.spec.ts";
    let test = "import { test } from \"@playwright/test\";\ntest(\"can pay\", async () => {});\n";
    project.write(&[("package.json", manifest), (page, test)])?;
    told(regression_row("new", page, "can pay", FIX))?
        .says(1, &["row 1 (new): Playwright runs", "regression"]);
    told(test_row("new", "journey", page, "can pay"))?.says(0, &["in form"]);
    Ok(())
}

#[test]
fn a_test_that_answers_in_another_way_each_time_proves_nothing() -> Tested {
    let project = Project::new("plan-random-test")?;
    let runs = project.top.with_file_name("runs.txt");
    let runs = hard_eng::git::path_text(&runs)?.to_owned();
    let with = |folder: &str, name: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ existsSync, writeFileSync }} from \"node:fs\";\nimport {{ tmpdir }} from \"node:os\";\ntest(\"{name}\", () => {{\n  const file = {folder};\n  const isWarm = existsSync(file);\n  writeFileSync(file, \"\");\n  expect(isWarm).toBe(true);\n}});\n"
        )
    };
    // The first run fails, and each later one passes, with the same code.
    project.commit(&[
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &with(&format!("{runs:?}"), NAME)),
    ])?;
    project.commit(&[(FIX, &format!("{BROKEN}// more\n"))])?;
    let told = project.plan("verify")?;
    told.says(1, &["ended in another way when it ran there again"]);
    told.lacks(&["proved;"]);

    // Each run has a temporary folder of its own, so none finds what another one left there.
    let project = Project::new("plan-warm-folder")?;
    let test = with("`${tmpdir()}/warm`", NAME);
    project
        .proved_in(&test, &format!("{BROKEN}// more\n"))?
        .says(1, &["on the head the test fails"]);
    Ok(())
}

/// A browser that the test starts puts a socket there. A longer path than this does not fit on a Mac.
#[test]
fn a_replayed_test_gets_a_temporary_folder_with_a_short_name() -> Tested {
    let project = Project::new("plan-short-folder")?;
    let start = std::path::absolute(std::env::temp_dir())?;
    let start = hard_eng::git::path_text(&start)?.len();
    let check = format!(
        "writeFileSync(`${{tmpdir()}}/note`, \"\");\n  expect([tmpdir().length <= {}, sum(2, 3)]).toEqual([true, 5]);",
        start + 9
    );
    let test = test_text(NAME, &check);
    let test = format!(
        "import {{ writeFileSync }} from \"node:fs\";\nimport {{ tmpdir }} from \"node:os\";\n{test}"
    );
    project
        .proved_in(&test, FIXED)?
        .says(0, &["row 1 (total-is-kept): proved"]);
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
        &[
            "settled; the base holds the same row and the same test",
            "1 backed by a run, now or before, and 0 only name",
        ],
    );
    project.commit(&[(TEST, &test_text(NAME, "expect(1).toBe(1);"))])?;
    project.plan_from(&landed, "verify")?.says(
        0,
        &[
            "The text of the test changed since the base, and no run shows that it still catches the fault",
            "0 backed by a run, now or before, and 1 only name",
        ],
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
        .says(0, &["row 1 (total-is-kept): proved; "]);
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
        (1, "--file", "--base has no value"),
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

#[test]
fn an_unchanged_commit_is_answered_from_the_stored_proof_and_starts_no_test() -> Tested {
    let project = Project::new("plan-stored")?;
    let marker = project.top.with_file_name("ran.txt");
    let test = plain_test().replace(
        "test(\"",
        &format!("import {{ appendFileSync }} from \"node:fs\";\nappendFileSync({marker:?}, \"x\");\ntest(\""),
    );
    let runs = || {
        fs::read_to_string(&marker)
            .map(|text| text.len())
            .unwrap_or(0)
    };
    project
        .proved_in(&test, FIXED)?
        .says(0, &["row 1 (total-is-kept): proved"]);
    // The old code two times, and the head.
    assert_eq!(runs(), 3);
    project.plan("verify")?.says(
        0,
        &[
            "row 1 (total-is-kept): proved",
            "pass for 1 rows",
            "This is the stored result; no test ran.",
        ],
    );
    assert_eq!(runs(), 3);

    git(&project.top, &["reset", "-q", "--soft", &project.base])?;
    project.commit(&[])?;
    project
        .plan("verify")?
        .says(0, &["This is the stored result; no test ran."]);
    assert_eq!(runs(), 3, "one commit with the same files needs no new run");

    project.write(&[(FIX, BROKEN)])?;
    project
        .plan("verify")?
        .says(1, &["the working tree is not the tree of HEAD"]);
    project.write(&[(FIX, FIXED)])?;
    let told = project.plan("verify")?;
    told.says(0, &["row 1 (total-is-kept): proved; "]);
    told.lacks(&["stored result"]);
    // The old code two times, the head without the fix two times, and the head.
    assert_eq!(runs(), 8);
    Ok(())
}

#[test]
fn a_stored_proof_does_not_hold_for_another_byte() -> Tested {
    let project = Project::new("plan-stored-byte")?;
    project
        .proved_in(&plain_test(), FIXED)?
        .says(0, &["pass for 1 rows"]);
    project.commit(&[(
        FIX,
        "export const sum = (a: number, b: number): number => a * b;\n",
    )])?;
    let told = project.plan("verify")?;
    told.says(1, &["on the head the test fails"]);
    told.lacks(&["stored result"]);
    Ok(())
}

#[test]
fn a_landed_row_follows_the_new_title_of_its_test() -> Tested {
    let project = Project::new("plan-renamed")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    let new_name = "keeps the whole total";
    let new_row = criteria(&[regression_row("total-is-kept", TEST, new_name, FIX)]);
    let settled = "row 1 (total-is-kept): settled; the base holds the same row, and its test has a new title and the same text";
    let renamed = plain_test().replace(NAME, new_name);
    project.commit(&[(TEST, &renamed), (CRITERIA, &new_row)])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(0, &[settled]);
    told.lacks(&[new_name]);

    git(&project.top, &["reset", "-q", "--hard", &landed])?;
    let moved = "packages/app/moved.test.ts";
    git(&project.top, &["mv", TEST, moved])?;
    let row = criteria(&[regression_row("total-is-kept", moved, new_name, FIX)]);
    project.commit(&[(moved, &renamed), (CRITERIA, &row)])?;
    project.plan_from(&landed, "verify")?.says(0, &[settled]);

    git(&project.top, &["reset", "-q", "--hard", &landed])?;
    let stale = project.commit(&[(TEST, &renamed)])?;
    project.commit(&[(CRITERIA, &new_row)])?;
    project.plan_from(&stale, "verify")?.says(0, &[settled]);
    Ok(())
}

#[test]
fn a_landed_row_with_a_new_title_and_another_text_is_not_settled_and_its_step_works() -> Tested {
    let project = Project::new("plan-renamed-changed")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    let new_name = "keeps the whole total";
    let empty = test_text(new_name, "expect(1).toBe(1);");
    let row = criteria(&[regression_row("total-is-kept", TEST, new_name, FIX)]);
    let refused = "row 1 (total-is-kept): the base holds this row with another test, and the two tests have different texts";
    project.commit(&[(TEST, &empty), (CRITERIA, &row)])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(1, &[refused, "Next step: give the test the text that it has at the base, or give this row the kind test."]);
    told.lacks(&["settled", "changes packages/sum/index.ts"]);

    git(&project.top, &["reset", "-q", "--hard", &landed])?;
    let stale = project.commit(&[(TEST, &empty)])?;
    project.commit(&[(CRITERIA, &row)])?;
    project.plan_from(&stale, "verify")?.says(1, &[refused]);
    project.commit(&[(
        CRITERIA,
        &criteria(&[test_row("total-is-kept", "test", TEST, new_name)]),
    )])?;
    project
        .plan_from(&stale, "verify")?
        .says(0, &["pass for 1 rows"]);
    Ok(())
}

#[test]
fn a_test_file_that_is_no_text_hides_no_other_fault() -> Tested {
    let project = Project::new("plan-no-text")?;
    let odd = "packages/app/odd.test.ts";
    let rows = [
        total_row(),
        test_row("odd", "test", odd, "x"),
        test_row("absent", "test", "packages/app/old.test.ts", "one"),
        test_row("gone", "test", "packages/app/gone.test.ts", "x"),
    ];
    fs::write(project.root.join(odd), [b'/', b'/', 0xff, b'\n'])?;
    project.commit(&[(CRITERIA, &criteria(&rows)), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project.plan("verify")?.says(
        1,
        &[
            &format!("row 2 (odd): {odd} is not UTF-8 text. Next step: save it as UTF-8."),
            "row 3 (absent): packages/app/old.test.ts holds no test of this name",
            "row 4: proof.file names packages/app/gone.test.ts",
            "row 1 (total-is-kept): proved;",
        ],
    );
    fs::write(project.root.join(CRITERIA), [b'{', 0xff, b'}'])?;
    for moment in ["plan", "verify"] {
        project.commit(&[])?;
        project
            .plan(moment)?
            .says(1, &[&format!("{CRITERIA} is not UTF-8 text")]);
    }
    Ok(())
}

#[test]
fn a_test_is_named_by_its_groups_and_only_in_their_order() -> Tested {
    let project = Project::new("plan-groups")?;
    let body = |check: &str| format!("it(\"{NAME}\", () => {{ {check} }});");
    let test = format!(
        "import {{ describe, expect, it }} from \"bun:test\";\nimport {{ sum }} from \"@t/sum\";\ndescribe(\"calls\", () => {{\n  describe(\"sums\", () => {{ {} }});\n  {}\n}});\n",
        body("expect(sum(2, 3)).toBe(5);"),
        body("expect(sum(2, 0)).toBe(2);"),
    );
    let named = |name: &str| criteria(&[regression_row("total-is-kept", TEST, name, FIX)]);
    project.commit(&[
        (CRITERIA, &named("calls > sums > keeps the total")),
        (TEST, &test),
    ])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(0, &["row 1 (total-is-kept): proved"]);
    for (name, why) in [
        (
            "sums > calls > keeps the total",
            "holds no test of this name",
        ),
        ("sums > keeps the total", "holds no test of this name"),
        (NAME, "holds this test name more than one time"),
    ] {
        project.commit(&[(CRITERIA, &named(name))])?;
        project.plan("verify")?.says(1, &[why, "group > test"]);
    }
    project.commit(&[(CRITERIA, &named("calls > keeps the total"))])?;
    project
        .plan("verify")?
        .says(1, &["the test passes, so it does not catch the fault"]);
    Ok(())
}

#[test]
fn a_personal_setting_of_bun_does_not_reach_the_install_of_a_commit() -> Tested {
    let project = Project::new("plan-home")?;
    let home = project.top.with_file_name("home");
    fs::create_dir_all(&home)?;
    fs::write(home.join(".bunfig.toml"), "[install]\ndev = false\n")?;
    fs::write(
        home.join(".npmrc"),
        "omit=dev\n; the registry\nregistry=https://registry.npmjs.org/\n",
    )?;
    let app = "packages/app/package.json";
    let manifest = "{\"name\":\"@t/app\",\"version\":\"1.0.0\",\"devDependencies\":{\"@t/sum\":\"workspace:*\"}}\n";
    project.commit(&[
        (app, manifest),
        (
            "bun.lock",
            &LOCK.replace("\"dependencies\"", "\"devDependencies\""),
        ),
        (CRITERIA, &criteria(&[total_row()])),
        (TEST, &plain_test()),
    ])?;
    project.commit(&[(FIX, FIXED)])?;
    let out = command::program()?
        .args([
            "plan",
            "--base",
            &project.base,
            "--file",
            CRITERIA,
            "--moment",
            "verify",
        ])
        .current_dir(&project.root)
        .env("HOME", &home)
        .output()?;
    let told = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert!(told.contains("row 1 (total-is-kept): proved"), "{told}");
    Ok(())
}

#[test]
fn a_test_that_cannot_load_gets_the_ignored_source_files_on_both_sides() -> Tested {
    let project = Project::new("plan-generated")?;
    let table = "packages/sum/generated/table.ts";
    let code = |body: &str| format!("import {{ zero }} from \"./generated/table\";\n{body}");
    let held = "packages/sum/generated/held.ts";
    project.commit(&[(held, "export const held = 1;\n")])?;
    project.commit(&[(".gitignore", "node_modules\ngenerated/\n.env\n")])?;
    let base = project.commit(&[(FIX, &code(&BROKEN.replace("- b", "- b + zero")))])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    git(&project.top, &["rm", "-q", "--cached", held])?;
    project.commit(&[(FIX, &code(&FIXED.replace("+ b", "+ b + zero")))])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(
        1,
        &["the test stops on an error before its own check fails"],
    );
    told.lacks(&["proved;"]);
    project.write(&[(table, "export const zero = 0;\n"), (".env", "LIMIT=5\n")])?;
    project.plan_from(&base, "verify")?.says(
        0,
        &[
            "row 1 (total-is-kept): proved; the test of",
            &format!("Both runs had a copy of 1 file that Git ignores: {table}"),
        ],
    );
    assert_eq!(git(&project.top, &["worktree", "list"])?.lines().count(), 1);
    let again = "This is the stored result; no test ran.";
    project.plan_from(&base, "verify")?.says(0, &[again]);
    project.write(&[(table, "export const zero = 1;\n")])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(
        1,
        &[&format!("row 1 (total-is-kept): on the head the test fails, in a clean checkout with a copy of 1 file that Git ignores ({table}), no submodule")],
    );
    told.lacks(&[again, "no ignored file"]);
    project.write(&[(table, "export const zero = 0;\n")])?;
    project.plan_from(&base, "verify")?.says(0, &["proved;"]);
    let beside = "packages/sum/generated/table.tsx";
    project.write(&[(beside, "export const zero = 1;\n")])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(1, &["row 1 (total-is-kept): on the head the test fails"]);
    told.lacks(&[again]);
    fs::remove_file(project.root.join(beside))?;
    project.plan_from(&base, "verify")?.says(0, &["proved;"]);
    project.plan_from(&base, "verify")?.says(0, &[again]);
    fs::remove_file(project.root.join(table))?;
    let told = project.plan_from(&base, "verify")?;
    told.says(1, &["not verified"]);
    told.lacks(&[again]);
    Ok(())
}

#[test]
fn a_package_that_is_used_through_its_build_runs_with_a_build_of_each_side() -> Tested {
    let project = |name: &str, script: &str| -> Result<(Project, String), Box<dyn Error>> {
        let project = Project::new(name)?;
        let manifest = format!(
            "{{\"name\":\"@t/sum\",\"version\":\"1.0.0\",\"exports\":\"./dist/index.ts\"{script}}}\n"
        );
        let base = project.commit(&[
            (".gitignore", "node_modules\ndist\n"),
            ("packages/sum/package.json", &manifest),
        ])?;
        project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
        project.commit(&[(FIX, FIXED)])?;
        Ok((project, base))
    };
    let dist = "packages/sum/dist/index.ts";
    let build = ",\"scripts\":{\"build\":\"mkdir -p dist && cp index.ts dist/index.ts\"}";
    let (built, base) = project("plan-built", build)?;
    let first = "Each side ran the script build of packages/sum first";
    let proved = ["row 1 (total-is-kept): proved; the test of", first];
    built.write(&[(dist, FIXED)])?;
    built.plan_from(&base, "verify")?.says(0, &proved);
    built
        .plan_from(&base, "verify")?
        .says(0, &["the stored result"]);
    fs::remove_dir_all(built.root.join("packages/sum/dist"))?;
    built.plan_from(&base, "verify")?.says(0, &proved);

    let (failing, base) = project("plan-build-fails", ",\"scripts\":{\"build\":\"exit 3\"}")?;
    let cause = "the script build of packages/sum did not end well at the commit";
    failing.plan_from(&base, "verify")?.says(1, &[cause]);

    let (copied, base) = project("plan-build-unknown", "")?;
    copied.write(&[(dist, FIXED)])?;
    let told = copied.plan_from(&base, "verify")?;
    let words = "the test passes, but both sides ran with a copy of 1 file that Git ignores (packages/sum/dist/index.ts)";
    told.says(1, &[words, "a script build"]);
    told.lacks(&["does not catch the fault"]);
    Ok(())
}

/// A fault and its test, whose code imports a file that no commit holds.
fn needs_a_file(
    name: &str,
    import: &str,
    ignored: &str,
    before: impl FnOnce(&Project) -> Tested,
) -> Result<(Project, String), Box<dyn Error>> {
    let project = Project::new(name)?;
    let code = |body: &str| format!("import {{ zero }} from \"{import}\";\n{body}");
    project.commit(&[(".gitignore", ignored)])?;
    before(&project)?;
    let base = project.commit(&[(FIX, &code(&BROKEN.replace("- b", "- b + zero")))])?;
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, &code(&FIXED.replace("+ b", "+ b + zero")))])?;
    Ok((project, base))
}

#[test]
fn an_ignored_file_is_no_input_when_it_is_hidden_a_link_or_one_of_too_many() -> Tested {
    let zero = "export const zero = 0;\n";
    let (project, base) = needs_a_file(
        "plan-hidden",
        "./.cache/zero",
        ".cache/\nnode_modules\n",
        |_| Ok(()),
    )?;
    project.write(&[("packages/sum/.cache/zero.ts", zero)])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(1, &["not verified"]);
    told.lacks(&["Both runs had a copy"]);

    let (project, base) =
        needs_a_file("plan-link", "./made/zero", "made/\nnode_modules\n", |_| {
            Ok(())
        })?;
    project.write(&[("../zero.ts", zero), ("packages/sum/made/other.ts", zero)])?;
    std::os::unix::fs::symlink(
        project.root.join("../zero.ts"),
        project.root.join("packages/sum/made/zero.ts"),
    )?;
    project
        .plan_from(&base, "verify")?
        .says(1, &["not verified"]);

    let (project, base) =
        needs_a_file("plan-many", "./made/zero", "made/\nnode_modules\n", |_| {
            Ok(())
        })?;
    project.write(&[("packages/sum/made/zero.ts", zero)])?;
    for at in 0..2_000 {
        fs::write(
            project.root.join(format!("packages/sum/made/{at}.json")),
            "{}",
        )?;
    }
    project.plan_from(&base, "verify")?.says(
        1,
        &["2001 source files that Git ignores are in the project, and at most 2000 of them, with 64 MiB together, are copied, so both runs had none"],
    );
    Ok(())
}

#[test]
fn a_file_or_a_folder_that_a_commit_holds_is_never_a_copy() -> Tested {
    let table = "packages/sum/made/zero.ts";
    let zero = "export const zero = 0;\n";
    let import = "./made/zero";
    let ignored = "node_modules\n";
    let (project, base) = needs_a_file("plan-held-before", import, ignored, |project| {
        project.write(&[(table, "export const zero = 99;\n")])
    })?;
    git(&project.top, &["rm", "-q", "--cached", table])?;
    project.commit(&[(".gitignore", "made/\nnode_modules\n"), (table, zero)])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(1, &["not verified"]);
    told.lacks(&["proved;", "Both runs had a copy"]);

    let made = "packages/sum/made";
    let (project, base) = needs_a_file("plan-made-link", import, ignored, |project| {
        let outside = project.top.with_file_name("outside");
        fs::create_dir_all(&outside)?;
        Ok(std::os::unix::fs::symlink(
            outside,
            project.root.join(made),
        )?)
    })?;
    let outside = project.top.with_file_name("outside");
    git(&project.top, &["rm", "-q", "--cached", made])?;
    project.commit(&[(".gitignore", "made\nnode_modules\n")])?;
    fs::remove_file(project.root.join(made))?;
    project.write(&[(table, zero)])?;
    project.plan_from(&base, "verify")?;
    assert_eq!(fs::read_dir(&outside)?.count(), 0);

    let (project, base) = needs_a_file(
        "plan-source-beside",
        "./calc.js",
        "*.js\nnode_modules\n",
        |_| Ok(()),
    )?;
    project.commit(&[("packages/sum/calc.ts", "throw new Error(\"source\");\n")])?;
    project.write(&[("packages/sum/calc.js", zero)])?;
    let told = project.plan_from(&base, "verify")?;
    told.says(1, &["not verified"]);
    told.lacks(&["Both runs had a copy"]);
    Ok(())
}

#[test]
fn a_test_name_that_a_template_makes_is_refused_with_the_form_to_use() -> Tested {
    let project = Project::new("plan-template")?;
    let test = "import { test } from \"bun:test\";\nfor (const kind of [\"a\", \"b\"]) test(`saves ${kind}`, () => {});\n";
    let rows = [test_row("saved", "test", TEST, "saves a")];
    project.commit(&[(CRITERIA, &criteria(&rows)), (TEST, test)])?;
    project.plan("verify")?.says(
        1,
        &[
            "row 1 (saved): ",
            "holds no test of this name",
            "one literal text",
        ],
    );
    Ok(())
}

#[test]
fn a_rule_that_only_a_later_release_holds_is_refused_and_a_test_can_name_it() -> Tested {
    let project = Project::new("plan-later-rule")?;
    let rule = r#"{"id":"ruled","text":"No later-rule finding is left","proof":{"kind":"rule","rule":"later-rule"}}"#;
    project.commit(&[
        (CRITERIA, &criteria(&[rule.to_owned()])),
        (TEST, &plain_test()),
    ])?;
    project.plan("verify")?.says(
        1,
        &[
            "the rule later-rule, which the program does not hold",
            "prove the row with a test",
        ],
    );
    let row = test_row("later-rule", "test", TEST, NAME);
    project.commit(&[(CRITERIA, &criteria(&[row]))])?;
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    Ok(())
}

#[test]
fn a_commit_that_a_rebase_replaced_is_no_word_for_a_criteria_file() -> Tested {
    let project = Project::new("plan-lost-commit")?;
    let mut first = project.commit(&[("notes.txt", "one\n")])?;
    // About one short name in 70 has no letter, and such a word is a plain number.
    while first.bytes().take(9).all(|byte| byte.is_ascii_digit()) {
        first = project.commit(&[("notes.txt", &format!("after {first}\n"))])?;
    }
    git(
        &project.top,
        &["commit", "-q", "--amend", "-m", "another text"],
    )?;
    let now = git(&project.top, &["rev-parse", "HEAD"])?;
    let row = test_row("old", "pin", "packages/app/old.test.ts", "is old");
    let with = |words: &str| criteria(std::slice::from_ref(&row)).replace("revert", words);
    let short = first.get(..9).ok_or("a commit has 40 digits")?;
    for name in [first.as_str(), short] {
        for text in [
            format!("revert {name}"),
            format!("revert ({name})\\nthen push"),
        ] {
            project.commit(&[(CRITERIA, &with(&text))])?;
            let lost =
                format!("the file names the commit {name}, which neither HEAD nor the base holds");
            for moment in ["plan", "verify"] {
                project.plan(moment)?.says(1, &[&lost]);
            }
        }
    }
    let held = format!(
        "revert {now} or {}, not 0123456789abcdef or decade",
        project.base
    );
    project.commit(&[(CRITERIA, &with(&held))])?;
    project.plan("plan")?.says(0, &["is in form"]);
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    // The same files and the same base, but the named commit is gone.
    let kept = project.commit(&[(CRITERIA, &with(&format!("revert {now}")))])?;
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    let tree = git(&project.top, &["rev-parse", "HEAD^{tree}"])?;
    let joined = git(
        &project.top,
        &["commit-tree", &tree, "-p", &project.base, "-m", "joined"],
    )?;
    git(&project.top, &["reset", "-q", "--hard", &joined])?;
    let told = project.plan("verify")?;
    told.says(1, &[&format!("names the commit {now}")]);
    told.lacks(&["stored result"]);
    git(&project.top, &["reset", "-q", "--hard", &kept])?;
    project
        .plan("verify")?
        .says(0, &["This is the stored result; no test ran."]);
    Ok(())
}

#[test]
fn a_commit_that_a_base_or_a_landed_copy_names_is_no_lost_one() -> Tested {
    let project = Project::new("plan-named-commit")?;
    let row = test_row("old", "pin", "packages/app/old.test.ts", "is old");
    let with = |words: &str| criteria(std::slice::from_ref(&row)).replace("revert", words);
    let settings = r#"{"schema_version":1,"base_branch":"develop"}"#;
    let start = project.commit(&[("hard-eng.json", settings)])?;
    let git = |words: &[&str]| git(&project.top, words);

    // The base branch moves on after the start of the work.
    let later = project.commit(&[("notes.txt", "a fix\n")])?;
    git(&["checkout", "-q", "--detach", &start])?;
    project.commit(&[(CRITERIA, &with(&format!("revert {later}")))])?;
    project
        .plan_from(&later, "verify")?
        .says(0, &["pass for 1 rows"]);
    project
        .plan_from(&start, "verify")?
        .says(1, &["neither HEAD nor the base holds"]);
    git(&["update-ref", "refs/remotes/origin/develop", &later])?;
    project
        .plan_from(&start, "verify")?
        .says(0, &["pass for 1 rows"]);

    // The name of a branch is no commit ID, also when it looks like one.
    git(&["branch", "facade0", &project.commit(&[("lost.txt", "")])?])?;
    git(&["checkout", "-q", "--detach", &start])?;
    project.commit(&[(CRITERIA, &with("the colour facade0"))])?;
    project
        .plan_from(&start, "verify")?
        .says(0, &["pass for 1 rows"]);

    // A number is a count or a date, also when a lost commit starts with it.
    let tree = git(&["rev-parse", "HEAD^{tree}"])?;
    let number = (0..2000)
        .map(|count| git(&["commit-tree", &tree, "-p", &start, "-m", &count.to_string()]))
        .find(|made| {
            made.as_ref().map_or(true, |id| {
                id.bytes().take(7).all(|sign| sign.is_ascii_digit())
            })
        })
        .ok_or("no commit starts with seven digits")??;
    git(&["checkout", "-q", "--detach", &start])?;
    let number: String = number.chars().take(7).collect();
    project.commit(&[(CRITERIA, &with(&format!("{number} rows")))])?;
    project
        .plan_from(&start, "verify")?
        .says(0, &["pass for 1 rows"]);

    // A commit of the branch itself lands by a squash, and a release and a later edit follow.
    git(&["checkout", "-q", "--detach", &start])?;
    let own = project.commit(&[("own.txt", "")])?;
    project.commit(&[(CRITERIA, &with(&format!("revert {own}")))])?;
    let told = format!("the file names the commit {own}, which only this branch holds");
    for moment in ["plan", "verify"] {
        project.plan_from(&start, moment)?.says(0, &[&told]);
    }
    let tree = git(&["rev-parse", "HEAD^{tree}"])?;
    let landed = git(&["commit-tree", &tree, "-p", &start, "-m", "landed"])?;
    git(&["reset", "-q", "--hard", &landed])?;
    project
        .plan_from(&start, "verify")?
        .says(1, &["neither HEAD nor the base holds"]);
    git(&["update-ref", "refs/remotes/origin/develop", &landed])?;
    let release = project.plan_from(&start, "verify")?;
    release.says(0, &["pass for 1 rows"]);
    release.lacks(&["only this branch holds"]);
    let edited = with(&format!("revert {own}")).replace("The total is right", "It is right");
    project.commit(&[(CRITERIA, &edited)])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["pass for 1 rows"]);
    Ok(())
}

#[test]
fn a_plan_in_form_names_the_limits_for_code_before_the_work() -> Tested {
    let project = Project::new("plan-limits")?;
    project.write(&[(CRITERIA, &criteria(&[total_row()]))])?;
    let limits = "A function that is new or became more complex, with more than 20 branches or a cognitive complexity above 15, does not pass hard-eng check.";
    let risk = "does not pass hard-eng verify when branches² × untested³ + branches reaches 30";
    let told = project.plan("plan")?;
    told.says(0, &["in form", limits, risk]);
    project.write(&[(CRITERIA, &criteria(&[]))])?;
    project.plan("plan")?.lacks(&[limits]);
    project.commit(&[(CRITERIA, &criteria(&[total_row()])), (TEST, &plain_test())])?;
    project.commit(&[(FIX, FIXED)])?;
    project.plan("verify")?.lacks(&[limits]);
    fs::remove_file(project.root.join("package.json"))?;
    project.plan("plan")?.lacks(&[limits]);
    Ok(())
}

#[test]
fn a_row_names_each_rule_of_the_program_that_reads_a_file_of_the_project() -> Tested {
    let project = Project::new("plan-which-rule")?;
    let with = |rule: &str| {
        criteria(&[format!(
            r#"{{"id":"ruled","text":"It holds","proof":{{"kind":"rule","rule":"{rule}"}}}}"#
        )])
    };
    for rule in ["python-dead-code-ast", "production-deploy-by-branch"] {
        project.commit(&[(CRITERIA, &with(rule))])?;
        project.plan("plan")?.says(0, &["in form"]);
        project.plan("verify")?.says(
            1,
            &[&format!(
                "names the rule {rule}, which no check reads, because the project holds no file for it"
            )],
        );
    }
    project.commit(&[
        (CRITERIA, &with("production-deploy-by-branch")),
        (".gitlab-ci.yml", "ship:\n  script: [make]\n"),
    ])?;
    project.plan("verify")?.says(0, &["pass for 1 rows"]);
    let deploy = "on:\n  push:\n    branches: [main]\njobs:\n  ship: { runs-on: ubuntu-latest, steps: [{ run: ./deploy.sh }] }\n";
    project.commit(&[
        (".github/workflows/deploy.yml", deploy),
        ("tool.py", "print(1)\n"),
        (".shellcheckrc", "shell=bash\n"),
    ])?;
    for rule in [
        "python-dead-code-ast",
        "production-deploy-by-branch",
        "production-deploy-by-request",
        "deploy-runs-mix",
        "deploy-repeats",
        "shellcheckrc-guard",
    ] {
        project.commit(&[(CRITERIA, &with(rule))])?;
        project.plan("verify")?.says(0, &["pass for 1 rows"]);
    }
    Ok(())
}

#[test]
fn a_test_that_stands_under_a_condition_or_in_a_function_is_told() -> Tested {
    let project = Project::new("plan-open-test")?;
    let file = "packages/app/open.test.ts";
    let told = format!("row 1 (kept): not seen in a run: the test in {file} stands");
    let call = "test(\"keeps it\", () => {});";
    for (body, is_told) in [
        (call.to_owned(), false),
        (
            format!(
                "describe(\"a\", () => {{ describe.skipIf(false)(\"b\", function () {{ {call} }}); }});"
            ),
            false,
        ),
        (
            format!("if (process.env[\"TOTAL_DB\"]) {{ describe(\"a\", () => {{ {call} }}); }}"),
            true,
        ),
        (
            format!("export const totals = (): void => {{ {call} }};"),
            true,
        ),
        (format!("[1].forEach(() => {{ {call} }});"), true),
    ] {
        let source = format!("import {{ describe, test }} from \"bun:test\";\n{body}\n");
        let row = test_row("kept", "test", file, "keeps it");
        project.commit(&[(CRITERIA, &criteria(&[row])), (file, &source)])?;
        let answer = project.plan("verify")?;
        answer.says(0, &["pass for 1 rows"]);
        if is_told {
            answer.says(0, &[&told]);
        } else {
            answer.lacks(&["not seen in a run"]);
        }
    }
    Ok(())
}

#[test]
fn a_rule_for_screens_proves_a_row_with_no_entry_for_the_screens() -> Tested {
    let project = Project::new("plan-screen-rule")?;
    for rule in ["ui-atomic-layers", "ui-typed-values"] {
        let row = format!(
            r#"{{"id":"ruled","text":"The layers hold","proof":{{"kind":"rule","rule":"{rule}"}}}}"#
        );
        project.commit(&[(CRITERIA, &criteria(&[row]))])?;
        for moment in ["plan", "verify"] {
            project.plan(moment)?.says(0, &["1 rows"]);
        }
    }
    Ok(())
}

#[test]
fn a_browser_test_that_no_command_starts_is_told_as_not_run() -> Tested {
    let project = Project::new("plan-browser-test")?;
    let file = "packages/app/pay.spec.ts";
    let test =
        "import { test } from \"@playwright/test\";\ntest(\"a person can pay\", async () => {});\n";
    let rows = [
        test_row("paid", "journey", file, "a person can pay"),
        test_row("old", "pin", "packages/app/old.test.ts", "is old"),
    ];
    let manifest = "{\"name\":\"@t/app\",\"version\":\"1.0.0\",\"dependencies\":{\"@t/sum\":\"workspace:*\"},\"devDependencies\":{\"@playwright/test\":\"1.0.0\"}}\n";
    project.commit(&[
        ("packages/app/package.json", manifest),
        (file, test),
        (CRITERIA, &criteria(&rows)),
    ])?;
    let told = project.plan("verify")?;
    told.says(
        0,
        &[
            &format!("row 1 (paid): not run: Playwright runs {file}, and no command of hard-eng starts it. Next step: run it yourself, and tell the reviewer the result."),
            "hard-eng verify and hard-eng check run, but not the rows that are told as not run",
        ],
    );
    told.lacks(&["row 2"]);
    Ok(())
}

#[test]
fn a_landed_row_that_points_to_a_copy_of_its_test_beside_it_is_not_settled() -> Tested {
    let project = Project::new("plan-copied")?;
    project.proved_in(&plain_test(), FIXED)?;
    let landed = git(&project.top, &["rev-parse", "HEAD"])?;
    let copy = "packages/app/copy.test.ts";
    let refused = "row 1 (total-is-kept): the base holds this row with another test name or file, and a test of that name still stands there, so no run shows that this one catches the fault. Next step: name the test of the base again, or give this row the kind test.";
    let (_, call) = plain_test()
        .split_once("\ntest(")
        .map(|(head, call)| (head.to_owned(), format!("test({call}")))
        .ok_or("no test")?;
    let fake = "import { expect, test } from \"bun:test\";\nconst sum = () => 5;\n";
    for new_name in ["keeps the whole total", NAME] {
        git(&project.top, &["reset", "-q", "--hard", &landed])?;
        let body = format!("{fake}{}", call.replace(NAME, new_name));
        let row = criteria(&[regression_row("total-is-kept", copy, new_name, FIX)]);
        project.commit(&[(copy, &body), (CRITERIA, &row)])?;
        let told = project.plan_from(&landed, "verify")?;
        told.says(1, &[refused]);
        told.lacks(&["settled"]);
    }
    Ok(())
}

#[test]
fn a_landed_row_that_names_the_group_of_its_own_test_stays_settled() -> Tested {
    let (head, call) = plain_test()
        .split_once("test(\"")
        .map(|(head, call)| (head.to_owned(), format!("test(\"{call}")))
        .ok_or("no test")?;
    let group = |name: &str, call: &str| format!("describe(\"{name}\", () => {{\n{call}}});\n");
    let grouped =
        |groups: &str| format!("import {{ describe }} from \"bun:test\";\n{head}{groups}");
    let landed_in = |name: &str, test: &str| -> Result<(Project, String), Box<dyn Error>> {
        let project = Project::new(name)?;
        project.proved_in(test, FIXED)?;
        let landed = git(&project.top, &["rev-parse", "HEAD"])?;
        Ok((project, landed))
    };
    let row = |name: &str| criteria(&[regression_row("total-is-kept", TEST, name, FIX)]);
    let calc = group("calc", &call);
    let both = grouped(&format!("{calc}{}", group("diff", &call)));

    let (project, landed) = landed_in("plan-second-group", &grouped(&calc))?;
    project.commit(&[(TEST, &both)])?;
    project.plan_from(&landed, "verify")?.says(
        1,
        &["holds this test name more than one time", "group > test"],
    );
    project.commit(&[(CRITERIA, &row("calc > keeps the total"))])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): settled"]);
    project.commit(&[(CRITERIA, &row("diff > keeps the total"))])?;
    let told = project.plan_from(&landed, "verify")?;
    told.says(1, &["a test of that name still stands there"]);
    told.lacks(&["settled"]);

    let (project, landed) = landed_in("plan-exact-row", &grouped(&calc))?;
    project.commit(&[(CRITERIA, &row("calc > keeps the total"))])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): settled"]);

    let (project, landed) = landed_in("plan-new-group", &plain_test())?;
    project.commit(&[
        (TEST, &grouped(&calc)),
        (CRITERIA, &row("calc > keeps the total")),
    ])?;
    project
        .plan_from(&landed, "verify")?
        .says(0, &["row 1 (total-is-kept): settled"]);
    Ok(())
}

#[test]
fn a_name_that_the_report_gives_two_times_proves_nothing() -> Tested {
    let project = Project::new("plan-two-in-report")?;
    let test = format!(
        "import {{ describe, expect, test }} from \"bun:test\";\nimport {{ sum }} from \"@t/sum\";\ndescribe(\"sums\", () => {{\n  test(\"calls > {NAME}\", () => {{ expect(sum(2, 3)).toBe(5); }});\n}});\ndescribe(\"calls\", () => {{\n  test(\"{NAME}\", () => {{}});\n}});\n"
    );
    let name = "calls > keeps the total";
    let row = criteria(&[regression_row("total-is-kept", TEST, name, FIX)]);
    project.commit(&[(CRITERIA, &row), (TEST, &test)])?;
    project.commit(&[(FIX, FIXED)])?;
    project
        .plan("verify")?
        .says(1, &["the test report names this test 2 times"]);
    Ok(())
}

#[test]
fn a_renamed_test_is_found_when_a_later_test_repeats_its_old_title() -> Tested {
    let project = Project::new("plan-renamed-repeated")?;
    project.proved_in(&plain_test(), FIXED)?;
    let new_name = "adds";
    let renamed = plain_test().replace(NAME, new_name);
    project.commit(&[(TEST, &renamed)])?;
    let more = format!("{renamed}test(\"{NAME} of three\", () => {{}});\n");
    let base = project.commit(&[(TEST, &more)])?;
    let row = criteria(&[regression_row("total-is-kept", TEST, new_name, FIX)]);
    project.commit(&[(CRITERIA, &row)])?;
    project.plan_from(&base, "verify")?.says(
        0,
        &["row 1 (total-is-kept): settled; the base holds the same row, and its test has a new title and the same text"],
    );
    Ok(())
}

#[test]
fn a_new_plan_draws_how_the_way_changes_or_says_why_it_stays() -> Tested {
    let project = Project::new("plan-flow")?;
    let old = "packages/app/old.test.ts";
    let row = test_row("there", "test", old, "is old");
    let with =
        |flow: &str| criteria(std::slice::from_ref(&row)).replace(r#""flow":"The same way""#, flow);
    let missing = "flow is missing";
    let drawn = r#""flow":["flowchart TD\n  a --> b","flowchart TD\n  a --> c --> b"]"#;
    for flow in [
        r#""flow":"The same way""#,
        drawn,
        r#""flow":["flowchart TD\n  a --> b"]"#,
    ] {
        project.write(&[(CRITERIA, &with(flow))])?;
        project.plan("plan")?.says(0, &["in form"]);
    }
    let none = criteria(std::slice::from_ref(&row)).replace(r#""flow":"The same way","#, "");
    project.write(&[(CRITERIA, &none)])?;
    project.plan("plan")?.says(1, &[missing]);
    for wrong in [
        r#""flow":["```mermaid\nflowchart TD\n  a --> b\n```"]"#,
        r#""flow":["a then b"]"#,
        r#""flow":["graph LR\n a-->b","graph LR\n a-->c","graph LR\n c-->b"]"#,
        r#""flow":"a --> b""#,
        r#""flow":"It stays.\n~~~""#,
        r##""flow":"# It stays""##,
    ] {
        project.write(&[(CRITERIA, &with(wrong))])?;
        project
            .plan("plan")?
            .says(1, &["is not one sentence and not a list"]);
    }
    let long = "It works as before, and each of the steps that the person takes stays where it was, with the same words and the same order on every page.";
    for (flow, told) in [
        (
            r#""flow":["flowchart TD\n  a[Load the shopping cart] --> b"]"#.to_owned(),
            "flow: ",
        ),
        (format!(r#""flow":"{long}""#), "flow: "),
    ] {
        project.write(&[(CRITERIA, &with(&flow))])?;
        project.plan("plan")?.says(1, &[told]);
    }
    let repair = criteria(&[total_row()]).replace(r#""flow":"The same way","#, "");
    project.write(&[(CRITERIA, &repair)])?;
    project.plan("plan")?.lacks(&[missing]);
    project.commit(&[(CRITERIA, &none)])?;
    let project = Project {
        base: git(&project.top, &["rev-parse", "HEAD"])?,
        ..project
    };
    project.plan("plan")?.lacks(&[missing]);
    Ok(())
}
