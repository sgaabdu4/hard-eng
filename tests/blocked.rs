use ast_grep_core::AstGrep;
use ast_grep_core::tree_sitter::StrDoc;
use ast_grep_language::SupportLang;
use hard_eng::blocked::{
    Answer, Attempt, Blocked, Cause, Done, Facts, Fault, Handoff, Kind, Known, Left, Next, Now,
    Owner, Problem, Problems, Refusal, Refused, Saved, Uses, Work, answer, resume,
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

fn lists() -> Lists {
    Lists {
        approved: approved(2),
        jobs: ["lint", "types", "test", "review", "docs", "build"]
            .map(String::from)
            .into(),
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
    Blocked::new(facts.clone(), &lists().known())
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
        Problem::List(field) => ("list", field),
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
        assert_eq!(record.facts(), &shape);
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
fn a_name_off_the_lists_is_never_built_and_a_record_that_holds_it_is_still_read() -> Outcome {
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
            let facts = read(&value)?.facts().clone();
            let mut lists = lists();
            lists.approved.push("1".into());
            let wanted = fields.iter().map(|field| ("value", *field)).collect();
            assert_eq!(
                Blocked::new(facts.clone(), &lists.known()).map_err(named),
                Err(wanted),
                "{facts:?}"
            );
            let mut case = case(&several_facts())?;
            case.record = value.to_string();
            let shown = format!("{:?}", resumed(&case));
            assert!(
                shown.starts_with("Resume") && !shown.contains(stranger),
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
        (
            "Blocked",
            Some(("new", "draft.check(Some(known), &mut found);")),
        ),
        (
            "Saved",
            Some(("from_json", "draft.check(None, &mut found);")),
        ),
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
    let lists = Lists {
        approved: vec![text.into()],
        jobs: vec![text.into(), "other".into()],
    };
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
        (is_read, Blocked::new(facts, &lists.known()).is_ok())
    });
    assert_eq!(held, [(held[0].0, held[0].0); 4], "{text:?}");
    held[0].0
}

#[test]
fn every_char_value_is_held_to_the_form_of_a_name_at_each_place() {
    let holds = |name: String| match answer(&Uses::Model { approved: &[name] }, &[]) {
        Ok(_) => true,
        Err(faults) => {
            assert_eq!(faults, [Fault::ProviderName("approved")].into());
            false
        }
    };
    for mark in '\0'..=char::MAX {
        let is_plain = matches!(mark, 'a'..='z' | '0'..='9');
        assert_eq!(holds(mark.into()), is_plain, "alone {mark:?}");
        assert_eq!(holds(format!("{mark}a")), is_plain, "first {mark:?}");
        assert_eq!(holds(format!("a{mark}")), is_plain, "last {mark:?}");
        let is_inner = is_plain || mark == '-';
        assert_eq!(holds(format!("a{mark}a")), is_inner, "middle {mark:?}");
    }
}

#[test]
fn every_char_value_is_held_to_the_form_of_a_digest() {
    let known = lists();
    let mut shape = runner_facts();
    for mark in '\0'..=char::MAX {
        let rest = 64 - mark.len_utf8();
        let before = u32::from(mark) as usize % (rest + 1);
        let text = format!("{}{mark}{}", "a".repeat(before), "a".repeat(rest - before));
        shape.settings = text;
        let is_hex = matches!(mark, 'a'..='f' | '0'..='9');
        match Blocked::new(shape, &known.known()) {
            Ok(record) => {
                assert!(is_hex, "{mark:?}");
                shape = record.facts().clone();
            }
            Err(problem) => {
                assert!(!is_hex, "{mark:?}");
                assert_eq!(problem, only(Problem::Value("settings")), "{mark:?}");
                shape = runner_facts();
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
        (
            Problem::List("jobs"),
            "the list `jobs` of now has a refused name",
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

/// A bad name fails its form. A name that is only off the list has a good form, so each check runs.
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
            if has_bad {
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
                    for (field, list, is_read) in [
                        ("causes.job", &stopped, true),
                        ("done.job", &finished, true),
                        ("left.job", &jobs, is_left || is_bad_form),
                    ] {
                        if is_read && list.contains(&BAD) {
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

fn words(found: Result<Answer, BTreeSet<Fault>>) -> Result<Answer, Vec<&'static str>> {
    found.map_err(|faults| faults.into_iter().map(Fault::word).collect())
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
    let stop = |name: &str, kind| Attempt::Stopped(model(name, kind));
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let list = order.map(|place| approved(3)[place].clone());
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
            ])),
            "{list:?}"
        );
    }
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
        let wanted = Err([Fault::NoApprovedProvider].into());
        assert_eq!(found, wanted, "{attempts:?}");
    }
    assert_eq!(Fault::NoApprovedProvider.word(), "no-approved-provider");
}

#[test]
fn stops_of_two_jobs_in_one_list_are_a_fault() {
    let list = approved(2);
    let uses = Uses::Model { approved: &list };
    let review = Attempt::Stopped(model("provider-a", Kind::Quota));
    let test = Attempt::Stopped(runner("test"));
    for attempts in [
        vec![review.clone(), test.clone()],
        vec![test.clone(), review.clone()],
        vec![review, Attempt::Running, test.clone(), Attempt::Finished],
    ] {
        let found = answer(&uses, &attempts);
        assert_eq!(
            words(found),
            Err(vec!["attempts-of-two-jobs"]),
            "{attempts:?}"
        );
    }
    let lint = Attempt::Stopped(runner("lint"));
    let found = answer(&Uses::Runner, &[test, lint]);
    assert_eq!(words(found), Err(vec!["attempts-of-two-jobs"]));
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
                    words(found),
                    Err(vec!["bad-provider-name"]),
                    "{list:?} {attempts:?}"
                );
            }
        }
    }
}

#[test]
fn a_provider_name_that_only_the_wider_name_form_takes_is_a_fault_in_an_attempt() {
    let list = approved(2);
    let long = "a".repeat(65);
    for bad in [
        "Provider",
        "provider_a",
        "a-",
        "a--b",
        "person@example.invalid",
        &long,
    ] {
        let stopped = Attempt::Stopped(model(bad, Kind::Quota));
        for attempts in [vec![stopped.clone()], vec![stopped, Attempt::Finished]] {
            let found = answer(&Uses::Model { approved: &list }, &attempts);
            let wanted = [Fault::ProviderName("attempts")].into();
            assert_eq!(found, Err(wanted), "{attempts:?}");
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
        let wanted = wanted.map_err(|fault: Fault| BTreeSet::from([fault]));
        assert_eq!(answer(&Uses::Runner, &attempts), wanted, "{attempts:?}");
    }
    assert_eq!(Fault::NoAttempt.word(), "no-attempt");
    assert_eq!(
        Fault::ModelStopWithNoModel.word(),
        "model-stop-with-no-model"
    );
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
                        assert_eq!(record.next(), wanted, "{record:?}");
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
fn a_used_up_account_shows_its_cause_the_work_left_and_the_next_action() -> Outcome {
    let value = value_of(&model_facts(Kind::Quota))?;
    assert_eq!(
        value["causes"],
        json!([{"type": "model", "job": "review", "provider": "provider-a", "kind": "quota"}])
    );
    assert_eq!(
        value["left"],
        json!([{"job": "review", "needs_blocked": true}])
    );
    assert_eq!(
        value["next"],
        json!([{"type": "wait_or_choose", "by": "agent_app"}])
    );
    assert_ne!(value, value_of(&runner_facts())?);
    Ok(())
}

struct Case {
    record: String,
    tree: String,
    base: String,
    settings: String,
    base_settings: String,
    inputs: BTreeMap<String, String>,
    lists: Lists,
    provider: Option<String>,
}

fn case(record: &Facts) -> Result<Case, Box<dyn Error>> {
    let done = record.done.iter().map(|done| done.job.clone());
    let left = record.left.iter().map(|left| left.job.clone());
    Ok(Case {
        record: build(record)?.to_json()?,
        tree: record.tree.clone(),
        base: record.base.clone(),
        settings: record.settings.clone(),
        base_settings: record.settings.clone(),
        inputs: record
            .done
            .iter()
            .map(|done| (done.job.clone(), done.inputs.clone()))
            .collect(),
        lists: Lists {
            approved: approved(2),
            jobs: done.chain(left).collect(),
        },
        provider: Some("provider-b".into()),
    })
}

fn now(case: &Case) -> Now<'_> {
    Now {
        tree: &case.tree,
        base: &case.base,
        settings: &case.settings,
        base_settings: &case.base_settings,
        inputs: &case.inputs,
        known: case.lists.known(),
        provider: case.provider.as_deref(),
    }
}

fn resumed(case: &Case) -> Handoff {
    resume(&case.record, &now(case))
}

fn runs(kept: &[Done], again: &[&str], blocked: &[&str], free: &[&str], next: &[Next]) -> Handoff {
    let names = |list: &[&str]| list.iter().map(|job| (*job).into()).collect();
    Handoff::Resume(Work {
        kept: kept.to_vec(),
        again: names(again),
        left_blocked: names(blocked),
        left_free: names(free),
        next: next.to_vec(),
    })
}

fn refused<const N: usize>(why: [Refusal; N], next: &[Next]) -> Handoff {
    Handoff::Refused(Refused {
        why: why.into(),
        next: next.to_vec(),
    })
}

fn both_done() -> [Done; 2] {
    [done("lint", 'a'), done("types", 'b')]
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
        (Some("provider-z"), true, false),
        (None, true, false),
    ];
    let mut count = 0;
    for (shape, waiting, is_runner, action) in [
        (runner_facts(), "test", true, START_RUNNER),
        (model_facts(Kind::Quota), "review", false, WAIT_OR_CHOOSE),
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
                            let mut why = BTreeSet::new();
                            if !settings_hold {
                                why.insert(Refusal::Settings);
                            }
                            if !provider_holds {
                                why.insert(Refusal::Provider);
                            }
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
                            let wanted = if why.is_empty() {
                                runs(&kept, &again, &[waiting], &[], next)
                            } else {
                                let step = (!provider_holds).then_some(WAIT_OR_CHOOSE);
                                Handoff::Refused(Refused {
                                    why,
                                    next: step.into_iter().collect(),
                                })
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
    let mut case = case(&model_facts(Kind::Quota))?;
    case.provider = Some("provider-z".into());
    assert_eq!(
        resumed(&case),
        refused([Refusal::Provider], &[WAIT_OR_CHOOSE])
    );
    case.provider = Some("provider-b".into());
    assert_eq!(
        resumed(&case),
        runs(&both_done(), &[], &["review"], &[], &[WAIT_OR_CHOOSE])
    );
    let mut case = self::case(&runner_facts())?;
    case.lists.approved = Vec::new();
    for provider in [Some("provider-b"), None] {
        case.provider = provider.map(Into::into);
        assert_eq!(
            resumed(&case),
            runs(&both_done(), &[], &["test"], &[], &[START_RUNNER])
        );
    }
    Ok(())
}

#[test]
fn a_record_that_names_what_the_base_no_longer_lists_still_saves_work() -> Outcome {
    let mut case = case(&model_facts(Kind::Quota))?;
    case.lists.approved = vec!["provider-b".into()];
    assert!(
        matches!(resumed(&case), Handoff::Resume(_)),
        "{:?}",
        resumed(&case)
    );
    let mut case = self::case(&runner_facts())?;
    case.lists.jobs.retain(|job| job != "types");
    assert!(
        matches!(resumed(&case), Handoff::Resume(_)),
        "{:?}",
        resumed(&case)
    );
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
fn a_model_cause_of_a_dropped_job_holds_the_other_waiting_work_and_asks_for_a_provider() -> Outcome
{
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
        let saved = Blocked::from_json(&case.record)?;
        for (approved, provider, step) in [
            (&["provider-b"][..], Some("provider-z"), WAIT_OR_CHOOSE),
            (&["provider-b"], Some("provider-a"), WAIT_OR_CHOOSE),
            (&["provider-b"], None, WAIT_OR_CHOOSE),
            (&[], Some("provider-z"), APPROVE_PROVIDER),
            (&[], None, APPROVE_PROVIDER),
        ] {
            case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
            case.provider = provider.map(Into::into);
            assert_eq!(
                resumed(&case),
                refused([Refusal::Provider], &[step]),
                "{kind:?} {approved:?} {provider:?}"
            );
            let shown = saved.next(&case.lists.known(), &case.inputs);
            assert_eq!(shown, Ok(vec![step]), "{kind:?} {approved:?}");
        }
        case.lists.approved = vec!["provider-b".into()];
        case.provider = Some("provider-b".into());
        assert_eq!(
            resumed(&case),
            runs(&both_done(), &["test"], &[], &[], &[Next::DoLeftWork]),
            "{kind:?}"
        );
    }
    Ok(())
}

#[test]
fn a_dropped_job_asks_for_no_provider_and_gives_no_action() -> Outcome {
    let mut shapes = vec![runner_facts()];
    shapes.extend(KINDS.map(model_facts));
    for shape in shapes {
        for approved in [&[][..], &["provider-a"], &["provider-b"]] {
            for provider in [None, Some("provider-a"), Some("provider-b")] {
                for (jobs, kept) in [
                    (&["lint", "types"][..], &both_done()[..]),
                    (&["lint"], &both_done()[..1]),
                    (&[], &[]),
                ] {
                    let mut case = case(&shape)?;
                    case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                    case.lists.jobs = jobs.iter().map(|name| (*name).into()).collect();
                    case.provider = provider.map(Into::into);
                    assert_eq!(
                        resumed(&case),
                        runs(kept, &[], &[], &[], &[]),
                        "{shape:?} {approved:?} {provider:?} {jobs:?}"
                    );
                }
            }
        }
    }
    Ok(())
}

const BAD_NAMES: [&str; 6] = ["", "Bad Name", "/srv/secret", "job\nline", "a--b", "TEST"];

#[test]
fn a_bad_value_of_now_is_refused_at_each_door_with_no_step() -> Outcome {
    for shape in [runner_facts(), several_facts()] {
        let saved = Blocked::from_json(&case(&shape)?.record)?;
        let hold = |case: &Case, why: Refusal| {
            assert_eq!(resumed(case), refused([why.clone()], &[]), "{shape:?}");
            let found = saved.next(&case.lists.known(), &case.inputs);
            let wanted = Refused {
                why: [why].into(),
                next: Vec::new(),
            };
            assert_eq!(found, Err(wanted), "{shape:?}");
        };
        for bad in BAD_NAMES {
            for place in [0, 1, 2] {
                let mut case = case(&shape)?;
                case.lists.jobs.insert(place, bad.into());
                hold(&case, Refusal::Job("jobs"));
                let made = Blocked::new(shape.clone(), &case.lists.known());
                assert_eq!(made, Err(only(Problem::List("jobs"))), "{bad:?} {place}");
                let mut case = self::case(&shape)?;
                case.lists.approved.insert(place, bad.into());
                hold(&case, Refusal::ProviderName("approved"));
                let made = Blocked::new(shape.clone(), &case.lists.known());
                let wanted = Err(only(Problem::List("approved")));
                assert_eq!(made, wanted, "{bad:?} {place}");
            }
            let mut case = case(&shape)?;
            case.inputs.insert(bad.into(), digest('a'));
            hold(&case, Refusal::Job("inputs"));
        }
        for bad in [
            "",
            "unknown",
            &"A".repeat(64),
            &"a".repeat(63),
            &object('a'),
        ] {
            for job in ["lint", "types", "unlisted"] {
                let mut case = case(&shape)?;
                case.inputs.insert(job.into(), bad.into());
                hold(&case, Refusal::Inputs);
            }
        }
    }
    let lists = Lists {
        approved: vec![BAD.into()],
        jobs: vec![BAD.into()],
    };
    assert_eq!(
        Blocked::new(several_facts(), &lists.known()),
        Err(Problems(
            [Problem::List("approved"), Problem::List("jobs")].into()
        ))
    );
    Ok(())
}

#[test]
fn a_provider_that_no_job_asks_for_is_held_to_its_form_only() -> Outcome {
    let mut dropped = case(&model_facts(Kind::Quota))?;
    dropped.lists.jobs.retain(|job| job != "review");
    for (mut case, blocked, next) in [
        (case(&runner_facts())?, &["test"][..], &[START_RUNNER][..]),
        (dropped, &[], &[]),
    ] {
        for provider in [None, Some("provider-a"), Some("provider-z")] {
            case.provider = provider.map(Into::into);
            let wanted = runs(&both_done(), &[], blocked, &[], next);
            assert_eq!(resumed(&case), wanted, "{provider:?}");
        }
        for bad in BAD_NAMES {
            case.provider = Some(bad.into());
            let wanted = refused([Refusal::ProviderName("provider")], &[]);
            assert_eq!(resumed(&case), wanted, "{bad:?}");
        }
    }
    Ok(())
}

#[test]
fn a_bad_job_name_in_an_attempt_is_a_fault() {
    let list = approved(2);
    for bad in BAD_NAMES {
        let by_runner = Attempt::Stopped(runner(bad));
        let by_model = Attempt::Stopped(Cause::Model {
            job: bad.into(),
            provider: "provider-a".into(),
            kind: Kind::Quota,
        });
        let good = Attempt::Stopped(runner("test"));
        for (uses, attempts) in [
            (Uses::Runner, vec![by_runner.clone()]),
            (Uses::Runner, vec![good, by_runner.clone()]),
            (Uses::Runner, vec![by_runner, Attempt::Finished]),
            (Uses::Model { approved: &list }, vec![by_model.clone()]),
            (
                Uses::Model { approved: &list },
                vec![Attempt::Running, by_model, Attempt::Finished],
            ),
        ] {
            let found = answer(&uses, &attempts);
            assert_eq!(found, Err([Fault::JobName].into()), "{attempts:?}");
        }
    }
    assert_eq!(Fault::JobName.word(), "bad-job-name");
}

#[test]
fn every_fault_of_the_attempts_is_in_the_one_answer() {
    let stop = |job: &str, provider: &str| {
        Attempt::Stopped(match provider {
            "" => runner(job),
            provider => Cause::Model {
                job: job.into(),
                provider: provider.into(),
                kind: Kind::Quota,
            },
        })
    };
    let words = [
        ("", ""),
        ("review", ""),
        ("test", ""),
        (BAD, ""),
        ("review", "provider-a"),
        ("test", "provider-z"),
        (BAD, "provider-a"),
        ("review", BAD),
        (BAD, BAD),
    ];
    let lists = [
        vec![],
        vec!["provider-a".to_owned()],
        vec!["provider-a".to_owned(), BAD.to_owned()],
    ];
    let mut count = 0;
    for seen in lists_up_to(3, &words) {
        let attempts: Vec<Attempt> = seen
            .iter()
            .map(|(job, provider)| match *job {
                "" => Attempt::Running,
                job => stop(job, provider),
            })
            .collect();
        let jobs: Vec<&str> = seen.iter().map(|(job, _)| *job).collect();
        let jobs: Vec<&str> = jobs.into_iter().filter(|job| !job.is_empty()).collect();
        let has_bad = jobs.contains(&BAD);
        let mut shared = BTreeSet::new();
        if has_bad {
            shared.insert(Fault::JobName);
        }
        if !has_bad && jobs.iter().any(|job| *job != jobs[0]) {
            shared.insert(Fault::OtherJob);
        }
        if seen.iter().any(|(_, provider)| *provider == BAD) {
            shared.insert(Fault::ProviderName("attempts"));
        }
        let hold = |uses: &Uses<'_>, more: &[(bool, Fault)]| {
            let mut wanted = shared.clone();
            wanted.extend(
                more.iter()
                    .filter(|(is_there, _)| *is_there)
                    .map(|(_, fault)| *fault),
            );
            let found = answer(uses, &attempts);
            assert_eq!(found.err().unwrap_or_default(), wanted, "{attempts:?}");
        };
        let has_model = seen.iter().any(|(_, provider)| !provider.is_empty());
        hold(
            &Uses::Runner,
            &[
                (seen.is_empty(), Fault::NoAttempt),
                (has_model, Fault::ModelStopWithNoModel),
            ],
        );
        for list in &lists {
            let has_bad = list.iter().any(|name| name == BAD);
            hold(
                &Uses::Model { approved: list },
                &[
                    (list.is_empty(), Fault::NoApprovedProvider),
                    (has_bad, Fault::ProviderName("approved")),
                ],
            );
            count += 1;
        }
        count += 1;
    }
    assert_eq!(count, 3280);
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

    fn asks(&self) -> bool {
        !self.waiting().is_empty() && self.stops.iter().any(|stop| stop.model.is_some())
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
        self.hold_steps(&work.next, false, can_run);
        let held: BTreeSet<&str> = work.left_blocked.iter().map(String::as_str).collect();
        let has_step = work.next.iter().any(|action| *action != Next::DoLeftWork);
        let wanted = if has_step {
            self.waiting()
        } else {
            BTreeSet::new()
        };
        assert_eq!(held, wanted, "{work:?}");
    }

    fn hold_steps(&self, found: &[Next], needs_provider: bool, can_run: bool) {
        assert!(in_order(found), "{found:?}");
        for action in [START_RUNNER, SIGN_IN] {
            assert_eq!(found.contains(&action), self.waits_for(action), "{found:?}");
        }
        let is_empty = self.lists.approved.is_empty();
        let approves = needs_provider && is_empty;
        assert_eq!(found.contains(&APPROVE_PROVIDER), approves, "{found:?}");
        let chooses = self.waits_for(WAIT_OR_CHOOSE) || (needs_provider && !is_empty);
        assert_eq!(found.contains(&WAIT_OR_CHOOSE), chooses, "{found:?}");
        assert_eq!(found.contains(&Next::DoLeftWork), can_run, "{found:?}");
    }

    fn provider_step(&self) -> Next {
        if self.lists.approved.is_empty() {
            APPROVE_PROVIDER
        } else {
            WAIT_OR_CHOOSE
        }
    }

    fn can_run_with_no_provider(&self) -> bool {
        let is_held = self.asks() || self.stops.iter().any(|stop| self.blocks(stop));
        self.lists.jobs.iter().any(|job| match self.part_of(job) {
            "kept" => false,
            _ => !is_held || !self.waiting().contains(job.as_str()),
        })
    }

    fn hold_saved(&self, found: &[Next]) {
        let is_approved = |stop: &Stop| {
            stop.model
                .is_some_and(|(provider, _)| self.is_approved(provider))
        };
        let unserved = self.asks() && !self.stops.iter().any(is_approved);
        assert!(self.waiting().is_empty() || !found.is_empty());
        self.hold_steps(found, unserved, self.can_run_with_no_provider());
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
    let mut refused = 0;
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
                    let saved = Blocked::from_json(&case.record)?;
                    let shown = saved.next(&case.lists.known(), &case.inputs);
                    let shown = shown.map_err(|refused| format!("{refused:?}"))?;
                    row.hold_saved(&shown);
                    let other = digest('9');
                    for provider in [
                        None,
                        Some("provider-a"),
                        Some("provider-b"),
                        Some("provider-c"),
                        Some("provider-z"),
                    ] {
                        let is_refused =
                            row.asks() && !provider.is_some_and(|name| row.is_approved(name));
                        let now = Now {
                            provider,
                            ..now(&case)
                        };
                        match resume(&case.record, &now) {
                            Handoff::Refused(Refused { why, next }) => {
                                assert_eq!(why, [Refusal::Provider].into());
                                assert!(is_refused, "{stops:?} {:?} {provider:?}", row.lists.jobs);
                                assert_eq!(next, [row.provider_step()]);
                                refused += 1;
                            }
                            Handoff::Resume(work) => {
                                assert!(!is_refused, "{stops:?} {work:?} {provider:?}");
                                row.hold_parts(&work);
                                row.hold_actions(&work);
                            }
                        }
                        let now = Now {
                            settings: &other,
                            ..now
                        };
                        let Handoff::Refused(Refused { why, next }) = resume(&case.record, &now)
                        else {
                            return Err("other settings resumed".into());
                        };
                        let provider_fault = is_refused.then_some(Refusal::Provider);
                        let wanted = [Refusal::Settings].into_iter().chain(provider_fault);
                        assert_eq!(why, wanted.collect());
                        let step = is_refused.then(|| row.provider_step());
                        assert_eq!(next, step.into_iter().collect::<Vec<_>>());
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!((count, refused), (83_200, 50_400));
    Ok(())
}

#[test]
fn an_empty_job_list_gives_no_work_no_action_and_asks_for_no_provider() -> Outcome {
    for stops in stop_shapes() {
        for free_at in [None, Some(0), Some(1), Some(2)] {
            let mut case = case(&stopped_facts(&stops, free_at, true))?;
            case.lists.jobs.clear();
            for approved in [&[][..], &["provider-a"], &["provider-c", "provider-b"]] {
                case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                for provider in [None, Some("provider-a"), Some("provider-z")] {
                    case.provider = provider.map(Into::into);
                    assert_eq!(resumed(&case), runs(&[], &[], &[], &[], &[]));
                    let saved = Blocked::from_json(&case.record)?;
                    let shown = saved.next(&case.lists.known(), &case.inputs);
                    assert_eq!(shown, Ok(Vec::new()));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn a_resume_with_no_approved_provider_names_the_one_step_that_repairs_it() -> Outcome {
    for kind in KINDS {
        for has_free in [false, true] {
            let mut shape = model_facts(kind);
            if has_free {
                shape.left.push(left("docs", false));
            }
            for (approved, provider, step) in [
                (&["provider-b"][..], None, WAIT_OR_CHOOSE),
                (&["provider-b"], Some("provider-a"), WAIT_OR_CHOOSE),
                (&[], None, APPROVE_PROVIDER),
                (&[], Some("provider-a"), APPROVE_PROVIDER),
                (&[], Some("provider-b"), APPROVE_PROVIDER),
            ] {
                let mut case = case(&shape)?;
                case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                case.provider = provider.map(Into::into);
                let saved = Blocked::from_json(&case.record)?;
                let wanted = match (has_free, step) {
                    (false, step) => vec![step],
                    (true, APPROVE_PROVIDER) => vec![APPROVE_PROVIDER, Next::DoLeftWork],
                    (true, step) => vec![Next::DoLeftWork, step],
                };
                assert_eq!(resumed(&case), refused([Refusal::Provider], &[step]));
                let shown = saved.next(&case.lists.known(), &case.inputs);
                assert_eq!(shown, Ok(wanted));
            }
        }
    }
    let mut case = case(&model_facts(Kind::SignIn))?;
    case.provider = None;
    assert_eq!(
        resumed(&case),
        refused([Refusal::Provider], &[WAIT_OR_CHOOSE])
    );
    let mut case = self::case(&runner_facts())?;
    case.lists.jobs = vec!["lint".into()];
    case.inputs.insert("lint".into(), digest('c'));
    case.settings = digest('9');
    assert_eq!(resumed(&case), refused([Refusal::Settings], &[]));
    let saved = Blocked::from_json(&case.record)?;
    assert_eq!(
        saved.next(&case.lists.known(), &case.inputs),
        Ok(vec![Next::DoLeftWork])
    );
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
                case.provider = Some("provider-c".into());
                let listed = |job: &str| places.get(job) == Some(&Place::Listed);
                let Handoff::Resume(work) = resumed(&case) else {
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
                for (name, stays) in [
                    (Some("provider-a"), a),
                    (Some("provider-b"), b),
                    (None, false),
                ] {
                    case.provider = name.map(Into::into);
                    let why = match resumed(&case) {
                        Handoff::Refused(refused) => refused.why,
                        Handoff::Resume(_) => BTreeSet::new(),
                    };
                    let is_refused = !stays && has_waiting;
                    let wanted = is_refused.then_some(Refusal::Provider);
                    assert_eq!(why, wanted.into_iter().collect(), "{name:?}");
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 15_552);
    Ok(())
}

#[test]
fn one_model_cause_among_several_needs_a_provider() -> Outcome {
    let mut case = case(&several_facts())?;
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
    case.provider = None;
    assert_eq!(
        resumed(&case),
        refused([Refusal::Provider], &[WAIT_OR_CHOOSE])
    );
    Ok(())
}

#[test]
fn a_bad_provider_name_is_refused_on_the_list_and_alone() -> Outcome {
    for shape in [runner_facts(), model_facts(Kind::Quota)] {
        for bad in ["", "Provider", "provider_a", "-a"] {
            let mut case = case(&shape)?;
            case.lists.approved = vec!["provider-a".into(), bad.into()];
            case.provider = Some(bad.into());
            let on_list = Refusal::ProviderName("approved");
            let alone = Refusal::ProviderName("provider");
            let wanted = refused([on_list.clone(), alone], &[]);
            assert_eq!(resumed(&case), wanted);
            case.provider = Some("provider-a".into());
            assert_eq!(resumed(&case), refused([on_list], &[]));
        }
    }
    Ok(())
}

#[test]
fn a_record_that_cannot_be_read_is_refused_with_its_problems_and_with_no_step() -> Outcome {
    let whole = value_of(&model_facts(Kind::Quota))?;
    let mut extra = whole.clone();
    extra
        .as_object_mut()
        .ok_or("not an object")?
        .insert("token".into(), json!("x"));
    let mut wrong_next = whole;
    change(&mut wrong_next, "/next", json!([{"type": "do_left_work"}]))?;
    let mut two = wrong_next.clone();
    change(&mut two, "/tree", json!("x"))?;
    let next = Problem::Value("next");
    for (text, problems) in [
        (String::new(), vec![Problem::NotObject]),
        ("{".into(), vec![Problem::NotObject]),
        (extra.to_string(), vec![Problem::UnknownField]),
        (wrong_next.to_string(), vec![next]),
        (two.to_string(), vec![next, Problem::Value("tree")]),
    ] {
        let mut case = case(&model_facts(Kind::Quota))?;
        case.record.clone_from(&text);
        case.settings = digest('9');
        case.provider = None;
        let unreadable = Refusal::Unreadable(Problems(problems.into_iter().collect()));
        let wanted = refused([unreadable, Refusal::Settings], &[]);
        assert_eq!(resumed(&case), wanted, "{text}");
    }
    Ok(())
}

#[test]
fn a_bad_entry_on_the_approved_list_is_refused_with_no_provider_too() -> Outcome {
    for shape in [runner_facts(), several_facts()] {
        for place in [0, 1, 2] {
            let mut case = case(&shape)?;
            case.lists.approved.insert(place, BAD.into());
            case.provider = None;
            let on_list = Refusal::ProviderName("approved");
            assert_eq!(resumed(&case), refused([on_list], &[]));
        }
    }
    Ok(())
}

#[test]
fn a_bad_provider_name_is_never_compared_and_gives_no_step() -> Outcome {
    let on_list = || Refusal::ProviderName("approved");
    let alone = || Refusal::ProviderName("provider");
    for kind in KINDS {
        for (approved, provider, why) in [
            (&["provider-a"][..], BAD, vec![alone()]),
            (&["provider-b"], BAD, vec![alone()]),
            (&["provider-a", BAD], "provider-z", vec![on_list()]),
            (&[BAD], "provider-a", vec![on_list()]),
            (&[BAD], "Other Bad", vec![on_list(), alone()]),
            (&[BAD], BAD, vec![on_list(), alone()]),
            (&[], BAD, vec![alone()]),
        ] {
            let mut case = case(&model_facts(kind))?;
            case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
            case.provider = Some(provider.into());
            let wanted = Refused {
                why: why.into_iter().collect(),
                next: Vec::new(),
            };
            let shown = resumed(&case);
            assert_eq!(shown, Handoff::Refused(wanted), "{approved:?} {provider:?}");
        }
        for approved in [&["provider-b", BAD][..], &[BAD]] {
            let mut case = case(&model_facts(kind))?;
            case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
            let saved = Blocked::from_json(&case.record)?;
            let wanted = Refused {
                why: [on_list()].into(),
                next: Vec::new(),
            };
            let shown = saved.next(&case.lists.known(), &case.inputs);
            assert_eq!(shown, Err(wanted), "{approved:?}");
        }
    }
    Ok(())
}

#[test]
fn every_fault_of_the_inputs_is_in_the_one_refusal() -> Outcome {
    let dropped = facts(
        vec![model("provider-a", Kind::SignIn)],
        vec![left("review", true), left("test", true)],
    );
    let shapes = [
        (runner_facts(), "", false),
        (several_facts(), "", true),
        (model_facts(Kind::SignIn), "", true),
        (model_facts(Kind::Quota), "review", false),
        (dropped, "review", true),
    ];
    let lists: [&[&str]; 8] = [
        &[],
        &["provider-b"],
        &["provider-a", "provider-b"],
        &[BAD],
        &[BAD, "provider-b"],
        &["provider-b", BAD],
        &["provider-a", BAD, "provider-b"],
        &["provider-c"],
    ];
    let providers = [
        None,
        Some("provider-b"),
        Some("provider-z"),
        Some(BAD),
        Some("Other Bad"),
    ];
    let mut count = 0;
    for (shape, off, asks) in &shapes {
        for approved in lists {
            for provider in providers {
                for faults in 0_usize..1 << 9 {
                    if faults.count_ones() > 2 && faults != (1 << 9) - 1 {
                        continue;
                    }
                    let has = |place: usize| faults & (1 << place) != 0;
                    let mut case = case(shape)?;
                    case.lists.jobs.retain(|job| job != off);
                    case.lists.approved = approved.iter().map(|name| (*name).into()).collect();
                    case.provider = provider.map(Into::into);
                    let mut why = BTreeSet::new();
                    if has(0) {
                        case.record.push('x');
                        why.insert(Refusal::Unreadable(only(Problem::NotObject)));
                    }
                    if has(8) {
                        case.base = digest('2');
                    }
                    if has(1) {
                        case.tree = "x".into();
                        why.insert(Refusal::Object("tree"));
                    }
                    if has(2) {
                        case.base = "x".into();
                        why.insert(Refusal::Object("base"));
                    }
                    if has(8) && !has(1) {
                        why.insert(Refusal::Object("base"));
                    }
                    if has(3) {
                        case.settings = digest('9');
                        why.insert(Refusal::Settings);
                    }
                    if has(4) {
                        case.lists.jobs.insert(count % 3, BAD.into());
                        why.insert(Refusal::Job("jobs"));
                    }
                    if has(5) {
                        case.inputs.insert(BAD.into(), digest('a'));
                        why.insert(Refusal::Job("inputs"));
                    }
                    if has(6) {
                        case.inputs.insert("lint".into(), "x".into());
                        why.insert(Refusal::Inputs);
                    }
                    if has(7) {
                        case.base_settings = "x".into();
                        why.insert(Refusal::Settings);
                    }
                    let is_bad_list = approved.contains(&BAD);
                    let is_bad = provider.is_some_and(|name| name.contains(' '));
                    if is_bad_list {
                        why.insert(Refusal::ProviderName("approved"));
                    }
                    if is_bad {
                        why.insert(Refusal::ProviderName("provider"));
                    }
                    let are_good = !(has(0) || has(4) || is_bad_list || is_bad);
                    let is_approved = provider.is_some_and(|name| approved.contains(&name));
                    let is_refused = *asks && are_good && !is_approved;
                    if is_refused {
                        why.insert(Refusal::Provider);
                    }
                    let next = match (is_refused, approved.is_empty()) {
                        (false, _) => vec![],
                        (true, true) => vec![APPROVE_PROVIDER],
                        (true, false) => vec![WAIT_OR_CHOOSE],
                    };
                    let found = match resumed(&case) {
                        Handoff::Refused(Refused { why, next }) => (why, next),
                        Handoff::Resume(_) => (BTreeSet::new(), Vec::new()),
                    };
                    assert_eq!(found, (why, next), "{approved:?} {provider:?} {faults:b}");
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 9_400);
    Ok(())
}

#[test]
fn the_faults_of_one_result_stand_in_one_fixed_order() -> Outcome {
    let shown = |case: &Case| match resumed(case) {
        Handoff::Refused(Refused { why, .. }) => why.iter().map(Refusal::word).collect(),
        Handoff::Resume(_) => Vec::new(),
    };
    let mut case = case(&several_facts())?;
    case.tree = "x".into();
    case.base = "x".into();
    case.settings = digest('9');
    case.inputs.insert(BAD.into(), "x".into());
    case.provider = None;
    let words = [
        "bad-object-id",
        "bad-object-id",
        "settings-not-approved",
        "bad-job-name",
        "bad-input-digest",
        "provider-not-approved",
    ];
    assert_eq!(shown(&case), words);
    case.record.push('x');
    case.lists.jobs.push(BAD.into());
    case.lists.approved.push(BAD.into());
    let words = [
        "unreadable-record",
        "bad-object-id",
        "bad-object-id",
        "settings-not-approved",
        "bad-job-name",
        "bad-job-name",
        "bad-input-digest",
        "bad-provider-name",
    ];
    assert_eq!(shown(&case), words);

    let stop = |job: &str| {
        Attempt::Stopped(Cause::Model {
            job: job.into(),
            provider: BAD.into(),
            kind: Kind::Quota,
        })
    };
    let two = [stop("review"), stop("test")];
    let bad = [stop("review"), stop(BAD)];
    for (attempts, fault) in [(two, "attempts-of-two-jobs"), (bad, "bad-job-name")] {
        let found = self::words(answer(&Uses::Model { approved: &[] }, &attempts));
        let wanted = vec!["no-approved-provider", "bad-provider-name", fault];
        assert_eq!(found, Err(wanted));
        let found = self::words(answer(&Uses::Runner, &attempts));
        let wanted = vec!["bad-provider-name", fault, "model-stop-with-no-model"];
        assert_eq!(found, Err(wanted));
    }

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
    let mut shape = several_facts();
    shape.tree = "x".into();
    assert_eq!(
        Blocked::new(shape, &case.lists.known()).map_err(named),
        Err(vec![
            ("value", "tree"),
            ("list", "approved"),
            ("list", "jobs")
        ])
    );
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
        let mut case = case(&runner_facts())?;
        case.settings.clone_from(&text);
        case.base_settings.clone_from(&text);
        let wanted = refused([Refusal::Settings], &[]);
        assert_eq!(resumed(&case), wanted, "{text:?}");
    }
    Ok(())
}

#[test]
fn the_settings_of_the_record_decide_nothing() -> Outcome {
    for base in [String::new(), digest('4')] {
        let mut case = case(&runner_facts())?;
        case.base_settings.clone_from(&base);
        let wanted = refused([Refusal::Settings], &[]);
        assert_eq!(resumed(&case), wanted, "{base:?}");
    }
    let mut forged = runner_facts();
    forged.settings = digest('9');
    let mut case = case(&forged)?;
    case.base_settings = digest('4');
    let wanted = refused([Refusal::Settings], &[]);
    assert_eq!(resumed(&case), wanted);
    case.settings = digest('4');
    assert_eq!(
        resumed(&case),
        runs(&both_done(), &[], &["test"], &[], &[START_RUNNER])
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
fn a_saved_record_shows_what_to_do_by_the_lists_now() -> Outcome {
    let mut case = case(&several_facts())?;
    case.settings = digest('9');
    assert_eq!(resumed(&case), refused([Refusal::Settings], &[]));
    let saved = Blocked::from_json(&case.record)?;
    assert_eq!(saved.facts(), &several_facts());
    let all = [START_RUNNER, SIGN_IN, Next::DoLeftWork, WAIT_OR_CHOOSE];
    for (approved, jobs, wanted) in [
        (
            &["provider-a", "provider-b"][..],
            &["docs", "review", "test"][..],
            &all[..],
        ),
        (&["provider-a", "provider-b"], &["docs", "test"], &all),
        (&["provider-b"], &["docs"], &[Next::DoLeftWork]),
        (&["provider-a"], &["review"], &[START_RUNNER, SIGN_IN]),
        (
            &["provider-b"],
            &["review"],
            &[START_RUNNER, WAIT_OR_CHOOSE],
        ),
        (&["provider-c"], &["test"], &[START_RUNNER, WAIT_OR_CHOOSE]),
        (
            &["provider-c"],
            &["review"],
            &[START_RUNNER, WAIT_OR_CHOOSE],
        ),
        (
            &[],
            &["docs", "review"],
            &[START_RUNNER, APPROVE_PROVIDER, Next::DoLeftWork],
        ),
        (&["provider-a"], &["lint", "types"], &[]),
    ] {
        let lists = Lists {
            approved: approved.iter().map(|name| (*name).into()).collect(),
            jobs: jobs.iter().map(|name| (*name).into()).collect(),
        };
        assert_eq!(
            saved.next(&lists.known(), &case.inputs),
            Ok(wanted.to_vec()),
            "{approved:?} {jobs:?}"
        );
    }
    Ok(())
}

#[test]
fn a_job_listed_twice_stands_in_one_part_one_time() -> Outcome {
    let mut case = case(&several_facts())?;
    case.lists.jobs.push("new".into());
    let once = resumed(&case);
    assert!(matches!(&once, Handoff::Resume(work) if work.again == ["new"]));
    case.lists.jobs.extend(case.lists.jobs.clone());
    assert_eq!(resumed(&case), once);
    Ok(())
}

#[test]
fn a_bad_object_id_now_is_refused_and_a_changed_one_is_not() -> Outcome {
    let forty = object('7');
    let sixty_four = digest('7');
    for (tree, base, bad) in [
        (forty.as_str(), forty.as_str(), &[][..]),
        (&sixty_four, &sixty_four, &[]),
        (&forty, &sixty_four, &["base"]),
        (&sixty_four, &forty, &["base"]),
        ("", &forty, &["tree"]),
        (&forty, "", &["base"]),
        ("", "", &["base", "tree"]),
        (&"g".repeat(40), &forty, &["tree"]),
        (&forty, &"A".repeat(40), &["base"]),
        (&"a".repeat(41), &"a".repeat(41), &["base", "tree"]),
    ] {
        let mut case = case(&runner_facts())?;
        case.tree = tree.into();
        case.base = base.into();
        let wanted = if bad.is_empty() {
            runs(&both_done(), &[], &["test"], &[], &[START_RUNNER])
        } else {
            Handoff::Refused(Refused {
                why: bad.iter().map(|field| Refusal::Object(field)).collect(),
                next: Vec::new(),
            })
        };
        assert_eq!(resumed(&case), wanted, "{tree} {base}");
    }
    Ok(())
}

#[test]
fn each_refusal_has_its_word() {
    for (refusal, word) in [
        (
            Refusal::Unreadable(only(Problem::NotObject)),
            "unreadable-record",
        ),
        (Refusal::Object("tree"), "bad-object-id"),
        (Refusal::Settings, "settings-not-approved"),
        (Refusal::Job("jobs"), "bad-job-name"),
        (Refusal::Inputs, "bad-input-digest"),
        (Refusal::ProviderName("provider"), "bad-provider-name"),
        (Refusal::Provider, "provider-not-approved"),
    ] {
        assert_eq!(refusal.word(), word);
    }
}
