mod deployed;
#[path = "own_checks/forms.rs"]
mod forms;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const PROJECT: &str = ".github/workflows/project.yml";
const LIST: &str = "hard-eng.json";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(fs::write(file, body)?)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// The findings about own checks after one run of `check`, each as `file:line rule`, and what the notes say of them.
fn said(repo: &Repo, result: Outcome) -> Result<Vec<String>, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    assert_eq!(record.map(|it| it.result), Some(result), "{said}");
    let own = said.lines().filter(|line| line.contains(" own-check-"));
    Ok(own.map(str::to_owned).collect())
}

fn places(said: &[String]) -> Vec<&str> {
    let place = |line: &str| line.split_once(": ").map(|(place, _)| place.len());
    said.iter()
        .map(|line| {
            line.get(..place(line).unwrap_or(line.len()))
                .unwrap_or(line)
        })
        .collect()
}

fn job(name: &str, run: &str) -> String {
    format!(
        "  {name}:\n    runs-on: ubuntu-latest\n    timeout-minutes: 10\n    steps:\n      - run: {run}\n"
    )
}

fn on_request(jobs: &[String]) -> String {
    format!("on:\n  pull_request:\njobs:\n{}", jobs.concat())
}

fn listed(repo: &Repo, entries: &str) -> Fine {
    let plain = r#"{"schema_version": 1, "deploy_units": []"#;
    put(
        repo,
        LIST,
        &format!("{plain}, \"own_checks\": [{entries}]}}\n"),
    )
}

fn entry(check: &str, minutes: u64) -> String {
    format!(
        r#"{{"check": "{check}", "why": "no other check builds the app for Android", "minutes": {minutes}, "caught": "a wrong icon file on 3 May"}}"#
    )
}

#[test]
fn a_new_check_that_nobody_listed_is_refused_and_an_old_one_stops_nothing() -> Fine {
    let mut repo = ready("own-check-new")?;
    put(&repo, PROJECT, &on_request(&[job("bundle", "make bundle")]))?;
    commit(&mut repo)?;
    let two = [
        job("bundle", "make bundle"),
        job("journeys", "make journeys"),
    ];
    put(&repo, PROJECT, &on_request(&two))?;
    let refused = said(&repo, Outcome::Failure)?;
    assert_eq!(
        places(&refused),
        [".github/workflows/project.yml:9 own-check-unknown"]
    );
    assert!(
        refused.concat().contains("#journeys` is new"),
        "{refused:?}"
    );
    listed(&repo, &entry(&format!("{PROJECT}#journeys"), 6))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(&repo, PROJECT, &on_request(&two[..1]))?;
    listed(&repo, "")?;
    repo.append(PROJECT, "# The build of the shop.\n")?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn a_deploy_and_a_run_that_no_request_waits_for_need_no_entry() -> Fine {
    let mut repo = ready("own-check-others")?;
    commit(&mut repo)?;
    let weekly = format!(
        "on:\n  schedule: [{{cron: '0 3 * * 0'}}]\n  workflow_dispatch:\njobs:\n{}",
        job("all", "make all")
    );
    put(&repo, ".github/workflows/weekly.yml", &weekly)?;
    let site = "on:\n  push:\n    branches: [main]\n  pull_request:\nconcurrency: {group: site, cancel-in-progress: false}\njobs:\n  after:\n    if: github.event_name == 'push'\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps: [{run: make look}]\n  deploy:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    environment: staging\n    steps: [{run: ./deploy.sh}]\n";
    put(&repo, ".github/workflows/site.yml", site)?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    let hidden = site.replace("./deploy.sh", "make journeys");
    let hidden = hidden.replace("    environment: staging\n", "");
    put(&repo, ".github/workflows/site.yml", &hidden)?;
    assert_eq!(
        places(&said(&repo, Outcome::Failure)?),
        [".github/workflows/site.yml:12 own-check-unknown"]
    );
    Ok(())
}

#[test]
fn a_deploy_with_any_name_needs_no_entry_and_one_that_a_job_starts_by_hand_neither() -> Fine {
    let mut repo = ready("own-check-previews")?;
    let old = on_request(&[job("bundle", "make bundle")]);
    put(&repo, PROJECT, &old)?;
    let by_hand = "on:\n  workflow_dispatch:\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    environment: staging\n    steps: [{run: vercel deploy}]\n";
    put(&repo, ".github/workflows/dep.yml", by_hand)?;
    commit(&mut repo)?;
    for run in ["vercel deploy", "npm ci && npx wrangler pages deploy dist"] {
        put(&repo, PROJECT, &(old.clone() + &job("preview", run)))?;
        assert_eq!(said(&repo, Outcome::Success)?, [""; 0], "{run}");
    }
    let starts = "make bundle && gh workflow run dep.yml";
    put(&repo, PROJECT, &old.replace("make bundle", starts))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(&repo, PROJECT, &(old + &job("preview", "echo deploy")))?;
    assert_eq!(said(&repo, Outcome::Failure)?.len(), 1);
    Ok(())
}

#[test]
fn a_run_that_a_push_of_open_work_starts_is_a_check_of_the_request() -> Fine {
    let mut repo = ready("own-check-pushes")?;
    commit(&mut repo)?;
    let on = |push: &str| format!("on:\n  push:{push}\njobs:\n{}", job("look", "make look"));
    for (push, result, count) in [
        ("", Outcome::Failure, 1),
        (" {branches-ignore: [main]}", Outcome::Failure, 1),
        (" {branches: ['feature/**']}", Outcome::Failure, 1),
        (" {branches: [main]}", Outcome::Success, 0),
        (" {branches: [main, 'release/**']}", Outcome::Success, 0),
        (" {tags: ['v*']}", Outcome::Success, 0),
    ] {
        put(&repo, PROJECT, &on(push))?;
        assert_eq!(said(&repo, result)?.len(), count, "{push}");
    }
    Ok(())
}

#[test]
fn a_step_that_writes_files_or_shows_a_version_repeats_no_check() -> Fine {
    let mut repo = ready("own-check-writes")?;
    let old = on_request(&[job("bundle", "make bundle")]);
    put(&repo, PROJECT, &old)?;
    commit(&mut repo)?;
    let writes = [
        "npx prettier --write CHANGELOG.md && npm publish",
        "ruff format client",
        "biome format --write .",
        "dart format lib",
        "ruff --version",
        "ruff clean",
        "npx eslint --fix .",
        "uvx ruff check --fix-only .",
        "npx biome check --apply .",
        "npx eslint --init",
        "npx eslint --print-config a.js",
        "npx knip --fix",
        "mypy --install-types --non-interactive",
    ];
    put(
        &repo,
        PROJECT,
        &old.replace(
            "make bundle",
            &format!("|\n          {}", writes.join("\n          ")),
        ),
    )?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    let looks = [
        ("npx prettier --check .", "`prettier`"),
        ("ruff format --check .", "`ruff format`"),
        ("ruff check .", "`ruff check`"),
        ("biome ci .", "`biome ci`"),
        ("dart format --set-exit-if-changed .", "`dart format`"),
    ];
    for (run, name) in looks {
        put(&repo, PROJECT, &old.replace("make bundle", run))?;
        let refused = said(&repo, Outcome::Failure)?.concat();
        assert!(refused.contains(name), "{run}: {refused}");
    }
    Ok(())
}

#[test]
fn a_hook_is_judged_by_each_command_that_it_runs() -> Fine {
    let mut repo = ready("own-check-hook-lines")?;
    commit(&mut repo)?;
    let hook = ".githooks/pre-commit";
    for run in [
        ".he/hard-eng check && make look",
        "make look # hard-eng",
        "make hard-eng-look",
        "exec make look",
    ] {
        put(&repo, hook, &format!("#!/bin/sh\n{run}\n"))?;
        assert_eq!(said(&repo, Outcome::Failure)?.len(), 1, "{run}");
    }
    put(
        &repo,
        hook,
        "#!/bin/sh\nset -e\ncd \"$(git rev-parse --show-toplevel)\"\nexec ./.he/hard-eng verify --base main\n",
    )?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    let list = "pre-commit:\n  commands:\n    all:\n      run: .he/hard-eng check\n";
    put(&repo, "lefthook.yml", list)?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(
        &repo,
        "lefthook.yml",
        &list.replace("check", "check && make look"),
    )?;
    assert_eq!(said(&repo, Outcome::Failure)?.len(), 1);
    fs::remove_file(repo.root.join("lefthook.yml"))?;
    let agent = |event: &str, command: &str| {
        format!(
            r#"{{"hooks": {{"{event}": [{{"hooks": [{{"type": "command", "command": "{command}"}}]}}]}}}}"#
        )
    };
    for (event, command, count) in [
        ("Stop", ".he/hard-eng hook; make look", 1),
        ("SessionStart", "bun install", 0),
        ("Stop", ".he/hard-eng hook", 0),
    ] {
        put(&repo, ".claude/settings.json", &agent(event, command))?;
        let result = if count == 0 {
            Outcome::Success
        } else {
            Outcome::Failure
        };
        assert_eq!(said(&repo, result)?.len(), count, "{event} {command}");
    }
    Ok(())
}

#[test]
fn a_step_that_does_what_the_program_does_is_refused_in_an_old_job_too() -> Fine {
    let mut repo = ready("own-check-repeats")?;
    let old = on_request(&[job("bundle", "make bundle")]);
    put(&repo, PROJECT, &old)?;
    put(&repo, "scripts/all.sh", "make bundle\n")?;
    commit(&mut repo)?;
    for run in [
        "bunx tsc --noEmit",
        "node_modules/.bin/tsc --noEmit",
        "dart analyze --fatal-infos .",
        "uv run --no-sync --with pyright==1.1.414 pyright",
        "python3 -m py_compile tool.py",
        "bash -n deploy.sh",
        "npx fallow@3 --only dupes",
    ] {
        put(&repo, PROJECT, &old.replace("make bundle", run))?;
        assert_eq!(
            places(&said(&repo, Outcome::Failure)?),
            [".github/workflows/project.yml:4 own-check-repeats"],
            "{run}"
        );
    }
    put(
        &repo,
        PROJECT,
        &old.replace("make bundle", "bash scripts/all.sh"),
    )?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(&repo, "scripts/all.sh", "bunx tsc --noEmit\n")?;
    let through = said(&repo, Outcome::Failure)?;
    assert!(through.concat().contains("`tsc`"), "{through:?}");
    commit(&mut repo)?;
    repo.append("scripts/all.sh", "make more\n")?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(
        &repo,
        "scripts/web/package.json",
        r#"{"scripts": {"types": "tsc --noEmit"}}"#,
    )?;
    for run in [
        "bun run build",
        "bunx tsc -b",
        "flutter build web",
        "bash scripts/tsc-notes.sh",
        "bash scripts/load.sh -n 5",
        "cargo types\n        working-directory: scripts/web",
    ] {
        put(&repo, PROJECT, &old.replace("make bundle", run))?;
        assert_eq!(said(&repo, Outcome::Success)?, [""; 0], "{run}");
    }
    put(
        &repo,
        PROJECT,
        &old.replace("make bundle", "bunx tsc --noEmit"),
    )?;
    listed(&repo, &entry(&format!("{PROJECT}#bundle"), 6))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn an_entry_goes_with_its_check_and_tells_the_true_time() -> Fine {
    let mut repo = ready("own-check-list")?;
    let name = format!("{PROJECT}#bundle");
    put(&repo, PROJECT, &on_request(&[job("bundle", "make bundle")]))?;
    listed(&repo, &entry(&name, 6))?;
    commit(&mut repo)?;
    let long = on_request(&[job("bundle", "make bundle")]);
    for limit in ["timeout-minutes: 20", "continue-on-error: false"] {
        put(&repo, PROJECT, &long.replace("timeout-minutes: 10", limit))?;
        let far = said(&repo, Outcome::Failure)?;
        assert_eq!(
            places(&far),
            [".github/workflows/project.yml:4 own-check-limit"],
            "{limit}"
        );
    }
    fs::remove_file(repo.root.join(PROJECT))?;
    let gone = said(&repo, Outcome::Failure)?;
    assert_eq!(places(&gone), ["hard-eng.json:1 own-check-gone"]);
    listed(&repo, "")?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn an_entry_without_a_true_reason_is_no_entry() -> Fine {
    let mut repo = ready("own-check-reason")?;
    put(&repo, PROJECT, &on_request(&[job("bundle", "make bundle")]))?;
    commit(&mut repo)?;
    let whole = entry(&format!("{PROJECT}#bundle"), 6);
    for (held, wanted) in [
        ("no other check builds the app for Android", "needed here"),
        ("a wrong icon file on 3 May", ""),
        ("\"minutes\": 6", "\"minutes\": 0"),
    ] {
        listed(&repo, &whole.replace(held, wanted))?;
        let out = repo.run("check")?;
        let said = text(&out.stdout) + &text(&out.stderr);
        assert!(said.contains("own_checks"), "{wanted:?}: {said}");
    }
    Ok(())
}

#[test]
fn a_check_that_moved_or_got_another_name_is_no_new_one() -> Fine {
    let mut repo = ready("own-check-moved")?;
    let kept = job("kept", "make kept");
    let both = on_request(&[kept.clone(), job("bundle", "make bundle")]);
    put(&repo, PROJECT, &both)?;
    put(&repo, ".githooks/commit-msg", "make words\n")?;
    commit(&mut repo)?;
    put(&repo, PROJECT, &both.replace("  bundle:", "  build:"))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(&repo, PROJECT, &on_request(&[kept]))?;
    let other = ".github/workflows/other.yml";
    let moved = [job("bundle", "make bundle")];
    put(&repo, other, &on_request(&moved))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    let twice = [job("bundle", "make bundle"), job("more", "make bundle")];
    put(&repo, other, &on_request(&twice))?;
    assert_eq!(said(&repo, Outcome::Failure)?.len(), 1);
    put(&repo, PROJECT, &both)?;
    fs::remove_file(repo.root.join(other))?;
    fs::remove_file(repo.root.join(".githooks/commit-msg"))?;
    put(&repo, ".husky/pre-push", "make journeys\n")?;
    assert_eq!(
        places(&said(&repo, Outcome::Failure)?),
        [".husky/pre-push:1 own-check-unknown"]
    );
    Ok(())
}

#[test]
fn a_job_behind_a_filter_counts_and_a_called_one_needs_no_limit() -> Fine {
    let mut repo = ready("own-check-calls")?;
    let old = on_request(&[job("changes", "make changes")]);
    put(&repo, PROJECT, &old)?;
    commit(&mut repo)?;
    let web = job("web", "make web").replace(
        "    runs-on",
        "    needs: changes\n    if: needs.changes.outputs.web == 'true'\n    runs-on",
    );
    put(&repo, PROJECT, &(old.clone() + &web))?;
    assert_eq!(
        places(&said(&repo, Outcome::Failure)?),
        [".github/workflows/project.yml:9 own-check-unknown"]
    );
    let scan = "  scan:\n    uses: acme/ci/.github/workflows/scan.yml@v1\n";
    put(&repo, PROJECT, &(old.clone() + scan))?;
    assert_eq!(said(&repo, Outcome::Failure)?.len(), 1);
    listed(&repo, &entry(&format!("{PROJECT}#scan"), 3))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    put(&repo, PROJECT, &old)?;
    listed(&repo, "")?;
    let closed = on_request(&[job("sweep", "make sweep")]);
    let closed = closed.replace("  pull_request:", "  pull_request: {types: [closed]}");
    put(&repo, ".github/workflows/sweep.yml", &closed)?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn a_hook_that_the_program_did_not_write_is_a_check_too() -> Fine {
    let mut repo = ready("own-check-hooks")?;
    commit(&mut repo)?;
    put(&repo, ".githooks/pre-commit", "#!/bin/sh\nmake look\n")?;
    let agent = r#"{"statusLine": {"type": "command", "command": "make line"}, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "make look"}, {"type": "command", "command": ".he/hard-eng hook stop"}]}]}}"#;
    put(&repo, ".claude/settings.json", agent)?;
    assert_eq!(
        places(&said(&repo, Outcome::Failure)?),
        [
            ".claude/settings.json:1 own-check-unknown",
            ".githooks/pre-commit:1 own-check-unknown"
        ]
    );
    let both = [
        entry(".githooks/pre-commit", 1),
        entry(".claude/settings.json#make look", 1),
    ];
    listed(&repo, &both.join(", "))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    listed(&repo, "")?;
    fs::remove_file(repo.root.join(".claude/settings.json"))?;
    put(&repo, ".githooks/pre-commit", "#!/bin/sh\nhard-eng check\n")?;
    put(&repo, ".githooks/post-checkout", "#!/bin/sh\nmake look\n")?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn runs_by_hand_that_a_request_must_show_are_checks_of_the_request() -> Fine {
    let mut repo = ready("own-check-rounds")?;
    put(
        &repo,
        PROJECT,
        &on_request(&[job("gate", "node scripts/gate.mjs")]),
    )?;
    put(&repo, "scripts/gate.mjs", "console.log('fine')\n")?;
    commit(&mut repo)?;
    let rounds = "on:\n  workflow_dispatch:\n    inputs:\n      part:\n        type: choice\n        options: [one, two, three, four, five]\njobs:\n  round:\n    name: round ${{ inputs.part }}\n    runs-on: ubuntu-latest\n    timeout-minutes: 2\n    steps: [{run: make round}]\n";
    put(&repo, ".github/workflows/rounds.yml", rounds)?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    let asks = "const parts = ['one', 'two', 'three', 'four', 'five'];\nawait fetch(`${api}/actions/workflows/rounds.yml/runs?head_sha=${sha}`);\n";
    put(&repo, "scripts/gate.mjs", asks)?;
    let refused = said(&repo, Outcome::Failure)?;
    assert_eq!(
        places(&refused),
        [".github/workflows/rounds.yml:8 own-check-unknown"]
    );
    Ok(())
}
