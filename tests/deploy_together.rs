use hard_eng::deploy_start::{self, MIXED, Project};
use std::collections::BTreeMap;

const WORKFLOW: &str = ".github/workflows/deploy.yml";
const MIX: &str = "two runs deploy to `staging` at once";
const MAYBE: &str = "? two runs deploy to `staging` at once";
const STOPS: &str = "a newer run stops a deploy to `staging`";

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
    let refused = judged.refused.iter().filter(|it| it.rule == MIXED);
    let unknown = judged.unknown.iter().filter(|it| it.rule == MIXED);
    let refused = refused.map(|it| it.by.clone());
    refused
        .chain(unknown.map(|it| format!("? {}", it.by)))
        .collect()
}

/// A deploy to `place` with a test after it in the same run.
fn chain(triggers: &str, head: &str, job: &str, place: &str) -> String {
    format!(
        "on: {triggers}\n{head}jobs:\n  ship:\n    environment: {place}\n{job}    steps: [{{run: ./deploy.sh}}]\n  smoke:\n    needs: ship\n    steps: [{{run: ./smoke.sh}}]\n"
    )
}

const MAYBE_STOPS: &str = "? a newer run stops a deploy to `staging`";

const DEVELOP: &str = "{push: {branches: [develop]}}";

#[test]
fn a_shared_place_needs_one_group_for_the_whole_run() {
    let rows: [(&str, &str, &str, &[&str]); 22] = [
        (DEVELOP, "", "", &[MIX]),
        (DEVELOP, "concurrency: staging\n", "", &[]),
        (
            DEVELOP,
            "concurrency: {group: staging, cancel-in-progress: false}\n",
            "",
            &[],
        ),
        (
            DEVELOP,
            "concurrency: {group: staging, cancel-in-progress: true}\n",
            "",
            &[STOPS],
        ),
        (
            DEVELOP,
            "concurrency: {group: \"${{ github.workflow }}-${{ github.ref }}\"}\n",
            "",
            &[],
        ),
        (
            DEVELOP,
            "concurrency: \"staging-${{ github.run_id }}\"\n",
            "",
            &[MIX],
        ),
        (
            DEVELOP,
            "concurrency: \"staging-${{ github.sha }}\"\n",
            "",
            &[MIX],
        ),
        (
            DEVELOP,
            "concurrency: \"staging-${{ github.head_ref || github.run_id }}\"\n",
            "",
            &[MIX],
        ),
        (
            DEVELOP,
            "concurrency: \"staging-${{ vars.PLACE }}\"\n",
            "",
            &[MAYBE],
        ),
        (
            "{push: {branches: [develop, qa]}}",
            "concurrency: \"${{ github.ref }}\"\n",
            "",
            &[MIX],
        ),
        (
            "{push: {branches: [develop, qa]}}",
            "concurrency: \"${{ github.workflow }}\"\n",
            "",
            &[],
        ),
        (
            "pull_request",
            "concurrency: \"${{ github.ref }}\"\n",
            "",
            &[MIX],
        ),
        (
            "pull_request",
            "concurrency: \"${{ github.event.number }}\"\n",
            "",
            &[MIX],
        ),
        // The test after the deploy is outside of the group of the job.
        (DEVELOP, "", "    concurrency: staging\n", &[MAYBE]),
        (
            "{push: {branches: [develop]}, pull_request: {}}",
            "concurrency: {group: \"${{ github.ref }}\", cancel-in-progress: \"${{ github.event_name == 'pull_request' }}\"}\n",
            "    if: github.event_name == 'push'\n",
            &[],
        ),
        (
            "{push: {branches: [develop]}, pull_request: {}}",
            "concurrency: {group: a, cancel-in-progress: \"${{ github.event_name == 'push' }}\"}\n",
            "    if: github.event_name == 'push'\n",
            &[STOPS],
        ),
        ("workflow_dispatch", "", "", &[MIX]),
        (DEVELOP, "", "    if: false\n", &[]),
        // What the files do not tell gives a line.
        (DEVELOP, "", "    if: vars.DEPLOY\n", &[MAYBE]),
        (
            DEVELOP,
            "concurrency: {group: a, cancel-in-progress: true}\n",
            "    if: vars.DEPLOY\n",
            &[MAYBE_STOPS],
        ),
        (
            DEVELOP,
            "concurrency: {group: a, cancel-in-progress: \"${{ vars.STOP == 'yes' }}\"}\n",
            "",
            &[MAYBE_STOPS],
        ),
        (
            "{push: {tags: ['v*']}}",
            "concurrency: \"${{ github.ref }}\"\n",
            "",
            &[MIX],
        ),
    ];
    for (triggers, head, job, wanted) in rows {
        let text = chain(triggers, head, job, "staging");
        assert_eq!(said(&[(WORKFLOW, &text)], Some("main")), wanted, "{text}");
    }
}

#[test]
fn only_a_place_that_all_changes_share_counts() {
    let ask = |place: &str| said(&[(WORKFLOW, &chain(DEVELOP, "", "", place))], None).len();
    for place in [
        "staging",
        "production",
        "web-qa",
        "app-develop",
        "{name: Staging}",
        "\"${{ 'dev' }}\"",
    ] {
        assert_eq!(ask(place), 1, "{place}");
    }
    for place in [
        "github-pages",
        "preview-staging",
        "\"pr-${{ github.ref }}\"",
        "\"${{ vars.PLACE }}\"",
    ] {
        assert_eq!(ask(place), 0, "{place}");
    }
}

#[test]
fn a_group_of_the_job_a_caller_or_a_called_workflow_counts() {
    let single = "on: {push: {branches: [develop]}}\njobs:\n  ship:\n    environment: staging\n    concurrency: staging\n";
    assert_eq!(said(&[(WORKFLOW, single)], None), [""; 0]);
    let called = "on: {workflow_call: {inputs: {place: {type: string}}}}\njobs: {ship: {environment: \"${{ inputs.place }}\"}}\n";
    let caller = |head: &str, job: &str| {
        format!(
            "on: {DEVELOP}\n{head}jobs:\n  go:\n    uses: ./{WORKFLOW}\n    with: {{place: staging}}\n{job}"
        )
    };
    let ask = |called: &str, caller: &str| {
        said(
            &[(WORKFLOW, called), (".github/workflows/ci.yml", caller)],
            None,
        )
    };
    assert_eq!(ask(called, &caller("", "")), [MIX]);
    assert_eq!(ask(called, &caller("concurrency: a\n", "")), [""; 0]);
    assert_eq!(ask(called, &caller("", "    concurrency: a\n")), [""; 0]);
    let own = format!("concurrency: a\n{called}");
    assert_eq!(ask(&own, &caller("", "")), [""; 0]);
    let more = caller("", "  smoke: {needs: go}\n");
    assert_eq!(ask(&own, &more), [MAYBE]);
}

#[test]
fn a_workflow_that_calls_itself_with_a_longer_input_each_time_comes_to_an_end() {
    let calls = ["a", "b", "c", "d"].map(|more| {
        format!(
            "  {more}:\n    uses: ./{WORKFLOW}\n    with: {{place: \"${{{{ inputs.place }}}}{more}\"}}\n"
        )
    });
    let again = "on: {push: {branches: [develop]}, workflow_call: {inputs: {place: {type: string}}}}\njobs:\n  ship: {environment: staging}\n"
        .to_owned()
        + &calls.concat();
    assert_eq!(said(&[(WORKFLOW, &again)], None), [MIX]);
}

#[test]
fn a_job_that_shows_no_deploy_is_not_refused() {
    let ask = |triggers: &str, head: &str, job: &str| {
        let text =
            format!("on: {triggers}\n{head}jobs:\n  checks:\n    environment: staging\n{job}");
        said(&[(WORKFLOW, &text)], None)
    };
    let usual = "concurrency: {group: \"ci-${{ github.ref }}\", cancel-in-progress: true}\n";
    let tests = "    steps: [{run: npm test}]\n";
    assert_eq!(ask("pull_request", "", tests), [MAYBE]);
    assert_eq!(ask("pull_request", usual, tests), [MAYBE_STOPS]);
    assert_eq!(
        ask(DEVELOP, "", "    steps: [{run: terraform plan}]\n"),
        [MAYBE]
    );
    assert_eq!(
        ask(DEVELOP, "", "    steps: [{uses: acme/deploy@v1}]\n"),
        [MIX]
    );
    assert_eq!(ask(DEVELOP, "", "    name: Deploy\n"), [MIX]);
    for usual in [
        "{run: uv sync --frozen}, {run: uv run pytest}",
        "{run: cargo test --release}",
        "{uses: azure/setup-helm@v4}, {run: helm lint chart}",
        "{run: dotnet publish -o out}, {run: dotnet test}",
        "{name: Check the deployment settings, run: npm test}",
        "{run: npx prisma db push}",
    ] {
        let steps = format!("    steps: [{usual}]\n");
        assert_eq!(ask("pull_request", "", &steps), [MAYBE], "{usual}");
    }
    let secrets = |steps: &str| {
        let text = format!(
            "on: {DEVELOP}\njobs:\n  checks:\n    environment: {{name: staging, deployment: false}}\n    steps: [{{run: {steps}}}]\n"
        );
        said(&[(WORKFLOW, &text)], None)
    };
    assert_eq!(secrets("npm test"), [""; 0]);
    assert_eq!(secrets("./deploy.sh"), [MIX]);
}

#[test]
fn a_step_that_deploys_counts_in_the_runs_that_reach_it() {
    let text = "on: {push: {branches: [develop]}, pull_request: {}}\nconcurrency: {group: \"${{ github.event_name }}\", cancel-in-progress: \"${{ github.event_name == 'pull_request' }}\"}\njobs:\n  checks:\n    environment: staging\n    steps: [{run: npm test}, {run: ./deploy.sh, if: \"github.event_name == 'push'\"}]\n";
    assert_eq!(said(&[(WORKFLOW, text)], None), [""; 0]);
    let hidden = text.replace("github.event_name == 'push'", "vars.DEPLOY");
    assert_eq!(said(&[(WORKFLOW, &hidden)], None), [MAYBE_STOPS]);
}

#[test]
fn a_group_that_holds_with_one_default_branch_only_gives_a_line() {
    let group = "concurrency: \"${{ github.ref_name == github.event.repository.default_branch && 'a' || github.run_id }}\"\n";
    let text = chain(DEVELOP, group, "", "staging");
    let ask = |base: &str| said(&[(WORKFLOW, &text)], Some(base));
    assert_eq!(ask("develop"), [MAYBE]);
    assert_eq!(ask("main"), [MIX]);
}
