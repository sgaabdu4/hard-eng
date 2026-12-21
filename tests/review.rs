use hard_eng::review::{Finding, Kind, Place, Reply};
use std::num::NonZeroU32;

const FINDING: &str = r#"{"place":{"file":"src/a.rs","line":7},"other_places":[{"file":"src/b.rs","line":null}],"kind":"must_fix","claim":"c","trigger":"t","remedy":"r"}"#;

fn place(file: &str, line: u32) -> Place {
    Place {
        file: file.into(),
        line: NonZeroU32::new(line),
    }
}

fn finding(kind: Kind, places: &[Place], claim: &str) -> Vec<Finding> {
    places
        .split_first()
        .map(|(first, others)| Finding {
            place: first.clone(),
            other_places: others.to_vec(),
            kind,
            claim: claim.into(),
            trigger: "t".into(),
            remedy: "r".into(),
        })
        .into_iter()
        .collect()
}

fn reply_text(findings: &str) -> String {
    format!(r#"{{"findings":[{findings}]}}"#)
}

fn refusal(text: &str) -> String {
    match Reply::from_json(text) {
        Ok(reply) => format!("read as {reply:?}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_reply_reads_back_as_it_was_written() -> Result<(), serde_json::Error> {
    let reply = Reply {
        findings: finding(
            Kind::MustFix,
            &[place("src/a.rs", 7), place("src/b.rs", 0)],
            "c",
        ),
    };
    assert_eq!(reply.findings.len(), 1);
    assert_eq!(reply.to_json()?, reply_text(FINDING));
    assert_eq!(Reply::from_json(&reply.to_json()?)?, reply);
    let empty = Reply { findings: vec![] };
    assert_eq!(Reply::from_json(&reply_text(""))?, empty);
    Ok(())
}

#[test]
fn a_reply_may_leave_out_the_line_and_the_other_places() -> Result<(), serde_json::Error> {
    let short = FINDING
        .replace(r#","line":7"#, "")
        .replace(r#""other_places":[{"file":"src/b.rs","line":null}],"#, "")
        .replace("must_fix", "worth_fixing");
    assert_eq!(
        Reply::from_json(&reply_text(&short))?.findings,
        finding(Kind::WorthFixing, &[place("src/a.rs", 0)], "c")
    );
    Ok(())
}

#[test]
fn a_reply_with_a_form_fault_is_refused_with_the_name_of_the_fault() {
    let planted = [
        (
            r#""kind":"must_fix""#,
            r#""kind":"maybe""#,
            "unknown variant `maybe`",
        ),
        (
            r#""claim":"c""#,
            r#""claim":"c","score":1"#,
            "unknown field `score`",
        ),
        (r#""line":7"#, r#""row":7"#, "unknown field `row`"),
        (r#""trigger":"t","#, "", "missing field `trigger`"),
        (r#""kind":"must_fix","#, "", "missing field `kind`"),
        (r#""file":"src/a.rs","#, "", "missing field `file`"),
        (r#""line":7"#, r#""line":0"#, "nonzero"),
        (r#""line":7"#, r#""line":-1"#, "integer `-1`"),
        ("src/a.rs", "", "the file name is empty"),
        ("src/b.rs", "", "the file name is empty"),
        ("src/a.rs", "./src/a.rs", "not a plain path"),
        ("src/a.rs", "src/../a.rs", "not a plain path"),
        ("src/a.rs", "src//a.rs", "not a plain path"),
        ("src/a.rs", "/src/a.rs", "not a plain path"),
        ("src/b.rs", "src/", "not a plain path"),
    ];
    for (from, to, fault) in planted {
        let text = FINDING.replacen(from, to, 1);
        assert_ne!(text, FINDING, "{from}");
        let said = refusal(&reply_text(&text));
        assert!(said.contains(fault), "{to}: {said}");
    }
}

#[test]
fn a_text_that_is_not_one_whole_reply_is_never_an_empty_list() {
    for (text, fault) in [
        ("", "EOF"),
        ("{}", "missing field `findings`"),
        ("null", "invalid type: null"),
        ("[]", "invalid length 0"),
        (r#"{"findings":null}"#, "invalid type: null"),
        (r#"{"findings":[]} and more"#, "trailing characters"),
        (
            r#"{"findings":[],"verdict":"clean"}"#,
            "unknown field `verdict`",
        ),
        (
            r#"{"findings":[],"findings":[]}"#,
            "duplicate field `findings`",
        ),
    ] {
        let said = refusal(text);
        assert!(said.contains(fault), "{text}: {said}");
    }
}
