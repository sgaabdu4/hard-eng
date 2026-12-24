mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const WORKFLOW: &str = ".github/workflows/deploy.yml";
const RELEASE: &str = "on:\n  push:\n    branches: [main]\nconcurrency: deploy\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    environment: production\n    steps:\n      - run: ./deploy.sh\n";
const BY_REQUEST: &str = ".github/workflows/deploy.yml:7 production-deploy-by-request: a pull request deploys to production before its merge. Let the job run only on a push to the release branch (own-rules)";
const ON_REQUEST: &str =
    "own-rules: .github/workflows/deploy.yml: job `ship` goes to production on a pull request";
const OLD: &str = "own-rules: 1 old finding on lines that this change does not touch";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn assert_said(repo: &Repo, wanted: &[&str], result: Outcome) -> Fine {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let own: Vec<&str> = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)") || line.starts_with("own-rules: "))
        .collect();
    assert_eq!(own, wanted, "{said}");
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    assert_eq!(record.map(|it| it.result), Some(result), "{said}");
    Ok(())
}

fn with_request(text: &str) -> String {
    text.replace("[main]\n", "[main]\n  pull_request:\n")
}

#[test]
fn a_trigger_that_lets_a_request_deploy_blocks_and_the_release_trigger_passes() -> Fine {
    let mut repo = ready("deploy-trigger")?;
    put(&repo, WORKFLOW, RELEASE)?;
    commit(&mut repo)?;
    put(&repo, WORKFLOW, &with_request(RELEASE))?;
    assert_said(&repo, &[BY_REQUEST, ON_REQUEST], Outcome::Failure)?;
    let staged = with_request(RELEASE).replace(
        "    environment: production\n",
        "    environment: ${{ github.event_name == 'push' && 'production' || 'staging' }}\n",
    );
    put(&repo, WORKFLOW, &staged)?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn an_old_way_to_deploy_is_counted_until_the_change_touches_the_job() -> Fine {
    let mut repo = ready("deploy-old")?;
    let old = with_request(RELEASE);
    put(&repo, WORKFLOW, &old)?;
    commit(&mut repo)?;
    repo.append(WORKFLOW, "      - run: ./tell.sh\n")?;
    assert_said(&repo, &[OLD], Outcome::Success)?;
    put(
        &repo,
        WORKFLOW,
        &old.replace("  ship:\n", "  ship: # now\n"),
    )?;
    assert_said(&repo, &[BY_REQUEST, ON_REQUEST], Outcome::Failure)?;

    put(&repo, WORKFLOW, &old)?;
    git(&repo.root, &["mv", WORKFLOW, ".github/workflows/ship.yml"])?;
    put(
        &repo,
        ".github/workflows/ship.yml",
        &old.replace("./deploy.sh", "./ship.sh"),
    )?;
    assert_said(&repo, &[OLD], Outcome::Success)
}

#[test]
fn a_new_caller_is_judged_with_the_unchanged_workflow_that_it_calls() -> Fine {
    let mut repo = ready("deploy-caller")?;
    let called = RELEASE.replace("push:\n    branches: [main]", "workflow_call:");
    put(&repo, WORKFLOW, &called)?;
    commit(&mut repo)?;
    let caller = "on:\n  pull_request:\njobs:\n  go:\n    uses: ./.github/workflows/deploy.yml\n";
    put(&repo, ".github/workflows/ci.yml", caller)?;
    let finding = BY_REQUEST.replace(":7 ", ":5 ");
    assert_said(&repo, &[&finding, ON_REQUEST], Outcome::Failure)
}

#[test]
fn a_template_in_an_included_file_and_the_named_base_branch_count() -> Fine {
    let mut repo = ready("deploy-include")?;
    let only = ".release:\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"trunk\"\n";
    let pipeline = "include:\n  - local: ci/release.yml\nship:\n  extends: .release\n  environment: production\n  script: ./deploy.sh\n";
    put(&repo, "ci/release.yml", only)?;
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    let project = "{\n  \"schema_version\": 1,\n  \"base_branch\": \"trunk\"\n}\n";
    put(&repo, "hard-eng.json", project)?;
    commit(&mut repo)?;
    put(&repo, "ci/release.yml", &only.replace("trunk", "develop"))?;
    let finding = ".gitlab-ci.yml:3 production-deploy-by-branch: a push to a work branch deploys to production. Let the job run only on the release branch (own-rules)";
    let by = |branch: &str| {
        format!("own-rules: .gitlab-ci.yml: job `ship` goes to production on a push to `{branch}`")
    };
    assert_said(&repo, &[finding, &by("develop")], Outcome::Failure)?;
    put(&repo, "ci/release.yml", only)?;
    put(&repo, "hard-eng.json", &project.replace("trunk", "main"))?;
    assert_said(&repo, &[finding, &by("trunk")], Outcome::Failure)
}

#[test]
fn a_way_that_the_files_do_not_tell_is_named_one_time_and_does_not_block() -> Fine {
    let mut repo = ready("deploy-unknown")?;
    put(&repo, WORKFLOW, RELEASE)?;
    commit(&mut repo)?;
    let open = with_request(RELEASE).replace(
        "    environment",
        "    if: vars.DEPLOYS == 'yes'\n    environment",
    );
    put(&repo, WORKFLOW, &open)?;
    let note = "own-rules: .github/workflows/deploy.yml: not known if job `ship` can go to production on a pull request";
    assert_said(&repo, &[note], Outcome::Success)?;
    commit(&mut repo)?;
    repo.edit(WORKFLOW, |text| text.replace("./deploy.sh", "./ship.sh"))?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn a_trigger_that_lets_fewer_branches_deploy_keeps_the_old_way() -> Fine {
    let mut repo = ready("deploy-fewer")?;
    put(
        &repo,
        WORKFLOW,
        &RELEASE.replace("push:\n    branches: [main]", "push:"),
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        WORKFLOW,
        &RELEASE.replace("[main]", "[main, develop]"),
    )?;
    assert_said(&repo, &[OLD], Outcome::Success)
}

#[test]
fn a_changed_pipeline_names_what_it_takes_in_from_elsewhere() -> Fine {
    let mut repo = ready("deploy-elsewhere")?;
    let pipeline =
        "include:\n  - project: group/ci\n    file: a.yml\nship:\n  script: ./deploy.sh\n";
    put(&repo, "notes.yml", "a: 1\n")?;
    commit(&mut repo)?;
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    let note = "own-rules: .gitlab-ci.yml: its deploys are judged without `group/ci`, which this check does not read";
    assert_said(&repo, &[note], Outcome::Success)?;
    commit(&mut repo)?;
    repo.edit("notes.yml", |text| text.replace('1', "2"))?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn a_change_that_lets_a_work_branch_release_to_the_store_blocks() -> Fine {
    const STORE: &str = "codemagic.yaml";
    let mut repo = ready("deploy-store")?;
    let release = "workflows:\n  ship:\n    triggering:\n      events: [push]\n      branch_patterns:\n        - pattern: main\n    publishing:\n      google_play:\n        track: production\n";
    put(&repo, STORE, release)?;
    commit(&mut repo)?;
    put(
        &repo,
        STORE,
        &release.replace("pattern: main", "pattern: develop"),
    )?;
    let found = "codemagic.yaml:2 production-deploy-by-branch: a push to a work branch deploys to production. Let the job run only on the release branch (own-rules)";
    let named = "own-rules: codemagic.yaml: job `ship` goes to production on a push to `develop`";
    assert_said(&repo, &[found, named], Outcome::Failure)?;
    put(
        &repo,
        STORE,
        &release.replace("track: production", "track: beta"),
    )?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn a_deploy_after_the_close_of_a_request_that_each_open_one_starts_now_is_new() -> Fine {
    let mut repo = ready("deploy-closed")?;
    let text = |types: &str| {
        format!(
            "on:\n  pull_request:\n    types: [{types}]\nconcurrency: ship\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    environment: production\n    steps:\n      - run: ./deploy.sh\n"
        )
    };
    let path = ".github/workflows/ship.yml";
    put(&repo, path, &text("closed"))?;
    commit(&mut repo)?;
    put(&repo, path, &text("opened, closed"))?;
    let found = ".github/workflows/ship.yml:6 production-deploy-by-request: a pull request deploys to production before its merge. Let the job run only on a push to the release branch (own-rules)";
    let told =
        "own-rules: .github/workflows/ship.yml: job `ship` goes to production on a pull request";
    let old = "own-rules: 2 old findings on lines that this change does not touch";
    assert_said(&repo, &[found, told, old], Outcome::Failure)
}
