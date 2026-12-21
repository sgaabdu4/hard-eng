use hard_eng::decision::Found;
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage::{
    Class, JobSpec, Now, Prior, Reason, Stage, Verdict, Witness, identity, plan, trust,
};
use std::collections::BTreeMap;

const REPO: &str = "example/app";
const WORKFLOW: &str = "ci";
const TREE: &str = "tree-1";
const TASK_BASE: &str = "base-commit-0";
const PUSH_BASE: &str = "base-commit-1";
const RELEASE_BASE: &str = "release-commit-1";

fn job(name: &str, class: Class) -> JobSpec {
    JobSpec {
        name: name.into(),
        class,
        definition: format!("definition-of-{name}"),
        tools: "tool-pins-1".into(),
        scope: vec!["unit-a".into(), "unit-b".into()],
    }
}

fn now(stage: Stage, run_id: &str, base: &str) -> Now {
    Now {
        repo: REPO.into(),
        stage,
        workflow: WORKFLOW.into(),
        run_id: run_id.into(),
        tree: TREE.into(),
        base: base.into(),
        source_holds_base: true,
    }
}

fn trusted(job: &JobSpec, stage: Stage, run_id: &str, base: &str) -> Prior {
    Prior {
        witness: Witness {
            repo: REPO.into(),
            stage,
            workflow: WORKFLOW.into(),
            run_id: run_id.into(),
            job: job.name.clone(),
            tree: TREE.into(),
            head_holds_base: true,
            attempt: 1,
            newest_attempt: 1,
            job_conclusion: Outcome::Success,
            ran_steps: true,
            scope: job.scope.clone(),
        },
        found: Found::Record(Box::new(Record {
            kind: Kind::CheckJob {
                job: job.name.clone(),
            },
            writer: Writer::CiRun {
                workflow: WORKFLOW.into(),
                run_id: run_id.into(),
                attempt: 1,
            },
            subject: Subject {
                tree: TREE.into(),
                base: base.into(),
                paths: vec!["unit-a/source.txt".into()],
            },
            inputs: identity(job, TREE, base),
            result: Outcome::Success,
            evidence: Evidence::HostRun {
                url: "https://ci.example.invalid/run".into(),
            },
        })),
        scope: job.scope.clone(),
    }
}

fn priors_of(list: Vec<Prior>) -> BTreeMap<String, Vec<Prior>> {
    let mut priors: BTreeMap<String, Vec<Prior>> = BTreeMap::new();
    for prior in list {
        priors
            .entry(prior.witness.job.clone())
            .or_default()
            .push(prior);
    }
    priors
}

fn run(name: &str, why: Reason) -> Verdict {
    Verdict::Run {
        job: name.into(),
        why,
    }
}

fn covered(name: &str, run_id: &str, attempt: u32) -> Verdict {
    Verdict::Covered {
        job: name.into(),
        run_id: run_id.into(),
        attempt,
    }
}

fn release_request() -> Now {
    now(Stage::ReleaseRequest, "300", RELEASE_BASE)
}

fn base_push_prior(spec: &JobSpec) -> Prior {
    trusted(spec, Stage::BasePush, "200", PUSH_BASE)
}

fn planted(change: impl FnOnce(&mut Now, &mut JobSpec, &mut Prior)) -> Vec<Verdict> {
    let mut now = release_request();
    let mut spec = job("lint", Class::Tree);
    let mut prior = base_push_prior(&spec);
    change(&mut now, &mut spec, &mut prior);
    let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
    plan(&now, &[spec], &priors)
}

fn release_push_case(source_holds_base: bool) -> Vec<Verdict> {
    let mut now = now(Stage::ReleasePush, "400", RELEASE_BASE);
    now.source_holds_base = source_holds_base;
    let jobs = vec![
        job("lint", Class::Tree),
        job("release-source", Class::Diff),
        job("ship", Class::Production),
        job("live-look", Class::Production),
    ];
    let priors = priors_of(
        jobs.iter()
            .take(2)
            .map(|spec| trusted(spec, Stage::ReleaseRequest, "300", RELEASE_BASE))
            .collect(),
    );
    plan(&now, &jobs, &priors)
}

#[test]
fn each_stage_reads_only_the_stages_before_it() {
    assert_eq!(Stage::TaskRequest.earlier(), &[] as &[Stage]);
    assert_eq!(Stage::BasePush.earlier(), &[Stage::TaskRequest]);
    assert_eq!(
        Stage::ReleaseRequest.earlier(),
        &[Stage::TaskRequest, Stage::BasePush]
    );
    assert_eq!(
        Stage::ReleasePush.earlier(),
        &[Stage::TaskRequest, Stage::BasePush, Stage::ReleaseRequest]
    );
}

#[test]
fn a_tree_job_identity_has_no_base_and_a_diff_job_identity_has_one() {
    let tree_job = job("lint", Class::Tree);
    assert_eq!(
        identity(&tree_job, TREE, PUSH_BASE),
        identity(&tree_job, TREE, RELEASE_BASE)
    );
    let diff_job = job("lint", Class::Diff);
    assert_ne!(
        identity(&diff_job, TREE, PUSH_BASE),
        identity(&diff_job, TREE, RELEASE_BASE)
    );
}

#[test]
fn each_identity_field_changes_the_identity() {
    let first = job("lint", Class::Tree);
    let start = identity(&first, TREE, PUSH_BASE);
    let mut renamed = first.clone();
    renamed.name = "types".into();
    let mut reclassed = first.clone();
    reclassed.class = Class::Diff;
    let mut redefined = first.clone();
    redefined.definition = "definition-2".into();
    let mut repinned = first.clone();
    repinned.tools = "tool-pins-2".into();
    for other in [renamed, reclassed, redefined, repinned] {
        assert_ne!(identity(&other, TREE, PUSH_BASE), start, "{other:?}");
    }
    assert_ne!(identity(&first, "tree-2", PUSH_BASE), start);
}

#[test]
fn moving_text_between_identity_fields_changes_the_identity() {
    let mut first = job("ab", Class::Tree);
    first.definition = "c".into();
    let mut second = job("a", Class::Tree);
    second.definition = "bc".into();
    assert_ne!(
        identity(&first, TREE, PUSH_BASE),
        identity(&second, TREE, PUSH_BASE)
    );
}

#[test]
fn a_release_request_on_the_base_push_tree_covers_tree_jobs_and_runs_diff_jobs() {
    let jobs = vec![
        job("lint", Class::Tree),
        job("test", Class::Tree),
        job("release-source", Class::Diff),
    ];
    let priors = priors_of(jobs.iter().map(base_push_prior).collect());
    assert_eq!(
        plan(&release_request(), &jobs, &priors),
        vec![
            covered("lint", "200", 1),
            covered("test", "200", 1),
            run("release-source", Reason::OtherInputs),
        ]
    );
}

#[test]
fn a_release_push_on_the_release_request_tree_runs_only_production_jobs() {
    assert_eq!(
        release_push_case(true),
        vec![
            covered("lint", "300", 1),
            covered("release-source", "300", 1),
            run("ship", Reason::LiveJob),
            run("live-look", Reason::LiveJob),
        ]
    );
}

#[test]
fn a_base_push_on_the_task_request_tree_covers_tree_jobs() {
    let jobs = vec![job("lint", Class::Tree), job("test", Class::Tree)];
    let priors = priors_of(
        jobs.iter()
            .map(|spec| trusted(spec, Stage::TaskRequest, "100", TASK_BASE))
            .collect(),
    );
    assert_eq!(
        plan(&now(Stage::BasePush, "200", PUSH_BASE), &jobs, &priors),
        vec![covered("lint", "100", 1), covered("test", "100", 1)]
    );
}

#[test]
fn a_job_with_no_earlier_record_runs() {
    let jobs = vec![job("lint", Class::Tree)];
    assert_eq!(
        plan(&release_request(), &jobs, &BTreeMap::new()),
        vec![run("lint", Reason::NoPrior)]
    );
}

#[test]
fn a_changed_job_definition_runs_again() {
    assert_eq!(
        planted(|_, spec, _| spec.definition = "definition-2".into()),
        vec![run("lint", Reason::OtherInputs)]
    );
}

#[test]
fn a_changed_tool_pin_runs_again() {
    assert_eq!(
        planted(|_, spec, _| spec.tools = "tool-pins-2".into()),
        vec![run("lint", Reason::OtherInputs)]
    );
}

#[test]
fn a_run_with_no_record_artifact_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.found = Found::NoArtifact),
        vec![run("lint", Reason::NoRecord)]
    );
}

#[test]
fn a_live_job_with_a_trusted_record_still_runs_at_its_own_stage() {
    let staging = job("preview", Class::Staging);
    let production = job("ship", Class::Production);
    let cases = [
        (Stage::BasePush, staging.clone()),
        (Stage::TaskRequest, staging),
        (Stage::ReleasePush, production),
    ];
    for (stage, spec) in cases {
        let earlier = Stage::TaskRequest;
        let prior = trusted(&spec, earlier, "50", PUSH_BASE);
        assert_eq!(
            plan(
                &now(stage, "500", PUSH_BASE),
                std::slice::from_ref(&spec),
                &priors_of(vec![prior])
            ),
            vec![run(&spec.name, Reason::LiveJob)],
            "{stage:?}"
        );
    }
}

#[test]
fn the_baseline_record_is_trusted() {
    let spec = job("lint", Class::Tree);
    assert_eq!(
        trust(&release_request(), &spec, &base_push_prior(&spec)),
        Ok(())
    );
    assert_eq!(planted(|_, _, _| {}), vec![covered("lint", "200", 1)]);
}

#[test]
fn each_reason_has_its_own_word() {
    let reasons = [
        Reason::NoPrior,
        Reason::BaseNotInSource,
        Reason::OtherRepository,
        Reason::SameStage,
        Reason::CurrentRun,
        Reason::OtherWorkflow,
        Reason::OtherJob,
        Reason::OtherTree,
        Reason::OlderAttempt,
        Reason::NotSuccess,
        Reason::HeadLacksBase,
        Reason::NoWork,
        Reason::NoRecord,
        Reason::RecordExpired,
        Reason::RecordUnreadable,
        Reason::RecordAmbiguous,
        Reason::ForgedWriter,
        Reason::OtherRun,
        Reason::OtherInputs,
        Reason::ScopeNotHeld,
        Reason::StoreHit,
        Reason::LiveJob,
        Reason::StagingOnRelease,
        Reason::ProductionOffRelease,
    ];
    let words: std::collections::BTreeSet<&str> = reasons.iter().map(Reason::word).collect();
    assert_eq!(words.len(), reasons.len());
}

#[test]
fn a_push_run_needs_no_head_base_fact() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.head_holds_base = false),
        vec![covered("lint", "200", 1)]
    );
}
