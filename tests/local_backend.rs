mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

/// The fixtures keep the recording of a failed test, so only the rules of the backend speak.
const KEPT: &str = "      - uses: actions/upload-artifact@v7\n        if: failure()\n        with: {path: \"test-results\\nflutter-report.json\"}\n";
const SAVED: &str = "  artifacts: {when: on_failure, paths: [test-results], expire_in: 1 week, access: developer}\n";

const APP: &str = "{\"name\":\"t\",\"private\":true,\"dependencies\":{\"vite\":\"7.0.0\"},\"scripts\":{\"test:e2e\":\"hard-eng stack -- playwright test\",\"test:e2e:smoke\":\"playwright test smoke\",\"db\":\"supabase start\",\"pretest:journey\":\"bun run db\",\"test:journey\":\"playwright test\"}}\n";
const SUPABASE: [(&str, &str); 2] = [
    ("package.json", APP),
    ("supabase/config.toml", "project_id = \"demo\"\n"),
];
const COMPOSE: &str = "services:\n  appwrite:\n    image: appwrite/appwrite:2.8.2\n    labels:\n      - traefik.docker.network=${COMPOSE_PROJECT_NAME}_appwrite\nnetworks:\n  appwrite: {}\n";
const APPWRITE: [(&str, &str); 3] = [
    ("package.json", APP),
    ("appwrite.config.json", "{\"projectId\":\"demo\"}\n"),
    ("appwrite/docker-compose.yml", COMPOSE),
];
const WORKFLOW: &str = ".github/workflows/e2e.yml";

struct Project {
    root: PathBuf,
    records: PathBuf,
    base: String,
}

struct Ran {
    said: String,
}

impl Ran {
    /// Each finding of the job as `file:line rule`.
    fn found(&self) -> Vec<String> {
        self.said
            .lines()
            .filter_map(|line| line.strip_suffix(" (own-rules)"))
            .filter_map(|line| Some(line.split_once(": ")?.0.to_owned()))
            .collect()
    }

    fn named(&self, text: &str) -> bool {
        self.said
            .lines()
            .any(|line| line.starts_with("own-rules: ") && line.contains(text))
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Project {
    /// The files are the change of the branch; the base holds only a readme.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let mut project = Project {
            root: top.join("repo"),
            records: top.join("records"),
            base: String::new(),
        };
        fs::create_dir_all(&project.root)?;
        git(&project.root, &["init", "-q"])?;
        project.write("README.md", "A project.\n")?;
        project.commit()?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        Ok(project)
    }

    fn commit(&mut self) -> Tested {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", "base"])?;
        self.base = git(&self.root, &["rev-parse", "HEAD"])?;
        Ok(())
    }

    fn write(&self, path: &str, text: &str) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, text)?;
        Ok(())
    }

    fn check(&self) -> Result<Ran, Box<dyn Error>> {
        if self.records.exists() {
            fs::remove_dir_all(&self.records)?;
        }
        let out = command::program()?
            .args(["check", "--base", &self.base, "--records"])
            .arg(&self.records)
            .current_dir(&self.root)
            .output()?;
        let mut said = String::from_utf8(out.stdout)?;
        said.push_str(&String::from_utf8(out.stderr)?);
        assert!(self.records.exists(), "check judged nothing:\n{said}");
        Ok(Ran { said })
    }
}

fn step(run: &str) -> String {
    let run: String = run
        .lines()
        .map(|line| format!("          {line}\n"))
        .collect();
    format!(
        "on: pull_request\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v5\n      - run: |\n{run}{KEPT}    timeout-minutes: 5\n"
    )
}

const MISSING: &str = "supabase/config.toml:1 no-local-backend";

#[test]
fn a_backend_with_no_job_that_starts_it_is_found_when_the_change_touches_it() -> Tested {
    let mut project = Project::new("backend-missing", &SUPABASE)?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [MISSING], "{}", ran.said);

    project.commit()?;
    project.write("src/page.ts", "export const title = \"page\";\n")?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    assert!(ran.named("supabase/config.toml"), "{}", ran.said);

    project.write("package.json", &APP.replace("\"t\"", "\"u\""))?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [MISSING], "{}", ran.said);
    Ok(())
}

#[test]
fn a_step_that_starts_the_stack_counts_only_as_a_whole_command() -> Tested {
    let project = Project::new("backend-steps", &SUPABASE)?;
    project.write(
        "scripts/e2e.sh",
        "#!/bin/sh\nset -eu\nsupabase start -x studio\nbun run test:journey\n",
    )?;
    project.write("web/package.json", "{\"name\":\"web\",\"scripts\":{\"test:e2e\":\"cd .. && hard-eng stack --wait 300 -- playwright test\",\"stack\":\"sh ../scripts/e2e.sh\"}}\n")?;
    for (run, counts) in [
        ("hard-eng stack -- bun run test:e2e", true),
        ("supabase start", true),
        ("bunx supabase@3.8.0 start --ignore-health-check", true),
        ("npx --yes supabase --workdir . start", true),
        ("mise exec aqua:supabase/cli@2.1.0 -- supabase start", true),
        ("bun run test:e2e", true),
        ("bun run test:e2e -- --headed", true),
        ("cd web && bun run test:e2e", true),
        ("npm run --prefix web test:e2e", true),
        ("sh scripts/e2e.sh", true),
        ("./scripts/e2e.sh", true),
        ("bun run test:journey", true),
        ("timeout 600 bash -c 'supabase start'", true),
        ("bun run test:e2e:smoke", false),
        ("supabase db start", false),
        ("supabase status", false),
        ("hard-eng stack --stop", false),
        ("echo supabase start", false),
        ("echo ready # supabase start", false),
        ("supabase-start", false),
        ("docker compose up -d", false),
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        let wanted: &[&str] = if counts { &[] } else { &[MISSING] };
        assert_eq!(ran.found(), wanted, "{run:?}:\n{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_start_behind_a_tool_that_runs_other_commands_counts() -> Tested {
    let project = Project::new("backend-wrappers", &SUPABASE)?;
    project.write(
        "scripts/stack.ts",
        "export const stack = \"supabase start\";\n",
    )?;
    for run in [
        "bunx turbo run test:e2e",
        "cross-env CI=1 supabase start",
        "dotenv -e .env.test -- supabase start",
        "dotenvx run -- bun run db",
        "start-server-and-test 'bun run db' http://localhost:3000 'playwright test'",
        "concurrently --kill-others 'bun run db' 'bun run web'",
        "xvfb-run --auto-servernum supabase start",
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found(), [""; 0], "{run:?}:\n{}", ran.said);
        assert!(!ran.named("supabase/config.toml"), "{run:?}:\n{}", ran.said);
    }
    project.write(
        "playwright.config.ts",
        "export default { use: { trace: \"on\" }, webServer: { command: \"supabase start\" } };\n",
    )?;
    for (run, unread) in [
        ("bunx playwright test", "playwright.config.ts"),
        ("bun scripts/stack.ts", "scripts/stack.ts"),
        ("bunx nx e2e web", ".github/workflows/e2e.yml"),
        (
            "yarn workspaces foreach run e2e",
            ".github/workflows/e2e.yml",
        ),
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found(), [""; 0], "{run:?}:\n{}", ran.said);
        assert!(
            ran.named("not judged") && ran.named(unread),
            "{run:?}:\n{}",
            ran.said
        );
    }
    Ok(())
}

#[test]
fn many_fixed_names_of_one_kind_get_one_note_that_counts_the_others() -> Tested {
    let project = Project::new("backend-compose-many", &APPWRITE)?;
    project.write(WORKFLOW, &step("docker compose up -d"))?;
    let services: String = (0..12)
        .map(|at| format!("  s{at}:\n    image: redis\n    container_name: c{at}\n"))
        .collect();
    project.write(
        "appwrite/docker-compose.yml",
        &format!("{COMPOSE}volumes:\n  data:\n    name: kept\n")
            .replace("services:\n", &format!("services:\n{services}")),
    )?;
    let ran = project.check()?;
    assert_eq!(ran.found().len(), 13, "{}", ran.said);
    assert!(
        ran.named("11 more container_name") && ran.named("${COMPOSE_PROJECT_NAME}_data"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_file_that_only_pins_or_names_the_backend_starts_nothing() -> Tested {
    let project = Project::new("backend-mentions", &SUPABASE)?;
    project.write(
        "mise.toml",
        "[tools]\n\"aqua:supabase/cli\" = \"2.1.0\"\n[tasks.web]\nrun = \"bun run start\"\n",
    )?;
    project.write(
        "playwright.config.ts",
        "import { supabase } from \"./client\";\nexport default { use: { trace: \"on\" }, webServer: { command: \"bun run start\" } };\n",
    )?;
    for run in ["mise install", "mise run web", "bunx playwright test"] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found(), [MISSING], "{run:?}:\n{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_change_of_an_included_pipeline_file_is_a_change_of_the_ci() -> Tested {
    let mut project = Project::new("backend-include", &SUPABASE)?;
    project.write(".gitlab-ci.yml", "include:\n  - local: /ci/e2e.yml\n")?;
    project.write("ci/e2e.yml", "e2e:\n  script: supabase start\n")?;
    project.commit()?;
    project.write(
        "ci/e2e.yml",
        &format!("e2e:\n  script: playwright test\n{SAVED}"),
    )?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [MISSING], "{}", ran.said);
    Ok(())
}

#[test]
fn a_working_directory_and_an_action_of_the_repository_are_followed() -> Tested {
    let project = Project::new("backend-actions", &SUPABASE)?;
    project.write(
        "web/package.json",
        "{\"name\":\"web\",\"scripts\":{\"journey\":\"supabase start\"}}\n",
    )?;
    project.write(
        ".github/actions/stack/action.yml",
        "runs:\n  using: composite\n  steps:\n    - shell: bash\n      run: supabase start\n",
    )?;
    let in_web = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bun run journey\n        working-directory: web\n    timeout-minutes: 5\n";
    let action = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: ./.github/actions/stack\n    timeout-minutes: 5\n";
    let elsewhere = "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bun run journey\n    timeout-minutes: 5\n";
    for (workflow, counts) in [(in_web, true), (action, true), (elsewhere, false)] {
        project.write(WORKFLOW, workflow)?;
        let ran = project.check()?;
        let wanted: &[&str] = if counts { &[] } else { &[MISSING] };
        assert_eq!(ran.found(), wanted, "{workflow}:\n{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_gitlab_job_counts_with_the_lines_that_it_takes_from_a_template_or_a_local_file() -> Tested {
    let project = Project::new("backend-gitlab", &SUPABASE)?;
    let template = ".stack:\n  before_script:\n    - supabase start\n";
    let extends = format!(
        "{template}e2e:\n  extends: .stack\n  script:\n    - bun run test:journey\n{SAVED}"
    );
    let reference = format!(
        "{template}e2e:\n  script:\n    - !reference [.stack, before_script]\n    - playwright test\n{SAVED}"
    );
    let included = "include:\n  - local: /ci/e2e.yml\n";
    project.write("ci/e2e.yml", "e2e:\n  script: supabase start\n")?;
    let bare = format!("e2e:\n  script:\n    - playwright test\n{SAVED}");
    for (pipeline, counts) in [
        (extends.as_str(), true),
        (reference.as_str(), true),
        (included, true),
        (template, false),
        (bare.as_str(), false),
    ] {
        if !counts && project.root.join("ci").exists() {
            fs::remove_dir_all(project.root.join("ci"))?;
        }
        project.write(".gitlab-ci.yml", pipeline)?;
        let ran = project.check()?;
        let wanted: &[&str] = if counts { &[] } else { &[MISSING] };
        assert_eq!(ran.found(), wanted, "{pipeline}:\n{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_removed_job_is_found_and_a_script_in_another_language_is_named_as_not_judged() -> Tested {
    let mut project = Project::new("backend-removed", &SUPABASE)?;
    project.write(WORKFLOW, &step("supabase start"))?;
    project.commit()?;
    fs::remove_file(project.root.join(WORKFLOW))?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [MISSING], "{}", ran.said);

    project.write("scripts/e2e.mjs", "spawn(\"supabase\", [\"start\"]);\n")?;
    project.write(WORKFLOW, &step("node scripts/e2e.mjs"))?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    assert!(ran.named("scripts/e2e.mjs"), "{}", ran.said);
    Ok(())
}

#[test]
fn an_appwrite_backend_is_started_by_compose_up_and_found_without_it() -> Tested {
    let project = Project::new("backend-appwrite", &APPWRITE)?;
    let ran = project.check()?;
    assert_eq!(
        ran.found(),
        ["appwrite.config.json:1 no-local-backend"],
        "{}",
        ran.said
    );
    for (run, counts) in [
        (
            "docker compose -f appwrite/docker-compose.yml up -d --wait",
            true,
        ),
        ("docker-compose up -d", true),
        ("hard-eng stack -- bun run test:journey", true),
        (
            "docker compose -f appwrite/docker-compose.yml config",
            false,
        ),
        ("supabase start", false),
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found().is_empty(), counts, "{run:?}:\n{}", ran.said);
    }
    Ok(())
}

#[test]
fn a_project_with_no_backend_or_no_app_gets_no_finding() -> Tested {
    let plain = Project::new("backend-none", &[("package.json", APP)])?;
    let ran = plain.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    assert!(!ran.said.contains("no-local-backend"), "{}", ran.said);

    let only = Project::new(
        "backend-no-app",
        &[
            (
                "package.json",
                "{\"name\":\"db\",\"private\":true,\"scripts\":{\"start\":\"supabase start\"}}\n",
            ),
            ("supabase/config.toml", "project_id = \"demo\"\n"),
        ],
    )?;
    let ran = only.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    assert!(ran.named("no app"), "{}", ran.said);
    Ok(())
}

#[test]
fn a_fixed_name_in_the_compose_file_of_the_change_is_found_at_its_line() -> Tested {
    let bad = "services:\n  appwrite:\n    container_name: appwrite\n    image: appwrite/appwrite:2.8.2\n    labels:\n      - traefik.docker.network=appwrite\n  extra:\n    image: redis\n    labels:\n      traefik.docker.network: outside\nnetworks:\n  appwrite: {}\n  outside:\n    external: true\nvolumes:\n  data:\n    name: appwrite-data\n  held:\n    external: true\n    name: kept\n";
    let mut project = Project::new("backend-compose", &APPWRITE)?;
    project.write(WORKFLOW, &step("docker compose up -d"))?;
    project.write("appwrite/docker-compose.yml", bad)?;
    project.write(
        "docker-compose.yml",
        "services:\n  web:\n    container_name: web\n    image: nginx\n",
    )?;
    let ran = project.check()?;
    let at = |line: u32| format!("appwrite/docker-compose.yml:{line} compose-fixed-name");
    assert_eq!(ran.found(), [at(3), at(6), at(17)], "{}", ran.said);
    assert!(
        ran.named("${COMPOSE_PROJECT_NAME}_data")
            && ran.named("traefik.docker.network=${COMPOSE_PROJECT_NAME}_appwrite"),
        "{}",
        ran.said
    );

    project.commit()?;
    project.write("src/page.ts", "export const title = \"page\";\n")?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    project.write("appwrite/docker-compose.yml", COMPOSE)?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [""; 0], "{}", ran.said);
    Ok(())
}

/// The name, the run text of the step and the files of the project.
type Case = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

#[test]
fn a_job_that_starts_the_backend_rightly_is_not_refused() -> Tested {
    let mut bad = Vec::new();
    let cases: [Case; 16] = [
        (
            "global-setup",
            "bunx playwright test",
            &[
                (
                    "playwright.config.ts",
                    "export default { use: { trace: \"on\" }, globalSetup: \"./e2e/global-setup.ts\" };\n",
                ),
                (
                    "e2e/global-setup.ts",
                    "import { execSync } from \"node:child_process\";\nexport default () => execSync(\"supabase start\");\n",
                ),
            ],
        ),
        (
            "lines",
            "node scripts/e2e.mjs",
            &[(
                "scripts/e2e.mjs",
                "spawnSync(\n  \"supabase\",\n  [\n    \"start\",\n    \"-x\",\n    \"studio\",\n  ],\n  { stdio: \"inherit\" },\n);\n",
            )],
        ),
        (
            "import",
            "node scripts/e2e.mjs",
            &[
                (
                    "scripts/e2e.mjs",
                    "import { up } from \"./stack.mjs\";\nup();\n",
                ),
                (
                    "scripts/stack.mjs",
                    "export const up = () => execSync(\"supabase start\");\n",
                ),
            ],
        ),
        (
            "dirname",
            "./scripts/e2e.sh",
            &[
                (
                    "scripts/e2e.sh",
                    "#!/usr/bin/env bash\ncd \"$(dirname \"$0\")\"\n./db.sh\n",
                ),
                ("scripts/db.sh", "#!/bin/sh\nsupabase start\n"),
            ],
        ),
        (
            "workspace-var",
            "cd \"$GITHUB_WORKSPACE\" && ./scripts/db.sh",
            &[("scripts/db.sh", "#!/bin/sh\nsupabase start\n")],
        ),
        (
            "workspace-path",
            "bash \"$GITHUB_WORKSPACE/scripts/db.sh\"",
            &[("scripts/db.sh", "#!/bin/sh\nsupabase start\n")],
        ),
        ("sudo", "sudo supabase start", &[]),
        ("env", "env CI=1 supabase start", &[]),
        (
            "retry",
            "for i in 1 2 3; do supabase start && break; done",
            &[],
        ),
        ("if", "if ! supabase status; then supabase start; fi", &[]),
        ("function", "up() { supabase start; }\nup", &[]),
        (
            "cypress",
            "bunx cypress run",
            &[(
                "cypress.config.ts",
                "import { execSync } from \"node:child_process\";\nexecSync(\"supabase start\");\nexport default {};\n",
            )],
        ),
        ("npm-run-all", "bunx run-s db web", &[]),
        (
            "make-include",
            "make -C tools e2e",
            &[("tools/Makefile", "e2e:\n\tsupabase start\n")],
        ),
        (
            "bash-e",
            "bash -e scripts/db.sh",
            &[("scripts/db.sh", "supabase start\n")],
        ),
        (
            "bun-shell",
            "bun run e2e/run.ts",
            &[(
                "e2e/run.ts",
                "import { $ } from \"bun\";\nawait $`supabase start`;\n",
            )],
        ),
    ];
    for (name, run, files) in cases {
        let project = Project::new(&format!("backend-right-{name}"), &SUPABASE)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        if !ran.found().is_empty() {
            bad.push(name);
        }
    }
    let project = Project::new("backend-right-action", &APPWRITE)?;
    project.write(WORKFLOW, "on: pull_request\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v5\n      - uses: hoverkraft-tech/compose-action@v2\n        with:\n          compose-file: appwrite/docker-compose.yml\n    timeout-minutes: 5\n")?;
    if !project.check()?.found().is_empty() {
        bad.push("compose-action");
    }
    assert_eq!(bad, [""; 0]);
    Ok(())
}

/// The good twins of the starts above: the same ways with no start in them.
#[test]
fn a_job_whose_followed_files_start_no_backend_is_still_found() -> Tested {
    let cases: [Case; 11] = [
        (
            "global-setup",
            "bunx playwright test",
            &[
                (
                    "playwright.config.ts",
                    "export default { use: { trace: \"on\" }, globalSetup: \"./e2e/global-setup\" };\n",
                ),
                (
                    "e2e/global-setup.ts",
                    "import { execSync } from \"node:child_process\";\nexport default () => execSync(\"echo ready\");\n",
                ),
            ],
        ),
        (
            "config-flag",
            "bunx playwright test -c e2e/pw.config.ts",
            &[("e2e/pw.config.ts", "export default { retries: 1 };\n")],
        ),
        (
            "import",
            "node scripts/e2e.mjs",
            &[
                (
                    "scripts/e2e.mjs",
                    "import { up } from \"./stack.mjs\";\nimport \"./e2e.mjs\";\nup();\n",
                ),
                (
                    "scripts/stack.mjs",
                    "export const up = () => spawnSync(\n  \"supabase\",\n  [\n    \"status\",\n  ],\n);\n",
                ),
            ],
        ),
        (
            "dirname",
            "./scripts/e2e.sh",
            &[
                (
                    "scripts/e2e.sh",
                    "#!/usr/bin/env bash\ncd \"$(dirname \"$0\")\"\n./db.sh\n\"${BASH_SOURCE[0]%/*}/db.sh\"\n",
                ),
                ("scripts/db.sh", "#!/bin/sh\nsupabase status\n"),
            ],
        ),
        (
            "workspace",
            "cd \"${GITHUB_WORKSPACE}\" && bash \"${{ github.workspace }}/scripts/db.sh\"",
            &[("scripts/db.sh", "#!/bin/sh\nsupabase status\n")],
        ),
        (
            "options",
            "bash -euo pipefail scripts/db.sh",
            &[("scripts/db.sh", "supabase status\n")],
        ),
        (
            "make",
            "make -C tools e2e",
            &[
                ("tools/Makefile", "e2e:\n\t@./check.sh\n"),
                ("tools/check.sh", "#!/bin/sh\nsupabase status\n"),
            ],
        ),
        ("npm-run-all", "bunx run-s web lint", &[]),
        (
            "cypress",
            "bunx cypress run",
            &[(
                "cypress.config.ts",
                "export default { e2e: { baseUrl: \"http://localhost:3000\" } };\n",
            )],
        ),
        (
            "variables",
            "echo \"$CI\"\ncd \"$RUNNER_TEMP\"\nNAME=\"$CI\"\nsource ~/.profile",
            &[],
        ),
        (
            "python",
            "python scripts/e2e.py",
            &[(
                "scripts/e2e.py",
                "subprocess.run([\"supabase\", \"status\"])\n",
            )],
        ),
    ];
    let mut bad = Vec::new();
    for (name, run, files) in cases {
        let project = Project::new(&format!("backend-twin-{name}"), &SUPABASE)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        if ran.found() != [MISSING] {
            bad.push(format!("{name}: {}", ran.said));
        }
    }
    assert_eq!(bad, [""; 0]);
    Ok(())
}

#[test]
fn a_start_that_cannot_be_read_names_the_job_as_not_judged() -> Tested {
    let project = Project::new("backend-unread", &SUPABASE)?;
    project.write(
        "scripts/multi.py",
        "subprocess.run([\n    \"supabase\",\n    \"start\",\n])\n",
    )?;
    project.write(
        "scripts/args.mjs",
        "const args = [\"start\"];\nspawn(\"supabase\", args);\n",
    )?;
    project.write("scripts/calls.mjs", "execSync(\"bun run db\");\n")?;
    project.write("tools/Makefile", "e2e:\n\tbun run db\n")?;
    project.write("scripts/db", "#!/bin/sh\nsupabase start\n")?;
    project.write("scripts/broken.mjs", "spawn(\"supabase\", [\"start\"\n")?;
    for run in [
        "bash \"$SCRIPT\"",
        "cd \"$APP\" && ./db.sh",
        "cd \"$APP\" && make e2e",
        "\"$SCRIPT_DIR/db.sh\"",
        "$START_BACKEND",
        "sh -c \"$CMD\"",
        "supabase \"$VERB\"",
        "bun run ${{ matrix.script }}",
        "${{ inputs.command }}",
        "\"$SCRIPT_DIR/db\"",
        "bash ./made-by-the-build.sh",
        "bash ../outside.sh",
        "python scripts/multi.py",
        "node scripts/args.mjs",
        "node scripts/calls.mjs",
        "node scripts/broken.mjs",
        "make -C tools e2e",
        "make --directory=missing e2e",
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found(), [""; 0], "{run:?}:\n{}", ran.said);
        assert!(ran.named("not judged"), "{run:?}:\n{}", ran.said);
    }
    let job = |step: &str| {
        format!(
            "on: push\njobs:\n  e2e:\n    runs-on: ubuntu-latest\n    steps:\n      - {step}\n    timeout-minutes: 5\n"
        )
    };
    for (step, missing, unread) in [
        ("uses: example/docker-compose-action@v1", false, true),
        (
            "uses: nick-fields/retry@v3\n        with:\n          command: supabase start",
            false,
            true,
        ),
        (
            "uses: cypress-io/github-action@v6\n        with:\n          start: bun run db",
            false,
            false,
        ),
        (
            "uses: example/step@v1\n        with:\n          entrypoint: supabase start",
            false,
            true,
        ),
        (
            "run: subprocess.run([\"supabase\", \"start\"])\n        shell: python",
            false,
            true,
        ),
        (
            "uses: actions/setup-node@v4\n        with:\n          node-version: 24",
            true,
            false,
        ),
    ] {
        project.write(WORKFLOW, &job(step))?;
        let ran = project.check()?;
        assert_eq!(ran.named("not judged"), unread, "{step}:\n{}", ran.said);
        assert_eq!(ran.found() == [MISSING], missing, "{step}:\n{}", ran.said);
    }
    project.write(
        ".gitlab-ci.yml",
        "e2e:\n  trigger:\n    include: ci/child.yml\n",
    )?;
    project.write(WORKFLOW, &step("playwright test"))?;
    let ran = project.check()?;
    assert!(
        ran.found().is_empty() && ran.named("not judged"),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn an_import_by_another_name_is_followed_or_the_job_is_not_judged() -> Tested {
    let setup = "export default () => execSync(\"supabase start\");\n";
    let cases: [Case; 6] = [
        (
            "alias",
            "node e2e/run.mjs",
            &[
                ("e2e/run.mjs", "import up from \"@/e2e/stack\";\nup();\n"),
                (
                    "src/e2e/stack.ts",
                    "export default () => execSync(\"supabase start\");\n",
                ),
            ],
        ),
        (
            "no-ending",
            "node e2e/run.mjs",
            &[
                ("e2e/run.mjs", "execFileSync(\"./e2e/db\");\n"),
                ("e2e/db", "#!/bin/sh\nsupabase start\n"),
            ],
        ),
        (
            "python",
            "python e2e/run.py",
            &[
                ("e2e/run.py", "from stack import up\nup()\n"),
                (
                    "e2e/stack.py",
                    "def up():\n    subprocess.run([\"supabase\", \"start\"])\n",
                ),
            ],
        ),
        (
            "glob",
            "node --test e2e/*.test.mjs",
            &[(
                "e2e/db.test.mjs",
                "before(() => execSync(\"supabase start\"));\n",
            )],
        ),
        (
            "local-package",
            "node e2e/run.mjs",
            &[
                (
                    "e2e/run.mjs",
                    "import { up } from \"@repo/stack\";\nup();\n",
                ),
                (
                    "packages/stack/package.json",
                    "{\"name\":\"@repo/stack\"}\n",
                ),
            ],
        ),
        (
            "unknown-import",
            "node e2e/run.mjs",
            &[(
                "e2e/run.mjs",
                "const up = await import(process.env.STACK);\n",
            )],
        ),
    ];
    let mut bad = Vec::new();
    for (name, run, files) in cases {
        let project = Project::new(&format!("backend-name-{name}"), &SUPABASE)?;
        project.write("e2e/setup.mjs", setup)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        if !(ran.found().is_empty() && ran.named("not judged")) {
            bad.push(name);
        }
    }
    assert_eq!(bad, [""; 0]);
    Ok(())
}

#[test]
fn a_command_that_names_nothing_unread_is_still_judged() -> Tested {
    let project = Project::new("backend-plain-commands", &SUPABASE)?;
    project.write(
        "e2e/setup.mjs",
        "import { z } from \"zod\";\nimport \"@scope/outside\";\n",
    )?;
    project.write(
        "src/lib/one.test.mjs",
        "import { one } from \"@/lib/one\";\n",
    )?;
    project.write("src/lib/one.ts", "export const one = 1;\n")?;
    project.write("android/gradlew", "#!/bin/sh\nexec \"$JAVACMD\" \"$@\"\n")?;
    for run in [
        "node -p \"require('./package.json').version\"",
        "node --test src/lib/*.test.mjs",
        "${{ github.workspace }}/e2e/setup.mjs",
        "echo \"PATH=$HOME/bin:$PATH\" >> \"$GITHUB_PATH\"\ncurl -fsSL https://example.invalid/install.sh | sh",
        "if [[ \"${{ matrix.os }}\" == ubuntu* ]]; then sudo apt-get update; fi",
        "cd android && ./gradlew assembleRelease",
        ". \"$NVM_DIR/nvm.sh\"\n\"$ANDROID_HOME/platform-tools/adb\" devices\n\"$FLUTTER_ROOT/bin/flutter\" test",
        "\"$RUNNER_TOOL_CACHE/some/bin/tool\" --version\nbash -c \"cd $RUNNER_TEMP && ls\"",
    ] {
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        assert_eq!(ran.found(), [MISSING], "{run:?}:\n{}", ran.said);
    }
    Ok(())
}

const PYTEST_START: &str = "import subprocess\n\ndef pytest_sessionstart():\n    subprocess.run([\"supabase\", \"start\"])\n";
const MISE_TASK: &str = "[tasks.db]\nrun = \"supabase start\"\n";

/// The name, the run text, the file that names the start and the files of the project.
type NamedCase = (
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The start stands in a file that the job reaches in a way that is not read.
#[test]
fn a_start_that_a_file_names_and_no_job_is_seen_to_reach_stops_the_block() -> Tested {
    let cases: [NamedCase; 19] = [
        (
            "vitest",
            "bunx vitest run",
            "test/setup.ts",
            &[
                (
                    "vite.config.ts",
                    "export default { test: { globalSetup: \"./test/setup.ts\" } };\n",
                ),
                (
                    "test/setup.ts",
                    "export default () => execSync(\"supabase start\");\n",
                ),
            ],
        ),
        (
            "pytest",
            "pytest",
            "conftest.py",
            &[("conftest.py", PYTEST_START)],
        ),
        (
            "uv-pytest",
            "uv run pytest",
            "tests/conftest.py",
            &[(
                "tests/conftest.py",
                "subprocess.run(\n    [\n        \"supabase\",\n        \"start\",\n    ]\n)\n",
            )],
        ),
        (
            "uv-script",
            "uv run scripts/e2e.py",
            "scripts/e2e.py",
            &[("scripts/e2e.py", PYTEST_START)],
        ),
        (
            "mise-r",
            "mise r db",
            "mise.toml",
            &[("mise.toml", MISE_TASK)],
        ),
        (
            "mise-short",
            "mise db",
            "mise.toml",
            &[("mise.toml", MISE_TASK)],
        ),
        (
            "make-variable",
            "make e2e",
            "Makefile",
            &[(
                "Makefile",
                "SUPABASE ?= npx supabase\ne2e:\n\t$(SUPABASE) start\n\tplaywright test\n",
            )],
        ),
        (
            "bun-preload",
            "bun test",
            "setup.ts",
            &[
                ("bunfig.toml", "[test]\npreload = [\"./setup.ts\"]\n"),
                ("setup.ts", "await $`supabase start`;\n"),
            ],
        ),
        (
            "node-test-folder",
            "node --test e2e/",
            "e2e/db.test.mjs",
            &[(
                "e2e/db.test.mjs",
                "before(() => execSync(\"supabase start\"));\n",
            )],
        ),
        ("eval", "eval 'supabase start'", WORKFLOW, &[]),
        ("retry", "retry 3 supabase start", WORKFLOW, &[]),
        ("wireit", "npx wireit", WORKFLOW, &[]),
        (
            "go",
            "go test ./...",
            "db_test.go",
            &[(
                "db_test.go",
                "exec.Command(\"supabase\", \"start\").Run()\n",
            )],
        ),
        (
            "flutter",
            "flutter test integration_test --file-reporter json:flutter-report.json",
            "integration_test/db.dart",
            &[(
                "integration_test/db.dart",
                "Future<void> up() async {\n  await Process.run('supabase', ['--workdir', '.', 'start']);\n}\n",
            )],
        ),
        (
            "argument-list",
            "pytest",
            "tools/up.mjs",
            &[(
                "tools/up.mjs",
                "const args = [\"start\"];\nspawn(\"supabase\", args);\n",
            )],
        ),
        (
            "retry-script",
            "retry 3 ./db.sh",
            "db.sh",
            &[("db.sh", "#!/bin/sh\nnpx supabase@3.8.0 db start\n")],
        ),
        ("eval-script", "eval 'bun run db'", WORKFLOW, &[]),
        ("retry-package-script", "retry 3 bun run db", WORKFLOW, &[]),
        (
            "retry-node",
            "retry 3 node scripts/db.mjs",
            WORKFLOW,
            &[
                (
                    "package.json",
                    "{\"dependencies\":{\"vite\":\"7.0.0\"},\"scripts\":{\"db\":\"node scripts/db.mjs\"}}\n",
                ),
                ("scripts/db.mjs", "execSync(\"supabase start\");\n"),
            ],
        ),
    ];
    let mut bad = Vec::new();
    for (name, run, file, files) in cases {
        let project = Project::new(&format!("backend-named-{name}"), &SUPABASE)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        // `mise r` is read, so that note names the task file alone.
        let by_job = name == "mise-r" || ran.named("e2e");
        let by_name = ran.named("not judged") && ran.named(file) && by_job;
        if !(ran.found().is_empty() && by_name) {
            bad.push(format!("{name}: {}", ran.said));
        }
    }
    assert_eq!(bad, [""; 0]);
    Ok(())
}

/// The good twins: nothing starts the backend, or only a script of the package that no job calls.
#[test]
fn a_project_where_nothing_can_start_the_backend_is_still_found() -> Tested {
    const TEMPLATE: &str = "/* To invoke locally:\n\n  1. Run `supabase start`\n  2. supabase start\n*/\n// supabase start\nDeno.serve(() => new Response(\"ok\"));\n";
    const EVENTS: &str = "import { supabase } from \"@/lib/supabase\";\nconst start = new Date();\nexport const next = () => supabase.from(\"events\").select(\"start\").gte(\"start\", start);\n";
    let cases: [Case; 9] = [
        (
            "eval-echo",
            "eval 'echo ready'\nretry 3 bun run test:e2e:smoke",
            &[],
        ),
        (
            "status",
            "pytest",
            &[(
                "conftest.py",
                "# supabase start\nsubprocess.run([\"supabase\", \"status\"])\n",
            )],
        ),
        (
            "comments",
            "bunx playwright test",
            &[("supabase/functions/hello/index.ts", TEMPLATE)],
        ),
        ("app-code", "pytest", &[("src/events.ts", EVENTS)]),
        (
            "package-script",
            "bunx playwright test",
            &[
                (
                    "package.json",
                    "{\"dependencies\":{\"vite\":\"7.0.0\"},\"scripts\":{\"db\":\"sh scripts/db.sh\",\"seed\":\"node scripts/seed.mjs\"}}\n",
                ),
                ("scripts/db.sh", "#!/bin/sh\nsupabase start\n"),
                ("scripts/seed.mjs", "import \"./up.mjs\";\n"),
                ("scripts/up.mjs", "execSync(\"supabase start\");\n"),
            ],
        ),
        (
            "documents",
            "bunx playwright test",
            &[
                ("docs/README.md", "Run `supabase start` first.\n"),
                ("docs/run.sh", "supabase start\n"),
                ("NOTES.txt", "supabase start\n"),
                ("bun.lock", "{\"note\":\"supabase start\"}\n"),
            ],
        ),
        (
            "other-backend",
            "pytest",
            &[(
                "conftest.py",
                "subprocess.run(\"docker compose up -d\", shell=True)\n",
            )],
        ),
        (
            "no-test-job",
            "echo ready",
            &[("conftest.py", PYTEST_START)],
        ),
        (
            "variable",
            "make e2e",
            &[("Makefile", "e2e:\n\t$(SERVER) start\n\tplaywright test\n")],
        ),
    ];
    let mut bad = Vec::new();
    for (name, run, files) in cases {
        let project = Project::new(&format!("backend-unnamed-{name}"), &SUPABASE)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.write(WORKFLOW, &step(run))?;
        let ran = project.check()?;
        if ran.found() != [MISSING] {
            bad.push(format!("{name}: {}", ran.said));
        }
    }
    assert_eq!(bad, [""; 0]);
    Ok(())
}

#[test]
fn a_job_that_starts_only_the_database_is_told_which_start_counts() -> Tested {
    let project = Project::new("backend-db-start", &SUPABASE)?;
    project.write(WORKFLOW, &step("supabase db start\nbunx playwright test"))?;
    let ran = project.check()?;
    assert_eq!(ran.found(), [MISSING], "{}", ran.said);
    assert!(
        ran.said.contains("`supabase start`") && ran.said.contains("`supabase db start`"),
        "{}",
        ran.said
    );

    let appwrite = Project::new("backend-named-appwrite", &APPWRITE)?;
    appwrite.write("tools/Makefile", "up:\n\tdocker compose up -d\n")?;
    appwrite.write(WORKFLOW, &step("bun run test:journey"))?;
    let ran = appwrite.check()?;
    assert!(
        ran.found().is_empty() && ran.named("not judged") && ran.named("tools/Makefile"),
        "{}",
        ran.said
    );
    Ok(())
}
