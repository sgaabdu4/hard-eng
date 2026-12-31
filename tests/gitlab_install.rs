mod command;
mod named;
mod scratch;
mod support;

use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_hard-eng");
const PIPELINE: &str = ".he/gitlab-ci.yml";
const SCRIPT: &str = ".he/gitlab.sh";
const TOP: &str = ".gitlab-ci.yml";
const WORKFLOW: &str = ".github/workflows/ci.yml";
const INCLUDED: &str = "include:\n  - local: .he/gitlab-ci.yml\n";
const PATH: &str = "/usr/bin:/bin";
const ADDRESS: &str = "https://gitlab.example.invalid/one/app.git";
const STRANGE: &str = "pinned-program-files: ";

struct Project {
    root: PathBuf,
}

fn said(out: &Output) -> String {
    let text = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .unwrap_or("the output is not UTF-8")
            .to_owned()
    };
    format!("{}{}", text(&out.stdout), text(&out.stderr))
}

impl Project {
    fn new(name: &str, address: &str) -> Result<Project, Box<dyn Error>> {
        let root = scratch::scratch(name)?.join("project");
        fs::create_dir(&root)?;
        let project = Project { root };
        project.git(&["init", "-q", "-b", "develop"])?;
        let digest = Sha256::digest(fs::read(PROGRAM)?);
        let program: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let line = |platform: &str| {
            format!("{platform} {program} {program} https://example.invalid/a.gz\n")
        };
        let lock = format!(
            "hard-eng-lock 1\n{}{}",
            line("darwin-arm64"),
            line("linux-x64")
        );
        project.write(".he/hard-eng.lock", &lock)?;
        project.write("package.json", "{\"name\": \"app\"}\n")?;
        project.commit()?;
        for name in ["develop", "main"] {
            project.git(&["update-ref", &format!("refs/remotes/origin/{name}"), "HEAD"])?;
        }
        let head = [
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ];
        project.git(&head)?;
        project.git(&["remote", "add", "origin", address])?;
        Ok(project)
    }

    fn command(&self, program: &str) -> Command {
        let mut command = named::named(program);
        command
            .current_dir(&self.root)
            .env("PATH", PATH)
            .env("XDG_DATA_HOME", self.root.with_file_name("data"))
            .env_remove("GIT_DIR")
            .env_remove("CLAUDE_PROJECT_DIR");
        command
    }

    fn git(&self, words: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = self
            .command("git")
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
            ])
            .args(["-c", "commit.gpgsign=false"])
            .args(words)
            .output()?;
        assert!(out.status.success(), "{words:?}: {}", said(&out));
        Ok(String::from_utf8(out.stdout)?)
    }

    fn commit(&self) -> Tested {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "-m", "files"])?;
        Ok(())
    }

    fn write(&self, name: &str, text: &str) -> Tested {
        write(&self.root, name, text)
    }

    fn read(&self, name: &str) -> Result<String, Box<dyn Error>> {
        fs::read_to_string(self.root.join(name)).map_err(|why| format!("{name}: {why}").into())
    }

    fn run(&self, words: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let out = self.command(PROGRAM).args(words).output()?;
        Ok((out.status.code(), said(&out)))
    }

    fn installed(&self) -> Result<String, Box<dyn Error>> {
        let (code, told) = self.run(&["install"])?;
        assert_eq!(code, Some(0), "{told}");
        Ok(told)
    }

    fn checked(&self) -> Result<String, Box<dyn Error>> {
        let out = command::program()?
            .current_dir(&self.root)
            .env("PATH", PATH)
            .env_remove("GIT_DIR")
            .env_remove("CLAUDE_PROJECT_DIR")
            .args(["check", "--base", "HEAD"])
            .output()?;
        Ok(said(&out))
    }
}

#[test]
fn a_project_whose_remote_is_a_gitlab_gets_a_pipeline_that_its_judge_passes() -> Tested {
    for (name, address) in [
        ("https", ADDRESS),
        ("ssh", "git@gitlab.com:one/app.git"),
        ("port", "ssh://git@GitLab.example.invalid:2222/one/app.git"),
    ] {
        let project = Project::new(name, address)?;
        let told = project.installed()?;
        for file in [PIPELINE, SCRIPT, TOP] {
            assert!(told.contains(file), "{name}: {told}");
        }
        assert!(!project.root.join(WORKFLOW).exists(), "{name}");
        assert!(project.read(TOP)?.ends_with(INCLUDED), "{name}");
        assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
        let (code, told) = project.run(&["pipeline"])?;
        assert_eq!(code, Some(0), "{name}: {told}");
    }
    Ok(())
}

#[test]
fn another_remote_gets_the_workflow_of_github_until_a_pipeline_file_says_gitlab() -> Tested {
    for address in [
        "https://github.com/gitlab-tools/app.git",
        "https://code.example.invalid/gitlab/app.git",
    ] {
        let name = if address.contains("github") {
            "github"
        } else {
            "other"
        };
        let project = Project::new(name, address)?;
        project.installed()?;
        assert!(project.root.join(WORKFLOW).exists(), "{address}");
        assert!(!project.root.join(PIPELINE).exists(), "{address}");
        // A project that has the workflow already stays with it.
        project.write(TOP, "")?;
        assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
        fs::remove_file(project.root.join(WORKFLOW))?;
        project.installed()?;
        assert!(project.read(TOP)?.ends_with(INCLUDED), "{address}");
        assert!(!project.root.join(WORKFLOW).exists(), "{address}");
    }
    Ok(())
}

#[test]
fn each_written_job_has_a_time_limit_and_only_one_of_a_request_stops_for_a_newer_one() -> Tested {
    let project = Project::new("limits", ADDRESS)?;
    project.write(
        "hard-eng.json",
        "{\"schema_version\": 1, \"base_branch\": \"main\"}\n",
    )?;
    project.installed()?;
    let mut top: yaml_serde::Value = yaml_serde::from_str(&project.read(PIPELINE)?)?;
    top.apply_merge()?;
    for name in ["check", "verify"] {
        let job = &top[name];
        assert_eq!(job["timeout"].as_str(), Some("1 hour"), "{name}");
        assert_eq!(job["variables"]["GIT_DEPTH"].as_str(), Some("0"), "{name}");
        assert_eq!(job["needs"].as_sequence().map(Vec::len), Some(0), "{name}");
        assert_eq!(
            job["cache"]["key"]["files"][0].as_str(),
            Some(".he/hard-eng.lock")
        );
        assert!(job["stage"].is_null(), "{name}");
        let rules = job["rules"].as_sequence().ok_or("no rules")?;
        let rules: Vec<_> = rules
            .iter()
            .map(|rule| {
                (
                    rule["if"].as_str().unwrap_or_default(),
                    rule["interruptible"].as_bool(),
                )
            })
            .collect();
        let pushed = |branch: &str| {
            format!(
                "$CI_PIPELINE_SOURCE =~ /^(push|web|schedule|api|trigger)$/ && $CI_COMMIT_BRANCH == \"{branch}\""
            )
        };
        let (main, develop) = (pushed("main"), pushed("develop"));
        assert_eq!(
            rules,
            [
                ("$CI_PIPELINE_SOURCE == \"merge_request_event\"", Some(true)),
                (main.as_str(), None),
                (develop.as_str(), None),
            ],
            "{name}"
        );
    }
    // A clone that knows no default branch keeps the one of the file.
    project.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
    assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn an_own_pipeline_is_kept_and_told_which_lines_it_needs() -> Tested {
    let project = Project::new("own", ADDRESS)?;
    let own = "stages: [first, second]\nbuild:\n  stage: second\n  script: [make]\n";
    project.write(TOP, own)?;
    for _ in 0..2 {
        let told = project.installed()?;
        assert!(
            told.contains("which holds the jobs of Hard Eng for GitLab. It needs this entry:"),
            "{told}"
        );
        assert!(told.contains(INCLUDED), "{told}");
        assert_eq!(project.read(TOP)?, own);
    }
    assert!(project.read(PIPELINE)?.contains("\n  stage: \"first\"\n"));
    for entry in [
        "include: .he/gitlab-ci.yml\n",
        "include: {local: /.he/gitlab-ci.yml}\n",
        "include:\n  - local: ci/own.yml\n  - local: .he/gitlab-ci.yml\n",
    ] {
        project.write(TOP, &format!("{entry}{own}"))?;
        assert_eq!(
            project.installed()?,
            "hard-eng install: unchanged\n",
            "{entry}"
        );
    }
    project.write(TOP, &format!("{INCLUDED}check:\n  tags: [large]\n{own}"))?;
    assert_eq!(project.installed()?, "hard-eng install: unchanged\n");
    assert_eq!(project.run(&["pipeline"])?.0, Some(0));
    project.write(TOP, &format!("{INCLUDED}verify:\n  script: [make]\n{own}"))?;
    let told = project.installed()?;
    assert!(told.contains("an own job `verify`"), "{told}");
    Ok(())
}

#[test]
fn the_judge_reads_what_the_project_puts_over_the_written_jobs() -> Tested {
    let project = Project::new("over", ADDRESS)?;
    project.installed()?;
    for (own, fault) in [
        (
            "check:\n  variables:\n    PATH: /tmp\n",
            "forbidden-variable: job `check` sets `PATH`",
        ),
        ("verify:\n  when: manual\n", "manual-job: job `verify`"),
        ("check:\n  needs: [build]\n", "job-input: job `check`"),
        (
            "default:\n  hooks:\n    pre_get_sources_script: [export HOME=/tmp]\n",
            "forbidden-variable: job `check` sets `HOME`",
        ),
    ] {
        project.write(TOP, &format!("{INCLUDED}{own}"))?;
        let (code, told) = project.run(&["pipeline"])?;
        assert_eq!(code, Some(1), "{own}: {told}");
        assert!(told.contains(fault), "{own}: {told}");
    }
    project.write(
        TOP,
        "include:\n  - local: .he/gitlab-ci.yml\n  - local: other.yml\n",
    )?;
    let (code, told) = project.run(&["pipeline"])?;
    assert_eq!(code, Some(1), "{told}");
    assert!(
        told.contains("`include` is resolved only by GitLab"),
        "{told}"
    );
    Ok(())
}

#[test]
fn check_stops_a_changed_file_of_the_pipeline_and_a_pipeline_that_drops_it() -> Tested {
    let project = Project::new("strange", ADDRESS)?;
    project.installed()?;
    let told = project.checked()?;
    assert!(told.contains(" 0 failed"), "{told}");
    project.commit()?;
    for (name, from, to) in [
        (PIPELINE, "timeout: 1 hour", "timeout: 2 hours"),
        (SCRIPT, "set -euo pipefail", "set -uo pipefail"),
        (
            TOP,
            "  - local: .he/gitlab-ci.yml\n",
            "  - local: ci/own.yml\n",
        ),
    ] {
        let good = project.read(name)?;
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{name}");
        project.write(name, &bad)?;
        let told = project.checked()?;
        assert!(
            told.contains(&format!("{name}:1 {STRANGE}")),
            "{name}: {told}"
        );
        project.write(name, &good)?;
    }
    let spaced = project
        .read(PIPELINE)?
        .replace("timeout: 1 hour", "timeout: '1 hour'");
    project.write(PIPELINE, &format!("{spaced}\n# a note\n"))?;
    let told = project.checked()?;
    assert!(!told.contains(STRANGE), "{told}");
    project.git(&["reset", "-q", "--hard"])?;
    project.write("requirements.txt", "attrs==25.4.0\n")?;
    project.write("one.py", "ONE = 1\n")?;
    let told = project.checked()?;
    assert!(told.contains(&format!("{SCRIPT}:1 {STRANGE}")), "{told}");
    project.installed()?;
    let told = project.checked()?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

/// Stands for the pinned program: it writes down each call, and a record for the two commands.
const FAKE: &str = r#"#!/bin/sh
echo "$*" >>"$CALLS"
case "$1 $2" in
    "tools path") echo "$TOOLS/bun/1/bun" ;;
    "tools install") mkdir -p "$TOOLS/bun/1"; printf '#!/bin/sh\necho "bun $*" >>"$CALLS"\n' >"$TOOLS/bun/1/bun"; chmod +x "$TOOLS/bun/1/bun" ;;
    "stage --last-passed") if [ "${PASSED-none}" = silent ]; then exit 1; fi; echo "${PASSED-none}" ;;
    "stage "*) echo "${SAID:-parts: check run, verify run}"; exit "${STAGE:-0}" ;;
    "check "* | "verify "*) echo "${HARD_ENG_UNTIL-}" >"$CALLS.until"; mkdir -p "$5/one"; echo {} >"$5/one/a.json"; echo x >"$5/one/a.log"; exit "${CODE:-0}" ;;
esac
"#;

struct Ran {
    code: Option<i32>,
    calls: Vec<String>,
    said: String,
}

impl Project {
    fn job(&self, name: &str, env: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
        let launcher = self.root.join(".he/hard-eng");
        fs::write(&launcher, FAKE)?;
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))?;
        let calls = self.root.with_file_name("calls");
        fs::write(&calls, "")?;
        let data = self.root.with_file_name("data");
        for old in [&data, &self.root.join("hard-eng-records")] {
            if old.exists() {
                fs::remove_dir_all(old)?;
            }
        }
        let out = self
            .command("bash")
            .args([SCRIPT, name])
            .env("CALLS", &calls)
            .env("TOOLS", data.join("hard-eng/tools"))
            .env("CI_MERGE_REQUEST_DIFF_BASE_SHA", "asked")
            .env("CI_COMMIT_BEFORE_SHA", "before")
            .env("CI_COMMIT_SHA", "pushed")
            .env("CI_COMMIT_BRANCH", "develop")
            .env("CI_PIPELINE_SOURCE", "merge_request_event")
            .envs(env.iter().copied())
            .output()?;
        let calls = fs::read_to_string(&calls)?;
        Ok(Ran {
            code: out.status.code(),
            calls: calls
                .lines()
                .filter(|line| !line.starts_with("tools path") && !line.contains("--last-passed"))
                .map(|line| line.split(" --records").next().unwrap_or(line).to_owned())
                .collect(),
            said: said(&out),
        })
    }

    fn with_job(name: &str, settings: &str) -> Result<Project, Box<dyn Error>> {
        let project = Project::new(name, ADDRESS)?;
        let settings =
            format!("{{\"schema_version\": 1, \"base_branch\": \"develop\"{settings}}}\n");
        project.write("hard-eng.json", &settings)?;
        project.installed()?;
        Ok(project)
    }
}

const PACKAGES: &str = "bun install --frozen-lockfile --ignore-scripts";

#[test]
fn a_job_of_a_request_prepares_the_project_and_keeps_only_the_records() -> Tested {
    let project = Project::with_job("job", "")?;
    let ran = project.job("check", &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert_eq!(
        ran.calls,
        [
            "tools install",
            PACKAGES,
            "packages refresh --base asked",
            "check --base asked",
            "scripts --base asked"
        ]
    );
    assert!(project.root.join("hard-eng-records/one/a.json").is_file());
    assert!(!project.root.join("hard-eng-records/one/a.log").exists());
    let ran = project.job("verify", &[])?;
    assert_eq!(
        ran.calls,
        ["tools install", PACKAGES, "verify --base asked"],
        "{}",
        ran.said
    );
    let ran = project.job("verify", &[("CODE", "1")])?;
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert!(!project.root.join("hard-eng-records").exists());
    Ok(())
}

/// GitLab gives each job its own limit, the smaller of its `timeout` and the runner's, counted from the job's start.
#[test]
fn a_gitlab_job_ends_three_minutes_before_its_own_time_limit() -> Tested {
    let project = Project::with_job("job-end", "")?;
    let until = project.root.with_file_name("calls.until");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let started = now - 60;
    let iso = project
        .command("date")
        .args(["-u", "-d", &format!("@{started}"), "+%Y-%m-%dT%H:%M:%SZ"])
        .output()?;
    let iso = String::from_utf8(iso.stdout)?.trim().to_owned();
    for limit in [7200, 1200] {
        let given = limit.to_string();
        let env = [
            ("CI_JOB_TIMEOUT", given.as_str()),
            ("CI_JOB_STARTED_AT", iso.as_str()),
        ];
        let ran = project.job("verify", &env)?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        let end: u64 = fs::read_to_string(&until)?.trim().parse()?;
        assert_eq!(end, started + limit - 180, "{limit}");
    }
    // An older GitLab names no limit: the hour that the written jobs set.
    let ran = project.job("verify", &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    let end: u64 = fs::read_to_string(&until)?.trim().parse()?;
    assert!((now + 3420..now + 3430).contains(&end), "{end}");
    Ok(())
}

#[test]
fn a_job_installs_each_folder_of_packages_after_the_root() -> Tested {
    let project = Project::with_job("job-listed", ", \"packages\": [\"web\"]")?;
    project.write("web/package.json", "{\"name\": \"web\"}\n")?;
    let ran = project.job("verify", &[])?;
    let listed = format!("{PACKAGES} --cwd web");
    assert_eq!(
        ran.calls,
        ["tools install", PACKAGES, &listed, "verify --base asked"],
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_job_after_a_merge_runs_only_what_the_request_did_not_prove() -> Tested {
    let project = Project::with_job("job-push", "")?;
    let push = ("CI_PIPELINE_SOURCE", "push");
    let asked = "stage --root . --base before --base-branch develop";
    for (said, stage, runs) in [
        (
            "reused: 3\nparts: check covered, verify run",
            "0",
            [false, true],
        ),
        ("parts: check nothing, verify covered", "0", [false, false]),
        ("parts: check covered, verify covered", "1", [true, true]),
        ("no answer", "0", [true, true]),
    ] {
        for (name, runs) in ["check", "verify"].into_iter().zip(runs) {
            let ran = project.job(name, &[push, ("SAID", said), ("STAGE", stage)])?;
            assert_eq!(ran.code, Some(0), "{said}: {}", ran.said);
            assert_eq!(
                ran.calls.get(..3).ok_or("too few calls")?,
                ["tools install bun", PACKAGES, asked]
            );
            let command = format!("{name} --base before");
            assert_eq!(
                ran.calls.contains(&command),
                runs,
                "{name} {said}: {:?}",
                ran.calls
            );
        }
    }
    Ok(())
}

/// GitLab names a commit of zeros as the one before the first push of a branch.
#[test]
fn the_first_push_of_a_branch_judges_each_file() -> Tested {
    let project = Project::with_job("job-first-push", "")?;
    let none = "0".repeat(40);
    let push = [
        ("CI_PIPELINE_SOURCE", "push"),
        ("CI_COMMIT_BEFORE_SHA", none.as_str()),
    ];
    for name in ["check", "verify"] {
        let ran = project.job(name, &push)?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        let command = format!("{name} --base {none}");
        assert!(ran.calls.contains(&command), "{:?}", ran.calls);
    }
    Ok(())
}

/// Such a start names no commit before it. What the branch holds since the last commit that passed is judged,
/// because a push that failed can lie between the two.
#[test]
fn a_start_by_hand_judges_what_came_after_the_last_commit_that_passed() -> Tested {
    let project = Project::with_job("job-by-hand", "")?;
    for source in ["web", "schedule", "api", "trigger"] {
        for name in ["check", "verify"] {
            let run = |passed: &str| {
                let source = ("CI_PIPELINE_SOURCE", source);
                let before = ("CI_COMMIT_BEFORE_SHA", &*"0".repeat(40));
                project.job(name, &[source, before, ("PASSED", passed)])
            };
            let ran = run("older")?;
            assert_eq!(ran.code, Some(0), "{}", ran.said);
            let command = format!("{name} --base older");
            assert!(ran.calls.contains(&command), "{:?}", ran.calls);
            let ran = run("pushed")?;
            assert_eq!(ran.code, Some(0), "{}", ran.said);
            assert_eq!(ran.calls, [""; 0]);
            for passed in ["none", "red older", "silent"] {
                let ran = run(passed)?;
                assert_eq!(ran.code, Some(1), "{passed}: {}", ran.said);
                assert!(ran.said.contains("nothing was judged"), "{}", ran.said);
                assert_eq!(ran.calls, [""; 0], "{passed}");
            }
        }
    }
    Ok(())
}

/// Else a small green push would hide the failed one below it.
#[test]
fn a_push_after_a_failed_one_judges_both() -> Tested {
    let project = Project::with_job("job-after-red", "")?;
    project.commit()?;
    let mut commits = Vec::new();
    for text in ["one", "two"] {
        project.write("one.txt", text)?;
        project.commit()?;
        commits.push(project.git(&["rev-parse", "HEAD"])?.trim().to_owned());
    }
    let [passed, failed] = commits.as_slice() else {
        return Err("not two commits".into());
    };
    let other = project.git(&["commit-tree", "-m", "other", "HEAD^{tree}"])?;
    let covered = ("SAID", "parts: check covered, verify covered");
    for name in ["check", "verify"] {
        let run = |last: &str| {
            let source = ("CI_PIPELINE_SOURCE", "push");
            let before = ("CI_COMMIT_BEFORE_SHA", failed.as_str());
            project.job(name, &[source, before, covered, ("PASSED", last)])
        };
        for last in [passed.clone(), format!("red {passed}")] {
            let ran = run(&last)?;
            assert_eq!(ran.code, Some(0), "{}", ran.said);
            let command = format!("{name} --base {passed}");
            assert!(ran.calls.contains(&command), "{:?}", ran.calls);
            assert!(!ran.calls.iter().any(|call| call.starts_with("stage")));
        }
        // With no older commit the job takes the one before the push, and the merge request can prove it.
        for last in [failed.as_str(), "none", "silent", other.trim()] {
            let ran = run(last)?;
            assert_eq!(ran.code, Some(0), "{last}: {}", ran.said);
            let asked = format!("stage --root . --base {failed} --base-branch develop");
            assert_eq!(ran.calls.last(), Some(&asked), "{last}");
        }
    }
    Ok(())
}

/// Each of these keeps install from making the script again, so no text would stand beside the changed one.
#[test]
fn a_changed_script_cannot_hide_behind_a_file_that_install_cannot_read() -> Tested {
    let base = "\"base_branch\": \"develop\"";
    let settings = format!("{{\"schema_version\": 1, {base}}}\n");
    let without = "{\"schema_version\": 1}\n";
    for (name, file, text) in [
        ("twice", TOP, format!("{INCLUDED}a: 1\na: 2\n")),
        (
            "header",
            TOP,
            format!("spec:\n  inputs: {{}}\n---\n{INCLUDED}"),
        ),
        ("no-base", "hard-eng.json", without.to_owned()),
    ] {
        let project = Project::new(&format!("hide-{name}"), ADDRESS)?;
        project.write("hard-eng.json", &settings)?;
        project.installed()?;
        project.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
        project.commit()?;
        assert!(!project.checked()?.contains(STRANGE), "{name}");
        let changed = project.read(SCRIPT)?.replace("set -euo pipefail", "set -u");
        project.write(SCRIPT, &changed)?;
        project.write(file, &text)?;
        let told = project.checked()?;
        assert!(told.contains(STRANGE), "{name}: {told}");
        let stamped = project.read(PIPELINE)?;
        let (_, plain) = stamped.split_once('\n').ok_or("no stamp")?;
        project.write(PIPELINE, plain)?;
        let told = project.checked()?;
        assert!(told.contains(STRANGE), "{name} with no stamp: {told}");
    }
    Ok(())
}

/// A checkout of GitLab has no `origin/HEAD`, and its job names the default branch.
#[test]
fn a_sound_project_that_names_no_base_branch_has_no_finding_in_a_job() -> Tested {
    let project = Project::new("no-base-job", ADDRESS)?;
    project.write("hard-eng.json", "{\"schema_version\": 1}\n")?;
    project.installed()?;
    project.git(&["symbolic-ref", "-d", "refs/remotes/origin/HEAD"])?;
    project.commit()?;
    project.write("package.json", "{\"name\": \"app\", \"private\": true}\n")?;
    project.commit()?;
    let head = project.git(&["rev-parse", "HEAD"])?;
    let mut check = command::program()?;
    check
        .current_dir(&project.root)
        .env("PATH", PATH)
        .envs([
            ("GITLAB_CI", "true"),
            ("CI_DEFAULT_BRANCH", "develop"),
            ("CI_PROJECT_PATH", "one/app"),
            ("CI_PIPELINE_ID", "1"),
            ("CI_JOB_ID", "2"),
            ("CI_PIPELINE_SOURCE", "merge_request_event"),
            ("CI_JOB_NAME", "check"),
            ("CI_COMMIT_SHA", head.trim()),
        ])
        .args(["check", "--base", "HEAD~1"]);
    let told = said(&check.output()?);
    assert!(
        told.contains("3 passed here, 0 failed") || told.contains("4 passed here, 0 failed"),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_change_after_a_pipeline_that_cannot_be_read_landed_is_still_a_finding() -> Tested {
    let project = Project::new("unread-base", ADDRESS)?;
    project.installed()?;
    project.write(TOP, &format!("{INCLUDED}a: 1\na: 2\n"))?;
    project.commit()?;
    for name in [SCRIPT, ".he/hard-eng"] {
        let sound = project.read(name)?;
        project.write(name, &format!("{sound}exit 0\n"))?;
        let told = project.checked()?;
        assert!(told.contains(&format!("{name}:1 {STRANGE}")), "{told}");
        project.write(name, &sound)?;
    }
    Ok(())
}

/// A formatter or a person can leave an own pipeline that holds only comments.
#[test]
fn a_pipeline_of_comments_is_kept() -> Tested {
    let project = Project::new("comments", ADDRESS)?;
    let own = "# deploy:\n#   script: [make]\n";
    project.write(TOP, own)?;
    let told = project.installed()?;
    assert!(told.contains(INCLUDED), "{told}");
    assert_eq!(project.read(TOP)?, own);
    Ok(())
}

#[test]
fn the_files_of_a_second_host_are_a_finding_and_hide_no_change() -> Tested {
    const OTHER: &str = "it is for another host than the one of the project";
    let address = "https://code.example.invalid/one/app.git";
    let project = Project::new("two-hosts", address)?;
    project.write(TOP, "")?;
    project.installed()?;
    project.commit()?;
    let changed = project.read(SCRIPT)?.replace("set -euo pipefail", "set -u");
    project.write(SCRIPT, &changed)?;
    let github = Project::new("two-hosts-github", address)?;
    github.installed()?;
    project.write(".github/workflows/ci.yml", &github.read(WORKFLOW)?)?;
    let told = project.checked()?;
    let either = [
        format!("{SCRIPT}:1 {STRANGE}"),
        format!("{WORKFLOW}:1 {STRANGE}"),
    ];
    assert!(either.iter().any(|line| told.contains(line)), "{told}");
    assert!(told.contains(OTHER), "{told}");
    github.git(&["remote", "add", "copy", "https://gitlab.com/one/app.git"])?;
    assert_eq!(github.installed()?, "hard-eng install: unchanged\n");
    Ok(())
}

#[test]
fn a_host_that_is_neither_of_the_two_is_told_what_starts_there() -> Tested {
    const TOLD: &str = "code.example.invalid is not GitHub or GitLab";
    let project = Project::new("third-host", "https://code.example.invalid/one/app.git")?;
    let told = project.installed()?;
    assert!(told.contains(TOLD), "{told}");
    // The printed step for a GitLab of another name.
    fs::remove_file(project.root.join(WORKFLOW))?;
    project.write(TOP, "")?;
    let told = project.installed()?;
    assert!(told.contains(PIPELINE) && !told.contains(TOLD), "{told}");
    for (name, address) in [
        ("third-github", "git@github.com:one/app.git"),
        (
            "third-company",
            "https://github.example.invalid/one/app.git",
        ),
        ("third-gitlab", ADDRESS),
    ] {
        let told = Project::new(name, address)?.installed()?;
        assert!(!told.contains("is not GitHub or GitLab"), "{told}");
    }
    Ok(())
}

/// GitLab then starts no job of Hard Eng, or none whose answer counts.
#[test]
fn a_pipeline_that_starts_neither_job_any_more_is_a_finding() -> Tested {
    const OTHER: &str = "https://code.example.invalid/one/app.git";
    let project = Project::new("gone", ADDRESS)?;
    project.installed()?;
    project.commit()?;
    let of = |name: &str| format!("{name}:1 {STRANGE}");
    for address in [ADDRESS, OTHER] {
        project.git(&["remote", "set-url", "origin", address])?;
        for (gone, named) in [
            (&[TOP][..], TOP),
            (&[PIPELINE, SCRIPT], PIPELINE),
            (&[TOP, PIPELINE], PIPELINE),
            (&[TOP, PIPELINE, SCRIPT], PIPELINE),
        ] {
            project.git(&[&["rm", "-q", "--"], gone].concat())?;
            let told = project.checked()?;
            assert!(told.contains(&of(named)), "{address} {gone:?}: {told}");
            project.git(&["reset", "-q", "--hard"])?;
        }
        project.write(TOP, "")?;
        let told = project.checked()?;
        assert!(told.contains(&of(TOP)), "{address}: {told}");
        project.git(&["mv", "-f", TOP, "other.yml"])?;
        let told = project.checked()?;
        assert!(told.contains(&of(TOP)), "{address}: {told}");
        project.git(&["reset", "-q", "--hard"])?;
    }
    // Taking Hard Eng out as a whole, or moving to the other host, is no finding of this kind.
    project.git(&["rm", "-q", "-r", "--", TOP, PIPELINE, SCRIPT])?;
    project.installed()?;
    let told = project.checked()?;
    assert!(!told.contains(STRANGE), "{told}");
    project.git(&["reset", "-q", "--hard"])?;
    project.git(&["clean", "-q", "-f", "-d"])?;
    project.git(&["rm", "-q", "-r", "--", TOP, ".he"])?;
    let told = project.checked()?;
    assert!(!told.contains(&of(PIPELINE)), "{told}");
    assert!(!told.contains(&of(TOP)), "{told}");
    Ok(())
}

#[test]
fn an_own_line_that_can_leave_a_job_out_is_a_finding() -> Tested {
    let project = Project::new("left-out", ADDRESS)?;
    project.installed()?;
    project.commit()?;
    let bad = [
        "include:\n  - local: .he/gitlab-ci.yml\n    rules:\n      - when: never\n".to_owned(),
        format!("{INCLUDED}check:\n  allow_failure: true\n"),
        format!("{INCLUDED}verify:\n  rules: [{{when: never}}]\n"),
        format!("{INCLUDED}check:\n  before_script: [exit 0]\n"),
        format!("{INCLUDED}.a: &a\n  only: [tags]\nverify:\n  <<: *a\n"),
        format!("{INCLUDED}check:\n"),
    ];
    for own in bad {
        project.write(TOP, &own)?;
        let told = project.checked()?;
        assert!(
            told.contains(&format!("{TOP}:1 {STRANGE}")),
            "{own}: {told}"
        );
    }
    let good = "check:\n  tags: [big]\n  timeout: 2 hours\n  variables: {SIZE: \"1\"}\nbuild:\n  script: [make]\n  allow_failure: true\n";
    project.write(TOP, &format!("{INCLUDED}{good}"))?;
    let told = project.checked()?;
    assert!(!told.contains(STRANGE), "{told}");
    Ok(())
}

/// The address decides the host where the files name none, or name two.
#[test]
fn a_stored_answer_does_not_outlive_a_change_of_the_address() -> Tested {
    let project = Project::new("moved", "https://code.example.invalid/one/app.git")?;
    project.installed()?;
    let workflow = project.read(WORKFLOW)?;
    project.git(&["remote", "set-url", "origin", ADDRESS])?;
    fs::remove_file(project.root.join(WORKFLOW))?;
    project.installed()?;
    fs::remove_file(project.root.join(TOP))?;
    project.write(WORKFLOW, &workflow)?;
    let told = project.checked()?;
    let of_github = format!("{WORKFLOW}:1 {STRANGE}");
    let of_gitlab = format!("{SCRIPT}:1 {STRANGE}");
    assert!(told.contains(&of_github), "{told}");
    assert!(!told.contains(&of_gitlab), "{told}");
    project.git(&[
        "remote",
        "set-url",
        "origin",
        "https://github.com/one/app.git",
    ])?;
    let told = project.checked()?;
    assert!(told.contains(&of_gitlab), "{told}");
    assert!(!told.contains(&of_github), "{told}");
    Ok(())
}

#[test]
fn the_tools_of_a_job_are_cached_only_when_one_was_new() -> Tested {
    let project = Project::with_job("job-cache", "")?;
    let cache = project.root.join(".hard-eng-cache");
    let ran = project.job("verify", &[("CODE", "1")])?;
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert!(cache.join("tools/bun/1/bun").is_file(), "{}", ran.said);
    std::os::unix::fs::symlink("/etc/passwd", cache.join("tools/bun/1/link"))?;
    let ran = project.job("verify", &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(!cache.exists(), "{}", ran.said);
    let tools = project
        .root
        .with_file_name("data")
        .join("hard-eng/tools/bun/1");
    assert!(tools.join("bun").is_file() && !tools.join("link").exists());
    Ok(())
}

#[test]
fn each_prepare_command_starts_in_the_top_folder_and_a_failed_one_ends_the_job() -> Tested {
    let good = r#", "prepare": ["mkdir -p sub && cd sub", "echo \"it's $ONE\" >said; command -v bun >found"], "prepare_variables": ["ONE", "TWO"]"#;
    let project = Project::with_job("job-prepare", good)?;
    let ran = project.job("verify", &[("ONE", "a word")])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert_eq!(project.read("said")?, "it's a word\n");
    assert!(project.read("found")?.ends_with("/bun\n"));
    assert!(!project.root.join("sub/said").exists());
    let project = Project::with_job(
        "job-prepare-bad",
        ", \"prepare\": [\"false\", \"touch later\"]",
    )?;
    let ran = project.job("verify", &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert!(ran.said.contains("the job `verify` failed"), "{}", ran.said);
    assert!(!project.root.join("later").exists());
    assert!(!ran.calls.iter().any(|call| call.starts_with("verify")));
    Ok(())
}

#[test]
fn the_script_names_the_programs_and_browsers_that_the_project_needs() -> Tested {
    let project = Project::with_job("job-dart", ", \"dart\": \"3.13.1\"")?;
    assert!(project.read(SCRIPT)?.contains("\nneed git curl\n"));
    project.write(
        "api/pubspec.yaml",
        "name: api\nenvironment:\n  sdk: ^3.9.0\n",
    )?;
    project.installed()?;
    let script = project.read(SCRIPT)?;
    assert!(script.contains("\nneed git curl unzip\n"), "{script}");
    assert!(script.contains("(cd -- api && dart pub get)"), "{script}");
    assert!(!script.contains("webkit"));
    let screens = r#", "screens": {"apps": [{"app": ".", "words": ["--start", "bun run start"]}]}"#;
    let project = Project::with_job("job-screens", screens)?;
    assert!(
        project
            .read(SCRIPT)?
            .contains(".he/hard-eng tools install webkit\n")
    );
    assert!(project.read(SCRIPT)?.contains("\nneed git curl python3"));
    assert!(
        project
            .read(PIPELINE)?
            .contains("image: mcr.microsoft.com/playwright:")
    );
    Ok(())
}
