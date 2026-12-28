use hard_eng::deploy_start::{self, BY_BRANCH, BY_REQUEST, Judged, MIXED, Project};
use std::collections::BTreeMap;

const WORKFLOW: &str = ".github/workflows/deploy.yml";
const PIPELINE: &str = ".gitlab-ci.yml";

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

/// The kinds of run that are refused, and those that are not known with a `?` before them.
fn ways(judged: &Judged) -> Vec<String> {
    assert!(judged.unread.is_empty(), "{:?}", judged.unread);
    let refused = judged.refused.iter().map(|found| {
        let is_branch = found.by.starts_with("a push") || found.by.starts_with("a merge into");
        assert_eq!(found.rule, if is_branch { BY_BRANCH } else { BY_REQUEST });
        found.by.clone()
    });
    let unknown = judged.unknown.iter().map(|found| format!("? {}", found.by));
    let mut all: Vec<String> = refused.chain(unknown).collect();
    all.sort_unstable();
    all
}

fn workflow(triggers: &str, condition: &str, environment: &str) -> String {
    let gate = if condition.is_empty() {
        String::new()
    } else {
        format!("    if: {condition}\n")
    };
    format!(
        "on:\n{triggers}jobs:\n  ship:\n    runs-on: ubuntu-latest\n{gate}    environment: {environment}\n    steps:\n      - run: ./deploy.sh\n"
    )
}

const DEVELOP: &str = "a push to `develop`";
const MAYBE_DEVELOP: &str = "? a push to `develop`";
const ANY: &str = "a push to any branch";
const REQUEST: &str = "a pull request";
const BOTH: &str = "  push:\n    branches: [main, develop]\n";
const MAIN: &str = "  push:\n    branches: [main]\n";
const MAIN_AND_REQUEST: &str = "  push:\n    branches: [main]\n  pull_request:\n";
const CLOSED: &str =
    "  push:\n    branches: [main]\n  pull_request:\n    branches: [main]\n    types: [closed]\n";

type Row = (&'static str, &'static str, &'static [&'static str]);

fn assert_rows(rows: &[Row], environment: &str) {
    for (triggers, condition, wanted) in rows {
        let text = workflow(triggers, condition, environment);
        let judged = judged_in(&[(WORKFLOW, &text)], Some("develop"));
        assert_eq!(ways(&judged), *wanted, "{text}");
    }
}

#[test]
fn a_production_job_that_a_request_or_a_work_branch_starts_is_refused() {
    assert_rows(
        &[
            ("  push:\n    branches: [develop]\n", "", &[DEVELOP]),
            (BOTH, "", &[DEVELOP]),
            ("  push:\n", "", &[ANY]),
            ("  push:\n    paths: [src/**]\n", "", &[ANY]),
            ("  push:\n    branches-ignore: [develop]\n", "", &[ANY]),
            ("  pull_request:\n", "", &[REQUEST]),
            ("  pull_request_target:\n", "", &[REQUEST]),
            ("  merge_group:\n", "", &["a merge queue"]),
            (
                "  push:\n    branches: ['release/**']\n",
                "",
                &["a push to `release/x`"],
            ),
            (BOTH, "github.ref == 'refs/heads/develop'", &[DEVELOP]),
            (
                BOTH,
                "github.ref == 'refs/heads/main' || github.ref == 'refs/heads/develop'",
                &[DEVELOP],
            ),
            (BOTH, "github.event_name == 'push'", &[DEVELOP]),
            (
                BOTH,
                "contains(fromJSON('[\"main\", \"develop\"]'), github.ref_name)",
                &[DEVELOP],
            ),
            ("  push:\n    branches:\n    - develop\n", "", &[DEVELOP]),
            (
                "  push:\n",
                "startsWith(github.ref, 'refs/heads/release/')",
                &["a push to `release/x`"],
            ),
            (
                CLOSED,
                "github.event_name == 'push' || github.event.action == 'closed'",
                &["a closed pull request"],
            ),
            (
                MAIN_AND_REQUEST,
                "${{ !(github.event_name == 'workflow_dispatch') }}",
                &[REQUEST],
            ),
            (
                MAIN_AND_REQUEST,
                "${{ ! (github.event_name == 'workflow_dispatch' || github.event_name == 'schedule') }}",
                &[REQUEST],
            ),
            (
                "  push:\n    branches: [main]\n  pull_request_target:\n",
                "${{ github.event_name != 'pull_request' && !(github.event.deleted) }}",
                &[REQUEST],
            ),
            (MAIN_AND_REQUEST, "github.actor != 'a-bot'", &[REQUEST]),
            (
                MAIN_AND_REQUEST,
                "needs.x.outputs.y == 'true' || github.event_name == 'pull_request'",
                &[REQUEST],
            ),
        ],
        "production",
    );
}

#[test]
fn a_production_job_that_only_a_release_starts_passes() {
    assert_rows(
        &[
            (MAIN, "", &[]),
            ("  push:\n    branches: [master]\n", "", &[]),
            (BOTH, "github.ref == 'refs/heads/main'", &[]),
            (
                BOTH,
                "github.ref_name == 'main' && github.event_name == 'push'",
                &[],
            ),
            (BOTH, "github.ref != 'refs/heads/develop'", &[]),
            ("  push:\n    tags: ['v*']\n", "", &[]),
            ("  workflow_dispatch:\n", "", &[]),
            ("  release:\n    types: [published]\n", "", &[]),
            ("  schedule:\n    - cron: '0 1 * * *'\n", "", &[]),
            (BOTH, "false", &[]),
            (MAIN_AND_REQUEST, "github.event_name == 'push'", &[]),
            (MAIN_AND_REQUEST, "github.EVENT_NAME == 'PUSH'", &[]),
            (MAIN_AND_REQUEST, "github.event_name != 'pull_request'", &[]),
            (MAIN_AND_REQUEST, "github.ref == 'refs/heads/main'", &[]),
            (
                MAIN,
                "github.ref == 'refs/heads/main' || github.ref == 'refs/heads/develop'",
                &[],
            ),
            ("  push:\n    branches: [main, '!old/**']\n", "", &[]),
            (
                "  push:\n    branches: ['**', '!develop', '!*-*']\n",
                "github.ref_name == 'main'",
                &[],
            ),
            (
                CLOSED,
                "github.event_name == 'push' || github.event.pull_request.merged",
                &[],
            ),
            (
                "  push:\n    branches: [main]\n  pull_request:\n  workflow_dispatch:\n",
                "github.event_name == 'push' || github.event_name == 'workflow_dispatch'",
                &[],
            ),
            (
                MAIN_AND_REQUEST,
                "${{ github.event_name == 'push' && !(github.event_name == 'push' && github.event.deleted) }}",
                &[],
            ),
            (
                "  push:\n    branches: [main]\n  pull_request:\n  pull_request_target:\n",
                "github.event_name != 'pull_request' && github.event_name != 'pull_request_target'",
                &[],
            ),
            (
                MAIN_AND_REQUEST,
                "${{ ! (startsWith(github.event.head_commit.message, 'chore(')) && github.event_name == 'push' }}",
                &[],
            ),
            (
                "  workflow_run:\n    workflows: [Check]\n    branches: [main]\n",
                "github.event.workflow_run.conclusion == 'success'",
                &[],
            ),
        ],
        "production",
    );
}

#[test]
fn a_start_that_the_files_do_not_tell_is_named_and_not_refused() {
    assert_rows(
        &[
            (
                BOTH,
                "needs.check.outputs.ready == 'true'",
                &[MAYBE_DEVELOP],
            ),
            (BOTH, "github.ref == vars.RELEASE_REF", &[MAYBE_DEVELOP]),
            (BOTH, "github.ref == secrets.X && true", &[MAYBE_DEVELOP]),
            (BOTH, "unknown syntax here", &[MAYBE_DEVELOP]),
            (
                BOTH,
                "${{ github.ref == 'refs/heads/main' }} && true",
                &[MAYBE_DEVELOP],
            ),
            (
                BOTH,
                "github.ref_name == github.event.repository.default_branch",
                &[MAYBE_DEVELOP],
            ),
            (
                "  workflow_run:\n    workflows: [Check]\n",
                "",
                &["? the event `workflow_run`"],
            ),
            ("  issue_comment:\n", "", &["? the event `issue_comment`"]),
            (
                "  push:\n    branches: [main, 1.10]\n",
                "",
                &["? a push to `1.1`"],
            ),
        ],
        "production",
    );
    let trunk = workflow("  push:\n    branches: [trunk]\n", "", "production");
    let ask = |base| ways(&judged_in(&[(WORKFLOW, &trunk)], base));
    assert_eq!(ask(None), ["? a push to `trunk`"]);
    assert_eq!(ask(Some("trunk")), [""; 0]);
    assert_eq!(ask(Some("main")), ["a push to `trunk`"]);
}

#[test]
fn the_name_of_the_environment_decides_what_production_is() {
    let rows: [(&str, &str, &[&str]); 21] = [
        (BOTH, "Production", &[DEVELOP]),
        (BOTH, "web-prod", &[DEVELOP]),
        (
            BOTH,
            "{name: production, url: 'https://example.com'}",
            &[DEVELOP],
        ),
        (
            BOTH,
            "{name: staging, url: 'https://example.com/production'}",
            &[],
        ),
        (BOTH, "{name: production, deployment: false}", &[DEVELOP]),
        (BOTH, "staging", &[]),
        (BOTH, "non-production", &[]),
        (BOTH, "product", &[]),
        (
            BOTH,
            "${{ github.ref == 'refs/heads/main' && 'production' || 'staging' }}",
            &[],
        ),
        (
            BOTH,
            "${{ github.ref == 'refs/heads/develop' && 'production' || 'staging' }}",
            &[DEVELOP],
        ),
        (
            BOTH,
            "${{ github.ref != 'refs/heads/main' && 'staging' || 'production' }}",
            &[],
        ),
        (
            MAIN_AND_REQUEST,
            "${{ github.event_name == 'push' && 'production' || 'staging' }}",
            &[],
        ),
        (
            MAIN_AND_REQUEST,
            "${{ github.event_name == 'pull_request' && 'production' || 'staging' }}",
            &[REQUEST],
        ),
        (
            "  push:\n  pull_request:\n",
            "${{ github.event_name == 'push' && 'production' || 'staging' }}",
            &[ANY],
        ),
        (
            MAIN_AND_REQUEST,
            "${{ github.event_name == 'push' && github.ref_name == 'main' && 'production' || github.event_name == 'pull_request' && 'preview' || 'staging' }}",
            &[],
        ),
        (MAIN_AND_REQUEST, "preview-${{ github.event.number }}", &[]),
        (
            MAIN_AND_REQUEST,
            "${{ format('{0}-web', 'production') }}",
            &[REQUEST],
        ),
        (
            MAIN_AND_REQUEST,
            "${{ vars.TARGET }}",
            &["? a pull request"],
        ),
        (
            MAIN_AND_REQUEST,
            "${{ needs.x.outputs.env || 'production' }}",
            &["? a pull request"],
        ),
        ("  workflow_dispatch:\n", "${{ inputs.environment }}", &[]),
        (MAIN, "${{ vars.TARGET }}", &[]),
    ];
    for (triggers, environment, wanted) in rows {
        let text = workflow(triggers, "", environment);
        let judged = judged_in(&[(WORKFLOW, &text)], Some("develop"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
}

/// One workflow in each way to write it. Every form has to give the answer of the plain block form.
#[test]
fn an_inline_or_folded_form_gives_the_answer_of_its_block_form() {
    let both = [DEVELOP];
    let forms: [(&str, &[&str]); 13] = [
        (
            "on: {push: {branches: [develop]}}\njobs: {ship: {environment: production}}\n",
            &both,
        ),
        (
            "on: {push: {branches: [main, develop]}}\njobs:\n  ship:\n    environment: production\n",
            &both,
        ),
        (
            "on:\n  push:\n    branches:\n      [main, develop]\njobs:\n  ship:\n    environment: production\n",
            &both,
        ),
        (
            "on:\n  [push, pull_request]\njobs:\n  ship:\n    environment: production\n",
            &[REQUEST, ANY],
        ),
        (
            "on: push\njobs:\n  ship:\n    environment: production\n",
            &[ANY],
        ),
        (
            "on: {push: {branches: [main]}, pull_request: {}}\njobs:\n  ship:\n    environment: production\n",
            &[REQUEST],
        ),
        (
            "\"on\": {push: {branches: [main]}}\njobs: {ship: {environment: production}}\n",
            &[],
        ),
        (
            "on:\n  push:\n    branches: [main, develop]\njobs:\n  ship:\n    environment: production\n    if: github.ref == 'refs/heads/main'\n      || github.ref == 'refs/heads/develop'\n",
            &both,
        ),
        (
            "on:\n  push:\n    branches: [main, develop]\njobs:\n  ship:\n    environment: production\n    if: >-\n      github.ref == 'refs/heads/main'\n      && github.event_name == 'push'\n",
            &[],
        ),
        (
            "on:\n  push:\n    branches: [main]\n  pull_request:\njobs:\n  ship:\n    environment: production\n    if: github.event_name == 'pull_request'\n      || github.ref == 'refs/heads/main'\n",
            &[REQUEST],
        ),
        // The deploy can start only when `develop` is the default branch.
        (
            "on: {push: {branches: [develop]}}\njobs:\n  ship:\n    environment: production\n    if: 'github.ref_name == github.event.repository.default_branch'\n",
            &both,
        ),
        (
            "x: &names [main, develop]\non:\n  push:\n    branches: *names\njobs:\n  ship:\n    environment: production\n",
            &both,
        ),
        (
            "on:\n  push:\n    branches: [main, develop]\njobs:\n  ship:\n    environment:\n      name: >-\n        ${{ github.ref_name == 'main'\n        && 'production' || 'staging' }}\n",
            &[],
        ),
    ];
    for (text, wanted) in forms {
        let judged = judged_in(&[(WORKFLOW, text)], Some("develop"));
        let mut found = ways(&judged);
        found.sort();
        let mut wanted = wanted.to_vec();
        wanted.sort_unstable();
        assert_eq!(found, wanted, "{text}");
    }
}

#[test]
fn a_skipped_job_stops_each_job_after_it_unless_the_condition_asks_for_the_state() {
    let chain = |own: &str, needs: &str| {
        format!(
            "on:\n{BOTH}jobs:\n  gate:\n    if: github.ref == 'refs/heads/main'\n  build:\n    needs: gate\n  pack:\n    needs:\n      [build]\n    if: always()\n  free:\n    runs-on: ubuntu-latest\n  ship:\n    needs: {needs}\n{own}    environment: production\n"
        )
    };
    let rows: [(&str, &str, &[&str]); 12] = [
        ("", "gate", &[]),
        ("", "build", &[]),
        ("", "[free, build]", &[]),
        ("", "pack", &[]),
        ("", "free", &[DEVELOP]),
        ("    if: github.event_name == 'push'\n", "build", &[]),
        ("    if: always()\n", "gate", &[DEVELOP]),
        ("    if: ${{ !cancelled() }}\n", "build", &[DEVELOP]),
        ("    if: ${{ !success() }}\n", "build", &[DEVELOP]),
        (
            "    if: success() && github.ref_name == 'develop'\n",
            "build",
            &[],
        ),
        (
            "    if: always() && needs.gate.result == 'success'\n",
            "gate",
            &[],
        ),
        (
            "    if: always() && needs.gate.result != 'failure'\n",
            "gate",
            &[DEVELOP],
        ),
    ];
    for (own, needs, wanted) in rows {
        let text = chain(own, needs);
        let judged = judged_in(&[(WORKFLOW, &text)], Some("develop"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
    let split = "on:\n  push:\n    branches: [main]\n  pull_request:\n  pull_request_target:\njobs:\n  test:\n    if: github.event_name != 'pull_request_target'\n  ship:\n    needs: test\n    environment: production\n    if: github.event_name != 'pull_request'\n";
    assert_eq!(ways(&judged_in(&[(WORKFLOW, split)], None)), [""; 0]);
}

#[test]
fn a_called_workflow_is_judged_with_the_run_and_the_inputs_of_its_caller() {
    let called = "on:\n  workflow_call:\n    inputs:\n      target:\n        type: string\n        default: staging\njobs:\n  ship:\n    environment: ${{ inputs.target }}\n";
    let caller = |triggers: &str, with: &str| {
        format!("on:\n{triggers}jobs:\n  go:\n    uses: ./.github/workflows/deploy.yml\n{with}")
    };
    let ask = |triggers: &str, with: &str| {
        let text = caller(triggers, with);
        judged_in(
            &[(WORKFLOW, called), (".github/workflows/ci.yml", &text)],
            Some("develop"),
        )
    };
    let production = "    with:\n      target: production\n";
    let judged = ask(BOTH, production);
    assert_eq!(ways(&judged), [DEVELOP]);
    let found = judged
        .refused
        .first()
        .map(|it| (it.file.as_str(), it.job.as_str(), it.line));
    assert_eq!(found, Some((WORKFLOW, "ship", 8)));
    assert_eq!(ways(&ask(MAIN, production)), [""; 0]);
    assert_eq!(ways(&ask(BOTH, "")), [""; 0]);
    let chosen =
        "    with:\n      target: ${{ github.ref_name == 'main' && 'production' || 'staging' }}\n";
    assert_eq!(ways(&ask(BOTH, chosen)), [""; 0]);

    let open = judged_in(&[(WORKFLOW, called)], None);
    assert_eq!(ways(&open), ["? the event `workflow_call`"]);
    let away = format!(
        "on:\n{BOTH}jobs:\n  go:\n    uses: example/flows/.github/workflows/deploy.yml@v1\n{production}"
    );
    let judged = judged_in(&[(WORKFLOW, &away)], Some("develop"));
    assert_eq!(ways(&judged), ["? a push to `develop`"]);
}

#[test]
fn each_value_of_a_matrix_is_a_deploy() {
    let text = |matrix: &str| {
        format!(
            "on: {{pull_request: {{}}}}\njobs:\n  ship:\n    strategy:\n      matrix: {matrix}\n    environment: ${{{{ matrix.target }}}}\n"
        )
    };
    let ask = |matrix: &str| ways(&judged_in(&[(WORKFLOW, &text(matrix))], None));
    assert_eq!(ask("{target: [staging, production]}"), [REQUEST]);
    assert_eq!(ask("{include: [{target: production}]}"), [REQUEST]);
    assert_eq!(ask("{target: [staging, preview]}"), [""; 0]);
    assert_eq!(
        ask("${{ fromJSON(needs.x.outputs.all) }}"),
        ["? a pull request"]
    );
}

const RELEASE_AND_DEVELOP: &str = "workflow:\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n";

#[test]
fn a_gitlab_job_is_judged_by_the_first_rule_that_matches() {
    let rows: [(&str, &str, &[&str]); 29] = [
        ("", "", &[ANY]),
        ("", "  rules:\n    - changes: [src/**]\n", &[REQUEST, ANY]),
        (
            "",
            "  rules:\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n",
            &[DEVELOP],
        ),
        (
            "",
            "  rules: [{if: '$CI_COMMIT_BRANCH == \"develop\"'}]\n",
            &[DEVELOP],
        ),
        (
            "",
            "  rules:\n    [{if: '$CI_COMMIT_BRANCH == \"main\"'}]\n",
            &[],
        ),
        (
            "",
            "  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n        || $CI_COMMIT_BRANCH == \"develop\"\n",
            &[DEVELOP],
        ),
        (
            "",
            "  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n        || $CI_PIPELINE_SOURCE == \"push\"\n",
            &[ANY],
        ),
        (
            "",
            "  rules:\n    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"\n",
            &[REQUEST],
        ),
        (
            "",
            "  rules:\n    - if: $CI_MERGE_REQUEST_IID\n      when: manual\n",
            &[REQUEST],
        ),
        ("", "  rules:\n    - if: $CI_COMMIT_TAG\n", &[]),
        (
            "",
            "  rules:\n    - if: $CI_COMMIT_BRANCH =~ /^release\\//\n",
            &["a push to `release/x`"],
        ),
        (
            "",
            "  rules:\n    - if: '$CI_COMMIT_BRANCH !~ /^main$/ && $CI_COMMIT_BRANCH'\n",
            &[ANY],
        ),
        ("", "  only: [main]\n", &[]),
        ("", "  only: ['/^main$/']\n", &[]),
        ("", "  only: [tags]\n", &[]),
        ("", "  only: [main, develop]\n", &[DEVELOP]),
        ("", "  only: [develop, tags]\n", &[DEVELOP]),
        ("", "  only: {refs: [develop]}\n", &[DEVELOP]),
        ("", "  only: [merge_requests]\n", &[REQUEST]),
        ("", "  except: [schedules]\n", &[ANY]),
        (
            "",
            "  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n    - when: on_success\n",
            &[REQUEST, ANY],
        ),
        (
            RELEASE_AND_DEVELOP,
            "  rules:\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n      when: never\n    - when: on_success\n",
            &[],
        ),
        (RELEASE_AND_DEVELOP, "", &[DEVELOP]),
        (
            RELEASE_AND_DEVELOP,
            "  only: [branches]\n  except: [develop]\n",
            &[],
        ),
        (
            RELEASE_AND_DEVELOP,
            "  only: [branches, tags]\n  except: [branches]\n",
            &[],
        ),
        (
            RELEASE_AND_DEVELOP,
            "  rules:\n    - if: $CI_COMMIT_BRANCH == $RELEASE_BRANCH\n",
            &["? a push to `develop`"],
        ),
        (
            "variables:\n  RELEASE_BRANCH: main\n",
            "  rules:\n    - if: $CI_COMMIT_BRANCH == $RELEASE_BRANCH\n",
            &[],
        ),
        (
            "workflow:\n  rules:\n    - if: '$CI_COMMIT_BRANCH == \"main\"'\n",
            "  only: [main, develop]\n",
            &[],
        ),
        ("workflow:\n  name: build\n", "", &[ANY]),
    ];
    for (head, job, wanted) in rows {
        let text = format!("{head}ship:\n  environment: production\n  script: ./deploy.sh\n{job}");
        let judged = judged_in(&[(PIPELINE, &text)], Some("develop"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
}

#[test]
fn a_gitlab_job_has_what_its_templates_and_included_files_give_it() {
    let only_main = ".release:\n  rules: [{if: '$CI_COMMIT_BRANCH == \"main\"'}]\n";
    let ship = "ship:\n  extends: .release\n  environment: production\n";
    let text = format!("{only_main}{ship}");
    let ask = |files: &[(&str, &str)]| ways(&judged_in(files, Some("develop")));
    assert_eq!(ask(&[(PIPELINE, &text)]), [""; 0]);
    let develop = text.replace("main", "develop");
    assert_eq!(ask(&[(PIPELINE, &develop)]), [DEVELOP]);

    let with_file = format!("include:\n  - local: /ci/release.yml\n{ship}");
    assert_eq!(
        ask(&[(PIPELINE, &with_file), ("ci/release.yml", only_main)]),
        [""; 0]
    );
    assert_eq!(
        ask(&[(PIPELINE, &with_file)]),
        ["? a pull request", "? a push to any branch"]
    );

    let referenced = format!(
        "{only_main}ship:\n  environment: production\n  rules:\n    - !reference [.release, rules]\n"
    );
    assert_eq!(ask(&[(PIPELINE, &referenced)]), [""; 0]);
    let merged =
        "x: &only\n  only: [develop]\nship:\n  <<: *only\n  environment: {name: production}\n";
    assert_eq!(ask(&[(PIPELINE, merged)]), [DEVELOP]);
    let image = ".base:\n  image: alpine\nship:\n  extends: .base\n  environment: production\n";
    assert_eq!(ask(&[(PIPELINE, image)]), [ANY]);
}

#[test]
fn a_gitlab_environment_that_deploys_nothing_or_is_no_production_passes() {
    let ask = |environment: &str| {
        let text = format!("ship:\n  only: [develop]\n  environment: {environment}\n");
        ways(&judged_in(&[(PIPELINE, &text)], Some("develop")))
    };
    assert_eq!(ask("{name: production, action: verify}"), [""; 0]);
    assert_eq!(ask("{name: production, action: \"stop\"}"), [""; 0]);
    assert_eq!(ask("{name: production, action: start}"), [DEVELOP]);
    assert_eq!(ask("review/$CI_COMMIT_REF_SLUG"), [""; 0]);
    assert_eq!(ask("$TARGET"), ["? a push to `develop`"]);
    let chosen = "ship:\n  environment: $TARGET\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"main\"\n      variables: {TARGET: production}\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n      variables: {TARGET: staging}\n";
    assert_eq!(ways(&judged_in(&[(PIPELINE, chosen)], None)), [""; 0]);
    let turned = chosen
        .replace("\"main\"", "\"x\"")
        .replace("staging", "production");
    let found = ways(&judged_in(&[(PIPELINE, &turned)], Some("main")));
    assert_eq!(found, [DEVELOP, "a push to `x`"]);
}

#[test]
fn a_gitlab_pipeline_that_lacks_a_needed_job_is_not_made() {
    let text = |need: &str| {
        format!(
            "build:\n  only: [main]\nship:\n  needs: [{need}]\n  environment: production\n  only: [main, develop]\n"
        )
    };
    let ask = |need: &str| ways(&judged_in(&[(PIPELINE, &text(need))], Some("develop")));
    assert_eq!(ask("build"), [""; 0]);
    assert_eq!(ask("{job: build, optional: true}"), [DEVELOP]);
}

#[test]
fn a_file_that_is_no_pipeline_is_named_and_the_others_are_judged() {
    let good = workflow("  pull_request:\n", "", "production");
    let judged = judged_in(
        &[
            (WORKFLOW, &good),
            (".github/workflows/broken.yml", "on: [push\n"),
            (".github/workflows/empty.yml", ""),
            (".github/workflows/notes/deep.yml", "on: [push\n"),
            ("deploy.yml", &good),
        ],
        None,
    );
    let unread: Vec<&str> = judged.unread.keys().map(String::as_str).collect();
    assert_eq!(
        unread,
        [
            ".github/workflows/broken.yml",
            ".github/workflows/empty.yml"
        ]
    );
    assert_eq!(judged.refused.len(), 1);
}

#[test]
fn a_name_in_quotes_and_two_jobs_keep_their_own_lines() {
    let text = "\"deploy: production\":\n  environment: production\n  only: [develop]\n'deploy: staging':\n  environment: staging\n  only: [develop]\nlast: {environment: production, only: [develop]}\n";
    let judged = judged_in(&[(PIPELINE, text)], None);
    let found: Vec<(&str, u32)> = judged
        .refused
        .iter()
        .map(|it| (it.job.as_str(), it.line))
        .collect();
    assert_eq!(found, [("deploy: production", 1), ("last", 7)]);
}

#[test]
fn a_value_that_the_matrix_excludes_is_no_deploy() {
    let text = |rest: &str| {
        format!(
            "on:\n  push:\n    branches: [main, develop]\njobs:\n  ship:\n    strategy:\n      matrix:\n        env: [staging, production]\n        os: [a, b]\n{rest}    runs-on: ubuntu-latest\n    environment: ${{{{ matrix.env }}}}\n    steps:\n      - run: ./deploy.sh\n"
        )
    };
    for (rest, wanted) in [
        ("", vec![DEVELOP]),
        ("        exclude:\n          - env: production\n", vec![]),
        (
            "        exclude:\n          - env: staging\n",
            vec![DEVELOP],
        ),
        (
            "        exclude:\n          - env: production\n            os: a\n",
            vec![DEVELOP],
        ),
        (
            "        exclude:\n          - env: production\n            os: a\n          - env: production\n            os: b\n",
            vec![],
        ),
        (
            "        node: ${{ fromJSON(vars.X) }}\n        exclude:\n          - env: production\n            os: a\n",
            vec![MAYBE_DEVELOP],
        ),
        (
            "        exclude:\n          - env: production\n        include:\n          - env: production\n",
            vec![DEVELOP],
        ),
        (
            "        exclude: ${{ fromJSON(vars.X) }}\n",
            vec![MAYBE_DEVELOP],
        ),
    ] {
        let text = text(rest);
        let judged = judged_in(&[(WORKFLOW, &text)], Some("develop"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
}

#[test]
fn a_request_that_starts_the_deploy_of_another_workflow_is_named() {
    let by_hand = |environment: &str| {
        format!(
            "name: Ship it\non: workflow_dispatch\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    environment: {environment}\n    steps:\n      - run: ./deploy.sh\n"
        )
    };
    let starter = |on: &str, run: &str| {
        format!(
            "on: {on}\njobs:\n  go:\n    runs-on: ubuntu-latest\n    steps:\n      - run: |\n          {run}\n"
        )
    };
    let run = "gh workflow run deploy.yml --ref \"$GITHUB_HEAD_REF\"";
    for (on, run, environment, wanted) in [
        ("pull_request", run, "production", vec!["? a pull request"]),
        (
            "pull_request",
            "gh workflow run 'Ship it'",
            "production",
            vec!["? a pull request"],
        ),
        (
            "pull_request",
            "gh api repos/o/r/actions/workflows/deploy.yml/dispatches -f ref=x",
            "production",
            vec!["? a pull request"],
        ),
        (
            "pull_request",
            "curl -X POST https://api.github.com/repos/o/r/actions/workflows/deploy.yml/dispatches",
            "production",
            vec!["? a pull request"],
        ),
        ("push", run, "production", vec!["? a push to any branch"]),
        ("{ push: { branches: [main] } }", run, "production", vec![]),
        ("pull_request", run, "staging", vec![]),
        (
            "pull_request",
            run,
            "${{ inputs.to }}",
            vec!["? a pull request"],
        ),
        (
            "pull_request",
            "echo gh workflow run deploy.yml",
            "production",
            vec![],
        ),
        (
            "pull_request",
            "gh workflow run e2e.yml",
            "production",
            vec![],
        ),
    ] {
        let (starter, by_hand) = (starter(on, run), by_hand(environment));
        let files = [
            (".github/workflows/a.yml", &*starter),
            (WORKFLOW, &*by_hand),
        ];
        let judged = judged_in(&files, Some("develop"));
        assert_eq!(ways(&judged), wanted, "{starter}{by_hand}");
    }
}

#[test]
fn a_deploy_command_to_production_needs_no_environment_to_be_judged() {
    let job = |on: &str, steps: &str| {
        format!(
            "on:\n{on}jobs:\n  site:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n{steps}"
        )
    };
    let run = |text: &str| format!("      - run: {text}\n");
    let flag = run("npx vercel deploy --prod");
    let named = run("npx wrangler deploy --env production");
    let action =
        "      - uses: amondnet/vercel-action@v25\n        with:\n          vercel-args: --prod\n";
    let on_push = format!("{}        if: github.event_name == 'push'\n", flag);
    let chosen = "      - run: |\n          if [ \"$GITHUB_REF\" = refs/heads/main ]; then\n            vercel --prod\n          fi\n";
    for (on, steps, wanted) in [
        ("  pull_request:\n", &*flag, vec![REQUEST]),
        ("  pull_request:\n", &named, vec![REQUEST]),
        ("  pull_request:\n", action, vec![REQUEST]),
        ("  pull_request:\n", chosen, vec!["? a pull request"]),
        ("  pull_request:\n", &run("npx vercel deploy"), vec![]),
        ("  pull_request:\n", &run("npx vercel build --prod"), vec![]),
        (MAIN, &flag, vec![]),
        (MAIN_AND_REQUEST, &on_push, vec![]),
        (MAIN_AND_REQUEST, &flag, vec![REQUEST]),
        (BOTH, &named, vec![DEVELOP]),
        (BOTH, &flag, vec![MAYBE_DEVELOP]),
        ("  workflow_dispatch:\n", &flag, vec![]),
    ] {
        let text = job(on, steps);
        let judged = judged_in(&[(WORKFLOW, &text)], Some("develop"));
        assert_eq!(ways(&judged), wanted, "{text}");
    }
    let staging = job("  pull_request:\n", &flag)
        .replace("    steps:", "    environment: staging\n    steps:");
    assert_eq!(
        ways(&judged_in(&[(WORKFLOW, &staging)], Some("develop"))),
        [""; 0]
    );
    let pipeline = |rule: &str, line: &str| {
        let text = format!("site:\n  rules:\n    - if: {rule}\n  script:\n    - {line}\n");
        ways(&judged_in(&[(PIPELINE, &text)], Some("develop")))
    };
    let request = "$CI_PIPELINE_SOURCE == \"merge_request_event\"";
    assert_eq!(pipeline(request, "npx vercel deploy --prod"), [REQUEST]);
    assert_eq!(pipeline(request, "npx vercel deploy"), [""; 0]);
    let develop = "$CI_COMMIT_BRANCH == \"develop\"";
    assert_eq!(pipeline(develop, "npm run deploy:production"), [DEVELOP]);
    let main = "$CI_COMMIT_BRANCH == \"main\"";
    assert_eq!(pipeline(main, "npm run deploy:production"), [""; 0]);
}

#[test]
fn a_mark_at_the_start_of_the_file_changes_nothing() {
    let text = format!("\u{feff}{}", workflow("  push:\n", "", "production"));
    assert_eq!(ways(&judged_in(&[(WORKFLOW, &text)], None)), [ANY]);
}
