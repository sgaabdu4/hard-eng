mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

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

/// A project with the settings of its environments, so that only the way to deploy is judged.
fn ready(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ws::ready(name)?;
    for (at, name) in ["staging", "production"].into_iter().enumerate() {
        let text = format!(
            "{{\"sentry\": {{\"dsn\": \"https://abc@o1.ingest.sentry.io/{at}\", \"environment\": \"{name}\"}}}}\n"
        );
        put(&repo, &format!("environments/{name}.json"), &text)?;
    }
    let local = "{\"sentry\": {\"dsn\": null, \"environment\": \"local\"}}\n";
    put(&repo, "environments/local.json", local)?;
    commit(&mut repo)?;
    Ok(repo)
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

const CLAUDE_LIST: &str = ".mcp.json";
const CODEX_LIST: &str = ".codex/config.toml";
const ANTIGRAVITY_LIST: &str = ".agents/mcp_config.json";
const BROKEN: &str = "server-list-broken: a client cannot start with this list. Repair the entry that the line below the findings names";
const DIFFER: &str = "server-lists-differ: the clients of this project get other servers. Write the entry in each list, or keep it switched off there";

#[test]
fn a_server_list_that_codex_cannot_load_blocks() -> Fine {
    let mut repo = ready("server-list-broken")?;
    put(
        &repo,
        CODEX_LIST,
        "[mcp_servers.old]\nurl = \"https://a.example/mcp\"\n",
    )?;
    commit(&mut repo)?;
    let both = "[mcp_servers.old]\nurl = \"https://a.example/mcp\"\n\n[mcp_servers.new]\nurl = \"https://b.example/mcp\"\ncommand = \"npx\"\n";
    put(&repo, CODEX_LIST, both)?;
    let found = format!(".codex/config.toml:4 {BROKEN} (own-rules)");
    let told = "own-rules: .codex/config.toml: the server `new` has both `url` and `command`, and Codex refuses the whole file";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(&repo, CODEX_LIST, "[mcp_servers.old\n")?;
    let found = format!(".codex/config.toml:1 {BROKEN} (own-rules)");
    let told = "own-rules: .codex/config.toml: it does not parse";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(&repo, CODEX_LIST, both)?;
    commit(&mut repo)?;
    repo.append(CODEX_LIST, "\n[mcp_servers.third]\ncommand = \"npx\"\n")?;
    assert_said(&repo, &[OLD], Outcome::Success)
}

#[test]
fn a_server_that_one_client_gets_and_another_does_not_blocks() -> Fine {
    let mut repo = ready("server-lists-differ")?;
    let claude = "{\n  \"mcpServers\": {\n    \"docs\": { \"type\": \"http\", \"url\": \"https://docs.example/mcp\" }\n  }\n}\n";
    put(&repo, CLAUDE_LIST, claude)?;
    put(
        &repo,
        CODEX_LIST,
        "[mcp_servers.docs]\nurl = \"https://docs.example/mcp/\"\n",
    )?;
    put(
        &repo,
        ANTIGRAVITY_LIST,
        "{\n  \"mcpServers\": {\n    \"docs\": { \"serverUrl\": \"https://docs.example/mcp\" }\n  }\n}\n",
    )?;
    commit(&mut repo)?;
    put(&repo, "settings/a.yml", "a: 1\n")?;
    assert_said(&repo, &[], Outcome::Success)?;

    let more = claude.replace(
        " }\n  }\n}",
        " },\n    \"db\": { \"command\": \"npx\", \"args\": [\"-y\", \"@shop/db-mcp@1.2.0\"], \"env\": { \"KEY\": \"${SECRET}\" } }\n  }\n}",
    );
    put(&repo, CLAUDE_LIST, &more)?;
    let found = format!(".mcp.json:4 {DIFFER} (own-rules)");
    assert_said(
        &repo,
        &[
            &found,
            "own-rules: .mcp.json: the server `db` is missing in .agents/mcp_config.json",
            "own-rules: .mcp.json: the server `db` is missing in .codex/config.toml",
        ],
        Outcome::Failure,
    )?;

    put(
        &repo,
        CODEX_LIST,
        "[mcp_servers.docs]\nurl = \"https://other.example/mcp\"\n\n[mcp_servers.db]\ncommand = \"npx\"\nargs = [\"-y\", \"@shop/db-mcp@1.1.0\"]\n",
    )?;
    put(
        &repo,
        ANTIGRAVITY_LIST,
        "{\n  \"mcpServers\": {\n    \"docs\": { \"serverUrl\": \"https://docs.example/mcp\" },\n    \"db\": { \"command\": \"npx\", \"disabled\": true }\n  }\n}\n",
    )?;
    let (db, docs) = (
        format!(".codex/config.toml:4 {DIFFER} (own-rules)"),
        format!(".codex/config.toml:1 {DIFFER} (own-rules)"),
    );
    assert_said(
        &repo,
        &[
            &docs,
            &db,
            "own-rules: .codex/config.toml: the server `db` has @shop/db-mcp@1.1.0, and .mcp.json has @shop/db-mcp@1.2.0",
            "own-rules: .codex/config.toml: the server `docs` goes to another address than in .mcp.json",
        ],
        Outcome::Failure,
    )?;
    put(
        &repo,
        CODEX_LIST,
        "[mcp_servers.docs]\nurl = \"https://docs.example/mcp\"\n\n[mcp_servers.db]\ncommand = \"npx\"\nargs = [\"@shop/db-mcp@1.2.0\"]\n",
    )?;
    assert_said(&repo, &[], Outcome::Success)
}

#[test]
fn a_server_that_claude_is_told_to_leave_out_passes_and_an_address_is_no_package() -> Fine {
    let mut repo = ready("server-lists-off")?;
    let of_claude = "{ \"mcpServers\": {\n  \"docs\": { \"command\": \"npx\", \"args\": [\"me@one.test\", \"docs@latest\"] }\n} }\n";
    let of_codex =
        "[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"me@two.test\", \"docs@latest\"]\n";
    put(&repo, CLAUDE_LIST, of_claude)?;
    put(&repo, CODEX_LIST, of_codex)?;
    commit(&mut repo)?;
    let sent = "\n[mcp_servers.helper]\ncommand = \"helper\"\n";
    repo.append(CODEX_LIST, sent)?;
    let found = format!(".codex/config.toml:5 {DIFFER} (own-rules)");
    let told = "own-rules: .codex/config.toml: the server `helper` is missing in .mcp.json";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    let both = of_claude.replace(
        "\n} }",
        ",\n  \"helper\": { \"command\": \"helper\", \"args\": [\"x@1.0.0\"] }\n} }",
    );
    put(&repo, CLAUDE_LIST, &both)?;
    put(
        &repo,
        CODEX_LIST,
        &format!("{of_codex}{sent}args = [\"x@2.0.0\"]\n"),
    )?;
    let found = format!(".codex/config.toml:5 {DIFFER} (own-rules)");
    let told =
        "own-rules: .codex/config.toml: the server `helper` has x@2.0.0, and .mcp.json has x@1.0.0";
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    put(
        &repo,
        ".claude/settings.json",
        "{ \"disabledMcpjsonServers\": [\"helper\"] }\n",
    )?;
    assert_said(&repo, &[], Outcome::Success)?;
    commit(&mut repo)?;
    put(&repo, ".claude/settings.json", "{}\n")?;
    assert_said(&repo, &[&found, told], Outcome::Failure)?;
    let caret = format!("{of_codex}{sent}args = [\"x@^2.0.0\"]\n");
    put(&repo, CODEX_LIST, &caret)?;
    let told = "own-rules: .codex/config.toml: the server `helper` has x@^2.0.0, and .mcp.json has x@1.0.0";
    assert_said(&repo, &[&found, told], Outcome::Failure)
}

#[test]
fn a_server_that_only_one_client_can_use_and_a_project_with_one_list_pass() -> Fine {
    let mut repo = ready("server-lists-alone")?;
    put(
        &repo,
        CLAUDE_LIST,
        "{\"mcpServers\": {\"a\": {\"command\": \"npx\"}}}\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        CLAUDE_LIST,
        "{\"mcpServers\": {\"a\": {\"command\": \"npx\"}, \"b\": {\"command\": \"uvx\"}}}\n",
    )?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(
        &repo,
        CLAUDE_LIST,
        "{\"mcpServers\": {\"a\": {\"command\": \"npx\"}, \"b\": {\"type\": \"sse\", \"url\": \"https://a.example/sse\"}}}\n",
    )?;
    put(
        &repo,
        CODEX_LIST,
        "model = \"x\"\n\n[mcp_servers.a]\ncommand = \"npx\"\nenabled = false\n",
    )?;
    assert_said(&repo, &[], Outcome::Success)?;
    put(&repo, CODEX_LIST, "model = \"x\"\n")?;
    assert_said(&repo, &[], Outcome::Success)
}
