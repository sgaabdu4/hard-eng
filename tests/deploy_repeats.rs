use hard_eng::deploy_start::{self, Project, REPEATED};
use std::collections::BTreeMap;

const WORKFLOW: &str = ".github/workflows/deploy.yml";
const OTHER: &str = ".github/workflows/requests.yml";
const GITLAB: &str = ".gitlab-ci.yml";
const AGAIN: &str = "a request from `develop` into `main` deploys to `staging` again";
const MAYBE: &str = "? a request from `develop` into `main` deploys to `staging` again";

fn said(files: &[(&str, &str)], base_branch: Option<&str>) -> Vec<String> {
    let texts: BTreeMap<String, String> = files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect();
    let judged = deploy_start::judge(&Project {
        texts: &texts,
        base_branch,
    });
    assert!(judged.unread.is_empty(), "{:?}", judged.unread);
    let refused = judged.refused.iter().filter(|it| it.rule == REPEATED);
    let unknown = judged.unknown.iter().filter(|it| it.rule == REPEATED);
    let refused = refused.map(|it| it.by.clone());
    refused
        .chain(unknown.map(|it| format!("? {}", it.by)))
        .collect()
}

fn ship(triggers: &str, condition: &str) -> String {
    format!(
        "on: {triggers}\nconcurrency: staging\njobs:\n  ship:\n    environment: staging\n{condition}    steps: [{{run: ./deploy.sh}}]\n"
    )
}

const BOTH: &str = "{push: {branches: [develop]}, pull_request: {}}";

#[test]
fn a_release_request_gets_no_second_deploy_to_the_same_place() {
    let rows: [(&str, &str, &[&str]); 12] = [
        (BOTH, "", &[AGAIN]),
        (
            "{push: {branches: [develop, main]}, pull_request: {branches: [main]}}",
            "",
            &[AGAIN],
        ),
        (
            "{push: {branches: [develop]}, pull_request: {branches: [develop]}}",
            "",
            &[],
        ),
        (BOTH, "    if: github.event_name == 'push'\n", &[]),
        (BOTH, "    if: github.base_ref != 'main'\n", &[]),
        (BOTH, "    if: github.head_ref != 'develop'\n", &[]),
        (
            BOTH,
            "    if: github.event.pull_request.head.ref != 'develop'\n",
            &[],
        ),
        (
            BOTH,
            "    if: github.event_name == 'push' || github.head_ref != 'feature/a'\n",
            &[AGAIN],
        ),
        (BOTH, "    if: vars.DEPLOY == 'yes'\n", &[MAYBE]),
        // The request is the only run that deploys there.
        ("{pull_request: {}}", "", &[]),
        ("{push: {branches: [develop]}}", "", &[]),
        // The push can have been about other files.
        (
            "{push: {branches: [develop], paths: ['api/**']}, pull_request: {paths: ['web/**']}}",
            "",
            &[MAYBE],
        ),
    ];
    for (triggers, condition, wanted) in rows {
        let text = ship(triggers, condition);
        assert_eq!(
            said(&[(WORKFLOW, &text)], Some("develop")),
            wanted,
            "{text}"
        );
        assert_eq!(said(&[(WORKFLOW, &text)], Some("main")), [""; 0], "{text}");
        assert_eq!(said(&[(WORKFLOW, &text)], None), [""; 0], "{text}");
    }
}

#[test]
fn two_files_and_a_called_workflow_are_one_flow() {
    let push = ship("{push: {branches: [develop]}}", "");
    let request = ship("pull_request", "");
    let files = [(WORKFLOW, &*push), (OTHER, &*request)];
    assert_eq!(said(&files, Some("develop")), [AGAIN]);
    let called = "on: {workflow_call: {inputs: {place: {type: string}}}}\njobs: {ship: {environment: \"${{ inputs.place }}\"}}\n";
    let caller = |place: &str| {
        format!(
            "on: pull_request\njobs:\n  go:\n    uses: ./.github/workflows/ship.yml\n    with: {{place: {place}}}\n"
        )
    };
    let ask = |place: &str| {
        let caller = caller(place);
        let files = [
            (WORKFLOW, &*push),
            (OTHER, &*caller),
            (".github/workflows/ship.yml", called),
        ];
        said(&files, Some("develop"))
    };
    assert_eq!(ask("staging"), [MAYBE]);
    let both = caller("staging").replace("on: pull_request", &format!("on: {BOTH}"));
    let files = [(OTHER, &*both), (".github/workflows/ship.yml", called)];
    assert_eq!(said(&files, Some("develop")), [AGAIN]);
    assert_eq!(ask("qa"), [""; 0]);
    assert_eq!(ask("preview-staging"), [""; 0]);
}

#[test]
fn a_gitlab_pipeline_is_read_the_same_way() {
    let ask = |rules: &str| {
        let text = format!(
            "ship:\n  script: ./deploy.sh\n  environment: staging\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n{rules}"
        );
        said(&[(GITLAB, &text)], Some("develop"))
    };
    let request = "    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"\n";
    assert_eq!(ask(""), [""; 0]);
    assert_eq!(ask(request), [AGAIN]);
    let feature = "    - if: $CI_MERGE_REQUEST_TARGET_BRANCH_NAME == \"develop\"\n";
    assert_eq!(ask(feature), [""; 0]);
    let other = "    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\" && $CI_MERGE_REQUEST_SOURCE_BRANCH_NAME != \"develop\"\n";
    assert_eq!(ask(other), [""; 0]);
    let hidden = "    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\" && $AGAIN == \"yes\"\n";
    assert_eq!(ask(hidden), [MAYBE]);
}

#[test]
fn a_request_that_brings_something_else_is_not_refused() {
    let jobs = |api: &str, web: &str| {
        let text = format!(
            "on: {BOTH}\njobs:\n  api:\n    if: github.event_name == 'push'\n    environment: staging\n    steps: [{{run: {api}}}]\n  web:\n    if: github.event_name == 'pull_request'\n    environment: staging\n    steps: [{{run: {web}}}]\n"
        );
        said(&[(WORKFLOW, &text)], Some("develop"))
    };
    assert_eq!(jobs("./deploy.sh api", "./deploy.sh web"), [MAYBE]);
    assert_eq!(jobs("./deploy.sh api", "./deploy.sh api"), [AGAIN]);
    let tests = "on: {push: {branches: [develop]}, pull_request: {branches: [main, develop]}}\njobs: {e2e: {environment: staging, steps: [{run: npm test}]}}\n";
    assert_eq!(said(&[(WORKFLOW, tests)], Some("develop")), [MAYBE]);
    let gitlab = "e2e:\n  script: npm test\n  environment: staging\n  rules:\n    - if: $CI_COMMIT_BRANCH == \"develop\"\n    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"\n";
    assert_eq!(said(&[(GITLAB, gitlab)], Some("develop")), [MAYBE]);
}
