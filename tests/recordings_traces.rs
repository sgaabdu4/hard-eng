mod recorded;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use recorded::{Fine, add, check, job, line_of, mend, outcome, put, settings, upload, workflow};
use ws::{Repo, git, ready};

const ROOT: &str = "npx playwright test";
const PAGE: &str = "cd page && npx playwright test";
const RESULTS: &str = "[test-results/]";
const REPORT: &str = "[page/playwright-report/]";
const BOTH: &str = "[page/playwright-report/, page/test-results/]";

/// A job, its command, its `paths`, its `exclude`, and whether the traces stay.
const JOBS: [(&str, &str, &str, &str, bool); 14] = [
    ("zips", ROOT, RESULTS, "\"**/*.zip\"", false),
    ("traces", ROOT, RESULTS, "\"**/trace.zip\"", false),
    ("below", ROOT, RESULTS, "\"test-results/**/*.zip\"", false),
    (
        "one-level",
        ROOT,
        RESULTS,
        "\"test-results/*/trace.zip\"",
        false,
    ),
    ("braces", ROOT, RESULTS, "\"**/*.{webm,zip}\"", false),
    ("report-zips", PAGE, REPORT, "\"**/*.zip\"", false),
    ("both-zips", PAGE, BOTH, "\"**/*.zip\"", false),
    // GitLab does not search below a pattern, so these match no trace.
    ("root-only", ROOT, RESULTS, "\"*.zip\"", true),
    ("top-only", ROOT, RESULTS, "\"test-results/*.zip\"", true),
    ("elsewhere", ROOT, RESULTS, "\"coverage/**/*.zip\"", true),
    ("videos", ROOT, RESULTS, "\"**/*.webm\", \"**/*.png\"", true),
    // A report names its traces by a hash.
    ("report-named", PAGE, REPORT, "\"**/trace.zip\"", true),
    (
        "other-side",
        PAGE,
        BOTH,
        "\"page/test-results/**/*.zip\"",
        true,
    ),
    ("variable", ROOT, RESULTS, "\"$LEFT_OUT/**/*.zip\"", true),
];

#[test]
fn a_gitlab_exclude_that_drops_the_traces_is_a_finding() -> Fine {
    let repo = ready("recording-traces")?;
    let kept = "  use: { trace: \"retain-on-failure\" },\n";
    put(&repo, "playwright.config.ts", &settings(kept))?;
    let html = format!("  reporter: \"html\",\n{kept}");
    put(&repo, "page/playwright.config.ts", &settings(&html))?;
    put(&repo, "page/package.json", "{\"name\":\"page\"}\n")?;
    let mut text = "variables:\n  LEFT_OUT: tmp\n\n".to_owned();
    for (name, run, paths, exclude, _) in JOBS {
        text.push_str(&format!(
            "{name}:\n  script:\n    - {run}\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths: {paths}\n    exclude: [{exclude}]\n\n"
        ));
    }
    text.push_str("untracked:\n  script:\n    - npx playwright test\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    untracked: true\n    exclude: [\"**/*.zip\"]\n");
    put(&repo, ".gitlab-ci.yml", &text)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".gitlab-ci.yml:{}", line_of(&text, job));
    let mut wanted: Vec<String> = JOBS
        .iter()
        .filter(|(.., is_kept)| !is_kept)
        .map(|(name, ..)| at(name))
        .collect();
    wanted.push(at("untracked"));
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(
        &at("zips"),
        &["artifacts.exclude **/*.zip drops the traces in test-results"],
    )?;
    said.names(&at("report-zips"), &["page/playwright-report"])?;
    assert!(
        !said.at(&at("zips"))?.contains("does not hold"),
        "{}",
        said.0
    );
    let notes = said.notes().join("\n");
    assert!(
        notes.contains("job variable: artifacts.exclude $LEFT_OUT/**/*.zip holds a variable"),
        "{}",
        said.0
    );
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{}", said.0);

    // The same jobs without the patterns that match a trace.
    for (.., exclude, is_kept) in JOBS {
        if !is_kept {
            mend(
                &repo,
                ".gitlab-ci.yml",
                &format!("exclude: [{exclude}]"),
                "exclude: []",
            )?;
        }
    }
    let said = check(&repo)?;
    assert_eq!(said.places(), Vec::<&str>::new(), "{}", said.0);
    assert_eq!(outcome(&repo)?, Some(Outcome::Success), "{}", said.0);
    let later = "\nlater:\n  extends: untracked\n  artifacts:\n    exclude: [\"**/*.zip\"]\n";
    add(&repo, ".gitlab-ci.yml", later)?;
    let said = check(&repo)?;
    assert_eq!(said.findings().len(), 1, "{}", said.0);
    Ok(())
}

/// Packages whose settings name the HTML reporter, no reporter, or only may name it.
fn reporters(repo: &ws::Repo) -> Fine {
    let all = [
        ("page", "  reporter: \"html\",\n"),
        ("list", ""),
        ("dot", "  reporter: process.env.CI ? \"dot\" : \"html\",\n"),
        (
            "maybe",
            "  reporter: process.env.SHOW ? \"html\" : \"list\",\n",
        ),
    ];
    for (name, reporter) in all {
        let body = format!("{reporter}  use: {{ trace: \"retain-on-failure\" }},\n");
        put(
            repo,
            &format!("{name}/playwright.config.ts"),
            &settings(&body),
        )?;
        let manifest = format!("{{\"name\":\"{name}\"}}\n");
        put(repo, &format!("{name}/package.json"), &manifest)?;
    }
    Ok(())
}

#[test]
fn the_test_results_or_the_html_report_alone_keep_the_traces() -> Fine {
    let repo = ready("recording-report")?;
    reporters(&repo)?;
    let step = |name: &str, run: &str, folder: &str| {
        job(
            name,
            run,
            &upload("failure()", &format!("{folder}/playwright-report")),
        )
    };
    let jobs = [
        step("named", "cd page && npx playwright test", "page"),
        step(
            "flag",
            "cd list && npx playwright test --reporter=line,html",
            "list",
        ),
        step("unset", "cd list && npx playwright test", "list"),
        step("on-ci", "cd dot && npx playwright test", "dot"),
        step("maybe", "cd maybe && npx playwright test", "maybe"),
        step(
            "replaced",
            "cd page && npx playwright test --reporter=line",
            "page",
        ),
        job("bare", "cd page && npx playwright test", ""),
        job(
            "traces",
            "cd page && npx playwright test",
            &upload("failure()", "page/test-results"),
        ),
        job(
            "traces-flag",
            "cd list && npx playwright test --reporter=html",
            &upload("failure()", "list/test-results"),
        ),
        job(
            "traces-maybe",
            "cd maybe && npx playwright test",
            &upload("failure()", "maybe/test-results"),
        ),
        job(
            "neither",
            "cd page && npx playwright test",
            &upload("failure()", "coverage"),
        ),
    ]
    .concat();
    let text = workflow(&jobs);
    put(&repo, ".github/workflows/report.yml", &text)?;
    let pipeline = "page:\n  script:\n    - cd page && npx playwright test\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths: [page/playwright-report/]\ntraces:\n  script:\n    - cd page && npx playwright test\n  artifacts:\n    when: on_failure\n    expire_in: 1 week\n    access: developer\n    paths: [page/test-results/]\n";
    put(&repo, ".gitlab-ci.yml", pipeline)?;
    let said = check(&repo)?;
    let at = |job: &str| format!(".github/workflows/report.yml:{}", line_of(&text, job));
    let bad = ["unset", "on-ci", "maybe", "replaced", "bare", "neither"];
    let mut wanted: Vec<String> = bad.iter().map(|job| at(job)).collect();
    wanted.sort_unstable();
    let mut found = said.places();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", said.0);
    said.names(&at("unset"), &["list/test-results"])?;
    said.names(&at("replaced"), &["page/test-results"])?;
    said.names(&at("bare"), &["path: page/playwright-report}"])?;
    said.names(&at("neither"), &["path: page/playwright-report}"])?;
    said.names(&at("maybe"), &["path: maybe/test-results}"])?;
    Ok(())
}

/// What stands in the folder is the base from now on.
fn landed(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "before"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

#[test]
fn a_script_that_proves_nothing_any_more_is_named() -> Fine {
    let mut repo = ready("idle-script")?;
    let manifest = |build: &str| {
        format!(
            "{{\n  \"name\": \"page\",\n  \"scripts\": {{\n    \"build\": \"{build}\"\n  }}\n}}\n"
        )
    };
    put(&repo, "page/package.json", &manifest("next build"))?;
    landed(&mut repo)?;
    for (build, wanted) in [
        ("true", Some("starts none now")),
        (
            "next build || true",
            Some("ends well when its program fails"),
        ),
        ("vite build", None),
    ] {
        put(&repo, "page/package.json", &manifest(build))?;
        let said = check(&repo)?;
        let mut lines = said.0.lines();
        let found = lines.find(|line| line.contains("script-does-nothing"));
        match wanted {
            Some(wanted) => {
                let line = found.ok_or_else(|| format!("no finding\n{}", said.0))?;
                assert!(
                    line.starts_with("page/package.json:4 ") && line.contains(wanted),
                    "{line}"
                );
            }
            None => assert_eq!(found, None, "{}", said.0),
        }
    }
    Ok(())
}
