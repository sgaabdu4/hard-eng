mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use hard_eng::tools::sha256_hex;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const PROJECT: &str = ".github/workflows/project.yml";
const CI: &str = ".github/workflows/ci.yml";
const LOOK: &str = "on:\n  pull_request:\njobs:\n  look:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps: [{run: make look}]\n";
const NOTE: &str = "own-rules: new checks: ";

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

/// The jobs that the note of one run of `check` names, or nothing without a note. The note stops nothing.
fn said(repo: &Repo) -> Result<String, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    let result = record.map(|it| it.result);
    assert_eq!(result, Some(Outcome::Success), "{said}");
    let notes: Vec<&str> = said
        .lines()
        .filter_map(|line| Some(line.split_once(NOTE)?.1))
        .collect();
    assert!(notes.len() <= 1, "{said}");
    let jobs = notes.first().map(|note| {
        let (jobs, ask) = note
            .split_once(". Take out repeats. ")
            .unwrap_or((note, ""));
        assert!(ask.ends_with("what it caught"), "{note}");
        jobs.to_owned()
    });
    Ok(jobs.unwrap_or_default())
}

fn job(name: &str, run: &str) -> String {
    format!(
        "  {name}:\n    runs-on: ubuntu-latest\n    timeout-minutes: 10\n    steps:\n      - run: {run}\n"
    )
}

fn on_request(jobs: &[String]) -> String {
    format!("on:\n  pull_request:\njobs:\n{}", jobs.concat())
}

#[test]
fn a_new_job_is_told_in_one_note_and_an_old_one_says_nothing() -> Fine {
    let mut repo = ready("own-check-new")?;
    let bundle = job("bundle", "make bundle");
    put(&repo, PROJECT, &on_request(std::slice::from_ref(&bundle)))?;
    commit(&mut repo)?;
    let slow = job("slow", "make slow").replace("    timeout-minutes: 10\n", "");
    let scan = "  scan:\n    uses: acme/ci/.github/workflows/scan.yml@v1\n".to_owned();
    let journeys = job("journeys", "npx eslint .");
    put(
        &repo,
        PROJECT,
        &on_request(&[bundle.clone(), journeys, scan, slow]),
    )?;
    assert_eq!(
        said(&repo)?,
        format!(
            "{PROJECT}#journeys (up to 10 minutes; runs `eslint`, whose work check does with its own tool), {PROJECT}#scan, {PROJECT}#slow (no time limit)"
        )
    );
    put(&repo, PROJECT, &on_request(&[job("bundle", "make all")]))?;
    repo.append(PROJECT, "# The build of the shop.\n")?;
    assert_eq!(said(&repo)?, "");
    let many = ["a", "b", "c", "d", "e", "f", "g"].map(|name| job(name, name));
    put(&repo, PROJECT, &(on_request(&[bundle]) + &many.concat()))?;
    let cut = said(&repo)?;
    assert!(cut.ends_with("#e (up to 10 minutes) and 2 more"), "{cut}");
    Ok(())
}

#[test]
fn a_deploy_and_a_run_that_no_request_waits_for_are_not_told() -> Fine {
    let mut repo = ready("own-check-others")?;
    commit(&mut repo)?;
    let weekly = format!(
        "on:\n  schedule: [{{cron: '0 3 * * 0'}}]\n  workflow_dispatch:\njobs:\n{}",
        job("all", "make all")
    );
    put(&repo, ".github/workflows/weekly.yml", &weekly)?;
    let site = "on:\n  push:\n    branches: [main]\n  pull_request:\nconcurrency: {group: site, cancel-in-progress: false}\njobs:\n  after:\n    if: github.event_name == 'push'\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps: [{run: make look}]\n  deploy:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    environment: staging\n    steps: [{run: ./deploy.sh}]\n";
    put(&repo, ".github/workflows/site.yml", site)?;
    assert_eq!(said(&repo)?, "");
    let hidden = site.replace("./deploy.sh", "make journeys");
    let hidden = hidden.replace("    environment: staging\n", "");
    put(&repo, ".github/workflows/site.yml", &hidden)?;
    assert_eq!(
        said(&repo)?,
        ".github/workflows/site.yml#deploy (up to 5 minutes)"
    );
    Ok(())
}

#[test]
fn a_deploy_with_any_name_is_not_told_and_one_that_a_job_starts_by_hand_neither() -> Fine {
    let mut repo = ready("own-check-previews")?;
    let old = on_request(&[job("bundle", "make bundle")]);
    put(&repo, PROJECT, &old)?;
    let by_hand = "on:\n  workflow_dispatch:\njobs:\n  deploy:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    environment: staging\n    steps: [{run: vercel deploy}]\n";
    put(&repo, ".github/workflows/dep.yml", by_hand)?;
    commit(&mut repo)?;
    for run in ["vercel deploy", "npm ci && npx wrangler pages deploy dist"] {
        put(&repo, PROJECT, &(old.clone() + &job("preview", run)))?;
        assert_eq!(said(&repo)?, "", "{run}");
    }
    let starts = "make bundle && gh workflow run dep.yml";
    put(&repo, PROJECT, &old.replace("make bundle", starts))?;
    assert_eq!(said(&repo)?, "");
    put(&repo, PROJECT, &(old + &job("preview", "echo deploy")))?;
    assert!(said(&repo)?.contains("#preview"));
    Ok(())
}

#[test]
fn a_run_that_a_push_of_open_work_starts_is_a_check_of_the_request() -> Fine {
    let mut repo = ready("own-check-pushes")?;
    commit(&mut repo)?;
    let on = |push: &str| format!("on:\n  push:{push}\njobs:\n{}", job("look", "make look"));
    for (push, is_told) in [
        ("", true),
        (" {branches-ignore: [main]}", true),
        (" {branches: ['feature/**']}", true),
        (" {branches: [main]}", false),
        (" {branches: [main, 'release/**']}", false),
        (" {tags: ['v*']}", false),
    ] {
        put(&repo, PROJECT, &on(push))?;
        assert_eq!(!said(&repo)?.is_empty(), is_told, "{push}");
    }
    put(
        &repo,
        PROJECT,
        &LOOK.replace("pull_request:", "merge_group:"),
    )?;
    assert!(said(&repo)?.contains("#look"));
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
    assert_eq!(said(&repo)?, "");
    let looks = [
        ("npx prettier --check .", "`prettier`"),
        ("ruff format --check .", "`ruff format`"),
        ("ruff check .", "`ruff check`"),
        ("biome ci .", "`biome ci`"),
        ("dart format --set-exit-if-changed .", "`dart format`"),
    ];
    for (run, name) in looks {
        put(&repo, PROJECT, &old.replace("make bundle", run))?;
        let told = said(&repo)?;
        assert!(told.contains(name), "{run}: {told}");
    }
    Ok(())
}

#[test]
fn a_step_that_does_what_the_program_does_is_told_in_an_old_job_once() -> Fine {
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
        let told = said(&repo)?;
        assert!(
            told.starts_with(&format!("{PROJECT}#bundle (runs `")),
            "{run}: {told}"
        );
    }
    put(
        &repo,
        PROJECT,
        &old.replace("make bundle", "bash scripts/all.sh"),
    )?;
    assert_eq!(said(&repo)?, "");
    put(&repo, "scripts/all.sh", "bunx tsc --noEmit\n")?;
    let through = said(&repo)?;
    assert!(through.contains("`tsc`"), "{through}");
    commit(&mut repo)?;
    repo.append("scripts/all.sh", "make more\n")?;
    assert_eq!(said(&repo)?, "");
    repo.append("scripts/all.sh", "ruff check .\n")?;
    assert_eq!(
        said(&repo)?,
        format!("{PROJECT}#bundle (runs `ruff check`, which check does already)")
    );
    put(&repo, "scripts/all.sh", "bunx tsc --noEmit\n")?;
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
        assert_eq!(said(&repo)?, "", "{run}");
    }
    Ok(())
}

#[test]
fn a_check_that_moved_or_got_another_name_is_no_new_one() -> Fine {
    let mut repo = ready("own-check-moved")?;
    let kept = job("kept", "make kept");
    let both = on_request(&[kept.clone(), job("bundle", "npx eslint .")]);
    put(&repo, PROJECT, &both)?;
    commit(&mut repo)?;
    put(&repo, PROJECT, &both.replace("  bundle:", "  build:"))?;
    assert_eq!(said(&repo)?, "");
    put(&repo, PROJECT, &on_request(&[kept]))?;
    let other = ".github/workflows/other.yml";
    let moved = [job("bundle", "npx eslint .")];
    put(&repo, other, &on_request(&moved))?;
    assert_eq!(said(&repo)?, "");
    let twice = [job("bundle", "npx eslint ."), job("more", "npx eslint .")];
    put(&repo, other, &on_request(&twice))?;
    let told = said(&repo)?;
    assert_eq!(told.matches(".yml#").count(), 1, "{told}");
    assert!(told.contains("#more"), "{told}");
    Ok(())
}

#[test]
fn a_job_behind_a_filter_counts_and_a_run_after_the_merge_does_not() -> Fine {
    let mut repo = ready("own-check-calls")?;
    let old = on_request(&[job("changes", "make changes")]);
    put(&repo, PROJECT, &old)?;
    commit(&mut repo)?;
    let web = job("web", "make web").replace(
        "    runs-on",
        "    needs: changes\n    if: needs.changes.outputs.web == 'true'\n    runs-on",
    );
    put(&repo, PROJECT, &(old.clone() + &web))?;
    assert!(said(&repo)?.contains("#web"));
    put(&repo, PROJECT, &old)?;
    let closed = on_request(&[job("sweep", "make sweep")]);
    let closed = closed.replace("  pull_request:", "  pull_request: {types: [closed]}");
    put(&repo, ".github/workflows/sweep.yml", &closed)?;
    assert_eq!(said(&repo)?, "");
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
    assert_eq!(said(&repo)?, "");
    let asks = "const parts = ['one', 'two', 'three', 'four', 'five'];\nawait fetch(`${api}/actions/workflows/rounds.yml/runs?head_sha=${sha}`);\n";
    put(&repo, "scripts/gate.mjs", asks)?;
    assert_eq!(
        said(&repo)?,
        ".github/workflows/rounds.yml#round (up to 2 minutes)"
    );
    Ok(())
}

#[test]
fn only_the_workflow_that_the_program_wrote_is_left_out() -> Fine {
    let mut repo = ready("own-check-stamp")?;
    commit(&mut repo)?;
    let jobs = on_request(&[job("journeys", "make journeys")]);
    let beside = format!("# hard-eng runs beside this\n{jobs}");
    let written = |sum: &str| {
        format!(
            "# Written by `hard-eng install`, sha256:{sum}. Keep your own jobs in another file.\n{jobs}"
        )
    };
    let value: serde_json::Value = yaml_serde::from_str(&jobs)?;
    let sum = sha256_hex(value.to_string().as_bytes());
    for body in [&beside, &written("0")] {
        put(&repo, CI, body)?;
        assert!(said(&repo)?.contains("ci.yml#journeys"), "{body}");
    }
    put(&repo, CI, &written(sum.get(..16).ok_or("no sum")?))?;
    assert_eq!(said(&repo)?, "");
    Ok(())
}

#[test]
fn a_job_with_a_known_deploy_action_is_not_told_under_any_name() -> Fine {
    let mut repo = ready("own-check-actions")?;
    commit(&mut repo)?;
    let uses = |action: &str| LOOK.replace("{run: make look}", &format!("{{uses: {action}}}"));
    let runs = |run: &str| LOOK.replace("make look", run);
    for action in [
        "FirebaseExtended/action-hosting-deploy@v0",
        "Azure/static-web-apps-deploy@v1",
        "azure/webapps-deploy@v3",
        "cloudflare/wrangler-action@v3",
        "cloudflare/pages-action@v1",
        "nwtgck/actions-netlify@v3",
        "amondnet/vercel-action@v25",
        "pulumi/actions@v6",
        "actions/deploy-pages@v4",
        "superfly/flyctl-actions@1.5",
        "peaceiris/actions-gh-pages@v4",
    ] {
        put(&repo, PROJECT, &uses(action))?;
        assert_eq!(said(&repo)?, "", "{action}");
    }
    for run in ["surge dist shop.surge.sh", "npx surge ./dist"] {
        put(&repo, PROJECT, &runs(run))?;
        assert_eq!(said(&repo)?, "", "{run}");
    }
    for run in ["npm i -g surge", "surge list"] {
        put(&repo, PROJECT, &runs(run))?;
        assert!(said(&repo)?.contains("#look"), "{run}");
    }
    put(&repo, PROJECT, &uses("actions/labeler@v5"))?;
    assert!(said(&repo)?.contains("#look"));
    Ok(())
}

#[test]
fn a_repeat_says_when_the_program_does_the_work_with_another_tool() -> Fine {
    let mut repo = ready("own-check-words")?;
    put(&repo, PROJECT, &on_request(&[job("bundle", "make bundle")]))?;
    commit(&mut repo)?;
    for (run, is_other) in [
        ("npx eslint .", true),
        ("npx tsc --noEmit", true),
        ("bash -n deploy.sh", true),
        ("ruff check .", false),
        ("shellcheck deploy.sh", false),
    ] {
        put(&repo, PROJECT, &on_request(&[job("bundle", run)]))?;
        let told = said(&repo)?;
        assert_eq!(
            told.contains("with its own tool"),
            is_other,
            "{run}: {told}"
        );
    }
    Ok(())
}

#[test]
fn a_script_that_a_job_starts_is_judged_and_an_old_check_is_not_told() -> Fine {
    let mut repo = ready("own-check-reads")?;
    let jobs = [job("bundle", "npx eslint ."), job("called", "sh tool.sh")];
    put(&repo, PROJECT, &on_request(&jobs))?;
    put(&repo, "tool.sh", "make look\n")?;
    commit(&mut repo)?;
    put(&repo, "tool.sh", "make look\nmake more\n")?;
    repo.append(PROJECT, "# The build of the shop.\n")?;
    assert_eq!(said(&repo)?, "");
    put(&repo, "tool.sh", "npx eslint .\n")?;
    let told = said(&repo)?;
    assert!(told.contains("#called (runs `eslint`"), "{told}");
    Ok(())
}
