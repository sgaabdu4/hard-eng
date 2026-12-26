use ast_grep_core::AstGrep;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use hard_eng::blocked::{
    Blocked, Cause, Done, Facts, Kind, Known, Left, Next, Owner, Problem, Problems, Saved, Work,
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
const START_RUNNER: Next = Next::StartRunner { by: Owner::Person };
const SIGN_IN: Next = Next::SignIn { by: Owner::Person };
const WAIT_OR_CHOOSE: Next = Next::WaitOrChoose {
    by: Owner::AgentApp,
};

const APPROVE_PROVIDER: Next = Next::ApproveProvider { by: Owner::Person };

struct Lists {
    approved: Vec<String>,
    jobs: Vec<String>,
}

impl Lists {
    fn known(&self) -> Known<'_> {
        Known {
            approved: &self.approved,
            jobs: &self.jobs,
        }
    }
}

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
        job: "review".into(),
        provider: provider.into(),
        kind,
    }
}

fn facts(causes: Vec<Cause>, left: Vec<Left>) -> Facts {
    Facts {
        causes,
        tree: object('1'),
        base: object('2'),
        settings: digest('3'),
        done: vec![done("lint", 'a'), done("types", 'b')],
        left,
    }
}

fn runner_facts() -> Facts {
    facts(vec![runner("test")], vec![left("test", true)])
}

fn model_facts(kind: Kind) -> Facts {
    facts(vec![model("provider-a", kind)], vec![left("review", true)])
}

fn several_facts() -> Facts {
    facts(
        vec![
            runner("test"),
            model("provider-a", Kind::SignIn),
            model("provider-b", Kind::Quota),
        ],
        vec![
            left("docs", false),
            left("review", true),
            left("test", true),
        ],
    )
}

fn every_shape() -> Vec<Facts> {
    let mut shapes = vec![runner_facts(), several_facts()];
    shapes.extend(KINDS.map(model_facts));
    shapes
}

fn build(facts: &Facts) -> Result<Blocked, Problems> {
    Blocked::new(facts.clone())
}

fn read(value: &Value) -> Result<Saved, Problems> {
    Blocked::from_json(&value.to_string())
}

fn only(problem: Problem) -> Problems {
    Problems([problem].into())
}

fn own_next(facts: &Facts) -> Vec<Next> {
    let has = |wanted: &dyn Fn(&Cause) -> bool| facts.causes.iter().any(wanted);
    [
        (
            facts.causes.is_empty() || has(&|cause| matches!(cause, Cause::RunnerStopped { .. })),
            START_RUNNER,
        ),
        (
            has(&|cause| matches!(cause, Cause::Model { kind, .. } if *kind == Kind::SignIn)),
            SIGN_IN,
        ),
        (
            facts.left.iter().any(|left| !left.needs_blocked),
            Next::DoLeftWork,
        ),
        (
            has(&|cause| matches!(cause, Cause::Model { kind, .. } if *kind != Kind::SignIn)),
            WAIT_OR_CHOOSE,
        ),
    ]
    .into_iter()
    .filter_map(|(holds, action)| holds.then_some(action))
    .collect()
}

fn value_of(facts: &Facts) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&build(facts)?.to_json()?)?)
}

fn unchecked(facts: &Facts) -> Result<Value, serde_json::Error> {
    Ok(json!({
        "causes": serde_json::to_value(&facts.causes)?,
        "tree": facts.tree,
        "base": facts.base,
        "settings": facts.settings,
        "done": serde_json::to_value(&facts.done)?,
        "left": serde_json::to_value(&facts.left)?,
        "next": serde_json::to_value(own_next(facts))?,
    }))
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

fn field_of(pointer: &str) -> String {
    pointer
        .split('/')
        .filter(|part| !part.is_empty() && part.parse::<usize>().is_err())
        .collect::<Vec<_>>()
        .join(".")
}

fn named(problems: Problems) -> Vec<(&'static str, &'static str)> {
    let name = |problem| match problem {
        Problem::NotObject => ("not-object", ""),
        Problem::UnknownField => ("unknown", ""),
        Problem::Missing(field) => ("missing", field),
        Problem::Repeated(field) => ("repeated", field),
        Problem::Value(field) => ("value", field),
    };
    problems.0.into_iter().map(name).collect()
}

const LEVELS: [&str; 6] = [
    "",
    "/causes/0",
    "/causes/1",
    "/done/0",
    "/left/0",
    "/next/0",
];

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
            "/causes",
            "/causes/job",
            "/causes/kind",
            "/causes/provider",
            "/causes/type",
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
        let record = build(&shape)?;
        let text = record.to_json()?;
        assert_eq!(Blocked::from_json(&text)?.facts(), &shape);
        assert_eq!(read(&serde_json::from_str(&text)?)?.facts(), &shape);
    }
    Ok(())
}

#[test]
fn the_words_of_the_causes_and_the_next_actions_are_fixed() -> Outcome {
    let words = |shape: Facts| -> Result<(Value, Value), Box<dyn Error>> {
        let value = value_of(&shape)?;
        Ok((value["causes"].clone(), value["next"].clone()))
    };
    let model = |provider: &str, kind: &str| json!({"type": "model", "job": "review", "provider": provider, "kind": kind});
    let runner = json!({"type": "runner_stopped", "job": "test"});
    let start = json!({"type": "start_runner", "by": "person"});
    let sign_in = json!({"type": "sign_in", "by": "person"});
    let wait = json!({"type": "wait_or_choose", "by": "agent_app"});
    assert_eq!(
        words(several_facts())?,
        (
            json!([
                runner,
                model("provider-a", "sign_in"),
                model("provider-b", "quota")
            ]),
            json!([start, sign_in, {"type": "do_left_work"}, wait]),
        )
    );
    for (kind, word, action) in [
        (Kind::Quota, "quota", &wait),
        (Kind::SignIn, "sign_in", &sign_in),
        (Kind::Connection, "connection", &wait),
        (Kind::TimeOut, "time_out", &wait),
        (Kind::Silence, "silence", &wait),
    ] {
        assert_eq!(
            words(model_facts(kind))?,
            (json!([model("provider-a", word)]), json!([action]))
        );
    }
    Ok(())
}

#[test]
fn an_unknown_field_is_refused_with_no_name_at_every_level() -> Outcome {
    for pointer in LEVELS {
        let mut value = value_of(&several_facts())?;
        value
            .pointer_mut(pointer)
            .and_then(Value::as_object_mut)
            .ok_or("no such level")?
            .insert("planted-secret".into(), json!("x"));
        let wanted = if pointer == "/next/0" {
            Problem::Value("next")
        } else {
            Problem::UnknownField
        };
        assert_eq!(read(&value), Err(only(wanted)), "{pointer}");
    }
    Ok(())
}

#[test]
fn a_runner_cause_has_no_field_of_a_model_cause() -> Outcome {
    for (field, good) in [("provider", "provider-a"), ("kind", "quota")] {
        let mut value = value_of(&several_facts())?;
        value["causes"][0][field] = json!(good);
        assert_eq!(read(&value), Err(only(Problem::UnknownField)), "{field}");
    }
    Ok(())
}

#[test]
fn a_missing_field_is_refused_by_name_at_every_level() -> Outcome {
    let mut count = 0;
    for pointer in LEVELS {
        let whole = value_of(&several_facts())?;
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
            let field = field_of(&format!("{pointer}/{name}"));
            let wanted = if pointer == "/next/0" {
                ("value", "next")
            } else {
                ("missing", field.as_str())
            };
            assert_eq!(read(&value).map_err(named), Err(vec![wanted]));
            count += 1;
        }
    }
    assert_eq!(count, 19);
    Ok(())
}

#[test]
fn a_repeated_field_is_refused_by_name_at_every_level() -> Outcome {
    let text = build(&several_facts())?.to_json()?;
    for (first, field) in [
        ("\"causes\":", "causes"),
        ("\"tree\":", "tree"),
        ("\"type\":\"runner_stopped\"", "causes.type"),
        ("\"type\":\"model\"", "causes.type"),
        ("\"provider\":\"provider-a\"", "causes.provider"),
        ("\"kind\":\"sign_in\"", "causes.kind"),
        ("\"inputs\":", "done.inputs"),
        ("\"needs_blocked\":", "left.needs_blocked"),
        ("\"next\":", "next"),
    ] {
        assert!(text.contains(first), "{first} is not in {text}");
        let name = first.split(':').next().unwrap_or_default();
        let twice = text.replacen(first, &format!("{name}:\"x\",{first}"), 1);
        assert_eq!(
            Blocked::from_json(&twice),
            Err(only(Problem::Repeated(field)))
        );
    }
    let twice = text.replacen("\"by\":", "\"by\":\"person\",\"by\":", 1);
    assert_eq!(
        Blocked::from_json(&twice),
        Err(only(Problem::Value("next")))
    );
    Ok(())
}

#[test]
fn a_value_of_another_shape_is_refused_by_name() -> Outcome {
    let secret = json!("planted secret");
    let shapes = [
        json!(null),
        json!(7),
        json!(1.5),
        json!(-1),
        json!([secret]),
        json!({"planted secret": secret}),
        secret,
        json!(["runner_stopped", "test"]),
    ];
    let whole = value_of(&several_facts())?;
    for pointer in [
        "/causes",
        "/causes/0",
        "/causes/0/type",
        "/causes/0/job",
        "/causes/1/job",
        "/causes/1/provider",
        "/causes/1/kind",
        "/tree",
        "/base",
        "/settings",
        "/done",
        "/done/0/job",
        "/done/0/inputs",
        "/left",
        "/left/0/job",
        "/left/0/needs_blocked",
        "/next",
        "/next/0",
        "/next/0/type",
        "/next/0/by",
    ] {
        for shape in &shapes {
            let mut value = whole.clone();
            change(&mut value, pointer, shape.clone())?;
            let found = read(&value).map_err(named);
            let field = field_of(pointer);
            let is_next = pointer.starts_with("/next");
            let wanted = match (pointer, shape) {
                _ if is_next => vec![("value", "next")],
                ("/causes/0", Value::Object(_)) => vec![
                    ("unknown", ""),
                    ("missing", "causes.job"),
                    ("missing", "causes.type"),
                ],
                _ => vec![("value", field.as_str())],
            };
            assert_eq!(found, Err(wanted), "{pointer} {shape}");
        }
    }
    for text in [
        "",
        "{",
        "[]",
        "null",
        "\"planted secret\"",
        &format!("[{whole}]"),
        &format!("{whole}{whole}"),
    ] {
        let wanted = Err(only(Problem::NotObject));
        assert_eq!(Blocked::from_json(text), wanted, "{text}");
    }
    Ok(())
}

#[test]
fn a_word_off_the_closed_lists_is_refused() -> Outcome {
    for (pointer, bad, field) in [
        ("/causes/0/type", "other", "causes.type"),
        ("/causes/0/type", "Model", "causes.type"),
        ("/causes/1/kind", "other", "causes.kind"),
        ("/causes/1/kind", "Quota", "causes.kind"),
        ("/causes/1/kind", "", "causes.kind"),
        ("/next/0/type", "merge", "next"),
        ("/next/0/by", "agent_app", "next"),
    ] {
        let mut value = value_of(&several_facts())?;
        change(&mut value, pointer, json!(bad))?;
        let wanted = Err(only(Problem::Value(field)));
        assert_eq!(read(&value), wanted, "{pointer} {bad}");
    }
    Ok(())
}

#[test]
fn building_and_reading_refuse_the_same_facts_for_the_same_reason() -> Outcome {
    let alter = |change: &dyn Fn(&mut Facts)| {
        let mut facts = several_facts();
        change(&mut facts);
        facts
    };
    let texts = [
        "",
        " ",
        "Quota used up, try again",
        "person@example.invalid",
        "https://example.invalid/run",
        "/srv/work/file",
        "TOKEN_abc",
        "line\nbreak",
        "é",
    ];
    let mut cases: Vec<(Facts, Problem)> = Vec::new();
    for bad in texts {
        let text = || bad.to_owned();
        cases.extend([
            (
                alter(&|facts| facts.causes[0] = runner(bad)),
                Problem::Value("causes.job"),
            ),
            (
                alter(&|facts| {
                    facts.causes[1] = Cause::Model {
                        job: text(),
                        provider: "provider-a".into(),
                        kind: Kind::Quota,
                    }
                }),
                Problem::Value("causes.job"),
            ),
            (
                alter(&|facts| facts.causes[1] = model(bad, Kind::Quota)),
                Problem::Value("causes.provider"),
            ),
            (alter(&|facts| facts.tree = text()), Problem::Value("tree")),
            (alter(&|facts| facts.base = text()), Problem::Value("base")),
            (
                alter(&|facts| facts.settings = text()),
                Problem::Value("settings"),
            ),
            (
                alter(&|facts| facts.done[1].job = text()),
                Problem::Value("done.job"),
            ),
            (
                alter(&|facts| facts.done[1].inputs = text()),
                Problem::Value("done.inputs"),
            ),
            (
                alter(&|facts| facts.left[2].job = text()),
                Problem::Value("left.job"),
            ),
        ]);
    }
    let causes = |list: &[Cause]| facts(list.to_vec(), several_facts().left);
    let a = model("provider-a", Kind::Quota);
    let b = model("provider-b", Kind::Quota);
    for list in [
        &[][..],
        &[b.clone(), a.clone()],
        &[a.clone(), runner("test")],
        &[a.clone(), model("provider-a", Kind::SignIn)],
        &[a.clone(), a.clone()],
        &[runner("test"), runner("review")],
        &[a.clone(), b, a],
    ] {
        cases.push((causes(list), Problem::Value("causes")));
    }
    for (tree, base) in [(40, 64), (64, 40)] {
        let mixed = alter(&|facts| {
            facts.tree = "1".repeat(tree);
            facts.base = "2".repeat(base);
        });
        cases.push((mixed, Problem::Value("base")));
    }
    cases.extend([
        (
            alter(&|facts| facts.done.push(done("lint", 'c'))),
            Problem::Repeated("done.job"),
        ),
        (
            alter(&|facts| facts.left.push(left("docs", false))),
            Problem::Repeated("left.job"),
        ),
        (
            alter(&|facts| facts.done.push(done("test", 'c'))),
            Problem::Repeated("left.job"),
        ),
        (alter(&|facts| facts.left.clear()), Problem::Value("left")),
        (
            alter(&|facts| facts.left[2].needs_blocked = false),
            Problem::Value("left"),
        ),
        (
            alter(&|facts| facts.left[1].needs_blocked = false),
            Problem::Value("left"),
        ),
        (
            alter(&|facts| {
                facts.left.remove(1);
            }),
            Problem::Value("left"),
        ),
    ]);
    for (facts, wanted) in &cases {
        assert_eq!(build(facts), Err(only(*wanted)), "{facts:?}");
        assert_eq!(read(&unchecked(facts)?), Err(only(*wanted)), "{facts:?}");
    }
    assert_eq!(cases.len(), 97);
    Ok(())
}

#[test]
fn a_record_that_holds_a_name_off_the_lists_is_still_read_and_shows_none_of_it() -> Outcome {
    let whole = value_of(&several_facts())?;
    let places: [(&[&str], &[&str]); 5] = [
        (
            &["/causes/0/job", "/left/2/job"],
            &["causes.job", "left.job"],
        ),
        (
            &["/causes/1/job", "/causes/2/job", "/left/1/job"],
            &["causes.job", "left.job"],
        ),
        (&["/causes/2/provider"], &["causes.provider"]),
        (&["/done/0/job"], &["done.job"]),
        (&["/left/0/job"], &["left.job"]),
    ];
    for stranger in [
        "some-account",
        "550e8400-e29b-41d4-a716-446655440000",
        "sk-proj-0123456789abcdef0123456789abcdef",
    ] {
        for (pointers, fields) in places {
            let mut value = whole.clone();
            for pointer in pointers {
                change(&mut value, pointer, json!(stranger))?;
            }
            if fields == ["causes.provider"] {
                change(&mut value, "/causes/1/provider", json!("1"))?;
            }
            let mut case = case(&several_facts())?;
            case.record = value.to_string();
            let shown = format!("{:?}", resumed(&case));
            assert!(
                shown.starts_with("Ok") && !shown.contains(stranger),
                "{shown}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_record_is_made_and_read_at_one_place_each_and_only_a_made_one_is_written() -> Outcome {
    let doc = StrDoc::try_new(include_str!("../src/blocked.rs"), SupportLang::Rust)?;
    assert!(!doc.tree.root_node().has_error());
    let tree = AstGrep::doc(doc);
    let all: Vec<_> = tree.root().dfs().collect();
    let plain = "#[derive(Debug, Clone, PartialEq, Eq)]";
    for (name, door) in [
        ("Self", None),
        ("Facts", Some(("facts", ""))),
        ("Blocked", Some(("new", "draft.check(&mut found);"))),
        ("Saved", Some(("from_json", "draft.check(&mut found);"))),
    ] {
        let makes: Vec<_> = all
            .iter()
            .filter(|node| node.kind() == "struct_expression")
            .filter(|node| node.field("name").is_some_and(|found| found.text() == name))
            .collect();
        assert_eq!(makes.len(), usize::from(door.is_some()), "{name}");
        let Some((function, check)) = door else {
            continue;
        };
        let place = makes[0]
            .ancestors()
            .find(|node| node.kind() == "function_item")
            .ok_or("no function")?;
        let found = place.field("name").ok_or("no name")?;
        assert_eq!(found.text(), function, "{name}");
        assert!(place.text().contains(check), "{name}");
        let item = all
            .iter()
            .filter(|node| node.kind() == "struct_item")
            .find(|node| node.field("name").is_some_and(|found| found.text() == name))
            .ok_or("no struct")?;
        let derive = item.prev().ok_or("no derive")?;
        assert_eq!(derive.text(), plain, "{name}");
        assert!(!item.text().contains("serde"), "{name}");
    }
    Ok(())
}

#[test]
fn every_ascii_character_and_length_is_held_to_the_form_of_its_field() {
    let hex = |mark: char| mark.is_ascii_digit() || ('a'..='f').contains(&mark);
    let name = |mark: char| mark.is_ascii_digit() || mark.is_ascii_lowercase() || mark == '-';
    let with = |mark: char, length: usize| format!("a{mark}{}", "a".repeat(length - 2));
    for mark in (0..128).map(char::from) {
        for length in [40, 64] {
            let mut tree = runner_facts();
            tree.tree = with(mark, length);
            tree.base = "2".repeat(length);
            assert_eq!(build(&tree).is_ok(), hex(mark), "tree {mark:?} {length}");
            let mut base = runner_facts();
            base.tree = "1".repeat(length);
            base.base = with(mark, length);
            assert_eq!(build(&base).is_ok(), hex(mark), "base {mark:?} {length}");
        }
        let mut settings = runner_facts();
        settings.settings = with(mark, 64);
        assert_eq!(build(&settings).is_ok(), hex(mark), "settings {mark:?}");
        let mut inputs = runner_facts();
        inputs.done[0].inputs = with(mark, 64);
        assert_eq!(build(&inputs).is_ok(), hex(mark), "inputs {mark:?}");
        assert_eq!(holds_as_names(&with(mark, 3)), name(mark), "name {mark:?}");
    }
    for length in 0..=130 {
        let text = "a".repeat(length);
        let mut objects = runner_facts();
        objects.tree.clone_from(&text);
        objects.base.clone_from(&text);
        assert_eq!(build(&objects).is_ok(), length == 40 || length == 64);
        let mut digests = runner_facts();
        digests.settings.clone_from(&text);
        assert_eq!(build(&digests).is_ok(), length == 64);
        let mut inputs = runner_facts();
        inputs.done[1].inputs.clone_from(&text);
        assert_eq!(build(&inputs).is_ok(), length == 64);
        assert_eq!(holds_as_names(&text), (1..=64).contains(&length));
    }
    for (text, holds) in [
        ("-a", false),
        ("a-", false),
        ("a--b", false),
        ("a-b-1", true),
    ] {
        assert_eq!(holds_as_names(text), holds, "{text}");
    }
}

fn holds_as_names(text: &str) -> bool {
    let work = |job: &str| Facts {
        done: Vec::new(),
        ..facts(vec![runner(job)], vec![left(job, true)])
    };
    let mut by_provider = work("other");
    by_provider.causes = vec![Cause::Model {
        job: "other".into(),
        provider: text.into(),
        kind: Kind::Quota,
    }];
    let mut by_done = work("other");
    by_done.done = vec![done(text, 'a')];
    let mut by_left = work("other");
    by_left.left.push(left(text, false));
    let held = [work(text), by_provider, by_done, by_left].map(|facts| {
        let checked = unchecked(&facts).map(|value| read(&value));
        let is_read = checked.is_ok_and(|found| found.is_ok());
        (is_read, Blocked::new(facts).is_ok())
    });
    assert_eq!(held, [(held[0].0, held[0].0); 4], "{text:?}");
    held[0].0
}

#[test]
fn every_char_value_is_held_to_the_form_of_a_digest() {
    let mut shape = runner_facts();
    for mark in '\0'..=char::MAX {
        let rest = 64 - mark.len_utf8();
        let before = u32::from(mark) as usize % (rest + 1);
        let text = format!("{}{mark}{}", "a".repeat(before), "a".repeat(rest - before));
        shape.settings = text;
        let is_hex = matches!(mark, 'a'..='f' | '0'..='9');
        match Blocked::new(shape.clone()) {
            Ok(_) => assert!(is_hex, "{mark:?}"),
            Err(problem) => {
                assert!(!is_hex, "{mark:?}");
                assert_eq!(problem, only(Problem::Value("settings")), "{mark:?}");
            }
        }
    }
}

#[test]
fn each_problem_has_its_sentence() {
    for (problem, text) in [
        (
            Problem::NotObject,
            "the blocked record is not one JSON object",
        ),
        (
            Problem::UnknownField,
            "the blocked record has an unknown field",
        ),
        (
            Problem::Missing("left.job"),
            "the blocked record lacks `left.job`",
        ),
        (
            Problem::Repeated("done.job"),
            "the blocked record repeats `done.job`",
        ),
        (
            Problem::Value("tree"),
            "the blocked record has a refused value in `tree`",
        ),
    ] {
        assert_eq!(problem.to_string(), text);
    }
    let both = Problems([Problem::Value("tree"), Problem::Missing("base")].into());
    assert_eq!(
        both.to_string(),
        "the blocked record lacks `base`; the blocked record has a refused value in `tree`"
    );
}

const BAD: &str = "Bad Name";

type Change = fn(&mut Value) -> Outcome;

fn push(value: &mut Value, list: &str, entry: Value) -> Outcome {
    let list = value[list].as_array_mut().ok_or("no list")?;
    list.push(entry);
    Ok(())
}

/// Each check between fields: what it names, the fields that it reads and a change that breaks it.
const BETWEEN: [(Problem, &[&str], Change); 6] = [
    (Problem::Value("base"), &["tree", "base"], |value| {
        change(value, "/base", json!(digest('2')))
    }),
    (Problem::Repeated("done.job"), &["done.job"], |value| {
        push(value, "done", json!(done("types", 'c')))
    }),
    (
        Problem::Repeated("left.job"),
        &["done.job", "left.job"],
        |value| push(value, "left", json!(left("types", false))),
    ),
    (
        Problem::Value("causes"),
        &["causes.type", "causes.provider"],
        |value| push(value, "causes", json!(runner("review"))),
    ),
    (
        Problem::Value("left"),
        &["causes.job", "left.job", "left.needs_blocked"],
        |value| change(value, "/causes/0/job", json!("docs")),
    ),
    (
        Problem::Value("next"),
        &["causes.type", "causes.kind", "left.needs_blocked", "next"],
        |value| {
            let next = value["next"].as_array_mut().ok_or("no list")?;
            next.remove(0);
            Ok(())
        },
    ),
];

const OWN_FORM: [(Problem, Change); 13] = [
    (Problem::Value("tree"), |value| {
        change(value, "/tree", json!(BAD))
    }),
    (Problem::Value("base"), |value| {
        change(value, "/base", json!(BAD))
    }),
    (Problem::Value("settings"), |value| {
        change(value, "/settings", json!(BAD))
    }),
    (Problem::Value("done.job"), |value| {
        change(value, "/done/0/job", json!(BAD))
    }),
    (Problem::Value("done.inputs"), |value| {
        change(value, "/done/0/inputs", json!(BAD))
    }),
    (Problem::Value("causes.type"), |value| {
        change(value, "/causes/2/type", json!(BAD))
    }),
    (Problem::Value("causes.job"), |value| {
        change(value, "/causes/1/job", json!(BAD))
    }),
    (Problem::Value("causes.kind"), |value| {
        change(value, "/causes/1/kind", json!(BAD))
    }),
    (Problem::Value("causes.provider"), |value| {
        change(value, "/causes/2/provider", json!(BAD))
    }),
    (Problem::Value("left.job"), |value| {
        change(value, "/left/0/job", json!(BAD))
    }),
    (Problem::Value("left.needs_blocked"), |value| {
        change(value, "/left/1/needs_blocked", json!(BAD))
    }),
    (Problem::Missing("left.job"), |value| {
        let entry = value.pointer_mut("/left/2").and_then(Value::as_object_mut);
        entry.ok_or("no entry")?.remove("job");
        Ok(())
    }),
    (Problem::Value("next"), |value| {
        push(value, "next", json!({"type": "merge"}))
    }),
];

#[test]
fn each_form_fault_is_named_and_each_check_between_good_fields_too() -> Outcome {
    let whole = value_of(&several_facts())?;
    let all = BETWEEN.len() + OWN_FORM.len();
    let mut count = 0;
    for faults in 1_usize..1 << all {
        let planted = faults.count_ones() as usize;
        if planted > 3 && planted < all - 2 {
            continue;
        }
        let has = |place: usize| faults & (1 << place) != 0;
        let mut value = whole.clone();
        for (place, (_, _, plant)) in BETWEEN.iter().enumerate() {
            if has(place) {
                plant(&mut value)?;
            }
        }
        let mut wanted = BTreeSet::new();
        for (place, (problem, plant)) in OWN_FORM.iter().enumerate() {
            if has(BETWEEN.len() + place) {
                plant(&mut value)?;
                wanted.insert(*problem);
            }
        }
        let failed = named(Problems(wanted.clone()));
        for (place, (problem, reads, _)) in BETWEEN.iter().enumerate() {
            if has(place) && !failed.iter().any(|(_, field)| reads.contains(field)) {
                wanted.insert(*problem);
            }
        }
        assert_eq!(read(&value), Err(Problems(wanted)), "{faults:b}");
        count += 1;
    }
    assert_eq!(count, 1_350);
    Ok(())
}

fn lists_up_to<T: Copy>(length: usize, words: &[T]) -> Vec<Vec<T>> {
    let mut all = vec![Vec::new()];
    let mut start = 0;
    for _ in 0..length {
        let end = all.len();
        for place in start..end {
            for word in words {
                let mut longer: Vec<T> = all[place].clone();
                longer.push(*word);
                all.push(longer);
            }
        }
        start = end;
    }
    all
}

fn as_result(wanted: BTreeSet<Problem>) -> Result<(), Problems> {
    if wanted.is_empty() {
        Ok(())
    } else {
        Err(Problems(wanted))
    }
}

fn with_name(shape: &Facts, new: &str) -> Facts {
    let mut shape = shape.clone();
    let rename = |name: &mut String| {
        if name == BAD {
            *name = new.into();
        }
    };
    for cause in &mut shape.causes {
        match cause {
            Cause::RunnerStopped { job } => rename(job),
            Cause::Model { job, provider, .. } => {
                rename(job);
                rename(provider);
            }
        }
    }
    shape.done.iter_mut().for_each(|done| rename(&mut done.job));
    shape.left.iter_mut().for_each(|left| rename(&mut left.job));
    shape
}

/// A bad name fails its form. `stranger` has a good form, so each check runs.
fn hold_problems(shape: &Facts, wanted: &dyn Fn(bool) -> BTreeSet<Problem>) -> Outcome {
    let found = read(&unchecked(shape)?).map(|_| ());
    assert_eq!(found, as_result(wanted(true)), "read {shape:?}");
    let found = build(shape).map(|_| ());
    assert_eq!(found, as_result(wanted(true)), "built {shape:?}");
    let off_list = with_name(shape, "stranger");
    let found = build(&off_list).map(|_| ());
    assert_eq!(found, as_result(wanted(false)), "off {off_list:?}");
    Ok(())
}

#[test]
fn the_order_of_the_causes_is_judged_only_when_each_provider_name_is_good() -> Outcome {
    let words = ["", "provider-a", "provider-b", BAD];
    let mut count = 0;
    for providers in lists_up_to(3, &words) {
        let causes = providers.iter().map(|provider| match *provider {
            "" => runner("test"),
            provider => model(provider, Kind::Quota),
        });
        let shape = facts(causes.collect(), several_facts().left);
        let has_bad = providers.contains(&BAD);
        let wanted = |is_bad_form: bool| {
            let mut wanted = BTreeSet::new();
            if has_bad && is_bad_form {
                wanted.insert(Problem::Value("causes.provider"));
            }
            let names: Vec<&str> = providers
                .iter()
                .map(|name| if *name == BAD { "stranger" } else { *name })
                .collect();
            let is_wrong = (1..names.len()).any(|place| names[place - 1] >= names[place]);
            if names.is_empty() || (is_wrong && !(has_bad && is_bad_form)) {
                wanted.insert(Problem::Value("causes"));
            }
            wanted
        };
        hold_problems(&shape, &wanted)?;
        count += 1;
    }
    assert_eq!(count, 85);
    Ok(())
}

#[test]
fn a_check_between_two_lists_runs_only_when_each_name_and_list_is_good() -> Outcome {
    let names = ["review", "test", BAD];
    let entries: Vec<(&str, bool)> = names
        .iter()
        .flat_map(|name| [(*name, true), (*name, false)])
        .collect();
    let mut count = 0;
    for stopped in lists_up_to(2, &names) {
        let causes: Vec<Cause> = match stopped[..] {
            [] => Vec::new(),
            [job] => vec![runner(job)],
            [first, second, ..] => vec![
                runner(first),
                Cause::Model {
                    job: second.into(),
                    provider: "provider-a".into(),
                    kind: Kind::Quota,
                },
            ],
        };
        for work in lists_up_to(2, &entries) {
            for finished in lists_up_to(2, &names) {
                let mut shape = facts(
                    causes.clone(),
                    work.iter().map(|(job, flag)| left(job, *flag)).collect(),
                );
                shape.done = finished.iter().map(|job| done(job, 'a')).collect();
                let jobs: Vec<&str> = work.iter().map(|(job, _)| *job).collect();
                let waiting: Vec<&str> = work
                    .iter()
                    .filter(|(_, waits)| *waits)
                    .map(|(job, _)| *job)
                    .collect();
                let twice = |names: &[&str], from: usize| {
                    (from..names.len()).any(|place| names[..place].contains(&names[place]))
                };
                let wanted = |is_bad_form: bool| {
                    let is_good = |list: &[&str]| !(is_bad_form && list.contains(&BAD));
                    let is_left = !waiting.is_empty();
                    let mut found = Vec::new();
                    found.extend(stopped.is_empty().then_some(Problem::Value("causes")));
                    found.extend((!is_left).then_some(Problem::Value("left")));
                    for (field, list) in [
                        ("causes.job", &stopped),
                        ("done.job", &finished),
                        ("left.job", &jobs),
                    ] {
                        if is_bad_form && list.contains(&BAD) {
                            found.push(Problem::Value(field));
                        }
                    }
                    if is_good(&finished) && twice(&finished, 0) {
                        found.push(Problem::Repeated("done.job"));
                    }
                    let both = [finished.clone(), jobs.clone()].concat();
                    if is_left && is_good(&both) && twice(&both, finished.len()) {
                        found.push(Problem::Repeated("left.job"));
                    }
                    let is_held = stopped.iter().all(|job| waiting.contains(job));
                    if is_good(&stopped) && is_good(&jobs) && !is_held {
                        found.push(Problem::Value("left"));
                    }
                    found.into_iter().collect()
                };
                hold_problems(&shape, &wanted)?;
                count += 1;
            }
        }
    }
    assert_eq!(count, 7_267);
    Ok(())
}

#[test]
fn a_part_that_cannot_be_read_hides_no_other_form_fault_and_makes_none() -> Outcome {
    let start = json!({"type": "start_runner", "by": "person"});
    let sign_in = json!({"type": "sign_in", "by": "person"});
    let wait = json!({"type": "wait_or_choose", "by": "agent_app"});
    let approve = json!({"type": "approve_provider", "by": "person"});
    let free = json!({"type": "do_left_work"});
    let free_only = json!([{"job": "docs", "needs_blocked": false}]);
    let bad_kind = ("/causes/1/kind", json!(1));
    let mut rows = vec![
        (
            vec![("/left/2/needs_blocked", json!(1))],
            vec![("value", "left.needs_blocked")],
        ),
        (
            vec![("/left", json!([{"job": "test", "needs_blocked": 1}]))],
            vec![("value", "left.needs_blocked")],
        ),
        (vec![("/left/2", json!(1))], vec![("value", "left")]),
        (
            vec![("/causes/0", json!({"type": "x", "kind": 1}))],
            vec![
                ("missing", "causes.job"),
                ("value", "causes.kind"),
                ("value", "causes.type"),
            ],
        ),
        (
            vec![(
                "/causes/0",
                json!({"type": "x", "job": BAD, "provider": BAD, "more": 1}),
            )],
            vec![
                ("unknown", ""),
                ("value", "causes.job"),
                ("value", "causes.provider"),
                ("value", "causes.type"),
            ],
        ),
        (
            vec![("/causes", json!(1)), ("/next", json!([sign_in, free]))],
            vec![("value", "causes")],
        ),
        (vec![("/causes", json!([]))], vec![("value", "causes")]),
        (
            vec![("/causes", json!([])), ("/next", json!([]))],
            vec![("value", "causes"), ("value", "next")],
        ),
        (
            vec![("/tree", json!(1)), ("/next", json!([sign_in]))],
            vec![("value", "next"), ("value", "tree")],
        ),
        (
            vec![("/done", json!([1, done("lint", 'a'), done("lint", 'a')]))],
            vec![("value", "done")],
        ),
        (
            vec![
                ("/done", json!([1, done("lint", 'a')])),
                ("/left/0/job", json!("lint")),
            ],
            vec![("value", "done")],
        ),
        (
            vec![("/left/2", json!(1)), ("/left/0/job", json!("review"))],
            vec![("value", "left")],
        ),
        (
            vec![("/causes/2", json!(1)), ("/causes/0/job", json!("docs"))],
            vec![("value", "causes")],
        ),
        (
            vec![("/tree", json!(digest('1'))), ("/settings", json!(1))],
            vec![("value", "base"), ("value", "settings")],
        ),
        (
            vec![
                ("/left/2/needs_blocked", json!(1)),
                ("/next", json!([sign_in])),
            ],
            vec![("value", "left.needs_blocked")],
        ),
    ];
    let by_agent = json!({"type": "start_runner", "by": "agent_app"});
    for (next, holds) in [
        (json!([wait]), true),
        (json!([start]), true),
        (json!([sign_in, free]), true),
        (json!([free, sign_in]), true),
        (json!([free]), false),
        (json!([free, free]), false),
        (json!([approve]), false),
        (json!([start, approve]), false),
        (json!([by_agent]), false),
        (json!([start, 1]), false),
        (json!([]), false),
        (json!(1), false),
    ] {
        for (change, field) in [
            (bad_kind.clone(), "causes.kind"),
            (("/causes", json!(1)), "causes"),
            (("/left", json!(1)), "left"),
        ] {
            let mut wanted = vec![("value", field)];
            if !holds {
                wanted.push(("value", "next"));
            }
            rows.push((vec![change, ("/next", next.clone())], wanted));
        }
    }
    for causes in [json!([]), json!(1)] {
        for left in [json!([]), free_only.clone()] {
            rows.push((
                vec![("/causes", causes.clone()), ("/left", left)],
                vec![("value", "causes"), ("value", "left")],
            ));
        }
    }
    for (changes, wanted) in rows {
        let mut value = value_of(&several_facts())?;
        for (pointer, new) in &changes {
            change(&mut value, pointer, new.clone())?;
        }
        assert_eq!(read(&value).map_err(named), Err(wanted), "{changes:?}");
    }
    for left in [json!([]), free_only] {
        let mut value = value_of(&several_facts())?;
        change(&mut value, "/left", left.clone())?;
        let twice = value
            .to_string()
            .replacen("\"causes\":", "\"causes\":1,\"causes\":", 1);
        let wanted = vec![("repeated", "causes"), ("value", "left")];
        let found = Blocked::from_json(&twice).map_err(named);
        assert_eq!(found, Err(wanted), "{left}");
        value
            .as_object_mut()
            .ok_or("not an object")?
            .remove("causes");
        let wanted = vec![("missing", "causes"), ("value", "left")];
        assert_eq!(read(&value).map_err(named), Err(wanted), "{left}");
    }
    Ok(())
}

#[test]
fn a_problem_repeats_nothing_of_the_input() -> Outcome {
    let whole = value_of(&several_facts())?;
    let secrets = [
        "sk-live-secret /srv/work/file",
        "Bearer_SECRET_KEY",
        "ghp_SECRET_https://example.invalid/repo",
        "planted secret",
        "missing field `tree`",
    ];
    let mut spots = BTreeSet::new();
    paths(&whole, "", &mut spots);
    for secret in secrets {
        let mut values = Vec::new();
        for spot in &spots {
            let at = match spot.split('/').skip(1).collect::<Vec<_>>()[..] {
                [list, field] => format!("/{list}/1/{field}"),
                _ => spot.clone(),
            };
            let mut value = whole.clone();
            change(&mut value, &at, json!(secret))?;
            values.push(value);
        }
        for pointer in LEVELS {
            let mut value = whole.clone();
            value
                .pointer_mut(pointer)
                .and_then(Value::as_object_mut)
                .ok_or("no such level")?
                .insert(secret.into(), json!(1));
            values.push(value);
        }
        assert_eq!(values.len(), 23);
        for value in values {
            let problem = read(&value).err().ok_or("the record was read")?;
            let mut case = case(&several_facts())?;
            case.record = value.to_string();
            let shown = format!("{problem} {problem:?} {:?}", resumed(&case));
            assert!(!shown.contains(secret), "{shown}");
        }
    }
    Ok(())
}

const PROVIDERS: [&str; 4] = ["provider-a", "provider-b", "provider-c", "provider-z"];

fn approved(count: usize) -> Vec<String> {
    PROVIDERS[..count]
        .iter()
        .map(|name| (*name).into())
        .collect()
}

#[test]
fn the_next_actions_follow_from_the_causes_and_the_left_work() -> Outcome {
    let kinds = || [None].into_iter().chain(KINDS.map(Some));
    let mut count = 0;
    for by_runner in [false, true] {
        for first in kinds() {
            for second in kinds() {
                for free in [false, true] {
                    let mut causes = Vec::new();
                    if by_runner {
                        causes.push(runner("test"));
                    }
                    causes.extend(first.map(|kind| model("provider-a", kind)));
                    causes.extend(second.map(|kind| model("provider-b", kind)));
                    if causes.is_empty() {
                        continue;
                    }
                    let waiting = [left("review", true), left("test", true)];
                    let model_kinds = [first, second];
                    let signs = model_kinds.contains(&Some(Kind::SignIn));
                    let waits = [Kind::Quota, Kind::Connection, Kind::TimeOut, Kind::Silence]
                        .iter()
                        .any(|kind| model_kinds.contains(&Some(*kind)));
                    let mut wanted = Vec::new();
                    if by_runner {
                        wanted.push(START_RUNNER);
                    }
                    if signs {
                        wanted.push(SIGN_IN);
                    }
                    if free {
                        wanted.push(Next::DoLeftWork);
                    }
                    if waits {
                        wanted.push(WAIT_OR_CHOOSE);
                    }
                    for place in 0..=waiting.len() {
                        let mut work = waiting.to_vec();
                        work.insert(place, left("docs", !free));
                        let record = build(&facts(causes.clone(), work))?;
                        let written: Value = serde_json::from_str(&record.to_json()?)?;
                        assert_eq!(written["next"], json!(wanted), "{record:?}");
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 426);
    Ok(())
}

#[test]
fn a_record_with_any_other_next_action_is_not_read() -> Outcome {
    let words = [
        json!({"type": "start_runner", "by": "person"}),
        json!({"type": "sign_in", "by": "person"}),
        json!({"type": "do_left_work"}),
        json!({"type": "wait_or_choose", "by": "agent_app"}),
        json!({"type": "start_runner", "by": "agent_app"}),
        json!({"type": "sign_in", "by": "agent_app"}),
        json!({"type": "wait_or_choose", "by": "person"}),
        json!({"type": "do_left_work", "by": "person"}),
        json!({"type": "approve_provider", "by": "person"}),
    ];
    let mut lists = vec![Vec::new()];
    for length in 0..4 {
        let longest: Vec<Vec<Value>> = lists
            .iter()
            .filter(|list| list.len() == length)
            .cloned()
            .collect();
        for list in longest {
            for word in &words {
                let mut longer = list.clone();
                longer.push(word.clone());
                lists.push(longer);
            }
        }
    }
    assert_eq!(lists.len(), 7381);
    for (shape, wanted) in [
        (runner_facts(), &words[..1]),
        (model_facts(Kind::SignIn), &words[1..2]),
        (model_facts(Kind::Quota), &words[3..4]),
        (several_facts(), &words[..4]),
    ] {
        let mut value = value_of(&shape)?;
        for list in &lists {
            value["next"] = json!(list);
            let found = read(&value).map(|_| ());
            let expected = if list == wanted {
                Ok(())
            } else {
                Err(only(Problem::Value("next")))
            };
            assert_eq!(found, expected, "{list:?}");
        }
    }
    Ok(())
}

#[test]
fn a_stopped_runner_shows_its_cause_the_work_left_and_the_next_action() -> Outcome {
    let value = value_of(&runner_facts())?;
    assert_eq!(
        value["causes"],
        json!([{"type": "runner_stopped", "job": "test"}])
    );
    assert_eq!(
        value["left"],
        json!([{"job": "test", "needs_blocked": true}])
    );
    assert_eq!(
        value["next"],
        json!([{"type": "start_runner", "by": "person"}])
    );
    assert_ne!(value, value_of(&model_facts(Kind::Quota))?);
    Ok(())
}

#[test]
fn a_used_up_account_shows_the_work_left_and_differs_from_a_runner_stop() -> Outcome {
    let value = value_of(&model_facts(Kind::Quota))?;
    assert_eq!(
        value["left"],
        json!([{"job": "review", "needs_blocked": true}])
    );
    assert_ne!(value, value_of(&runner_facts())?);
    Ok(())
}

struct Case {
    record: String,
    inputs: BTreeMap<String, String>,
    lists: Lists,
}

fn case(record: &Facts) -> Result<Case, Box<dyn Error>> {
    let done = record.done.iter().map(|done| done.job.clone());
    let left = record.left.iter().map(|left| left.job.clone());
    Ok(Case {
        record: build(record)?.to_json()?,
        inputs: record
            .done
            .iter()
            .map(|done| (done.job.clone(), done.inputs.clone()))
            .collect(),
        lists: Lists {
            approved: approved(2),
            jobs: done.chain(left).collect(),
        },
    })
}

fn resumed(case: &Case) -> Result<Work, Problems> {
    Ok(Blocked::from_json(&case.record)?.work(&case.lists.known(), &case.inputs))
}

fn runs(
    kept: &[Done],
    again: &[&str],
    blocked: &[&str],
    free: &[&str],
    next: &[Next],
) -> Result<Work, Problems> {
    let names = |list: &[&str]| list.iter().map(|job| (*job).into()).collect();
    Ok(Work {
        kept: kept.to_vec(),
        again: names(again),
        left_blocked: names(blocked),
        left_free: names(free),
        next: next.to_vec(),
    })
}

fn both_done() -> [Done; 2] {
    [done("lint", 'a'), done("types", 'b')]
}

#[test]
fn every_resume_input_gets_the_answer_of_the_rule() -> Outcome {
    let mut count = 0;
    for (shape, waiting, action) in [
        (runner_facts(), "test", START_RUNNER),
        (model_facts(Kind::Quota), "review", WAIT_OR_CHOOSE),
    ] {
        for lint in [Some('a'), Some('c'), None] {
            for types in [Some('b'), Some('c'), None] {
                let mut case = case(&shape)?;
                case.inputs = [("lint", lint), ("types", types)]
                    .into_iter()
                    .filter_map(|(job, mark)| Some((job.into(), digest(mark?))))
                    .collect();
                let [lint_done, types_done] = both_done();
                let (kept, again) = match (lint, types) {
                    (Some('a'), Some('b')) => (vec![lint_done, types_done], vec![]),
                    (Some('a'), _) => (vec![lint_done], vec!["types"]),
                    (_, Some('b')) => (vec![types_done], vec!["lint"]),
                    _ => (vec![], vec!["lint", "types"]),
                };
                let more = !again.is_empty();
                let next: &[Next] = match (more, action) {
                    (false, action) => &[action],
                    (true, START_RUNNER) => &[START_RUNNER, Next::DoLeftWork],
                    (true, action) => &[Next::DoLeftWork, action],
                };
                let wanted = runs(&kept, &again, &[waiting], &[], next);
                assert_eq!(resumed(&case), wanted, "{lint:?} {types:?}");
                count += 1;
            }
        }
    }
    assert_eq!(count, 18);
    Ok(())
}

#[test]
fn a_record_that_names_what_the_base_no_longer_lists_still_saves_work() -> Outcome {
    let mut case = case(&model_facts(Kind::Quota))?;
    case.lists.approved = vec!["provider-b".into()];
    assert!(resumed(&case).is_ok(), "{:?}", resumed(&case));
    let mut case = self::case(&runner_facts())?;
    case.lists.jobs.retain(|job| job != "types");
    assert!(resumed(&case).is_ok(), "{:?}", resumed(&case));
    Ok(())
}

#[test]
fn a_dropped_provider_strands_no_job() -> Outcome {
    for kind in KINDS {
        let alone = model_facts(kind);
        let mut with_free = alone.clone();
        with_free.left.push(left("docs", false));
        for (shape, free) in [(alone, &[][..]), (with_free, &["docs"][..])] {
            let mut case = case(&shape)?;
            case.lists.approved = vec!["provider-b".into()];
            assert_eq!(
                resumed(&case),
                runs(&both_done(), &["review"], &[], free, &[Next::DoLeftWork]),
                "{kind:?} {free:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_stopped_runner_holds_all_the_work_that_needs_the_blocked_part() -> Outcome {
    let waiting = vec![left("test", true), left("review", true)];
    let mut case = case(&facts(vec![runner("test")], waiting))?;
    assert_eq!(
        resumed(&case),
        runs(&both_done(), &[], &["test", "review"], &[], &[START_RUNNER])
    );
    case.lists.jobs.retain(|job| job != "test");
    assert_eq!(
        resumed(&case),
        runs(&both_done(), &[], &["review"], &[], &[START_RUNNER])
    );
    Ok(())
}

#[test]
fn a_model_cause_of_a_dropped_job_holds_the_other_waiting_work_while_approved() -> Outcome {
    for kind in KINDS {
        let action = if kind == Kind::SignIn {
            SIGN_IN
        } else {
            WAIT_OR_CHOOSE
        };
        let waiting = vec![left("review", true), left("test", true)];
        let mut case = case(&facts(vec![model("provider-a", kind)], waiting))?;
        case.lists.jobs.retain(|job| job != "review");
        assert_eq!(
            resumed(&case),
            runs(&both_done(), &[], &["test"], &[], &[action]),
            "{kind:?}"
        );
        case.lists.approved = vec!["provider-b".into()];
        assert_eq!(
            resumed(&case),
            runs(&both_done(), &["test"], &[], &[], &[Next::DoLeftWork]),
            "{kind:?}"
        );
    }
    Ok(())
}

#[test]
fn a_dropped_job_gives_no_action() -> Outcome {
    let mut shapes = vec![runner_facts()];
    shapes.extend(KINDS.map(model_facts));
    for shape in shapes {
        for approved in [&[][..], &["provider-a"], &["provider-b"]] {
            for (jobs, kept) in [
                (&["lint", "types"][..], &both_done()[..]),
                (&["lint"], &both_done()[..1]),
                (&[], &[]),
            ] {
                let mut case = case(&shape)?;
                case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                case.lists.jobs = jobs.iter().map(|name| (*name).into()).collect();
                assert_eq!(
                    resumed(&case),
                    runs(kept, &[], &[], &[], &[]),
                    "{shape:?} {approved:?} {jobs:?}"
                );
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stop {
    job: &'static str,
    model: Option<(&'static str, Kind)>,
}

fn stop_shapes() -> Vec<Vec<Stop>> {
    let runner = |job| Stop { job, model: None };
    let model = |provider, kind| Stop {
        job: "review",
        model: Some((provider, kind)),
    };
    let mut shapes = vec![vec![runner("test")]];
    for kind in KINDS {
        let first = model("provider-a", kind);
        shapes.extend([
            vec![first],
            vec![runner("test"), first],
            vec![runner("review"), first],
            vec![first, model("provider-b", Kind::Quota)],
            vec![first, model("provider-b", Kind::SignIn)],
        ]);
    }
    shapes
}

fn stopped_facts(stops: &[Stop], free_at: Option<usize>, has_third: bool) -> Facts {
    let causes = stops
        .iter()
        .map(|stop| match stop.model {
            None => runner(stop.job),
            Some((provider, kind)) => model(provider, kind),
        })
        .collect();
    let mut work = vec![left("test", true), left("review", true)];
    if has_third {
        work.push(left("build", true));
    }
    if let Some(place) = free_at {
        work.insert(place, left("docs", false));
    }
    facts(causes, work)
}

struct Row<'a> {
    stops: &'a [Stop],
    lists: &'a Lists,
    has_free: bool,
    types_kept: bool,
}

impl Row<'_> {
    fn is_listed(&self, job: &str) -> bool {
        self.lists.jobs.iter().any(|listed| listed == job)
    }

    fn is_approved(&self, provider: &str) -> bool {
        self.lists.approved.iter().any(|listed| listed == provider)
    }

    fn waiting(&self) -> BTreeSet<&'static str> {
        ["test", "review", "build"]
            .into_iter()
            .filter(|job| self.is_listed(job))
            .collect()
    }

    fn blocks(&self, stop: &Stop) -> bool {
        !self.waiting().is_empty()
            && stop
                .model
                .is_none_or(|(provider, _)| self.is_approved(provider))
    }

    fn part_of(&self, job: &str) -> &'static str {
        let is_blocked = self.waiting().contains(job);
        match job {
            "lint" => "kept",
            "types" if self.types_kept => "kept",
            "docs" if self.has_free => "left_free",
            _ if is_blocked && self.stops.iter().any(|stop| self.blocks(stop)) => "left_blocked",
            _ => "again",
        }
    }

    fn waits_for(&self, action: Next) -> bool {
        self.stops
            .iter()
            .filter(|stop| self.blocks(stop))
            .any(|stop| match stop.model {
                None => action == START_RUNNER,
                Some((_, Kind::SignIn)) => action == SIGN_IN,
                Some(_) => action == WAIT_OR_CHOOSE,
            })
    }

    fn hold_parts(&self, work: &Work) {
        let kept: Vec<String> = work.kept.iter().map(|done| done.job.clone()).collect();
        let mut count = 0;
        for (part, jobs) in [
            ("kept", &kept),
            ("again", &work.again),
            ("left_blocked", &work.left_blocked),
            ("left_free", &work.left_free),
        ] {
            let places: Vec<Option<usize>> = jobs
                .iter()
                .map(|job| self.lists.jobs.iter().position(|listed| listed == job))
                .collect();
            assert!(places.iter().all(Option::is_some), "{part} {work:?}");
            assert!(places.is_sorted_by(|one, two| one < two), "{part} {work:?}");
            for job in jobs {
                assert_eq!(self.part_of(job), part, "{job} {work:?}");
                count += 1;
            }
        }
        assert_eq!(count, self.lists.jobs.len(), "{work:?}");
    }

    fn hold_actions(&self, work: &Work) {
        let can_run = !work.again.is_empty() || !work.left_free.is_empty();
        let has_work = can_run || !work.left_blocked.is_empty();
        assert_eq!(work.next.is_empty(), !has_work, "{work:?}");
        self.hold_steps(&work.next, can_run);
        let held: BTreeSet<&str> = work.left_blocked.iter().map(String::as_str).collect();
        let has_step = work.next.iter().any(|action| *action != Next::DoLeftWork);
        let wanted = if has_step {
            self.waiting()
        } else {
            BTreeSet::new()
        };
        assert_eq!(held, wanted, "{work:?}");
    }

    fn hold_steps(&self, found: &[Next], can_run: bool) {
        assert!(in_order(found), "{found:?}");
        for action in [START_RUNNER, SIGN_IN] {
            assert_eq!(found.contains(&action), self.waits_for(action), "{found:?}");
        }
        assert!(!found.contains(&APPROVE_PROVIDER), "{found:?}");
        let chooses = self.waits_for(WAIT_OR_CHOOSE);
        assert_eq!(found.contains(&WAIT_OR_CHOOSE), chooses, "{found:?}");
        assert_eq!(found.contains(&Next::DoLeftWork), can_run, "{found:?}");
    }
}

fn in_order(found: &[Next]) -> bool {
    let order = [
        START_RUNNER,
        SIGN_IN,
        APPROVE_PROVIDER,
        Next::DoLeftWork,
        WAIT_OR_CHOOSE,
    ];
    let places = found
        .iter()
        .map(|action| order.iter().position(|known| known == action));
    places.is_sorted_by(|one, two| one < two)
}

#[test]
fn every_answer_follows_the_present_lists() -> Outcome {
    let mut count = 0;
    let places = [None, Some(0), Some(1), Some(2)];
    let shapes = stop_shapes()
        .into_iter()
        .flat_map(|stops| [false, true].map(|third| (stops.clone(), third)));
    for (stops, has_third) in shapes {
        for free_at in places {
            let shape = stopped_facts(&stops, free_at, has_third);
            let mut case = case(&shape)?;
            for approved in [
                &[][..],
                &["provider-a"],
                &["provider-b"],
                &["provider-c", "provider-b"],
                &["provider-c", "provider-b", "provider-a"],
            ] {
                case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                for off in 0..16 {
                    let types_kept = off % 3 != 0;
                    case.lists.jobs = [
                        ("types", true),
                        ("review", off & 1 == 0),
                        ("joined", off & 2 == 0),
                        ("docs", off & 4 == 0),
                        ("build", has_third),
                        ("lint", true),
                        ("test", off & 8 == 0),
                    ]
                    .into_iter()
                    .filter(|(_, stays)| *stays)
                    .map(|(job, _)| job.into())
                    .collect();
                    let mark = if types_kept { 'b' } else { 'c' };
                    case.inputs.insert("types".into(), digest(mark));
                    let row = Row {
                        stops: &stops,
                        lists: &case.lists,
                        has_free: free_at.is_some(),
                        types_kept,
                    };
                    let work = resumed(&case)?;
                    row.hold_parts(&work);
                    row.hold_actions(&work);
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 16_640);
    Ok(())
}

#[test]
fn an_empty_job_list_gives_no_work_and_no_action() -> Outcome {
    for stops in stop_shapes() {
        for free_at in [None, Some(0), Some(1), Some(2)] {
            let mut case = case(&stopped_facts(&stops, free_at, true))?;
            case.lists.jobs.clear();
            for approved in [&[][..], &["provider-a"], &["provider-c", "provider-b"]] {
                case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                assert_eq!(resumed(&case), runs(&[], &[], &[], &[], &[]));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Listed,
    Dropped,
    Renamed,
}

fn job_lists() -> Vec<BTreeMap<&'static str, Place>> {
    let mut lists = vec![BTreeMap::new()];
    for job in ["docs", "lint", "review", "test", "types"] {
        lists = lists
            .iter()
            .flat_map(|list| {
                [Place::Listed, Place::Dropped, Place::Renamed].map(|place| {
                    let mut longer = list.clone();
                    longer.insert(job, place);
                    longer
                })
            })
            .collect();
    }
    lists
}

#[test]
fn a_changed_base_never_makes_a_good_record_unreadable_and_decides_the_work() -> Outcome {
    let mut no_runner = several_facts();
    no_runner.causes.remove(0);
    let mut count = 0;
    for (has_runner, a, b) in (0..8).map(|n| (n & 4 == 0, n & 2 == 0, n & 1 == 0)) {
        let shape = if has_runner {
            several_facts()
        } else {
            no_runner.clone()
        };
        for places in job_lists() {
            for (joined, lint, types) in (0..8).map(|n| (n & 1 == 0, n & 2 == 0, n & 4 == 0)) {
                let mut case = case(&shape)?;
                case.lists.approved = [("provider-a", a), ("provider-b", b), ("provider-c", true)]
                    .into_iter()
                    .filter(|(_, stays)| *stays)
                    .map(|(name, _)| name.into())
                    .collect();
                case.lists.jobs = places
                    .iter()
                    .filter_map(|(job, place)| match place {
                        Place::Listed => Some((*job).to_owned()),
                        Place::Dropped => None,
                        Place::Renamed => Some(format!("{job}-2")),
                    })
                    .chain(joined.then(|| "joined".into()))
                    .collect();
                for (job, equal) in [("lint", lint), ("types", types)] {
                    if !equal {
                        case.inputs.insert(job.into(), digest('c'));
                    }
                }
                let listed = |job: &str| places.get(job) == Some(&Place::Listed);
                let Ok(work) = resumed(&case) else {
                    return Err(format!("{places:?} {a} {b}: {:?}", resumed(&case)).into());
                };
                let kept: Vec<Done> = [("lint", 'a', lint), ("types", 'b', types)]
                    .into_iter()
                    .filter(|(job, _, equal)| listed(job) && *equal)
                    .map(|(job, mark, _)| done(job, mark))
                    .collect();
                assert_eq!(work.kept, kept, "{places:?}");
                let mut waiting = vec!["review", "test"];
                waiting.retain(|job| listed(job));
                let has_waiting = !waiting.is_empty();
                if !(has_runner || a || b) {
                    waiting.clear();
                }
                assert_eq!(work.left_blocked, waiting, "{places:?}");
                let free: Vec<&str> = ["docs"].into_iter().filter(|job| listed(job)).collect();
                assert_eq!(work.left_free, free, "{places:?}");
                let next: Vec<Next> = [
                    (has_runner && has_waiting, START_RUNNER),
                    (a && has_waiting, SIGN_IN),
                    (
                        case.lists.jobs.len() > kept.len() + waiting.len(),
                        Next::DoLeftWork,
                    ),
                    (b && has_waiting, WAIT_OR_CHOOSE),
                ]
                .into_iter()
                .filter_map(|(holds, action)| holds.then_some(action))
                .collect();
                assert_eq!(work.next, next, "{places:?} {a} {b}");
                let mut held: Vec<String> = work.kept.into_iter().map(|done| done.job).collect();
                held.extend(work.again);
                held.extend(work.left_blocked);
                held.extend(work.left_free);
                held.sort_unstable();
                let mut wanted = case.lists.jobs.clone();
                wanted.sort_unstable();
                assert_eq!(held, wanted, "{places:?}");
                count += 1;
            }
        }
    }
    assert_eq!(count, 15_552);
    Ok(())
}

#[test]
fn one_model_cause_among_several_has_its_step_beside_the_others() -> Outcome {
    let case = case(&several_facts())?;
    assert_eq!(
        resumed(&case),
        runs(
            &both_done(),
            &[],
            &["review", "test"],
            &["docs"],
            &[START_RUNNER, SIGN_IN, Next::DoLeftWork, WAIT_OR_CHOOSE]
        )
    );
    Ok(())
}

#[test]
fn the_faults_of_one_result_stand_in_one_fixed_order() -> Outcome {
    let mut value = value_of(&several_facts())?;
    value["tree"] = json!(1);
    value["settings"] = json!(1);
    value["done"][1]["job"] = json!("lint");
    value["more"] = json!(1);
    value.as_object_mut().ok_or("not an object")?.remove("base");
    assert_eq!(
        read(&value).map_err(named),
        Err(vec![
            ("unknown", ""),
            ("missing", "base"),
            ("repeated", "done.job"),
            ("value", "settings"),
            ("value", "tree"),
        ])
    );
    Ok(())
}

#[test]
fn a_digest_of_another_job_keeps_nothing() -> Outcome {
    let mut case = case(&runner_facts())?;
    case.inputs = [("lint", 'b'), ("types", 'a'), ("docs", 'a'), ("test", 'a')]
        .into_iter()
        .map(|(job, mark)| (job.into(), digest(mark)))
        .collect();
    assert_eq!(
        resumed(&case),
        runs(
            &[],
            &["lint", "types"],
            &["test"],
            &[],
            &[START_RUNNER, Next::DoLeftWork]
        )
    );
    Ok(())
}

#[test]
fn a_job_listed_twice_stands_in_one_part_one_time() -> Outcome {
    let mut case = case(&several_facts())?;
    case.lists.jobs.push("new".into());
    let once = resumed(&case);
    assert!(matches!(&once, Ok(work) if work.again == ["new"]));
    case.lists.jobs.extend(case.lists.jobs.clone());
    assert_eq!(resumed(&case), once);
    Ok(())
}
