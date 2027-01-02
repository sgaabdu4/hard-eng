mod scratch;
mod ws;

use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Tested = Result<(), Box<dyn Error>>;

/// How many programs beside Git `check` and then `verify` start after each kind of change.
/// The number is exact, so a gain stays too. A higher one makes every task slower, so it needs a reason.
const MOST: [(&str, [usize; 2]); 5] = [
    ("a code edit", [10, 3]),
    ("nothing new", [0, 0]),
    ("a test edit", [8, 3]),
    ("a README line", [8, 3]),
    ("a new plan", [9, 3]),
];

const FILES: usize = 160;

const PLAN: &str = r#"{"schema_version":1,"outcome":"The total is right","scope":"shared","undo":"revert","criteria":[{"id":"total","text":"The total adds","proof":{"kind":"test","file":"packages/shared/src/work.test.ts","test":"adds"}}]}"#;

fn change(repo: &Repo, kind: &str) -> Tested {
    let code = "packages/shared/src/work.ts";
    let test = "packages/shared/src/work.test.ts";
    match kind {
        "a code edit" => {
            let body = "export function work(): number {\n  return 1;\n}\n\nexport function added(a: number, b: number): number {\n  return a + b;\n}\n";
            let asks = "import { expect, test } from \"bun:test\";\nimport { added } from \"./work\";\n\ntest(\"adds\", () => {\n  expect(added(2, 3)).toBe(5);\n});\n";
            fs::write(repo.root.join(code), body)?;
            fs::write(repo.root.join(test), asks)?;
        }
        "a test edit" => repo.append(
            test,
            "\ntest(\"adds nothing\", () => {\n  expect(added(2, 0)).toBe(2);\n});\n",
        )?,
        "a README line" => fs::write(repo.root.join("README.md"), "# Shop\n")?,
        "a new plan" => {
            let folder = repo.root.join("features/total");
            fs::create_dir_all(&folder)?;
            fs::write(folder.join("criteria.json"), PLAN)?;
        }
        _ => {}
    }
    Ok(())
}

/// The small project has too few tests to be started in groups. Here all of them use one file, so an edit of it reaches each.
fn grow(repo: &mut Repo) -> Tested {
    let source = "packages/shared/src";
    fs::write(
        repo.root.join(source).join("work.ts"),
        "export function work(): number {\n  return 1;\n}\n",
    )?;
    for number in 0..FILES {
        let test = format!(
            "import {{ expect, test }} from \"bun:test\";\nimport {{ work }} from \"./work\";\n\ntest(\"work {number}\", () => {{\n  expect(work() + {number}).toBe({});\n}});\n",
            number + 1
        );
        fs::write(
            repo.root.join(source).join(format!("many{number}.test.ts")),
            test,
        )?;
    }
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "many tests"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// The programs that one passing command starts.
fn starts(repo: &Repo, command: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let list = repo.root.with_file_name("starts");
    fs::write(&list, "")?;
    let path = hard_eng::git::path_text(&list)?;
    let out = repo.run_with_env(command, &[("HARD_ENG_TEST_STARTS", path)])?;
    let said = text(&out.stdout) + &text(&out.stderr);
    if !out.status.success() {
        return Err(format!("{command}: {said}").into());
    }
    Ok(fs::read_to_string(&list)?
        .lines()
        .map(str::to_owned)
        .collect())
}

fn other_work(kind: &str, command: &str, started: &[String], most: usize) -> Option<String> {
    let count = started.len();
    (count != most).then(|| {
        format!(
            "`{command}` after {kind} starts {count} programs, and MOST says {most}: {}",
            started.join(" ")
        )
    })
}

#[test]
fn check_and_verify_start_only_the_programs_of_their_limit_after_each_kind_of_change() -> Tested {
    let mut repo = ready("work-counts")?;
    grow(&mut repo)?;
    let mut wrong = Vec::new();
    for (kind, most) in MOST {
        change(&repo, kind)?;
        if repo.records.exists() {
            fs::remove_dir_all(&repo.records)?;
        }
        for (command, most) in ["check", "verify"].into_iter().zip(most) {
            let started = starts(&repo, command)?;
            wrong.extend(other_work(kind, command, &started, most));
        }
        assert!(
            repo.records(&["js-test"])?.contains_key("js-test"),
            "{kind}"
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A project without its results starts each program again, as a change that loses them would.
    fs::remove_dir_all(repo.xdg.join("hard-eng/store"))?;
    let started = starts(&repo, "verify")?;
    let said = other_work("nothing new", "verify", &started, 0).unwrap_or_default();
    assert!(
        said.contains("MOST says 0: ") && said.contains("bun"),
        "{said}"
    );
    assert!(repo.run("verify")?.status.success());
    Ok(())
}

/// GitHub cancels a job at its limit with no word. Hard Eng stops the part first, red, and names it.
#[test]
fn a_ci_job_near_its_end_stops_red_with_the_part_named_before_the_host_cancels_it()
-> Result<(), Box<dyn Error>> {
    let repo = ready("limit-job-end")?;
    repo.append(
        "packages/shared/src/clock.ts",
        "\nexport const touched = 1;\n",
    )?;
    let file = "packages/shared/src/slow.test.ts";
    fs::write(
        repo.root.join(file),
        "import { test } from \"bun:test\";\ntest(\"waits\", async () => { await Bun.sleep(120_000); }, 200_000);\n",
    )?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    // The end is already reached, so the first start stops at once; without the limit the slow test runs for two minutes.
    let until = (now.as_secs() - 1).to_string();
    let begun = std::time::Instant::now();
    let out = repo.run_with_env("verify", &[("HARD_ENG_UNTIL", until.as_str())])?;
    let told = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{told}");
    assert!(begun.elapsed().as_secs() < 30, "{told}");
    for part in [
        "was stopped by the time limit of this CI job",
        "Next step: make this part faster or split it",
    ] {
        assert!(told.contains(part), "no {part:?} in {told}");
    }
    Ok(())
}

/// A CI end too large for the clock is no end; the run does not crash.
#[test]
fn a_ci_end_too_large_for_the_clock_is_no_end() -> Result<(), Box<dyn Error>> {
    let repo = ready("limit-job-end-huge")?;
    repo.append(
        "packages/shared/src/clock.ts",
        "\nexport const touched = 1;\n",
    )?;
    let out = repo.run_with_env("verify", &[("HARD_ENG_UNTIL", "9223372036854775808")])?;
    let told = format!("{}{}", text(&out.stdout), text(&out.stderr));
    assert!(!told.contains("panicked"), "{told}");
    assert_eq!(out.status.code(), Some(0), "{told}");
    Ok(())
}

#[test]
fn check_reads_the_settings_file_of_the_base_once_when_a_change_reads_the_environment() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let mut repo = ready("work-counts-settings")?;
    let project = r#"{"schema_version":1,"deploy_units":[{"name":"app-one","path":"packages/app-one"}],"settings_owners":["packages/shared/src/settings.ts"]}"#;
    fs::write(repo.root.join("hard-eng.json"), project)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "owners"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(
        "packages/shared/src/text.ts",
        "\nexport const key = process.env.KEY;\n",
    )?;
    git(&repo.root, &["commit", "-qam", "key"])?;
    // Git is not in the list of started programs, so a `git` that writes a line counts it.
    let bin = repo.root.with_file_name("counted-git");
    let log = repo.root.with_file_name("git.log");
    fs::create_dir_all(&bin)?;
    let old = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        format!("#!/bin/sh\necho \"$*\" >> '{log_path}'\nPATH='{old}' exec git \"$@\"\n"),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let told = text(&out.stderr);
    assert!(
        told.contains("settings-read: reads an environment variable"),
        "{told}"
    );
    let log = fs::read_to_string(&log)?;
    let read = format!("cat-file blob {}:./hard-eng.json", repo.base);
    let count = log.lines().filter(|line| line.ends_with(&read)).count();
    assert_eq!(count, 1, "{read}");
    Ok(())
}

#[test]
fn check_asks_git_for_no_base_text_for_the_jobs_without_a_time_limit_of_a_changed_workflow()
-> Tested {
    use std::os::unix::fs::PermissionsExt;
    let mut repo = ready("work-counts-job-limits")?;
    let old = "name: ci\non: push\npermissions: {}\njobs:\n  test:\n    runs-on: ubuntu-latest\n    timeout-minutes: 10\n    steps:\n      - run: echo test\n";
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(".github/workflows/ci.yml"), old)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "ci"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let new =
        format!("{old}  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo lint\n");
    fs::write(repo.root.join(".github/workflows/ci.yml"), new)?;
    repo.append("packages/shared/src/text.ts", "\nexport const one = 1;\n")?;
    git(&repo.root, &["commit", "-qam", "lint"])?;
    // Git is not in the list of started programs, so a `git` that writes a line counts it.
    let bin = repo.root.with_file_name("counted-git");
    let log = repo.root.with_file_name("git.log");
    fs::create_dir_all(&bin)?;
    let path_now = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        // What `check-attr` is asked comes on its input, so that is logged too.
        format!(
            "#!/bin/sh\necho \"$*\" >> '{log_path}'\ncase \"$*\" in\n*\" check-attr \"*) tee -a '{log_path}.asked' | PATH='{path_now}' git \"$@\" ;;\n*) PATH='{path_now}' exec git \"$@\" ;;\nesac\n"
        ),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{path_now}", hard_eng::git::path_text(&bin)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let told = text(&out.stderr);
    assert!(told.contains("ci.yml:10 job-time-limit"), "{told}");
    let log = fs::read_to_string(&log)?;
    let base = &repo.base;
    let all =
        format!("ls-tree -r -z {base} -- .github/workflows/ci.yml packages/shared/src/text.ts");
    assert!(!log.lines().any(|line| line.ends_with(&all)), "{log}");
    // The check read the base's text for its added lines already, so the rule asks Git for nothing more.
    let one = format!("ls-tree -r -z {base} -- .github/workflows/ci.yml");
    assert!(!log.lines().any(|line| line.ends_with(&one)), "{log}");
    Ok(())
}

#[test]
fn check_asks_git_for_no_base_text_for_a_new_workflow_with_a_job_without_a_time_limit() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let mut repo = ready("work-counts-new-workflow")?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let new = "name: ci\non: push\npermissions: {}\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo lint\n";
    fs::create_dir_all(repo.root.join(".github/workflows"))?;
    fs::write(repo.root.join(".github/workflows/new.yml"), new)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "lint"])?;
    // Git is not in the list of started programs, so a `git` that writes a line counts it.
    let bin = repo.root.with_file_name("counted-git");
    let log = repo.root.with_file_name("git.log");
    fs::create_dir_all(&bin)?;
    let path_now = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        // What `check-attr` is asked comes on its input, so that is logged too.
        format!(
            "#!/bin/sh\necho \"$*\" >> '{log_path}'\ncase \"$*\" in\n*\" check-attr \"*) tee -a '{log_path}.asked' | PATH='{path_now}' git \"$@\" ;;\n*) PATH='{path_now}' exec git \"$@\" ;;\nesac\n"
        ),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{path_now}", hard_eng::git::path_text(&bin)?);
    let out = repo.run_with_env("check", &[("PATH", &path)])?;
    let told = text(&out.stderr);
    assert!(told.contains("new.yml:5 job-time-limit"), "{told}");
    let log = fs::read_to_string(&log)?;
    // No file was deleted and no changed workflow lost its text, so no old text can have moved here.
    let asked = format!("ls-tree -r -z {} -- .github/workflows/new.yml", repo.base);
    assert!(!log.lines().any(|line| line.ends_with(&asked)), "{log}");
    Ok(())
}

#[test]
fn check_asks_git_about_the_marks_of_the_changed_files_only() -> Tested {
    use std::os::unix::fs::PermissionsExt;
    let mut repo = ready("work-counts-marks")?;
    fs::write(
        repo.root.join(".gitattributes"),
        "docs/** linguist-generated\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "marks"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append("packages/shared/src/text.ts", "\nexport const one = 1;\n")?;
    git(&repo.root, &["commit", "-qam", "one"])?;
    // Git is not in the list of started programs, so a `git` that writes a line counts it.
    let bin = repo.root.with_file_name("counted-git");
    let log = repo.root.with_file_name("git.log");
    fs::create_dir_all(&bin)?;
    let path_now = std::env::var("PATH")?;
    let wrapper = bin.join("git");
    let log_path = hard_eng::git::path_text(&log)?;
    fs::write(
        &wrapper,
        // What `check-attr` is asked comes on its input, so that is logged too.
        format!(
            "#!/bin/sh\necho \"$*\" >> '{log_path}'\ncase \"$*\" in\n*\" check-attr \"*) tee -a '{log_path}.asked' | PATH='{path_now}' git \"$@\" ;;\n*) PATH='{path_now}' exec git \"$@\" ;;\nesac\n"
        ),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    let path = format!("{}:{path_now}", hard_eng::git::path_text(&bin)?);
    repo.run_with_env("check", &[("PATH", &path)])?;
    let paths = fs::read_to_string(format!("{log_path}.asked"))?;
    let log = fs::read_to_string(&log)?;
    let starts = log
        .lines()
        .filter(|line| line.contains(" check-attr "))
        .count();
    // The made-up names go in the starts that ask about the changed files, with no start of their own.
    assert_eq!(starts, 3, "{log}");
    assert!(paths.contains("hard-eng-probe-"), "{paths:?}");
    Ok(())
}
