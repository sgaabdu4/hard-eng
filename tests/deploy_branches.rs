use hard_eng::deploy_start::{self, Judged, MIXED, Project};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

const WORKFLOW: &str = ".github/workflows/deploy.yml";
const PIPELINE: &str = ".gitlab-ci.yml";
const ANY: &str = "a push to any branch";
const REQUEST: &str = "a pull request";
const MAYBE_REQUEST: &str = "? a pull request";
const DEVELOP: &str = "a push to `develop`";
const PASSES: &[&str] = &[];

fn judged_in(files: &[(&str, &str)], base_branch: Option<&str>) -> Judged {
    let texts: BTreeMap<String, String> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect();
    let mut judged = deploy_start::judge(&Project {
        texts: &texts,
        base_branch,
    });
    // tests/deploy_together.rs holds this rule.
    judged.refused.retain(|it| it.rule != MIXED);
    judged.unknown.retain(|it| it.rule != MIXED);
    judged
}

fn ways(judged: &Judged) -> Vec<String> {
    assert!(judged.unread.is_empty(), "{:?}", judged.unread);
    let refused = judged.refused.iter().map(|found| found.by.clone());
    let unknown = judged.unknown.iter().map(|found| format!("? {}", found.by));
    let mut all: Vec<String> = refused.chain(unknown).collect();
    all.sort_unstable();
    all
}

type Row = (&'static str, &'static str, &'static [&'static str]);

/// Triggers and the fields of a job, each with the base branch `main`.
fn assert_workflows(rows: &[Row]) {
    for (triggers, job, wanted) in rows {
        let text = format!("on: {triggers}\njobs:\n  ship:\n{job}");
        let judged = judged_in(&[(WORKFLOW, &text)], Some("main"));
        assert_eq!(ways(&judged), *wanted, "{text}");
    }
}

/// The head of a pipeline and the fields of a job, each with the base branch `main`.
fn assert_pipelines(rows: &[Row]) {
    for (head, job, wanted) in rows {
        let text = format!("{head}ship:\n  script: ./deploy.sh\n{job}");
        let judged = judged_in(&[(PIPELINE, &text)], Some("main"));
        assert_eq!(ways(&judged), *wanted, "{text}");
    }
}

const PRODUCTION: &str = "    environment: production\n";

#[test]
fn a_filter_of_any_form_starts_a_run() {
    assert_workflows(&[
        (
            "{push: {branches: ['release/v[0-9]+']}}",
            PRODUCTION,
            &["a push to `release/v1`"],
        ),
        (
            "{push: {branches: ['[0-9]+.x']}}",
            PRODUCTION,
            &["a push to `1.x`"],
        ),
        (
            "{push: {branches: ['2.x']}}",
            PRODUCTION,
            &["a push to `2.x`"],
        ),
        (
            "{push: {branches: ['_wip', 'a@b']}}",
            PRODUCTION,
            &["a push to `_wip`", "a push to `a@b`"],
        ),
        (
            "{push: {branches: ['hotfix/#*']}}",
            PRODUCTION,
            &["a push to `hotfix/#`"],
        ),
        (
            "{push: {branches: [closed]}}",
            PRODUCTION,
            &["a push to `closed`"],
        ),
        (
            "{push: {branches: ['v[']}}",
            PRODUCTION,
            &["? a push to any branch"],
        ),
        (
            "{push: {branches: ['release/*', '!release/x']}}",
            PRODUCTION,
            &["? a push to `release/*`"],
        ),
        (
            "{pull_request: {branches: ['2.x']}}",
            PRODUCTION,
            &[REQUEST],
        ),
        (
            "{pull_request: {branches: ['release/v[0-9]+']}}",
            PRODUCTION,
            &[REQUEST],
        ),
        (
            "{pull_request: {branches: [1.10]}}",
            PRODUCTION,
            &[MAYBE_REQUEST],
        ),
        (
            "{pull_request: {branches: [1.10], types: [closed]}}",
            PRODUCTION,
            &["? a closed pull request", "? a merge into `1.1`"],
        ),
        (
            "{merge_group: {branches: ['[0-9]+.x']}}",
            PRODUCTION,
            &["a merge queue"],
        ),
        (
            "{push: {branches: ['*']}}",
            "    if: github.ref_name == 'a/b'\n    environment: production\n",
            PASSES,
        ),
        (
            "{push: {branches-ignore: ['**']}}",
            PRODUCTION,
            &["? a push to any branch"],
        ),
        (
            "{workflow_run: {workflows: [Check], branches: [1.10]}}",
            PRODUCTION,
            &["? the event `workflow_run`"],
        ),
    ]);
}

#[test]
fn a_branch_that_a_condition_names_in_any_form_is_tried() {
    let rows: [(&str, &[&str]); 12] = [
        (
            "contains(fromJSON('[\"main\",\"hotfix\"]'), github.ref_name)",
            &["a push to `hotfix`"],
        ),
        (
            "contains(fromJSON('[\"refs/heads/main\", \"refs/heads/develop\"]'), github.ref)",
            &[DEVELOP],
        ),
        ("contains(github.ref, 'main')", &["a push to `x-main-x`"]),
        (
            "contains(github.ref_name, 'release')",
            &["a push to `x-release-x`"],
        ),
        (
            "startsWith(github.ref, 'refs/heads/release')",
            &["a push to `release-x`"],
        ),
        (
            "startsWith(github.ref, 'REFS/heads/RELEASE/')",
            &["a push to `RELEASE/x`"],
        ),
        ("endsWith(github.ref, '/hotfix')", &["a push to `x/hotfix`"]),
        ("contains(github.ref, 'HOT-FIX')", &["a push to `HOT-FIX`"]),
        (
            "startsWith(github.ref_name, 'team/') && endsWith(github.ref_name, '-live')",
            &["a push to `team/--live`"],
        ),
        ("github.ref_name == 'DEVELOP'", &["a push to `DEVELOP`"]),
        (
            "startsWith(github.ref, format('refs/heads/{0}', 'hotfix'))",
            &["a push to `hotfix`"],
        ),
        ("startsWith(github.ref, 'refs/tags/v')", PASSES),
    ];
    for (condition, wanted) in rows {
        let text = format!("on: push\njobs:\n  ship:\n    if: {condition:?}\n{PRODUCTION}");
        let judged = judged_in(&[(WORKFLOW, &text)], Some("main"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
    let chosen = "${{ github.ref_name == 'develop' && 'production' || 'staging' }}";
    let called = "on: {workflow_call: {inputs: {target: {type: string}}}}\njobs: {ship: {environment: \"${{ inputs.target }}\"}}\n";
    let caller = format!(
        "on: push\njobs:\n  go:\n    uses: ./{WORKFLOW}\n    with: {{target: \"{chosen}\"}}\n"
    );
    let judged = judged_in(
        &[(WORKFLOW, called), (".github/workflows/ci.yml", &caller)],
        Some("main"),
    );
    assert_eq!(ways(&judged), [DEVELOP]);
    let matrix = format!(
        "on: push\njobs:\n  ship:\n    strategy: {{matrix: {{target: [\"{chosen}\"]}}}}\n    environment: ${{{{ matrix.target }}}}\n"
    );
    assert_eq!(
        ways(&judged_in(&[(WORKFLOW, &matrix)], Some("main"))),
        [DEVELOP]
    );
}

#[test]
fn a_name_that_is_known_in_part_is_not_a_quiet_pass() {
    let many = (0..200)
        .map(|at| format!("t{at}"))
        .collect::<Vec<_>>()
        .join(", ");
    let rows: [(&str, &[&str]); 13] = [
        ("web-${{ vars.TARGET }}", &[MAYBE_REQUEST]),
        ("web-${{ needs.a.outputs.env }}", &[MAYBE_REQUEST]),
        ("production-${{ vars.REGION }}", &[REQUEST]),
        ("pr-${{ github.event.number }}", PASSES),
        ("preview/${{ github.head_ref }}", PASSES),
        ("${{ format('pr-{0}', github.event.number) }}", PASSES),
        (
            "${{ format('{{web}}-{0}', vars.TARGET) }}",
            &[MAYBE_REQUEST],
        ),
        ("${{ matrix.e }}-${{ matrix.t }}", &[REQUEST]),
        ("x-${{ matrix.t }}", &[MAYBE_REQUEST]),
        ("production-plan", PASSES),
        ("production-like-staging", PASSES),
        ("production/non-eu", &[REQUEST]),
        ("{name: production, deployment: false}", &[REQUEST]),
    ];
    for (environment, wanted) in rows {
        let text = format!(
            "on: pull_request\njobs:\n  ship:\n    strategy: {{matrix: {{e: [qa, production], t: [{many}]}}}}\n    environment: {environment}\n"
        );
        let judged = judged_in(&[(WORKFLOW, &text)], Some("main"));
        assert_eq!(ways(&judged), wanted, "{environment}");
    }
}

#[test]
fn each_end_of_a_needed_job_and_each_foreign_event_counts() {
    let chain = |condition: &str, test: &str| {
        let text = format!(
            "on: pull_request\njobs:\n  first: {{runs-on: x}}\n  test: {test}\n  ship:\n    needs: test\n    if: {condition}\n{PRODUCTION}"
        );
        ways(&judged_in(&[(WORKFLOW, &text)], Some("main")))
    };
    let skipped = "always() && needs.test.result == 'skipped'";
    let title = "{if: \"!contains(github.event.pull_request.title, 'x')\"}";
    assert_eq!(chain(skipped, title), [REQUEST]);
    assert_eq!(chain(skipped, "{needs: first}"), [REQUEST]);
    assert_eq!(chain(skipped, "{runs-on: x}"), PASSES);
    assert_eq!(
        chain(
            "always() && needs.test.result == 'cancelled'",
            "{runs-on: x}"
        ),
        [REQUEST]
    );
    assert_workflows(&[
        (
            "deployment_status",
            PRODUCTION,
            &["? the event `deployment_status`"],
        ),
        ("deployment", PRODUCTION, &["? the event `deployment`"]),
        (
            "repository_dispatch",
            PRODUCTION,
            &["? the event `repository_dispatch`"],
        ),
        (
            "{push: {branches: [main]}, pull_request: {}}",
            "    if: github.event.pull_request != null\n    environment: production\n",
            &[REQUEST],
        ),
        (
            "{push: {branches: [main]}, pull_request: {}}",
            "    if: github.event.pull_request == null\n    environment: production\n",
            PASSES,
        ),
        (
            "pull_request_target",
            "    if: github.ref == 'refs/heads/main'\n    environment: production\n",
            &[REQUEST],
        ),
        (
            "push",
            "    if: github.ref_name == 'it''s' || '1' == 1 && github.ref_name == 'a}}b'\n    environment: production\n",
            &["a push to `a}}b`", "a push to `it's`"],
        ),
        (
            "push",
            "    if: github.ref_name == 'main' 'x'\n    environment: production\n",
            &["? a push to any branch"],
        ),
    ]);
}

#[test]
fn a_gitlab_job_with_no_limit_runs_on_requests_when_the_pipeline_has_rules() {
    let head = "workflow:\n  rules:\n    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"\n    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH\n";
    let production = "  environment: production\n";
    assert_pipelines(&[
        (head, production, &[REQUEST]),
        (
            head,
            "  environment: production\n  except: [tags]\n",
            &[REQUEST],
        ),
        (
            head,
            "  environment: production\n  only: {changes: [src/**]}\n",
            PASSES,
        ),
        (
            "",
            "  environment: production\n  only: {variables: [$CI_COMMIT_REF_NAME == \"main\"]}\n",
            PASSES,
        ),
        (
            "",
            "  environment: production\n  only: {variables: [$CI_COMMIT_REF_NAME == \"develop\"]}\n",
            &[DEVELOP],
        ),
    ]);
    let pages = "pages: {script: x, environment: production, rules: [{if: $CI_COMMIT_BRANCH}]}\n1: {script: x, environment: production, only: [develop]}\n";
    assert_eq!(ways(&judged_in(&[(PIPELINE, pages)], None)), [DEVELOP, ANY]);
}

#[test]
fn a_gitlab_condition_of_any_form_is_tried() {
    let rows: [(&str, &[&str]); 17] = [
        ("$CI_COMMIT_BRANCH =~ /^(main|develop)$/", &[DEVELOP]),
        (
            "$CI_COMMIT_BRANCH =~ /^(main|develop|hotfix\\/.*)$/",
            &[DEVELOP, "a push to `hotfix/x`"],
        ),
        ("$CI_COMMIT_BRANCH =~ /^main$|^develop$/", &[DEVELOP]),
        ("$CI_COMMIT_BRANCH =~ /^develop$/i", &[DEVELOP]),
        ("$CI_COMMIT_BRANCH =~ /develop/", &[DEVELOP]),
        (
            "$CI_COMMIT_BRANCH =~ /^release-\\d+\\.\\d+$/",
            &["a push to `release-1.1`"],
        ),
        ("$CI_COMMIT_BRANCH =~ $PATTERN", &["a push to `hotfix/x`"]),
        ("$CI_COMMIT_BRANCH == $NAMED", &["a push to `stable`"]),
        ("$CI_COMMIT_BRANCH =~ /^(?=x)y/", &["? a push to `^(?=x)y`"]),
        (
            "$CI_MERGE_REQUEST_TARGET_BRANCH_NAME =~ /^(develop|staging)$/",
            &[REQUEST],
        ),
        ("$CI_COMMIT_REF_NAME == \"main\"", PASSES),
        ("$CI_COMMIT_REF_NAME == $CI_DEFAULT_BRANCH", PASSES),
        ("$CI_COMMIT_REF_NAME =~ /^main$/", PASSES),
        ("$CI_COMMIT_REF_NAME == \"develop\"", &[REQUEST, DEVELOP]),
        ("$CI_COMMIT_TAG != \"\"", &[REQUEST, ANY]),
        ("$CI_COMMIT_TAG == \"\"", PASSES),
        ("$SKIP == null", PASSES),
    ];
    let head = "variables: {NAMED: stable, PATTERN: '/^hotfix\\//', SKIP: \"0\"}\n";
    for (condition, wanted) in rows {
        let text =
            format!("{head}ship:\n  environment: production\n  rules:\n    - if: '{condition}'\n");
        let mut found = ways(&judged_in(&[(PIPELINE, &text)], Some("main")));
        found.sort();
        let mut wanted = wanted.to_vec();
        wanted.sort_unstable();
        assert_eq!(found, wanted, "{text}");
    }
    assert_pipelines(&[
        (
            "",
            "  environment: production\n  only: ['/^release-\\d+$/']\n",
            &["a push to `release-1`"],
        ),
        (
            "",
            "  environment: production\n  only: ['/^develop$/i']\n",
            &[DEVELOP],
        ),
        (
            "",
            "  environment: production\n  only: [develop@group/project]\n",
            &[DEVELOP],
        ),
        (
            "",
            "  environment: production\n  only: ['/^develop$/@group/project']\n",
            &[DEVELOP],
        ),
    ]);
}

#[test]
fn each_limit_of_a_gitlab_job_counts() {
    let production = "  environment: production\n";
    let rows: [(&str, &str, &[&str]); 9] = [
        (
            "",
            "  only: {refs: [develop], changes: [src/**]}\n",
            &[DEVELOP],
        ),
        (
            "",
            "  only: {refs: [develop], kubernetes: active}\n",
            &["? a push to `develop`"],
        ),
        (
            "",
            "  only: {refs: [develop], variables: [$CI_COMMIT_TAG]}\n",
            PASSES,
        ),
        (
            "",
            "  rules: [{if: '$CI_COMMIT_REF_PROTECTED == \"true\" && $CI_COMMIT_BRANCH'}]\n",
            &["? a push to any branch"],
        ),
        (
            "",
            "  rules: [{exists: [a], if: $CI_COMMIT_BRANCH, when: never}, {if: $CI_COMMIT_BRANCH == \"develop\"}]\n",
            &[DEVELOP],
        ),
        (
            ".base: {only: {refs: [develop]}}\n",
            "  extends: .base\n  only: {changes: [src/**]}\n",
            &[DEVELOP],
        ),
        (
            ".hidden: {environment: production}\n",
            "  only: [main]\n",
            PASSES,
        ),
        (
            "variables: {A: $B}\n",
            "  rules: [{if: $A == \"x\" && $CI_COMMIT_BRANCH}]\n",
            &["? a push to any branch"],
        ),
        (
            "",
            "  variables: {GO: 'yes'}\n  rules: [{if: $GO == \"yes\" && $CI_COMMIT_BRANCH == \"develop\"}]\n",
            &[DEVELOP],
        ),
    ];
    for (head, job, wanted) in rows {
        let text = format!("{head}ship:\n{production}{job}");
        assert_eq!(
            ways(&judged_in(&[(PIPELINE, &text)], Some("main"))),
            wanted,
            "{text}"
        );
    }
}

#[test]
fn a_gitlab_environment_is_followed_to_its_place() {
    assert_pipelines(&[
        (
            "",
            "  only: [develop]\n  environment: web/$DEPLOY_ENV\n",
            &["? a push to `develop`"],
        ),
        (
            "variables: {A: production, B: $A}\n",
            "  only: [develop]\n  environment: eu/$B\n",
            &[DEVELOP],
        ),
        (
            "",
            "  only: [develop]\n  parallel: {matrix: [{TARGET: [staging, production]}]}\n  environment: web/$TARGET\n",
            &[DEVELOP],
        ),
        (
            "",
            "  only: [develop]\n  parallel: {matrix: [{TARGET: [staging, qa]}]}\n  environment: $TARGET\n",
            PASSES,
        ),
        (
            ".b: {environment: {name: production}}\n",
            "  only: [develop]\n  environment: !reference [.b, environment]\n",
            &[DEVELOP],
        ),
        (
            ".b: {environment: {name: production}}\n",
            "  only: [develop]\n  environment: {name: !reference [.b, environment, name]}\n",
            &[DEVELOP],
        ),
        (
            "",
            "  only: [develop]\n  environment: !reference [.b, environment]\n",
            &["? a push to `develop`"],
        ),
        (
            "variables: {TARGET: staging}\n",
            "  only: [develop]\n  inherit: {variables: false}\n  environment: $TARGET\n",
            &["? a push to `develop`"],
        ),
        (
            "variables: {TARGET: staging}\n",
            "  only: [develop]\n  variables: {TARGET: production}\n  environment: $TARGET\n",
            &[DEVELOP],
        ),
    ]);
    let needs = "build: {script: x, only: [main]}\nother: {script: x}\nship:\n  environment: production\n  needs: [build]\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n      needs: [other]\n";
    assert_eq!(ways(&judged_in(&[(PIPELINE, needs)], None)), [DEVELOP]);
    let kept = needs.replace("      needs: [other]\n", "");
    assert_eq!(ways(&judged_in(&[(PIPELINE, &kept)], None)), PASSES);
    let far = ".n: {needs: [build]}\n".to_owned()
        + &kept.replace("needs: [build]", "needs: !reference [.n, needs]");
    assert_eq!(ways(&judged_in(&[(PIPELINE, &far)], None)), PASSES);
}

#[test]
fn what_a_gitlab_pipeline_takes_in_from_elsewhere_is_named() {
    let ask = |include: &str, job: &str, files: &[(&str, &str)]| {
        let text = format!("include: {include}\nship: {job}\n");
        let mut all = files.to_vec();
        all.push((PIPELINE, &text));
        let judged = judged_in(&all, Some("main"));
        let apart: Vec<String> = judged.apart.values().flatten().cloned().collect();
        (ways(&judged), apart)
    };
    let job = "{script: x, environment: production}";
    let unknown = ["? a pull request", "? a push to any branch"];
    let (found, apart) = ask("{project: group/ci, file: a.yml}", job, &[]);
    assert_eq!(
        (found.as_slice(), apart.as_slice()),
        (
            unknown.map(String::from).as_slice(),
            ["group/ci".to_owned()].as_slice()
        )
    );
    let (found, apart) = ask("{template: Security/SAST.gitlab-ci.yml}", job, &[]);
    assert_eq!((found, apart.len()), (vec![ANY.to_owned()], 1));
    let own = "{script: x, environment: production, only: [main]}";
    for (include, files) in [
        ("{local: 'ci/*.yml'}", &[][..]),
        (
            "ci/a.yml",
            &[("ci/a.yml", "spec:\n  inputs: {}\n---\nx: {}\n")][..],
        ),
        ("ci/a.yml", &[("ci/a.yml", "x: [\n")][..]),
        ("[{component: a/b@1}]", &[][..]),
        (
            "{local: ci/a.yml, rules: [{if: $X}]}",
            &[("ci/a.yml", "x: {}\n")][..],
        ),
    ] {
        let (found, apart) = ask(include, own, files);
        assert_eq!((found.as_slice(), apart.len()), (&[][..], 1), "{include}");
    }
    let (_, apart) = ask("[]", "{extends: .gone, only: [main]}", &[]);
    assert_eq!(apart, [".gone"]);
    let (_, apart) = ask("[]", "{trigger: {include: ci/deploy.yml}}", &[]);
    assert_eq!(apart, ["ci/deploy.yml"]);
}

#[test]
fn a_line_is_that_of_the_job_and_a_long_condition_is_not_known() {
    let text = "on:\n  release:\n  pull_request:\njobs:\n  release:\n    environment: production\n";
    let judged = judged_in(&[(WORKFLOW, text)], None);
    let lines: Vec<u32> = judged.refused.iter().map(|it| it.line).collect();
    assert_eq!(lines, [5]);
    for sign in ["||", "&&", "=="] {
        let long = vec!["github.actor"; 20_000].join(sign);
        let text = format!("on: pull_request\njobs:\n  ship:\n    if: {long}\n{PRODUCTION}");
        let judged = judged_in(&[(WORKFLOW, &text)], None);
        assert_eq!(ways(&judged), [MAYBE_REQUEST], "{sign}");
    }
}

#[test]
fn many_files_and_templates_that_go_in_a_circle_end_soon() -> Result<(), std::fmt::Error> {
    let start = Instant::now();
    let mut circle = String::new();
    for at in 0..8 {
        writeln!(
            circle,
            ".t{at}:\n  extends: [.t0, .t1, .t2, .t3, .t4, .t5, .t6, .t7]"
        )?;
    }
    circle.push_str("ship: {extends: .t0, environment: production}\n");
    judged_in(&[(PIPELINE, &circle)], None);
    let jobs: String = (0..4)
        .map(|at| format!("  j{at}: {{uses: ./.github/workflows/w{at}.yml}}\n"))
        .collect();
    let mut files = Vec::new();
    for at in 0..60 {
        let text = format!(
            "on: {{push: {{branches: [main, 'a{at}/**', 'b{at}/**', 'c{at}/*', '!d{at}/**']}}, workflow_call: {{}}}}\njobs:\n{jobs}  ship: {{environment: production}}\n"
        );
        files.push((format!(".github/workflows/w{at}.yml"), text));
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    judged_in(&files, None);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
    Ok(())
}

#[test]
fn a_condition_that_leaves_out_one_name_still_lets_in_other_branches() {
    let triggers = [
        "{push: {branches-ignore: ['feature/**', 'x*', 'a*']}}",
        "{push: {branches-ignore: ['*-*']}}",
    ];
    for triggers in triggers {
        let text = format!("on: {triggers}\njobs:\n  ship:\n{PRODUCTION}");
        let said = ways(&judged_in(&[(WORKFLOW, &text)], Some("main")));
        assert_eq!(said, [ANY], "{text}");
    }
    for condition in [
        "\"!startsWith(github.ref_name, 'a')\"",
        "\"!contains(github.ref_name, 'branch')\"",
    ] {
        let text = format!("on: push\njobs:\n  ship:\n    if: {condition}\n{PRODUCTION}");
        let said = ways(&judged_in(&[(WORKFLOW, &text)], Some("main")));
        assert_eq!(said, [ANY], "{text}");
    }
    for limit in [
        "rules: [{if: '$CI_COMMIT_BRANCH !~ /-/ && $CI_COMMIT_BRANCH'}]",
        "rules: [{if: '$CI_COMMIT_BRANCH !~ /(branch|test)/ && $CI_COMMIT_BRANCH'}]",
        "except: ['/^a/', main]",
    ] {
        let text = format!("ship:\n  script: ./deploy.sh\n  environment: production\n  {limit}\n");
        let said = ways(&judged_in(&[(PIPELINE, &text)], Some("main")));
        assert_eq!(said, [ANY], "{text}");
    }
}
