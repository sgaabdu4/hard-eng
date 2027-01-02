#[cfg(target_os = "linux")]
mod counted;
mod dart_sdk;
mod named;
mod reviewed;
mod scratch;
mod support;
mod ws;

use hard_eng::record::Outcome;
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};
use support::write;
use ws::command::{SCANNERS, link_tools};
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const NONE: &str = "0000000000000000000000000000000000000000";
const PLANTED: &str = "token = \"PLANTED-not-a-real-value\"\n";

/// A project with a bare remote, its records in the place where the program looks for them, and the
/// program on `PATH`.
struct Project(Repo);

impl std::ops::Deref for Project {
    type Target = Repo;

    fn deref(&self) -> &Repo {
        &self.0
    }
}

fn at_the_default_records(root: PathBuf, xdg: PathBuf) -> Result<Repo, Box<dyn Error>> {
    link_tools(&xdg.join("hard-eng/tools"))?;
    Ok(Repo {
        root,
        records: xdg.join("hard-eng/records"),
        xdg,
        base: EMPTY_TREE.to_owned(),
    })
}

fn said(out: &Output) -> String {
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

fn has(out: &Output, passes: bool, needles: &[&str]) {
    let all = said(out);
    assert_eq!(out.status.success(), passes, "{all}");
    for needle in needles {
        assert!(all.contains(needle), "no {needle} in:\n{all}");
    }
}

impl Project {
    fn command(&self, program: &str) -> Result<Command, Box<dyn Error>> {
        let mut command = named::named(program);
        command
            .current_dir(&self.root)
            .env("XDG_DATA_HOME", &self.xdg)
            .env(SCANNERS.0, SCANNERS.1)
            .env_remove("CI")
            .env_remove("GIT_EXEC_PATH");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"GITHUB_") {
                command.env_remove(name);
            }
        }
        Ok(command)
    }

    fn passed(&self, command: &str) -> Fine {
        has(&self.run(command)?, true, &[]);
        Ok(())
    }

    /// The ref lines as Git writes them to the pre-push hook.
    fn push_lines(&self, lines: &str) -> Result<Output, Box<dyn Error>> {
        self.push_with(&["push", "origin", "../origin.git"], lines)
    }

    fn push_with(&self, words: &[&str], lines: &str) -> Result<Output, Box<dyn Error>> {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_hard-eng"))?
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin.write_all(lines.as_bytes())?;
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// A push of `HEAD` to a branch that the remote does not have.
    fn push(&self, branch: &str) -> Result<Output, Box<dyn Error>> {
        let head = self.head()?;
        self.push_lines(&format!("HEAD {head} refs/heads/{branch} {NONE}\n"))
    }

    fn head(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn commit(&self, file: &str, content: &str) -> Result<String, Box<dyn Error>> {
        write(&self.root, file, content)?;
        self.commit_all(file)
    }

    fn commit_all(&self, message: &str) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", message])?;
        self.head()
    }

    /// The compiled rules that the secret scanner needs, as `tools install` leaves them.
    fn compiled_rules(&self) -> Fine {
        let scanner = Path::new(SCANNERS.1).join("kingfisher");
        let rules = hard_eng::secrets::rules_folder(&self.xdg.join("hard-eng"), &scanner);
        fs::create_dir_all(&rules)?;
        Ok(fs::write(rules.join("rules.vscdb"), "")?)
    }

    /// A bare repository beside the project, as the remote `origin`.
    fn remote(&self) -> Fine {
        let bare = ["init", "-q", "--bare", "-b", "main", "../origin.git"];
        git(&self.root, &bare)?;
        git(&self.root, &["remote", "add", "origin", "../origin.git"])?;
        Ok(())
    }

    /// The present commit is the default branch of the remote. The work goes on in `feature`.
    fn publish_main(&mut self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["checkout", "-q", "-B", "main"])?;
        git(&self.root, &["push", "-q", "origin", "main"])?;
        git(&self.root, &["remote", "set-head", "origin", "main"])?;
        git(&self.root, &["switch", "-q", "-c", "feature"])?;
        self.0.base = self.head()?;
        Ok(self.0.base.clone())
    }
}

/// A project with no package, and an empty remote.
fn plain(name: &str) -> Result<Project, Box<dyn Error>> {
    let top = scratch(name)?;
    let project = Project(at_the_default_records(top.join("work"), top.join("xdg"))?);
    write(&project.root, "README.md", "# Shop\n")?;
    write(
        &project.root,
        "src/app.py",
        "def price() -> int:\n    return 1\n\n\nprice()\n",
    )?;
    git(&project.root, &["init", "-q", "-b", "main"])?;
    project.commit_all("base")?;
    project.remote()?;
    Ok(project)
}

/// The TypeScript workspace of the tests with its packages installed.
fn workspace(name: &str) -> Result<(Project, String), Box<dyn Error>> {
    let Repo { root, .. } = ready(name)?;
    let xdg = root.with_file_name("xdg");
    let mut project = Project(at_the_default_records(root, xdg)?);
    project.remote()?;
    let base = project.publish_main()?;
    Ok((project, base))
}

/// A source change with a test that leaves a file when it runs.
fn change_with_a_marking_test(project: &Project) -> Result<PathBuf, Box<dyn Error>> {
    let marker = project.root.with_file_name("test-ran");
    let at = hard_eng::git::path_text(&marker)?;
    let mut line = format!("const MARKER = \"{at}\";");
    if line.len() > 100 {
        line = format!("const MARKER =\n  \"{at}\";");
    }
    write(
        &project.root,
        "packages/shared/src/marker.test.ts",
        &format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ negateCents }} from \"./money\";\n\n{line}\n\n\
             test(\"a negated amount changes its sign\", async () => {{\n  await Bun.write(MARKER, \"ran\");\n  \
             expect(negateCents(1)).toBe(-1);\n}});\n"
        ),
    )?;
    let added = "\nexport function negateCents(value: Cents): Cents {\n  return -value;\n}\n";
    project.append("packages/shared/src/money.ts", added)?;
    project.commit_all("negate")?;
    Ok(marker)
}

#[test]
fn stored_passes_let_the_push_go_and_no_test_starts() -> Fine {
    let (project, base) = workspace("push-stored")?;
    let marker = change_with_a_marking_test(&project)?;
    project.passed("check")?;
    project.passed("verify")?;
    fs::remove_file(&marker)?;
    let records = project.records(&["js-test"])?;
    assert_eq!(records["js-test"].result, Outcome::Success);

    let out = project.push("feature")?;
    let review = format!(
        "not settled yet: this machine holds no review of the head commit. Next step: run `hard-eng review --base {base} --root "
    );
    has(&out, true, &["hard-eng push: feature: pass", &review]);
    assert!(!marker.exists(), "a test started: {}", said(&out));

    project.append("packages/shared/src/list.ts", "\n")?;
    has(
        &project.push("feature")?,
        false,
        &[
            "the working tree differs from HEAD",
            "packages/shared/src/list.ts",
        ],
    );
    git(
        &project.root,
        &["checkout", "-q", "--", "packages/shared/src/list.ts"],
    )?;
    has(&project.push("feature")?, true, &[]);

    project.edit("packages/shared/src/money.ts", |money| {
        money.replace("return -value;", "return 0 - value;")
    })?;
    project.commit_all("another body")?;
    has(
        &project.push("feature")?,
        false,
        &[
            "(no-record)",
            &format!("hard-eng check --base {base}"),
            &format!("hard-eng verify --base {base}"),
            &review,
        ],
    );
    assert!(!marker.exists());

    let reviewed = |findings: &str| {
        let program = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        reviewed::reviewed(program, &project.root, &base, &project.head()?, findings)
    };
    let point = r#"[{"place":{"file":"packages/shared/src/money.ts","line":1},"kind":"must_fix","claim":"The sign is wrong.","trigger":"Every call.","remedy":"Turn it."}]"#;
    reviewed(point)?;
    has(
        &project.push("feature")?,
        false,
        &["not settled yet: the review of the head commit has 1 open must-fix point."],
    );
    project.append("packages/shared/src/money.ts", "\nexport const zero = 0;\n")?;
    project.commit_all("one more value")?;
    has(
        &project.push("feature")?,
        false,
        &["not settled yet: the last review read the commit "],
    );
    reviewed("[]")?;
    let read = project.push("feature")?;
    has(&read, false, &["(no-record)"]);
    assert!(!said(&read).contains("not settled yet"), "{}", said(&read));
    Ok(())
}

/// An agent makes its checkouts there, and Git shows them as new files as long as no list ignores them.
#[test]
fn a_work_folder_of_an_agent_in_the_project_stops_no_push_and_no_command() -> Fine {
    let (project, base) = workspace("push-work-folder")?;
    change_with_a_marking_test(&project)?;
    project.passed("check")?;
    project.passed("verify")?;
    let add = |folder: &str| {
        let words = ["worktree", "add", "-q", "--detach", folder, &base];
        git(&project.root, &words)
    };
    add(".claude/worktrees/one")?;
    add(".claude/worktrees/my [two]")?;
    let own = ".claude/worktrees/one/packages/shared/src/list.ts";
    write(&project.root, own, "export const other: number = \"a\";\n")?;
    has(&project.push("feature")?, true, &["feature: pass"]);
    // One is ignored and the other one is not.
    write(
        &project.root,
        ".git/info/exclude",
        ".claude/worktrees/one\n",
    )?;
    has(&project.push("feature")?, true, &["feature: pass"]);
    fs::remove_file(project.root.join(".git/info/exclude"))?;

    // A file beside them is new work, and so is a repository that has nothing to do with this one.
    write(&project.root, ".claude/worktrees/note.ts", "export {};\n")?;
    let refused = ["the working tree differs from HEAD (1 files, first .claude/worktrees/note.ts)"];
    has(&project.push("feature")?, false, &refused);
    fs::remove_file(project.root.join(".claude/worktrees/note.ts"))?;
    let other = project.root.join(".claude/other");
    fs::create_dir(&other)?;
    git(&other, &["init", "-q"])?;
    git(&other, &["commit", "-q", "--allow-empty", "-m", "first"])?;
    has(&project.push("feature")?, false, &[".claude/other"]);
    fs::remove_dir_all(&other)?;

    // The tools of the project find what lies in a folder with no dot.
    add("trees/one")?;
    has(&project.push("feature")?, false, &["trees/one"]);
    git(&project.root, &["worktree", "remove", "trees/one"])?;

    // A folder that the project tracks gets the same link by hand, and still hides no change.
    write(&project.root, ".notes/list.ts", "export {};\n")?;
    git(&project.root, &["add", "--all", "--", ".notes"])?;
    git(&project.root, &["commit", "-q", "-m", "Notes"])?;
    let words = ["worktree", "add", "-q", "--no-checkout", "--detach"];
    git(&project.root, &[&words[..], &["../notes", &base]].concat())?;
    let from = project.root.join("../notes/.git");
    fs::rename(from, project.root.join(".notes/.git"))?;
    git(&project.root, &["worktree", "repair", ".notes"])?;
    write(&project.root, ".notes/list.ts", "export { };\n")?;
    has(
        &project.push("feature")?,
        false,
        &["the working tree differs from HEAD"],
    );
    git(
        &project.root,
        &["rm", "-r", "-q", "-f", "--cached", ".notes"],
    )?;
    has(
        &project.push("feature")?,
        false,
        &["the working tree differs from HEAD"],
    );
    fs::remove_dir_all(project.root.join(".notes"))?;
    git(&project.root, &["worktree", "prune"])?;
    git(&project.root, &["reset", "-q", "--hard", "HEAD~1"])?;
    let mut setup = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
    let setup = said(&setup.arg("setup").output()?);
    assert!(
        !setup.contains("changes that are not in a commit"),
        "{setup}"
    );
    Ok(())
}

/// The exact count of Git starts of a push whose results are stored, and the most the processor time
/// of the program itself in ticks of 10 ms. A higher number makes every push slower, so it needs a reason.
/// The last ones added ask what a merge would still lack beside the jobs, and run beside the reading of the results.
#[cfg(target_os = "linux")]
const MOST: (usize, u64) = (69, 30);

#[cfg(target_os = "linux")]
#[test]
fn a_push_with_stored_passes_does_the_work_of_its_limit_and_equal_runs_count_the_same() -> Fine {
    use counted::{BUSY, Cost, Counted, slower};
    let (project, _) = workspace("push-work")?;
    change_with_a_marking_test(&project)?;
    // The programs on PATH are an input of a stored pass, so the same ones make the pass.
    let counted = Counted::new(project.xdg.join("watch"))?;
    for name in ["check", "verify"] {
        let mut command = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        command.args([name, "--base", &project.base]);
        let cost = counted.run(command, "")?;
        assert_eq!(cost.code, Some(0), "{}", cost.out);
    }
    let head = project.head()?;
    let lines = format!("HEAD {head} refs/heads/feature {NONE}\n");
    let push = |first: &str| -> Result<Cost, Box<dyn Error>> {
        let real = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        let mut command = counted.after(&real, first)?;
        command.args(["push", "origin", "../origin.git"]);
        command.current_dir(&project.root);
        let cost = counted.run(command, &lines)?;
        assert_eq!(cost.code, Some(0), "{}", cost.out);
        assert!(cost.out.contains("feature: pass"), "{}", cost.out);
        Ok(cost)
    };
    let say = |cost: &Cost| slower("a push", &cost.git, cost.ticks, MOST);
    let (first, second) = (push("")?, push("")?);
    assert_eq!(say(&first), None);
    assert_eq!(first.git.len(), second.git.len());
    let said = say(&push("git --version >/dev/null")?).unwrap_or_default();
    assert!(said.contains("--version"), "{said}");
    // Far over the limit, also on a machine that ends one such loop before the limit.
    let said = say(&push(&BUSY.repeat(4))?).unwrap_or_default();
    assert!(said.contains("processor time"), "{said}");
    Ok(())
}

#[test]
fn a_service_row_with_no_run_on_record_is_named_with_the_command_that_proves_it() -> Fine {
    let (project, base) = workspace("push-service")?;
    write(
        &project.root,
        "live/sum.ts",
        "export const service = \"sums\";\n",
    )?;
    let file = "features/sum/criteria.json";
    let plan = r#"{"schema_version":1,"outcome":"The sum is right","scope":"live","undo":"revert","criteria":[{"id":"sum","text":"The service adds","proof":{"kind":"service","service":"sums","environment":"staging","script":"live/sum.ts"}}]}"#;
    project.commit(file, plan)?;
    let named = format!("not proved yet: {file} does not hold: ");
    let next = format!("Next step: run `hard-eng service --base {base} --file {file} --row sum`.");
    has(&project.push("feature")?, false, &[&named, &next]);
    Ok(())
}

#[test]
fn the_first_refused_push_names_each_answer_that_a_merge_still_needs() -> Fine {
    let (mut project, _) = workspace("push-all-owed")?;
    let settings = r#"{"schema_version": 1, "screens": {"apps": [{"app": "site", "words": ["--start", "server.ts", "--width", "390", "--closed"]}]}}"#;
    for (file, body) in [
        ("hard-eng.json", settings),
        (
            "site/package.json",
            "{\"name\":\"site\",\"private\":true}\n",
        ),
        (
            "site/server.ts",
            "Bun.serve({ fetch: () => new Response(Bun.file(\"./index.html\")) });\n",
        ),
        (
            "site/index.html",
            "<!doctype html><title>t</title><main>Your order</main>\n",
        ),
        ("DESIGN.md", "Quiet blue pages.\n"),
    ] {
        write(&project.root, file, body)?;
    }
    project.commit_all("site")?;
    git(&project.root, &["branch", "-m", "before"])?;
    let base = project.publish_main()?;
    let page = "<!doctype html><title>t</title><main>Your order for the week</main>\n";
    write(&project.root, "site/index.html", page)?;
    write(&project.root, "DESIGN.md", "Loud red cards.\n")?;
    let head = project.commit("evals/prices/hard-eng-eval.json", "{}\n")?;
    let named = [
        "(no-record)",
        "not settled yet: this machine holds no review of the head commit.",
        "not settled yet: the new look in DESIGN.md needs a yes of the person",
        "not settled yet: evals/prices/hard-eng-eval.json cannot be used",
        "not settled yet: the change alters screens, and this machine holds no look",
    ];
    has(&project.push("feature")?, false, &named);

    // With other files on the disk nobody knows which screens it alters.
    git(&project.root, &["checkout", "-q", "--detach", &base])?;
    let out = project.push_lines(&format!("feature {head} refs/heads/feature {NONE}\n"))?;
    has(&out, false, &["is not the checked-out commit", named[1]]);
    assert!(!said(&out).contains("alters screens"), "{}", said(&out));
    Ok(())
}

#[test]
fn a_big_change_with_no_plan_is_told_before_its_pull_request() -> Fine {
    let (project, _) = workspace("push-no-plan")?;
    let money = "packages/shared/src/money.ts";
    project.append(money, "// more\n")?;
    project.commit_all("small")?;
    let said_of = |out: &std::process::Output| said(out).contains("no plan yet");
    let small = project.push("feature")?;
    assert!(!said_of(&small));
    assert!(
        !said(&small).contains("not settled yet"),
        "{}",
        said(&small)
    );
    project.commit("packages/shared/src/more.ts", "export const more = 1;\n")?;
    let named = "no plan yet: the change is big, because it adds, deletes or renames packages/shared/src/more.ts";
    let out = project.push("feature")?;
    has(&out, false, &[named, "`hard-eng read plan`"]);
    Ok(())
}

/// The same two faults that a run of the host refuses, while the work is not committed yet.
#[test]
fn the_local_check_and_verify_tell_of_a_missing_plan_and_of_a_landed_plan_whose_test_is_gone()
-> Fine {
    let (mut project, _) = workspace("push-told-before")?;
    let test = "packages/shared/src/landed.test.ts";
    let body = |name: &str| {
        format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ addCents, toCents }} from \"./money\";\n\ntest(\"{name}\", () => {{\n  expect(addCents(toCents(1), toCents(2))).toBe(toCents(3));\n}});\n"
        )
    };
    let plan = |name: &str| {
        format!(
            r#"{{"schema_version":1,"outcome":"The sum is right","scope":"money","undo":"revert","criteria":[{{"id":"sum","text":"It adds","proof":{{"kind":"test","file":"{test}","test":"{name}"}}}}]}}"#
        )
    };
    let file = "features/landed/criteria.json";
    write(&project.root, test, &body("is landed"))?;
    project.commit(file, &plan("is landed"))?;
    git(&project.root, &["checkout", "-q", "-B", "main"])?;
    git(&project.root, &["branch", "-q", "-D", "feature"])?;
    let base = project.publish_main()?;
    let ran = |command: &str, base: &str| -> Result<Output, Box<dyn Error>> {
        let mut program = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        Ok(program.args([command, "--base", base]).output()?)
    };
    let is_owed = |out: &Output| said(out).contains("no plan yet: the change is big, because ");
    let more = "packages/shared/src/more.ts";
    let most = "packages/shared/src/most.ts";
    assert!(!is_owed(&ran("check", "origin/main")?));
    write(&project.root, more, "export const more = 1;\n")?;
    for base in ["origin/main", &base] {
        let out = ran("check", base)?;
        let named = format!("it adds, deletes or renames {more}");
        assert!(
            is_owed(&out) && said(&out).contains(&named),
            "{}",
            said(&out)
        );
    }
    let own = "features/more/criteria.json";
    write(&project.root, own, &plan("is landed"))?;
    assert!(!is_owed(&ran("check", "origin/main")?));
    // The plan stands before this base, so a part of the branch is not asked for one of its own.
    let part = project.commit_all("more")?;
    write(&project.root, most, "export const most = 1;\n")?;
    assert!(!is_owed(&ran("check", &part)?));

    for file in [more, most] {
        fs::remove_file(project.root.join(file))?;
    }
    let gone = format!(
        "proof-failed: the criteria file {file} does not hold: row 1 (sum): {test} holds its test no more"
    );
    has(&ran("verify", "origin/main")?, true, &[]);
    write(&project.root, test, &body("is renamed"))?;
    for base in ["origin/main", "HEAD"] {
        let out = ran("verify", base)?;
        let first = "hard-eng verify: a landed plan names a test that is gone (";
        has(&out, false, &[&gone, first, " failed: plan, "]);
        assert!(!said(&out).contains("verify: pass"), "{}", said(&out));
    }
    // A run of the host after a merge or in a queue judges no request, and stays as it was.
    for event in ["push", "merge_group"] {
        let mut program = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        program.envs([
            ("GITHUB_ACTIONS", "true"),
            (
                "GITHUB_WORKFLOW_REF",
                "a/b/.github/workflows/ci.yml@refs/heads/main",
            ),
            ("GITHUB_SHA", &part),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("GITHUB_EVENT_NAME", event),
        ]);
        let out = program.args(["verify", "--base", "origin/main"]).output()?;
        has(&out, true, &[]);
        assert!(!said(&out).contains("proof-failed"), "{}", said(&out));
    }
    for file in [file, own] {
        write(&project.root, file, &plan("is renamed"))?;
    }
    let mended = ran("verify", "origin/main")?;
    has(&mended, true, &[]);
    assert!(!said(&mended).contains("proof-failed"), "{}", said(&mended));
    Ok(())
}

#[test]
fn a_changed_criteria_file_without_a_stored_proof_is_named_and_stops_no_push() -> Fine {
    let (mut project, _) = workspace("push-proof")?;
    let money = "packages/shared/src/money.ts";
    let wrong = "\nexport function negateCents(value: Cents): Cents {\n  return value;\n}\n";
    project.append(money, wrong)?;
    project.commit_all("wrong")?;
    git(&project.root, &["checkout", "-q", "-B", "main"])?;
    git(&project.root, &["branch", "-q", "-D", "feature"])?;
    let base = project.publish_main()?;
    let test = "packages/shared/src/negate.test.ts";
    write(
        &project.root,
        test,
        "import { expect, test } from \"bun:test\";\nimport { negateCents } from \"./money\";\n\ntest(\"changes the sign\", () => {\n  expect(negateCents(1)).toBe(-1);\n});\n",
    )?;
    let plan = |file: &str| {
        format!(
            r#"{{"schema_version":1,"outcome":"The sign is right","scope":"money","undo":"revert","criteria":[{{"id":"sign","text":"The sign changes","proof":{{"kind":"regression","file":"{file}","test":"changes the sign","fixes":["{money}"],"same_cause":["no other place"]}}}}]}}"#
        )
    };
    let (good, bad) = ("features/sign/criteria.json", "features/late/criteria.json");
    project.commit(good, &plan(test))?;
    project.edit(money, |text| {
        text.replace("return value;", "return -value;")
    })?;
    project.commit(bad, &plan("packages/shared/src/none.test.ts"))?;
    let refused = project.push("feature")?;
    let verify = format!("hard-eng plan --base {base} --file {good} --moment verify");
    let missing = format!(
        "not proved yet: no stored run proves the regression rows of {good}. A merge needs it. Next step: run `{verify}`."
    );
    let faulty = format!("not proved yet: {bad} does not hold: row 1");
    has(&refused, false, &["(no-record)", &missing, &faulty]);

    fs::remove_file(project.root.join(bad))?;
    project.commit_all("without the bad one")?;
    project.passed("check")?;
    project.passed("verify")?;
    has(
        &project.push("feature")?,
        true,
        &["feature: pass", &missing],
    );

    let words = [
        "plan", "--base", &base, "--file", good, "--moment", "verify",
    ];
    has(&project.push_with(&words, "")?, true, &["proved;"]);
    let proved = project.push("feature")?;
    has(&proved, true, &["feature: pass"]);
    assert!(
        !said(&proved).contains("not proved yet"),
        "{}",
        said(&proved)
    );

    // The proof stays the one of the branch when the base branch moves on.
    let tree = git(&project.root, &["rev-parse", "main^{tree}"])?;
    let next = git(
        &project.root,
        &["commit-tree", &tree, "-p", "main", "-m", "next"],
    )?;
    let remote = "refs/remotes/origin/main";
    git(&project.root, &["update-ref", remote, &next])?;
    let proved = project.push("feature")?;
    has(&proved, true, &[]);
    assert!(
        !said(&proved).contains("not proved yet"),
        "{}",
        said(&proved)
    );
    // The proof for the newest commit of the base branch is enough too, also when none is there for the shared commit.
    let proofs = project.xdg.join("hard-eng/proofs");
    fs::remove_dir_all(&proofs)?;
    let words = [
        "plan", "--base", &next, "--file", good, "--moment", "verify",
    ];
    has(&project.push_with(&words, "")?, true, &["proved;"]);
    let proved = project.push("feature")?;
    has(&proved, true, &[]);
    assert!(
        !said(&proved).contains("not proved yet"),
        "{}",
        said(&proved)
    );
    // A second checkout cannot be made here, so the lines need none: it takes long in a big project.
    fs::remove_dir_all(&proofs)?;
    let common = project.root.join(".git/worktrees");
    assert!(!common.exists());
    fs::write(&common, "")?;
    let told = project.push("feature")?;
    has(&told, true, &["feature: pass", &missing]);
    fs::remove_file(&common)?;
    // Files that are not the ones of the commit say nothing about it.
    project.append(good, "\n")?;
    let changed = project.push("feature")?;
    assert!(
        !said(&changed).contains("not proved yet"),
        "{}",
        said(&changed)
    );
    git(&project.root, &["checkout", "-q", "--", good])?;
    // A pull request can go to the base branch that the project names. The proof for its newest commit is enough.
    project.edit("hard-eng.json", |text| {
        text.replacen('{', r#"{"base_branch":"develop","#, 1)
    })?;
    project.commit_all("base branch")?;
    let develop = git(
        &project.root,
        &["commit-tree", &tree, "-p", &next, "-m", "develop"],
    )?;
    let remote = "refs/remotes/origin/develop";
    git(&project.root, &["update-ref", remote, &develop])?;
    let words = [
        "plan", "--base", &develop, "--file", good, "--moment", "verify",
    ];
    has(&project.push_with(&words, "")?, true, &["proved;"]);
    let proved = project.push("feature")?;
    has(&proved, false, &["(no-record)"]);
    assert!(
        !said(&proved).contains("not proved yet"),
        "{}",
        said(&proved)
    );
    let proto = project.push("proto/x")?;
    assert!(!said(&proto).contains("not proved yet"), "{}", said(&proto));
    Ok(())
}

#[test]
fn a_secret_that_a_later_commit_removes_is_refused_beside_stored_passes() -> Fine {
    let (project, _) = workspace("push-removed-secret")?;
    change_with_a_marking_test(&project)?;
    let key = "packages/shared/src/key.txt";
    project.commit(key, PLANTED)?;
    fs::remove_file(project.root.join(key))?;
    project.commit_all("remove the key")?;
    has(&project.run("check")?, false, &[&format!("{key}:1")]);
    has(
        &project.run("verify")?,
        false,
        &["1 failed: secrets, 0 owed"],
    );

    let refused = ["hard-eng push: feature: refused", "1 failed: secrets"];
    has(&project.push("feature")?, false, &refused);
    Ok(())
}

#[test]
fn a_secret_that_only_the_resolution_of_a_merge_holds_is_refused() -> Fine {
    let mut project = plain("push-merge-secret")?;
    project.compiled_rules()?;
    project.publish_main()?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    git(&project.root, &["switch", "-q", "-c", "other", "main"])?;
    project.commit("src/list.py", "ITEMS = []\n")?;
    git(&project.root, &["switch", "-q", "feature"])?;
    git(
        &project.root,
        &["merge", "-q", "--no-commit", "--no-ff", "other"],
    )?;
    project.commit("src/list.py", &format!("ITEMS = []\n{PLANTED}"))?;
    project.commit("src/list.py", "ITEMS = []\n")?;
    has(&project.push("proto/x")?, false, &["src/list.py:2"]);
    Ok(())
}

#[test]
fn without_a_stored_verify_the_push_is_refused_with_the_command() -> Fine {
    let (project, base) = workspace("push-no-verify")?;
    change_with_a_marking_test(&project)?;
    project.passed("check")?;

    let out = project.push("feature")?;
    has(
        &out,
        false,
        &[
            "hard-eng push: feature: refused",
            "js-test (no-record)",
            &format!("hard-eng verify --base {base}"),
        ],
    );
    assert!(!said(&out).contains("hard-eng check --base"), "{out:?}");
    Ok(())
}

#[test]
fn a_change_of_documents_only_passes_and_a_secret_in_one_does_not() -> Fine {
    let mut project = plain("push-documents")?;
    project.compiled_rules()?;
    project.publish_main()?;
    project.commit("README.md", "# Shop\n\nSells bread.\n")?;

    let out = project.push("feature")?;
    has(&out, true, &["only documents changed"]);
    assert_eq!(said(&out).lines().count(), 1, "{}", said(&out));

    project.commit("docs/setup.md", PLANTED)?;
    has(
        &project.push("feature")?,
        false,
        &["docs/setup.md", "test.planted"],
    );
    Ok(())
}

const LINES_OFF: &str = "{\"attribution\": {\"commit\": \"\"}}\n";
const TRAILER: &str = "Say it\n\nCo-Authored-By: Claude <noreply@anthropic.com>";

#[test]
fn a_commit_that_names_claude_is_refused_where_the_settings_turn_that_off() -> Fine {
    let mut project = plain("push-names-claude")?;
    project.compiled_rules()?;
    write(&project.root, ".claude/settings.json", LINES_OFF)?;
    project.commit_all("settings")?;
    let base = project.publish_main()?;
    write(&project.root, "README.md", "# Shop\n\nSells bread.\n")?;
    project.commit_all("Say it")?;
    has(&project.push("feature")?, true, &["only documents changed"]);
    has(&project.run("check")?, true, &[]);

    for message in [
        TRAILER,
        "Say it\n\nCO-AUTHORED-BY: Claude Opus <NoReply@Anthropic.com>",
        "Say it\n\nClaude-Session: https://claude.ai/code/session_1",
        "Say it\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)",
        "Say it\n\n_Generated by [Claude Code](https://claude.ai/code)_",
        "Say it\n\nhttps://claude.ai/code/session_1",
    ] {
        git(
            &project.root,
            &[
                "commit",
                "-q",
                "--amend",
                "--cleanup=verbatim",
                "-m",
                message,
            ],
        )?;
        let head = project.head()?;
        let commit = head.get(..12).ok_or("no commit")?;
        let words = [commit, "has the line", "git commit --amend"];
        has(&project.push("feature")?, false, &words);
        let out = project.run("check")?;
        has(&out, false, &words);
        assert!(!said(&out).contains("check: pass"), "{}", said(&out));
        git(
            &project.root,
            &["commit", "-q", "--allow-empty", "-m", "Later"],
        )?;
        has(&project.push("feature")?, false, &words);
        git(&project.root, &["reset", "-q", "--hard", &head])?;
    }

    let home = ["", "Users", "annelise", "shop"].join("/");
    let folder = format!("Say it\n\nIt lies in {home}.");
    git(&project.root, &["commit", "-q", "--amend", "-m", &folder])?;
    let words = ["names in line 3 of its message the folder of a person's home"];
    has(&project.push("feature")?, false, &words);
    has(&project.run("check")?, false, &words);
    for free in [
        "Say it in ~/work",
        "Say it at example.com/home/shop",
        "Say it in /home/user/x",
    ] {
        git(&project.root, &["commit", "-q", "--amend", "-m", free])?;
        has(&project.push("feature")?, true, &["only documents changed"]);
    }

    for name in ["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"] {
        git(&project.root, &["reset", "-q", "--hard", &base])?;
        let made = project
            .command("git")?
            .args(["commit", "-q", "--allow-empty", "-m", "Say it"])
            .envs([
                ("GIT_AUTHOR_NAME", "A"),
                ("GIT_AUTHOR_EMAIL", "a@example.com"),
                ("GIT_COMMITTER_NAME", "A"),
                ("GIT_COMMITTER_EMAIL", "a@example.com"),
            ])
            .env(name, "noreply@anthropic.com")
            .output()?;
        has(&made, true, &[]);
        has(
            &project.push("feature")?,
            false,
            &["has Claude as its author or committer"],
        );
    }
    Ok(())
}

/// The told step works from a machine whose own name in Git is Claude.
#[test]
fn the_told_step_repairs_the_last_commit_and_an_older_one() -> Fine {
    let mut project = plain("push-names-claude-repair")?;
    project.compiled_rules()?;
    write(&project.root, ".claude/settings.json", LINES_OFF)?;
    project.commit_all("settings")?;
    let base = project.publish_main()?;
    let step = |words: &[&str], editor: &str| -> Fine {
        let mut command = project.command("git")?;
        for name in [
            "GIT_AUTHOR_NAME",
            "GIT_AUTHOR_EMAIL",
            "GIT_COMMITTER_NAME",
            "GIT_COMMITTER_EMAIL",
        ] {
            command.env_remove(name);
        }
        let reword = "sed -i.bak -e '1s/^pick/reword/'";
        command
            .env("GIT_SEQUENCE_EDITOR", reword)
            .env("GIT_EDITOR", editor);
        has(&command.args(words).output()?, true, &[]);
        Ok(())
    };
    let drop_the_line = "sed -i.bak -e /^Co-Authored-By/d";
    let command = "git commit --amend --no-edit --reset-author";
    let older = base.as_str();
    for (message, is_last, repair) in [
        (
            "Say it",
            true,
            vec!["commit", "--amend", "--no-edit", "--reset-author"],
        ),
        ("Say it", false, vec!["rebase", older, "--exec", command]),
        (TRAILER, true, vec!["commit", "--amend"]),
        (TRAILER, false, vec!["rebase", "-i", older]),
    ] {
        git(&project.root, &["reset", "-q", "--hard", &base])?;
        step(&["config", "user.name", "Claude"], "true")?;
        let is_author = message != TRAILER;
        let email = if is_author {
            "noreply@anthropic.com"
        } else {
            "person@example.com"
        };
        step(&["config", "user.email", email], "true")?;
        write(&project.root, "docs/first.md", "First\n")?;
        step(&["add", "docs"], "true")?;
        step(&["commit", "-q", "-m", message], "true")?;
        if !is_last {
            step(&["config", "user.email", "person@example.com"], "true")?;
            write(&project.root, "docs/later.md", "Later\n")?;
            step(&["add", "docs"], "true")?;
            step(&["commit", "-q", "-m", "Later"], "true")?;
        }
        let refused = project.push("feature")?;
        has(
            &refused,
            false,
            &["`git config user.email` give the person"],
        );
        step(&["config", "user.name", "Person"], "true")?;
        step(&["config", "user.email", "person@example.com"], "true")?;
        step(&repair, drop_the_line)?;
        has(&project.push("feature")?, true, &[]);
    }
    Ok(())
}

#[test]
fn a_commit_that_names_claude_passes_when_it_landed_or_only_tells_of_the_rule_or_no_setting_is_there()
-> Fine {
    let mut project = plain("push-names-claude-passes")?;
    project.compiled_rules()?;
    project.publish_main()?;
    write(&project.root, "README.md", "# Shop\n\nSells bread.\n")?;
    project.commit_all(TRAILER)?;
    has(&project.push("feature")?, true, &["only documents changed"]);

    git(&project.root, &["reset", "-q", "--soft", "HEAD~1"])?;
    write(&project.root, ".claude/settings.json", LINES_OFF)?;
    project.commit_all("settings")?;
    git(&project.root, &["push", "-q", "origin", "HEAD:main"])?;
    project.commit("README.md", "# Shop\n\nSells bread and milk.\n")?;
    let told = "Refuse the line `Co-Authored-By: Claude <noreply@anthropic.com>`";
    git(&project.root, &["commit", "-q", "--amend", "-m", told])?;
    has(&project.push("feature")?, true, &["only documents changed"]);

    // The commit landed on the main branch while the branch waited, and is asked for with an older base.
    git(&project.root, &["commit", "-q", "--amend", "-m", TRAILER])?;
    has(&project.push("feature")?, false, &["has the line"]);
    let older = git(&project.root, &["rev-parse", "HEAD~1"])?;
    git(&project.root, &["push", "-q", "origin", "HEAD:main"])?;
    let out = project
        .command(env!("CARGO_BIN_EXE_hard-eng"))?
        .args(["check", "--base", &older])
        .output()?;
    has(&out, true, &[]);
    Ok(())
}

#[test]
fn a_change_of_the_base_branch_with_no_pull_request_is_refused() -> Fine {
    const WORDS: &str = "main: refused, this changes the base branch with no pull request";
    let mut project = plain("push-to-the-base")?;
    project.compiled_rules()?;
    let held = project.publish_main()?;
    let new = project.commit("README.md", "# Shop\n\nSells bread.\n")?;
    let line = |commit: &str, name: &str| format!("HEAD {commit} refs/heads/{name} {held}\n");
    has(&project.push_lines(&line(&new, "main"))?, false, &[WORDS]);
    let both = line(&new, "feature") + &line(&new, "main");
    has(&project.push_lines(&both)?, false, &[WORDS]);
    has(&project.push_lines(&line(&new, "feature"))?, true, &[]);
    has(
        &project.push_lines(&line(NONE, "main"))?,
        false,
        &["main: refused, this deletes the base branch"],
    );
    has(&project.push_lines(&line(NONE, "feature"))?, true, &[]);
    let by_address = ["push", "../origin.git", "../origin.git"];
    let out = project.push_with(&by_address, &line(&new, "main"))?;
    has(&out, false, &[WORDS]);

    write(
        &project.root,
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"develop\"}\n",
    )?;
    project.commit_all("settings")?;
    git(
        &project.root,
        &["push", "-q", "origin", "HEAD:main", "HEAD:develop"],
    )?;
    let new = project.commit("README.md", "# Shop\n\nSells milk.\n")?;
    let out = project.push_lines(&line(&new, "develop"))?;
    has(
        &out,
        false,
        &["develop: refused, this changes the base branch"],
    );
    let out = project.push_lines(&line(&new, "main"))?;
    has(&out, true, &["main: pass"]);
    Ok(())
}

#[test]
fn a_forced_push_that_takes_a_landed_commit_away_is_stopped_by_the_hook_of_git() -> Fine {
    let mut project = plain("push-forced-to-the-base")?;
    project.compiled_rules()?;
    project.publish_main()?;
    has(&project.install()?, true, &[]);
    let landed = git(&project.root, &["rev-parse", "origin/main"])?;
    git(&project.root, &["switch", "-q", "main"])?;
    git(
        &project.root,
        &["commit", "-q", "--amend", "-m", "Another base"],
    )?;
    let out = project.git_push(
        &["push", "--force", "origin", "main"],
        program_on_path()?.as_str(),
    )?;
    has(
        &out,
        false,
        &["this changes the base branch with no pull request"],
    );
    assert_eq!(project.remote_branch("main")?, landed);
    Ok(())
}

#[test]
fn an_empty_remote_is_judged_against_the_empty_tree() -> Fine {
    let project = plain("push-empty-remote")?;
    let refused = project.push("main")?;
    has(
        &refused,
        false,
        &[&format!("hard-eng check --base {EMPTY_TREE}")],
    );

    project.passed("check")?;
    has(&project.push("main")?, true, &[]);
    Ok(())
}

/// GitHub names a commit of zeros as the one before the first push of a branch.
#[test]
fn the_first_push_is_judged_on_the_host_as_it_was_here() -> Fine {
    let mut project = plain("push-first-on-host")?;
    for base in [EMPTY_TREE, NONE] {
        project.0.base = base.to_owned();
        for command in ["check", "verify"] {
            project.passed(command)?;
        }
        let refresh = ["packages", "refresh", "--base", base];
        let out = project
            .command(env!("CARGO_BIN_EXE_hard-eng"))?
            .args(refresh)
            .output()?;
        has(&out, true, &[]);
    }
    has(&project.push("main")?, true, &[]);
    project.commit("src/key.py", PLANTED)?;
    has(&project.run("check")?, false, &["src/key.py:1"]);
    Ok(())
}

#[test]
fn a_first_push_to_an_empty_remote_finds_a_secret_that_a_later_commit_removed() -> Fine {
    let project = plain("push-empty-remote-removed-secret")?;
    project.commit("src/key.py", PLANTED)?;
    fs::remove_file(project.root.join("src/key.py"))?;
    project.commit_all("remove the key")?;
    project.passed("check")?;
    let refused = |branch: &str| -> Fine {
        let line = format!("hard-eng push: {branch}: refused");
        has(&project.push(branch)?, false, &[&line, "src/key.py:1"]);
        Ok(())
    };
    refused("main")?;
    git(&project.root, &["switch", "-q", "-c", "feature"])?;
    refused("feature")
}

#[test]
fn a_remote_with_an_unknown_default_branch_is_refused_with_the_step() -> Fine {
    let project = plain("push-no-remote-head")?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    git(&project.root, &["switch", "-q", "-c", "feature"])?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    has(
        &project.push("feature")?,
        false,
        &["git remote set-head origin --auto"],
    );
    Ok(())
}

#[test]
fn more_than_100_commits_since_the_base_are_refused_with_the_count() -> Fine {
    let mut project = plain("push-commits")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let mut readme = String::from("# Shop\n");
    for number in 0..100 {
        readme.push_str(&format!("\nLine {number}.\n"));
        project.commit("README.md", &readme)?;
    }
    has(&project.push("feature")?, true, &[]);

    project.commit("README.md", "# Shop\n")?;
    project.commit("README.md", "# Shop\n\nOne.\n")?;
    let out = project.push("feature")?;
    has(
        &out,
        false,
        &[
            "102 commits",
            "git switch -c feature-part-1",
            "Only to save unfinished work: `git push origin ",
        ],
    );
    let said = |out: &Output| out.stderr.escape_ascii().to_string().replace("\\\"", "\"");
    assert!(!said(&out).contains("base_branch"), "{}", said(&out));

    // A branch for the work that no file names: the answer names the setting, and with it the commits are counted from there.
    git(
        &project.root,
        &["push", "-q", "origin", "HEAD~5:refs/heads/develop"],
    )?;
    git(&project.root, &["fetch", "-q", "origin"])?;
    let name = "sets `\"base_branch\": \"develop\"` in hard-eng.json";
    let fetch = "Then run `git fetch origin`, and this branch is counted from develop";
    has(
        &project.push("feature")?,
        false,
        &["102 commits", name, fetch],
    );
    git(
        &project.root,
        &["switch", "-q", "-c", "names-it", "origin/main"],
    )?;
    let file = format!("{{\"schema_version\": 1{ON_DEVELOP}, \"deploy_units\": []}}\n");
    project.commit("hard-eng.json", &file)?;
    git(&project.root, &["push", "-q", "origin", "HEAD:main"])?;
    git(&project.root, &["switch", "-q", "feature"])?;
    git(&project.root, &["fetch", "-q", "origin"])?;
    has(&project.push("feature")?, true, &[]);
    Ok(())
}

#[test]
fn a_proto_branch_needs_no_result_and_its_added_secrets_are_still_refused() -> Fine {
    let mut project = plain("push-proto")?;
    project.publish_main()?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    has(
        &project.push("proto/price")?,
        false,
        &["hard-eng tools install kingfisher"],
    );

    project.compiled_rules()?;
    has(
        &project.push("proto/price")?,
        true,
        &["hard-eng push: proto/price: pass", "secret scan"],
    );

    project.commit("src/key.py", PLANTED)?;
    has(
        &project.push("proto/price")?,
        false,
        &["src/key.py:1", "test.planted"],
    );

    fs::remove_file(project.root.join("src/key.py"))?;
    project.commit_all("remove the key")?;
    has(&project.push("proto/price")?, false, &["src/key.py:1"]);
    Ok(())
}

/// One step of a stack of two branches, and what the push of the upper one says after it.
type StackStep<'a> = (&'a str, &'a dyn Fn(&Project) -> Fine, bool, &'a str);

/// A branch in a stack goes only while it holds the newest commit of the branch below, and names the step when not.
#[test]
fn a_branch_in_a_stack_is_pushed_only_on_the_newest_branch_below_it() -> Fine {
    let mut project = plain("push-stack")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let root = project.root.clone();
    let run = move |args: &[&str]| -> Fine {
        git(&root, args)?;
        Ok(())
    };
    run(&["switch", "-q", "-c", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n")?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["switch", "-q", "-c", "upper"])?;
    project.commit("docs/upper.md", "# Upper\n")?;
    let note = |base: &'static str| {
        let run = run.clone();
        move |_: &Project| run(&["config", "branch.upper.gh-merge-base", base])
    };
    let (on_lower, on_main) = (note("lower"), note("main"));
    let moved = |project: &Project| -> Fine {
        run(&["switch", "-q", "lower"])?;
        project.commit("docs/lower.md", "# Lower\n\nMore.\n")?;
        run(&["push", "-q", "origin", "lower"])?;
        run(&["switch", "-q", "upper"])
    };
    let rebased = |_: &Project| run(&["rebase", "-q", "origin/lower"]);
    let gone = |_: &Project| run(&["update-ref", "-d", "refs/remotes/origin/lower"]);
    let fetched = |_: &Project| run(&["fetch", "-q", "origin"]);
    let landed = |_: &Project| -> Fine {
        run(&["push", "-q", "origin", "origin/lower:refs/heads/main"])?;
        run(&["fetch", "-q", "origin"])
    };
    let deleted = |_: &Project| -> Fine {
        run(&["push", "-q", "origin", ":lower"])?;
        run(&["fetch", "-q", "--prune", "origin"])
    };
    let unset = |_: &Project| run(&["config", "--unset", "branch.upper.gh-merge-base"]);
    let none = |_: &Project| Ok(());
    let steps: [StackStep<'_>; 11] = [
        ("no setting names a base", &none, true, "upper: pass"),
        (
            "the setting names the branch below",
            &on_lower,
            true,
            "upper: pass",
        ),
        (
            "the branch below moves",
            &moved,
            false,
            "`git fetch origin` and `git rebase origin/lower`",
        ),
        (
            "the setting names the default branch",
            &on_main,
            true,
            "upper: pass",
        ),
        (
            "the setting names the branch below again",
            &on_lower,
            false,
            "stands on lower in a stack",
        ),
        (
            "this branch takes the newest of it",
            &rebased,
            true,
            "upper: pass",
        ),
        (
            "the branch below is not known here",
            &gone,
            false,
            "run `git fetch origin lower`",
        ),
        ("it is known again", &fetched, true, "upper: pass"),
        (
            "the branch below landed and stays",
            &landed,
            true,
            "upper: pass",
        ),
        (
            "the branch below is gone after it landed",
            &deleted,
            false,
            "When lower has landed and is gone",
        ),
        ("the setting is gone", &unset, true, "upper: pass"),
    ];
    for (step, change, passes, needle) in steps {
        change(&project)?;
        let out = project.push("upper")?;
        assert_eq!(out.status.success(), passes, "{step}: {}", said(&out));
        assert!(
            said(&out).contains(needle),
            "{step}: no {needle} in {}",
            said(&out)
        );
    }
    // A whole stack after a rebase: the branch below of this clone is newer than the remote's, and comes in the same push.
    run(&["config", "branch.upper.gh-merge-base", "lower"])?;
    run(&["switch", "-q", "-C", "lower", "origin/main"])?;
    project.commit("docs/lower.md", "# Lower again\n")?;
    run(&["push", "-q", "origin", "lower"])?;
    write(
        &project.root,
        "docs/lower.md",
        "# Lower again\n\nRebased.\n",
    )?;
    run(&["commit", "-q", "-a", "--amend", "--no-edit"])?;
    let lower = project.head()?;
    run(&["switch", "-q", "upper"])?;
    run(&["rebase", "-q", "lower"])?;
    let first = "push lower first, or both in one push: `git push origin lower upper`";
    has(&project.push("upper")?, false, &[first]);
    let upper = project.head()?;
    let line =
        |name: &str, commit: &str| format!("refs/heads/{name} {commit} refs/heads/{name} {NONE}\n");
    let both = format!("{}{}", line("lower", &lower), line("upper", &upper));
    has(
        &project.push_lines(&both)?,
        true,
        &["lower: pass", "upper: pass"],
    );
    // A commit pushed by its id is of no branch, so the setting of the checked-out one does not judge it.
    let main = git(&project.root, &["rev-parse", "origin/main"])?;
    let by_id = format!("{main} {main} refs/heads/elsewhere {NONE}\n");
    has(&project.push_lines(&by_id)?, true, &["elsewhere: pass"]);
    // A branch below that was never pushed gets the push step, as a fetch of it fails.
    run(&["switch", "-q", "-c", "fresh", "origin/main"])?;
    project.commit("docs/fresh.md", "# Fresh\n")?;
    run(&["switch", "-q", "-c", "top"])?;
    project.commit("docs/top.md", "# Top\n")?;
    run(&["config", "branch.top.gh-merge-base", "fresh"])?;
    let step = "push fresh first, or both in one push: `git push origin fresh top`";
    has(&project.push("top")?, false, &[step]);
    run(&["switch", "-q", "fresh"])?;
    project.commit("docs/fresh.md", "# Fresh\n\nMore.\n")?;
    run(&["switch", "-q", "top"])?;
    let step = "`git rebase fresh`, then `git push origin fresh top`";
    has(&project.push("top")?, false, &[step]);
    Ok(())
}

/// A project with `upper` checked out on `lower`, and one commit on `lower` that `upper` lacks, pushed.
fn lower_moved(name: &str) -> Result<Project, Box<dyn Error>> {
    let mut project = plain(name)?;
    project.compiled_rules()?;
    project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n")?;
    git(&project.root, &["switch", "-q", "-c", "upper"])?;
    project.commit("docs/upper.md", "# Upper\n")?;
    git(&project.root, &["switch", "-q", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n\nMore.\n")?;
    git(&project.root, &["push", "-q", "origin", "lower"])?;
    git(&project.root, &["switch", "-q", "upper"])?;
    Ok(project)
}

#[test]
fn a_stack_base_in_the_settings_of_the_worktree_is_seen() -> Fine {
    let project = lower_moved("push-stack-worktree")?;
    let run = |args: &[&str]| git(&project.root, args);
    run(&["config", "extensions.worktreeConfig", "true"])?;
    let set = [
        "config",
        "--worktree",
        "branch.upper.gh-merge-base",
        "lower",
    ];
    run(&set)?;
    let words = "stands on lower in a stack";
    has(&project.push("upper")?, false, &[words]);
    // A linked worktree keeps its own file, in its own Git folder.
    run(&[
        "config",
        "--worktree",
        "--unset",
        "branch.upper.gh-merge-base",
    ])?;
    has(&project.push("upper")?, true, &["upper: pass"]);
    run(&["switch", "-q", "main"])?;
    run(&["worktree", "add", "-q", "../linked", "upper"])?;
    let linked = project.root.with_file_name("linked");
    git(&linked, &set)?;
    let mut check = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
    check.current_dir(&linked);
    let out = check.args(["check", "--base", "origin/main"]).output()?;
    has(&out, false, &[words, "stopped before its run"]);
    Ok(())
}

#[test]
fn the_last_value_of_a_stack_base_counts() -> Fine {
    let project = lower_moved("push-stack-values")?;
    let add = |base: &str| {
        let key = "branch.upper.gh-merge-base";
        git(&project.root, &["config", "--add", key, base])
    };
    add("lower")?;
    add("main")?;
    has(&project.push("upper")?, true, &["upper: pass"]);
    add("lower")?;
    has(
        &project.push("upper")?,
        false,
        &["stands on lower in a stack"],
    );
    Ok(())
}

#[test]
fn a_branch_below_amended_in_the_same_push_is_named_by_its_own_name() -> Fine {
    let project = lower_moved("push-stack-amended")?;
    let run = |args: &[&str]| git(&project.root, args);
    run(&["config", "branch.upper.gh-merge-base", "lower"])?;
    run(&["rebase", "-q", "origin/lower"])?;
    run(&["switch", "-q", "lower"])?;
    write(&project.root, "docs/more.md", "# More\n")?;
    run(&["add", "-A"])?;
    run(&["commit", "-q", "--amend", "--no-edit"])?;
    let lower = project.head()?;
    run(&["switch", "-q", "upper"])?;
    let line =
        |name: &str, commit: &str| format!("refs/heads/{name} {commit} refs/heads/{name} {NONE}\n");
    let both = |upper: &str| line("lower", &lower) + &line("upper", upper);
    let step = "run `git rebase lower`";
    let push = "`git push origin lower upper`";
    let out = project.push_lines(&both(&project.head()?))?;
    has(&out, false, &[step, push]);
    // The told step repairs it.
    run(&["rebase", "-q", "lower"])?;
    let out = project.push_lines(&both(&project.head()?))?;
    has(&out, true, &["lower: pass", "upper: pass"]);
    Ok(())
}

/// `check` judges the stack of the branch as the push does, and stops before any job when the push would be refused.
#[test]
fn check_stops_before_its_run_when_the_push_would_refuse_the_stack() -> Fine {
    let mut project = plain("push-stack-check")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let run = |args: &[&str]| -> Fine {
        git(&project.root, args)?;
        Ok(())
    };
    run(&["switch", "-q", "-c", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n")?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["switch", "-q", "-c", "upper"])?;
    project.commit("docs/upper.md", "# Upper\n")?;
    run(&["config", "branch.upper.gh-merge-base", "lower"])?;
    let check = || -> Result<Output, Box<dyn Error>> {
        let mut program = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        Ok(program.args(["check", "--base", "origin/main"]).output()?)
    };
    let words = "`git fetch origin` and `git rebase origin/lower`";
    let out = check()?;
    assert!(!said(&out).contains(words), "{}", said(&out));
    // The stack was rebased here, and one push can bring both branches, so the check runs.
    run(&["switch", "-q", "lower"])?;
    run(&["commit", "-q", "--amend", "-m", "lower again"])?;
    run(&["switch", "-q", "upper"])?;
    run(&["rebase", "-q", "--onto", "lower", "upper~1"])?;
    let out = check()?;
    assert!(!said(&out).contains("stands on lower"), "{}", said(&out));
    run(&["switch", "-q", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n\nMore.\n")?;
    run(&["push", "-q", "--force", "origin", "lower"])?;
    run(&["switch", "-q", "upper"])?;
    let out = check()?;
    has(&out, false, &["stands on lower in a stack", words]);
    assert!(!said(&out).contains("Records:"), "{}", said(&out));
    // Another clone pushed to the branch below: the local one here is behind origin, and no push brings it.
    run(&["rebase", "-q", "--onto", "lower", "upper~1"])?;
    run(&["switch", "-q", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n\nFrom another clone.\n")?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["reset", "-q", "--hard", "HEAD~1"])?;
    run(&["switch", "-q", "upper"])?;
    let out = check()?;
    has(&out, false, &["stands on lower in a stack", words]);
    has(&project.push("upper")?, false, &[words]);
    // A branch below that was never pushed and has moved on: a fetch of it fails, so the step is a rebase here.
    run(&["switch", "-q", "-c", "fresh", "origin/main"])?;
    project.commit("docs/fresh.md", "# Fresh\n")?;
    run(&["switch", "-q", "-c", "top"])?;
    project.commit("docs/top.md", "# Top\n")?;
    run(&["config", "branch.top.gh-merge-base", "fresh"])?;
    run(&["switch", "-q", "fresh"])?;
    project.commit("docs/fresh.md", "# Fresh\n\nMore.\n")?;
    run(&["switch", "-q", "top"])?;
    let step = "`git rebase fresh`, then `git push origin fresh top`";
    has(&check()?, false, &["stopped before its run", step]);
    Ok(())
}

/// A branch below that is rebased onto a newer default branch has not landed, and a line of the same commit pushed first
/// under another name does not let this branch through.
#[test]
fn a_branch_below_rebased_onto_a_newer_default_branch_still_holds_this_one() -> Fine {
    let mut project = plain("push-stack-rebased")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let run = |args: &[&str]| -> Fine {
        git(&project.root, args)?;
        Ok(())
    };
    // The default branch changes a line near the one of the branch below, so the rebase changes its patch too.
    let lines = |b: &str, e: &str| format!("a\n{b}\nc\nd\n{e}\nf\ng\n");
    project.commit("docs/shared.md", &lines("b", "e"))?;
    run(&["push", "-q", "origin", "HEAD:main"])?;
    run(&["switch", "-q", "-c", "lower"])?;
    project.commit("docs/shared.md", &lines("b", "E"))?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["switch", "-q", "-c", "upper"])?;
    project.commit("docs/upper.md", "# Upper\n")?;
    run(&["config", "branch.upper.gh-merge-base", "lower"])?;
    run(&["switch", "-q", "-C", "main", "origin/main"])?;
    project.commit("docs/shared.md", &lines("B", "e"))?;
    run(&["push", "-q", "origin", "main"])?;
    run(&["switch", "-q", "lower"])?;
    run(&["rebase", "-q", "origin/main"])?;
    run(&["push", "-q", "--force", "origin", "lower"])?;
    run(&["switch", "-q", "upper"])?;
    let out = project.push("upper")?;
    has(
        &out,
        false,
        &["`git fetch origin` and `git rebase origin/lower`"],
    );
    assert!(!said(&out).contains("--unset"), "{}", said(&out));
    let head = project.head()?;
    let lines =
        format!("{head} {head} refs/heads/backup {NONE}\nHEAD {head} refs/heads/upper {NONE}\n");
    has(
        &project.push_lines(&lines)?,
        false,
        &["backup: pass", "upper: refused"],
    );
    // The branch below lands by a squash, this one is rebased onto the default branch, and the setting is old.
    run(&["switch", "-q", "main"])?;
    run(&["merge", "-q", "--squash", "origin/lower"])?;
    run(&["commit", "-q", "-m", "the squash of lower"])?;
    run(&["push", "-q", "origin", "main"])?;
    run(&["switch", "-q", "upper"])?;
    run(&["rebase", "-q", "--onto", "origin/main", "upper~1"])?;
    let old = "the base branch holds every change of origin/lower";
    let unset = "git config --unset branch.upper.gh-merge-base";
    has(&project.push("upper")?, false, &[old, unset]);
    // A later commit of the default branch edits the same lines: the branch below has still landed.
    run(&["switch", "-q", "main"])?;
    project.commit("docs/shared.md", "a\nB\nc\nd\nE2\nf\ng\n")?;
    run(&["push", "-q", "origin", "main"])?;
    run(&["switch", "-q", "upper"])?;
    run(&["rebase", "-q", "origin/main"])?;
    has(&project.push("upper")?, false, &[old, unset]);
    run(&["config", "--unset", "branch.upper.gh-merge-base"])?;
    has(&project.push("upper")?, true, &["upper: pass"]);
    Ok(())
}

/// A branch that was not rebased after the branch below landed by a squash hears the rebase before the unset, so the old
/// commits of the branch below do not go along.
#[test]
fn a_branch_that_still_holds_a_landed_branch_below_is_told_to_rebase_first() -> Fine {
    let mut project = plain("push-stack-squashed")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let run = |args: &[&str]| -> Result<String, Box<dyn Error>> { git(&project.root, args) };
    run(&["switch", "-q", "-c", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n")?;
    let first = project.head()?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["switch", "-q", "-c", "upper"])?;
    project.commit("docs/upper.md", "# Upper\n")?;
    run(&["config", "branch.upper.gh-merge-base", "lower"])?;
    run(&["switch", "-q", "lower"])?;
    project.commit("docs/lower.md", "# Lower\n\nMore.\n")?;
    run(&["push", "-q", "origin", "lower"])?;
    run(&["switch", "-q", "-C", "main", "origin/main"])?;
    run(&["merge", "-q", "--squash", "origin/lower"])?;
    run(&["commit", "-q", "-m", "the squash of lower"])?;
    run(&["push", "-q", "origin", "main"])?;
    run(&["switch", "-q", "upper"])?;
    let rebase = format!("run `git rebase --onto origin/main {first}`");
    let unset = "then `git config --unset branch.upper.gh-merge-base`";
    has(&project.push("upper")?, false, &[&rebase, unset]);
    run(&["rebase", "-q", "--onto", "origin/main", &first])?;
    run(&["config", "--unset", "branch.upper.gh-merge-base"])?;
    has(&project.push("upper")?, true, &["upper: pass"]);
    Ok(())
}

/// The command that a refused push names for unfinished work.
fn save_command(out: &Output) -> Option<String> {
    let said = said(out);
    let (_, rest) = said.split_once("Only to save unfinished work: `")?;
    rest.split_once('`').map(|(command, _)| command.to_owned())
}

#[test]
fn a_push_with_owed_checks_names_the_way_to_save_unfinished_work() -> Fine {
    let mut project = plain("push-save")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let one = "def price() -> int:\n    return 2\n\n\nprice()\n";
    let head = project.commit("src/app.py", one)?;
    let refused = project.push("feature/week")?;
    has(
        &refused,
        false,
        &["No request from a proto branch is merged"],
    );
    let command = save_command(&refused).ok_or("no command")?;
    let ran = project.command("sh")?.args(["-c", &command]).output()?;
    assert!(ran.status.success(), "{command}: {}", said(&ran));
    let saved = git(
        &project.root,
        &["ls-remote", "origin", "proto/feature/week"],
    )?;
    assert!(saved.starts_with(&head), "{saved}");
    has(
        &project.push("proto/feature/week")?,
        true,
        &["proto branch"],
    );
    // The name that a pull request can have is judged as before.
    has(&project.push("feature/week")?, false, &["hard-eng check"]);

    // The address of a remote can hold a password.
    let line = format!("HEAD {head} refs/heads/feature {NONE}\n");
    let words = ["push", "https://a:word@example.com/x", "url"];
    let unnamed = project.push_with(&words, &line)?;
    has(&unnamed, false, &[]);
    assert_eq!(save_command(&unnamed), None, "{}", said(&unnamed));

    // A secret is no work to save.
    project.commit("src/key.txt", PLANTED)?;
    let secret = project.push("proto/feature/week")?;
    has(&secret, false, &["src/key.txt:1"]);
    assert_eq!(save_command(&secret), None, "{}", said(&secret));
    Ok(())
}

#[test]
fn only_the_first_part_proto_turns_the_rules_off() -> Fine {
    let mut project = plain("push-proto-names")?;
    project.compiled_rules()?;
    let base = project.publish_main()?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    for branch in [
        "fix/proto-x",
        "feature/proto/x",
        "proto-x",
        "proto",
        "Proto/x",
    ] {
        has(
            &project.push(branch)?,
            false,
            &[
                &format!("hard-eng push: {branch}: refused"),
                &format!("hard-eng check --base {base}"),
            ],
        );
    }
    has(&project.push("proto/x")?, true, &[]);
    Ok(())
}

#[test]
fn a_deleted_ref_and_a_ref_that_is_no_branch_are_not_judged() -> Fine {
    let mut project = plain("push-no-branch")?;
    project.publish_main()?;
    let head = project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    let lines =
        format!("(delete) {NONE} refs/heads/old {head}\nrefs/tags/v1 {head} refs/tags/v1 {NONE}\n");
    has(&project.push_lines(&lines)?, true, &["no branch"]);
    has(&project.push_lines("")?, true, &["no ref"]);
    has(&project.push_lines("one two\n")?, false, &["one two"]);
    Ok(())
}

#[test]
fn a_commit_that_is_not_checked_out_is_refused_with_the_step() -> Fine {
    let mut project = plain("push-other-branch")?;
    project.publish_main()?;
    let other = project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    git(&project.root, &["switch", "-q", "main"])?;
    let line = format!("refs/heads/feature {other} refs/heads/feature {NONE}\n");
    has(
        &project.push_lines(&line)?,
        false,
        &["is not the checked-out commit", "git switch feature"],
    );
    Ok(())
}

/// `git push` by hand: `hard-eng push --root site` with `HEAD` for the branch `feature`.
fn push_of_site(project: &Project) -> Result<Output, Box<dyn Error>> {
    let line = format!("HEAD {} refs/heads/feature {NONE}\n", project.head()?);
    project.push_with(
        &["push", "--root", "site", "origin", "../origin.git"],
        &line,
    )
}

#[test]
fn a_secret_of_a_branch_that_changes_no_file_in_the_end_is_refused() -> Fine {
    let mut project = plain("push-no-net-change")?;
    project.compiled_rules()?;
    project.publish_main()?;
    has(&project.push("feature")?, true, &["no file changed"]);
    project.commit("src/key.py", PLANTED)?;
    fs::remove_file(project.root.join("src/key.py"))?;
    project.commit_all("remove the key")?;
    has(&project.push("feature")?, false, &["src/key.py:1"]);
    Ok(())
}

#[test]
fn a_secret_outside_the_project_folder_is_refused() -> Fine {
    let mut project = plain("push-outside-the-folder")?;
    write(
        &project.root,
        "site/app.py",
        "def price() -> int:\n    return 1\n\n\nprice()\n",
    )?;
    project.commit_all("site")?;
    project.compiled_rules()?;
    let base = project.publish_main()?;
    project.commit("other/key.txt", PLANTED)?;
    has(&push_of_site(&project)?, false, &["other/key.txt:1"]);

    let words = ["check", "--base", &base, "--root", "site"];
    let check = |project: &Project| -> Fine {
        let mut command = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        has(&command.args(words).output()?, true, &[]);
        Ok(())
    };
    project.commit(
        "site/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    check(&project)?;
    has(&push_of_site(&project)?, false, &["other/key.txt:1"]);

    git(&project.root, &["reset", "-q", "--soft", &base])?;
    project.commit_all("one commit")?;
    check(&project)?;
    has(&push_of_site(&project)?, false, &["other/key.txt:1"]);

    git(&project.root, &["checkout", "-q", &base, "--", "site"])?;
    fs::remove_file(project.root.join("other/key.txt"))?;
    project.commit_all("nothing is left")?;
    has(&push_of_site(&project)?, false, &["other/key.txt:1"]);
    Ok(())
}

#[test]
fn a_result_of_another_folder_does_not_count_for_the_project() -> Fine {
    let mut project = plain("push-another-folder")?;
    for folder in ["site", "shop"] {
        let file = format!("{folder}/app.py");
        write(&project.root, &file, "def price() -> int:\n    return 1\n")?;
    }
    project.commit_all("two projects")?;
    project.compiled_rules()?;
    let base = project.publish_main()?;
    let changed = "def price() -> int:\n    return 2\n";
    write(&project.root, "site/app.py", changed)?;
    write(&project.root, "shop/app.py", &format!("{changed}{PLANTED}"))?;
    project.commit_all("change")?;

    let run = |words: &[&str]| -> Result<Output, Box<dyn Error>> {
        let mut command = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        Ok(command.args(words).output()?)
    };
    let refused = |folder: &str, why: &str| -> Fine {
        let head = project.head()?;
        let line = format!("HEAD {head} refs/heads/feature {NONE}\n");
        let words = ["push", "--root", folder, "origin", "../origin.git"];
        has(&project.push_with(&words, &line)?, false, &["refused", why]);
        Ok(())
    };
    has(&run(&["check", "--base", &base])?, false, &["test.planted"]);
    let site = ["check", "--base", &base, "--root", "site"];
    has(&run(&site)?, true, &[]);
    refused(".", "failed: secrets")?;
    refused("shop", "secrets (no-record)")?;
    refused("shop", "do not count here. Run the commands in ")?;

    // The other way round: a finding of one folder is none of the other.
    let shop = ["check", "--base", &base, "--root", "shop"];
    has(&run(&shop)?, false, &["test.planted"]);
    has(&run(&site)?, true, &[]);
    refused("shop", "failed: secrets")?;
    has(&run(&["check", "--base", &base])?, false, &["test.planted"]);
    refused(".", "failed: secrets")
}

/// What `dart` says to `test`: one test passed, and it reached the first line of the app.
const DART: &str = r#"if [ "$2" = analyze ]; then
  echo '{"version":1,"diagnostics":[]}'
  exit 0
fi
for word in "$@"; do
  case "$word" in
    --file-reporter=json:*) cat > "${word#*json:}" << 'END'
{"protocolVersion":"0.1.2","runnerVersion":"1.34.0","pid":1,"type":"start","time":0}
{"suite":{"id":0,"platform":"vm","path":"test/main_test.dart"},"type":"suite","time":0}
{"count":1,"time":1,"type":"allSuites"}
{"group":{"id":1,"suiteID":0,"parentID":null,"name":"","testCount":1,"line":null,"column":null,"url":null},"type":"group","time":1}
{"test":{"id":2,"name":"adds","suiteID":0,"groupIDs":[1],"line":1,"column":1,"url":null},"type":"testStart","time":1}
{"testID":2,"result":"success","skipped":false,"hidden":false,"retried":false,"type":"testDone","time":2}
{"success":true,"type":"done","time":3}
END
    ;;
    --coverage-path=*) printf 'SF:lib/main.dart\nDA:1,1\nend_of_record\n' > "${word#*=}" ;;
  esac
done
"#;

#[test]
fn a_dart_app_is_judged_by_its_stored_results_and_its_history() -> Fine {
    let mut project = plain("push-dart")?;
    write(&project.root, "pubspec.yaml", "name: app\n")?;
    write(&project.root, "lib/main.dart", "int one() => 1;\n")?;
    write(&project.root, "test/main_test.dart", "void main() {}\n")?;
    write(&project.root, ".gitignore", ".dart_tool/\n")?;
    write(
        &project.root,
        ".dart_tool/package_config.json",
        r#"{"configVersion":2,"packages":[{"name":"app","rootUri":"../","packageUri":"lib/"}]}"#,
    )?;
    project.commit_all("app")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let sdk = project.root.with_file_name("sdk");
    write(&sdk, "version", "3.14.1")?;
    dart_sdk::dart(&sdk.join("bin/dart"), DART)?;
    let path = format!(
        "{}:{}",
        hard_eng::git::path_text(&sdk.join("bin"))?,
        program_on_path()?
    );
    has(&project.install()?, true, &[]);
    let judged = |project: &Project, command: &str| -> Fine {
        let env = [("PATH", path.as_str())];
        has(&project.run_with_env(command, &env)?, true, &[]);
        Ok(())
    };
    project.commit("lib/main.dart", "int one() => 2;\n")?;
    judged(&project, "check")?;
    let dry = ["push", "--dry-run", "origin", "feature"];
    let open = ["dart-test (no-record)", "hard-eng verify --base"];
    has(&project.git_push(&dry, &path)?, false, &open);
    judged(&project, "verify")?;
    has(&project.git_push(&dry, &path)?, true, &["feature: pass"]);

    project.commit("key.txt", PLANTED)?;
    fs::remove_file(project.root.join("key.txt"))?;
    project.commit_all("remove the key")?;
    let env = [("PATH", path.as_str())];
    has(&project.run_with_env("check", &env)?, false, &["key.txt:1"]);
    let one = ["1 failed: secrets"];
    has(&project.run_with_env("verify", &env)?, false, &one);
    has(&project.git_push(&dry, &path)?, false, &one);
    Ok(())
}

#[test]
fn a_merge_of_the_default_branch_adds_none_of_its_lines() -> Fine {
    let mut project = plain("push-merged-main")?;
    project.compiled_rules()?;
    project.publish_main()?;
    project.commit("README.md", "# Shop\n\nOne.\n")?;
    git(&project.root, &["switch", "-q", "main"])?;
    project.commit("src/old.py", PLANTED)?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    git(&project.root, &["switch", "-q", "feature"])?;
    git(&project.root, &["merge", "-q", "--no-edit", "main"])?;
    has(&project.push("proto/x")?, true, &[]);

    // Each branch merges the other one, so two commits are the nearest shared ones.
    git(&project.root, &["switch", "-q", "-c", "left", "main"])?;
    project.commit("docs/left.md", "Left.\n")?;
    git(&project.root, &["switch", "-q", "-c", "right", "main"])?;
    project.commit("docs/right.md", "Right.\n")?;
    git(&project.root, &["switch", "-q", "main"])?;
    git(
        &project.root,
        &["merge", "-q", "--no-ff", "--no-edit", "left"],
    )?;
    git(
        &project.root,
        &["merge", "-q", "--no-ff", "--no-edit", "right"],
    )?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    git(&project.root, &["switch", "-q", "left"])?;
    git(
        &project.root,
        &["merge", "-q", "--no-ff", "--no-edit", "right"],
    )?;
    git(&project.root, &["branch", "-q", "-f", "main", "main~1"])?;
    project.commit("docs/more.md", "More.\n")?;
    has(&project.push("left")?, true, &["only documents changed"]);
    Ok(())
}

#[test]
fn a_checkout_without_the_shared_commit_is_told_to_fetch_it() -> Fine {
    let mut project = plain("push-shallow")?;
    project.publish_main()?;
    project.commit("README.md", "# Shop\n\nOne.\n")?;
    project.commit("README.md", "# Shop\n\nTwo.\n")?;
    git(&project.root, &["push", "-q", "origin", "feature"])?;
    git(&project.root, &["switch", "-q", "main"])?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 3\n\n\nprice()\n",
    )?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    let root = project.root.with_file_name("shallow");
    let url = format!(
        "file://{}",
        hard_eng::git::path_text(&project.root.with_file_name("origin.git"))?
    );
    let to = hard_eng::git::path_text(&root)?;
    let clone = [
        "clone",
        "-q",
        "--depth",
        "1",
        "--no-single-branch",
        &url,
        to,
    ];
    git(&project.root, &clone)?;
    git(&root, &["switch", "-q", "feature"])?;
    let shallow = Project(Repo {
        root,
        records: project.records.clone(),
        xdg: project.xdg.clone(),
        base: project.base.clone(),
    });
    has(&shallow.push("feature")?, false, &["git fetch --unshallow"]);
    Ok(())
}

#[test]
fn a_result_for_another_commit_of_the_same_base_counts() -> Fine {
    let mut project = plain("push-same-base")?;
    project.compiled_rules()?;
    project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "ahead", "main"])?;
    project.0.base = project.commit("README.md", "# Shop\n\nAhead.\n")?;
    git(&project.root, &["switch", "-q", "feature"])?;
    project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    project.passed("check")?;
    has(&project.push("feature")?, true, &["stored pass"]);
    Ok(())
}

#[test]
fn a_secret_that_another_text_of_the_same_line_replaces_is_refused() -> Fine {
    let mut project = plain("push-replaced-secret")?;
    project.compiled_rules()?;
    project.publish_main()?;
    project.commit("src/key.py", PLANTED)?;
    project.commit("src/key.py", "token = input()\nprint(token)\n")?;
    has(&project.run("check")?, false, &["src/key.py:1"]);
    has(&project.push("feature")?, false, &["1 failed: secrets"]);
    Ok(())
}

#[test]
fn a_change_that_no_test_can_reach_passes_with_its_stored_results() -> Fine {
    let (mut project, _) = workspace("push-no-test-run")?;
    fs::remove_file(project.root.join("packages/consumer/src/summary.test.ts"))?;
    project.0.base = project.commit_all("no test")?;
    git(&project.root, &["push", "-q", "origin", "feature:main"])?;
    write(
        &project.root,
        "packages/consumer/src/note.ts",
        "export type Note = string;\n",
    )?;
    project.commit_all("a type")?;
    project.passed("check")?;
    project.passed("verify")?;
    let records = project.records(&["changed-lines-covered"])?;
    assert_eq!(
        records["changed-lines-covered"].result,
        Outcome::Success,
        "{records:?}"
    );
    has(&project.push("feature")?, true, &["stored pass"]);
    Ok(())
}

#[test]
fn a_commit_for_two_branches_is_judged_one_time_and_each_name_by_its_rules() -> Fine {
    let mut project = plain("push-two-names")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let head = project.commit(
        "src/app.py",
        "def price() -> int:\n    return 2\n\n\nprice()\n",
    )?;
    let line = |name: &str| format!("HEAD {head} refs/heads/{name} {NONE}\n");
    let both = format!("{}{}", line("proto/a"), line("feature"));
    has(&project.push_lines(&both)?, false, &["feature: refused"]);
    let both = format!("{}{}", line("proto/a"), line("proto/b"));
    let same = "proto/b: pass, the same commit as proto/a";
    has(&project.push_lines(&both)?, true, &[same]);
    Ok(())
}

#[test]
fn a_branch_without_the_project_folder_is_refused_with_the_step() -> Fine {
    let mut project = plain("push-no-folder")?;
    project.publish_main()?;
    let told = ["project folder site", "Next step"];
    has(&push_of_site(&project)?, false, &told);
    Ok(())
}

const MARK: &str = "# hard-eng pre-push";

fn program_on_path() -> Result<String, Box<dyn Error>> {
    let program = Path::new(env!("CARGO_BIN_EXE_hard-eng"));
    let folder = program.parent().ok_or("the program has no folder")?;
    let old = std::env::var_os("PATH").unwrap_or_default();
    let all = std::iter::once(folder.to_owned()).chain(std::env::split_paths(&old));
    let joined = std::env::join_paths(all)?;
    Ok(hard_eng::git::path_text(Path::new(&joined))?.to_owned())
}

impl Project {
    fn install(&self) -> Result<Output, Box<dyn Error>> {
        let program = env!("CARGO_BIN_EXE_hard-eng");
        Ok(self.command(program)?.arg("install").output()?)
    }

    fn check_in_the_shell_that_pushes(&self, command: &str) -> Fine {
        let path = program_on_path()?;
        has(&self.run_with_env(command, &[("PATH", &path)])?, true, &[]);
        Ok(())
    }

    /// A real `git push` of `HEAD`, which runs the installed hook.
    fn git_push(&self, words: &[&str], path: &str) -> Result<Output, Box<dyn Error>> {
        let mut command = hard_eng::work::tool_command(Path::new("git"), &self.root);
        command
            .args(words)
            .env("PATH", path)
            .env("XDG_DATA_HOME", &self.xdg)
            .env(SCANNERS.0, SCANNERS.1)
            // A machine in the cloud gives the name of the person this way, to each command.
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "user.name")
            .env("GIT_CONFIG_VALUE_0", "A Person")
            .env("GIT_CONFIG_KEY_1", "commit.gpgsign")
            .env("GIT_CONFIG_VALUE_1", "true")
            .env_remove("CI")
            .env_remove("GIT_EXEC_PATH");
        Ok(command.output()?)
    }

    fn remote_branch(&self, branch: &str) -> Result<String, Box<dyn Error>> {
        let bare = self.root.with_file_name("origin.git");
        git(
            &bare,
            &[
                "for-each-ref",
                "--format=%(objectname)",
                &format!("refs/heads/{branch}"),
            ],
        )
    }

    fn read(&self, file: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.root.join(file))?)
    }

    fn hook(&self, file: &str, content: &str) -> Fine {
        write(&self.root, file, content)?;
        let path = self.root.join(file);
        Ok(fs::set_permissions(
            path,
            fs::Permissions::from_mode(0o755),
        )?)
    }

    fn hooks_path(&self, folder: &str) -> Fine {
        git(&self.root, &["config", "core.hooksPath", folder])?;
        Ok(())
    }
    /// What husky writes: a folder that Git ignores, whose script adds the packages to `PATH`.
    fn husky(&self) -> Result<&'static str, Box<dyn Error>> {
        self.hooks_path(".husky/_")?;
        write(&self.root, ".husky/_/.gitignore", "*\n")?;
        let runner = "s=$(dirname \"$(dirname \"$0\")\")/$(basename \"$0\")\n[ -f \"$s\" ] || exit 0\nexport PATH=\"node_modules/.bin:$PATH\"\nsh -e \"$s\" \"$@\"\n";
        write(&self.root, ".husky/_/h", runner)?;
        let stub = "#!/usr/bin/env sh\n. \"$(dirname \"$0\")/h\"\n";
        self.hook(".husky/_/pre-push", stub)?;
        Ok(stub)
    }
}

fn is_executable(path: &Path) -> Result<bool, Box<dyn Error>> {
    Ok(fs::metadata(path)?.permissions().mode() & 0o111 != 0)
}

fn marked_line(text: &str) -> Result<&str, Box<dyn Error>> {
    let mut marked = text.lines().filter(|line| line.contains(MARK));
    let line = marked.next().ok_or("no marked line")?;
    assert_eq!(marked.next(), None, "{text}");
    assert!(line.contains("\"$hard_eng\" push"), "{line}");
    Ok(line)
}

#[test]
fn the_installed_hook_judges_a_real_push_and_starts_no_test() -> Fine {
    let (project, _) = workspace("push-real")?;
    has(&project.install()?, true, &[".git/hooks/pre-push"]);
    let hook = project.root.join(".git/hooks/pre-push");
    assert!(is_executable(&hook)?);
    project.commit_all("set up")?;
    let marker = change_with_a_marking_test(&project)?;
    let path = program_on_path()?;

    let refused = project.git_push(&["push", "origin", "feature"], &path)?;
    has(&refused, false, &["hard-eng push: feature: refused"]);
    assert_eq!(project.remote_branch("feature")?, "");

    project.check_in_the_shell_that_pushes("check")?;
    project.check_in_the_shell_that_pushes("verify")?;
    fs::remove_file(&marker)?;
    let words = ["-c", "push.followTags=false", "push", "origin", "feature"];
    has(
        &project.git_push(&words, &path)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    assert_eq!(project.remote_branch("feature")?, project.head()?);
    assert!(!marker.exists(), "a test started");

    let pushed = project.head()?;
    project.append("packages/shared/src/list.ts", "\n")?;
    project.commit_all("one more byte")?;
    has(
        &project.git_push(&["push", "origin", "feature"], &path)?,
        false,
        &["hard-eng push: feature: refused"],
    );
    assert_eq!(project.remote_branch("feature")?, pushed);
    Ok(())
}

#[test]
fn a_push_without_the_program_is_stopped_with_a_line() -> Fine {
    let mut project = plain("push-no-program")?;
    project.publish_main()?;
    has(&project.install()?, true, &[]);
    project.commit_all("set up")?;
    let path = std::env::var("PATH")?;

    let out = project.git_push(&["push", "origin", "feature"], &path)?;
    has(&out, false, &["hard-eng is not on PATH"]);
    assert_eq!(project.remote_branch("feature")?, "");
    Ok(())
}

#[test]
fn install_writes_a_hook_where_none_is_and_a_second_run_changes_nothing() -> Fine {
    let project = plain("push-install-new")?;
    has(&project.install()?, true, &[".git/hooks/pre-push"]);
    let written = project.read(".git/hooks/pre-push")?;
    assert!(written.starts_with("#!/bin/sh\n"), "{written}");
    marked_line(&written)?;
    assert!(is_executable(&project.root.join(".git/hooks/pre-push"))?);

    let again = project.install()?;
    assert_eq!(said(&again).trim(), "hard-eng install: unchanged");
    assert_eq!(project.read(".git/hooks/pre-push")?, written);
    Ok(())
}

#[test]
fn an_own_untracked_hook_is_refused_with_the_line_and_accepted_with_it() -> Fine {
    let project = plain("push-install-own")?;
    let own = "#!/bin/sh\necho mine\n";
    project.hook(".git/hooks/pre-push", own)?;
    let out = project.install()?;
    has(&out, false, &[".git/hooks/pre-push", MARK]);
    assert_eq!(project.read(".git/hooks/pre-push")?, own);
    assert!(!project.root.join("AGENTS.md").exists());

    let told = said(&out);
    let line = told.lines().find(|line| line.contains(MARK));
    let line = line.ok_or("no line to add")?.trim();
    let added = format!("#!/bin/sh\n{line}\necho mine\n");
    project.hook(".git/hooks/pre-push", &added)?;
    has(&project.install()?, true, &["AGENTS.md"]);
    assert_eq!(project.read(".git/hooks/pre-push")?, added);
    Ok(())
}

#[test]
fn a_tracked_hook_gets_one_line_and_still_reads_its_refs() -> Fine {
    let mut project = plain("push-install-tracked")?;
    project.hooks_path(".githooks")?;
    let own = "#!/bin/sh\nset -eu\ncat > \"$(git rev-parse --git-dir)/refs-seen\"\n";
    project.hook(".githooks/pre-push", own)?;
    project.commit_all("own hook")?;
    project.publish_main()?;
    project.compiled_rules()?;

    let out = project.install()?;
    has(&out, true, &[".githooks/pre-push", "Commit"]);
    let written = project.read(".githooks/pre-push")?;
    let line = marked_line(&written)?;
    assert_eq!(
        written,
        format!(
            "#!/bin/sh\n{line}\n{}",
            own.trim_start_matches("#!/bin/sh\n")
        )
    );
    assert_eq!(
        said(&project.install()?).trim(),
        "hard-eng install: unchanged"
    );

    project.commit_all("set up")?;
    let path = program_on_path()?;
    project.check_in_the_shell_that_pushes("check")?;
    has(
        &project.git_push(&["push", "origin", "feature"], &path)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    let seen = project.read(".git/refs-seen")?;
    assert!(seen.contains("refs/heads/feature"), "{seen}");
    Ok(())
}

#[test]
fn a_hook_that_git_skips_or_that_is_no_shell_script_is_refused() -> Fine {
    for (name, content, mode, told) in [
        (
            "push-install-mode",
            "#!/bin/sh\nexit 0\n",
            0o644,
            "chmod +x",
        ),
        (
            "push-install-python",
            "#!/usr/bin/env python3\n",
            0o755,
            "shell",
        ),
    ] {
        let project = plain(name)?;
        project.hooks_path(".githooks")?;
        project.hook(".githooks/pre-push", content)?;
        let path = project.root.join(".githooks/pre-push");
        fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
        project.commit_all("own hook")?;
        has(&project.install()?, false, &[".githooks/pre-push", told]);
        assert_eq!(project.read(".githooks/pre-push")?, content);
    }
    Ok(())
}

#[test]
fn a_hooks_folder_that_git_ignores_is_told() -> Fine {
    let project = plain("push-install-ignored")?;
    project.hooks_path(".local-hooks")?;
    project.commit(".gitignore", ".local-hooks/\n")?;
    let out = project.install()?;
    has(&out, true, &["Git ignores", ".local-hooks/pre-push"]);
    marked_line(&project.read(".local-hooks/pre-push")?)?;
    assert!(!project.root.join(".git/hooks/pre-push").exists());
    Ok(())
}

#[test]
fn a_project_folder_that_git_ignores_gets_no_hook() -> Fine {
    let project = plain("push-install-ignored-project")?;
    project.commit(".gitignore", "site/\n")?;
    write(
        &project.root,
        "site/app.py",
        "def price() -> int:\n    return 1\n\n\nprice()\n",
    )?;
    let program = env!("CARGO_BIN_EXE_hard-eng");
    let words = ["install", "--root", "site"];
    let out = project.command(program)?.args(words).output()?;
    has(&out, true, &[]);
    assert!(!project.root.join(".git/hooks/pre-push").exists());
    Ok(())
}

#[test]
fn install_never_writes_the_hook_through_a_link() -> Fine {
    let linked_file = plain("push-install-link")?;
    linked_file.hooks_path(".githooks")?;
    write(&linked_file.root, "../elsewhere", "#!/bin/sh\n")?;
    fs::create_dir_all(linked_file.root.join(".githooks"))?;
    symlink(
        linked_file.root.with_file_name("elsewhere"),
        linked_file.root.join(".githooks/pre-push"),
    )?;
    let linked_folder = plain("push-install-linked-folder")?;
    linked_folder.hooks_path(".githooks")?;
    fs::create_dir_all(linked_folder.root.with_file_name("elsewhere"))?;
    symlink(
        linked_folder.root.with_file_name("elsewhere"),
        linked_folder.root.join(".githooks"),
    )?;
    for project in [&linked_file, &linked_folder] {
        has(
            &project.install()?,
            false,
            &["is a symbolic link. Install never writes through a link"],
        );
        assert!(!project.root.join("AGENTS.md").exists());
    }
    assert_eq!(linked_file.read("../elsewhere")?, "#!/bin/sh\n");
    let elsewhere = linked_folder.root.with_file_name("elsewhere");
    assert_eq!(fs::read_dir(elsewhere)?.count(), 0);
    Ok(())
}

#[test]
fn a_hooks_folder_outside_the_repository_is_not_written() -> Fine {
    let project = plain("push-install-outside")?;
    let shared = project.root.with_file_name("shared-hooks");
    fs::create_dir_all(&shared)?;
    project.hooks_path(hard_eng::git::path_text(&shared)?)?;
    has(
        &project.install()?,
        false,
        &[
            "outside the repository",
            "git config core.hooksPath .githooks",
        ],
    );
    assert_eq!(fs::read_dir(shared)?.count(), 0);
    assert!(!project.root.join("AGENTS.md").exists());
    Ok(())
}

#[test]
fn a_hook_outside_the_repository_that_holds_the_line_is_judged_like_each_other() -> Fine {
    let project = plain("push-install-outside-held")?;
    let shared = project.root.with_file_name("shared-hooks");
    fs::create_dir_all(&shared)?;
    project.hooks_path(hard_eng::git::path_text(&shared)?)?;
    let told = said(&project.install()?);
    let line = marked_line(&told)?;
    let file = shared.join("pre-push");
    for (text, mode, reason) in [
        (format!("#!/bin/sh\n{line}\n"), 0o644, "chmod +x"),
        (
            format!("#!/bin/sh\nexit 0\n{line}\n"),
            0o755,
            "below other commands",
        ),
        (
            format!("#!/usr/bin/env python3\n{line}\n"),
            0o755,
            "not a POSIX shell script",
        ),
    ] {
        fs::write(&file, &text)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(mode))?;
        has(&project.install()?, false, &["shared-hooks", reason]);
        assert_eq!(fs::read_to_string(&file)?, text);
        assert!(!project.root.join("AGENTS.md").exists());
    }
    fs::write(&file, format!("#!/bin/sh\nset -e\n{line}\n"))?;
    has(&project.install()?, true, &["AGENTS.md"]);
    Ok(())
}

#[test]
fn only_a_plain_setting_may_stand_above_the_line() -> Fine {
    let project = plain("push-install-above")?;
    has(&project.install()?, true, &[]);
    let written = project.read(".git/hooks/pre-push")?;
    let line = marked_line(&written)?;
    let install = |above: &str| -> Result<String, Box<dyn Error>> {
        let text = format!("#!/bin/sh\n{above}\n{line}\n");
        project.hook(".git/hooks/pre-push", &text)?;
        Ok(said(&project.install()?))
    };
    for above in [
        "export REFS=\"$(cat)\"",
        "export REFS=`cat`",
        "set -e; exit 0",
        "set +e; exit 0",
        "set -n",
        "set -en",
        "set -o noexec",
        "set -eon pipefail",
        "set -oo errexit",
        "set -- one two",
        "set one",
        "PATH=/x exec cat",
        "PATH=/x \"cat\"",
        "export A=1 && exit 0",
        "export A=1 | cat",
        "export A=\"",
        "export A=1 \\",
        "export A=1 < /dev/stdin",
        "exporting",
    ] {
        let told = install(above)?;
        assert!(told.contains("below other commands"), "{above}: {told}");
    }
    for above in [
        "set -eu",
        "set -euo pipefail",
        "set -Eeuo pipefail",
        "set -eou pipefail",
        "set +x -o errexit",
        "PATH=\"$HOME/my bin:$PATH\"",
        "PATH=/x:$PATH",
        "export PATH=\"/x:$PATH\" LC_ALL=C",
        "export LC_ALL",
        "# exit 0; cat",
        "",
    ] {
        assert_eq!(
            install(above)?.trim(),
            "hard-eng install: unchanged",
            "{above}"
        );
    }
    Ok(())
}

#[test]
fn a_husky_project_gets_the_line_in_the_file_that_husky_runs() -> Fine {
    let mut project = plain("push-install-husky")?;
    let stub = project.husky()?;
    project.publish_main()?;
    project.compiled_rules()?;

    has(&project.install()?, true, &[".husky/pre-push"]);
    marked_line(&project.read(".husky/pre-push")?)?;
    assert_eq!(project.read(".husky/_/pre-push")?, stub);
    project.commit_all("set up")?;
    let path = program_on_path()?;
    project.check_in_the_shell_that_pushes("check")?;
    has(
        &project.git_push(&["push", "origin", "feature"], &path)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    Ok(())
}

#[test]
fn the_path_that_husky_adds_changes_no_stored_result() -> Fine {
    let (project, _) = workspace("push-husky-path")?;
    project.husky()?;
    has(&project.install()?, true, &[".husky/pre-push"]);
    project.append(
        "packages/shared/src/list.ts",
        "\nexport type Count = number;\n",
    )?;
    project.commit_all("set up")?;
    project.check_in_the_shell_that_pushes("check")?;
    project.check_in_the_shell_that_pushes("verify")?;
    let path = program_on_path()?;
    let out = project.git_push(&["push", "origin", "feature"], &path)?;
    has(&out, true, &["hard-eng push: feature: pass"]);
    Ok(())
}

#[test]
fn a_project_below_the_top_is_named_in_its_line_and_judged_from_a_worktree() -> Fine {
    let mut project = plain("push-install-below")?;
    project.publish_main()?;
    project.compiled_rules()?;
    write(&project.root, "site/readme.txt", "the site\n")?;
    let program = env!("CARGO_BIN_EXE_hard-eng");
    let out = project
        .command(program)?
        .args(["install", "--root", "site"])
        .output()?;
    has(&out, true, &[".git/hooks/pre-push"]);
    let line = project.read(".git/hooks/pre-push")?;
    assert!(marked_line(&line)?.contains("--root site"), "{line}");

    project.commit_all("set up")?;
    git(&project.root, &["switch", "-q", "main"])?;
    git(
        &project.root,
        &["worktree", "add", "-q", "../other", "feature"],
    )?;
    let other = Project(Repo {
        root: project.root.with_file_name("other"),
        records: project.records.clone(),
        xdg: project.xdg.clone(),
        base: project.base.clone(),
    });
    let path = program_on_path()?;
    has(
        &other.git_push(&["push", "origin", "feature"], &path)?,
        false,
        &["hard-eng check --base", "--root site"],
    );
    let words = ["check", "--base", &project.base, "--root", "site"];
    let out = other
        .command(program)?
        .args(words)
        .env("PATH", &path)
        .output()?;
    has(&out, true, &[]);
    has(
        &other.git_push(&["push", "origin", "feature"], &path)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    Ok(())
}

#[test]
fn a_line_that_other_commands_run_before_is_not_taken_for_a_hook() -> Fine {
    let project = plain("push-install-below-commands")?;
    has(&project.install()?, true, &[]);
    let written = project.read(".git/hooks/pre-push")?;
    let line = marked_line(&written)?;

    let early = format!("#!/bin/sh\nset -eu\nexport LC_ALL=C\n{line}\ncat\n");
    project.hook(".git/hooks/pre-push", &early)?;
    assert_eq!(
        said(&project.install()?).trim(),
        "hard-eng install: unchanged"
    );

    let late = format!("#!/bin/sh\ncat > refs\n{line}\n");
    project.hook(".git/hooks/pre-push", &late)?;
    has(
        &project.install()?,
        false,
        &["below other commands", "second line"],
    );
    assert_eq!(project.read(".git/hooks/pre-push")?, late);

    let older = format!("#!/bin/sh\ncat > refs\nhard_eng=older {MARK}\n");
    project.hook(".git/hooks/pre-push", &older)?;
    has(&project.install()?, false, &["below other commands"]);
    assert_eq!(project.read(".git/hooks/pre-push")?, older);
    Ok(())
}

#[test]
fn an_older_line_of_hard_eng_is_replaced_and_the_rest_stays() -> Fine {
    let project = plain("push-install-older")?;
    let older = format!("#!/bin/sh\nhard_eng=older {MARK}\necho mine\n");
    project.hook(".git/hooks/pre-push", &older)?;
    has(&project.install()?, true, &[".git/hooks/pre-push"]);
    let written = project.read(".git/hooks/pre-push")?;
    let line = marked_line(&written)?;
    assert_eq!(written, format!("#!/bin/sh\n{line}\necho mine\n"));
    Ok(())
}

const REFS_SEEN: &str = "#!/bin/sh\ncat > \"$(git rev-parse --git-common-dir)/refs-seen\"\n";

fn text_of(path: &Path) -> Result<&str, Box<dyn Error>> {
    Ok(hard_eng::git::path_text(path)?)
}

/// A plain project whose tracked hook in `.githooks` notes the refs, with a linked parent folder.
fn hooked(name: &str) -> Result<(Project, PathBuf), Box<dyn Error>> {
    let mut project = plain(name)?;
    project.hook(".githooks/pre-push", REFS_SEEN)?;
    project.commit_all("own hook")?;
    project.publish_main()?;
    project.compiled_rules()?;
    let top = project.root.parent().ok_or("no parent")?.to_owned();
    symlink(&top, top.join("linked"))?;
    let linked = top.join("linked").join("work");
    Ok((project, linked))
}

/// Install from `root` writes its line into `file`, and a push then runs the hook of the project.
fn installs_and_runs(project: &Project, root: &str, file: &str) -> Fine {
    let program = env!("CARGO_BIN_EXE_hard-eng");
    let out = project
        .command(program)?
        .args(["install", "--root", root])
        .output()?;
    has(&out, true, &[file]);
    let written = project.read(file)?;
    marked_line(&written)?;
    assert!(written.contains("refs-seen"), "{written}");
    project.commit_all("set up")?;
    project.check_in_the_shell_that_pushes("check")?;
    let path = program_on_path()?;
    has(
        &project.git_push(&["push", "origin", "feature"], &path)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    let seen = project.read(".git/refs-seen")?;
    assert!(seen.contains("refs/heads/feature"), "{seen}");
    Ok(())
}

#[test]
fn a_root_behind_a_link_keeps_the_hook_that_an_absolute_hooks_path_names() -> Fine {
    let (project, linked) = hooked("push-root-linked")?;
    project.hooks_path(text_of(&project.root.join(".githooks"))?)?;
    installs_and_runs(&project, text_of(&linked)?, ".githooks/pre-push")
}

#[test]
fn an_absolute_hooks_path_behind_a_link_keeps_the_hook_of_the_project() -> Fine {
    let (project, linked) = hooked("push-hooks-linked")?;
    project.hooks_path(text_of(&linked.join(".githooks"))?)?;
    installs_and_runs(&project, text_of(&project.root)?, ".githooks/pre-push")
}

#[test]
fn a_relative_root_keeps_the_hook_that_an_absolute_hooks_path_names() -> Fine {
    for (name, root) in [("push-root-dot", "."), ("push-root-around", "../work")] {
        let (project, linked) = hooked(name)?;
        project.hooks_path(text_of(&linked.join(".githooks"))?)?;
        installs_and_runs(&project, root, ".githooks/pre-push")?;
    }
    Ok(())
}

#[test]
fn a_husky_folder_spelled_with_a_dot_keeps_the_hook_of_the_project() -> Fine {
    let mut project = plain("push-husky-dot")?;
    project.husky()?;
    project.hooks_path(".husky/_/.")?;
    write(&project.root, ".husky/pre-push", REFS_SEEN)?;
    project.commit_all("own hook")?;
    project.publish_main()?;
    project.compiled_rules()?;
    installs_and_runs(&project, ".", ".husky/pre-push")
}

#[test]
fn a_relative_hooks_path_in_a_checkout_behind_a_link_is_inside_it() -> Fine {
    let (project, _) = hooked("push-worktree-linked")?;
    let top = project.root.parent().ok_or("no parent")?.to_owned();
    fs::create_dir(top.join("real-tmp"))?;
    symlink(top.join("real-tmp"), top.join("tmp"))?;
    let candidate = top.join("tmp").join("candidate");
    let add = ["worktree", "add", "-q", "--detach", text_of(&candidate)?];
    git(&project.root, &add)?;
    let program = env!("CARGO_BIN_EXE_hard-eng");
    for (folder, file) in [
        (".githooks", ".githooks/pre-push"),
        (".husky/_", ".husky/pre-push"),
    ] {
        project.hooks_path(folder)?;
        let words = ["install", "--root", text_of(&candidate)?];
        let out = project.command(program)?.args(words).output()?;
        has(&out, true, &[file]);
        marked_line(&fs::read_to_string(candidate.join(file))?)?;
    }
    Ok(())
}

#[test]
fn a_hooks_path_outside_the_repository_is_named_with_the_place_that_sets_it() -> Fine {
    let project = plain("push-outside-named")?;
    let shared = project.root.with_file_name("shared-hooks");
    fs::create_dir_all(&shared)?;
    project.hooks_path(text_of(&shared)?)?;
    has(
        &project.install()?,
        false,
        &[text_of(&shared)?, "set in .git/config"],
    );
    git(&project.root, &["config", "--unset", "core.hooksPath"])?;
    let global = project.root.with_file_name("global-gitconfig");
    fs::write(
        &global,
        format!("[core]\n\thooksPath = {}\n", text_of(&shared)?),
    )?;
    let program = env!("CARGO_BIN_EXE_hard-eng");
    let out = project
        .command(program)?
        .arg("install")
        .env("GIT_CONFIG_GLOBAL", &global)
        .output()?;
    let named = format!("set in {}", text_of(&global)?);
    has(&out, false, &[text_of(&shared)?, &named]);
    assert_eq!(fs::read_dir(shared)?.count(), 0);
    Ok(())
}

#[test]
fn a_tracked_husky_folder_with_no_pre_push_gets_one_and_stays() -> Fine {
    let project = plain("push-husky-tracked-folder")?;
    project.hooks_path(".husky")?;
    project.hook(".husky/pre-commit", "#!/bin/sh\nexit 0\n")?;
    project.commit_all("own hook")?;
    has(&project.install()?, true, &[".husky/pre-push", "Commit"]);
    marked_line(&project.read(".husky/pre-push")?)?;
    assert!(is_executable(&project.root.join(".husky/pre-push"))?);
    assert_eq!(
        said(&project.install()?).trim(),
        "hard-eng install: unchanged"
    );
    Ok(())
}

#[test]
fn a_linked_way_into_husky_under_another_name_is_refused_and_never_dropped() -> Fine {
    let project = plain("push-husky-other-name")?;
    let stub = project.husky()?;
    let link = project.root.with_file_name("hooks-link");
    symlink(project.root.join(".husky/_"), &link)?;
    project.hooks_path(text_of(&link)?)?;
    has(
        &project.install()?,
        false,
        &[
            "hooks-link",
            "set in .git/config",
            "install writes nothing there",
        ],
    );
    assert_eq!(project.read(".husky/_/pre-push")?, stub);
    assert!(!project.root.join("AGENTS.md").exists());
    Ok(())
}

/// A source change with its stored results, and `dev.log` as a file that Git ignores.
fn judged_change(name: &str) -> Result<Project, Box<dyn Error>> {
    let (project, _) = workspace(name)?;
    project.append(".gitignore", "\ndev.log\n")?;
    change_with_a_marking_test(&project)?;
    project.passed("check")?;
    project.passed("verify")?;
    Ok(project)
}

#[test]
fn stored_results_count_after_ignored_changes_and_only_as_this_build_wrote_them() -> Fine {
    let project = judged_change("push-stored-anyway")?;
    write(&project.root, "dev.log", "a line of a dev server\n")?;
    fs::remove_dir_all(project.root.join("node_modules"))?;
    let line = format!("HEAD {} refs/heads/feature {NONE}\n", project.head()?);
    let mut command = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
    command
        .args(["push", "origin", "../origin.git"])
        .env("PATH", program_on_path()?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    stdin.write_all(line.as_bytes())?;
    drop(stdin);
    has(&child.wait_with_output()?, true, &["stored pass"]);
    let record = record_of(&project, "js-test")?;
    let written = fs::read_to_string(&record)?;
    fs::write(&record, format!("{written}\n"))?;
    has(&project.push("feature")?, false, &["js-test (not-counted)"]);
    fs::write(&record, &written)?;
    has(&project.push("feature")?, true, &[]);
    fs::remove_file(record.with_file_name(".js-test.build"))?;
    has(&project.push("feature")?, false, &["js-test (not-counted)"]);
    fs::write(&record, "{}")?;
    has(&project.push("feature")?, false, &["js-test (unreadable)"]);
    Ok(())
}

#[test]
fn a_push_through_a_git_alias_takes_the_stored_results() -> Fine {
    let (project, _) = workspace("push-alias")?;
    has(&project.install()?, true, &[]);
    project.commit_all("set up")?;
    change_with_a_marking_test(&project)?;
    project.check_in_the_shell_that_pushes("check")?;
    project.check_in_the_shell_that_pushes("verify")?;
    git(
        &project.root,
        &[
            "config",
            "alias.pub",
            "!git push origin HEAD:refs/heads/feature",
        ],
    )?;
    has(
        &project.git_push(&["pub"], &program_on_path()?)?,
        true,
        &["hard-eng push: feature: pass"],
    );
    Ok(())
}

#[test]
fn a_broken_package_file_that_is_test_data_stops_no_push() -> Fine {
    let (project, _) = workspace("push-broken-data")?;
    write(
        &project.root,
        "packages/shared/test-data/broken/package.json",
        "{ \"name\":\n",
    )?;
    change_with_a_marking_test(&project)?;
    project.passed("check")?;
    project.passed("verify")?;
    has(&project.push("feature")?, true, &["stored pass"]);
    Ok(())
}

/// The record of a job in the only tree of the records folder.
fn record_of(project: &Project, job: &str) -> Result<PathBuf, Box<dyn Error>> {
    let tree = ws::single_entry(&project.records)?.ok_or("no records")?;
    Ok(tree.join(format!("{job}.json")))
}

#[test]
fn a_run_whose_results_count_for_nothing_gives_the_push_none() -> Fine {
    let (project, _) = workspace("push-not-counted")?;
    write(
        &project.root,
        "packages/twin/package.json",
        &project.read("packages/shared/package.json")?,
    )?;
    change_with_a_marking_test(&project)?;
    for command in ["check", "verify"] {
        has(&project.run(command)?, false, &["no result counts"]);
    }
    has(&project.push("feature")?, false, &["(not-counted)"]);
    Ok(())
}

impl Project {
    /// What the hook answers to one event of a session of Claude Code.
    fn event(&self, name: &str) -> Result<String, Box<dyn Error>> {
        let input = serde_json::json!({
            "session_id": "later",
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.root,
            "permission_mode": "default",
            "hook_event_name": name,
            "source": "startup",
            "stop_hook_active": false,
            "last_assistant_message": "Done.",
            "background_tasks": [],
            "session_crons": [],
        });
        let out = self.push_with(&["hook"], &input.to_string())?;
        has(&out, true, &[]);
        Ok(said(&out))
    }

    fn base_of(&self, job: &str) -> Result<String, Box<dyn Error>> {
        let tree = git(&self.root, &["rev-parse", "HEAD^{tree}"])?;
        let file = self.records.join(tree).join(format!("{job}.json"));
        let record = hard_eng::record::Record::from_json(&fs::read_to_string(file)?)?;
        Ok(record.subject.base)
    }
}

const BODY: &str = "packages/shared/src/money.ts";

/// A branch with a commit from before the session and one of the session. Gives the commit at which the session started.
fn with_older_work(name: &str) -> Result<(Project, String), Box<dyn Error>> {
    let (project, _) = workspace(name)?;
    has(&project.install()?, true, &[]);
    project.compiled_rules()?;
    project.commit_all("set up")?;
    change_with_a_marking_test(&project)?;
    let start = project.head()?;
    project.event("SessionStart")?;
    project.edit(BODY, |money| {
        money.replace("return -value;", "return value * -1;")
    })?;
    project.commit_all("of the session")?;
    Ok((project, start))
}

#[test]
fn a_turn_end_that_judges_only_its_session_keeps_the_pass_of_the_whole_branch() -> Fine {
    let (mut project, start) = with_older_work("push-after-turn-end")?;
    let whole = project.base.clone();
    let path = program_on_path()?;
    let words = ["push", "origin", "feature"];
    project.check_in_the_shell_that_pushes("check")?;
    project.check_in_the_shell_that_pushes("verify")?;

    let told = project.event("Stop")?;
    assert!(told.contains("judged only what changed since"), "{told}");
    assert!(!told.contains("Still owed"), "{told}");
    assert_eq!(project.base_of("js-types")?, whole);
    let pushed = project.git_push(&words, &path)?;
    has(&pushed, true, &["hard-eng push: feature: pass"]);
    assert_eq!(project.remote_branch("feature")?, project.head()?);
    assert_eq!(project.event("Stop")?, "", "the same files");

    project.0.base = start;
    has(&project.run("verify")?, true, &["0 failed, 0 owed"]);
    Ok(())
}

#[test]
fn a_fault_at_a_turn_end_takes_the_pass_of_the_whole_branch_away() -> Fine {
    let (project, start) = with_older_work("push-after-fault")?;
    let path = program_on_path()?;
    let push = || project.git_push(&["push", "origin", "feature"], &path);
    project.check_in_the_shell_that_pushes("check")?;
    project.check_in_the_shell_that_pushes("verify")?;

    let types = project.root.join("node_modules/@types");
    let kept = project.root.with_file_name("kept");
    fs::rename(&types, &kept)?;
    let blocked = project.event("Stop")?;
    assert!(blocked.contains("\"decision\":\"block\""), "{blocked}");
    assert_eq!(project.base_of("js-types")?, start);
    has(
        &push()?,
        false,
        &["0 failed, 1 owed: js-types (other-base)"],
    );
    fs::rename(&kept, &types)?;
    let passed = project.event("Stop")?;
    assert!(!passed.contains("\"decision\""), "{passed}");
    has(
        &push()?,
        false,
        &["0 failed, 1 owed: js-types (other-base)"],
    );
    project.check_in_the_shell_that_pushes("check")?;

    project.append(BODY, "\nexport const   dirty = 1;\n")?;
    project.commit_all("a fault")?;
    assert!(project.event("Stop")?.contains("money.ts format"));
    has(&push()?, false, &["js-format (other-base)"]);
    has(&project.run("check")?, false, &["money.ts format"]);
    has(&push()?, false, &[" failed: js-format"]);
    assert_eq!(project.remote_branch("feature")?, "");
    Ok(())
}

/// `main` names `develop` as the base branch, and `develop` holds a key that `main` does not.
fn working_on_develop(name: &str, field: &str) -> Result<Project, Box<dyn Error>> {
    let mut project = plain(name)?;
    project.compiled_rules()?;
    let file = format!("{{\"schema_version\": 1{field}, \"deploy_units\": []}}\n");
    project.commit("hard-eng.json", &file)?;
    project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "develop", "main"])?;
    project.commit("src/key.py", PLANTED)?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    git(&project.root, &["switch", "-q", "-C", "feature"])?;
    Ok(project)
}

const ON_DEVELOP: &str = ", \"base_branch\": \"develop\"";

#[test]
fn a_task_is_judged_against_the_base_branch_of_the_default_branch() -> Fine {
    let project = working_on_develop("push-develop-task", ON_DEVELOP)?;
    project.commit("README.md", "# Shop\n\nMore.\n")?;
    has(&project.push("feature")?, true, &["only documents"]);
    git(
        &project.root,
        &["update-ref", "-d", "refs/remotes/origin/develop"],
    )?;
    let step = "git fetch origin +refs/heads/develop:refs/remotes/origin/develop";
    has(&project.push("feature")?, false, &[step]);
    Ok(())
}

#[test]
fn the_base_branch_is_judged_by_its_own_tip_and_the_default_branch_as_before() -> Fine {
    let project = working_on_develop("push-develop-itself", ON_DEVELOP)?;
    project.commit("README.md", "# Shop\n\nMore.\n")?;
    has(&project.push("develop")?, true, &["only documents"]);
    let main = git(&project.root, &["rev-parse", "origin/main"])?;
    let step = format!("hard-eng check --base {main}");
    has(&project.push("main")?, false, &[&step]);
    Ok(())
}

/// A release goes into the default branch, and there it owes another answer than in the branch for requests.
#[test]
fn a_release_is_pushed_with_its_passes_against_the_default_branch() -> Fine {
    let (mut project, _) = workspace("push-release")?;
    project.compiled_rules()?;
    let settings = "{\"schema_version\": 1, \"base_branch\": \"develop\"}\n";
    project.commit("hard-eng.json", settings)?;
    git(&project.root, &["checkout", "-q", "--detach"])?;
    git(&project.root, &["branch", "-q", "-D", "feature"])?;
    let main = project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "develop"])?;
    // Its commits are on the remote already, and no push brings them again.
    let old = "packages/shared/src/key.txt";
    project.commit(old, PLANTED)?;
    fs::remove_file(project.root.join(old))?;
    project.commit_all("remove it")?;
    change_with_a_marking_test(&project)?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    let develop = project.head()?;
    git(&project.root, &["switch", "-q", "-c", "release"])?;
    project.edit(BODY, |money| {
        money.replace("return -value;", "return 0 - value;")
    })?;
    project.commit_all("of the release")?;

    let sign = "run `git config branch.release.gh-merge-base main`, then push again.";
    let none = project.push("release")?;
    has(&none, false, &[&format!("check --base {develop}")]);
    assert!(!said(&none).contains(sign), "{}", said(&none));
    // Passes for a part of the branch let no release go, so the setting would be one push in vain.
    for job in ["check", "verify"] {
        let mut run = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        run.args([job, "--base", "HEAD~2"]).output()?;
    }
    let part = project.push("release")?;
    has(&part, false, &["(other-base)"]);
    assert!(!said(&part).contains(sign), "{}", said(&part));
    project.passed("check")?;
    project.passed("verify")?;
    // A task branch holds all of main too, so its passes against main are not enough.
    has(&project.push("release")?, false, &["(other-base)", sign]);
    git(
        &project.root,
        &["config", "branch.release.gh-merge-base", "main"],
    )?;
    let words = "have a stored pass against main, for a request into it";
    has(&project.push("release")?, true, &["release: pass, ", words]);
    // The setting of one branch lets no other name go, although the same push sends it with the same commit.
    let head = project.head()?;
    let both = ["release", "beside"].map(|name| format!("HEAD {head} refs/heads/{name} {NONE}\n"));
    let both = project.push_lines(&both.concat())?;
    has(&both, false, &["release: pass, ", "beside: refused"]);
    // Passes against the branch for requests count with the setting too.
    git(&project.root, &["switch", "-q", "-c", "fix", "develop"])?;
    project.edit(BODY, |money| {
        money.replace("return -value;", "return value * -1;")
    })?;
    project.commit_all("a repair")?;
    git(
        &project.root,
        &["config", "branch.fix.gh-merge-base", "main"],
    )?;
    for job in ["check", "verify"] {
        let mut run = project.command(env!("CARGO_BIN_EXE_hard-eng"))?;
        has(&run.args([job, "--base", &develop]).output()?, true, &[]);
    }
    let usual = project.push("fix")?;
    has(&usual, true, &["fix: pass, ", "have a stored pass"]);
    assert!(!said(&usual).contains("against main"), "{}", said(&usual));
    git(&project.root, &["switch", "-q", "release"])?;
    // The setting is for the request of this branch, whatever its name on the remote is.
    let other = project.push("task")?;
    has(&other, false, &["(other-base)"]);
    assert!(!said(&other).contains("gh-merge-base"), "{}", said(&other));
    let upstream = ["config", "branch.release.merge", "refs/heads/next"];
    git(&project.root, &upstream)?;
    has(&project.push("next")?, true, &["next: pass, ", words]);

    // What stays open is named against main, and only that.
    project.append(
        BODY,
        "\nexport const twice = (value: number) => value * 2;\n",
    )?;
    project.commit_all("more of the release")?;
    project.passed("check")?;
    let half = said(&project.push("release")?);
    assert!(half.contains(&format!("verify --base {main}`")), "{half}");
    assert!(
        !half.contains("check --base") && !half.contains(sign),
        "{half}"
    );

    // Another branch has no such setting.
    git(&project.root, &["switch", "-q", "-c", "task"])?;
    has(&project.push("task")?, false, &["(other-base)"]);
    git(&project.root, &["switch", "-q", "release"])?;

    // A fault in the release has no pass against either branch.
    project.append(BODY, "\nexport const   dirty = 1;\n")?;
    project.commit_all("a fault")?;
    has(&project.run("check")?, false, &["money.ts format"]);
    has(&project.push("release")?, false, &["release: refused"]);
    Ok(())
}

/// A release that landed by a merge or a squash leaves a commit on the default branch that no later release holds.
#[test]
fn the_setting_for_a_release_is_named_after_an_earlier_release_too() -> Fine {
    let (mut project, _) = workspace("push-second-release")?;
    project.compiled_rules()?;
    let settings = "{\"schema_version\": 1, \"base_branch\": \"develop\"}\n";
    project.commit("hard-eng.json", settings)?;
    git(&project.root, &["checkout", "-q", "--detach"])?;
    git(&project.root, &["branch", "-q", "-D", "feature"])?;
    project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "develop"])?;
    change_with_a_marking_test(&project)?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    let develop = project.head()?;
    git(&project.root, &["switch", "-q", "main"])?;
    git(
        &project.root,
        &["commit", "-q", "--allow-empty", "-m", "the first release"],
    )?;
    git(&project.root, &["push", "-q", "origin", "main"])?;
    git(&project.root, &["switch", "-q", "-c", "release", &develop])?;
    project.edit(BODY, |money| {
        money.replace("return -value;", "return 0 - value;")
    })?;
    project.commit_all("of the release")?;

    let sign = "run `git config branch.release.gh-merge-base main`, then push again.";
    let none = project.push("release")?;
    has(&none, false, &[]);
    assert!(!said(&none).contains(sign), "{}", said(&none));
    project.passed("check")?;
    project.passed("verify")?;
    has(&project.push("release")?, false, &["(other-base)", sign]);
    Ok(())
}

/// Compared with a default branch from before the move, each change is a part of the first version.
#[test]
fn a_missing_plan_is_told_although_the_default_branch_has_no_pin_yet() -> Fine {
    let project = working_on_develop("push-develop-no-plan", ON_DEVELOP)?;
    git(&project.root, &["switch", "-q", "develop"])?;
    project.commit(".he/hard-eng.lock", "{}\n")?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    git(&project.root, &["switch", "-q", "-C", "feature"])?;
    project.commit("src/more.py", "print(1)\n")?;
    let named = "no plan yet: the change is big, because it adds, deletes or renames src/more.py";
    has(&project.push("feature")?, false, &[named]);
    Ok(())
}

/// Before the first release the default branch does not hold the field yet.
#[test]
fn a_work_branch_that_names_itself_is_the_base_while_the_default_branch_names_none() -> Fine {
    let project = working_on_develop("push-develop-first", "")?;
    git(&project.root, &["switch", "-q", "develop"])?;
    let file = format!("{{\"schema_version\": 1{ON_DEVELOP}, \"deploy_units\": []}}\n");
    project.commit("hard-eng.json", &file)?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    git(&project.root, &["switch", "-q", "-C", "feature"])?;
    project.commit("README.md", "# Shop\n\nMore.\n")?;
    has(&project.push("feature")?, true, &["only documents"]);
    let other = file.replace("develop", "trunk");
    project.commit("hard-eng.json", &other)?;
    has(&project.push("proto/x")?, false, &["src/key.py:1"]);
    Ok(())
}

#[test]
fn a_proto_branch_that_names_itself_is_the_base_of_nothing() -> Fine {
    let project = working_on_develop("push-proto-base", "")?;
    git(&project.root, &["switch", "-q", "-C", "proto/x"])?;
    let file = "{\"schema_version\": 1, \"base_branch\": \"proto/x\", \"deploy_units\": []}\n";
    project.commit("hard-eng.json", file)?;
    git(&project.root, &["push", "-q", "origin", "proto/x"])?;
    git(&project.root, &["switch", "-q", "-C", "feature"])?;
    has(
        &project.push("feature")?,
        false,
        &["feature: refused", "(no-record)"],
    );
    Ok(())
}

#[test]
fn a_base_branch_that_only_the_pushed_commits_name_changes_nothing() -> Fine {
    let project = working_on_develop("push-develop-claimed", "")?;
    let file = format!("{{\"schema_version\": 1{ON_DEVELOP}, \"deploy_units\": []}}\n");
    project.commit("hard-eng.json", &file)?;
    has(&project.push("proto/x")?, false, &["src/key.py:1"]);
    Ok(())
}

/// The move of a project from the older version, before any branch of `origin` holds `hard-eng.json`.
/// `landed`: the base branch in the older settings on `main`.
fn first_push_of_a_move(name: &str, landed: Option<&str>) -> Result<Project, Box<dyn Error>> {
    let mut project = plain(name)?;
    project.compiled_rules()?;
    git(
        &project.root,
        &["rm", "-q", "--ignore-unmatch", "hard-eng.json"],
    )?;
    if let Some(base) = landed {
        project.commit("hard-eng.gates.json", &older_settings(base))?;
    }
    project.publish_main()?;
    git(&project.root, &["switch", "-q", "-c", "develop", "main"])?;
    project.commit("src/key.py", PLANTED)?;
    git(&project.root, &["push", "-q", "origin", "develop"])?;
    git(&project.root, &["switch", "-q", "-C", "feature"])?;
    Ok(project)
}

fn older_settings(base: &str) -> String {
    format!("{{\"shipping\": {{\"base\": \"{base}\"}}}}\n")
}

fn named_by_the_move(base: &str) -> String {
    format!("{{\"schema_version\": 1, \"base_branch\": \"{base}\", \"deploy_units\": []}}\n")
}

#[test]
fn the_first_push_of_a_move_is_judged_against_the_base_of_the_landed_older_settings() -> Fine {
    let project = first_push_of_a_move("push-move-landed", Some("develop"))?;
    git(&project.root, &["rm", "-q", "hard-eng.gates.json"])?;
    project.commit("hard-eng.json", &named_by_the_move("develop"))?;
    let develop = git(&project.root, &["rev-parse", "origin/develop"])?;
    let step = format!("hard-eng check --base {develop}");
    has(&project.push("feature")?, false, &[&step]);
    let out = project.push("proto/x")?;
    has(&out, true, &[]);
    has(&project.push("develop")?, false, &["develop: refused"]);
    Ok(())
}

#[test]
fn older_settings_that_the_pushed_commits_alone_hold_or_change_are_no_base() -> Fine {
    for (name, landed, pushed) in [
        ("push-move-claimed", None, "develop"),
        ("push-move-changed", Some("main"), "develop"),
        ("push-move-proto", Some("proto/y"), "proto/y"),
    ] {
        let project = first_push_of_a_move(name, landed)?;
        git(&project.root, &["push", "-q", "origin", "develop:proto/y"])?;
        if landed != Some(pushed) {
            project.commit("hard-eng.gates.json", &older_settings(pushed))?;
        }
        project.commit("hard-eng.json", &named_by_the_move(pushed))?;
        has(&project.push("proto/x")?, false, &["src/key.py:1"]);
    }
    let project = first_push_of_a_move("push-move-other", Some("develop"))?;
    git(&project.root, &["push", "-q", "origin", "develop:trunk"])?;
    project.commit("hard-eng.json", &named_by_the_move("trunk"))?;
    has(&project.push("proto/x")?, false, &["src/key.py:1"]);
    Ok(())
}

/// A filter in the settings of the person, where `git lfs install` writes it. It stores `stored` for
/// `logo.png`, whatever the file on the disk holds. The base has `older`. Gives the settings file.
fn filtered_change(
    name: &str,
    older: Option<&str>,
    stored: &str,
) -> Result<(Project, PathBuf), Box<dyn Error>> {
    let mut project = plain(name)?;
    project.compiled_rules()?;
    if let Some(older) = older {
        project.commit("logo.png", older)?;
    }
    project.publish_main()?;
    write(&project.root, ".gitattributes", "logo.png filter=held\n")?;
    project.commit("logo.png", stored)?;
    let held = project.root.with_file_name("held");
    fs::write(&held, stored)?;
    let settings = project.root.with_file_name("person.gitconfig");
    let at = hard_eng::git::path_text(&held)?;
    fs::write(
        &settings,
        format!("[filter \"held\"]\n\tclean = \"cat >/dev/null; cat {at}\"\n"),
    )?;
    write(&project.root, "logo.png", "the picture itself\n")?;
    // As after a checkout with the filter: the index knows the size and the time of the file on the disk.
    // Git reads a file again that is as new as the index, so this one is older.
    fs::File::options()
        .write(true)
        .open(project.root.join("logo.png"))?
        .set_modified(SystemTime::now() - Duration::from_secs(10))?;
    let clean = format!("filter.held.clean=cat >/dev/null; cat {at}");
    git(&project.root, &["-c", &clean, "add", "logo.png"])?;
    Ok((project, settings))
}

fn push_as_the_person(project: &Project, settings: &Path) -> Result<Output, Box<dyn Error>> {
    let line = format!("HEAD {} refs/heads/feature {NONE}\n", project.head()?);
    let mut child = project
        .command(env!("CARGO_BIN_EXE_hard-eng"))?
        .args(["push", "origin", "../origin.git"])
        .env("GIT_CONFIG_GLOBAL", settings)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    stdin.write_all(line.as_bytes())?;
    drop(stdin);
    Ok(child.wait_with_output()?)
}

#[test]
fn a_file_that_only_a_filter_of_the_person_changes_stops_no_push() -> Fine {
    let (project, settings) = filtered_change("push-filter", None, "A PICTURE\n")?;
    project.passed("check")?;
    has(
        &push_as_the_person(&project, &settings)?,
        true,
        &["stored pass"],
    );
    // Git compares whole seconds, so only a file that was written later is surely read again.
    write(&project.root, "logo.png", "the picture itself\n")?;
    has(&project.push("feature")?, false, &["differs from HEAD"]);
    write(
        &project.root,
        "src/app.py",
        "def price() -> int:\n    return 3\n\n\nprice()\n",
    )?;
    has(
        &push_as_the_person(&project, &settings)?,
        false,
        &["differs from HEAD"],
    );
    Ok(())
}

#[test]
fn a_secret_that_only_the_commit_holds_behind_a_filter_is_refused() -> Fine {
    let (project, settings) = filtered_change("push-filter-secret", None, PLANTED)?;
    has(
        &push_as_the_person(&project, &settings)?,
        false,
        &["secrets (no-record)"],
    );
    has(&project.run("check")?, false, &["logo.png:1"]);
    has(
        &push_as_the_person(&project, &settings)?,
        false,
        &["1 failed: secrets"],
    );
    Ok(())
}

#[test]
fn a_secret_below_the_changed_lines_of_the_file_on_the_disk_is_refused_behind_a_filter() -> Fine {
    let rows = "a row\n".repeat(20);
    let stored = format!("{rows}{PLANTED}");
    for (name, older) in [
        ("push-filter-line", None),
        ("push-filter-older", Some("a row\n")),
    ] {
        let (project, _) = filtered_change(name, older, &stored)?;
        has(&project.run("check")?, false, &["logo.png:21"]);
    }
    Ok(())
}

#[test]
fn a_file_that_only_the_own_ignore_list_of_the_person_hides_is_no_part_of_the_push() -> Fine {
    let mut project = plain("push-own-ignore-list")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let list = project.root.with_file_name("own-ignores");
    fs::write(&list, "local_*.py\n.DS_Store\n")?;
    let settings = project.root.with_file_name("person.gitconfig");
    let at = hard_eng::git::path_text(&list)?;
    fs::write(&settings, format!("[core]\n\texcludesFile = {at}\n"))?;
    let commit = |text: &str| -> Fine {
        write(&project.root, "src/app.py", text)?;
        git(&project.root, &["add", "src/app.py"])?;
        git(&project.root, &["commit", "-q", "-m", "app"])?;
        Ok(())
    };
    write(&project.root, "src/local_rate.py", "RATE = 3\n")?;
    commit("from local_rate import RATE\n\nprint(RATE)\n")?;
    project.passed("check")?;
    let named = ["differs from HEAD", "src/local_rate.py", ".gitignore"];
    has(&push_as_the_person(&project, &settings)?, false, &named);

    // The folder view of a Mac writes this file, and no program of a project reads it.
    fs::remove_file(project.root.join("src/local_rate.py"))?;
    commit("print(3)\n")?;
    write(&project.root, "src/.DS_Store", "view\n")?;
    project.passed("check")?;
    has(
        &push_as_the_person(&project, &settings)?,
        true,
        &["stored pass"],
    );
    Ok(())
}

/// `main` holds a planted key in `src/key.py`, and the work goes on in `feature`.
fn holding_a_key(name: &str) -> Result<Project, Box<dyn Error>> {
    let mut project = plain(name)?;
    project.compiled_rules()?;
    project.commit("src/key.py", PLANTED)?;
    project.publish_main()?;
    Ok(project)
}

const REFORMATTED: &str = "token = 'PLANTED-not-a-real-value'\n";
const ANOTHER: &str = "token = 'PLANTED-another-made-up-value'\n";

#[test]
fn a_key_that_the_base_holds_stops_no_push_when_its_line_changes_or_comes_back() -> Fine {
    let project = holding_a_key("push-old-key")?;
    project.commit("src/key.py", REFORMATTED)?;
    project.commit("src/key.py", &format!("{REFORMATTED}RETRIES = 3\n"))?;
    has(&project.push("proto/x")?, true, &["proto branch"]);
    git(&project.root, &["rm", "-q", "src/key.py"])?;
    git(&project.root, &["commit", "-q", "-m", "gone"])?;
    git(&project.root, &["revert", "--no-edit", "HEAD"])?;
    has(&project.push("proto/x")?, true, &[]);
    project.commit("README.md", &format!("# Shop\n\n{PLANTED}"))?;
    has(&project.push("proto/x")?, true, &[]);
    Ok(())
}

#[test]
fn a_key_that_the_base_does_not_hold_is_refused_beside_an_old_one() -> Fine {
    let project = holding_a_key("push-new-key")?;
    project.commit("src/key.py", &format!("{PLANTED}{ANOTHER}"))?;
    let out = project.push("proto/x")?;
    has(&out, false, &["src/key.py:2"]);
    assert!(!said(&out).contains("made-up-value"), "{}", said(&out));
    project.commit("src/key.py", PLANTED)?;
    has(&project.push("proto/x")?, false, &["src/key.py:2"]);
    Ok(())
}

#[test]
fn a_key_that_is_only_a_piece_of_a_longer_text_of_the_base_is_new() -> Fine {
    let mut project = plain("push-key-piece")?;
    project.compiled_rules()?;
    let longer = PLANTED.replace("value", "valued-extra");
    project.commit("notes.md", &longer)?;
    project.publish_main()?;
    project.commit("src/key.py", PLANTED)?;
    has(&project.push("proto/x")?, false, &["src/key.py:1"]);
    Ok(())
}

#[test]
fn a_key_is_compared_whole_with_the_base() -> Fine {
    let mut project = plain("push-key-whole")?;
    project.compiled_rules()?;
    // Both are of one length.
    let key = "PLANTED-a-made-up-value";
    let words = "WORDS_AS_LONG_AS_A_KEY_";
    assert_eq!(key.len(), words.len());
    let signs = "😀".repeat(key.len() + 1);
    project.commit("README.md", &format!("{signs}{words} ends\n"))?;
    project.publish_main()?;
    let line = format!("{signs}{key} {words} ends\n");
    project.commit("README.md", &line)?;
    let refused = ["README.md:1", "test.planted"];
    has(&project.push("feature")?, false, &refused);

    // A key that the base holds stays old.
    git(&project.root, &["branch", "-q", "-D", "main"])?;
    git(&project.root, &["branch", "-q", "-m", "main"])?;
    project.publish_main()?;
    project.commit("README.md", &format!("{signs}{line}"))?;
    has(&project.push("feature")?, true, &["only documents changed"]);
    Ok(())
}

/// A project with the block of Hard Eng, and the work on `feature`.
fn installed(name: &str) -> Result<Project, Box<dyn Error>> {
    let mut project = plain(name)?;
    project.commit("AGENTS.md", &hard_eng::install::marked_block())?;
    project.publish_main()?;
    Ok(project)
}

fn review(project: &Project) -> Result<Output, Box<dyn Error>> {
    Ok(project
        .command(env!("CARGO_BIN_EXE_hard-eng"))?
        .args(["review", "--base", "origin/main"])
        .output()?)
}

/// #1958: a repair of a finding of `check` makes a review old, so no reader is asked before `check` passed.
#[test]
fn no_review_starts_before_the_checks_of_the_commit_passed() -> Fine {
    let project = installed("review-checked")?;
    let step = format!("run `hard-eng check --base {}`", project.base);
    project.commit("prices.txt", "one\n")?;
    has(&review(&project)?, false, &["no stored pass: ", &step]);
    project.passed("check")?;
    has(&review(&project)?, true, &["Review brief: round 1 of "]);

    project.commit("prices.txt", "one\n<<<<<<< ours\ntwo\n")?;
    has(&project.run("check")?, false, &[]);
    let words = ["failed: ", "repair all findings of these jobs", &step];
    has(&review(&project)?, false, &words);
    Ok(())
}

/// #2096: the check of the last commit alone took the pass of the whole branch away, and the other way round.
#[test]
fn a_check_over_another_base_leaves_the_pass_of_the_first_one() -> Fine {
    let project = installed("review-two-bases")?;
    project.commit("prices.txt", "one\n")?;
    let middle = git(&project.root, &["rev-parse", "HEAD"])?
        .trim()
        .to_owned();
    project.commit("prices.txt", "one\ntwo\n")?;
    let on = |command: &str, base: &str| -> Result<Output, Box<dyn Error>> {
        Ok(project
            .command(env!("CARGO_BIN_EXE_hard-eng"))?
            .args([command, "--base", base])
            .output()?)
    };
    let brief = ["End mark: "];
    has(&on("check", &project.base)?, true, &[]);
    has(&on("review", &project.base)?, true, &brief);
    has(&on("review", &middle)?, false, &["no stored pass: "]);
    for checked in [&middle, &project.base] {
        has(&on("check", checked)?, true, &[]);
        has(&on("review", &project.base)?, true, &brief);
        has(&on("review", &middle)?, true, &brief);
    }
    Ok(())
}

/// A part of a large change can name code of another part, so only the whole can pass `check`.
#[test]
fn a_part_of_a_checked_large_change_is_read_with_no_check_of_its_own() -> Fine {
    let project = installed("review-part-checked")?;
    let rows = |name: &str| -> String {
        (0..300)
            .map(|row| format!("export const {name}{row} = {row};\n"))
            .collect()
    };
    write(&project.root, "lib/one.ts", &rows("one"))?;
    project.commit("lib/two.ts", &rows("two"))?;
    has(
        &review(&project)?,
        false,
        &["no stored pass: ", "run `hard-eng check "],
    );
    project.passed("check")?;
    let out = review(&project)?;
    has(
        &out,
        false,
        &["Part 1, 300 new lines", "Part 2, 300 new lines"],
    );
    let told = said(&out);
    let commands: Vec<&str> = told
        .split('`')
        .filter(|one| one.starts_with("git -C ") || one.starts_with("hard-eng review --base "))
        .filter(|one| one.contains("-part-"))
        .collect();
    assert_eq!(commands.len(), 4, "{told}");
    for command in commands {
        let command =
            command.replacen("hard-eng ", concat!(env!("CARGO_BIN_EXE_hard-eng"), " "), 1);
        let ran = project.command("bash")?.args(["-c", &command]).output()?;
        if command.contains(" review ") {
            has(
                &ran,
                true,
                &[
                    "Review brief: round 1 of ",
                    "is one part of the branch feature",
                ],
            );
        } else {
            has(&ran, true, &[]);
        }
    }
    // A repair can make a part large again, and its own check cannot pass then either.
    let part = project.root.with_file_name("work-feature-part-1");
    write(&part, "lib/three.ts", &rows("three"))?;
    git(&part, &["add", "-A"])?;
    git(&part, &["commit", "-q", "-m", "repair"])?;
    let ran = project
        .command(env!("CARGO_BIN_EXE_hard-eng"))?
        .args(["review", "--base", &project.base, "--root"])
        .arg(&part)
        .output()?;
    has(&ran, false, &["this change has 600 new lines of code"]);

    // Another change whose name only looks like the one of a part has checks of its own.
    git(
        &project.root,
        &["switch", "-q", "-c", "feature-part-9", &project.base],
    )?;
    project.commit("lib/four.ts", "export const four = 4;\n")?;
    has(&review(&project)?, false, &["no stored pass: "]);
    let named = project
        .command(env!("CARGO_BIN_EXE_hard-eng"))?
        .args(["review", "--base", &project.base])
        .output()?;
    has(&named, false, &["no stored pass: "]);

    // Nor is one that somebody built on the large change.
    git(
        &project.root,
        &["switch", "-q", "-c", "feature-part-8", "feature"],
    )?;
    project.commit("lib/five.ts", "export const five = 5;\n")?;
    has(&review(&project)?, false, &["no stored pass: "]);
    Ok(())
}

/// The push hook or the host has judged a pushed commit, and a worktree made for a merge has no results.
#[test]
fn a_pushed_commit_and_a_change_of_documents_need_no_result_for_a_review() -> Fine {
    let project = installed("review-pushed")?;
    project.commit("README.md", "# Prices\n")?;
    has(&review(&project)?, true, &["Review brief: round 1 of "]);
    project.commit("prices.txt", "one\n")?;
    has(&review(&project)?, false, &["no stored pass: "]);
    git(&project.root, &["push", "-q", "origin", "feature"])?;
    has(&review(&project)?, true, &["Review brief: round 1 of "]);
    Ok(())
}

fn pub_lock(names: &[&str]) -> String {
    let hash = "a".repeat(64);
    let packages: String = names
        .iter()
        .map(|name| {
            format!(
                "  {name}:\n    dependency: \"direct main\"\n    description:\n      name: {name}\n      sha256: {hash}\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"10.7.0\"\n"
            )
        })
        .collect();
    format!("packages:\n{packages}sdks:\n  dart: \">=3.5.0 <4.0.0\"\n")
}

#[test]
fn a_push_that_moves_a_pubspec_lock_names_the_lock_file_of_a_mac_that_stayed() -> Fine {
    let mut project = plain("push-native-lock")?;
    project.compiled_rules()?;
    write(&project.root, "app/pubspec.yaml", "name: app\n")?;
    write(
        &project.root,
        "app/pubspec.lock",
        &pub_lock(&["path", "sentry"]),
    )?;
    write(&project.root, "app/ios/Podfile.lock", "old\n")?;
    project.commit_all("app")?;
    project.publish_main()?;
    let start = "app/ios/Podfile.lock did not change with app/pubspec.lock. If a moved package has code for iOS, run this on a Mac and commit the file: cd app && flutter pub get && ";

    project.commit("README.md", "Two notes.\n")?;
    let out = project.push("feature")?;
    assert!(
        !said(&out).contains(" did not change with "),
        "{}",
        said(&out)
    );

    // A lock file that only loses a package needs no list of known faults.
    project.commit("app/pubspec.lock", &pub_lock(&["path"]))?;
    let out = project.push("feature")?;
    assert_eq!(said(&out).matches(start).count(), 1, "{}", said(&out));

    // It is told and stops nothing: with stored passes the push goes on.
    project.passed("check")?;
    has(&project.push("feature")?, true, &[start]);

    project.commit("app/ios/Podfile.lock", "new\n")?;
    let out = project.push("feature")?;
    assert!(
        !said(&out).contains(" did not change with "),
        "{}",
        said(&out)
    );
    Ok(())
}

/// A lock file that names `program` of the release `version` for both platforms.
fn lock_of(version: &str, program: &str) -> String {
    let line = |platform: &str| {
        let tag = format!("hard-eng-{version}");
        let archive = "a".repeat(64);
        format!(
            "{platform} {archive} {program} https://github.com/o/he/releases/download/{tag}/{tag}-{platform}.gz\n"
        )
    };
    format!(
        "hard-eng-lock 1\n{}{}",
        line("darwin-arm64"),
        line("linux-x64")
    )
}

impl Project {
    /// Puts a program where the launcher of a project looks, and gives its digest.
    fn pinnable(&self, program: &[u8]) -> Result<String, Box<dyn Error>> {
        let digest = hard_eng::tools::sha256_hex(program);
        let place = self.xdg.join("hard-eng/programs").join(&digest);
        fs::create_dir_all(&place)?;
        fs::write(place.join("hard-eng"), program)?;
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(place.join("hard-eng"), mode)?;
        Ok(digest)
    }

    /// The commit of `branch` becomes the default branch of the remote, with no hook.
    fn publish(&self, branch: &str) -> Fine {
        let bare = self.root.with_file_name("origin.git");
        let from = format!("+refs/heads/{branch}:refs/heads/main");
        git(&bare, &["fetch", "-q", "../work", &from])?;
        git(&self.root, &["fetch", "-q", "origin"])?;
        Ok(())
    }
}

#[test]
fn a_commit_that_pins_a_newer_version_is_judged_by_it_and_never_by_an_older_checkout() -> Fine {
    let mut project = plain("push-older-checkout")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let own = project.pinnable(&fs::read(env!("CARGO_BIN_EXE_hard-eng"))?)?;
    let newer = project.pinnable(b"#!/bin/sh\necho \"newer judges $1\" >&2\n")?;
    write(&project.root, ".he/hard-eng.lock", &lock_of("0.1.0", &own))?;
    has(&project.install()?, true, &[]);
    project.commit_all("pin")?;
    git(&project.root, &["branch", "behind"])?;
    write(
        &project.root,
        ".he/hard-eng.lock",
        &lock_of("9.0.0", &newer),
    )?;
    project.commit_all("move the pin")?;
    project.publish("feature")?;
    git(&project.root, &["switch", "-q", "-c", "notes"])?;
    project.commit("docs/a.md", "a\n")?;
    git(&project.root, &["branch", "proto/idea"])?;
    git(&project.root, &["switch", "-q", "behind"])?;
    let path = program_on_path()?;

    let step = "Next step: run `git switch notes`, then push again.";
    for (branch, step) in [
        ("notes", step),
        ("proto/idea", "git switch proto/idea"),
        ("feature", "git switch feature"),
    ] {
        let out = project.git_push(&["push", "origin", branch], &path)?;
        has(&out, false, &["pins hard-eng 9.0.0", step]);
        assert!(!said(&out).contains("newer judges"), "{}", said(&out));
    }
    assert_eq!(project.remote_branch("notes")?, "");

    git(&project.root, &["switch", "-q", "notes"])?;
    let out = project.git_push(&["push", "origin", "notes"], &path)?;
    has(&out, true, &["newer judges push"]);
    assert_eq!(project.remote_branch("notes")?, project.head()?);

    // The files of the checkout can name an older version than its commit does.
    project.commit("docs/a.md", "b\n")?;
    write(&project.root, ".he/hard-eng.lock", &lock_of("0.1.0", &own))?;
    let out = project.git_push(&["push", "origin", "notes"], &path)?;
    has(
        &out,
        false,
        &["run `git stash push -- .he`, then push again."],
    );
    git(&project.root, &["stash", "push", "-q", "--", ".he"])?;
    let out = project.git_push(&["push", "origin", "notes"], &path)?;
    has(&out, true, &["newer judges push"]);

    git(&project.root, &["switch", "-q", "behind"])?;
    let held = project.root.with_file_name("held");
    let folder = hard_eng::git::path_text(&held)?;
    git(
        &project.root,
        &["worktree", "add", "-q", folder, "proto/idea"],
    )?;
    let out = project.git_push(&["push", "origin", "proto/idea"], &path)?;
    has(&out, false, &[folder]);
    assert!(!said(&out).contains("git switch"), "{}", said(&out));
    let inside = Project(Repo {
        root: held,
        records: project.records.clone(),
        xdg: project.xdg.clone(),
        base: project.base.clone(),
    });
    let out = inside.git_push(&["push", "origin", "proto/idea"], &path)?;
    has(&out, true, &["newer judges push"]);

    // An older commit than the checkout is no reason to stop.
    git(&project.root, &["switch", "-q", "-c", "older"])?;
    write(
        &project.root,
        ".he/hard-eng.lock",
        &lock_of("0.0.9", &"1".repeat(64)),
    )?;
    project.commit_all("an older pin")?;
    project.publish("older")?;
    git(&project.root, &["switch", "-q", "-c", "old-notes"])?;
    project.commit("docs/b.md", "b\n")?;
    git(&project.root, &["switch", "-q", "behind"])?;
    let out = project.git_push(&["push", "origin", "old-notes"], &path)?;
    has(&out, true, &["old-notes: pass, only documents changed"]);
    Ok(())
}

/// A version that refuses a push while one of these files is there.
fn version_that_refuses(name: &str, files: &str) -> Vec<u8> {
    format!(
        "#!/bin/sh\nfor file in {files}; do\n    if [ -e $file ]; then echo {name} refuses $file >&2; exit 1; fi\ndone\necho {name} judges >&2\n"
    )
    .into_bytes()
}

/// Makes `branch` from `from` with these files, where `None` takes one away, and pushes it.
fn pushed(
    project: &Project,
    from: &str,
    branch: &str,
    files: &[(&str, Option<&str>)],
) -> Result<Output, Box<dyn Error>> {
    git(&project.root, &["switch", "-q", "-c", branch, from])?;
    for (file, content) in files {
        match content {
            Some(content) => write(&project.root, file, content)?,
            None => fs::remove_file(project.root.join(file))?,
        }
    }
    project.commit_all(branch)?;
    project.git_push(&["push", "origin", branch], &program_on_path()?)
}

#[test]
fn each_branch_is_pushed_through_the_version_that_it_pins() -> Fine {
    let mut project = plain("push-own-version")?;
    project.publish_main()?;
    let own = project.pinnable(&fs::read(env!("CARGO_BIN_EXE_hard-eng"))?)?;
    let one = project.pinnable(&version_that_refuses("one", "bun.lock red"))?;
    let two = project.pinnable(&version_that_refuses("two", "pnpm-lock.yaml"))?;
    let (at_one, at_two) = (lock_of("1.0.0", &one), lock_of("2.0.0", &two));
    write(&project.root, ".he/hard-eng.lock", &lock_of("0.1.0", &own))?;
    has(&project.install()?, true, &[]);
    write(&project.root, ".he/hard-eng.lock", &at_one)?;
    project.commit("pnpm-lock.yaml", "old form\n")?;
    project.publish("feature")?;

    let lock = (".he/hard-eng.lock", Some(at_two.as_str()));
    let repair = [("pnpm-lock.yaml", None), ("bun.lock", Some("new form\n"))];
    let out = pushed(&project, "feature", "both", &[lock, repair[0], repair[1]])?;
    has(&out, true, &["two judges"]);
    let out = pushed(&project, "feature", "repair-alone", &repair)?;
    has(&out, false, &["one refuses bun.lock"]);
    let out = pushed(&project, "feature", "move-alone", &[lock])?;
    has(&out, false, &["two refuses pnpm-lock.yaml"]);
    let out = pushed(&project, "feature", "other", &[("docs/a.md", Some("a\n"))])?;
    has(&out, true, &["one judges"]);

    // The old version is red on the base, and the move alone still goes up.
    git(&project.root, &["switch", "-q", "feature"])?;
    project.commit("red", "\n")?;
    git(&project.root, &["rm", "-q", "pnpm-lock.yaml"])?;
    project.commit_all("a base that the old version refuses")?;
    project.publish("feature")?;
    let out = pushed(&project, "feature", "stuck", &[("docs/b.md", Some("b\n"))])?;
    has(&out, false, &["one refuses red"]);
    let out = pushed(&project, "feature", "move", &[lock])?;
    has(&out, true, &["two judges"]);
    Ok(())
}

#[test]
fn a_pushed_branch_of_100_commits_takes_the_repairs_of_its_own_checks() -> Fine {
    let mut project = plain("push-repairs")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let mut readme = String::from("# Shop\n");
    for number in 0..100 {
        readme.push_str(&format!("\nLine {number}.\n"));
        project.commit("README.md", &readme)?;
    }
    git(
        &project.root,
        &["push", "-q", "origin", "HEAD:refs/heads/feature"],
    )?;
    git(&project.root, &["fetch", "-q", "origin"])?;
    for round in 0..2 {
        for number in 0..5 {
            project.commit(
                "README.md",
                &format!("{readme}\nRepair {round} {number}.\n"),
            )?;
        }
        has(&project.push("feature")?, true, &[]);
        git(
            &project.root,
            &["push", "-q", "origin", "HEAD:refs/heads/feature"],
        )?;
        git(&project.root, &["fetch", "-q", "origin"])?;
    }
    project.commit("README.md", "# Shop\n")?;
    has(
        &project.push("feature")?,
        false,
        &[
            "111 commits",
            "a branch pushed at the limit may take 10 more",
        ],
    );
    Ok(())
}

#[test]
fn a_branch_pushed_well_within_the_limit_takes_no_more_than_the_limit() -> Fine {
    let mut project = plain("push-small")?;
    project.compiled_rules()?;
    project.publish_main()?;
    let mut readme = String::from("# Shop\n");
    for number in 0..3 {
        readme.push_str(&format!("\nLine {number}.\n"));
        project.commit("README.md", &readme)?;
    }
    git(
        &project.root,
        &["push", "-q", "origin", "HEAD:refs/heads/feature"],
    )?;
    git(&project.root, &["fetch", "-q", "origin"])?;
    for number in 3..105 {
        readme.push_str(&format!("\nLine {number}.\n"));
        project.commit("README.md", &readme)?;
    }
    has(
        &project.push("feature")?,
        false,
        &[
            "105 commits",
            "a branch pushed at the limit may take 10 more",
        ],
    );
    Ok(())
}
