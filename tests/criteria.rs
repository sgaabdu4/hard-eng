use hard_eng::criteria::{
    self, BadFact, Facts, Fault, Field, Missing, Moment, NamedTest, NotIn, Place, Proof, Reason,
    SameCause, Tree, Verdict,
};
use std::collections::BTreeSet;

type Fields = Vec<(String, String)>;

const MOMENTS: [Moment; 2] = [Moment::Plan, Moment::Verify];
const KINDS: [&str; 5] = ["test", "journey", "regression", "rule", "pin"];

#[derive(Clone)]
struct RowShape {
    outer: Fields,
    proof: Fields,
}

#[derive(Clone)]
struct FileShape {
    fields: Fields,
    rows: Vec<RowShape>,
}

fn fields(list: &[(&str, &str)]) -> Fields {
    list.iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn change(fields: &mut Fields, name: &str, how: &str) {
    let index = fields.iter().position(|(held, _)| held == name);
    match (how, index) {
        ("missing", _) => fields.retain(|(held, _)| held != name),
        ("unknown", _) => fields.push((name.into(), "true".into())),
        ("unknown first", _) => fields.insert(0, (name.into(), "true".into())),
        ("repeated", Some(index)) => fields.insert(index, fields[index].clone()),
        ("shared", _) | (_, None) => {}
        (value, Some(index)) => fields[index].1 = value.into(),
    }
}

fn object(fields: &Fields, hole: &str) -> String {
    let parts: Vec<String> = fields
        .iter()
        .map(|(name, value)| {
            let value = if value.is_empty() { hole } else { value };
            format!("{name:?}: {value}")
        })
        .collect();
    format!("{{{}}}", parts.join(", "))
}

impl RowShape {
    fn text(&self) -> String {
        object(&self.outer, &object(&self.proof, "null"))
    }
}

impl FileShape {
    fn text(&self) -> String {
        let rows: Vec<String> = self.rows.iter().map(RowShape::text).collect();
        object(&self.fields, &format!("[{}]", rows.join(", ")))
    }
}

fn row(kind: &str, id: &str) -> RowShape {
    let kind_text = format!("{kind:?}");
    let mut proof = vec![("kind", kind_text.as_str())];
    if kind == "rule" {
        proof.push(("rule", r#""HE-FILE-LENGTH""#));
    } else {
        proof.push(("file", r#""tests/both.rs""#));
        proof.push(("test", r#""holds""#));
    }
    if kind == "regression" {
        proof.push(("fixes", r#"["src/lib.rs"]"#));
        proof.push(("same_cause", r#"["src/other.rs"]"#));
    }
    RowShape {
        outer: fields(&[
            ("id", &format!("{id:?}")),
            ("text", r#""The end holds.""#),
            ("proof", ""),
        ]),
        proof: fields(&proof),
    }
}

fn file(rows: Vec<RowShape>) -> FileShape {
    FileShape {
        fields: fields(&[
            ("schema_version", "1"),
            ("outcome", r#""The outcome.""#),
            ("scope", r#""The scope.""#),
            ("undo", r#""Revert the change.""#),
            ("criteria", ""),
        ]),
        rows,
    }
}

fn typed(kind: &str, id: &str) -> Row {
    let test = NamedTest {
        file: "tests/both.rs".into(),
        name: "holds".into(),
    };
    Row {
        id: id.into(),
        text: "The end holds.".into(),
        proof: match kind {
            "test" => Proof::Test(test),
            "journey" => Proof::Journey(test),
            "pin" => Proof::Pin(test),
            "regression" => Proof::Regression {
                test,
                fixes: vec!["src/lib.rs".into()],
                same_cause: SameCause::Places(vec!["src/other.rs".into()]),
            },
            _ => Proof::Rule {
                rule: "HE-FILE-LENGTH".into(),
            },
        },
    }
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| name.to_string()).collect()
}

fn facts_of(base: &[&str], head: &[&str], rules: &[&str]) -> Facts {
    Facts::new(names(base), names(head), names(rules)).unwrap_or_else(|bad| unreachable!("{bad:?}"))
}

fn facts() -> Facts {
    facts_of(
        &["src/lib.rs", "tests/both.rs", "tests/base.rs"],
        &["src/lib.rs", "tests/both.rs", "tests/head.rs"],
        &["HE-FILE-LENGTH"],
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    id: String,
    text: String,
    proof: Proof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RowResult {
    Ready(Row),
    Waiting(Vec<Missing>),
    Faulty {
        faults: Vec<Fault>,
        missing: Vec<Missing>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Reading {
    header: Option<[String; 3]>,
    faults: Vec<Fault>,
    rows: Vec<RowResult>,
    verdict: Verdict,
}

fn judge(text: &str, moment: Moment, facts: &Facts) -> Reading {
    let reading = criteria::judge(text, moment, facts);
    let rows = reading.rows().iter().map(|row| match row {
        criteria::RowResult::Ready(row) => RowResult::Ready(Row {
            id: row.id().into(),
            text: row.text().into(),
            proof: row.proof().clone(),
        }),
        criteria::RowResult::Waiting(missing) => RowResult::Waiting(missing.clone()),
        criteria::RowResult::Faulty { faults, missing } => RowResult::Faulty {
            faults: faults.clone(),
            missing: missing.clone(),
        },
    });
    Reading {
        header: reading
            .header()
            .map(|header| [header.outcome(), header.scope(), header.undo()].map(str::to_string)),
        faults: reading.faults().to_vec(),
        rows: rows.collect(),
        verdict: reading.verdict(),
    }
}

fn read(shape: &FileShape, moment: Moment) -> Reading {
    judge(&shape.text(), moment, &facts())
}

fn ready(kind: &str, id: &str) -> RowResult {
    RowResult::Ready(typed(kind, id))
}

const FIELD_NAMES: [&str; 14] = [
    "schema_version",
    "outcome",
    "scope",
    "undo",
    "criteria",
    "id",
    "text",
    "proof",
    "proof.kind",
    "proof.file",
    "proof.test",
    "proof.rule",
    "proof.fixes",
    "proof.same_cause",
];

fn field(text: &str) -> Field {
    let (name, item) = match text.split_once('[') {
        Some((name, item)) => (name, item.trim_end_matches(']').parse().ok()),
        None => (text, None),
    };
    let name = FIELD_NAMES.into_iter().find(|held| *held == name);
    Field {
        name: name.unwrap_or_default(),
        item,
    }
}

fn unknown(object: &'static str, index: usize) -> Fault {
    Fault {
        place: Place::Entry { object, index },
        reason: Reason::UnknownField,
    }
}

fn fault(at: &str, reason: Reason) -> Fault {
    Fault {
        place: Place::Field(field(at)),
        reason,
    }
}

fn faulty(faults: Vec<Fault>) -> RowResult {
    RowResult::Faulty {
        faults,
        missing: vec![],
    }
}

#[test]
fn a_whole_file_gives_every_typed_row_and_is_ready() {
    let shape = file(KINDS.iter().map(|kind| row(kind, kind)).collect());
    for moment in MOMENTS {
        let reading = read(&shape, moment);
        assert_eq!(reading.faults, vec![]);
        assert_eq!(
            reading.rows,
            KINDS
                .iter()
                .map(|kind| ready(kind, kind))
                .collect::<Vec<_>>()
        );
        assert_eq!(reading.verdict, Verdict::Ready);
    }
}

#[test]
fn a_text_that_is_not_one_json_object_gives_that_fault_alone() {
    let whole = file(vec![row("test", "good")]).text();
    let broken = whole.trim_end_matches('}').to_string();
    let two = format!("{whole}{whole}");
    for text in ["", "outcome", broken.as_str(), two.as_str()] {
        let reading = judge(text, Moment::Plan, &facts());
        assert!(
            matches!(
                reading.faults.as_slice(),
                [Fault {
                    place: Place::File,
                    reason: Reason::NotJson { .. }
                }]
            ),
            "{text}: {reading:?}"
        );
        assert_eq!(reading.rows, vec![]);
        assert_eq!(reading.verdict, Verdict::Blocked);
    }
    let list = format!("[{whole}]");
    for text in [list.as_str(), "1", "null", r#""outcome""#] {
        let reading = judge(text, Moment::Plan, &facts());
        assert_eq!(
            reading.faults,
            vec![Fault {
                place: Place::File,
                reason: Reason::NotObject
            }],
            "{text}"
        );
        assert_eq!(reading.rows, vec![]);
        assert_eq!(reading.verdict, Verdict::Blocked);
    }
}

#[test]
fn an_unknown_schema_version_gives_that_fault_alone() {
    for version in ["0", "2", "-1", "1.0", r#""1""#, "true", "null", "[1]"] {
        let mut shape = file(vec![row("test", "good")]);
        change(&mut shape.fields, "schema_version", version);
        change(&mut shape.fields, "outcome", r#""""#);
        for moment in MOMENTS {
            let reading = read(&shape, moment);
            assert_eq!(
                reading.faults,
                vec![fault("schema_version", Reason::UnknownVersion)],
                "{version}"
            );
            assert_eq!(reading.rows, vec![]);
            assert_eq!(reading.verdict, Verdict::Blocked);
        }
    }
}

#[test]
fn each_fault_of_a_file_field_is_named_beside_a_good_row() {
    let mut cases = 0;
    for name in ["schema_version", "outcome", "scope", "undo"] {
        let mut variants = vec![("missing", Reason::MissingField)];
        variants.push(("repeated", Reason::RepeatedField));
        if name != "schema_version" {
            variants.push((r#""""#, Reason::Empty));
            variants.push(("5", Reason::NotText));
        }
        for (how, reason) in variants {
            let mut shape = file(vec![row("test", "good")]);
            change(&mut shape.fields, name, how);
            for moment in MOMENTS {
                let reading = read(&shape, moment);
                assert_eq!(reading.faults, vec![fault(name, reason.clone())], "{how}");
                assert_eq!(reading.rows, vec![ready("test", "good")]);
                assert_eq!(reading.verdict, Verdict::Blocked);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 28);
}

#[test]
fn an_unknown_file_field_is_named_beside_a_good_row() {
    let mut shape = file(vec![row("test", "good")]);
    shape
        .fields
        .insert(1, ("status".into(), r#""Ready""#.into()));
    let reading = read(&shape, Moment::Verify);
    assert_eq!(reading.faults, vec![unknown("file", 1)]);
    assert_eq!(reading.rows, vec![ready("test", "good")]);
    assert_eq!(reading.verdict, Verdict::Blocked);
}

#[test]
fn a_criteria_field_with_no_row_to_read_is_a_fault() {
    for (value, reason) in [
        ("[]", Reason::Empty),
        ("{}", Reason::NotList),
        (r#""rows""#, Reason::NotList),
        ("missing", Reason::MissingField),
    ] {
        let mut shape = file(vec![]);
        change(&mut shape.fields, "criteria", value);
        for moment in MOMENTS {
            let reading = read(&shape, moment);
            assert_eq!(reading.faults, vec![fault("criteria", reason.clone())]);
            assert_eq!(reading.rows, vec![]);
            assert_eq!(reading.verdict, Verdict::Blocked);
        }
    }
}

#[test]
fn a_repeated_criteria_field_keeps_the_rows_of_both() {
    let mut shape = file(vec![row("test", "first")]);
    let second = format!("[{}]", row("pin", "second").text());
    shape.fields.push(("criteria".into(), second));
    let reading = read(&shape, Moment::Plan);
    assert_eq!(
        reading.faults,
        vec![fault("criteria", Reason::RepeatedField)]
    );
    assert_eq!(
        reading.rows,
        vec![ready("test", "first"), ready("pin", "second")]
    );
}

#[test]
fn file_faults_come_in_the_order_of_the_file_and_missing_fields_last() {
    let text = r#"{"undo": "", "status": 1, "scope": 5, "criteria": [], "schema_version": 1}"#;
    assert_eq!(
        judge(text, Moment::Plan, &facts()).faults,
        vec![
            fault("undo", Reason::Empty),
            unknown("file", 1),
            fault("scope", Reason::NotText),
            fault("criteria", Reason::Empty),
            fault("outcome", Reason::MissingField),
        ]
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Text,
    Path,
    Paths,
    Places,
}

fn proof_fields(kind: &str) -> &'static [(&'static str, Sort)] {
    match kind {
        "rule" => &[("rule", Sort::Text)],
        "regression" => &[
            ("file", Sort::Path),
            ("test", Sort::Text),
            ("fixes", Sort::Paths),
            ("same_cause", Sort::Places),
        ],
        _ => &[("file", Sort::Path), ("test", Sort::Text)],
    }
}

fn wrong_values(field: &str, sort: Sort) -> Vec<(&'static str, Fault)> {
    let item = |index: usize, reason| fault(&format!("{field}[{index}]"), reason);
    let mut wrong = vec![
        ("missing", fault(field, Reason::MissingField)),
        ("repeated", fault(field, Reason::RepeatedField)),
    ];
    wrong.extend(match sort {
        Sort::Text => vec![
            ("5", fault(field, Reason::NotText)),
            (r#""""#, fault(field, Reason::Empty)),
        ],
        Sort::Path => vec![
            ("5", fault(field, Reason::NotText)),
            (r#""""#, fault(field, Reason::Empty)),
        ],
        Sort::Paths => vec![
            (r#""src/lib.rs""#, fault(field, Reason::NotList)),
            ("[]", fault(field, Reason::Empty)),
            (r#"["src/lib.rs", 5]"#, item(1, Reason::NotText)),
            (r#"["src/lib.rs", ""]"#, item(1, Reason::Empty)),
        ],
        Sort::Places => vec![
            ("5", fault(field, Reason::NotTextOrList)),
            ("{}", fault(field, Reason::NotTextOrList)),
            ("null", fault(field, Reason::NotTextOrList)),
            ("[]", fault(field, Reason::Empty)),
            (r#""""#, fault(field, Reason::Empty)),
            (r#"["src/other.rs", ""]"#, item(1, Reason::Empty)),
            ("[5]", item(0, Reason::NotText)),
        ],
    });
    wrong
}

fn beside_a_good_row(bad: RowShape) -> Vec<RowResult> {
    MOMENTS
        .iter()
        .map(|&moment| {
            let reading = read(&file(vec![row("test", "good"), bad.clone()]), moment);
            assert_eq!(reading.faults, vec![]);
            assert_eq!(reading.rows.len(), 2);
            assert_eq!(reading.rows[0], ready("test", "good"));
            assert_eq!(reading.verdict, Verdict::Blocked, "{reading:?}");
            reading.rows[1].clone()
        })
        .collect()
}

fn both_moments(faults: &[Fault]) -> Vec<RowResult> {
    vec![faulty(faults.to_vec()); 2]
}

#[test]
fn each_form_fault_of_a_proof_field_is_named_for_each_kind() {
    let mut cases = 0;
    for kind in KINDS {
        for &(name, sort) in proof_fields(kind) {
            for (how, expected) in wrong_values(&format!("proof.{name}"), sort) {
                let mut bad = row(kind, "bad");
                change(&mut bad.proof, name, how);
                let at = format!("{kind} {name} {how}");
                assert_eq!(beside_a_good_row(bad), both_moments(&[expected]), "{at}");
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 51);
}

#[test]
fn a_field_of_another_proof_kind_is_unknown() {
    let mut cases = 0;
    for kind in KINDS {
        for name in ["file", "test", "fixes", "same_cause", "rule", "command"] {
            if proof_fields(kind).iter().any(|(held, _)| *held == name) {
                continue;
            }
            let mut bad = row(kind, "bad");
            change(&mut bad.proof, name, "unknown");
            let expected = unknown("proof", 1 + proof_fields(kind).len());
            assert_eq!(beside_a_good_row(bad), both_moments(&[expected]), "{kind}");
            cases += 1;
        }
    }
    assert_eq!(cases, 19);
}

#[test]
fn each_form_fault_of_a_row_field_is_named() {
    for (name, how, reason) in [
        ("id", "missing", Reason::MissingField),
        ("id", "repeated", Reason::RepeatedField),
        ("id", r#""""#, Reason::Empty),
        ("id", "5", Reason::NotText),
        ("text", "missing", Reason::MissingField),
        ("text", "repeated", Reason::RepeatedField),
        ("text", r#""""#, Reason::Empty),
        ("text", "5", Reason::NotText),
        ("proof", "missing", Reason::MissingField),
        ("proof", "repeated", Reason::RepeatedField),
        ("proof", r#""a test""#, Reason::NotObject),
        ("proof", "[]", Reason::NotObject),
    ] {
        let mut bad = row("test", "bad");
        change(&mut bad.outer, name, how);
        let expected = both_moments(&[fault(name, reason)]);
        assert_eq!(beside_a_good_row(bad), expected, "{name} {how}");
    }
}

#[test]
fn a_proof_kind_that_the_form_does_not_hold_blocks_at_both_moments() {
    for kind in ["command", "Test", "tests", " test", "   "] {
        let mut bad = row("test", "bad");
        change(&mut bad.proof, "kind", &format!("{kind:?}"));
        change(&mut bad.proof, "command", "unknown");
        let expected = fault("proof.kind", Reason::UnsupportedKind);
        assert_eq!(beside_a_good_row(bad), both_moments(&[expected]));
    }
    for (how, reason) in [
        ("missing", Reason::MissingField),
        (r#""""#, Reason::Empty),
        ("5", Reason::NotText),
    ] {
        let mut bad = row("test", "bad");
        change(&mut bad.proof, "kind", how);
        let expected = both_moments(&[fault("proof.kind", reason)]);
        assert_eq!(beside_a_good_row(bad), expected, "{how}");
    }
}

#[test]
fn a_repeated_proof_kind_is_judged_each_time() {
    let mut bad = row("test", "bad");
    bad.proof.push(("kind".into(), r#""command""#.into()));
    let expected = [
        fault("proof.kind", Reason::RepeatedField),
        fault("proof.kind", Reason::UnsupportedKind),
    ];
    assert_eq!(beside_a_good_row(bad), both_moments(&expected));
}

#[test]
fn a_row_that_is_not_an_object_is_faulty_in_its_place() {
    let good = row("test", "good").text();
    let mut shape = file(vec![]);
    let rows = format!(r#"["a test passes", {good}]"#);
    change(&mut shape.fields, "criteria", &rows);
    let reading = read(&shape, Moment::Verify);
    let no_object = faulty(vec![Fault {
        place: Place::Row,
        reason: Reason::NotObject,
    }]);
    assert_eq!(reading.rows, vec![no_object, ready("test", "good")]);
    assert_eq!(reading.verdict, Verdict::Blocked);
}

#[test]
fn every_form_fault_of_one_row_is_named_in_the_order_of_the_file() {
    let mut bad = row("regression", "bad");
    change(&mut bad.outer, "id", r#""""#);
    change(&mut bad.outer, "text", "5");
    change(&mut bad.outer, "done", "unknown");
    change(&mut bad.proof, "test", r#""""#);
    change(&mut bad.proof, "fixes", "[]");
    change(&mut bad.proof, "same_cause", "missing");
    change(&mut bad.proof, "status", "unknown");
    let expected = [
        fault("id", Reason::Empty),
        fault("text", Reason::NotText),
        fault("proof.test", Reason::Empty),
        fault("proof.fixes", Reason::Empty),
        unknown("proof", 4),
        fault("proof.same_cause", Reason::MissingField),
        unknown("row", 3),
    ];
    assert_eq!(beside_a_good_row(bad), both_moments(&expected));
}

#[test]
fn the_search_that_found_no_other_place_is_a_same_cause() {
    let mut found_none = row("regression", "search");
    let search = r#""searched each caller, none found""#;
    change(&mut found_none.proof, "same_cause", search);
    let mut expected = typed("regression", "search");
    if let Proof::Regression { same_cause, .. } = &mut expected.proof {
        *same_cause = SameCause::Search("searched each caller, none found".into());
    }
    let reading = read(&file(vec![found_none]), Moment::Verify);
    assert_eq!(reading.rows[0], RowResult::Ready(expected));
}

const BAD_PATHS: [&str; 24] = [
    " src/lib.rs",
    "src/lib.rs ",
    "src /lib.rs",
    "src/ lib.rs",
    "src/\u{e9}.rs",
    "src/a\u{200b}.rs",
    "C:/src/lib.rs",
    "src/a:b.rs",
    "src/a\0b.rs",
    "src/a\nb.rs",
    "src/a\u{7f}.rs",
    "src/a\u{85}.rs",
    "src/.",
    ".",
    "/",
    "/src/lib.rs",
    "src//lib.rs",
    "src/",
    "./src/lib.rs",
    "src/./lib.rs",
    "../src/lib.rs",
    "src/../src/lib.rs",
    "src\\lib.rs",
    "..",
];

fn missing(at: &str, path: &str) -> Missing {
    Missing {
        field: field(at),
        path: path.into(),
        not_in: if at.starts_with("proof.fixes") {
            NotIn::EitherTree
        } else {
            NotIn::Head
        },
    }
}

fn absent(field: &str, path: &str) -> Reason {
    match missing(field, path).not_in {
        NotIn::Head => Reason::NotInHead(path.into()),
        NotIn::EitherTree => Reason::NotInEitherTree(path.into()),
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

fn only_row(row: RowShape, moment: Moment) -> (RowResult, Verdict) {
    let reading = read(&file(vec![row]), moment);
    assert_eq!(reading.faults, vec![]);
    let verdict = reading.verdict;
    let result = reading.rows.first().cloned();
    (result.unwrap_or(faulty(vec![])), verdict)
}

fn verdict_of(result: &RowResult) -> Verdict {
    match result {
        RowResult::Ready(_) => Verdict::Ready,
        RowResult::Waiting(_) => Verdict::Waiting,
        RowResult::Faulty { .. } => Verdict::Blocked,
    }
}

#[test]
fn one_run_names_a_bad_regression_row_an_absent_test_and_an_empty_undo() {
    let mut no_path = row("regression", "bug");
    change(&mut no_path.proof, "fixes", r#"["parse_total"]"#);
    let mut no_file = row("test", "absent");
    change(&mut no_file.proof, "file", r#""tests/none.rs""#);
    let mut shape = file(vec![no_path, no_file, row("journey", "good")]);
    change(&mut shape.fields, "undo", r#""""#);
    let reading = read(&shape, Moment::Verify);
    assert_eq!(reading.faults, vec![fault("undo", Reason::Empty)]);
    assert_eq!(
        reading.rows,
        vec![
            faulty(vec![fault(
                "proof.fixes[0]",
                absent("proof.fixes[0]", "parse_total")
            )]),
            faulty(vec![fault(
                "proof.file",
                absent("proof.file", "tests/none.rs")
            )]),
            ready("journey", "good"),
        ]
    );
    assert_eq!(reading.verdict, Verdict::Blocked);
}

#[test]
fn each_proof_kind_is_judged_by_the_trees_that_hold_its_file_at_each_moment() {
    let places = [
        "tests/both.rs",
        "tests/base.rs",
        "tests/head.rs",
        "tests/none.rs",
    ];
    let table = [
        (
            "test",
            "file",
            Moment::Plan,
            ["ready", "waiting", "ready", "waiting"],
        ),
        (
            "test",
            "file",
            Moment::Verify,
            ["ready", "missing", "ready", "missing"],
        ),
        (
            "journey",
            "file",
            Moment::Plan,
            ["ready", "waiting", "ready", "waiting"],
        ),
        (
            "journey",
            "file",
            Moment::Verify,
            ["ready", "missing", "ready", "missing"],
        ),
        (
            "regression",
            "file",
            Moment::Plan,
            ["ready", "waiting", "ready", "waiting"],
        ),
        (
            "regression",
            "file",
            Moment::Verify,
            ["ready", "missing", "ready", "missing"],
        ),
        (
            "regression",
            "fixes",
            Moment::Plan,
            ["ready", "ready", "ready", "waiting"],
        ),
        (
            "regression",
            "fixes",
            Moment::Verify,
            ["ready", "ready", "ready", "missing"],
        ),
        (
            "pin",
            "file",
            Moment::Plan,
            ["ready", "waiting", "no base", "no base, missing"],
        ),
        (
            "pin",
            "file",
            Moment::Verify,
            ["ready", "missing", "no base", "no base, missing"],
        ),
    ];
    let mut cases = 0;
    for (kind, name, moment, results) in table {
        for (path, expected) in places.iter().zip(results) {
            let mut shape = row(kind, "row");
            let mut wanted = typed(kind, "row");
            let field = if name == "fixes" {
                change(&mut shape.proof, name, &format!("[{path:?}]"));
                "proof.fixes[0]"
            } else {
                change(&mut shape.proof, name, &quoted(path));
                "proof.file"
            };
            match &mut wanted.proof {
                Proof::Regression { fixes, .. } if name == "fixes" => {
                    *fixes = vec![path.to_string()];
                }
                Proof::Test(test)
                | Proof::Journey(test)
                | Proof::Pin(test)
                | Proof::Regression { test, .. } => test.file = path.to_string(),
                Proof::Rule { .. } | Proof::Service { .. } => {}
            }
            let no_base = fault(field, Reason::NotInBase(path.to_string()));
            let absent = fault(field, absent(field, path));
            let expected = match expected {
                "ready" => RowResult::Ready(wanted),
                "waiting" => RowResult::Waiting(vec![missing(field, path)]),
                "missing" => faulty(vec![absent]),
                "no base" => faulty(vec![no_base]),
                _ if moment == Moment::Plan => RowResult::Faulty {
                    faults: vec![no_base],
                    missing: vec![missing(field, path)],
                },
                _ => faulty(vec![no_base, absent]),
            };
            let verdict = verdict_of(&expected);
            assert_eq!(
                only_row(shape, moment),
                (expected, verdict),
                "{kind} {name} {path} {moment:?}"
            );
            cases += 1;
        }
    }
    assert_eq!(cases, 40);
}

#[test]
fn a_rule_proof_needs_a_rule_that_the_program_holds_and_no_file() {
    for moment in MOMENTS {
        let no_files = facts_of(&[], &[], &["HE-FILE-LENGTH"]);
        let known = judge(&file(vec![row("rule", "known")]).text(), moment, &no_files);
        assert_eq!(known.rows, vec![ready("rule", "known")]);
        assert_eq!(known.verdict, Verdict::Ready);
        for id in ["HE-NO-SUCH-RULE", "he-file-length", "HE-FILE-LENGTH-2"] {
            let mut unknown = row("rule", "unknown");
            change(&mut unknown.proof, "rule", &quoted(id));
            let expected = vec![fault("proof.rule", Reason::UnknownRule(id.into()))];
            assert_eq!(
                only_row(unknown, moment),
                (faulty(expected), Verdict::Blocked)
            );
        }
    }
}

#[test]
fn a_path_that_is_not_plain_is_a_fault_at_both_moments_in_each_path_field() {
    let mut cases = 0;
    for kind in ["test", "journey", "regression", "pin"] {
        for path in BAD_PATHS {
            let mut shapes = vec![(row(kind, "bad"), "file", quoted(path), "proof.file")];
            if kind == "regression" {
                let list = format!(r#"["src/lib.rs", {}]"#, quoted(path));
                shapes.push((row(kind, "bad"), "fixes", list, "proof.fixes[1]"));
            }
            for (mut shape, name, value, field) in shapes {
                change(&mut shape.proof, name, &value);
                for moment in MOMENTS {
                    let reading = read(&file(vec![shape.clone()]), moment);
                    assert_eq!(
                        reading.rows[0],
                        faulty(vec![fault(field, Reason::NotPlainPath)]),
                        "{kind} {path:?}"
                    );
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 240);
}

#[test]
fn a_folder_is_a_missing_file() {
    for (kind, name, value, field, folder) in [
        ("test", "file", r#""tests""#, "proof.file", "tests"),
        ("regression", "fixes", r#"["src"]"#, "proof.fixes[0]", "src"),
    ] {
        let mut shape = row(kind, "folder");
        change(&mut shape.proof, name, value);
        assert_eq!(
            only_row(shape.clone(), Moment::Plan).0,
            RowResult::Waiting(vec![missing(field, folder)])
        );
        assert_eq!(
            only_row(shape, Moment::Verify).0,
            faulty(vec![fault(field, absent(field, folder))])
        );
    }
}

#[test]
fn a_waiting_row_names_each_missing_path() {
    let mut shape = row("regression", "row");
    change(&mut shape.proof, "file", r#""tests/new.rs""#);
    change(
        &mut shape.proof,
        "fixes",
        r#"["src/lib.rs", "src/new.rs", "parse_total"]"#,
    );
    let expected = vec![
        missing("proof.file", "tests/new.rs"),
        missing("proof.fixes[1]", "src/new.rs"),
        missing("proof.fixes[2]", "parse_total"),
    ];
    assert_eq!(
        only_row(shape, Moment::Plan),
        (RowResult::Waiting(expected), Verdict::Waiting)
    );
}

#[test]
fn an_id_that_two_rows_share_is_a_fault_of_each_of_them_only() {
    let shape = file(vec![
        row("test", "same"),
        row("pin", "own"),
        row("rule", "same"),
        row("journey", "Same"),
        row("journey", "same"),
    ]);
    let shared = faulty(vec![fault("id", Reason::SharedId { first_row: 0 })]);
    for moment in MOMENTS {
        let reading = read(&shape, moment);
        assert_eq!(
            reading.rows,
            vec![
                shared.clone(),
                ready("pin", "own"),
                shared.clone(),
                ready("journey", "Same"),
                shared.clone(),
            ]
        );
        assert_eq!(reading.verdict, Verdict::Blocked);
    }
}

#[test]
fn an_id_that_one_row_repeats_is_not_shared_with_another_row() {
    let mut twice = row("test", "twice");
    change(&mut twice.outer, "id", "repeated");
    let reading = read(&file(vec![twice]), Moment::Plan);
    assert_eq!(
        reading.rows[0],
        faulty(vec![fault("id", Reason::RepeatedField)])
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Form,
    Path,
    Name,
}

struct Plant {
    class: Class,
    kind: &'static str,
    target: &'static str,
    how: &'static str,
    order: usize,
    field: &'static str,
    reason: Reason,
}

impl Plant {
    fn place(&self) -> &'static str {
        if self.kind != "regression" || self.target == "proof.kind" {
            "proof"
        } else if self.how != "unknown first" {
            self.target
        } else if self.target.starts_with("proof.") {
            "proof.entry"
        } else {
            "entry"
        }
    }

    fn shares_a_place_with(&self, other: &Plant) -> bool {
        let inside = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}."));
        inside(self.place(), other.place()) || inside(other.place(), self.place())
    }

    fn put_in(&self, shape: &mut RowShape) {
        if self.kind != "regression" {
            shape.proof = row(self.kind, "any").proof;
        }
        match self.target.strip_prefix("proof.") {
            Some(name) => change(&mut shape.proof, name, self.how),
            None => change(&mut shape.outer, self.target, self.how),
        }
    }

    fn alone(&self, moment: Moment) -> RowResult {
        let field = self.field;
        match &self.reason {
            Reason::NotInHead(path) | Reason::NotInEitherTree(path) if moment == Moment::Plan => {
                RowResult::Waiting(vec![missing(field, path)])
            }
            Reason::UnknownField if field.starts_with("proof.") => {
                faulty(vec![unknown("proof", 0)])
            }
            Reason::UnknownField => faulty(vec![unknown("row", 0)]),
            _ => faulty(vec![fault(field, self.reason.clone())]),
        }
    }
}

fn row_plants() -> Vec<Plant> {
    let mut plants = Vec::new();
    for (target, how, order, reason) in [
        ("id", "missing", 100, Reason::MissingField),
        ("id", "repeated", 1, Reason::RepeatedField),
        ("id", r#""""#, 1, Reason::Empty),
        ("id", "5", 1, Reason::NotText),
        ("text", "missing", 101, Reason::MissingField),
        ("text", "repeated", 2, Reason::RepeatedField),
        ("text", r#""""#, 2, Reason::Empty),
        ("text", "5", 2, Reason::NotText),
        ("proof", "missing", 102, Reason::MissingField),
        ("proof", "repeated", 3, Reason::RepeatedField),
        ("proof", "5", 3, Reason::NotObject),
        ("status", "unknown first", 0, Reason::UnknownField),
        ("done", "unknown first", 0, Reason::UnknownField),
        ("proof.kind", "missing", 10, Reason::MissingField),
        ("proof.kind", "5", 10, Reason::NotText),
        ("proof.kind", r#""command""#, 10, Reason::UnsupportedKind),
        ("proof.file", "missing", 21, Reason::MissingField),
        ("proof.file", "repeated", 11, Reason::RepeatedField),
        ("proof.file", "5", 11, Reason::NotText),
        ("proof.file", r#""""#, 11, Reason::Empty),
        ("proof.test", "missing", 22, Reason::MissingField),
        ("proof.test", "repeated", 12, Reason::RepeatedField),
        ("proof.test", r#""""#, 12, Reason::Empty),
        ("proof.fixes", "missing", 23, Reason::MissingField),
        ("proof.fixes", "5", 13, Reason::NotList),
        ("proof.fixes", "[]", 13, Reason::Empty),
        ("proof.same_cause", "missing", 24, Reason::MissingField),
        ("proof.same_cause", "5", 14, Reason::NotTextOrList),
        ("proof.same_cause", "[]", 14, Reason::Empty),
        ("proof.status", "unknown first", 10, Reason::UnknownField),
        ("proof.rule", "unknown first", 10, Reason::UnknownField),
    ] {
        plants.push(Plant {
            class: Class::Form,
            kind: "regression",
            target,
            how,
            order,
            field: target,
            reason,
        });
    }
    for (kind, target, how, order, field, reason) in [
        (
            "pin",
            "proof.file",
            r#""tests/head.rs""#,
            11,
            "proof.file",
            Reason::NotInBase("tests/head.rs".into()),
        ),
        (
            "regression",
            "proof.file",
            r#""/a.rs""#,
            11,
            "proof.file",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.file",
            r#""src//a.rs""#,
            11,
            "proof.file",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.file",
            r#""./a.rs""#,
            11,
            "proof.file",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.file",
            r#""src/../a.rs""#,
            11,
            "proof.file",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.file",
            r#""src\\a.rs""#,
            11,
            "proof.file",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.file",
            r#""tests/none.rs""#,
            11,
            "proof.file",
            absent("proof.file", "tests/none.rs"),
        ),
        (
            "regression",
            "proof.file",
            r#""tests""#,
            11,
            "proof.file",
            absent("proof.file", "tests"),
        ),
        (
            "regression",
            "proof.fixes",
            r#"["src/lib.rs", "../a.rs"]"#,
            13,
            "proof.fixes[1]",
            Reason::NotPlainPath,
        ),
        (
            "regression",
            "proof.fixes",
            r#"["parse_total"]"#,
            13,
            "proof.fixes[0]",
            absent("proof.fixes[0]", "parse_total"),
        ),
    ] {
        plants.push(Plant {
            class: Class::Path,
            kind,
            target,
            how,
            order,
            field,
            reason,
        });
    }
    for (kind, target, how, order, reason) in [
        (
            "rule",
            "proof.rule",
            r#""HE-NONE""#,
            11,
            Reason::UnknownRule("HE-NONE".into()),
        ),
        (
            "regression",
            "id",
            "shared",
            0,
            Reason::SharedId { first_row: 0 },
        ),
    ] {
        plants.push(Plant {
            class: Class::Name,
            kind,
            target,
            how,
            order,
            field: target,
            reason,
        });
    }
    plants
}

fn slot(id: &str, plants: &[&Plant]) -> Vec<RowShape> {
    let ordinary = row("regression", id);
    let mut planted = ordinary.clone();
    for plant in plants {
        plant.put_in(&mut planted);
    }
    let mut rows = vec![planted];
    if plants.iter().any(|plant| plant.how == "shared") {
        rows.push(ordinary);
    }
    rows
}

type FilePlant = (&'static str, &'static str, usize);

const FILE_PLANTS: [FilePlant; 15] = [
    ("schema_version", "missing", 100),
    ("schema_version", "repeated", 1),
    ("outcome", "missing", 101),
    ("outcome", "repeated", 2),
    ("outcome", r#""""#, 2),
    ("outcome", "5", 2),
    ("scope", "missing", 102),
    ("scope", "repeated", 3),
    ("scope", r#""""#, 3),
    ("scope", "5", 3),
    ("undo", "missing", 103),
    ("undo", "repeated", 4),
    ("undo", r#""""#, 4),
    ("undo", "5", 4),
    ("status", "unknown first", 0),
];

fn planted_file(file_plants: &[FilePlant], first: &[&Plant], last: &[&Plant]) -> FileShape {
    let mut rows = slot("first", first);
    rows.push(row("test", "good"));
    rows.extend(slot("last", last));
    let mut shape = file(rows);
    for (name, how, _) in file_plants {
        change(&mut shape.fields, name, how);
    }
    shape
}

fn moved(result: &RowResult, by: usize) -> RowResult {
    let mut result = result.clone();
    if let RowResult::Faulty { faults, .. } = &mut result {
        for fault in faults {
            if let Reason::SharedId { first_row } = &mut fault.reason {
                *first_row += by;
            }
        }
    }
    result
}

fn joined<'a>(before: &[&'a RowResult], after: &[&'a RowResult]) -> Vec<&'a RowResult> {
    before.iter().chain(after).copied().collect()
}

#[test]
fn each_planted_row_fault_alone_gives_its_own_result_and_leaves_the_others() {
    for moment in MOMENTS {
        for plant in row_plants() {
            let reading = read(&planted_file(&[], &[&plant], &[]), moment);
            let at = format!("{} {} {moment:?}", plant.target, plant.how);
            assert_eq!(reading.faults, vec![], "{at}");
            assert_eq!(reading.rows[0], plant.alone(moment), "{at}");
            let shared = plant.how == "shared";
            assert_eq!(reading.rows.len(), 3 + usize::from(shared), "{at}");
            if shared {
                assert_eq!(reading.rows[1], plant.alone(moment));
            }
            let rest = &reading.rows[1 + usize::from(shared)..];
            assert_eq!(rest, [ready("test", "good"), ready("regression", "last")]);
            assert_eq!(reading.verdict, verdict_of(&plant.alone(moment)));
        }
    }
}

#[test]
fn two_faults_in_two_places_give_the_two_single_results_joined() {
    let plants = row_plants();
    let good = ready("test", "good");
    let mut cases = 0;
    for moment in MOMENTS {
        let single_files: Vec<Reading> = FILE_PLANTS
            .iter()
            .map(|plant| read(&planted_file(&[*plant], &[], &[]), moment))
            .collect();
        let first: Vec<Reading> = plants
            .iter()
            .map(|plant| read(&planted_file(&[], &[plant], &[]), moment))
            .collect();
        let last: Vec<Reading> = plants
            .iter()
            .map(|plant| read(&planted_file(&[], &[], &[plant]), moment))
            .collect();
        for (index, a) in FILE_PLANTS.iter().enumerate() {
            for (other, b) in FILE_PLANTS.iter().enumerate().skip(index + 1) {
                if a.0 == b.0 {
                    continue;
                }
                let mut both = [(a.2, &single_files[index]), (b.2, &single_files[other])];
                both.sort_by_key(|(order, _)| *order);
                let faults: Vec<Fault> = both
                    .iter()
                    .flat_map(|(_, single)| single.faults.to_vec())
                    .collect();
                let pair = read(&planted_file(&[*a, *b], &[], &[]), moment);
                assert_eq!(pair.faults, faults, "{a:?} {b:?}");
                assert_eq!(pair.rows, single_files[index].rows, "{a:?} {b:?}");
                assert_eq!(pair.rows[1], good);
                assert_eq!(pair.verdict, Verdict::Blocked);
                cases += 1;
            }
            for (other, plant) in plants.iter().enumerate() {
                for (shape, single) in [
                    (planted_file(&[*a], &[plant], &[]), &first[other]),
                    (planted_file(&[*a], &[], &[plant]), &last[other]),
                ] {
                    let pair = read(&shape, moment);
                    assert_eq!(pair.faults, single_files[index].faults, "{a:?}");
                    assert_eq!(pair.rows, single.rows, "{a:?} {}", plant.target);
                    assert!(pair.rows.contains(&good));
                    assert_eq!(pair.verdict, Verdict::Blocked);
                    cases += 1;
                }
            }
        }
        for (a, before) in plants.iter().zip(&first) {
            for (b, after) in plants.iter().zip(&last) {
                let pair = read(&planted_file(&[], &[a], &[b]), moment);
                let kept: Vec<&RowResult> =
                    before.rows.iter().take(before.rows.len() - 1).collect();
                let by = usize::from(a.how == "shared");
                let added: Vec<RowResult> = after
                    .rows
                    .iter()
                    .skip(2)
                    .map(|row| moved(row, by))
                    .collect();
                let added: Vec<&RowResult> = added.iter().collect();
                let at = format!("{} {} {} {}", a.target, a.how, b.target, b.how);
                assert_eq!(pair.faults, vec![], "{at}");
                let rows: Vec<&RowResult> = pair.rows.iter().collect();
                assert_eq!(rows, joined(&kept, &added), "{at}");
                assert!(pair.rows.contains(&good));
                let waits = [a, b]
                    .iter()
                    .all(|plant| matches!(plant.alone(moment), RowResult::Waiting(_)));
                let verdict = if waits {
                    Verdict::Waiting
                } else {
                    Verdict::Blocked
                };
                assert_eq!(pair.verdict, verdict, "{at}");
                cases += 1;
            }
        }
    }
    assert_eq!(row_plants().len(), 43);
    assert_eq!(cases, 2 * (86 + 15 * 43 * 2 + 43 * 43));
}

fn parts(result: &RowResult) -> (Vec<Fault>, Vec<Missing>) {
    match result {
        RowResult::Ready(_) => (vec![], vec![]),
        RowResult::Waiting(missing) => (vec![], missing.clone()),
        RowResult::Faulty { faults, missing } => (faults.clone(), missing.clone()),
    }
}

fn one_row_with_both(first: &RowResult, second: &RowResult) -> RowResult {
    let (mut faults, mut missing) = parts(first);
    let (more_faults, more_missing) = parts(second);
    faults.extend(more_faults);
    missing.extend(more_missing);
    if faults.is_empty() {
        RowResult::Waiting(missing)
    } else {
        RowResult::Faulty { faults, missing }
    }
}

#[test]
fn two_faults_in_one_row_give_the_two_single_results_joined() {
    let plants = row_plants();
    let (mut cases, mut form_and_path) = (0, 0);
    for moment in MOMENTS {
        let singles: Vec<Reading> = plants
            .iter()
            .map(|plant| read(&planted_file(&[], &[plant], &[]), moment))
            .collect();
        for (index, a) in plants.iter().enumerate() {
            for (other, b) in plants.iter().enumerate().skip(index + 1) {
                if a.shares_a_place_with(b) {
                    continue;
                }
                let mut both = [(a.order, &singles[index]), (b.order, &singles[other])];
                both.sort_by_key(|(order, _)| *order);
                let [(_, before), (_, after)] = both;
                let expected = one_row_with_both(&before.rows[0], &after.rows[0]);
                let reading = read(&planted_file(&[], &[a, b], &[]), moment);
                let at = format!("{} {} {} {}", a.target, a.how, b.target, b.how);
                assert_eq!(reading.rows[0], expected, "{at} {moment:?}");
                assert!(reading.rows.contains(&ready("test", "good")), "{at}");
                cases += 1;
                let classes = [a.class, b.class];
                if classes.contains(&Class::Form) && classes.contains(&Class::Path) {
                    form_and_path += 1;
                }
            }
        }
    }
    assert_eq!(cases, 2 * 594);
    assert_eq!(form_and_path, 2 * 201);
}

#[test]
fn an_empty_path_and_an_empty_text_of_one_row_are_both_named() {
    for (kind, name, how, field) in [
        ("test", "file", r#""""#, "proof.file"),
        ("regression", "fixes", r#"[""]"#, "proof.fixes[0]"),
    ] {
        let mut bad = row(kind, "bad");
        change(&mut bad.outer, "text", r#""""#);
        change(&mut bad.proof, name, how);
        let expected = [fault("text", Reason::Empty), fault(field, Reason::Empty)];
        assert_eq!(beside_a_good_row(bad), both_moments(&expected));
    }
}

#[test]
fn a_faulty_row_names_its_missing_paths_at_plan() {
    let mut bad = row("regression", "same");
    change(&mut bad.proof, "file", r#""tests/new.rs""#);
    change(&mut bad.proof, "fixes", r#"["parse_total"]"#);
    let shape = file(vec![bad, row("test", "same")]);
    assert_eq!(
        read(&shape, Moment::Plan).rows[0],
        RowResult::Faulty {
            faults: vec![fault("id", Reason::SharedId { first_row: 0 })],
            missing: vec![
                missing("proof.file", "tests/new.rs"),
                missing("proof.fixes[0]", "parse_total"),
            ],
        }
    );
}

#[test]
fn a_form_fault_hides_no_path_fault_of_the_same_row() {
    let mut bug = row("regression", "bug");
    change(&mut bug.outer, "text", r#""""#);
    change(&mut bug.proof, "file", r#""../escape.rs""#);
    change(&mut bug.proof, "fixes", r#"["parse_total"]"#);
    assert_eq!(
        only_row(bug, Moment::Verify).0,
        faulty(vec![
            fault("text", Reason::Empty),
            fault("proof.file", Reason::NotPlainPath),
            fault(
                "proof.fixes[0]",
                Reason::NotInEitherTree("parse_total".into())
            ),
        ])
    );
    let mut pin = row("pin", "pin");
    change(&mut pin.outer, "status", "unknown");
    change(&mut pin.proof, "file", r#""tests/head.rs""#);
    let expected = [
        fault("proof.file", Reason::NotInBase("tests/head.rs".into())),
        unknown("row", 3),
    ];
    assert_eq!(beside_a_good_row(pin), both_moments(&expected));
    let mut items = row("regression", "items");
    change(&mut items.proof, "fixes", r#"["../bad.rs", 5]"#);
    let expected = [
        fault("proof.fixes[0]", Reason::NotPlainPath),
        fault("proof.fixes[1]", Reason::NotText),
    ];
    assert_eq!(beside_a_good_row(items), both_moments(&expected));
}

#[test]
fn a_proof_with_no_one_kind_stops_the_checks_of_its_own_other_fields_only() {
    let repeated = || fault("proof.kind", Reason::RepeatedField);
    let unsupported = || fault("proof.kind", Reason::UnsupportedKind);
    let mut cases = 0;
    for (kinds, expected) in [
        (vec![], vec![fault("proof.kind", Reason::MissingField)]),
        (vec!["5"], vec![fault("proof.kind", Reason::NotText)]),
        (vec![r#""""#], vec![fault("proof.kind", Reason::Empty)]),
        (vec![r#""command""#], vec![unsupported()]),
        (vec![r#""regression""#, r#""pin""#], vec![repeated()]),
        (
            vec![r#""regression""#, r#""regression""#, r#""pin""#],
            vec![repeated(), repeated()],
        ),
        (vec![r#""pin""#, r#""regression""#], vec![repeated()]),
        (
            vec![r#""regression""#, r#""command""#],
            vec![repeated(), unsupported()],
        ),
        (
            vec![r#""command""#, r#""regression""#],
            vec![unsupported(), repeated()],
        ),
    ] {
        for (name, how) in [
            ("file", r#""../a.rs""#),
            ("file", r#""tests/none.rs""#),
            ("fixes", "[]"),
            ("test", "missing"),
            ("status", "unknown"),
        ] {
            let mut bad = row("regression", "bad");
            change(&mut bad.outer, "text", r#""""#);
            change(&mut bad.proof, name, how);
            change(&mut bad.proof, "kind", "missing");
            for kind in &kinds {
                bad.proof.push(("kind".into(), kind.to_string()));
            }
            let mut wanted = vec![fault("text", Reason::Empty)];
            wanted.extend(expected.clone());
            assert_eq!(
                beside_a_good_row(bad),
                both_moments(&wanted),
                "{kinds:?} {name} {how}"
            );
            cases += 1;
        }
    }
    assert_eq!(cases, 45);
}

#[test]
fn a_repeated_proof_kind_with_one_value_stops_no_check() {
    let mut bad = row("test", "bad");
    change(&mut bad.proof, "kind", "repeated");
    change(&mut bad.proof, "file", r#""../a.rs""#);
    let expected = [
        fault("proof.kind", Reason::RepeatedField),
        fault("proof.file", Reason::NotPlainPath),
    ];
    assert_eq!(beside_a_good_row(bad), both_moments(&expected));
}

#[test]
fn the_verdict_follows_the_worst_row() {
    let mut waits = row("test", "waits");
    change(&mut waits.proof, "file", r#""tests/new.rs""#);
    let mut faulty = row("test", "faulty");
    change(&mut faulty.proof, "file", r#""../new.rs""#);
    let good = row("test", "good");
    for (rows, at_plan, at_verify) in [
        (vec![&good], Verdict::Ready, Verdict::Ready),
        (vec![&good, &waits], Verdict::Waiting, Verdict::Blocked),
        (vec![&waits, &good], Verdict::Waiting, Verdict::Blocked),
        (vec![&waits, &faulty], Verdict::Blocked, Verdict::Blocked),
        (
            vec![&faulty, &waits, &good],
            Verdict::Blocked,
            Verdict::Blocked,
        ),
    ] {
        let shape = file(rows.into_iter().cloned().collect());
        assert_eq!(read(&shape, Moment::Plan).verdict, at_plan);
        assert_eq!(read(&shape, Moment::Verify).verdict, at_verify);
    }
}

const NO_WORD: [&str; 10] = [
    "",
    " ",
    "\t\n",
    "...",
    "-",
    "\u{2014}",
    "\u{e9}",
    "\u{65e5}\u{672c}",
    "\u{200b}",
    "\u{ff11}",
];
const WORDS: [&str; 6] = ["a", "Z", "0", " a ", "\u{e9}1", "-9-"];

fn faults_of_each_text_field(text: &str) -> Vec<(&'static str, Vec<Fault>)> {
    let mut found = Vec::new();
    for name in ["outcome", "scope", "undo"] {
        let mut shape = file(vec![row("test", "good")]);
        change(&mut shape.fields, name, &quoted(text));
        found.push((name, read(&shape, Moment::Verify).faults.to_vec()));
    }
    for (field, how) in [
        ("id", quoted(text)),
        ("text", quoted(text)),
        ("proof.test", quoted(text)),
        ("proof.same_cause", quoted(text)),
        ("proof.same_cause[0]", format!("[{}]", quoted(text))),
    ] {
        let mut shape = row("regression", "row");
        match field.trim_end_matches("[0]").strip_prefix("proof.") {
            Some(name) => change(&mut shape.proof, name, &how),
            None => change(&mut shape.outer, field, &how),
        }
        let (result, _) = only_row(shape, Moment::Verify);
        found.push((field, parts(&result).0));
    }
    found
}

fn check_each_text_field(text: &str, reasons: &[Reason]) -> usize {
    let found = faults_of_each_text_field(text);
    for (field, faults) in &found {
        let named = match *field {
            "id" => Some((Reason::NotName, ["a", "Z", "0"].as_slice())),
            "proof.test" => Some((Reason::NotTestName, ["a", "Z", "0", "-9-"].as_slice())),
            _ => None,
        };
        let reasons = match named {
            Some(_) if text.is_empty() => vec![Reason::Empty],
            Some((_, good)) if good.contains(&text) => vec![],
            Some((reason, _)) => vec![reason],
            None => reasons.to_vec(),
        };
        let expected: Vec<Fault> = reasons
            .iter()
            .map(|why| fault(field, why.clone()))
            .collect();
        assert_eq!(*faults, expected, "{field} {text:?}");
    }
    found.len()
}

#[test]
fn a_text_needs_an_ascii_letter_or_digit_in_each_text_field() {
    let mut cases = 0;
    for text in NO_WORD {
        cases += check_each_text_field(text, &[Reason::Empty]);
    }
    for text in WORDS {
        cases += check_each_text_field(text, &[]);
    }
    assert_eq!(cases, 16 * 8);
}

#[test]
fn a_text_holds_no_control_character_but_a_tab_and_a_line_end() {
    let mut cases = 0;
    for control in ('\0'..='\u{1f}').chain('\u{7f}'..='\u{9f}') {
        let reasons = match control {
            '\n' | '\t' => vec![],
            _ => vec![Reason::StrayControl],
        };
        for text in [
            format!("{control}ab"),
            format!("a{control}b"),
            format!("ab{control}"),
        ] {
            cases += check_each_text_field(&text, &reasons);
        }
    }
    assert_eq!(cases, 65 * 3 * 8);
    for text in ["a\r\nb", "a\r\n", "\r\na\r\n\r\nb"] {
        check_each_text_field(text, &[]);
    }
    for text in ["a\n\rb", "a\r\r\nb", "a\r\nb\r", "a\r \nb"] {
        check_each_text_field(text, &[Reason::StrayControl]);
    }
    check_each_text_field("\0", &[Reason::Empty, Reason::StrayControl]);
}

#[test]
fn a_text_may_hold_each_character_that_is_no_control_character() {
    let all: String = ('\0'..=char::MAX)
        .filter(|c| !matches!(c, '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}'))
        .collect();
    assert_eq!(all.chars().count(), 0x11_0000 - 0x800 - 65);
    let mut shape = file(vec![row("test", "good")]);
    change(&mut shape.fields, "outcome", &quoted(&all));
    let reading = read(&shape, Moment::Verify);
    assert_eq!(reading.header.map(|[outcome, _, _]| outcome), Some(all));
}

const PATH_CHARACTERS: &str = concat!(
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "abcdefghijklmnopqrstuvwxyz",
    "0123456789",
    " ._-+@~#=,()[]{}!$&'/",
);

fn passed_of_every_character(
    form: &str,
    refused_at: [&str; 4],
    door: fn(BTreeSet<String>) -> Result<Facts, Vec<BadFact>>,
    refusal: fn(usize) -> BadFact,
) -> Vec<usize> {
    let positions = [("", ""), ("", "b"), ("a", ""), ("a", "b")];
    let mut passed = Vec::new();
    for ((before, after), never) in positions.into_iter().zip(refused_at) {
        let may_pass = |c: &char| form.contains(*c) && !never.contains(*c);
        let (good, bad): (Vec<char>, Vec<char>) = ('\0'..=char::MAX).partition(may_pass);
        assert_eq!(good.len() + bad.len(), 0x11_0000 - 0x800);
        let texts = |list: &[char]| -> BTreeSet<String> {
            list.iter().map(|c| format!("{before}{c}{after}")).collect()
        };
        let bad = texts(&bad);
        let found = door(bad.clone()).err().unwrap_or_default();
        assert!(
            found.into_iter().eq((0..bad.len()).map(refusal)),
            "{before:?} {after:?}: a character passed that may not"
        );
        assert!(door(texts(&good)).is_ok(), "{before:?} {after:?}");
        passed.push(good.len());
    }
    passed
}

#[test]
fn every_character_passes_or_is_refused_in_a_path_by_the_closed_set() {
    let passed = passed_of_every_character(
        PATH_CHARACTERS,
        [" ./", " /", " /", ""],
        |paths| Facts::new(paths, BTreeSet::new(), BTreeSet::new()),
        |index| BadFact::NotPlainPath {
            tree: Tree::Base,
            index,
        },
    );
    assert_eq!(passed, [80, 81, 81, 83]);
}

#[test]
fn a_plain_path_may_hold_dots_inner_spaces_and_the_listed_marks() {
    for path in [
        ".github/workflows/ci.yml",
        "src/.hidden",
        "src/a..b.rs",
        "...",
        "tests/my test.rs",
        "tests/two  spaces.rs",
        "app/(group)/[id]/{x}/a,b.ts",
        "src/$a & b's!.rs",
        "src/a+b@c~d#e%C3%A9=f_g-h.rs",
        "a",
        "-",
    ] {
        let held = facts_of(&[path], &[path], &[]);
        let mut shape = row("regression", "row");
        change(&mut shape.proof, "file", &quoted(path));
        change(&mut shape.proof, "fixes", &format!("[{}]", quoted(path)));
        for moment in MOMENTS {
            let reading = judge(&file(vec![shape.clone()]).text(), moment, &held);
            assert_eq!(reading.verdict, Verdict::Ready, "{path:?} {reading:?}");
        }
    }
}

fn not_plain(tree: Tree, index: usize) -> BadFact {
    BadFact::NotPlainPath { tree, index }
}

fn folder(tree: Tree, path: &str) -> BadFact {
    BadFact::Folder {
        tree,
        path: path.into(),
    }
}

#[test]
fn facts_refuse_each_path_that_is_not_plain_and_each_folder() {
    let none = BTreeSet::new;
    for path in BAD_PATHS.into_iter().chain([""]) {
        let tree = names(&["src/lib.rs", path]);
        let index = usize::from(path > "src/lib.rs");
        assert_eq!(
            Facts::new(tree.clone(), tree, none()),
            Err(vec![
                not_plain(Tree::Base, index),
                not_plain(Tree::Head, index)
            ])
        );
    }
    let tree = names(&["src", "src/a", "src/a/lib.rs", "src/a.rs", "./b.rs"]);
    assert_eq!(
        Facts::new(names(&["src/"]), tree, none()),
        Err(vec![
            not_plain(Tree::Base, 0),
            not_plain(Tree::Head, 0),
            folder(Tree::Head, "src"),
            folder(Tree::Head, "src/a"),
        ])
    );
}

#[test]
fn a_file_of_one_tree_may_be_a_folder_of_the_other() {
    let held = facts_of(&["tool"], &["tool/main.rs"], &[]);
    let mut shape = row("regression", "row");
    change(&mut shape.proof, "file", r#""tool/main.rs""#);
    change(&mut shape.proof, "fixes", r#"["tool"]"#);
    let reading = judge(&file(vec![shape]).text(), Moment::Verify, &held);
    assert_eq!(reading.verdict, Verdict::Ready, "{reading:?}");
}

#[test]
fn a_reading_gives_the_header_of_a_file_with_no_header_fault() {
    let texts = ["The outcome.", "The scope.", "Revert the change."].map(str::to_string);
    let mut bad = row("test", "bad");
    change(&mut bad.proof, "file", "5");
    for shape in [file(vec![row("test", "good")]), file(vec![bad])] {
        assert_eq!(read(&shape, Moment::Plan).header, Some(texts.clone()));
    }
    assert_eq!(judge("[]", Moment::Plan, &facts()).header, None);
}

#[test]
fn each_value_of_a_repeated_field_is_judged() {
    let mut cases = 0;
    for name in ["outcome", "scope", "undo"] {
        let mut shape = file(vec![row("test", "good")]);
        shape.fields.push((name.into(), "5".into()));
        let expected = [
            fault(name, Reason::RepeatedField),
            fault(name, Reason::NotText),
        ];
        assert_eq!(read(&shape, Moment::Verify).faults, expected);
        cases += 1;
    }
    for (kind, field, reason) in [
        ("test", "id", Reason::NotText),
        ("test", "text", Reason::NotText),
        ("test", "proof", Reason::NotObject),
        ("test", "proof.kind", Reason::NotText),
        ("test", "proof.file", Reason::NotText),
        ("test", "proof.test", Reason::NotText),
        ("rule", "proof.rule", Reason::NotText),
        ("regression", "proof.fixes", Reason::NotList),
        ("regression", "proof.same_cause", Reason::NotTextOrList),
    ] {
        let mut bad = row(kind, "bad");
        match field.strip_prefix("proof.") {
            Some(name) => bad.proof.push((name.into(), "5".into())),
            None => bad.outer.push((field.into(), "5".into())),
        }
        let expected = [fault(field, Reason::RepeatedField), fault(field, reason)];
        assert_eq!(beside_a_good_row(bad), both_moments(&expected), "{field}");
        cases += 1;
    }
    assert_eq!(cases, 12);
}

#[test]
fn a_second_id_of_one_row_is_shared_with_another_row() {
    let mut twice = row("test", "first");
    twice.outer.insert(1, ("id".into(), quoted("second")));
    let shape = file(vec![twice, row("rule", "second"), row("pin", "own")]);
    let shared = || fault("id", Reason::SharedId { first_row: 0 });
    let reading = read(&shape, Moment::Verify);
    assert_eq!(
        reading.rows[0],
        faulty(vec![fault("id", Reason::RepeatedField), shared()])
    );
    assert_eq!(reading.rows[1], faulty(vec![shared()]));
    assert_eq!(reading.rows[2], ready("pin", "own"));
}

#[test]
fn an_unknown_second_schema_version_ends_the_reading() {
    let mut shape = file(vec![row("test", "good")]);
    shape.fields.push(("schema_version".into(), "2".into()));
    let reading = read(&shape, Moment::Plan);
    let expected = [fault("schema_version", Reason::UnknownVersion)];
    assert_eq!(reading.faults, expected);
    assert_eq!(reading.rows, []);
}

#[test]
fn an_unknown_key_is_named_by_its_object_and_its_index() {
    let mut bad = row("rule", "bad");
    change(&mut bad.outer, "row", "unknown first");
    change(&mut bad.outer, "proof.rule", "unknown");
    change(&mut bad.proof, "file", "unknown");
    change(&mut bad.proof, "evil", "unknown");
    change(&mut bad.proof, "proof.rule", "unknown");
    let mut shape = file(vec![bad]);
    change(&mut shape.fields, "file", "unknown first");
    change(&mut shape.fields, "id", "unknown");
    let reading = read(&shape, Moment::Verify);
    assert_eq!(reading.faults, [unknown("file", 0), unknown("file", 6)]);
    let expected = [
        ("row", 0),
        ("proof", 2),
        ("proof", 3),
        ("proof", 4),
        ("row", 4),
    ];
    let expected = expected.map(|(object, index)| unknown(object, index));
    assert_eq!(reading.rows[0], faulty(expected.to_vec()));
}

const NAME_CHARACTERS: &str = concat!(
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "abcdefghijklmnopqrstuvwxyz",
    "0123456789",
    "._-/+@#=",
);

fn with_rules(rules: BTreeSet<String>) -> Result<Facts, Vec<BadFact>> {
    Facts::new(BTreeSet::new(), BTreeSet::new(), rules)
}

#[test]
fn every_character_passes_or_is_refused_in_a_rule_id_by_the_closed_set() {
    let marks = "._-/+@#=";
    let passed = passed_of_every_character(
        NAME_CHARACTERS,
        [marks, marks, "", ""],
        with_rules,
        |index| BadFact::NotRuleId { index },
    );
    assert_eq!(passed, [62, 62, 70, 70]);
}

#[test]
fn a_rule_id_outside_the_name_form_is_refused_at_both_doors() {
    let longest = "a".repeat(128);
    let too_long = "a".repeat(129);
    for id in [
        "   ",
        "\0",
        "rule\0id",
        "rule\n",
        "HE-FILE-LENGTH ",
        " a",
        "-a",
        "a b",
        "a:b",
        "\u{e9}",
        "a\u{200b}",
        too_long.as_str(),
    ] {
        let index = usize::from(id > "HE-FILE-LENGTH");
        let refused = Err(vec![BadFact::NotRuleId { index }]);
        assert_eq!(with_rules(names(&["HE-FILE-LENGTH", id])), refused);
        let mut bad = row("rule", "bad");
        change(&mut bad.proof, "rule", &quoted(id));
        let expected = fault("proof.rule", Reason::NotRuleId);
        assert_eq!(beside_a_good_row(bad), both_moments(&[expected]), "{id:?}");
    }
    assert_eq!(
        with_rules(names(&[""])),
        Err(vec![BadFact::NotRuleId { index: 0 }])
    );
    for id in [
        "a",
        "0",
        "HE-FILE-LENGTH",
        "ai-sdk-retries",
        "a/b@c#d=e+f_g.h",
        longest.as_str(),
    ] {
        let mut good = row("rule", "good");
        change(&mut good.proof, "rule", &quoted(id));
        let reading = judge(
            &file(vec![good]).text(),
            Moment::Verify,
            &facts_of(&[], &[], &[id]),
        );
        assert_eq!(reading.verdict, Verdict::Ready, "{id:?}");
    }
}

#[test]
fn facts_name_each_bad_part_by_its_own_place_in_one_list() {
    let tree = || names(&["../x", "src", "src/a.rs"]);
    assert_eq!(
        Facts::new(tree(), tree(), names(&["\n", "a", "b c"])),
        Err(vec![
            not_plain(Tree::Base, 0),
            folder(Tree::Base, "src"),
            not_plain(Tree::Head, 0),
            folder(Tree::Head, "src"),
            BadFact::NotRuleId { index: 0 },
            BadFact::NotRuleId { index: 2 },
        ])
    );
}

#[test]
fn a_path_that_is_not_plain_makes_no_other_path_a_folder() {
    for (plain, odd) in [
        ("src", "src/.."),
        ("src", "src/."),
        ("src", "src/"),
        ("src", "src/a:b"),
        ("a/b", "a/b//c"),
        ("b.rs", "b.rs/"),
    ] {
        let found = Facts::new(names(&[plain, odd]), BTreeSet::new(), BTreeSet::new());
        assert_eq!(found, Err(vec![not_plain(Tree::Base, 1)]));
    }
    let found = Facts::new(names(&[".", "./b.rs"]), BTreeSet::new(), BTreeSet::new());
    let expected = [0, 1].map(|index| not_plain(Tree::Base, index));
    assert_eq!(found, Err(expected.to_vec()));
}

#[test]
fn a_file_with_a_fault_of_its_own_gives_no_header() {
    for plant in FILE_PLANTS {
        let reading = read(&planted_file(&[plant], &[], &[]), Moment::Verify);
        assert_eq!(reading.header, None, "{plant:?}");
    }
    for how in ["missing", "[]", "5", "repeated"] {
        let mut shape = file(vec![row("test", "good")]);
        change(&mut shape.fields, "criteria", how);
        assert_eq!(read(&shape, Moment::Verify).header, None, "{how}");
    }
}

#[test]
fn a_refused_id_skips_the_shared_id_check() {
    let twin = || row("test", "dup\0");
    let mut shape = file(vec![twin(), twin()]);
    for bad in &mut shape.rows {
        change(&mut bad.outer, "id", &quoted("dup\0"));
    }
    let refused = faulty(vec![fault("id", Reason::NotName)]);
    assert_eq!(
        read(&shape, Moment::Verify).rows,
        [refused.clone(), refused]
    );
}

#[test]
fn a_file_two_levels_down_makes_the_top_folder_a_folder() {
    let found = Facts::new(
        names(&["src", "src/a/lib.rs"]),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    assert_eq!(found, Err(vec![folder(Tree::Base, "src")]));
}

#[test]
fn a_ready_regression_keeps_each_fix_and_each_place() {
    let mut shape = row("regression", "bug");
    change(
        &mut shape.proof,
        "fixes",
        r#"["src/lib.rs", "tests/base.rs", "tests/head.rs"]"#,
    );
    change(
        &mut shape.proof,
        "same_cause",
        r#"["first", "second", "third"]"#,
    );
    let mut expected = typed("regression", "bug");
    if let Proof::Regression {
        fixes, same_cause, ..
    } = &mut expected.proof
    {
        *fixes = ["src/lib.rs", "tests/base.rs", "tests/head.rs"]
            .map(str::to_string)
            .to_vec();
        *same_cause = SameCause::Places(["first", "second", "third"].map(str::to_string).to_vec());
    }
    assert_eq!(
        only_row(shape, Moment::Verify),
        (RowResult::Ready(expected), Verdict::Ready)
    );
}

#[test]
fn a_third_id_of_one_row_is_shared_with_another_row() {
    let mut thrice = row("test", "first");
    thrice.outer.insert(1, ("id".into(), quoted("second")));
    thrice.outer.insert(2, ("id".into(), quoted("third")));
    let reading = read(&file(vec![thrice, row("rule", "third")]), Moment::Verify);
    let shared = || fault("id", Reason::SharedId { first_row: 0 });
    let repeated = || fault("id", Reason::RepeatedField);
    assert_eq!(
        reading.rows[0],
        faulty(vec![repeated(), repeated(), shared()])
    );
    assert_eq!(reading.rows[1], faulty(vec![shared()]));
}

const MARKER: &str = "Zqx7";

fn marked(form: &str) -> String {
    form.replace('M', MARKER)
}

fn shown(text: &str, moment: Moment) -> String {
    let reading = criteria::judge(text, moment, &facts());
    let rows = reading.rows();
    format!("{reading:?} {:?} {rows:?}", reading.faults())
}

#[test]
fn an_unknown_key_is_never_shown() {
    let mut shape = file(vec![row("test", "good")]);
    change(&mut shape.fields, MARKER, "unknown");
    change(&mut shape.rows[0].outer, MARKER, "unknown");
    change(&mut shape.rows[0].proof, MARKER, "unknown");
    let shown = shown(&shape.text(), Moment::Verify);
    assert!(!shown.contains(MARKER), "{shown}");
}

#[test]
fn a_fault_in_one_header_text_takes_the_whole_header_away() {
    for name in ["outcome", "scope", "undo"] {
        let mut shape = file(vec![row("test", "good")]);
        change(&mut shape.fields, name, "5");
        let shown = shown(&shape.text(), Moment::Verify);
        for text in ["The outcome.", "The scope.", "Revert the change."] {
            assert!(!shown.contains(text), "{name}: {shown}");
        }
        assert!(shown.contains("header: None"), "{name}: {shown}");
    }
}

#[test]
fn a_reading_shows_a_text_of_the_file_only_when_it_passed_a_closed_form() {
    let forms = [
        ("M", true, true),
        ("-M", true, false),
        ("M:", false, false),
        (" M", false, false),
        ("M\0", false, false),
        ("M\u{200b}", false, false),
        ("../M", false, false),
    ];
    let (mut cases, mut allowed) = (0, 0);
    for (form, is_path, is_name) in forms {
        let text = quoted(&marked(form));
        let list = format!("[{text}]");
        let object = format!("{{{text}: {text}}}");
        let mut files = Vec::new();
        for value in [&text, &list, &object] {
            for name in ["schema_version", "outcome", "scope", "undo", "criteria"] {
                let mut shape = file(vec![row("test", "good")]);
                change(&mut shape.fields, name, value);
                files.push((shape, false));
            }
            for name in ["id", "text", "proof"] {
                let mut shape = file(vec![row("test", "good"), row("test", "bad")]);
                change(&mut shape.rows[1].outer, name, value);
                files.push((shape, false));
            }
            for kind in KINDS {
                let names = proof_fields(kind).iter().map(|(name, _)| *name);
                for name in names.chain(["kind"]) {
                    let mut shape = file(vec![row(kind, "bad"), row("test", "good")]);
                    change(&mut shape.rows[0].proof, name, value);
                    let checked = match name {
                        "file" => is_path && *value == text,
                        "fixes" => is_path && *value == list,
                        "rule" => is_name && *value == text,
                        _ => false,
                    };
                    files.push((shape, checked));
                }
            }
        }
        let mut twins = file(vec![row("test", "same"), row("rule", "same")]);
        for twin in &mut twins.rows {
            change(&mut twin.outer, "id", &text);
        }
        files.push((twins, false));
        for (shape, checked) in files {
            for moment in MOMENTS {
                let shown = shown(&shape.text(), moment);
                assert_eq!(shown.contains(MARKER), checked, "{form:?} {shown}");
                cases += 1;
                allowed += usize::from(checked);
            }
        }
    }
    assert_eq!((cases, allowed), (1022, 22));
}

#[test]
fn a_text_that_is_not_json_is_named_by_its_line_and_column() {
    for (text, line, column) in [
        (r#"{"Zqx7": Zqx7}"#, 1, 10),
        ("{\n  \"outcome\": \"Zqx7\",\n}", 3, 1),
        ("", 1, 0),
    ] {
        let reading = criteria::judge(text, Moment::Verify, &facts());
        let expected = format!("NotJson {{ line: {line}, column: {column} }}");
        let shown = format!("{:?}", reading.faults());
        assert!(shown.contains(&expected), "{shown}");
        assert!(!shown.contains(MARKER), "{shown}");
    }
}

#[test]
fn a_bad_fact_shows_a_text_only_when_it_passed_a_closed_form() {
    let shown = |base: &[&str], head: &[&str], rules: &[&str]| {
        let found = Facts::new(names(base), names(head), names(rules));
        assert!(found.is_err(), "{base:?} {head:?} {rules:?}");
        format!("{:?}", found.err())
    };
    for form in ["M:", " M", "M\0", "M\u{200b}", "../M"] {
        let text = marked(form);
        let tree = ["a.rs", text.as_str()];
        for found in [
            shown(&tree, &[], &[]),
            shown(&[], &tree, &[]),
            shown(&[], &[], &tree),
        ] {
            assert!(!found.contains(MARKER), "{found}");
        }
    }
    let below = marked("M/a.rs");
    for found in [
        shown(&[MARKER, &below], &[], &[]),
        shown(&[], &[MARKER, &below], &[]),
    ] {
        assert!(found.contains(MARKER), "{found}");
    }
}

#[test]
fn a_shared_id_names_the_first_row_that_holds_it() {
    let ids = ["own", "a", "b", "a", "b", "a"];
    let rows = ids.map(|id| row("test", id));
    let reading = read(&file(rows.to_vec()), Moment::Verify);
    let shared = |first_row| faulty(vec![fault("id", Reason::SharedId { first_row })]);
    let [a, b] = [1, 2].map(shared);
    let expected = [ready("test", "own"), a.clone(), b.clone(), a.clone(), b, a];
    assert_eq!(reading.rows, expected);
}

#[test]
fn a_text_that_equals_the_id_of_another_row_is_not_shared() {
    let mut told = row("test", "told");
    change(&mut told.outer, "text", &quoted("first"));
    let shape = file(vec![row("test", "first"), told, row("rule", "first-claim")]);
    assert_eq!(read(&shape, Moment::Verify).verdict, Verdict::Ready);
}

fn check_name_field(name: &str, bad: &[&str], good: &[&str], reason: &Reason) {
    for kind in KINDS.iter().filter(|kind| name == "id" || **kind != "rule") {
        let set = |text: &str| {
            let mut shape = row(kind, "row");
            match name.strip_prefix("proof.") {
                Some(name) => change(&mut shape.proof, name, &quoted(text)),
                None => change(&mut shape.outer, name, &quoted(text)),
            }
            shape
        };
        for text in bad {
            let refused = both_moments(&[fault(name, reason.clone())]);
            assert_eq!(beside_a_good_row(set(text)), refused, "{kind} {text:?}");
        }
        for text in good {
            let (result, verdict) = only_row(set(text), Moment::Verify);
            assert_eq!(verdict, Verdict::Ready, "{kind} {text:?} {result:?}");
        }
    }
}

/// Each character that passes in a field, alone, at the start, at the end and in the middle.
fn passed_in_a_field(at: &str, reason: &Reason, row_of: fn(&str) -> String) -> [String; 4] {
    let every: Vec<char> = ('\0'..=char::MAX).collect();
    let place = Place::Field(field(at));
    let passed_in = |before: &str, after: &str| {
        let mut passed = String::new();
        for chunk in every.chunks(4096) {
            let rows = chunk
                .iter()
                .map(|c| row_of(&quoted(&format!("{before}{c}{after}"))));
            let text = format!(r#"{{"criteria":[{}]}}"#, rows.collect::<Vec<_>>().join(","));
            let reading = criteria::judge(&text, Moment::Verify, &facts());
            assert_eq!(reading.rows().len(), chunk.len());
            for (c, result) in chunk.iter().zip(reading.rows()) {
                let criteria::RowResult::Faulty { faults, .. } = result else {
                    unreachable!("the row has no text")
                };
                let mut here = faults.iter().filter(|fault| fault.place == place);
                match (here.next(), here.next()) {
                    (None, _) => passed.push(*c),
                    (Some(only), None) => assert_eq!(only.reason, *reason, "{c:?}"),
                    more => unreachable!("{c:?} {more:?}"),
                }
            }
        }
        passed
    };
    std::thread::scope(|scope| {
        [["", ""], ["", "b"], ["a", ""], ["a", "b"]]
            .map(|[before, after]| scope.spawn(move || passed_in(before, after)))
            .map(|run| run.join().unwrap_or_default())
    })
}

#[test]
fn a_test_name_outside_its_form_is_refused_in_a_row() {
    let longest = "a".repeat(512);
    let too_long = "a".repeat(513);
    let bad = [
        "\tb",
        "\u{e9} holds",
        "a\u{200b}",
        "a\nb",
        " a",
        "a ",
        "...",
        too_long.as_str(),
    ];
    let good = ["a", "a > b: \"c\"?", "-9-", longest.as_str()];
    check_name_field("proof.test", &bad, &good, &Reason::NotTestName);
}

#[test]
fn every_character_passes_or_is_refused_in_a_test_name_by_printable_ascii() {
    let words: String = PATH_CHARACTERS
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let row_of = |text: &str| format!(r#"{{"proof":{{"kind":"test","test":{text}}}}}"#);
    let passed = passed_in_a_field("proof.test", &Reason::NotTestName, row_of);
    let sorted = |text: String| text.chars().collect::<BTreeSet<_>>();
    let [alone, first, last, middle] = passed.map(sorted);
    assert_eq!(alone, sorted(words));
    assert_eq!(first, ('!'..='~').collect());
    assert_eq!(last, first);
    assert_eq!(middle, (' '..='~').collect());
}

#[test]
fn a_row_id_outside_the_name_form_is_refused() {
    let longest = "a".repeat(128);
    let too_long = "a".repeat(129);
    let bad = [
        "\tb",
        "my row",
        "a:b",
        "\u{e9}1",
        "a\u{200b}",
        "-a",
        " a",
        "a ",
        "...",
        too_long.as_str(),
    ];
    let good = ["a", "0", "a/b@c#d=e+f_g.h-", longest.as_str()];
    check_name_field("id", &bad, &good, &Reason::NotName);
}

#[test]
fn every_character_passes_or_is_refused_in_a_row_id_by_the_closed_set() {
    let row_of = |text: &str| format!(r#"{{"id":{text}}}"#);
    let passed = passed_in_a_field("id", &Reason::NotName, row_of);
    let sorted = |text: &str| text.chars().collect::<BTreeSet<_>>();
    let words = sorted(NAME_CHARACTERS.trim_end_matches("._-/+@#="));
    let [alone, first, last, middle] = passed.map(|text| sorted(&text));
    assert_eq!((alone, first), (words.clone(), words));
    assert_eq!(last, sorted(NAME_CHARACTERS));
    assert_eq!(middle, last);
}

const NO_TEXTS: [&str; 6] = ["true", "false", "null", "-1", "1.5", "1e0"];

#[test]
fn a_value_that_is_no_text_is_refused_in_each_header_text() {
    for value in NO_TEXTS {
        for name in ["outcome", "scope", "undo"] {
            let mut shape = file(vec![row("test", "good")]);
            change(&mut shape.fields, name, value);
            let reading = read(&shape, Moment::Verify);
            assert_eq!(reading.faults, [fault(name, Reason::NotText)], "{value}");
            assert_eq!(reading.rows, [ready("test", "good")]);
        }
    }
}

#[test]
fn a_value_that_is_no_text_is_refused_in_each_text_of_a_row() {
    let mut cases = 0;
    for value in NO_TEXTS {
        for name in ["id", "text"] {
            let mut bad = row("test", "bad");
            change(&mut bad.outer, name, value);
            let expected = [fault(name, Reason::NotText)];
            assert_eq!(beside_a_good_row(bad), both_moments(&expected), "{value}");
            cases += 1;
        }
        for kind in KINDS {
            let single = |name: &&str| matches!(*name, "kind" | "file" | "test" | "rule");
            let names = proof_fields(kind).iter().map(|(name, _)| *name);
            for name in names.chain(["kind"]).filter(single) {
                let mut bad = row(kind, "bad");
                change(&mut bad.proof, name, value);
                let expected = [fault(&format!("proof.{name}"), Reason::NotText)];
                let result = beside_a_good_row(bad);
                assert_eq!(result, both_moments(&expected), "{kind} {name} {value}");
                cases += 1;
            }
        }
        for name in ["fixes", "same_cause"] {
            for index in 0..3 {
                let mut items = [r#""src/lib.rs""#; 3];
                items[index] = value;
                let mut bad = row("regression", "bad");
                change(&mut bad.proof, name, &format!("[{}]", items.join(",")));
                let expected = [fault(&format!("proof.{name}[{index}]"), Reason::NotText)];
                let result = beside_a_good_row(bad);
                assert_eq!(result, both_moments(&expected), "{name} {index} {value}");
                cases += 1;
            }
        }
        let mut bad = row("regression", "bad");
        change(&mut bad.proof, "same_cause", value);
        let expected = [fault("proof.same_cause", Reason::NotTextOrList)];
        assert_eq!(beside_a_good_row(bad), both_moments(&expected), "{value}");
        cases += 1;
    }
    assert_eq!(cases, 6 * (2 + 14 + 6 + 1));
}

#[test]
fn a_row_that_is_no_object_counts_in_the_index_of_a_shared_id() {
    let text = |kind: &str, id: &str| row(kind, id).text();
    let rows = [
        ("no row", "true".to_string()),
        ("own", text("test", "own")),
        ("dup", text("test", "dup")),
        ("dup", text("rule", "dup")),
    ];
    for (order, first_row) in [
        ([0, 1, 2, 3], 2),
        ([0, 2, 1, 3], 1),
        ([1, 0, 2, 3], 2),
        ([2, 0, 3, 1], 0),
        ([1, 2, 0, 3], 1),
        ([1, 2, 3, 0], 1),
    ] {
        let mut shape = file(vec![]);
        let list = order.map(|at: usize| rows[at].1.as_str()).join(",");
        change(&mut shape.fields, "criteria", &format!("[{list}]"));
        let expected = order.map(|at| match rows[at].0 {
            "own" => ready("test", "own"),
            "dup" => faulty(vec![fault("id", Reason::SharedId { first_row })]),
            _ => faulty(vec![Fault {
                place: Place::Row,
                reason: Reason::NotObject,
            }]),
        });
        assert_eq!(read(&shape, Moment::Verify).rows, expected, "{order:?}");
    }
}

#[test]
fn each_folder_above_a_deep_file_is_a_folder() {
    let none = BTreeSet::new;
    for above in ["a", "a/b", "a/b/c", "a/b/c/d", "a/b/c/d/e"] {
        let tree = || names(&[above, "a/b/c/d/e/f.rs", "z.rs"]);
        let in_base = Facts::new(tree(), none(), none());
        assert_eq!(in_base, Err(vec![folder(Tree::Base, above)]));
        let in_head = Facts::new(none(), tree(), none());
        assert_eq!(in_head, Err(vec![folder(Tree::Head, above)]));
    }
}

#[test]
fn the_debug_text_of_a_header_and_of_a_row_is_its_type_name() {
    let shape = file(vec![row("test", "good")]);
    let reading = criteria::judge(&shape.text(), Moment::Verify, &facts());
    assert_eq!(format!("{:?}", reading.header()), "Some(Header)");
    assert_eq!(format!("{:?}", reading.rows()), "[Ready(Row)]");
}
