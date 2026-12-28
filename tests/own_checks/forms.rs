use super::*;
use hard_eng::tools::sha256_hex;

const CI: &str = ".github/workflows/ci.yml";
const LOOK: &str = "on:\n  pull_request:\njobs:\n  look:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps: [{run: make look}]\n";

fn counted(repo: &Repo, path: &str, body: &str, count: usize) -> Fine {
    put(repo, path, body)?;
    let result = match count {
        0 => Outcome::Success,
        _ => Outcome::Failure,
    };
    let said = said(repo, result)?;
    assert_eq!(said.len(), count, "{path}: {body}\n{said:?}");
    Ok(fs::remove_file(repo.root.join(path))?)
}

#[test]
fn only_the_workflow_that_the_program_wrote_is_left_out() -> Fine {
    let mut repo = ready("own-check-stamp")?;
    commit(&mut repo)?;
    let jobs = on_request(&[job(
        "journeys",
        "make journeys\n      - run: npx tsc --noEmit",
    )]);
    let beside = format!("# hard-eng runs beside this\n{jobs}");
    for path in [CI, ".github/workflows/x.yml"] {
        counted(&repo, path, &beside, 2)?;
    }
    let written = |sum: &str| {
        format!(
            "# Written by `hard-eng install`, sha256:{sum}. Keep your own jobs in another file.\n{jobs}"
        )
    };
    let said: serde_json::Value = yaml_serde::from_str(&jobs)?;
    let sum = sha256_hex(said.to_string().as_bytes());
    counted(&repo, CI, &written("0"), 2)?;
    counted(&repo, CI, &written(sum.get(..16).ok_or("no sum")?), 0)
}

#[test]
fn a_list_of_hooks_is_ours_only_when_each_command_that_can_stop_is_the_programs() -> Fine {
    let mut repo = ready("own-check-lists")?;
    commit(&mut repo)?;
    let overcommit = ".overcommit.yml";
    let lefthook = "lefthook.yml";
    let json = "lefthook.json";
    let pre = ".pre-commit-config.yaml";
    let local = |hook: &str| format!("repos:\n  - repo: local\n    hooks:\n      - {hook}\n");
    for (path, body, count) in [
        (
            overcommit,
            "PreCommit:\n  RuboCop:\n    enabled: true\n    command: [bundle, exec, rubocop]\n",
            1,
        ),
        (overcommit, "PreCommit:\n  RuboCop:\n    enabled: true\n", 1),
        (
            overcommit,
            "PreCommit:\n  ALL:\n    quiet: true\n  HardEng:\n    enabled: true\n    command: [.he/hard-eng, check]\n  RuboCop:\n    enabled: false\n",
            0,
        ),
        (
            overcommit,
            "PostCheckout:\n  Bundle:\n    enabled: true\nPostMerge:\n  Bundle:\n    enabled: true\n",
            0,
        ),
        (
            json,
            "{\"pre-push\": {\"commands\": {\"t\": {\"run\": \"make look\"}}}}\n",
            1,
        ),
        (
            json,
            "{\n  \"pre-push\": {\n    \"commands\": {\n      \"t\": {\n        \"run\": \"hard-eng check\",\n        \"glob\": \"*\"\n      }\n    }\n  }\n}\n",
            0,
        ),
        (json, "{\"pre-push\": ", 1),
        (json, "{}\n", 0),
        (lefthook, "pre-push: {commands: {t: {run: make look}}}\n", 1),
        (lefthook, "pre-push: {jobs: [{run: hard-eng check}]}\n", 0),
        (
            lefthook,
            "pre-push: {jobs: [{group: {jobs: [{run: make look}]}}]}\n",
            1,
        ),
        (
            lefthook,
            "pre-push: {scripts: {look.sh: {runner: bash}}}\n",
            1,
        ),
        (lefthook, "pre-push: {parallel: true}\n", 1),
        (lefthook, "extends: [other.yml]\n", 1),
        (lefthook, "pre-push: [\n", 1),
        (
            lefthook,
            "post-merge:\n  commands:\n    deps:\n      run: bun install\npost-checkout:\n  jobs:\n    - run: bun install\n",
            0,
        ),
        (lefthook, "# nothing yet\n", 0),
        (
            pre,
            "repos:\n  - repo: https://github.com/psf/black\n    rev: 24.1.0\n    hooks:\n      - id: black\n",
            1,
        ),
        (
            pre,
            "repos:\n  - repo: https://github.com/psf/black\n    rev: 24.1.0\n    hooks:\n      - {id: black, stages: [post-checkout]}\n",
            0,
        ),
        (pre, &local("{id: he, entry: .he/hard-eng check}"), 0),
        (pre, &local("{id: he, entry: env, args: [make, look]}"), 1),
        (pre, &local("{id: he, entry: make look, stages: [push]}"), 1),
        (
            pre,
            &local("{id: he, entry: make look, stages: [post-merge, manual]}"),
            0,
        ),
        (pre, "repos: []\n", 0),
    ] {
        counted(&repo, path, body, count)?;
    }
    Ok(())
}

#[test]
fn only_an_agent_hook_that_can_block_is_a_check() -> Fine {
    let mut repo = ready("own-check-agents")?;
    commit(&mut repo)?;
    let command = r#"{"type": "command", "command": "make look"}"#;
    let grouped =
        |event: &str| format!(r#"{{"hooks": {{"{event}": [{{"hooks": [{command}]}}]}}}}"#);
    let flat = |event: &str| format!(r#"{{"version": 1, "hooks": {{"{event}": [{command}]}}}}"#);
    let named = |event: &str| format!(r#"{{"mine": {{"{event}": [{command}]}}}}"#);
    let claude = ".claude/settings.json";
    let cursor = ".cursor/hooks.json";
    let gemini = ".gemini/settings.json";
    for (path, body, count) in [
        (claude, grouped("PreToolUse"), 1),
        (claude, grouped("PermissionRequest"), 1),
        (claude, grouped("SubagentStop"), 1),
        (claude, grouped("PostToolUse"), 0),
        (claude, grouped("SubagentStart"), 0),
        (".codex/hooks.json", grouped("UserPromptSubmit"), 1),
        (cursor, flat("beforeShellExecution"), 1),
        (cursor, flat("subagentStop"), 1),
        (cursor, flat("afterFileEdit"), 0),
        (cursor, flat("sessionEnd"), 0),
        (cursor, flat("afterAgentResponse"), 0),
        (gemini, grouped("BeforeTool"), 1),
        (gemini, grouped("AfterAgent"), 1),
        (gemini, grouped("PreCompress"), 0),
        (gemini, grouped("AfterTool"), 0),
        (".agents/hooks.json", named("Stop"), 1),
        (".agents/hooks.json", named("PostToolUse"), 0),
    ] {
        counted(&repo, path, &body, count)?;
    }
    Ok(())
}

#[test]
fn a_run_in_the_merge_queue_is_a_check_of_the_request() -> Fine {
    let mut repo = ready("own-check-queue")?;
    commit(&mut repo)?;
    let queue = LOOK.replace("pull_request:", "merge_group:");
    counted(&repo, PROJECT, &queue, 1)
}

#[test]
fn a_job_with_a_known_deploy_action_needs_no_entry_under_any_name() -> Fine {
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
        counted(&repo, PROJECT, &uses(action), 0)?;
    }
    for run in ["surge dist shop.surge.sh", "npx surge ./dist"] {
        counted(&repo, PROJECT, &runs(run), 0)?;
    }
    for run in ["npm i -g surge", "surge list"] {
        counted(&repo, PROJECT, &runs(run), 1)?;
    }
    counted(&repo, PROJECT, &uses("actions/labeler@v5"), 1)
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
        let refused = said(&repo, Outcome::Failure)?.concat();
        assert_eq!(
            refused.contains("the same work with its own tool"),
            is_other,
            "{run}: {refused}"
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
    let out = repo.run("check")?;
    let told = text(&out.stdout) + &text(&out.stderr);
    assert!(
        out.status.success() && !told.contains("own-rules:"),
        "{told}"
    );
    put(&repo, "tool.sh", "npx eslint .\n")?;
    let refused = said(&repo, Outcome::Failure)?.concat();
    assert!(refused.contains("#called` runs `eslint`"), "{refused}");
    Ok(())
}

#[test]
fn a_job_that_starts_the_local_backend_as_the_program_asks_needs_no_entry() -> Fine {
    let repo = ready("own-check-stack")?;
    let runs = |run: &str| on_request(&[job("journeys", run)]);
    counted(&repo, PROJECT, &runs("hard-eng stack -- make journeys"), 0)?;
    let more = |run: &str| runs("hard-eng stack -- make journeys") + "      - run: " + run + "\n";
    counted(&repo, PROJECT, &more("npm ci"), 0)?;
    counted(&repo, PROJECT, &more("make look"), 1)?;
    counted(
        &repo,
        PROJECT,
        &runs("echo hard-eng stack -- make journeys"),
        1,
    )?;
    counted(&repo, PROJECT, &runs("hard-eng stack --stop"), 1)?;
    counted(&repo, PROJECT, &runs("make journeys"), 1)
}
