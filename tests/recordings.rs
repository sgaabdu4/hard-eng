mod recorded;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use recorded::{Fine, add, check, job, line_of, mend, outcome, put, settings, upload, workflow};
use ws::{Repo, git, ready};

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn a_playwright_setting_keeps_the_trace_of_a_failed_test() -> Fine {
    let repo = ready("recording-settings")?;
    let bad = [
        ("none", "  testDir: \"./tests\",\n", 4),
        ("off", "  use: {\n    trace: \"off\",\n  },\n", 5),
        (
            "retry",
            "  use: {\n    trace: \"on-first-retry\",\n  },\n",
            5,
        ),
        (
            "project",
            "  use: { trace: \"retain-on-failure\" },\n  projects: [\n    { name: \"chrome\", use: { ...devices[\"Desktop Chrome\"] } },\n    { name: \"firefox\", use: { trace: \"off\" } },\n  ],\n",
            7,
        ),
        (
            "computed",
            "  use: {\n    trace: process.env.PWTRACE,\n  },\n",
            5,
        ),
        (
            "ci",
            "  use: {\n    trace: process.env.CI ? \"off\" : \"on\",\n  },\n",
            5,
        ),
    ];
    let good = [
        ("kept", "  use: { trace: \"retain-on-failure\" },\n"),
        (
            "retried",
            "  retries: process.env.CI ? 2 : 0,\n  use: { trace: \"on-first-retry\" },\n",
        ),
        (
            "branch",
            "  use: { trace: process.env.CI ? \"retain-on-failure\" : \"off\" },\n",
        ),
        (
            "projects",
            "  projects: [\n    { name: \"chrome\", use: { ...devices[\"Desktop Chrome\"], trace: \"on\" } },\n  ],\n",
        ),
        (
            "form",
            "  use: { trace: { mode: \"retain-on-failure\" } },\n",
        ),
    ];
    for (name, body, _) in &bad {
        put(
            &repo,
            &format!("{name}/playwright.config.ts"),
            &settings(body),
        )?;
    }
    for (name, body) in &good {
        put(
            &repo,
            &format!("{name}/playwright.config.ts"),
            &settings(body),
        )?;
    }
    put(
        &repo,
        "shared/base.ts",
        "export const base = { use: { trace: \"retain-on-failure\" as const } };\n",
    )?;
    put(
        &repo,
        "spread/playwright.config.ts",
        "import { defineConfig } from \"@playwright/test\";\nimport { base } from \"../shared/base\";\n\nexport default defineConfig(base, { testDir: \"./tests\" });\n",
    )?;
    // Forms that projects write, which all keep the trace.
    let forms = [
        (
            "constant",
            "import type { PlaywrightTestConfig } from \"@playwright/test\";\nconst isCI = !!process.env.CI;\nconst config: PlaywrightTestConfig = {\n  retries: isCI ? 2 : 0,\n  use: { trace: \"on-first-retry\" },\n};\nexport default config;\n",
        ),
        (
            "common",
            "const { defineConfig, devices } = require(\"@playwright/test\");\nconst TRACE = \"retain-on-failure\";\nmodule.exports = defineConfig({\n  use: { trace: TRACE },\n  projects: [{ name: \"a\", use: devices[\"Desktop Safari\"] }],\n});\n",
        ),
        (
            "factory",
            "import { create } from \"@acme/settings\";\n\nexport default create({ use: { trace: \"on\" } });\n",
        ),
        (
            "fallback",
            "export default { use: { trace: process.env.TRACE ?? \"retain-on-failure\" } };\n",
        ),
    ];
    for (name, text) in forms {
        put(&repo, &format!("{name}/playwright.config.ts"), text)?;
    }
    let said = check(&repo)?;
    let mut wanted: Vec<String> = bad
        .iter()
        .map(|(name, _, line)| format!("{name}/playwright.config.ts:{line}"))
        .collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(
        "none/playwright.config.ts:4",
        &["use.trace", "retain-on-failure"],
    )?;
    said.names("retry/playwright.config.ts:5", &["retries"])?;
    said.names("project/playwright.config.ts:7", &["firefox"])?;
    said.names("computed/playwright.config.ts:5", &["process.env.PWTRACE"])?;
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{}", said.0);

    for (name, body, _) in &bad {
        let path = format!("{name}/playwright.config.ts");
        mend(
            &repo,
            &path,
            body,
            "  use: { trace: \"retain-on-failure\" },\n",
        )?;
    }
    let said = check(&repo)?;
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Success), "{}", said.0);
    Ok(())
}

fn suite(repo: &Repo) -> Fine {
    put(
        repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    put(
        repo,
        "site/playwright.config.ts",
        &settings(
            "  outputDir: \"./out\",\n  reporter: process.env.CI ? [[\"html\", { outputFolder: \"report\" }]] : \"list\",\n  use: { trace: \"retain-on-failure\" },\n",
        ),
    )?;
    put(
        repo,
        "site/package.json",
        "{\"name\":\"site\",\"scripts\":{\"test:e2e\":\"playwright test\",\"test:e2e:smoke\":\"node smoke.js\",\"all\":\"npm run test:e2e\"}}\n",
    )?;
    put(
        repo,
        "scripts/e2e.sh",
        "#!/usr/bin/env bash\nset -euo pipefail\nnpx playwright test --workers=1\n",
    )?;
    put(
        repo,
        ".github/actions/suite/action.yml",
        "name: suite\nruns:\n  using: composite\n  steps:\n    - run: bunx playwright test\n      shell: bash\n",
    )?;
    Ok(())
}

#[test]
fn a_github_job_that_runs_the_suite_keeps_its_output_when_it_fails() -> Fine {
    let mut repo = ready("recording-github")?;
    suite(&repo)?;
    commit(&mut repo)?;
    let site = "    defaults:\n      run:\n        working-directory: site\n";
    let in_site = |name: &str, run: &str, after: &str| {
        job(name, run, after).replacen("    steps:\n", &format!("{site}    steps:\n"), 1)
    };
    let early = format!(
        "  early:\n    runs-on: ubuntu-latest\n    steps:\n{}      - run: npx playwright test\n",
        upload("always()", "test-results")
    );
    let jobs = [
        job("none", "npx playwright test", ""),
        early,
        job(
            "success",
            "npx playwright test",
            &upload("success()", "test-results"),
        ),
        job(
            "plain",
            "npx playwright test",
            &upload("runner.os == 'Linux'", "test-results"),
        ),
        job(
            "elsewhere",
            "npx playwright test",
            &upload("failure()", "coverage"),
        ),
        job("shell", "bash scripts/e2e.sh", ""),
        job(
            "action",
            "echo start",
            "      - uses: ./.github/actions/suite\n",
        ),
        in_site(
            "script",
            "npm run all",
            &upload("failure()", "site/coverage"),
        ),
        in_site("results", "npm run all", &upload("failure()", "site/out")),
        job(
            "good",
            "npx playwright test",
            &upload("failure()", "test-results"),
        ),
        job(
            "parent",
            "npx playwright test",
            &upload("${{ !cancelled() }}", "."),
        ),
        job(
            "either",
            "pnpm exec playwright test",
            &upload("success() || failure()", "\"**/test-results/**\""),
        ),
        in_site(
            "both",
            "npm run test:e2e",
            &upload(
                "always()",
                "|\n            site/out\n            site/report/",
            ),
        ),
        in_site("smoke", "npm run test:e2e:smoke", ""),
        job(
            "twice",
            "bash scripts/e2e.sh",
            &format!(
                "{}      - run: bash scripts/e2e.sh\n",
                upload("failure()", "test-results")
            ),
        ),
        job("words", "echo \"playwright test\"", ""),
        in_site(
            "unknown",
            "cd \"$SOMEWHERE\" && npx playwright test",
            &upload("always()", "anything"),
        ),
        job("install", "npx playwright install --with-deps", ""),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let said = check(&repo)?;
    let file = ".github/workflows/e2e.yml";
    let bad = [
        "none",
        "early",
        "success",
        "plain",
        "elsewhere",
        "shell",
        "action",
        "script",
        "twice",
    ];
    let mut wanted: Vec<String> = bad
        .iter()
        .map(|job| format!("{file}:{}", line_of(&text, job)))
        .collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    let longest = said.findings().into_iter().map(str::len).max();
    assert!(
        longest < Some(300),
        "a cut line loses the words\n{}",
        said.0
    );
    let at = |job: &str| format!("{file}:{}", line_of(&text, job));
    said.names(
        &at("none"),
        &[
            "job none",
            "actions/upload-artifact",
            "if: failure()",
            "test-results",
        ],
    )?;
    said.names(&at("success"), &["success()"])?;
    said.names(&at("script"), &["site/report"])?;
    Ok(())
}

#[test]
fn what_cannot_be_judged_in_a_workflow_is_named_and_an_old_job_is_counted() -> Fine {
    let mut repo = ready("recording-named")?;
    suite(&repo)?;
    let old = workflow(&job("old", "npx playwright test", ""));
    put(&repo, ".github/workflows/old.yml", &old)?;
    let names = ["away", "secret", "token", "maybe"];
    let first = names.map(|name| job(name, "npm test", "")).concat();
    put(&repo, ".github/workflows/new.yml", &workflow(&first))?;
    commit(&mut repo)?;
    let jobs = [
        "  away:\n    uses: someone/shared/.github/workflows/e2e.yml@main\n".to_owned(),
        job(
            "secret",
            "npx playwright test",
            "        env:\n          PASSWORD: ${{ secrets.E2E_PASSWORD }}\n",
        ),
        job(
            "token",
            "npx playwright test",
            "        env:\n          GH: ${{ secrets.GITHUB_TOKEN }}\n",
        ),
        job(
            "maybe",
            "npx playwright test",
            &upload(
                "failure() && github.ref == 'refs/heads/main'",
                "test-results",
            ),
        ),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/new.yml", &text)?;
    let said = check(&repo)?;
    let token = format!(".github/workflows/new.yml:{}", line_of(&text, "token"));
    assert_eq!(said.places(), [token.as_str()], "{}", said.0);
    let notes = said.notes().join("\n");
    for words in [
        "job away uses a workflow outside this repository",
        "job secret reads a stored secret",
        "job maybe",
        "1 old finding",
    ] {
        assert!(notes.contains(words), "{words}\n{}", said.0);
    }

    // A change of the file that states the job makes the old finding count.
    add(&repo, ".github/workflows/old.yml", "# more\n")?;
    let said = check(&repo)?;
    let at_old = format!(".github/workflows/old.yml:{}", line_of(&old, "old"));
    assert!(said.places().contains(&at_old.as_str()), "{}", said.0);
    Ok(())
}

#[test]
fn a_project_whose_ci_runs_no_suite_gets_nothing() -> Fine {
    let repo = ready("recording-without")?;
    let jobs = job("unit", "npm test", "")
        + "  away:\n    uses: someone/shared/.github/workflows/release.yml@main\n";
    put(&repo, ".github/workflows/ci.yml", &workflow(&jobs))?;
    put(
        &repo,
        ".gitlab-ci.yml",
        "unit:\n  script:\n    - npm test\n",
    )?;
    let said = check(&repo)?;
    assert_eq!(said.findings(), Vec::<&str>::new(), "{}", said.0);
    let notes = said.notes().join("\n");
    assert!(!notes.contains("recording"), "{}", said.0);
    Ok(())
}

#[test]
fn a_secret_in_the_env_of_the_workflow_stops_no_job_for_its_browser_output() -> Fine {
    let repo = ready("recording-workflow-env")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let jobs = job("e2e", "npx playwright test", "");
    let signed = workflow(&jobs).replace(
        "jobs:\n",
        "env:\n  PASSWORD: ${{ secrets.E2E_PASSWORD }}\njobs:\n",
    );
    let plain = workflow(&jobs).replace("jobs:\n", "env:\n  LEVEL: debug\njobs:\n");
    put(&repo, ".github/workflows/signed.yml", &signed)?;
    put(&repo, ".github/workflows/plain.yml", &plain)?;
    let said = check(&repo)?;
    let at = format!(".github/workflows/plain.yml:{}", line_of(&plain, "e2e"));
    assert_eq!(said.places(), [at.as_str()], "{}", said.0);
    let note = "signed.yml job e2e reads a stored secret";
    assert!(said.notes().join("\n").contains(note), "{}", said.0);
    Ok(())
}

#[test]
fn a_change_of_a_script_file_or_an_action_that_starts_the_suite_blocks() -> Fine {
    let mut repo = ready("recording-sources")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let jobs = [
        job("shell", "bash scripts/e2e.sh", ""),
        job(
            "action",
            "echo start",
            "      - uses: ./.github/actions/suite\n",
        ),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/e2e.yml", &text)?;
    let pipeline = "lab:\n  script:\n    - bash scripts/lab.sh\n";
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    let action = "name: suite\nruns:\n  using: composite\n  steps:\n    - run: echo later\n      shell: bash\n";
    put(&repo, ".github/actions/suite/action.yml", action)?;
    put(&repo, "scripts/e2e.sh", "#!/bin/sh\necho later\n")?;
    put(&repo, "scripts/lab.sh", "#!/bin/sh\necho later\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;

    // No file that states a job changes, only the script files. The other YAML file has the CI read.
    put(&repo, "other.yml", "a: 1\n")?;
    add(&repo, "scripts/e2e.sh", "npx playwright test\n")?;
    add(&repo, "scripts/lab.sh", "npx playwright test\n")?;
    let said = check(&repo)?;
    let file = ".github/workflows/e2e.yml";
    let shell = format!("{file}:{}", line_of(&text, "shell"));
    let mut wanted = vec![shell.clone(), ".gitlab-ci.yml:1".to_owned()];
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);

    repo.edit(".github/actions/suite/action.yml", |text| {
        text.replace("echo later", "npx playwright test")
    })?;
    let said = check(&repo)?;
    wanted.push(format!("{file}:{}", line_of(&text, "action")));
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    Ok(())
}
