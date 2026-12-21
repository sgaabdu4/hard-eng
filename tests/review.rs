use hard_eng::review::{
    Changed, Decline, Fault, Finding, Kind, Loop, Origins, Place, Reply, Round, Step, decide,
};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

const FINDING: &str = r#"{"place":{"file":"src/a.rs","line":7},"other_places":[{"file":"src/b.rs","line":null}],"kind":"must_fix","claim":"c","trigger":"t","remedy":"r"}"#;

fn place(file: &str, line: u32) -> Place {
    Place {
        file: file.into(),
        line: NonZeroU32::new(line),
    }
}

fn finding(kind: Kind, first: Place, others: &[Place], claim: &str) -> Finding {
    Finding {
        place: first,
        other_places: others.to_vec(),
        kind,
        claim: claim.into(),
        trigger: "t".into(),
        remedy: "r".into(),
    }
}

fn must(file: &str, line: u32, claim: &str) -> Finding {
    finding(Kind::MustFix, place(file, line), &[], claim)
}

fn read(findings: &[Finding]) -> Round {
    Round::Read(Reply {
        findings: findings.to_vec(),
    })
}

fn decline(file: &str, line: u32, claim: &str, reason: &str) -> Decline {
    Decline {
        place: place(file, line),
        claim: claim.into(),
        reason: reason.into(),
    }
}

fn touched(files: &[&str]) -> BTreeMap<String, Changed> {
    files
        .iter()
        .map(|file| (file.to_string(), Changed::default()))
        .collect()
}

fn step(rounds: &[Round], declines: &[Decline]) -> Result<Step, Fault> {
    decide(&Loop {
        rounds: rounds.to_vec(),
        change: touched(&["a.rs", "b.rs"]),
        declines: declines.to_vec(),
    })
    .map(|decision| decision.step)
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
        findings: vec![finding(
            Kind::MustFix,
            place("src/a.rs", 7),
            &[place("src/b.rs", 0)],
            "c",
        )],
    };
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
        vec![finding(Kind::WorthFixing, place("src/a.rs", 0), &[], "c")]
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

#[test]
fn the_newest_round_with_no_open_must_fix_is_clean() {
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "c");
    for newest in [vec![], vec![worth.clone()], vec![worth.clone(), worth]] {
        let first = read(&newest);
        assert_eq!(step(std::slice::from_ref(&first), &[]), Ok(Step::Clean));
        let later = [read(&[must("a.rs", 3, "c")]), first];
        assert_eq!(step(&later, &[]), Ok(Step::Clean));
    }
}

#[test]
fn an_open_must_fix_in_the_newest_round_is_a_repair_wherever_it_is() {
    for newest in [
        must("a.rs", 3, "c"),
        must("a.rs", 0, "c"),
        must("not-in-the-change.rs", 3, "c"),
        must("not-in-the-change.rs", 0, "c"),
    ] {
        let round = read(&[newest]);
        assert_eq!(
            step(std::slice::from_ref(&round), &[]),
            Ok(Step::Repair),
            "{round:?}"
        );
        assert_eq!(
            step(&[read(&[]), round.clone()], &[]),
            Ok(Step::Repair),
            "{round:?}"
        );
    }
}

#[test]
fn a_loop_that_no_reviewer_read_is_refused_and_not_clean() {
    assert_eq!(step(&[], &[]), Err(Fault::NoRound));
    assert_eq!(step(&[Round::Carried], &[]), Err(Fault::NoRound));
    assert_eq!(
        step(&[Round::Carried, Round::Carried], &[]),
        Err(Fault::NoRound)
    );
}

#[test]
fn a_carried_result_keeps_the_answer_of_the_round_before_it() {
    let open = read(&[must("a.rs", 3, "c")]);
    assert_eq!(step(&[open, Round::Carried], &[]), Ok(Step::Repair));
    assert_eq!(step(&[read(&[]), Round::Carried], &[]), Ok(Step::Clean));
}

#[test]
fn a_decline_settles_only_the_point_that_it_names_and_only_with_a_reason() {
    let point = must("a.rs", 3, "c");
    let two_places = finding(Kind::MustFix, place("a.rs", 3), &[place("b.rs", 9)], "c");
    let clean = Ok(Step::Clean);
    let open = Ok(Step::Repair);
    for (row, newest, declined, expected) in [
        (
            "same point",
            vec![point.clone()],
            decline("a.rs", 3, "c", "why"),
            &clean,
        ),
        (
            "first place",
            vec![two_places.clone()],
            decline("a.rs", 3, "c", "why"),
            &clean,
        ),
        (
            "other place",
            vec![two_places],
            decline("b.rs", 9, "c", "why"),
            &open,
        ),
        (
            "no line",
            vec![must("a.rs", 0, "c")],
            decline("a.rs", 0, "c", "why"),
            &clean,
        ),
        (
            "no line for a line",
            vec![point.clone()],
            decline("a.rs", 0, "c", "why"),
            &open,
        ),
        (
            "other line",
            vec![point.clone()],
            decline("a.rs", 4, "c", "why"),
            &open,
        ),
        (
            "other file",
            vec![point.clone()],
            decline("b.rs", 3, "c", "why"),
            &open,
        ),
        (
            "other claim",
            vec![point.clone()],
            decline("a.rs", 3, "d", "why"),
            &open,
        ),
        (
            "no reason",
            vec![point.clone()],
            decline("a.rs", 3, "c", ""),
            &open,
        ),
        (
            "blank reason",
            vec![point.clone()],
            decline("a.rs", 3, "c", " \n"),
            &open,
        ),
        (
            "one of two at one place",
            vec![point, must("a.rs", 3, "d")],
            decline("a.rs", 3, "c", "why"),
            &open,
        ),
    ] {
        assert_eq!(&step(&[read(&newest)], &[declined]), expected, "{row}");
    }
}

#[test]
fn a_declined_point_stays_settled_in_every_later_round() {
    let settled = [decline("a.rs", 3, "c", "why")];
    let round = read(&[must("a.rs", 3, "c")]);
    for count in 1..=8 {
        assert_eq!(step(&vec![round.clone(); count], &settled), Ok(Step::Clean));
    }
}

fn lines(numbers: &[u32]) -> BTreeSet<NonZeroU32> {
    numbers
        .iter()
        .filter_map(|line| NonZeroU32::new(*line))
        .collect()
}

fn origins(rounds: &[Round], repair: &[u32], declines: &[Decline]) -> Result<Origins, Fault> {
    let mut change = touched(&["a.rs", "b.rs"]);
    change.insert(
        "a.rs".into(),
        Changed {
            branch: lines(&[10, 11, 12]),
            repair: lines(repair),
        },
    );
    decide(&Loop {
        rounds: rounds.to_vec(),
        change,
        declines: declines.to_vec(),
    })
    .map(|decision| decision.origins)
}

const NONE: Origins = Origins {
    repair: 0,
    first_change: 0,
    base: 0,
    no_place: 0,
};
const REPAIR: Origins = Origins { repair: 1, ..NONE };
const FIRST: Origins = Origins {
    first_change: 1,
    ..NONE
};
const BASE: Origins = Origins { base: 1, ..NONE };
const NO_PLACE: Origins = Origins {
    no_place: 1,
    ..NONE
};

#[test]
fn each_must_fix_gets_its_origin_from_the_line_the_round_and_nothing_else() {
    let positions = [
        ("branch and repair", 12, FIRST, REPAIR),
        ("repair only", 20, BASE, REPAIR),
        ("branch only", 10, FIRST, FIRST),
        ("neither", 30, BASE, BASE),
        ("no line", 0, NO_PLACE, NO_PLACE),
    ];
    let refused = Err(Fault::RepairInFirstRound);
    let mut rows = 0;
    for (position, line, in_first, in_later) in positions {
        for (kind, first, later) in [
            (Kind::MustFix, in_first, in_later),
            (Kind::WorthFixing, NONE, NONE),
        ] {
            let round = read(&[finding(kind, place("a.rs", line), &[], "c")]);
            let one = [round.clone()];
            let two = [read(&[]), round];
            for (rounds, repair, expected) in [
                (&one[..], &[][..], Ok(first)),
                (&one[..], &[12, 20][..], refused),
                (&two[..], &[12, 20][..], Ok(later)),
            ] {
                rows += 1;
                assert_eq!(
                    origins(rounds, repair, &[]),
                    expected,
                    "{position}, {kind:?}, {} rounds, repair lines {repair:?}",
                    rounds.len()
                );
            }
        }
    }
    assert_eq!(rows, 30);
}

#[test]
fn a_carried_result_does_not_make_the_first_round_a_later_one() {
    let first = read(&[must("a.rs", 12, "c")]);
    for rounds in [[Round::Carried, first.clone()], [first, Round::Carried]] {
        assert_eq!(origins(&rounds, &[12], &[]), Err(Fault::RepairInFirstRound));
        assert_eq!(origins(&rounds, &[], &[]), Ok(FIRST));
    }
}

#[test]
fn the_origins_count_each_must_fix_of_the_newest_round_once_at_its_first_place() {
    let several = finding(
        Kind::MustFix,
        place("a.rs", 10),
        &[place("a.rs", 12), place("a.rs", 30), place("b.rs", 0)],
        "c",
    );
    let newest = [
        several,
        must("a.rs", 12, "c"),
        must("a.rs", 20, "c"),
        must("a.rs", 30, "c"),
        must("b.rs", 10, "c"),
        must("not-in-the-change.rs", 10, "c"),
        must("a.rs", 0, "c"),
    ];
    let rounds = [read(&[must("a.rs", 11, "older")]), read(&newest)];
    let expected = Origins {
        repair: 2,
        first_change: 1,
        base: 3,
        no_place: 1,
    };
    assert_eq!(origins(&rounds, &[12, 20], &[]), Ok(expected));
    let settled = [decline("a.rs", 12, "c", "why")];
    assert_eq!(origins(&rounds, &[12, 20], &settled), Ok(expected));
}
