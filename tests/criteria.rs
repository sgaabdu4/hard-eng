use hard_eng::criteria::{
    Facts, Fault, Judged, Moment, NamedTest, Proof, Reading, Reason, Row, RowResult, SameCause,
    Verdict, judge,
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

fn facts() -> Facts {
    Facts {
        base: names(&["src/lib.rs", "tests/both.rs", "tests/base.rs"]),
        head: names(&["src/lib.rs", "tests/both.rs", "tests/head.rs"]),
        rules: names(&["HE-FILE-LENGTH"]),
    }
}

fn read(shape: &FileShape, moment: Moment) -> Reading {
    judge(&shape.text(), moment, &facts())
}

fn ready(kind: &str, id: &str) -> Judged {
    Judged {
        id: Some(id.into()),
        result: RowResult::Ready(typed(kind, id)),
    }
}

fn fault(field: &str, reason: Reason) -> Fault {
    Fault {
        field: field.into(),
        reason,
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
        assert_eq!(reading.verdict(), Verdict::Ready);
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
                [Fault { field, reason: Reason::NotJson(cause) }]
                    if field == "file" && !cause.is_empty()
            ),
            "{text}: {reading:?}"
        );
        assert_eq!(reading.rows, vec![]);
        assert_eq!(reading.verdict(), Verdict::Blocked);
    }
    let list = format!("[{whole}]");
    for text in [list.as_str(), "1", "null", r#""outcome""#] {
        let reading = judge(text, Moment::Plan, &facts());
        assert_eq!(
            reading.faults,
            vec![fault("file", Reason::NotObject)],
            "{text}"
        );
        assert_eq!(reading.rows, vec![]);
        assert_eq!(reading.verdict(), Verdict::Blocked);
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
            assert_eq!(reading.verdict(), Verdict::Blocked);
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
                assert_eq!(reading.verdict(), Verdict::Blocked);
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
    assert_eq!(reading.faults, vec![fault("status", Reason::UnknownField)]);
    assert_eq!(reading.rows, vec![ready("test", "good")]);
    assert_eq!(reading.verdict(), Verdict::Blocked);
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
            assert_eq!(reading.verdict(), Verdict::Blocked);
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
            fault("status", Reason::UnknownField),
            fault("scope", Reason::NotText),
            fault("criteria", Reason::Empty),
            fault("outcome", Reason::MissingField),
        ]
    );
}
