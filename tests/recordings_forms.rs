mod recorded;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use recorded::{Fine, add, check, job, line_of, mend, outcome, put, settings, upload, workflow};
use ws::ready;

/// Two packages, of which `web` holds the suite under a settings file of another name.
fn packages(repo: &ws::Repo) -> Fine {
    let kept = settings("  use: { trace: \"retain-on-failure\" },\n");
    put(repo, "apps/web/e2e.config.ts", &kept)?;
    put(
        repo,
        "apps/web/package.json",
        "{\"name\":\"web\",\"scripts\":{\"e2e\":\"playwright test -c e2e.config.ts\",\"shots\":\"playwright test --output=shots\"}}\n",
    )?;
    put(
        repo,
        "apps/api/package.json",
        "{\"name\":\"api\",\"scripts\":{\"e2e\":\"node e2e.js\"}}\n",
    )
}

#[test]
fn a_run_behind_a_filter_a_task_runner_or_a_server_start_is_found() -> Fine {
    let repo = ready("recording-forms")?;
    packages(&repo)?;
    let web = "apps/web/test-results";
    let step = |name: &str, run: &str, kept: &str| job(name, run, &upload("failure()", kept));
    let jobs = [
        step("filter", "pnpm --filter web e2e", "coverage"),
        step("workspace", "npm run e2e -w apps/web", "coverage"),
        step("directory", "bun run --cwd apps/web e2e", "coverage"),
        step("turbo", "npx turbo run e2e --filter=web", "coverage"),
        step(
            "server",
            "npx start-server-and-test dev http://localhost:3000 'cd apps/web && npm run e2e'",
            "coverage",
        ),
        step("output", "cd apps/web && npm run shots", web),
        step("kept", "yarn workspace web e2e", web),
        step("other", "pnpm --filter api e2e", "coverage"),
        job(
            "outcome",
            "npx playwright test\n        id: run",
            &upload(
                "${{ !cancelled() && steps.run.outcome == 'failure' }}",
                "test-results",
            ),
        ),
        job(
            "checkout",
            "npx playwright test\n        working-directory: code",
            &upload("failure()", "code/test-results"),
        )
        .replace(
            "checkout@v5\n",
            "checkout@v5\n        with:\n          path: code\n",
        ),
        job(
            "goes-on",
            "npx playwright test\n        continue-on-error: true",
            &upload("failure()", "test-results"),
        ),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/forms.yml", &text)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/forms.yml:{}", line_of(&text, job));
    let bad = [
        "filter",
        "workspace",
        "directory",
        "turbo",
        "server",
        "output",
        "goes-on",
    ];
    let mut wanted: Vec<String> = bad.iter().map(|job| at(job)).collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(&at("filter"), &[web])?;
    said.names(&at("output"), &["apps/web/shots"])?;
    said.names(&at("goes-on"), &["continue-on-error"])?;
    let notes = said.notes().join("\n");
    assert!(!notes.contains("recording"), "{}", said.0);

    // The same jobs with the folder of the package in their uploads.
    let file = ".github/workflows/forms.yml";
    mend(&repo, file, "path: coverage", &format!("path: {web}"))?;
    let said = check(&repo)?;
    let mut left = vec![at("output"), at("goes-on")];
    left.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, left, "{}", said.0);
    let later = job("later", "pnpm --filter=web run e2e", "");
    add(&repo, file, &later)?;
    let said = check(&repo)?;
    let text = text.replace("path: coverage", &format!("path: {web}")) + &later;
    let at_later = format!("{file}:{}", line_of(&text, "later"));
    said.names(&at_later, &["job later", web])?;
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{}", said.0);
    Ok(())
}

/// A composite action whose only step is `step`.
fn action(repo: &ws::Repo, name: &str, step: &str) -> Fine {
    let body = format!("name: {name}\nruns:\n  using: composite\n  steps:\n{step}");
    put(repo, &format!(".github/actions/{name}/action.yml"), &body)
}

fn uses(name: &str) -> String {
    format!("      - uses: ./.github/actions/{name}\n")
}

#[test]
fn a_run_over_each_package_at_once_or_through_actions_is_found() -> Fine {
    let repo = ready("recording-each")?;
    packages(&repo)?;
    let run = "    - run: bunx playwright test\n      shell: bash\n";
    action(&repo, "inner", run)?;
    action(&repo, "outer", &uses("inner"))?;
    let kept = upload("failure()", "test-results");
    action(&repo, "kept", &format!("{}{kept}", uses("inner")))?;
    action(&repo, "deep5", run)?;
    for level in (1..5).rev() {
        let below = uses(&format!("deep{}", level + 1));
        action(&repo, &format!("deep{level}"), &below)?;
    }
    let web = "apps/web/test-results";
    let step = |name: &str, run: &str| job(name, run, &upload("failure()", "coverage"));
    let jobs = [
        step("each", "pnpm -r e2e"),
        step(
            "limited",
            "pnpm --recursive --workspace-concurrency 1 run e2e",
        ),
        step("foreach", "yarn workspaces foreach -A run e2e"),
        step(
            "four",
            "yarn workspaces foreach -A -j 4 --include web run e2e",
        ),
        step(
            "at-once",
            "npx concurrently \"npm run serve\" \"pnpm --filter web e2e\"",
        ),
        step(
            "short",
            "cd apps/web && npx concurrently -k npm:serve npm:e2e",
        ),
        step("other", "cd apps/api && npx concurrently npm:e2e"),
        step("wild", "cd apps/web && npx concurrently \"npm:e2*\""),
        step("lint", "pnpm -r lint"),
        job("nested", "echo start", &uses("outer")),
        job("deep", "echo start", &uses("deep1")),
        job("inside", "echo start", &uses("kept")),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/each.yml", &text)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/each.yml:{}", line_of(&text, job));
    let bad = [
        "each", "limited", "foreach", "four", "at-once", "short", "wild", "nested", "deep",
    ];
    let mut wanted: Vec<String> = bad.iter().map(|job| at(job)).collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(&at("four"), &[web])?;
    said.names(&at("deep"), &["test-results"])?;
    Ok(())
}

#[test]
fn a_gitlab_job_keeps_what_reports_untracked_and_exclude_say() -> Fine {
    let repo = ready("recording-artifacts")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let web = "npx playwright test";
    let app = "flutter test integration_test --file-reporter json:report.json";
    let when = "    when: on_failure\n";
    let paths = "    paths: [test-results/]\n";
    let jobs = [
        ("reports", app, "    reports:\n      junit: report.json\n".to_owned(), true),
        (
            "covered",
            app,
            "    reports:\n      coverage_report: { coverage_format: cobertura, path: report.json }\n".to_owned(),
            true,
        ),
        ("unnamed", app, "    reports:\n      junit: other.xml\n".to_owned(), false),
        ("untracked", web, format!("{when}    untracked: true\n"), true),
        (
            "tracked-only",
            web,
            format!("{when}    untracked: true\n    exclude: [\"test-results/**/*\"]\n"),
            false,
        ),
        ("excluded", web, format!("{when}{paths}    exclude: [\"test-results/**\"]\n"), false),
        ("trimmed", web, format!("{when}{paths}    exclude: [\"test-results/**/*.png\"]\n"), true),
        // GitLab does not search an excluded path below its own name.
        ("shallow", web, format!("{when}{paths}    exclude: [test-results/]\n"), true),
        (
            "dropped",
            app,
            format!("{when}    paths: [report.json]\n    exclude: [report.json]\n"),
            false,
        ),
    ];
    let mut text = String::new();
    for (name, run, keys, _) in &jobs {
        text.push_str(&format!(
            "{name}:\n  script:\n    - {run}\n  artifacts:\n    expire_in: 1 week\n    access: developer\n{keys}\n"
        ));
    }
    put(&repo, ".gitlab-ci.yml", &text)?;
    let said = check(&repo)?;
    let mut wanted: Vec<String> = jobs
        .iter()
        .filter(|(.., is_kept)| !is_kept)
        .map(|(name, ..)| format!(".gitlab-ci.yml:{}", line_of(&text, name)))
        .collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    Ok(())
}

const RETRIED: &str = "  use: { trace: \"on-first-retry\" },\n  retries: 2,\n";

/// Packages by the reporter of their settings file.
const REPORTERS: [(&str, &str); 5] = [
    ("shard", "  reporter: process.env.CI ? 'blob' : 'html',\n"),
    (
        "moved",
        "  reporter: [[\"blob\", { outputDir: \"parts\" }]],\n",
    ),
    (
        "filed",
        "  reporter: [[\"blob\", { outputDir: \"unused\", outputFile: \"out/all.zip\" }]],\n",
    ),
    ("both", "  reporter: [[\"blob\"], [\"html\"]],\n"),
    ("plain", "  reporter: \"list\",\n"),
];

#[test]
fn a_blob_report_alone_keeps_the_traces() -> Fine {
    let repo = ready("recording-blob")?;
    for (name, reporter) in REPORTERS {
        let body = format!("{reporter}{RETRIED}");
        put(
            &repo,
            &format!("{name}/playwright.config.ts"),
            &settings(&body),
        )?;
        let manifest = format!("{{\"name\":\"{name}\"}}\n");
        put(&repo, &format!("{name}/package.json"), &manifest)?;
    }
    let step = |name: &str, suite: &str, flags: &str, kept: &str| {
        job(
            name,
            &format!("cd {suite} && npx playwright test{flags}"),
            &upload("${{ !cancelled() }}", kept),
        )
    };
    let jobs = [
        step("sharded", "shard", " --shard=1/4", "shard/blob-report"),
        step("flag", "plain", " --reporter=blob", "plain/blob-report"),
        step(
            "listed",
            "plain",
            " --reporter=line,blob",
            "plain/blob-report/",
        ),
        step("moved", "moved", "", "moved/parts"),
        step("filed", "filed", "", "filed/out/all.zip"),
        step("first", "both", "", "both/blob-report"),
        step("second", "both", "", "both/playwright-report"),
        step("elsewhere", "shard", "", "shard/coverage"),
        step("not-blob", "plain", "", "plain/blob-report"),
        step("old-folder", "moved", "", "moved/blob-report"),
        step("not-filed", "filed", "", "filed/unused"),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let pipeline = "kept:\n  script:\n    - cd shard && npx playwright test\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths: [shard/blob-report]\nemptied:\n  script:\n    - cd shard && npx playwright test\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths: [shard/blob-report]\n    exclude: [\"**/*.zip\"]\n";
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/e2e.yml:{}", line_of(&text, job));
    let bad = ["elsewhere", "not-blob", "old-folder", "not-filed"];
    let mut wanted: Vec<String> = bad.iter().map(|job| at(job)).collect();
    let emptied = format!(".gitlab-ci.yml:{}", line_of(pipeline, "emptied"));
    wanted.push(emptied.clone());
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(&at("elsewhere"), &["path: shard/blob-report}"])?;
    said.names(
        &emptied,
        &["exclude **/*.zip drops the traces in shard/blob-report"],
    )?;
    Ok(())
}

#[test]
fn an_action_step_with_no_if_runs_and_a_left_out_path_is_not_kept() -> Fine {
    let repo = ready("recording-action-upload")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let step = "    - uses: actions/upload-artifact@v7\n      with:\n        path: test-results\n";
    put(
        &repo,
        ".github/actions/keep/action.yml",
        &format!("name: keep\nruns:\n  using: composite\n  steps:\n{step}"),
    )?;
    let jobs = [
        job(
            "kept",
            "npx playwright test",
            "      - uses: ./.github/actions/keep\n        if: failure()\n",
        ),
        job(
            "skipped",
            "npx playwright test",
            "      - uses: ./.github/actions/keep\n",
        ),
        job(
            "left-out",
            "npx playwright test",
            &upload(
                "failure()",
                "|\n            .\n            !test-results/**",
            ),
        ),
        job(
            "other-out",
            "npx playwright test",
            &upload("failure()", "|\n            .\n            !coverage/**"),
        ),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/e2e.yml:{}", line_of(&text, job));
    let mut wanted = vec![at("skipped"), at("left-out")];
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    Ok(())
}

#[test]
fn a_command_that_only_lists_or_names_the_suite_runs_nothing() -> Fine {
    let repo = ready("recording-talk")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let jobs = [
        job("list", "npx playwright test --list", ""),
        job("said", "echo run npx playwright test by hand", ""),
        job("searched", "grep -rn playwright test", ""),
        job("run", "npx playwright test", ""),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let said = check(&repo)?;
    let at = format!(".github/workflows/e2e.yml:{}", line_of(&text, "run"));
    assert_eq!(said.places(), [at.as_str()], "{}", said.0);
    Ok(())
}

#[test]
fn a_condition_with_very_many_brackets_is_read_to_an_end() -> Fine {
    let repo = ready("recording-deep")?;
    put(&repo, "playwright.config.ts", &settings(""))?;
    let deep = format!("{}failure()", "(".repeat(100_000));
    let text = workflow(&job(
        "deep",
        "npx playwright test",
        &upload(&deep, "test-results"),
    ));
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let said = check(&repo)?;
    let told = "job deep: only a run can tell whether the upload keeps the recording";
    assert!(said.0.contains(told));

    // What stands behind the brackets can change the answer, so there is none.
    let brackets = ("(".repeat(100), ")".repeat(100));
    let deep = format!(
        "cancelled() && {}success(){} || failure()",
        brackets.0, brackets.1
    );
    let text = workflow(&job(
        "deep",
        "npx playwright test",
        &upload(&deep, "test-results"),
    ));
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    assert!(check(&repo)?.0.contains(told));
    Ok(())
}
