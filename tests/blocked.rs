use hard_eng::blocked::{
    Answer, Attempt, Blocked, Cause, Done, Fault, Handoff, Kind, Left, Next, Now, Owner, Refusal,
    Uses, answer, next, resume,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

type Outcome = Result<(), Box<dyn Error>>;

const KINDS: [Kind; 5] = [
    Kind::Quota,
    Kind::SignIn,
    Kind::Connection,
    Kind::TimeOut,
    Kind::Silence,
];

fn digest(mark: char) -> String {
    String::from(mark).repeat(64)
}

fn object(mark: char) -> String {
    String::from(mark).repeat(40)
}

fn done(job: &str, mark: char) -> Done {
    Done {
        job: job.into(),
        inputs: digest(mark),
    }
}

fn left(job: &str, needs_blocked: bool) -> Left {
    Left {
        job: job.into(),
        needs_blocked,
    }
}

fn runner(job: &str) -> Cause {
    Cause::RunnerStopped { job: job.into() }
}

fn model(provider: &str, kind: Kind) -> Cause {
    Cause::Model {
        provider: provider.into(),
        kind,
    }
}

fn start_runner() -> Next {
    Next::StartRunner { by: Owner::Person }
}

fn sign_in() -> Next {
    Next::SignIn { by: Owner::Person }
}

fn wait_or_choose() -> Next {
    Next::WaitOrChoose {
        by: Owner::AgentApp,
    }
}

fn record(cause: Cause, left: Vec<Left>, next: Next) -> Blocked {
    Blocked {
        cause,
        tree: object('1'),
        base: object('2'),
        settings: digest('3'),
        done: vec![done("lint", 'a'), done("types", 'b')],
        left,
        next,
    }
}

fn runner_record() -> Blocked {
    record(runner("test"), vec![left("test", true)], start_runner())
}

fn model_record(kind: Kind) -> Blocked {
    let next = match kind {
        Kind::SignIn => sign_in(),
        Kind::Quota | Kind::Connection | Kind::TimeOut | Kind::Silence => wait_or_choose(),
    };
    record(model("provider-a", kind), vec![left("review", true)], next)
}

fn going_on() -> Blocked {
    record(
        runner("test"),
        vec![left("test", true), left("docs", false)],
        Next::DoLeftWork {},
    )
}

fn every_shape() -> Vec<Blocked> {
    let mut shapes = vec![runner_record(), going_on()];
    shapes.extend(KINDS.map(model_record));
    shapes
}

fn value_of(record: &Blocked) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&record.to_json()?)?)
}

fn refusal(value: &Value) -> String {
    match Blocked::from_json(&value.to_string()) {
        Ok(record) => format!("accepted {record:?}"),
        Err(error) => error.to_string(),
    }
}

fn paths(value: &Value, at: &str, seen: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => {
            for (name, inner) in fields {
                let path = format!("{at}/{name}");
                paths(inner, &path, seen);
                seen.insert(path);
            }
        }
        Value::Array(items) => {
            for item in items {
                paths(item, at, seen);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn change(value: &mut Value, pointer: &str, new: Value) -> Outcome {
    *value.pointer_mut(pointer).ok_or("no such place")? = new;
    Ok(())
}

#[test]
fn the_record_holds_these_fields_and_no_other() -> Outcome {
    let mut seen = BTreeSet::new();
    for shape in every_shape() {
        paths(&value_of(&shape)?, "", &mut seen);
    }
    let seen: Vec<&str> = seen.iter().map(String::as_str).collect();
    assert_eq!(
        seen,
        [
            "/base",
            "/cause",
            "/cause/job",
            "/cause/kind",
            "/cause/provider",
            "/cause/type",
            "/done",
            "/done/inputs",
            "/done/job",
            "/left",
            "/left/job",
            "/left/needs_blocked",
            "/next",
            "/next/by",
            "/next/type",
            "/settings",
            "/tree",
        ]
    );
    Ok(())
}

#[test]
fn each_shape_reads_back_as_written() -> Outcome {
    for shape in every_shape() {
        assert_eq!(Blocked::from_json(&shape.to_json()?)?, shape);
    }
    Ok(())
}

#[test]
fn the_words_of_the_causes_and_the_next_actions_are_fixed() -> Outcome {
    let words: Vec<(Value, Value)> = every_shape()
        .iter()
        .map(|shape| value_of(shape).map(|value| (value["cause"].clone(), value["next"].clone())))
        .collect::<Result<_, _>>()?;
    let model = |kind: &str| json!({"type": "model", "provider": "provider-a", "kind": kind});
    let wait = json!({"type": "wait_or_choose", "by": "agent_app"});
    let runner = json!({"type": "runner_stopped", "job": "test"});
    assert_eq!(
        words,
        [
            (
                runner.clone(),
                json!({"type": "start_runner", "by": "person"})
            ),
            (runner, json!({"type": "do_left_work"})),
            (model("quota"), wait.clone()),
            (model("sign_in"), json!({"type": "sign_in", "by": "person"})),
            (model("connection"), wait.clone()),
            (model("time_out"), wait.clone()),
            (model("silence"), wait),
        ]
    );
    Ok(())
}

#[test]
fn an_unknown_field_is_refused_by_name_at_every_level() -> Outcome {
    for shape in every_shape() {
        for pointer in ["", "/cause", "/done/0", "/left/0", "/next"] {
            let mut value = value_of(&shape)?;
            value
                .pointer_mut(pointer)
                .and_then(Value::as_object_mut)
                .ok_or("no such level")?
                .insert("token".into(), json!("x"));
            let text = refusal(&value);
            assert!(text.contains("unknown field `token`"), "{pointer}: {text}");
        }
    }
    Ok(())
}

#[test]
fn a_missing_field_is_refused_by_name_at_every_level() -> Outcome {
    let mut count = 0;
    for shape in every_shape() {
        for pointer in ["", "/cause", "/done/0", "/left/0", "/next"] {
            let whole = value_of(&shape)?;
            let names: Vec<String> = whole
                .pointer(pointer)
                .and_then(Value::as_object)
                .ok_or("no such level")?
                .keys()
                .cloned()
                .collect();
            for name in names {
                let mut value = whole.clone();
                value
                    .pointer_mut(pointer)
                    .and_then(Value::as_object_mut)
                    .ok_or("no such level")?
                    .remove(&name);
                let text = refusal(&value);
                assert!(
                    text.contains(&format!("missing field `{name}`")),
                    "{pointer}: {text}"
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 109);
    Ok(())
}

#[test]
fn a_repeated_field_is_refused_by_name_at_every_level() -> Outcome {
    let text = model_record(Kind::Quota).to_json()?;
    for (first, again, name) in [
        ("\"tree\":", "\"tree\":\"x\",", "tree"),
        ("\"type\":\"model\"", "\"type\":\"model\",", "type"),
        ("\"provider\":", "\"provider\":\"x\",", "provider"),
        ("\"inputs\":", "\"inputs\":\"x\",", "inputs"),
        (
            "\"needs_blocked\":",
            "\"needs_blocked\":true,",
            "needs_blocked",
        ),
        ("\"by\":", "\"by\":\"person\",", "by"),
    ] {
        assert!(text.contains(first), "{first} is not in {text}");
        let twice = text.replacen(first, &format!("{again}{first}"), 1);
        let error = Blocked::from_json(&twice).err().map(|e| e.to_string());
        assert!(
            error
                .as_ref()
                .is_some_and(|text| text.contains(&format!("duplicate field `{name}`"))),
            "{name}: {error:?}"
        );
    }
    Ok(())
}

#[test]
fn a_cause_or_an_action_off_the_closed_lists_is_refused() -> Outcome {
    for (pointer, bad) in [
        ("/cause/type", "other"),
        ("/cause/type", "disk_full"),
        ("/cause/kind", "other"),
        ("/cause/kind", "Quota"),
        ("/cause/kind", ""),
        ("/next/type", "merge"),
        ("/next/by", "owner"),
    ] {
        let mut value = value_of(&model_record(Kind::Quota))?;
        change(&mut value, pointer, json!(bad))?;
        let text = refusal(&value);
        assert!(
            text.contains(&format!("unknown variant `{bad}`")),
            "{pointer}: {text}"
        );
    }
    Ok(())
}

#[test]
fn only_the_one_written_form_is_read() -> Outcome {
    let whole = value_of(&model_record(Kind::Quota))?;
    let positional = json!([
        whole["cause"],
        whole["tree"],
        whole["base"],
        whole["settings"],
        whole["done"],
        whole["left"],
        whole["next"],
    ]);
    let mut cases = vec![positional];
    for (pointer, form) in [
        ("/done/0", json!(["lint", digest('a')])),
        ("/left/0", json!(["review", true])),
        ("/cause", json!(["model", "provider-a", "quota"])),
        ("/cause/kind", json!({"quota": null})),
        ("/next", json!(["wait_or_choose", "agent_app"])),
        ("/next/by", json!({"agent_app": null})),
    ] {
        let mut value = whole.clone();
        change(&mut value, pointer, form)?;
        cases.push(value);
    }
    for case in cases {
        let text = refusal(&case);
        assert!(!text.starts_with("accepted"), "{case}: {text}");
    }
    let text = whole.to_string();
    for bad in [String::new(), format!("[{text}]"), format!("{text}{text}")] {
        assert!(Blocked::from_json(&bad).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn a_text_outside_the_form_of_its_field_is_refused_by_name_on_both_sides() -> Outcome {
    let hex = |length: usize| "a".repeat(length);
    let never = [
        String::new(),
        " ".into(),
        "Quota used up, try again".into(),
        "person@example.invalid".into(),
        "https://example.invalid/run".into(),
        "/srv/work/file".into(),
        "example.invalid".into(),
        "TOKEN_abc".into(),
        "line\nbreak".into(),
        "é".into(),
    ];
    let names = ["-a", "a-", "a--b", "Test"].map(String::from);
    let objects = [
        hex(39),
        hex(41),
        hex(63),
        hex(65),
        "A".repeat(40),
        "g".repeat(40),
    ];
    let digests = [hex(40), hex(63), hex(65), "A".repeat(64), "g".repeat(64)];
    let fields: [(&str, &str, &[String]); 7] = [
        ("/cause/provider", "cause.provider", &names),
        ("/tree", "tree", &objects),
        ("/base", "base", &objects),
        ("/settings", "settings", &digests),
        ("/done/1/job", "done.job", &names),
        ("/done/1/inputs", "done.inputs", &digests),
        ("/left/0/job", "left.job", &names),
    ];
    let whole = value_of(&model_record(Kind::Quota))?;
    for (pointer, field, more) in fields {
        for bad in never.iter().chain(more) {
            let mut value = whole.clone();
            change(&mut value, pointer, json!(bad))?;
            let text = refusal(&value);
            assert!(
                text.contains(&format!("field `{field}`")),
                "{field} {bad:?}: {text}"
            );
        }
    }
    for bad in never.iter().chain(&names) {
        let written = record(runner(bad), vec![left("test", true)], start_runner()).to_json();
        let text = written.err().map(|error| error.to_string());
        assert!(
            text.as_ref()
                .is_some_and(|text| text.contains("field `cause.job`")),
            "{bad:?}: {text:?}"
        );
    }
    Ok(())
}

#[test]
fn an_object_of_either_git_hash_length_is_read() -> Outcome {
    for length in [40, 64] {
        let mut shape = runner_record();
        shape.tree = "0123456789abcdef".repeat(4).chars().take(length).collect();
        shape.base = shape.tree.clone();
        assert_eq!(Blocked::from_json(&shape.to_json()?)?, shape);
    }
    Ok(())
}

#[test]
fn a_job_named_twice_is_refused() {
    let twice_done = Blocked {
        done: vec![done("lint", 'a'), done("lint", 'b')],
        ..runner_record()
    };
    let twice_left = Blocked {
        left: vec![left("test", true), left("test", true)],
        ..runner_record()
    };
    let done_and_left = Blocked {
        done: vec![done("test", 'a')],
        ..runner_record()
    };
    for (shape, job) in [
        (twice_done, "lint"),
        (twice_left, "test"),
        (done_and_left, "test"),
    ] {
        let text = shape.to_json().err().map(|error| error.to_string());
        assert_eq!(
            text,
            Some(format!("the blocked record names the job `{job}` twice"))
        );
    }
}

#[test]
fn a_record_whose_left_work_does_not_hold_the_blocked_job_is_refused() {
    for (cause, work) in [
        (runner("test"), vec![]),
        (runner("test"), vec![left("test", false)]),
        (runner("test"), vec![left("docs", true)]),
        (model("provider-a", Kind::Quota), vec![]),
        (
            model("provider-a", Kind::Quota),
            vec![left("review", false)],
        ),
    ] {
        let shape = record(cause, work, Next::DoLeftWork {});
        let text = shape.to_json().err().map(|error| error.to_string());
        assert_eq!(
            text.as_deref(),
            Some("the blocked record's field `left` lacks the blocked job"),
            "{shape:?}"
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Seen {
    Finished,
    Running,
    Runner,
    Model(usize, Kind),
}

const PROVIDERS: [&str; 4] = ["provider-a", "provider-b", "provider-c", "provider-z"];
const OFF_LIST: usize = 3;

fn attempt(seen: Seen) -> Attempt {
    match seen {
        Seen::Finished => Attempt::Finished,
        Seen::Running => Attempt::Running,
        Seen::Runner => Attempt::Stopped(runner("review")),
        Seen::Model(provider, kind) => Attempt::Stopped(model(PROVIDERS[provider], kind)),
    }
}

fn approved(count: usize) -> Vec<String> {
    PROVIDERS[..count]
        .iter()
        .map(|name| (*name).into())
        .collect()
}

fn alphabet(count: usize) -> Vec<Seen> {
    let mut all = vec![Seen::Finished, Seen::Running, Seen::Runner];
    for provider in (0..count).chain([OFF_LIST]) {
        all.extend(KINDS.map(|kind| Seen::Model(provider, kind)));
    }
    all
}

fn obeys_the_rule(count: usize, list: &[Seen], found: &Answer) -> bool {
    let last = list.last();
    let tried = |provider: &usize| {
        list.iter()
            .any(|seen| matches!(seen, Seen::Model(named, _) if named == provider))
    };
    match found {
        Answer::Done => last == Some(&Seen::Finished),
        Answer::Running => last == Some(&Seen::Running),
        Answer::TryNext(name) => {
            let place = PROVIDERS[..count].iter().position(|known| known == name);
            matches!(last, None | Some(Seen::Model(..)))
                && place.is_some_and(|place| !tried(&place) && (0..place).all(|p| tried(&p)))
        }
        Answer::Blocked(causes) => {
            let by_runner = causes.first() == Some(&runner("review"));
            let models = &causes[usize::from(by_runner)..];
            let expected: Vec<usize> = (0..count).filter(tried).collect();
            let shown = models.len() == expected.len()
                && models.iter().zip(&expected).all(|(cause, provider)| {
                    let kinds: Vec<Kind> = list
                        .iter()
                        .filter_map(|seen| match seen {
                            Seen::Model(named, kind) if named == provider => Some(*kind),
                            _ => None,
                        })
                        .collect();
                    kinds.last().map(|kind| model(PROVIDERS[*provider], *kind))
                        == Some(cause.clone())
                });
            let stopped = match last {
                Some(Seen::Runner) => by_runner,
                Some(Seen::Model(..)) => !by_runner && expected.len() == count,
                Some(Seen::Finished | Seen::Running) | None => false,
            };
            shown && stopped
        }
    }
}

#[test]
fn every_attempt_list_up_to_four_long_gets_the_answer_of_the_rule() {
    let mut count = 0;
    for providers in 1..=3 {
        let list = approved(providers);
        let all = alphabet(providers);
        let mut lists = vec![Vec::new()];
        for length in 0..=4 {
            for seen in &lists {
                let attempts: Vec<Attempt> = seen.iter().copied().map(attempt).collect();
                let found = answer(&Uses::Model { approved: &list }, &attempts);
                assert!(
                    found
                        .as_ref()
                        .is_ok_and(|found| obeys_the_rule(providers, seen, found)),
                    "{providers} approved, {seen:?}: {found:?}"
                );
                count += 1;
            }
            if length < 4 {
                lists = lists
                    .iter()
                    .flat_map(|seen| {
                        all.iter().map(|next| {
                            let mut longer = seen.clone();
                            longer.push(*next);
                            longer
                        })
                    })
                    .collect();
            }
        }
    }
    assert_eq!(count, 434_653);
}

#[test]
fn a_used_up_provider_gives_the_next_approved_one_and_the_last_gives_blocked() {
    let list = approved(2);
    let uses = Uses::Model { approved: &list };
    let first = Attempt::Stopped(model("provider-a", Kind::Quota));
    let again = Attempt::Stopped(model("provider-a", Kind::Silence));
    let second = Attempt::Stopped(model("provider-b", Kind::SignIn));
    assert_eq!(
        answer(&uses, std::slice::from_ref(&first)),
        Ok(Answer::TryNext("provider-b".into()))
    );
    assert_eq!(
        answer(&uses, &[second.clone(), first.clone(), again]),
        Ok(Answer::Blocked(vec![
            model("provider-a", Kind::Silence),
            model("provider-b", Kind::SignIn),
        ]))
    );
    assert_eq!(
        answer(&uses, &[first, second, Attempt::Finished]),
        Ok(Answer::Done)
    );
}

#[test]
fn a_stopped_runner_keeps_the_last_model_cause_of_each_approved_provider() {
    let list = approved(3);
    let stop = |name: &str, kind| Attempt::Stopped(model(name, kind));
    assert_eq!(
        answer(
            &Uses::Model { approved: &list },
            &[
                stop("provider-b", Kind::Quota),
                stop("provider-z", Kind::Quota),
                stop("provider-a", Kind::Connection),
                stop("provider-a", Kind::SignIn),
                Attempt::Stopped(runner("review")),
            ]
        ),
        Ok(Answer::Blocked(vec![
            runner("review"),
            model("provider-a", Kind::SignIn),
            model("provider-b", Kind::Quota),
        ]))
    );
}

#[test]
fn the_approved_order_picks_the_next_provider_and_the_name_orders_the_causes() {
    let list = vec!["provider-b".to_owned(), "provider-a".to_owned()];
    let uses = Uses::Model { approved: &list };
    assert_eq!(answer(&uses, &[]), Ok(Answer::TryNext("provider-b".into())));
    let stops = ["provider-b", "provider-a"].map(|name| Attempt::Stopped(model(name, Kind::Quota)));
    assert_eq!(
        answer(&uses, &stops),
        Ok(Answer::Blocked(vec![
            model("provider-a", Kind::Quota),
            model("provider-b", Kind::Quota),
        ]))
    );
}

#[test]
fn a_provider_off_the_list_is_never_named() {
    let list = approved(1);
    let uses = Uses::Model { approved: &list };
    let off = Attempt::Stopped(model("provider-z", Kind::Quota));
    let on = Attempt::Stopped(model("provider-a", Kind::Quota));
    assert_eq!(
        answer(&uses, std::slice::from_ref(&off)),
        Ok(Answer::TryNext("provider-a".into()))
    );
    assert_eq!(
        answer(&uses, &[on, off]),
        Ok(Answer::Blocked(vec![model("provider-a", Kind::Quota)]))
    );
}

#[test]
fn a_provider_listed_twice_is_named_one_time() {
    let list = vec!["provider-a".to_owned(), "provider-a".to_owned()];
    assert_eq!(
        answer(
            &Uses::Model { approved: &list },
            &[Attempt::Stopped(model("provider-a", Kind::Quota))]
        ),
        Ok(Answer::Blocked(vec![model("provider-a", Kind::Quota)]))
    );
}

#[test]
fn an_empty_approved_list_is_a_fault_with_its_name() {
    for attempts in [
        vec![],
        vec![Attempt::Finished],
        vec![Attempt::Running],
        vec![Attempt::Stopped(runner("review"))],
        vec![Attempt::Stopped(model("provider-a", Kind::Quota))],
    ] {
        let found = answer(&Uses::Model { approved: &[] }, &attempts);
        assert_eq!(found, Err(Fault::NoApprovedProvider), "{attempts:?}");
    }
    assert_eq!(Fault::NoApprovedProvider.word(), "no-approved-provider");
}

#[test]
fn a_bad_name_on_the_approved_list_is_a_fault() {
    for bad in ["", "Provider", "provider_a", "-a", "person@example.invalid"] {
        for list in [
            vec![bad.to_owned()],
            vec!["provider-a".to_owned(), bad.to_owned()],
        ] {
            for attempts in [
                vec![],
                vec![Attempt::Finished],
                vec![Attempt::Stopped(model("provider-a", Kind::Quota))],
            ] {
                let found = answer(&Uses::Model { approved: &list }, &attempts);
                assert_eq!(
                    found.map_err(Fault::word),
                    Err("bad-provider-name"),
                    "{list:?} {attempts:?}"
                );
            }
        }
    }
}

#[test]
fn a_job_with_no_model_is_done_running_or_blocked_and_the_rest_is_a_fault() {
    let stopped = Attempt::Stopped(runner("test"));
    let model_stop = Attempt::Stopped(model("provider-a", Kind::Quota));
    for (attempts, wanted) in [
        (vec![Attempt::Finished], Ok(Answer::Done)),
        (vec![Attempt::Running], Ok(Answer::Running)),
        (
            vec![stopped.clone()],
            Ok(Answer::Blocked(vec![runner("test")])),
        ),
        (vec![stopped.clone(), Attempt::Running], Ok(Answer::Running)),
        (vec![stopped, Attempt::Finished], Ok(Answer::Done)),
        (vec![], Err(Fault::NoAttempt)),
        (vec![model_stop.clone()], Err(Fault::ModelStopWithNoModel)),
        (
            vec![model_stop.clone(), Attempt::Finished],
            Err(Fault::ModelStopWithNoModel),
        ),
        (
            vec![Attempt::Running, model_stop, Attempt::Finished],
            Err(Fault::ModelStopWithNoModel),
        ),
    ] {
        assert_eq!(answer(&Uses::Runner, &attempts), wanted, "{attempts:?}");
    }
    assert_eq!(Fault::NoAttempt.word(), "no-attempt");
    assert_eq!(
        Fault::ModelStopWithNoModel.word(),
        "model-stop-with-no-model"
    );
}

#[test]
fn the_next_action_follows_from_the_cause_and_the_left_work() {
    let causes = [
        (runner("test"), start_runner()),
        (model("provider-a", Kind::Quota), wait_or_choose()),
        (model("provider-a", Kind::SignIn), sign_in()),
        (model("provider-a", Kind::Connection), wait_or_choose()),
        (model("provider-a", Kind::TimeOut), wait_or_choose()),
        (model("provider-a", Kind::Silence), wait_or_choose()),
    ];
    let actions = [
        Next::DoLeftWork {},
        Next::StartRunner { by: Owner::Person },
        Next::StartRunner {
            by: Owner::AgentApp,
        },
        Next::SignIn { by: Owner::Person },
        Next::SignIn {
            by: Owner::AgentApp,
        },
        Next::WaitOrChoose { by: Owner::Person },
        Next::WaitOrChoose {
            by: Owner::AgentApp,
        },
    ];
    let mut count = 0;
    for (cause, alone) in causes {
        for (work, wanted) in [
            (vec![left("test", true)], alone),
            (vec![left("test", true), left("docs", true)], alone),
            (
                vec![left("test", true), left("docs", false)],
                Next::DoLeftWork {},
            ),
            (
                vec![left("docs", false), left("test", true)],
                Next::DoLeftWork {},
            ),
        ] {
            assert_eq!(next(&cause, &work), wanted, "{cause:?} {work:?}");
            for action in actions {
                let shape = record(cause.clone(), work.clone(), action);
                let written = shape.to_json().map_err(|error| error.to_string());
                if action == wanted {
                    assert!(written.is_ok(), "{shape:?}: {written:?}");
                } else {
                    assert_eq!(
                        written,
                        Err("the blocked record's field `next` does not follow from its cause and its left work".into()),
                        "{shape:?}"
                    );
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 168);
}

#[test]
fn a_stopped_runner_shows_its_cause_the_work_left_and_the_next_action() -> Outcome {
    let value = value_of(&runner_record())?;
    assert_eq!(
        value["cause"],
        json!({"type": "runner_stopped", "job": "test"})
    );
    assert_eq!(
        value["left"],
        json!([{"job": "test", "needs_blocked": true}])
    );
    assert_eq!(
        value["next"],
        json!({"type": "start_runner", "by": "person"})
    );
    assert_ne!(value, value_of(&model_record(Kind::Quota))?);
    Ok(())
}

#[test]
fn a_used_up_account_shows_its_cause_the_work_left_and_the_next_action() -> Outcome {
    let value = value_of(&model_record(Kind::Quota))?;
    assert_eq!(
        value["cause"],
        json!({"type": "model", "provider": "provider-a", "kind": "quota"})
    );
    assert_eq!(
        value["left"],
        json!([{"job": "review", "needs_blocked": true}])
    );
    assert_eq!(
        value["next"],
        json!({"type": "wait_or_choose", "by": "agent_app"})
    );
    assert_ne!(value, value_of(&runner_record())?);
    Ok(())
}

struct Case {
    record: String,
    tree: String,
    base: String,
    settings: String,
    base_settings: String,
    inputs: BTreeMap<String, String>,
    approved: Vec<String>,
    provider: Option<String>,
}

fn case(record: &Blocked) -> Result<Case, serde_json::Error> {
    Ok(Case {
        record: record.to_json()?,
        tree: record.tree.clone(),
        base: record.base.clone(),
        settings: record.settings.clone(),
        base_settings: record.settings.clone(),
        inputs: record
            .done
            .iter()
            .map(|done| (done.job.clone(), done.inputs.clone()))
            .collect(),
        approved: approved(2),
        provider: Some("provider-b".into()),
    })
}

fn resumed(case: &Case) -> Handoff {
    resume(
        &case.record,
        &Now {
            tree: &case.tree,
            base: &case.base,
            settings: &case.settings,
            base_settings: &case.base_settings,
            inputs: &case.inputs,
            approved: &case.approved,
            provider: case.provider.as_deref(),
        },
    )
}

fn runs(jobs: &[&str]) -> Handoff {
    Handoff::Resume(jobs.iter().map(|job| (*job).into()).collect())
}

#[test]
fn every_resume_input_gets_the_answer_of_the_rule() -> Outcome {
    let old = digest('3');
    let new = digest('4');
    let settings = [
        (&old, &old, true),
        (&old, &new, false),
        (&new, &new, true),
        (&new, &old, false),
        (&new, &digest('5'), false),
    ];
    let providers = [
        (Some("provider-a"), true, true),
        (Some("provider-b"), true, true),
        (Some("provider-z"), false, false),
        (None, true, false),
    ];
    let mut count = 0;
    for (shape, waiting, is_runner) in [
        (runner_record(), "test", true),
        (model_record(Kind::Quota), "review", false),
    ] {
        for (now, base, settings_hold) in settings {
            for (provider, runner_holds, model_holds) in providers {
                for (tree, base_commit) in [('1', '2'), ('7', '2'), ('1', '8'), ('7', '8')] {
                    for lint in [Some('a'), Some('c'), None] {
                        for types in [Some('b'), Some('c'), None] {
                            let mut case = case(&shape)?;
                            case.tree = object(tree);
                            case.base = object(base_commit);
                            case.settings.clone_from(now);
                            case.base_settings.clone_from(base);
                            case.provider = provider.map(Into::into);
                            case.inputs = [("lint", lint), ("types", types)]
                                .into_iter()
                                .filter_map(|(job, mark)| Some((job.into(), digest(mark?))))
                                .collect();
                            let provider_holds = if is_runner { runner_holds } else { model_holds };
                            let wanted = if !settings_hold {
                                Handoff::Refused(Refusal::Settings)
                            } else if !provider_holds {
                                Handoff::Refused(Refusal::Provider)
                            } else {
                                let mut jobs = Vec::new();
                                if lint != Some('a') {
                                    jobs.push("lint");
                                }
                                if types != Some('b') {
                                    jobs.push("types");
                                }
                                jobs.push(waiting);
                                runs(&jobs)
                            };
                            assert_eq!(
                                resumed(&case),
                                wanted,
                                "{now} {base} {provider:?} {tree} {base_commit} {lint:?} {types:?}"
                            );
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 1440);
    Ok(())
}

#[test]
fn a_working_provider_that_is_not_approved_is_refused() -> Outcome {
    let mut case = case(&model_record(Kind::Quota))?;
    case.provider = Some("provider-z".into());
    assert_eq!(resumed(&case), Handoff::Refused(Refusal::Provider));
    case.provider = Some("provider-b".into());
    assert_eq!(resumed(&case), runs(&["review"]));
    case.approved = Vec::new();
    assert_eq!(resumed(&case), Handoff::Refused(Refusal::Provider));
    Ok(())
}

#[test]
fn a_bad_provider_name_is_refused_on_the_list_and_alone() -> Outcome {
    for shape in [runner_record(), model_record(Kind::Quota)] {
        for bad in ["", "Provider", "provider_a", "-a"] {
            let mut case = case(&shape)?;
            case.approved = vec![bad.into()];
            case.provider = Some(bad.into());
            assert_eq!(resumed(&case), Handoff::Refused(Refusal::Provider));
            case.approved = vec!["provider-a".into(), bad.into()];
            case.provider = Some("provider-a".into());
            assert_eq!(resumed(&case), Handoff::Refused(Refusal::Provider));
        }
    }
    Ok(())
}

#[test]
fn a_record_that_cannot_be_read_is_refused_before_all_else() -> Outcome {
    let whole = value_of(&model_record(Kind::Quota))?;
    let mut extra = whole.clone();
    extra
        .as_object_mut()
        .ok_or("not an object")?
        .insert("token".into(), json!("x"));
    let mut wrong_next = whole;
    change(&mut wrong_next, "/next", json!({"type": "do_left_work"}))?;
    for text in [
        String::new(),
        "{".into(),
        extra.to_string(),
        wrong_next.to_string(),
    ] {
        let mut case = case(&model_record(Kind::Quota))?;
        case.record.clone_from(&text);
        case.settings = digest('9');
        case.provider = None;
        let why = Blocked::from_json(&text)
            .err()
            .ok_or("the record was read")?
            .to_string();
        assert_eq!(resumed(&case), Handoff::Refused(Refusal::Unreadable(why)));
    }
    Ok(())
}

#[test]
fn a_refusal_and_a_record_carry_no_planted_text() -> Outcome {
    let whole = value_of(&model_record(Kind::Quota))?;
    let secret = "ghp_SECRET_https://example.invalid/repo";
    let mut shown = Vec::new();
    for pointer in ["/left/0/needs_blocked", "/cause/kind", "/cause/type"] {
        let mut value = whole.clone();
        change(&mut value, pointer, json!(secret))?;
        shown.push(value.to_string());
    }
    let mut unknown = whole;
    unknown[secret] = json!(1);
    shown.push(unknown.to_string());
    let mut leaks = 0;
    for text in shown {
        let mut case = case(&model_record(Kind::Quota))?;
        case.record = text;
        leaks += usize::from(format!("{:?}", resumed(&case)).contains(secret));
    }
    let long = ["word"; 100].join("-");
    let mut record = model_record(Kind::Quota);
    record.cause = model(&long, Kind::Quota);
    assert_eq!((leaks, record.to_json().is_ok()), (0, false));
    Ok(())
}

#[test]
fn settings_with_no_digest_are_never_approved() -> Outcome {
    for text in [
        String::new(),
        "unknown".into(),
        "g".repeat(64),
        "A".repeat(64),
        "a".repeat(63),
    ] {
        let mut case = case(&runner_record())?;
        case.settings.clone_from(&text);
        case.base_settings.clone_from(&text);
        assert_eq!(
            resumed(&case),
            Handoff::Refused(Refusal::Settings),
            "{text:?}"
        );
    }
    Ok(())
}

#[test]
fn the_settings_of_the_record_decide_nothing() -> Outcome {
    for base in [String::new(), digest('4')] {
        let mut case = case(&runner_record())?;
        case.base_settings.clone_from(&base);
        assert_eq!(
            resumed(&case),
            Handoff::Refused(Refusal::Settings),
            "{base:?}"
        );
    }
    let mut forged = runner_record();
    forged.settings = digest('9');
    let mut case = case(&forged)?;
    case.base_settings = digest('4');
    assert_eq!(resumed(&case), Handoff::Refused(Refusal::Settings));
    case.settings = digest('4');
    assert_eq!(resumed(&case), runs(&["test"]));
    Ok(())
}

#[test]
fn a_digest_of_another_job_keeps_nothing() -> Outcome {
    let mut case = case(&runner_record())?;
    case.inputs = [("lint", 'b'), ("types", 'a'), ("docs", 'a'), ("test", 'a')]
        .into_iter()
        .map(|(job, mark)| (job.into(), digest(mark)))
        .collect();
    assert_eq!(resumed(&case), runs(&["lint", "types", "test"]));
    Ok(())
}

#[test]
fn all_left_work_runs_on_a_resume() -> Outcome {
    assert_eq!(resumed(&case(&going_on())?), runs(&["test", "docs"]));
    Ok(())
}

#[test]
fn each_refusal_has_its_word() {
    for (refusal, word) in [
        (Refusal::Unreadable("x".into()), "unreadable-record"),
        (Refusal::Settings, "settings-not-approved"),
        (Refusal::Provider, "provider-not-approved"),
    ] {
        assert_eq!(refusal.word(), word);
    }
}
