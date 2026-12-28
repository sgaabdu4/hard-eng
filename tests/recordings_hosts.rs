mod recorded;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use recorded::{Fine, add, check, job, line_of, mend, outcome, put, settings, upload, workflow};
use ws::{git, ready};

const KEPT: &str = "  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths:\n      - test-results/\n";

#[test]
fn a_gitlab_job_keeps_the_output_for_a_short_time_and_for_few_people() -> Fine {
    let repo = ready("recording-gitlab")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let run = "  script:\n    - npx playwright test\n";
    let bad = [
        ("none", String::new(), "artifacts"),
        ("success", KEPT.replace("on_failure", "on_success"), "when"),
        (
            "forever",
            KEPT.replace("    expire_in: 1 week\n", ""),
            "expire_in",
        ),
        ("long", KEPT.replace("1 week", "30 days"), "expire_in"),
        (
            "open",
            KEPT.replace("    access: developer\n", ""),
            "access",
        ),
        ("all", KEPT.replace("developer", "all"), "access"),
        (
            "wrong",
            KEPT.replace("test-results/", "coverage/"),
            "test-results",
        ),
    ];
    let mut text = "include:\n  - local: ci/more.yml\n\n.kept:\n".to_owned();
    text.push_str(KEPT);
    text.push('\n');
    for (name, artifacts, _) in &bad {
        text.push_str(&format!("{name}:\n{run}{artifacts}\n"));
    }
    text.push_str(&format!("good:\n{run}{KEPT}\n"));
    text.push_str(&format!("extended:\n  extends: .kept\n{run}\n"));
    text.push_str(
        "stored:\n  script:\n    - echo \"$E2E_PASSWORD\"\n    - npx playwright test\n\n",
    );
    put(&repo, ".gitlab-ci.yml", &text)?;
    put(&repo, "ci/more.yml", &format!("included:\n{run}"))?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".gitlab-ci.yml:{}", line_of(&text, job));
    let mut wanted: Vec<String> = bad.iter().map(|(job, ..)| at(job)).collect();
    wanted.push("ci/more.yml:1".to_owned());
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    for (job, _, word) in &bad {
        said.names(&at(job), &[&format!("job {job}"), word])?;
    }
    said.names(
        &at("none"),
        &["when: on_failure", "expire_in: 1 week", "access: developer"],
    )?;
    let notes = said.notes().join("\n");
    let words = "job stored reads a stored variable";
    assert!(notes.contains(words), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{}", said.0);

    for (name, artifacts, _) in &bad {
        let was = format!("{name}:\n{run}{artifacts}\n");
        mend(
            &repo,
            ".gitlab-ci.yml",
            &was,
            &format!("{name}:\n{run}{KEPT}\n"),
        )?;
    }
    mend(&repo, "ci/more.yml", run, &format!("{run}{KEPT}"))?;
    let said = check(&repo)?;
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Success), "{}", said.0);
    Ok(())
}

#[test]
fn a_flutter_journey_in_ci_keeps_a_report_or_a_log() -> Fine {
    let repo = ready("recording-flutter")?;
    put(
        &repo,
        "app/integration_test/app_test.dart",
        "void main() {}\n",
    )?;
    let in_app = |name: &str, run: &str, after: &str| {
        job(name, run, after).replacen(
            "    steps:\n",
            "    defaults:\n      run:\n        working-directory: app\n    steps:\n",
            1,
        )
    };
    let jobs = [
        in_app("silent", "flutter test integration_test", ""),
        in_app("machine", "flutter test integration_test --machine", ""),
        in_app(
            "unkept",
            "fvm flutter drive --driver=test_driver/a.dart --target=integration_test/app_test.dart 2>&1 | tee drive.log",
            "",
        ),
        in_app(
            "report",
            "flutter test integration_test --file-reporter json:reports/e2e.json",
            &upload("failure()", "app/reports"),
        ),
        in_app(
            "log",
            "flutter drive --target=integration_test/app_test.dart > drive.log 2>&1",
            &upload("always()", "app/drive.log"),
        ),
        in_app("unit", "flutter test", ""),
        in_app("named", "flutter test integration_test > \"$LOG\"", ""),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/app.yml", &text)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/app.yml:{}", line_of(&text, job));
    let mut wanted = vec![at("silent"), at("machine"), at("unkept")];
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(&at("silent"), &["--file-reporter json:"])?;
    said.names(&at("unkept"), &["app/drive.log", "actions/upload-artifact"])?;
    assert!(said.notes().join("\n").contains("job named"), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{}", said.0);

    let later = job("later", "flutter test integration_test > app/later.log", "");
    add(&repo, ".github/workflows/app.yml", &later)?;
    let said = check(&repo)?;
    let text = text + &later;
    let at_later = format!(".github/workflows/app.yml:{}", line_of(&text, "later"));
    said.names(&at_later, &["app/later.log"])?;
    Ok(())
}

#[test]
fn a_gitlab_job_takes_what_it_inherits_and_what_it_refers_to() -> Fine {
    let repo = ready("recording-inherited")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let kept =
        "    when: always\n    expire_in: 3 days\n    public: false\n    paths: [test-results]\n";
    let text = format!(
        "default:\n  artifacts:\n{kept}\n.suite:\n  script:\n    - npx playwright test\n\ninherited:\n  script:\n    - npx playwright test\n\nreferred:\n  script:\n    - !reference [.suite, script]\n  artifacts:\n    when: always\n\nmerged: &merged\n  inherit:\n    default: false\n  script: npx playwright test\n\ncopied:\n  <<: *merged\n\nchild:\n  trigger:\n    include:\n      - local: ci/child.yml\n"
    );
    put(&repo, ".gitlab-ci.yml", &text)?;
    put(
        &repo,
        "ci/child.yml",
        "below:\n  script: npx playwright test\n",
    )?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".gitlab-ci.yml:{}", line_of(&text, job));
    let anchored = text.lines().position(|line| line == "merged: &merged");
    let mut wanted = vec![
        at("referred"),
        at("copied"),
        format!(".gitlab-ci.yml:{}", anchored.map_or(0, |at| at + 1)),
        "ci/child.yml:1".to_owned(),
    ];
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    Ok(())
}

/// Jobs that read only values that hold no secret.
const OPEN: [(&str, &str); 5] = [
    (
        "predefined",
        "  script:\n    - echo \"$GITLAB_USER_LOGIN $CI HOME=$HOME\"\n    - npx playwright test --shard=$CI_NODE_INDEX/${CI_NODE_TOTAL}\n",
    ),
    (
        "of-a-change",
        "  script:\n    - echo \"$CI_COMMIT_REF_SLUG $CI_MERGE_REQUEST_IID $CI_EXTERNAL_PULL_REQUEST_IID $CI_SERVER_TLS_CA_FILE $CI_REGISTRY_USER\"\n    - npx playwright test\n",
    ),
    (
        "literal",
        "  variables:\n    WORKERS: 2\n    ADDRESS: \"$SITE/app\"\n  script:\n    - npx playwright test --workers=$WORKERS --grep \"$ADDRESS\"\n",
    ),
    (
        "matrix",
        "  parallel:\n    matrix:\n      - BROWSER: [chromium, firefox]\n  script:\n    - npx playwright test --project=$BROWSER\n",
    ),
    (
        "own-path",
        "  variables:\n    PATH: \"$CI_PROJECT_DIR/bin:$PATH\"\n  script:\n    - npx playwright test\n",
    ),
];

/// Jobs that read a value that can be secret.
const CLOSED: [(&str, &str, &str); 11] = [
    (
        "stored",
        "  script:\n    - sign-in \"$E2E_PASSWORD\"\n    - npx playwright test\n",
        "E2E_PASSWORD",
    ),
    (
        "job-token",
        "  script:\n    - echo $CI_JOB_TOKEN\n    - npx playwright test\n",
        "CI_JOB_TOKEN",
    ),
    (
        "own-prefix",
        "  script:\n    - sign-in \"$CI_SIGN_IN\"\n    - npx playwright test\n",
        "CI_SIGN_IN",
    ),
    (
        "own-host-prefix",
        "  script:\n    - sign-in \"$GITLAB_ADMIN_PAT\"\n    - npx playwright test\n",
        "GITLAB_ADMIN_PAT",
    ),
    (
        "agent",
        "  script:\n    - cat $KUBECONFIG\n    - npx playwright test\n",
        "KUBECONFIG",
    ),
    (
        "tls-key",
        "  script:\n    - cat $CI_SERVER_TLS_KEY_FILE\n    - npx playwright test\n",
        "CI_SERVER_TLS_KEY_FILE",
    ),
    (
        "hook",
        "  script:\n    - echo \"$TRIGGER_PAYLOAD\"\n    - npx playwright test\n",
        "TRIGGER_PAYLOAD",
    ),
    (
        "clone",
        "  script:\n    - git ls-remote $CI_REPOSITORY_URL\n    - npx playwright test\n",
        "CI_REPOSITORY_URL",
    ),
    (
        "pointed",
        "  variables:\n    LOGIN: \"$CI_DEPLOY_PASSWORD\"\n  script:\n    - npx playwright test --grep $LOGIN\n",
        "LOGIN",
    ),
    (
        "passed",
        "  variables:\n    SIGN_IN: \"user:${E2E_PASSWORD}\"\n  script:\n    - npx playwright test\n",
        "E2E_PASSWORD",
    ),
    (
        "asked",
        "  variables:\n    TARGET:\n      description: where to run\n  script:\n    - npx playwright test --grep \"$TARGET\"\n",
        "TARGET",
    ),
];

#[test]
fn a_gitlab_job_is_left_out_only_for_a_value_that_can_be_secret() -> Fine {
    let repo = ready("recording-values")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let mut text =
        "variables:\n  SITE: \"https://example.com\"\n\nchild:\n  trigger:\n    include: [{ local: ci/child.yml }]\n\n".to_owned();
    for (name, body) in OPEN {
        text.push_str(&format!("{name}:\n{body}\n"));
    }
    for (name, body, _) in CLOSED {
        text.push_str(&format!("{name}:\n{body}\n"));
    }
    put(&repo, ".gitlab-ci.yml", &text)?;
    put(
        &repo,
        "ci/child.yml",
        "default:\n  before_script:\n    - sign-in \"$SHARED_SECRET\"\n\nsigned:\n  script: npx playwright test\n",
    )?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".gitlab-ci.yml:{}", line_of(&text, job));
    let mut wanted: Vec<String> = OPEN.iter().map(|(job, _)| at(job)).collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    let notes = said.notes().join("\n");
    for (job, _, name) in CLOSED {
        let words = format!("job {job} reads a stored variable (${name})");
        assert!(notes.contains(&words), "{words}\n{}", said.0);
    }
    assert!(
        notes.contains("job signed reads a stored variable ($SHARED_SECRET)"),
        "{}",
        said.0
    );

    for (name, body) in OPEN {
        let was = format!("{name}:\n{body}\n");
        mend(
            &repo,
            ".gitlab-ci.yml",
            &was,
            &format!("{name}:\n{body}{KEPT}\n"),
        )?;
    }
    let said = check(&repo)?;
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    // What this rule asks for, the other upload rule does not forbid.
    assert_eq!(uploads_refused(&said), Vec::<&str>::new(), "{}", said.0);

    // A stored value and a name of the project itself, which only looks predefined.
    for (name, body, _) in &CLOSED[..2] {
        let was = format!("{name}:\n{body}\n");
        mend(
            &repo,
            ".gitlab-ci.yml",
            &was,
            &format!("{name}:\n{body}{KEPT}\n"),
        )?;
    }
    let said = check(&repo)?;
    let text = std::fs::read_to_string(repo.root.join(".gitlab-ci.yml"))?;
    let kept_secrets: Vec<String> = CLOSED[..2]
        .iter()
        .map(|(name, ..)| format!(".gitlab-ci.yml:{}", line_of(&text, name)))
        .collect();
    assert_eq!(uploads_refused(&said), kept_secrets, "{}", said.0);
    Ok(())
}

fn uploads_refused(said: &recorded::Said) -> Vec<&str> {
    let lines = said.0.lines();
    lines
        .filter_map(|line| line.split_once(" workflow-secret-upload: "))
        .map(|(place, _)| place)
        .collect()
}

#[test]
fn a_github_job_with_a_secret_passes_both_upload_rules_with_a_named_report() -> Fine {
    let mut repo = ready("recording-both-rules")?;
    let file = ".github/workflows/e2e.yml";
    put(&repo, file, &workflow(&job("signed", "npm test", "")))?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "jobs"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let run = "|\n          npx playwright test\n          flutter test integration_test --file-reporter json:report.json\n        env:\n          PASSWORD: ${{ secrets.E2E_PASSWORD }}";
    let text = workflow(&job("signed", run, &upload("failure()", "test-results")));
    put(&repo, file, &text)?;
    let said = check(&repo)?;
    let at = format!("{file}:{}", line_of(&text, "signed"));
    said.names(&at, &["job signed", "report.json"])?;
    assert!(said.0.contains("workflow-secret-upload:"), "{}", said.0);

    // The named report file in the place of the browser output passes both.
    mend(&repo, file, "path: test-results", "path: report.json")?;
    let said = check(&repo)?;
    let notes = said.notes().join("\n");
    assert!(
        notes.contains("job signed reads a stored secret"),
        "{}",
        said.0
    );
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    assert!(!said.0.contains("workflow-secret-upload:"), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Success), "{}", said.0);
    Ok(())
}

/// The lines of `.gitlab-ci.yml` where rule workflow-secret-upload stops an upload, in any order.
fn refused(said: &recorded::Said) -> Vec<&str> {
    let mut found = uploads_refused(said);
    found.retain(|place| place.starts_with(".gitlab-ci.yml:"));
    found.sort_unstable();
    found
}

fn lines_of(text: &str, jobs: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = jobs
        .iter()
        .map(|job| format!(".gitlab-ci.yml:{}", line_of(text, job)))
        .collect();
    found.sort_unstable();
    found
}

const RUN: &str = "  script:\n    - echo $CI_JOB_ID\n    - npx playwright test\n";

/// A job that holds a secret, its keys and script, and why its output can hold one.
const HELD: [(&str, &str, &str, &str); 13] = [
    (
        "vault",
        "  secrets:\n    DB: { vault: a/b/c@d }\n",
        "",
        "has secrets",
    ),
    (
        "token",
        "  id_tokens:\n    T: { aud: \"https://a.b\" }\n",
        "",
        "has id_tokens",
    ),
    (
        "rule-value",
        "  variables: { A: \"x\" }\n  rules:\n    - if: $CI_COMMIT_BRANCH\n      variables: { A: $MY_TOKEN }\n",
        "    - A=$A npx playwright test\n",
        "reads a stored variable ($A)",
    ),
    (
        "rule-only",
        "  rules:\n    - if: $CI_COMMIT_BRANCH\n      variables: { TARGET: prod }\n    - when: on_success\n",
        "    - npx playwright test --grep $TARGET\n",
        "reads a stored variable ($TARGET)",
    ),
    (
        "hook",
        "  hooks:\n    pre_get_sources_script: [echo $MY_TOKEN]\n",
        "",
        "reads a stored variable ($MY_TOKEN)",
    ),
    (
        "service",
        "  services:\n    - name: db\n      variables: { P: $MY_TOKEN }\n",
        "",
        "reads a stored variable ($MY_TOKEN)",
    ),
    (
        "printed",
        "",
        "    - printenv > test-results/env\n",
        "prints the environment (printenv)",
    ),
    (
        "one-printed",
        "",
        "    - printenv MY_TOKEN > test-results/one\n",
        "reads a stored variable ($MY_TOKEN)",
    ),
    (
        "env-piped",
        "",
        "    - env | sort > test-results/env\n",
        "prints the environment (env)",
    ),
    (
        "exported",
        "",
        "    - export -p > test-results/env\n",
        "prints the environment (export)",
    ),
    (
        "all-set",
        "",
        "    - set > test-results/env\n",
        "prints the environment (set)",
    ),
    (
        "in-a-file",
        "",
        "    - bash scripts/dump.sh\n",
        "prints the environment (declare)",
    ),
    (
        "from-proc",
        "",
        "    - cat /proc/self/environ > test-results/env\n",
        "prints the environment (/proc/self/environ)",
    ),
];

/// The same keys and commands with no secret in them.
const PLAIN: [(&str, &str, &str); 5] = [
    (
        "literal-rule",
        "  variables: { A: \"x\" }\n  rules:\n    - if: $CI_COMMIT_BRANCH\n      variables: { A: \"y\" }\n",
        "    - A=$A npx playwright test\n",
    ),
    (
        "literal-service",
        "  hooks:\n    pre_get_sources_script: [echo $CI_JOB_ID]\n  services:\n    - name: db\n      variables: { P: \"x\" }\n",
        "",
    ),
    ("shell-options", "", "    - set -euo pipefail\n"),
    (
        "one-command",
        "",
        "    - env FOO=1 npx playwright test\n    - export B=1\n    - printenv HOME\n",
    ),
    ("declared", "", "    - declare -a LIST=(a b)\n"),
];

fn gitlab_job(name: &str, keys: &str, script: &str) -> String {
    format!("{name}:\n{keys}{RUN}{script}{KEPT}\n")
}

#[test]
fn an_upload_stays_refused_below_a_job_that_is_open_elsewhere_or_read_in_part() -> Fine {
    let repo = ready("recording-open-lines")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let run = "  script:\n    - echo $CI_JOB_ID\n    - npx playwright test\n";
    // `signed` and `open` stand on the same line of their files.
    put(
        &repo,
        "ci/more.yml",
        &format!("# one\n# two\nopen:\n{run}{KEPT}"),
    )?;
    let text = format!(
        "include: ci/more.yml\n\nsigned:\n  script:\n    - echo $MY_TOKEN\n    - npx playwright test\n{KEPT}\nhalf:\n  extends: .away\n{run}{KEPT}\nplain:\n{run}{KEPT}"
    );
    put(&repo, ".gitlab-ci.yml", &text)?;
    assert_eq!(line_of(&text, "signed"), 3);
    let said = check(&repo)?;
    assert_eq!(
        refused(&said),
        lines_of(&text, &["signed", "half"]),
        "{}",
        said.0
    );
    Ok(())
}

#[test]
fn a_job_that_takes_no_global_variables_reads_the_name_from_outside() -> Fine {
    let repo = ready("recording-no-globals")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let jobs = [
        ("takes", ""),
        ("named", "  inherit:\n    variables: [SITE]\n"),
        ("none", "  inherit:\n    variables: false\n"),
        ("other", "  inherit:\n    variables: [OTHER]\n"),
    ];
    let mut text = "variables:\n  SITE: \"https://example.com\"\n\n".to_owned();
    for (name, keys) in jobs {
        text.push_str(&format!(
            "{name}:\n{keys}  script:\n    - npx playwright test --grep \"$SITE\"\n{KEPT}\n"
        ));
    }
    put(&repo, ".gitlab-ci.yml", &text)?;
    let said = check(&repo)?;
    assert_eq!(
        refused(&said),
        lines_of(&text, &["none", "other"]),
        "{}",
        said.0
    );
    Ok(())
}

#[test]
fn a_gitlab_job_that_can_hold_a_secret_keeps_the_upload_refused() -> Fine {
    let repo = ready("recording-secret-jobs")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    put(
        &repo,
        "scripts/dump.sh",
        "#!/bin/sh\ndeclare -px > test-results/env\n",
    )?;
    let mut text = String::new();
    for (name, keys, script, _) in HELD {
        text.push_str(&gitlab_job(name, keys, script));
    }
    for (name, keys, script) in PLAIN {
        text.push_str(&gitlab_job(name, keys, script));
    }
    put(&repo, ".gitlab-ci.yml", &text)?;
    let said = check(&repo)?;
    let closed: Vec<&str> = HELD.iter().map(|job| job.0).collect();
    assert_eq!(refused(&said), lines_of(&text, &closed), "{}", said.0);
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    let notes = said.notes().join("\n");
    for (name, _, _, why) in HELD {
        let words = format!("job {name} {why}");
        assert!(notes.contains(&words), "{words}\n{}", said.0);
    }
    for (name, ..) in PLAIN {
        assert!(!notes.contains(&format!("job {name} ")), "{}", said.0);
    }
    Ok(())
}

#[test]
fn what_the_pipeline_or_the_default_gives_each_job_closes_it_too() -> Fine {
    let repo = ready("recording-secret-shared")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let shared = [
        (
            "workflow:\n  rules:\n    - variables: { A: $MY_TOKEN }\nvariables: { A: \"x\" }\n",
            "    - echo $A\n",
            true,
        ),
        (
            "workflow:\n  rules:\n    - variables: { A: \"y\" }\nvariables: { A: \"x\" }\n",
            "    - echo $A\n",
            false,
        ),
        (
            "default:\n  id_tokens:\n    T: { aud: \"https://a.b\" }\n",
            "",
            true,
        ),
        (
            "default:\n  hooks:\n    pre_get_sources_script: [echo $MY_TOKEN]\n",
            "",
            true,
        ),
        (
            "services:\n  - name: db\n    variables: { P: $MY_TOKEN }\n",
            "",
            true,
        ),
        ("default:\n  image: \"$CI_REGISTRY_IMAGE/e2e\"\n", "", false),
    ];
    for (top, script, is_closed) in shared {
        let text = format!("{top}\n{}", gitlab_job("e2e", "", script));
        put(&repo, ".gitlab-ci.yml", &text)?;
        let said = check(&repo)?;
        let wanted = if is_closed {
            lines_of(&text, &["e2e"])
        } else {
            Vec::new()
        };
        assert_eq!(refused(&said), wanted, "{top}\n{}", said.0);
    }
    Ok(())
}

/// Each form of an include that names no file of this repository.
const AWAY: [&str; 4] = [
    "include:\n  - project: group/shared\n    file: e2e.yml\n",
    "include:\n  - remote: https://example.com/e2e.yml\n",
    "include:\n  - template: Jobs/SAST.gitlab-ci.yml\n",
    "include: ci/absent.yml\n",
];

#[test]
fn an_include_that_cannot_be_read_leaves_the_recording_not_judged_and_the_upload_refused() -> Fine {
    let repo = ready("recording-include-away")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    put(&repo, "ci/more.yml", "variables:\n  A: \"x\"\n")?;
    let jobs = format!("\nbare:\n{RUN}\nkept:\n{RUN}{KEPT}");
    let read = "include: ci/more.yml\n";
    for include in AWAY {
        let text = format!("{include}{jobs}");
        put(&repo, ".gitlab-ci.yml", &text)?;
        let said = check(&repo)?;
        assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
        assert_eq!(refused(&said), lines_of(&text, &["kept"]), "{}", said.0);
        let notes = said.notes().join("\n");
        assert!(notes.contains("includes a file"), "{}", said.0);
        for job in ["bare", "kept"] {
            let words = format!(
                ".gitlab-ci.yml job {job}: an included file of the pipeline cannot be read here and can change this job, so its recording is not judged"
            );
            assert!(notes.contains(&words), "{words}\n{}", said.0);
        }

        let text = format!("{read}{jobs}");
        put(&repo, ".gitlab-ci.yml", &text)?;
        let said = check(&repo)?;
        let at = format!(".gitlab-ci.yml:{}", line_of(&text, "bare"));
        assert_eq!(said.places(), [at], "{}", said.0);
        assert_eq!(refused(&said), Vec::<&str>::new(), "{}", said.0);
    }
    Ok(())
}

#[test]
fn a_child_pipeline_from_a_file_that_cannot_be_read_is_named() -> Fine {
    let repo = ready("recording-child-away")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let child = |include: &str| format!("child:\n  trigger:\n    include:\n      - {include}\n");
    let words = ".gitlab-ci.yml job child starts a child pipeline from a file that cannot be read here, so the jobs of that file are not judged";
    put(
        &repo,
        ".gitlab-ci.yml",
        &child("{ project: group/shared, file: e2e.yml }"),
    )?;
    let said = check(&repo)?;
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    assert!(said.notes().join("\n").contains(words), "{}", said.0);

    put(
        &repo,
        "ci/child.yml",
        "below:\n  script: npx playwright test\n",
    )?;
    put(&repo, ".gitlab-ci.yml", &child("local: ci/child.yml"))?;
    let said = check(&repo)?;
    assert_eq!(said.places(), ["ci/child.yml:1"], "{}", said.0);
    assert!(!said.notes().join("\n").contains(words), "{}", said.0);
    Ok(())
}

#[test]
fn a_variable_that_is_not_expanded_hands_its_job_no_secret() -> Fine {
    let repo = ready("recording-unexpanded")?;
    put(
        &repo,
        "playwright.config.ts",
        &settings("  use: { trace: \"retain-on-failure\" },\n"),
    )?;
    let script = "    - echo \"$NOTE\"\n";
    let plain = "  variables:\n    NOTE: { value: \"$MY_TOKEN\", expand: false }\n";
    let held = "  variables:\n    NOTE: { value: \"$MY_TOKEN\" }\n";
    let text = [
        gitlab_job("as-text", plain, script),
        gitlab_job("expanded", held, script),
    ]
    .concat();
    put(&repo, ".gitlab-ci.yml", &text)?;
    let said = check(&repo)?;
    assert_eq!(refused(&said), lines_of(&text, &["expanded"]), "{}", said.0);
    Ok(())
}
