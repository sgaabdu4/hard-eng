use hard_eng::decision::Found;
use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use hard_eng::stage::{Class, JobSpec, Now, Prior, Reason, Verdict, Witness, plan, trust};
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
        key: Some(owner_key(name)),
        scope: vec!["unit-a".into(), "unit-b".into()],
    }
}

fn owner_key(name: &str) -> String {
    format!("owner-key-of-{name}")
}

fn now(run_id: &str, base: &str) -> Now {
    Now {
        repo: REPO.into(),
        workflow: WORKFLOW.into(),
        run_id: run_id.into(),
        tree: TREE.into(),
        base: base.into(),
        source_holds_base: true,
    }
}

fn trusted(job: &JobSpec, run_id: &str, base: &str) -> Prior {
    Prior {
        witness: Witness {
            repo: REPO.into(),
            workflow: WORKFLOW.into(),
            run_id: run_id.into(),
            job: job.name.clone(),
            job_id: None,
            tree: TREE.into(),
            inputs_read: true,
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
            evidence: Evidence::ToolReport {
                path: "out/report.sarif".into(),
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
    now("300", RELEASE_BASE)
}

fn base_push_prior(spec: &JobSpec) -> Prior {
    trusted(spec, "200", PUSH_BASE)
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
        })
        .collect()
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
    let cover = trusted(&spec, "100", &now.base.clone());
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
            run("release-source", Reason::OtherBase),
        ]
    );
}

#[test]
fn a_base_push_on_the_task_request_tree_covers_tree_jobs() {
    let jobs = vec![job("lint", Class::Tree), job("test", Class::Tree)];
    let priors = priors_of(
        jobs.iter()
            .map(|spec| trusted(spec, "100", TASK_BASE))
            .collect(),
    );
    assert_eq!(
        plan(&now("200", PUSH_BASE), &jobs, &priors),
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
fn a_record_whose_inputs_disagree_with_the_host_runs_again() {
    assert_eq!(
        planted_record(|record| record.inputs = "other-identity".into()),
        vec![run("lint", Reason::OtherInputs)]
    );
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
        planted(|_, _, prior| prior.witness.inputs_read = false),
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
        Reason::StoreHit,
    ];
    let words: std::collections::BTreeSet<&str> = reasons.iter().map(Reason::word).collect();
    assert_eq!(words.len(), reasons.len());
}

type WitnessChange = fn(&mut Witness);

#[test]
fn a_record_alone_cannot_cover_when_one_host_fact_is_wrong() {
    let spec = job("lint", Class::Tree);
    let release_push = now("400", RELEASE_BASE);
    let decide = |change: fn(&mut Witness)| {
        let mut prior = trusted(&spec, "300", RELEASE_BASE);
        change(&mut prior.witness);
        let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
        plan(&release_push, std::slice::from_ref(&spec), &priors)
    };
    assert_eq!(decide(|_| {}), vec![covered("lint", "300", 1)]);
    let rows: [(&str, WitnessChange); 14] = [
        ("repo", |w| w.repo = "example/other".into()),
        ("workflow", |w| w.workflow = "other".into()),
        ("run", |w| w.run_id = "400".into()),
        ("job", |w| w.job = "types".into()),
        ("tree", |w| w.tree = "tree-2".into()),
        ("inputs unknown", |w| w.inputs_read = false),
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

#[test]
fn an_empty_record_or_scope_text_runs_the_job_beside_a_trusted_run() {
    let rows: [(&str, PlantedChange); 4] = [
        (
            "run-written scope unit-a, unit-b and empty (review 1)",
            |_, _, prior| prior.scope = vec!["unit-a".into(), "unit-b".into(), String::new()],
        ),
        ("record tree", |_, _, prior| {
            change_record(prior, |record| record.subject.tree = String::new())
        }),
        ("record inputs", |_, _, prior| {
            change_record(prior, |record| record.inputs = String::new())
        }),
        ("one empty scope unit everywhere", |_, spec, prior| {
            spec.scope = vec![String::new()];
            prior.witness.scope = Some(vec![String::new()]);
            prior.scope = vec![String::new()];
        }),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(field, change)| {
            let expected = vec!["lint: run empty-fact".to_owned()];
            let got = beside_a_trusted_run(change);
            (got != [expected.clone(), expected]).then(|| format!("{field}: {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_malformed_input_runs_every_tree_and_diff_job_and_keeps_refusals() {
    let lint = job("lint", Class::Tree);
    let jobs = vec![lint.clone(), job("release-source", Class::Diff)];
    let mut bad = base_push_prior(&lint);
    change_record(&mut bad, |record| record.subject.tree = String::new());
    let priors = priors_of(vec![bad, trusted(&lint, "100", TASK_BASE)]);
    assert_eq!(
        verdict_words(&plan(&release_request(), &jobs, &priors)),
        vec!["lint: run empty-fact", "release-source: run empty-fact",]
    );
}

#[test]
fn an_empty_record_field_of_another_job_runs_every_job() {
    let lint = job("lint", Class::Tree);
    let types = job("types", Class::Tree);
    let mut types_record = base_push_prior(&types);
    change_record(&mut types_record, |record| record.inputs = String::new());
    let priors = priors_of(vec![base_push_prior(&lint), types_record]);
    assert_eq!(
        verdict_words(&plan(&release_request(), &[lint, types], &priors)),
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
fn the_host_run_id_of_the_current_run_runs_again() {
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
    let current = now("200", PUSH_BASE);
    for (held, verdict) in [
        (true, covered("lint", "100", 1)),
        (false, run("lint", Reason::HeadLacksBase)),
    ] {
        let mut prior = trusted(&spec, "100", TASK_BASE);
        prior.witness.head_holds_base = held;
        let priors = BTreeMap::from([(spec.name.clone(), vec![prior])]);
        assert_eq!(
            plan(&current, std::slice::from_ref(&spec), &priors),
            vec![verdict],
            "{held}"
        );
    }
}

#[test]
fn the_first_trusted_prior_covers_and_else_the_first_reason_is_given() {
    let spec = job("lint", Class::Tree);
    let release_push = now("400", RELEASE_BASE);
    let mut other_tree = trusted(&spec, "300", RELEASE_BASE);
    other_tree.witness.tree = "tree-2".into();
    let mut other_repo = trusted(&spec, "100", TASK_BASE);
    other_repo.witness.repo = "example/other".into();
    let trusted_push = trusted(&spec, "200", PUSH_BASE);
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
fn an_ambiguous_record_of_an_earlier_run_runs_the_job_beside_a_trusted_run() {
    let spec = job("lint", Class::Tree);
    let passed = base_push_prior(&spec);
    let other_run = trusted(&spec, "100", TASK_BASE);
    let ambiguous = with_found(passed.clone(), Found::Ambiguous);
    let mut no_artifact = with_found(passed, Found::NoArtifact);
    no_artifact.witness.run_id = "150".into();
    for list in every_order([ambiguous, other_run, no_artifact]) {
        let priors = BTreeMap::from([(spec.name.clone(), list)]);
        assert_eq!(
            plan(&release_request(), std::slice::from_ref(&spec), &priors),
            vec![run("lint", Reason::RecordAmbiguous)]
        );
    }
}

#[test]
fn only_an_earlier_ambiguous_record_of_the_job_runs_it_again() {
    let spec = job("lint", Class::Tree);
    let cover = trusted(&spec, "100", TASK_BASE);
    let mut filler = with_found(base_push_prior(&spec), Found::NoArtifact);
    filler.witness.run_id = "150".into();
    let current_run = trusted(&spec, "300", RELEASE_BASE);
    let no_artifact = with_found(base_push_prior(&spec), Found::NoArtifact);
    let covered_by_100 = "lint: covered by 100 attempt 1";
    let cases = [
        ("current run", current_run, covered_by_100),
        ("no artifact", no_artifact, covered_by_100),
    ];
    for (case, duplicate, expected) in cases {
        let read_form = if matches!(duplicate.found, Found::NoArtifact) {
            duplicate.clone()
        } else {
            with_found(duplicate.clone(), Found::Ambiguous)
        };
        for list in every_order([read_form, cover.clone(), filler.clone()]) {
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
        let mut prior = trusted(&spec, "200", RELEASE_BASE);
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
    let mut now = release_request();
    now.source_holds_base = false;
    let jobs = vec![job("lint", Class::Tree), job("release-source", Class::Diff)];
    let priors = priors_of(
        jobs.iter()
            .map(|spec| trusted(spec, "200", RELEASE_BASE))
            .collect(),
    );
    assert_eq!(
        plan(&now, &jobs, &priors),
        vec![
            run("lint", Reason::BaseNotInSource),
            run("release-source", Reason::BaseNotInSource),
        ]
    );
}
