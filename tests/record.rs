use hard_eng::record::{Evidence, Kind, Outcome, Record, Subject, Writer};
use serde_json::{Value, json};
use std::error::Error;

fn sample() -> Record {
    Record {
        kind: Kind::CheckJob { job: "test".into() },
        writer: Writer::CiRun {
            workflow: "ci".into(),
            run_id: "1001".into(),
            attempt: 2,
        },
        subject: Subject {
            tree: "tree-1".into(),
            base: "base-1".into(),
            paths: vec!["packages/shared".into()],
        },
        inputs: "key-1".into(),
        result: Outcome::Success,
        evidence: Evidence::HostRun {
            url: "https://ci.example/run/1001".into(),
        },
    }
}

fn sample_json() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&sample().to_json()?)?)
}

fn read(value: &Value) -> Result<Record, serde_json::Error> {
    Record::from_json(&value.to_string())
}

#[test]
fn every_kind_writer_result_and_evidence_round_trips() -> Result<(), Box<dyn Error>> {
    let kinds = [
        Kind::CheckJob { job: "lint".into() },
        Kind::Review {
            target: "pr-1".into(),
        },
        Kind::Approval {
            act: "drop-column".into(),
        },
    ];
    let writers = [
        Writer::CiRun {
            workflow: "ci".into(),
            run_id: "7".into(),
            attempt: 1,
        },
        Writer::DeveloperMachine {},
        Writer::Person {
            login: "reviewer".into(),
        },
    ];
    let results = [
        Outcome::Success,
        Outcome::Failure,
        Outcome::Skipped,
        Outcome::Cancelled,
        Outcome::Neutral,
    ];
    let evidences = [
        Evidence::ToolReport {
            path: "out/report.sarif".into(),
        },
        Evidence::HostRun {
            url: "https://ci.example/run/7".into(),
        },
        Evidence::StoreHit {
            path: "out/js-test.junit.xml".into(),
            key: "0".repeat(64),
        },
    ];
    let mut count = 0;
    for kind in &kinds {
        for writer in &writers {
            for result in results {
                for evidence in &evidences {
                    let record = Record {
                        kind: kind.clone(),
                        writer: writer.clone(),
                        result,
                        evidence: evidence.clone(),
                        ..sample()
                    };
                    assert_eq!(Record::from_json(&record.to_json()?)?, record);
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 135);
    Ok(())
}

#[test]
fn the_sample_serialises_to_the_six_fields() -> Result<(), Box<dyn Error>> {
    let value = sample_json()?;
    let mut keys: Vec<&str> = value
        .as_object()
        .ok_or("not an object")?
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["evidence", "inputs", "kind", "result", "subject", "writer"]
    );
    Ok(())
}

#[test]
fn an_unknown_field_is_refused_at_every_level() -> Result<(), Box<dyn Error>> {
    for pointer in ["", "/kind", "/writer", "/subject", "/evidence"] {
        let mut value = sample_json()?;
        let target = if pointer.is_empty() {
            &mut value
        } else {
            value.pointer_mut(pointer).ok_or("no such level")?
        };
        target
            .as_object_mut()
            .ok_or("not an object")?
            .insert("extra".into(), json!(1));
        assert!(read(&value).is_err(), "extra field accepted at {pointer:?}");
    }
    Ok(())
}

#[test]
fn an_unknown_field_in_a_unit_like_writer_is_refused() -> Result<(), Box<dyn Error>> {
    let mut value = sample_json()?;
    value["writer"] = json!({"type": "developer_machine", "host": "laptop"});
    assert!(read(&value).is_err());
    value["writer"] = json!({"type": "developer_machine"});
    assert_eq!(read(&value)?.writer, Writer::DeveloperMachine {});
    Ok(())
}

#[test]
fn a_missing_field_is_refused_at_every_level() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("", "kind"),
        ("", "writer"),
        ("", "subject"),
        ("", "inputs"),
        ("", "result"),
        ("", "evidence"),
        ("/kind", "job"),
        ("/writer", "workflow"),
        ("/writer", "run_id"),
        ("/writer", "attempt"),
        ("/subject", "tree"),
        ("/subject", "base"),
        ("/subject", "paths"),
        ("/evidence", "url"),
    ];
    for (pointer, field) in cases {
        let mut value = sample_json()?;
        let target = if pointer.is_empty() {
            &mut value
        } else {
            value.pointer_mut(pointer).ok_or("no such level")?
        };
        target
            .as_object_mut()
            .ok_or("not an object")?
            .remove(field)
            .ok_or("field absent in sample")?;
        assert!(read(&value).is_err(), "missing {pointer}/{field} accepted");
    }
    Ok(())
}

#[test]
fn an_unknown_result_value_is_refused() -> Result<(), Box<dyn Error>> {
    for bad in ["passed", "SUCCESS", "", "unknown"] {
        let mut value = sample_json()?;
        value["result"] = json!(bad);
        assert!(read(&value).is_err(), "result {bad:?} accepted");
    }
    let mut value = sample_json()?;
    value["result"] = json!(7);
    assert!(read(&value).is_err());
    Ok(())
}

#[test]
fn an_unknown_kind_or_writer_type_is_refused() -> Result<(), Box<dyn Error>> {
    let mut value = sample_json()?;
    value["kind"] = json!({"type": "wish", "job": "test"});
    assert!(read(&value).is_err());
    let mut value = sample_json()?;
    value["writer"] = json!({"type": "robot"});
    assert!(read(&value).is_err());
    Ok(())
}

#[test]
fn an_attempt_that_is_not_a_whole_number_is_refused() -> Result<(), Box<dyn Error>> {
    for bad in [json!("2"), json!(-1), json!(1.5)] {
        let mut value = sample_json()?;
        value["writer"]["attempt"] = bad;
        assert!(read(&value).is_err());
    }
    Ok(())
}

#[test]
fn a_ci_writer_with_an_empty_workflow_an_empty_run_id_or_attempt_zero_is_refused()
-> Result<(), Box<dyn Error>> {
    for (field, bad) in [
        ("workflow", json!("")),
        ("run_id", json!("")),
        ("attempt", json!(0)),
    ] {
        let mut value = sample_json()?;
        value["writer"][field] = bad;
        let error = read(&value).err().map(|error| error.to_string());
        assert!(
            error.is_some_and(|text| text.contains(field)),
            "{field} accepted or not named"
        );
    }
    Ok(())
}
