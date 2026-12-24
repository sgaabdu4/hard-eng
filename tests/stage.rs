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
        key: Some(owner_key(name)),
        scope: vec!["unit-a".into(), "unit-b".into()],
    }
}

fn owner_key(name: &str) -> String {
    format!("owner-key-of-{name}")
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
            inputs: Some(identity(job, TREE, base)),
            head_holds_base: true,
            attempt: 1,
            newest_attempt: 1,
            job_conclusion: Outcome::Success,
            ran_steps: true,
            scope: Some(job.scope.clone()),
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
            inputs: owner_key(&job.name),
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

fn refused(name: &str, reason: Reason) -> Verdict {
    Verdict::Refused {
        job: name.into(),
        reason,
    }
}

fn release_request() -> Now {
    now(Stage::ReleaseRequest, "300", RELEASE_BASE)
}

fn base_push_prior(spec: &JobSpec) -> Prior {
    trusted(spec, Stage::BasePush, "200", PUSH_BASE)
}

fn attempt_of(spec: &JobSpec, attempt: u32, newest: u32, passed: bool) -> Prior {
    let mut prior = base_push_prior(spec);
    prior.witness.attempt = attempt;
    prior.witness.newest_attempt = newest;
    let result = if passed {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    prior.witness.job_conclusion = result;
    if let Found::Record(record) = &mut prior.found {
        record.result = result;
        record.writer = Writer::CiRun {
            workflow: WORKFLOW.into(),
            run_id: "200".into(),
            attempt,
        };
    }
    prior
}

fn every_order(entries: [Prior; 3]) -> Vec<Vec<Prior>> {
    [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ]
    .iter()
    .map(|order| order.iter().map(|&index| entries[index].clone()).collect())
    .collect()
}

fn with_found(mut prior: Prior, found: Found) -> Prior {
    prior.found = found;
    prior
}

fn verdict_words(verdicts: &[Verdict]) -> Vec<String> {
    verdicts
        .iter()
        .map(|verdict| match verdict {
            Verdict::Run { job, why } => format!("{job}: run {}", why.word()),
            Verdict::Covered {
                job,
                run_id,
                attempt,
            } => format!("{job}: covered by {run_id} attempt {attempt}"),
            Verdict::Refused { job, reason } => format!("{job}: refused {}", reason.word()),
        })
        .collect()
}

fn rehash(now: &Now, spec: &JobSpec, prior: &mut Prior) {
    prior.witness.inputs = Some(identity(spec, &now.tree, &now.base));
}

fn change_record(prior: &mut Prior, change: impl FnOnce(&mut Record)) {
    if let Found::Record(record) = &mut prior.found {
        change(record);
    }
}

fn beside_a_trusted_run(
    change: impl FnOnce(&mut Now, &mut JobSpec, &mut Prior),
) -> Vec<Vec<String>> {
    let mut now = release_request();
    let mut spec = job("lint", Class::Tree);
    let mut prior = base_push_prior(&spec);
    change(&mut now, &mut spec, &mut prior);
    let cover = trusted(&spec, Stage::TaskRequest, "100", &now.base.clone());
    [vec![prior.clone(), cover.clone()], vec![cover, prior]]
        .into_iter()
        .map(|list| {
            let priors = BTreeMap::from([(spec.name.clone(), list)]);
            verdict_words(&plan(&now, std::slice::from_ref(&spec), &priors))
        })
        .collect()
}

fn planted(change: impl FnOnce(&mut Now, &mut JobSpec, &mut Prior)) -> Vec<Verdict> {
    let mut now = release_request();
    let mut spec = job("lint", Class::Tree);
    let mut prior = base_push_prior(&spec);
    change(&mut now, &mut spec, &mut prior);
    let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
    plan(&now, &[spec], &priors)
}

fn planted_record(change: impl FnOnce(&mut Record)) -> Vec<Verdict> {
    planted(|_, _, prior| {
        if let Found::Record(record) = &mut prior.found {
            change(record);
        }
    })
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
fn two_jobs_that_differ_only_in_class_have_two_identities() {
    let staging = job("live", Class::Staging);
    let production = job("live", Class::Production);
    assert_ne!(
        identity(&staging, TREE, PUSH_BASE),
        identity(&production, TREE, PUSH_BASE)
    );
}

#[test]
fn moving_text_between_identity_fields_changes_the_identity() {
    let mut first = job("lint", Class::Tree);
    first.definition = "a:b".into();
    first.tools = "c".into();
    let mut second = job("lint", Class::Tree);
    second.definition = "a".into();
    second.tools = "b:c".into();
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
fn a_record_that_names_the_owner_key_does_not_cover_other_host_inputs() {
    let release_source = job("release-source", Class::Diff);
    let prior = base_push_prior(&release_source);
    assert_eq!(
        plan(
            &release_request(),
            std::slice::from_ref(&release_source),
            &priors_of(vec![prior])
        ),
        vec![run("release-source", Reason::OtherInputs)]
    );
    let changes: [fn(&mut JobSpec); 2] = [
        |spec| spec.definition = "definition-2".into(),
        |spec| spec.tools = "tool-pins-2".into(),
    ];
    for change in changes {
        assert_eq!(
            planted(|_, spec, _| change(spec)),
            vec![run("lint", Reason::OtherInputs)]
        );
    }
}

#[test]
fn a_record_whose_inputs_disagree_with_the_host_runs_again() {
    assert_eq!(
        planted_record(|record| record.inputs = "other-identity".into()),
        vec![run("lint", Reason::OtherInputs)]
    );
}

#[test]
fn a_record_that_names_the_host_side_identity_and_not_the_owner_key_runs_again() {
    for class in [Class::Tree, Class::Diff] {
        let words = planted(|now, spec, prior| {
            spec.class = class;
            rehash(now, spec, prior);
            let host_side = identity(spec, &now.tree, &now.base);
            change_record(prior, |record| {
                record.inputs = host_side;
                record.subject.base = now.base.clone();
            });
        });
        assert_eq!(words, vec![run("lint", Reason::OtherInputs)], "{class:?}");
    }
}

#[test]
fn a_job_whose_owner_gives_no_key_runs() {
    assert_eq!(
        planted(|_, spec, _| spec.key = None),
        vec![run("lint", Reason::InputsUnknown)]
    );
}

#[test]
fn host_inputs_that_the_host_cannot_give_run_the_job() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.inputs = None),
        vec![run("lint", Reason::InputsUnknown)]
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
    let staging = job("live-check", Class::Staging);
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
        Reason::OtherBase,
        Reason::OlderAttempt,
        Reason::ZeroAttempt,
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
        Reason::InputsUnknown,
        Reason::ScopeNotHeld,
        Reason::ScopeUnknown,
        Reason::EmptyScope,
        Reason::EmptyFact,
        Reason::JobKeyMismatch,
        Reason::StoreHit,
        Reason::LiveJob,
        Reason::StagingOnRelease,
        Reason::ProductionOffRelease,
    ];
    let words: std::collections::BTreeSet<&str> = reasons.iter().map(Reason::word).collect();
    assert_eq!(words.len(), reasons.len());
}

type WitnessChange = fn(&mut Witness);

#[test]
fn a_record_alone_cannot_cover_when_one_host_fact_is_wrong() {
    let spec = job("lint", Class::Tree);
    let release_push = now(Stage::ReleasePush, "400", RELEASE_BASE);
    let decide = |change: fn(&mut Witness)| {
        let mut prior = trusted(&spec, Stage::ReleaseRequest, "300", RELEASE_BASE);
        change(&mut prior.witness);
        let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
        plan(&release_push, std::slice::from_ref(&spec), &priors)
    };
    assert_eq!(decide(|_| {}), vec![covered("lint", "300", 1)]);
    let rows: [(&str, WitnessChange); 16] = [
        ("repo", |w| w.repo = "example/other".into()),
        ("stage", |w| w.stage = Stage::ReleasePush),
        ("workflow", |w| w.workflow = "other".into()),
        ("run", |w| w.run_id = "400".into()),
        ("job", |w| w.job = "types".into()),
        ("tree", |w| w.tree = "tree-2".into()),
        ("inputs unknown", |w| w.inputs = None),
        ("inputs", |w| w.inputs = Some("other-identity".into())),
        ("head held base", |w| w.head_holds_base = false),
        ("attempt", |w| w.attempt = 2),
        ("newest attempt", |w| w.newest_attempt = 2),
        ("zero attempt", |w| w.attempt = 0),
        ("conclusion", |w| w.job_conclusion = Outcome::Failure),
        ("ran steps", |w| w.ran_steps = false),
        ("scope unknown", |w| w.scope = None),
        ("scope", |w| w.scope = Some(vec!["unit-a".into()])),
    ];
    for (fact, change) in rows {
        let verdicts = decide(change);
        assert!(
            matches!(verdicts.as_slice(), [Verdict::Run { .. }]),
            "{fact}: {verdicts:?}"
        );
    }
}

#[test]
fn a_repository_name_that_differs_only_in_ascii_case_is_the_same_repository() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.repo = "Example/App".into()),
        vec![covered("lint", "200", 1)]
    );
}

type PlantedChange = fn(&mut Now, &mut JobSpec, &mut Prior);

fn as_diff_over_an_empty_base(now: &mut Now, spec: &mut JobSpec, prior: &mut Prior) {
    spec.class = Class::Diff;
    now.base = String::new();
    prior.witness.inputs = Some(identity(spec, TREE, ""));
}

#[test]
fn an_empty_required_fact_runs_the_job() {
    let rows: [(&str, PlantedChange); 16] = [
        ("wanted repository", |now, _, _| now.repo = String::new()),
        ("wanted workflow", |now, _, _| now.workflow = String::new()),
        ("wanted run id", |now, _, _| now.run_id = String::new()),
        ("wanted tree", |now, _, _| now.tree = String::new()),
        ("wanted job", |_, spec, _| spec.name = String::new()),
        ("wanted scope entry", |_, spec, _| {
            spec.scope.push(String::new())
        }),
        ("diff base on both sides", as_diff_over_an_empty_base),
        ("host repository", |_, _, prior| {
            prior.witness.repo = String::new()
        }),
        ("host workflow", |_, _, prior| {
            prior.witness.workflow = String::new()
        }),
        ("host run id", |_, _, prior| {
            prior.witness.run_id = String::new()
        }),
        ("host job", |_, _, prior| prior.witness.job = String::new()),
        ("host tree", |_, _, prior| {
            prior.witness.tree = String::new()
        }),
        ("host scope entry", |_, _, prior| {
            if let Some(scope) = &mut prior.witness.scope {
                scope.push(String::new());
            }
        }),
        ("both repositories", |now, _, prior| {
            now.repo = String::new();
            prior.witness.repo = String::new();
        }),
        ("both workflows", |now, _, prior| {
            now.workflow = String::new();
            prior.witness.workflow = String::new();
            if let Found::Record(record) = &mut prior.found {
                record.writer = Writer::CiRun {
                    workflow: String::new(),
                    run_id: "200".into(),
                    attempt: 1,
                };
            }
        }),
        ("one empty scope unit everywhere", |_, spec, prior| {
            spec.scope = vec![String::new()];
            prior.witness.scope = Some(vec![String::new()]);
            prior.scope = vec![String::new()];
        }),
    ];
    for (fact, change) in rows {
        assert_eq!(
            planted(change),
            vec![run(
                if fact == "wanted job" { "" } else { "lint" },
                Reason::EmptyFact
            )],
            "{fact}"
        );
    }
}

#[test]
fn an_empty_field_of_any_type_runs_the_job_beside_a_trusted_run() {
    let rows: [(&str, PlantedChange); 32] = [
        ("now repository", |now, _, _| now.repo = String::new()),
        ("now workflow", |now, _, _| now.workflow = String::new()),
        ("now run id", |now, _, _| now.run_id = String::new()),
        ("now tree", |now, _, _| now.tree = String::new()),
        ("job name", |_, spec, _| spec.name = String::new()),
        ("job definition, Tree (review 1)", |now, spec, prior| {
            spec.definition = String::new();
            rehash(now, spec, prior);
        }),
        ("job definition, Diff (review 1)", |now, spec, prior| {
            spec.class = Class::Diff;
            spec.definition = String::new();
            rehash(now, spec, prior);
        }),
        ("job tools, Tree (review 1)", |now, spec, prior| {
            spec.tools = String::new();
            rehash(now, spec, prior);
        }),
        ("job tools, Diff (review 1)", |now, spec, prior| {
            spec.class = Class::Diff;
            spec.tools = String::new();
            rehash(now, spec, prior);
        }),
        ("job key on both sides", |_, spec, prior| {
            spec.key = Some(String::new());
            change_record(prior, |record| record.inputs = String::new());
        }),
        ("job scope entry", |_, spec, _| {
            spec.scope.push(String::new())
        }),
        ("base of a Diff job", |now, spec, prior| {
            spec.class = Class::Diff;
            now.base = String::new();
            rehash(now, spec, prior);
        }),
        ("host repository (review 2)", |_, _, prior| {
            prior.witness.repo = String::new()
        }),
        ("host workflow (review 2)", |_, _, prior| {
            prior.witness.workflow = String::new()
        }),
        ("host run id (review 2)", |_, _, prior| {
            prior.witness.run_id = String::new()
        }),
        ("host job", |_, _, prior| prior.witness.job = String::new()),
        ("host tree (review 2)", |_, _, prior| {
            prior.witness.tree = String::new()
        }),
        ("host inputs", |_, _, prior| {
            prior.witness.inputs = Some(String::new())
        }),
        ("host scope entry (review 2)", |_, _, prior| {
            if let Some(scope) = &mut prior.witness.scope {
                scope.push(String::new());
            }
        }),
        (
            "run-written scope unit-a, unit-b and empty (review 1)",
            |_, _, prior| prior.scope = vec!["unit-a".into(), "unit-b".into(), String::new()],
        ),
        ("record job", |_, _, prior| {
            change_record(prior, |record| {
                record.kind = Kind::CheckJob { job: String::new() }
            })
        }),
        ("record review target", |_, _, prior| {
            change_record(prior, |record| {
                record.kind = Kind::Review {
                    target: String::new(),
                }
            })
        }),
        ("record approval act", |_, _, prior| {
            change_record(prior, |record| {
                record.kind = Kind::Approval { act: String::new() }
            })
        }),
        ("record writer workflow", |_, _, prior| {
            change_record(prior, |record| {
                record.writer = Writer::CiRun {
                    workflow: String::new(),
                    run_id: "200".into(),
                    attempt: 1,
                }
            })
        }),
        ("record writer run id", |_, _, prior| {
            change_record(prior, |record| {
                record.writer = Writer::CiRun {
                    workflow: WORKFLOW.into(),
                    run_id: String::new(),
                    attempt: 1,
                }
            })
        }),
        ("record writer login", |_, _, prior| {
            change_record(prior, |record| {
                record.writer = Writer::Person {
                    login: String::new(),
                }
            })
        }),
        ("record tree", |_, _, prior| {
            change_record(prior, |record| record.subject.tree = String::new())
        }),
        ("record inputs", |_, _, prior| {
            change_record(prior, |record| record.inputs = String::new())
        }),
        ("both repositories", |now, _, prior| {
            now.repo = String::new();
            prior.witness.repo = String::new();
        }),
        ("current run id", |now, _, _| now.run_id = String::new()),
        ("one empty scope unit everywhere", |_, spec, prior| {
            spec.scope = vec![String::new()];
            prior.witness.scope = Some(vec![String::new()]);
            prior.scope = vec![String::new()];
        }),
        ("Diff base empty on both sides", as_diff_over_an_empty_base),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(field, change)| {
            let name = if field == "job name" { "" } else { "lint" };
            let expected = vec![format!("{name}: run empty-fact")];
            let got = beside_a_trusted_run(change);
            (got != [expected.clone(), expected]).then(|| format!("{field}: {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_malformed_input_runs_every_tree_and_diff_job_and_keeps_refusals() {
    let lint = job("lint", Class::Tree);
    let jobs = vec![
        lint.clone(),
        job("release-source", Class::Diff),
        job("live-setup", Class::Staging),
    ];
    let mut bad = base_push_prior(&lint);
    bad.witness.repo = String::new();
    let priors = priors_of(vec![
        bad,
        trusted(&lint, Stage::TaskRequest, "100", TASK_BASE),
    ]);
    assert_eq!(
        verdict_words(&plan(&release_request(), &jobs, &priors)),
        vec![
            "lint: run empty-fact",
            "release-source: run empty-fact",
            "live-setup: refused staging-on-release",
        ]
    );
}

#[test]
fn an_empty_field_of_another_job_or_its_observation_runs_every_job() {
    let lint = job("lint", Class::Tree);
    let mut types = job("types", Class::Tree);
    let good = priors_of(vec![base_push_prior(&lint), base_push_prior(&types)]);
    let mut types_record = base_push_prior(&types);
    types_record.witness.tree = String::new();
    let bad_observation = priors_of(vec![base_push_prior(&lint), types_record]);
    assert_eq!(
        verdict_words(&plan(
            &release_request(),
            std::slice::from_ref(&lint),
            &bad_observation
        )),
        vec!["lint: run empty-fact"]
    );
    types.definition = String::new();
    assert_eq!(
        verdict_words(&plan(&release_request(), &[lint, types], &good)),
        vec!["lint: run empty-fact", "types: run empty-fact"]
    );
}

#[test]
fn a_record_of_another_repository_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.repo = "example/other".into()),
        vec![run("lint", Reason::OtherRepository)]
    );
}

#[test]
fn the_current_run_and_an_earlier_run_of_the_same_stage_run_again() {
    assert_eq!(
        planted(|_, _, prior| {
            prior.witness.stage = Stage::ReleaseRequest;
            prior.witness.run_id = "300".into();
        }),
        vec![run("lint", Reason::SameStage)]
    );
    assert_eq!(
        planted(|_, _, prior| prior.witness.stage = Stage::ReleaseRequest),
        vec![run("lint", Reason::SameStage)]
    );
}

#[test]
fn a_record_of_a_later_stage_runs_again() {
    let spec = job("lint", Class::Tree);
    let prior = trusted(&spec, Stage::ReleaseRequest, "300", RELEASE_BASE);
    assert_eq!(
        plan(
            &now(Stage::BasePush, "200", PUSH_BASE),
            &[spec],
            &priors_of(vec![prior])
        ),
        vec![run("lint", Reason::SameStage)]
    );
}

#[test]
fn the_host_run_id_of_the_current_run_runs_again_at_an_earlier_stage() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.run_id = "300".into()),
        vec![run("lint", Reason::CurrentRun)]
    );
}

#[test]
fn a_host_run_of_another_workflow_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.workflow = "other".into()),
        vec![run("lint", Reason::OtherWorkflow)]
    );
}

#[test]
fn a_host_job_of_another_name_runs_again() {
    let spec = job("lint", Class::Tree);
    let mut prior = base_push_prior(&spec);
    prior.witness.job = "types".into();
    assert_eq!(
        trust(&release_request(), &spec, &prior),
        Err(Reason::OtherJob)
    );
    assert_eq!(
        verdict_words(&planted(|_, _, prior| prior.witness.job = "types".into())),
        vec!["lint: run job-key-mismatch"]
    );
}

#[test]
fn an_observation_under_another_jobs_key_runs_every_tree_and_diff_job() {
    let lint = job("lint", Class::Tree);
    let types = job("types", Class::Tree);
    let passed = base_push_prior(&lint);
    let failed = attempt_of(&lint, 1, 1, false);
    let ambiguous = with_found(failed.clone(), Found::Ambiguous);
    for misfiled in [failed, ambiguous] {
        let priors = BTreeMap::from([
            ("lint".to_owned(), vec![passed.clone()]),
            ("types".to_owned(), vec![misfiled]),
        ]);
        assert_eq!(
            verdict_words(&plan(
                &release_request(),
                std::slice::from_ref(&lint),
                &priors
            )),
            vec!["lint: run job-key-mismatch"]
        );
        let jobs = vec![
            lint.clone(),
            types.clone(),
            job("release-source", Class::Diff),
            job("live-setup", Class::Staging),
        ];
        assert_eq!(
            verdict_words(&plan(&release_request(), &jobs, &priors)),
            vec![
                "lint: run job-key-mismatch",
                "types: run job-key-mismatch",
                "release-source: run job-key-mismatch",
                "live-setup: refused staging-on-release",
            ]
        );
    }
}

#[test]
fn a_host_run_on_another_tree_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.tree = "tree-2".into()),
        vec![run("lint", Reason::OtherTree)]
    );
}

#[test]
fn only_the_jobs_of_the_newest_attempt_are_covered() {
    let jobs = vec![
        job("job-a", Class::Tree),
        job("job-b", Class::Tree),
        job("job-c", Class::Tree),
    ];
    let mut list = Vec::new();
    for spec in &jobs {
        let mut prior = base_push_prior(spec);
        prior.witness.newest_attempt = 2;
        if spec.name == "job-a" {
            prior.witness.attempt = 2;
            if let Found::Record(record) = &mut prior.found {
                record.writer = Writer::CiRun {
                    workflow: WORKFLOW.into(),
                    run_id: "200".into(),
                    attempt: 2,
                };
            }
        }
        list.push(prior);
    }
    assert_eq!(
        plan(&release_request(), &jobs, &priors_of(list)),
        vec![
            covered("job-a", "200", 2),
            run("job-b", Reason::OlderAttempt),
            run("job-c", Reason::OlderAttempt),
        ]
    );
}

#[test]
fn a_host_job_of_an_older_attempt_runs_again_when_its_record_names_the_newest() {
    assert_eq!(
        planted(|_, _, prior| {
            prior.witness.newest_attempt = 2;
            if let Found::Record(record) = &mut prior.found {
                record.writer = Writer::CiRun {
                    workflow: WORKFLOW.into(),
                    run_id: "200".into(),
                    attempt: 2,
                };
            }
        }),
        vec![run("lint", Reason::OlderAttempt)]
    );
}

#[test]
fn an_attempt_of_zero_in_any_field_runs_the_job() {
    let with_attempts = |host: u32, newest: u32, written: u32| {
        planted(|_, _, prior| {
            prior.witness.attempt = host;
            prior.witness.newest_attempt = newest;
            if let Found::Record(record) = &mut prior.found {
                record.writer = Writer::CiRun {
                    workflow: WORKFLOW.into(),
                    run_id: "200".into(),
                    attempt: written,
                };
            }
        })
    };
    for (host, newest, written) in [(0, 1, 1), (1, 0, 1), (1, 1, 0), (0, 0, 0)] {
        assert_eq!(
            with_attempts(host, newest, written),
            vec![run("lint", Reason::ZeroAttempt)],
            "{host} {newest} {written}"
        );
    }
}

#[test]
fn a_zero_attempt_of_another_job_makes_the_whole_run_unusable() {
    let lint = job("lint", Class::Tree);
    let mut build = base_push_prior(&job("build", Class::Tree));
    build.witness.attempt = 0;
    let priors = BTreeMap::from([
        ("build".to_owned(), vec![build]),
        ("lint".to_owned(), vec![attempt_of(&lint, 1, 1, true)]),
    ]);
    assert_eq!(
        plan(&release_request(), std::slice::from_ref(&lint), &priors),
        vec![run("lint", Reason::ZeroAttempt)]
    );
}

#[test]
fn a_failed_or_cancelled_host_job_runs_again() {
    for conclusion in [Outcome::Failure, Outcome::Cancelled] {
        assert_eq!(
            planted(|_, _, prior| prior.witness.job_conclusion = conclusion),
            vec![run("lint", Reason::NotSuccess)],
            "{conclusion:?}"
        );
    }
}

#[test]
fn a_host_job_that_did_not_run_its_steps_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.ran_steps = false),
        vec![run("lint", Reason::NoWork)]
    );
}

#[test]
fn a_request_run_whose_head_lacked_its_base_runs_again() {
    let spec = job("lint", Class::Tree);
    let requests = [
        (
            now(Stage::BasePush, "200", PUSH_BASE),
            Stage::TaskRequest,
            "100",
            TASK_BASE,
        ),
        (
            now(Stage::ReleasePush, "400", RELEASE_BASE),
            Stage::ReleaseRequest,
            "300",
            RELEASE_BASE,
        ),
    ];
    for (current, stage, run_id, base) in requests {
        for (held, verdict) in [
            (true, covered("lint", run_id, 1)),
            (false, run("lint", Reason::HeadLacksBase)),
        ] {
            let mut prior = trusted(&spec, stage, run_id, base);
            prior.witness.head_holds_base = held;
            let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
            assert_eq!(
                plan(&current, std::slice::from_ref(&spec), &priors),
                vec![verdict],
                "{stage:?}"
            );
        }
    }
}

#[test]
fn the_first_trusted_prior_covers_and_else_the_first_reason_is_given() {
    let spec = job("lint", Class::Tree);
    let release_push = now(Stage::ReleasePush, "400", RELEASE_BASE);
    let mut other_tree = trusted(&spec, Stage::ReleaseRequest, "300", RELEASE_BASE);
    other_tree.witness.tree = "tree-2".into();
    let mut other_repo = trusted(&spec, Stage::TaskRequest, "100", TASK_BASE);
    other_repo.witness.repo = "example/other".into();
    let trusted_push = trusted(&spec, Stage::BasePush, "200", PUSH_BASE);
    for (list, verdict) in [
        (
            vec![other_tree.clone(), trusted_push],
            covered("lint", "200", 1),
        ),
        (vec![other_tree, other_repo], run("lint", Reason::OtherTree)),
    ] {
        let priors = BTreeMap::from([(spec.name.clone(), list)]);
        assert_eq!(
            plan(&release_push, std::slice::from_ref(&spec), &priors),
            vec![verdict]
        );
    }
}

#[test]
fn a_push_run_needs_no_head_base_fact() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.head_holds_base = false),
        vec![covered("lint", "200", 1)]
    );
}

#[test]
fn an_expired_unreadable_or_ambiguous_record_runs_again() {
    let cases = [
        (Found::Expired, Reason::RecordExpired),
        (
            Found::Unreadable("bad bytes".into()),
            Reason::RecordUnreadable,
        ),
        (Found::Ambiguous, Reason::RecordAmbiguous),
    ];
    for (found, reason) in cases {
        assert_eq!(
            planted(|_, _, prior| prior.found = found),
            vec![run("lint", reason)]
        );
    }
}

#[test]
fn the_newest_attempt_of_a_run_is_the_largest_that_any_observation_names() {
    let lint = job("lint", Class::Tree);
    let types = job("types", Class::Tree);
    let decide = |lists: Vec<(&str, Vec<Prior>)>| {
        let priors: BTreeMap<String, Vec<Prior>> = lists
            .into_iter()
            .map(|(name, list)| (name.to_owned(), list))
            .collect();
        plan(&release_request(), std::slice::from_ref(&lint), &priors)
    };
    let old_pass = attempt_of(&lint, 1, 1, true);
    let new_fail = attempt_of(&lint, 2, 2, false);
    assert_eq!(
        decide(vec![("lint", vec![old_pass.clone(), new_fail.clone()])]),
        vec![run("lint", Reason::OlderAttempt)]
    );
    assert_eq!(
        decide(vec![("lint", vec![new_fail, old_pass.clone()])]),
        vec![run("lint", Reason::NotSuccess)]
    );
    let old_fail = attempt_of(&lint, 1, 1, false);
    let new_pass = attempt_of(&lint, 2, 2, true);
    for list in [
        vec![old_fail.clone(), new_pass.clone()],
        vec![new_pass, old_fail],
    ] {
        assert_eq!(
            decide(vec![("lint", list)]),
            vec![covered("lint", "200", 2)]
        );
    }
    for newer in [
        attempt_of(&types, 2, 2, true),
        attempt_of(&types, 2, 1, true),
    ] {
        assert_eq!(
            decide(vec![
                ("lint", vec![old_pass.clone()]),
                ("types", vec![newer])
            ]),
            vec![run("lint", Reason::OlderAttempt)]
        );
    }
}

#[test]
fn two_records_for_one_run_attempt_and_job_run_the_job() {
    let spec = job("lint", Class::Tree);
    let passed = base_push_prior(&spec);
    let mut failed = passed.clone();
    if let Found::Record(record) = &mut failed.found {
        record.result = Outcome::Failure;
    }
    for list in [
        vec![failed.clone(), passed.clone()],
        vec![passed.clone(), failed],
        vec![passed.clone(), passed],
    ] {
        let priors = BTreeMap::from([(spec.name.clone(), list)]);
        assert_eq!(
            plan(&release_request(), std::slice::from_ref(&spec), &priors),
            vec![run("lint", Reason::RecordAmbiguous)]
        );
    }
}

#[test]
fn two_records_and_the_readers_ambiguous_form_give_one_verdict() {
    let spec = job("lint", Class::Tree);
    let passed = base_push_prior(&spec);
    let failed = attempt_of(&spec, 1, 1, false);
    let other_run = trusted(&spec, Stage::TaskRequest, "100", TASK_BASE);
    let ambiguous = with_found(passed.clone(), Found::Ambiguous);
    let mut no_artifact = with_found(passed.clone(), Found::NoArtifact);
    no_artifact.witness.run_id = "150".into();
    let cases = [
        (
            "passed and failed",
            [passed.clone(), failed, other_run.clone()],
        ),
        ("two passed", [passed.clone(), passed, other_run.clone()]),
        ("ambiguous", [ambiguous, other_run, no_artifact]),
    ];
    for (case, entries) in cases {
        for list in every_order(entries) {
            let priors = BTreeMap::from([(spec.name.clone(), list)]);
            assert_eq!(
                plan(&release_request(), std::slice::from_ref(&spec), &priors),
                vec![run("lint", Reason::RecordAmbiguous)],
                "{case}"
            );
        }
    }
}

#[test]
fn duplicates_that_are_not_neighbours_run_the_job() {
    let spec = job("lint", Class::Tree);
    let duplicate = base_push_prior(&spec);
    let list = vec![
        duplicate.clone(),
        trusted(&spec, Stage::TaskRequest, "100", TASK_BASE),
        duplicate,
    ];
    let priors = BTreeMap::from([(spec.name.clone(), list)]);
    assert_eq!(
        plan(&release_request(), std::slice::from_ref(&spec), &priors),
        vec![run("lint", Reason::RecordAmbiguous)]
    );
}

#[test]
fn only_earlier_records_of_the_job_count_as_duplicates() {
    let spec = job("lint", Class::Tree);
    let cover = trusted(&spec, Stage::TaskRequest, "100", TASK_BASE);
    let mut filler = with_found(base_push_prior(&spec), Found::NoArtifact);
    filler.witness.run_id = "150".into();
    let current_run = trusted(&spec, Stage::ReleaseRequest, "300", RELEASE_BASE);
    let same_stage = trusted(&spec, Stage::ReleaseRequest, "290", RELEASE_BASE);
    let later_stage = trusted(&spec, Stage::ReleasePush, "400", RELEASE_BASE);
    let no_artifact = with_found(base_push_prior(&spec), Found::NoArtifact);
    let mut other_job = base_push_prior(&spec);
    other_job.witness.job = "types".into();
    let mut current_run_id = base_push_prior(&spec);
    current_run_id.witness.run_id = "300".into();
    let covered_by_100 = "lint: covered by 100 attempt 1";
    let cases = [
        ("current run", current_run, covered_by_100),
        (
            "current run id at an earlier stage",
            current_run_id,
            covered_by_100,
        ),
        ("same stage", same_stage, covered_by_100),
        ("later stage", later_stage, covered_by_100),
        ("no artifact", no_artifact, covered_by_100),
        ("other job", other_job, "lint: run job-key-mismatch"),
    ];
    for (case, duplicate, expected) in cases {
        let read_form = if matches!(duplicate.found, Found::NoArtifact) {
            duplicate.clone()
        } else {
            with_found(duplicate.clone(), Found::Ambiguous)
        };
        let forms = [
            [duplicate.clone(), duplicate, cover.clone()],
            [read_form, cover.clone(), filler.clone()],
        ];
        for entries in forms {
            for list in every_order(entries) {
                let priors = BTreeMap::from([(spec.name.clone(), list)]);
                assert_eq!(
                    verdict_words(&plan(
                        &release_request(),
                        std::slice::from_ref(&spec),
                        &priors
                    )),
                    vec![expected],
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn records_of_two_attempts_or_two_jobs_of_one_run_are_not_twins() {
    let spec = job("lint", Class::Tree);
    let mut newest = base_push_prior(&spec);
    newest.witness.attempt = 2;
    newest.witness.newest_attempt = 2;
    if let Found::Record(record) = &mut newest.found {
        record.writer = Writer::CiRun {
            workflow: WORKFLOW.into(),
            run_id: "200".into(),
            attempt: 2,
        };
    }
    let mut older = base_push_prior(&spec);
    older.witness.newest_attempt = 2;
    older.witness.job_conclusion = Outcome::Failure;
    if let Found::Record(record) = &mut older.found {
        record.result = Outcome::Failure;
    }
    let mut other_job = newest.clone();
    other_job.witness.job = "types".into();
    for (list, expected) in [
        (
            vec![older, newest.clone()],
            "lint: covered by 200 attempt 2",
        ),
        (vec![other_job, newest], "lint: run job-key-mismatch"),
    ] {
        let priors = BTreeMap::from([(spec.name.clone(), list)]);
        assert_eq!(
            verdict_words(&plan(
                &release_request(),
                std::slice::from_ref(&spec),
                &priors
            )),
            vec![expected]
        );
    }
}

#[test]
fn a_record_of_another_job_runs_again() {
    assert_eq!(
        planted_record(|record| record.kind = Kind::CheckJob {
            job: "types".into()
        }),
        vec![run("lint", Reason::OtherJob)]
    );
}

#[test]
fn a_record_from_a_writer_that_is_not_the_run_runs_again() {
    assert_eq!(
        planted_record(|record| record.writer = Writer::DeveloperMachine {}),
        vec![run("lint", Reason::ForgedWriter)]
    );
    assert_eq!(
        planted_record(|record| record.writer = Writer::CiRun {
            workflow: "other".into(),
            run_id: "200".into(),
            attempt: 1,
        }),
        vec![run("lint", Reason::ForgedWriter)]
    );
    assert_eq!(
        planted_record(|record| record.writer = Writer::CiRun {
            workflow: WORKFLOW.into(),
            run_id: "201".into(),
            attempt: 1,
        }),
        vec![run("lint", Reason::OtherRun)]
    );
}

#[test]
fn a_record_attempt_other_than_the_newest_runs_again() {
    let with_attempts = |record_attempt: u32| {
        planted(|_, _, prior| {
            prior.witness.attempt = 2;
            prior.witness.newest_attempt = 2;
            if let Found::Record(record) = &mut prior.found {
                record.writer = Writer::CiRun {
                    workflow: WORKFLOW.into(),
                    run_id: "200".into(),
                    attempt: record_attempt,
                };
            }
        })
    };
    assert_eq!(with_attempts(2), vec![covered("lint", "200", 2)]);
    assert_eq!(with_attempts(1), vec![run("lint", Reason::OlderAttempt)]);
    assert_eq!(with_attempts(3), vec![run("lint", Reason::ForgedWriter)]);
}

#[test]
fn a_record_that_did_not_pass_runs_again() {
    assert_eq!(
        planted_record(|record| record.result = Outcome::Failure),
        vec![run("lint", Reason::NotSuccess)]
    );
}

#[test]
fn a_record_of_another_tree_runs_again() {
    assert_eq!(
        planted_record(|record| record.subject.tree = "tree-2".into()),
        vec![run("lint", Reason::OtherTree)]
    );
}

#[test]
fn a_diff_record_of_another_base_runs_again_though_its_inputs_are_equal() {
    let now = release_request();
    for (class, base, want) in [
        (Class::Diff, RELEASE_BASE, covered("work", "200", 1)),
        (Class::Diff, PUSH_BASE, run("work", Reason::OtherBase)),
        (Class::Tree, PUSH_BASE, covered("work", "200", 1)),
    ] {
        let spec = job("work", class);
        let mut prior = trusted(&spec, Stage::BasePush, "200", RELEASE_BASE);
        change_record(&mut prior, |record| record.subject.base = base.into());
        assert_eq!(
            plan(&now, std::slice::from_ref(&spec), &priors_of(vec![prior])),
            [want],
            "{class:?} {base}"
        );
    }
}

#[test]
fn an_earlier_scope_that_does_not_hold_the_wanted_scope_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.scope = vec!["unit-a".into()]),
        vec![run("lint", Reason::ScopeNotHeld)]
    );
    assert_eq!(
        planted(|_, _, prior| prior.scope = Vec::new()),
        vec![run("lint", Reason::ScopeNotHeld)]
    );
    assert_eq!(
        planted(|_, _, prior| prior.scope.push("unit-c".into())),
        vec![covered("lint", "200", 1)]
    );
}

#[test]
fn an_empty_wanted_scope_runs_the_job() {
    assert_eq!(
        planted(|_, spec, _| spec.scope = Vec::new()),
        vec![run("lint", Reason::EmptyScope)]
    );
}

#[test]
fn an_unknown_host_scope_runs_the_job() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.scope = None),
        vec![run("lint", Reason::ScopeUnknown)]
    );
}

#[test]
fn a_record_scope_wider_than_the_host_scope_runs_again() {
    assert_eq!(
        planted(|_, _, prior| prior.witness.scope = Some(vec!["unit-a".into()])),
        vec![run("lint", Reason::ScopeNotHeld)]
    );
}

#[test]
fn a_store_hit_record_runs_again() {
    assert_eq!(
        planted_record(|record| record.evidence = Evidence::StoreHit {
            path: "reports/lint.json".into(),
            key: "key-1".into(),
        }),
        vec![run("lint", Reason::StoreHit)]
    );
}

#[test]
fn a_base_that_the_source_lacks_runs_every_tree_and_diff_job() {
    assert_eq!(
        release_push_case(false),
        vec![
            run("lint", Reason::BaseNotInSource),
            run("release-source", Reason::BaseNotInSource),
            run("ship", Reason::LiveJob),
            run("live-look", Reason::LiveJob),
        ]
    );
}

#[test]
fn a_staging_job_on_a_release_is_refused() {
    let jobs = vec![
        job("live-setup", Class::Staging),
        job("live-journeys", Class::Staging),
    ];
    for stage in [Stage::ReleaseRequest, Stage::ReleasePush] {
        assert_eq!(
            plan(&now(stage, "300", RELEASE_BASE), &jobs, &BTreeMap::new()),
            vec![
                refused("live-setup", Reason::StagingOnRelease),
                refused("live-journeys", Reason::StagingOnRelease),
            ],
            "{stage:?}"
        );
    }
}

#[test]
fn a_production_job_before_the_release_push_is_refused() {
    let jobs = vec![job("ship", Class::Production)];
    for stage in [Stage::TaskRequest, Stage::BasePush, Stage::ReleaseRequest] {
        assert_eq!(
            plan(&now(stage, "300", RELEASE_BASE), &jobs, &BTreeMap::new()),
            vec![refused("ship", Reason::ProductionOffRelease)],
            "{stage:?}"
        );
    }
}
