use hard_eng::review::{
    Changed, Decision, Decline, Fault, Finding, Kind, Loop, Origins, Place, Reply, Round, Step,
    decide,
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
        ("[]", "invalid type: sequence, expected a JSON object"),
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
fn a_list_in_place_of_an_object_is_refused_at_each_level() {
    let place = r#"{"file":"src/a.rs","line":7}"#;
    let other = r#"{"file":"src/b.rs","line":null}"#;
    let finding = format!(r#"[{place},[{other}],"must_fix","c","t","r"]"#);
    for text in [
        "[[]]".to_string(),
        format!("[[{FINDING}]]"),
        reply_text(&finding),
        reply_text(&FINDING.replace(place, r#"["src/a.rs",7]"#)),
        reply_text(&FINDING.replace(other, r#"["src/b.rs",null]"#)),
    ] {
        let said = refusal(&text);
        assert!(
            said.contains("invalid type: sequence, expected a JSON object"),
            "{text}: {said}"
        );
    }
}

#[test]
fn a_blank_claim_trigger_or_remedy_is_refused_by_name() {
    for (field, value) in [("claim", "c"), ("trigger", "t"), ("remedy", "r")] {
        let from = format!(r#""{field}":"{value}""#);
        for blank in ["", "  ", r"\n\t"] {
            let text = FINDING.replace(&from, &format!(r#""{field}":"{blank}""#));
            assert_ne!(text, FINDING, "{field}");
            let said = refusal(&reply_text(&text));
            assert!(
                said.contains(&format!("the {field} is blank")),
                "{field} {blank:?}: {said}"
            );
        }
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

fn approach(files: &[&str]) -> Result<Step, Fault> {
    Ok(Step::ChangeApproach {
        files: files.iter().map(|file| file.to_string()).collect(),
    })
}

fn musts(files: &[&str], claim: &str) -> Round {
    let findings: Vec<Finding> = files.iter().map(|file| must(file, 3, claim)).collect();
    read(&findings)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    A,
    B,
    Both,
    Clean,
    Carried,
}

fn patterns(length: usize) -> Vec<Vec<Sign>> {
    (0..length).fold(vec![vec![]], |shorter, _| {
        shorter
            .iter()
            .flat_map(|pattern| {
                [Sign::A, Sign::B, Sign::Both, Sign::Clean, Sign::Carried].map(|sign| {
                    let mut longer = pattern.clone();
                    longer.push(sign);
                    longer
                })
            })
            .collect()
    })
}

fn expected(before: Option<Sign>, newest: Sign) -> Result<Step, Fault> {
    let repair = Ok(Step::Repair);
    let clean = Ok(Step::Clean);
    match (before, newest) {
        (None, Sign::A) => repair,
        (None, Sign::B) => repair,
        (None, Sign::Both) => repair,
        (None, Sign::Clean) => clean,
        (Some(Sign::A), Sign::A) => approach(&["a.rs"]),
        (Some(Sign::A), Sign::B) => repair,
        (Some(Sign::A), Sign::Both) => approach(&["a.rs"]),
        (Some(Sign::A), Sign::Clean) => clean,
        (Some(Sign::B), Sign::A) => repair,
        (Some(Sign::B), Sign::B) => approach(&["b.rs"]),
        (Some(Sign::B), Sign::Both) => approach(&["b.rs"]),
        (Some(Sign::B), Sign::Clean) => clean,
        (Some(Sign::Both), Sign::A) => approach(&["a.rs"]),
        (Some(Sign::Both), Sign::B) => approach(&["b.rs"]),
        (Some(Sign::Both), Sign::Both) => approach(&["a.rs", "b.rs"]),
        (Some(Sign::Both), Sign::Clean) => clean,
        (Some(Sign::Clean), Sign::A) => repair,
        (Some(Sign::Clean), Sign::B) => repair,
        (Some(Sign::Clean), Sign::Both) => repair,
        (Some(Sign::Clean), Sign::Clean) => clean,
        (Some(Sign::Carried), _) | (_, Sign::Carried) => Err(Fault::NoRound),
    }
}

#[test]
fn each_pattern_of_rounds_names_exactly_the_files_of_both_newest_rounds() {
    let mut rows = 0;
    for pattern in (1..=4).flat_map(patterns) {
        let rounds: Vec<Round> = pattern
            .iter()
            .enumerate()
            .map(|(index, sign)| {
                let claim = format!("claim {index}");
                match sign {
                    Sign::A => musts(&["a.rs"], &claim),
                    Sign::B => musts(&["b.rs"], &claim),
                    Sign::Both => musts(&["b.rs", "a.rs"], &claim),
                    Sign::Clean => read(&[]),
                    Sign::Carried => Round::Carried,
                }
            })
            .collect();
        let read_rounds: Vec<Sign> = pattern
            .iter()
            .copied()
            .filter(|sign| *sign != Sign::Carried)
            .collect();
        let wanted = match read_rounds.as_slice() {
            [] => Err(Fault::NoRound),
            [only] => expected(None, *only),
            [.., before, newest] => expected(Some(*before), *newest),
        };
        assert_eq!(step(&rounds, &[]), wanted, "{pattern:?}");
        rows += 1;
    }
    assert_eq!(rows, 5 + 25 + 125 + 625);
}

#[test]
fn a_file_is_repeated_only_by_two_read_rounds_with_nothing_between() {
    let change = touched(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs"]);
    let a = |claim| musts(&["a.rs"], claim);
    for (row, rounds, wanted) in [
        (
            "three unrelated files in each round",
            vec![
                musts(&["a.rs", "b.rs", "c.rs"], "1"),
                musts(&["d.rs", "e.rs", "f.rs"], "2"),
            ],
            Ok(Step::Repair),
        ),
        (
            "rounds 1 and 3",
            vec![a("1"), musts(&["b.rs"], "2"), a("3")],
            Ok(Step::Repair),
        ),
        (
            "a clean round between",
            vec![a("1"), read(&[]), a("3")],
            Ok(Step::Repair),
        ),
        (
            "a carried result between",
            vec![a("1"), Round::Carried, a("2")],
            approach(&["a.rs"]),
        ),
        (
            "a carried result after a clean round between",
            vec![a("1"), read(&[]), Round::Carried, a("3")],
            Ok(Step::Repair),
        ),
    ] {
        let input = Loop {
            rounds,
            change: change.clone(),
            declines: vec![],
        };
        assert_eq!(
            decide(&input).map(|decision| decision.step),
            wanted,
            "{row}"
        );
    }
}

#[test]
fn a_must_fix_of_every_origin_counts_for_the_repeated_file() {
    let mut change = touched(&["a.rs"]);
    change.insert(
        "a.rs".into(),
        Changed {
            branch: lines(&[10]),
            repair: lines(&[20]),
        },
    );
    for (line, origin) in [(20, REPAIR), (10, FIRST), (30, BASE), (0, NO_PLACE)] {
        let decision = decide(&Loop {
            rounds: vec![
                read(&[must("a.rs", 5, "1")]),
                read(&[must("a.rs", line, "2")]),
            ],
            change: change.clone(),
            declines: vec![],
        });
        assert_eq!(
            decision,
            approach(&["a.rs"]).map(|step| Decision {
                step,
                origins: origin
            }),
            "line {line}"
        );
    }
}

#[test]
fn a_file_that_left_the_change_is_not_named_and_its_open_point_still_blocks() {
    let rounds = vec![musts(&["a.rs", "b.rs"], "1"), musts(&["a.rs", "b.rs"], "2")];
    for (files, wanted) in [
        (&["a.rs", "b.rs"][..], approach(&["a.rs", "b.rs"])),
        (&["b.rs"][..], approach(&["b.rs"])),
        (&["c.rs"][..], Ok(Step::Repair)),
        (&[][..], Ok(Step::Repair)),
    ] {
        let decision = decide(&Loop {
            rounds: rounds.clone(),
            change: touched(files),
            declines: vec![],
        });
        assert_eq!(decision.map(|decision| decision.step), wanted, "{files:?}");
    }
}

#[test]
fn a_must_fix_counts_for_the_repeated_file_in_every_file_that_it_lists() {
    let both = |claim| finding(Kind::MustFix, place("b.rs", 3), &[place("a.rs", 0)], claim);
    let only = must("a.rs", 3, "a");
    for rounds in [
        [read(&[both("1")]), read(std::slice::from_ref(&only))],
        [read(&[only]), read(&[both("2")])],
    ] {
        assert_eq!(step(&rounds, &[]), approach(&["a.rs"]));
    }
}

#[test]
fn only_an_open_must_fix_makes_a_file_repeated() {
    let first = must("a.rs", 3, "1");
    let second = must("a.rs", 3, "2");
    let other = must("b.rs", 3, "2");
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "w");
    let rounds = [
        read(std::slice::from_ref(&first)),
        read(&[second, other.clone()]),
    ];
    assert_eq!(step(&rounds, &[]), approach(&["a.rs"]));
    for claim in ["1", "2"] {
        let settled = [decline("a.rs", 3, claim, "why")];
        assert_eq!(step(&rounds, &settled), Ok(Step::Repair), "{claim}");
    }
    let worth_last = [
        read(std::slice::from_ref(&first)),
        read(&[worth.clone(), other.clone()]),
    ];
    assert_eq!(step(&worth_last, &[]), Ok(Step::Repair));
    let worth_first = [read(&[worth, other]), read(&[first])];
    assert_eq!(step(&worth_first, &[]), Ok(Step::Repair));
}

#[test]
fn no_count_of_rounds_ends_the_loop_with_an_open_must_fix() {
    let mut one_file = vec![];
    let mut turns = vec![];
    for round in 1..=100 {
        let claim = format!("claim {round}");
        one_file.push(musts(&["a.rs"], &claim));
        turns.push(musts(
            &[if round % 2 == 0 { "a.rs" } else { "b.rs" }],
            &claim,
        ));
        let wanted = if round == 1 {
            Ok(Step::Repair)
        } else {
            approach(&["a.rs"])
        };
        assert_eq!(step(&one_file, &[]), wanted, "round {round}");
        assert_eq!(step(&turns, &[]), Ok(Step::Repair), "round {round}");
    }
    one_file.push(read(&[]));
    assert_eq!(step(&one_file, &[]), Ok(Step::Clean));
}
