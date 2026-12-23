use hard_eng::review::{
    Changed, Decision, Decline, Entry, Fault, FileState, Finding, History, Kind, Loop, Origins,
    Place, Point, Reply, Step, decide,
};
use hard_eng::tools::sha256_hex;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::num::NonZeroU32;

const FINDING: &str = r#"{"point":null,"place":{"file":"src/a.rs","line":7},"other_places":[{"file":"src/b.rs","line":null}],"kind":"must_fix","claim":"c","trigger":"t","remedy":"r"}"#;

type Spot = (String, u32);

#[derive(Debug, Clone)]
struct Draft {
    point: u32,
    kind: Kind,
    place: Spot,
    other_places: Vec<Spot>,
    claim: String,
}

#[derive(Debug, Clone)]
enum Event {
    Read(Vec<Draft>),
    Carried,
    Declined(u32, String),
}

impl Draft {
    fn build(&self) -> Result<Finding, Fault> {
        let built = |(file, line): &Spot| Place::new(file.clone(), NonZeroU32::new(*line));
        Finding::new(
            NonZeroU32::new(self.point),
            built(&self.place)?,
            self.other_places
                .iter()
                .map(built)
                .collect::<Result<_, _>>()?,
            self.kind,
            self.claim.clone(),
            "t".into(),
            "r".into(),
        )
    }
}

impl Event {
    fn build(&self) -> Result<Entry, Fault> {
        Ok(match self {
            Event::Read(drafts) => {
                let findings: Result<_, _> = drafts.iter().map(Draft::build).collect();
                Entry::Read(Reply::new(findings?))
            }
            Event::Carried => Entry::Carried,
            Event::Declined(point, reason) => {
                Entry::Declined(Decline::new(number(*point), reason.clone())?)
            }
        })
    }
}

fn place(file: &str, line: u32) -> Spot {
    (file.into(), line)
}

fn finding(kind: Kind, place: Spot, others: &[Spot], claim: &str) -> Draft {
    Draft {
        point: 0,
        kind,
        place,
        other_places: others.to_vec(),
        claim: claim.into(),
    }
}

fn must(file: &str, line: u32, claim: &str) -> Draft {
    finding(Kind::MustFix, place(file, line), &[], claim)
}

fn read(findings: &[Draft]) -> Event {
    Event::Read(findings.to_vec())
}

fn number(point: u32) -> NonZeroU32 {
    NonZeroU32::MIN.saturating_add(point.saturating_sub(1))
}

fn named(point: u32, finding: Draft) -> Draft {
    Draft { point, ..finding }
}

fn decline(point: u32, reason: &str) -> Event {
    Event::Declined(point, reason.into())
}

fn touched(files: &[&str]) -> BTreeMap<String, FileState> {
    files
        .iter()
        .map(|file| (file.to_string(), FileState::Changed(Changed::default())))
        .collect()
}

fn recorded(events: &[Event]) -> Result<History, Fault> {
    let mut history = History::default();
    for event in events {
        history.add(event.build()?)?;
    }
    Ok(history)
}

fn decided(events: &[Event], files: BTreeMap<String, FileState>) -> Result<Decision, Fault> {
    decide(&Loop {
        history: recorded(events)?,
        files,
    })
}

fn judge(history: &[Event]) -> Result<Decision, Fault> {
    decided(history, touched(&["a.rs", "b.rs"]))
}

fn step(history: &[Event]) -> Result<Step, Fault> {
    judge(history).map(|decision| decision.step)
}

fn reply_text(findings: &str) -> String {
    format!(r#"{{"findings":[{findings}]}}"#)
}

fn said<T: std::fmt::Debug, E: std::fmt::Display>(read: Result<T, E>) -> String {
    match read {
        Ok(value) => format!("read as {value:?}"),
        Err(error) => error.to_string(),
    }
}

#[derive(Debug, Deserialize)]
struct Stored<T> {
    #[serde(rename = "value")]
    _value: T,
}

fn stored<T: DeserializeOwned + std::fmt::Debug>(value: &str) -> String {
    said(serde_json::from_str::<Stored<T>>(&format!(
        r#"{{"value":{value}}}"#
    )))
}

#[test]
fn a_reply_reads_back_as_it_was_written() -> Result<(), Box<dyn Error>> {
    let first = place("src/a.rs", 7);
    let others = [place("src/b.rs", 0)];
    let reply = Reply::new(vec![finding(Kind::MustFix, first, &others, "c").build()?]);
    assert_eq!(reply.to_json()?, reply_text(FINDING));
    assert_eq!(Reply::from_json(&reply.to_json()?)?, reply);
    let empty = Reply::new(vec![]);
    assert_eq!(Reply::from_json(&reply_text(""))?, empty);
    Ok(())
}

#[test]
fn a_reader_gets_each_part_of_a_reply_and_a_decline() -> Result<(), Box<dyn Error>> {
    let text = FINDING
        .replace(r#""point":null"#, r#""point":4"#)
        .replace(r#""trigger":"t""#, r#""trigger":"when""#)
        .replace(r#""remedy":"r""#, r#""remedy":"how""#);
    let reply = Reply::from_json(&reply_text(&text))?;
    let parts: Vec<_> = reply
        .findings()
        .iter()
        .map(|finding| {
            let others = finding.other_places().iter();
            (
                finding.point().map(NonZeroU32::get),
                (
                    finding.place().file(),
                    finding.place().line().map(NonZeroU32::get),
                ),
                others
                    .map(|place| (place.file(), place.line()))
                    .collect::<Vec<_>>(),
                finding.kind(),
                [finding.claim(), finding.trigger(), finding.remedy()],
            )
        })
        .collect();
    assert_eq!(
        parts,
        [(
            Some(4),
            ("src/a.rs", Some(7)),
            vec![("src/b.rs", None)],
            Kind::MustFix,
            ["c", "when", "how"]
        )]
    );
    let decline: Decline = serde_json::from_str(r#"{"point":4,"reason":"why"}"#)?;
    assert_eq!((decline.point().get(), decline.reason()), (4, "why"));
    assert_eq!(
        Decline::from_json(r#"{"point":4,"reason":"why"}"#)?,
        decline
    );
    assert_eq!(
        serde_json::to_string(&decline)?,
        r#"{"point":4,"reason":"why"}"#
    );
    Ok(())
}

#[test]
fn a_reply_may_leave_out_the_point_the_line_and_the_other_places() -> Result<(), Box<dyn Error>> {
    let short = FINDING
        .replace(r#""point":null,"#, "")
        .replace(r#","line":7"#, "")
        .replace(r#""other_places":[{"file":"src/b.rs","line":null}],"#, "")
        .replace("must_fix", "worth_fixing");
    let wanted = finding(Kind::WorthFixing, place("src/a.rs", 0), &[], "c");
    assert_eq!(
        Reply::from_json(&reply_text(&short))?.findings(),
        [wanted.build()?]
    );
    Ok(())
}

/// Each row is one change of a good reply.
fn form_faults() -> Vec<String> {
    [
        (r#""kind":"must_fix""#, r#""kind":"maybe""#),
        (r#""claim":"c""#, r#""claim":"c","score":1"#),
        (r#""claim":"c""#, r#""claim":"c","claim":"d""#),
        (r#""line":7"#, r#""row":7"#),
        (r#""claim":"c","#, ""),
        (r#""trigger":"t","#, ""),
        (r#","remedy":"r""#, ""),
        (r#""kind":"must_fix","#, ""),
        (r#""file":"src/a.rs","#, ""),
        (r#""line":7"#, r#""line":0"#),
        (r#""line":7"#, r#""line":-1"#),
        (r#""point":null"#, r#""point":0"#),
        (r#""point":null"#, r#""point":"1""#),
    ]
    .iter()
    .map(|(from, to)| {
        let text = FINDING.replacen(from, to, 1);
        assert_ne!(text, FINDING, "{from}");
        reply_text(&text)
    })
    .collect()
}

const MORE: &str = r#"{"findings":[]} and more"#;

fn whole_text_faults() -> Vec<String> {
    [
        "",
        "{}",
        "null",
        "[]",
        r#"{"findings":null}"#,
        MORE,
        r#"{"findings":[],"verdict":"clean"}"#,
        r#"{"findings":[],"findings":[]}"#,
    ]
    .map(String::from)
    .to_vec()
}

const SHAPE_FAULT: &str = "the input does not have the expected JSON shape";
const PLACE: &str = r#"{"file":"src/a.rs","line":7}"#;
const PLACE_LIST: &str = r#"["src/a.rs",7]"#;
const OTHER: &str = r#"{"file":"src/b.rs","line":null}"#;

fn finding_list() -> String {
    format!(r#"[null,{PLACE},[{OTHER}],"must_fix","c","t","r"]"#)
}

fn list_faults() -> Vec<String> {
    vec![
        "[[]]".to_string(),
        format!("[[{FINDING}]]"),
        reply_text(&finding_list()),
        reply_text(&FINDING.replace(PLACE, PLACE_LIST)),
        reply_text(&FINDING.replace(OTHER, r#"["src/b.rs",null]"#)),
    ]
}

const TEXTS: [(&str, &str, bool); 28] = [
    ("nothing", "", false),
    ("spaces", "  ", false),
    ("a line feed and a tab", "\n\t", false),
    ("a null", "\0", false),
    ("a bell", "\u{7}", false),
    ("an escape", "\u{1b}", false),
    ("a delete", "\u{7f}", false),
    ("a space of no width", "\u{200b}", false),
    ("a byte order mark", "\u{feff}", false),
    ("only punctuation", "-- ...", false),
    ("a word with a null in it", "wo\0rd", false),
    ("a word and a carriage return", "word\r", false),
    ("a carriage return in a word", "wo\rrd", false),
    ("a line feed, then a carriage return", "word\n\r", false),
    ("two carriage returns and a line feed", "word\r\r\n", false),
    ("only a Windows line end", "\r\n", false),
    ("a word with a late control character", "wo\u{85}rd", false),
    ("a Hangul filler", "\u{3164}", false),
    ("a halfwidth Hangul filler", "\u{ffa0}", false),
    ("a Hangul first consonant filler", "\u{115f}", false),
    ("a Hangul vowel filler", "\u{1160}", false),
    ("a blank Braille pattern", "\u{2800}", false),
    ("one non-Latin letter", "\u{436}", false),
    ("a word in another script", "\u{7406}\u{7531}", false),
    ("one digit", "7", true),
    ("a Windows line end last", "word\r\n", true),
    ("Windows lines", "It stops.\r\n\r\nCheck it first.", true),
    (
        "a line feed, a tab, a non-Latin letter and a digit",
        "one:\n\t\u{65e5} 7",
        true,
    ),
];

const PATHS: [(&str, &str, bool); 44] = [
    ("nothing", "", false),
    ("spaces", "   ", false),
    ("a tab", "\t", false),
    ("a line feed", "\n", false),
    ("a null", "\0", false),
    ("an escape as a part", "src/\u{1b}/a.rs", false),
    ("a tab in a name", "src/a\tb.rs", false),
    ("a late control character", "src/a\u{85}b.rs", false),
    ("a backslash", "src\\a.rs", false),
    ("a backslash after two dots", "..\\a.rs", false),
    ("a space before", " src/a.rs", false),
    ("a space after", "src/a.rs ", false),
    ("a dot part first", "./src/a.rs", false),
    ("a dot part", "src/./a.rs", false),
    ("a two dot part", "src/../a.rs", false),
    ("only two dots", "..", false),
    ("an empty part", "src//a.rs", false),
    ("an empty first part", "/src/a.rs", false),
    ("an empty last part", "src/", false),
    ("two slashes only", "//", false),
    ("only one dot", ".", false),
    ("a two dot part last", "src/..", false),
    ("a space after a part", "src /a.rs", false),
    ("a space before a part", "src/ a.rs", false),
    ("a part of spaces", "src/   /a.rs", false),
    ("a space of no width", "\u{200b}", false),
    ("a byte order mark first", "\u{feff}src/a.rs", false),
    ("a space of no width last", "src/a.rs\u{200b}", false),
    ("a Hangul filler", "\u{3164}", false),
    ("a halfwidth Hangul filler", "\u{ffa0}", false),
    ("a blank Braille pattern", "\u{2800}", false),
    ("a line separator", "src/a\u{2028}b.rs", false),
    ("a paragraph separator", "src/a\u{2029}b.rs", false),
    ("a space that does not break first", "\u{a0}src/a.rs", false),
    ("a wide space last", "src/a.rs\u{3000}", false),
    ("a drive letter", "C:/src/a.rs", false),
    ("a drive letter and no slash", "C:src/a.rs", false),
    ("a non-Latin letter and a digit", "\u{65e5}/7.rs", false),
    ("a plain path", "src/a.rs", true),
    ("one letter", "a", true),
    ("a name with a dot first", ".github/a.yml", true),
    ("a name with three dots", "src/...a", true),
    ("a space in a name", "src/a b.rs", true),
    (
        "a route with marks",
        "app/(shop)/[...id]/@side/$x.tsx",
        true,
    ),
];

fn text_fault(field: &str) -> String {
    format!(
        "the {field} needs an ASCII letter or digit, and no control character but a tab or a line end"
    )
}

const PATH_FAULT: &str = "a file name is not a plain ASCII path from the repository root";

/// Each row: the name, the reply, and the fault that the rule names, or none for a good value.
fn value_rows() -> Vec<(String, String, Option<String>)> {
    let mut rows = vec![];
    for (name, value, good) in TEXTS {
        for (field, old) in [("claim", "c"), ("trigger", "t"), ("remedy", "r")] {
            let from = format!(r#""{field}":"{old}""#);
            let to = format!(r#""{field}":{}"#, serde_json::json!(value));
            rows.push((
                format!("{field}: {name}"),
                reply_text(&FINDING.replace(&from, &to)),
                (!good).then(|| text_fault(field)),
            ));
        }
    }
    for (name, value, good) in PATHS {
        for old in ["src/a.rs", "src/b.rs"] {
            let from = format!(r#""file":"{old}""#);
            let to = format!(r#""file":{}"#, serde_json::json!(value));
            rows.push((
                format!("{old}: {name}"),
                reply_text(&FINDING.replace(&from, &to)),
                (!good).then(|| PATH_FAULT.to_string()),
            ));
        }
    }
    rows
}

#[test]
fn a_reply_with_a_form_fault_is_refused_by_the_one_shape_fault() {
    for text in [form_faults(), whole_text_faults(), list_faults()].concat() {
        assert_eq!(Reply::from_json(&text), Err(Fault::BadShape), "{text}");
    }
}

#[test]
fn a_shape_fault_is_told_before_a_bad_value_that_comes_earlier() {
    let bad_path = FINDING.replacen("src/a.rs", "./a.rs", 1);
    let read = |finding: &str| Reply::from_json(&reply_text(finding));
    assert_eq!(read(&bad_path), Err(Fault::BadPath));
    let both = bad_path.replace(r#""trigger":"t","#, "");
    assert_eq!(read(&both), Err(Fault::BadShape));
}

#[test]
fn each_text_and_each_path_of_a_reply_follows_its_rule() {
    let rows = value_rows();
    assert_eq!(rows.len(), 28 * 3 + 44 * 2);
    let mut wrong = vec![];
    for (name, text, fault) in rows {
        let said = said(Reply::from_json(&text));
        let wanted = fault.unwrap_or_else(|| "read as Reply".into());
        if !said.contains(&wanted) {
            wrong.push(format!("{name}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_reply_reads_the_same_through_each_door() {
    let faults = [form_faults(), whole_text_faults(), list_faults()].concat();
    let mut rows = 0;
    for text in faults
        .into_iter()
        .chain(value_rows().into_iter().map(|(_, text, _)| text))
    {
        let first = if text == MORE {
            "trailing characters at line 1 column 17".into()
        } else {
            said(Reply::from_json(&text))
        };
        assert_eq!(said(serde_json::from_str::<Reply>(&text)), first, "{text}");
        assert_eq!(
            said(serde_json::from_slice::<Reply>(text.as_bytes())),
            first,
            "{text}"
        );
        rows += 1;
    }
    assert_eq!(rows, 13 + 8 + 5 + 172);
}

#[test]
fn each_text_follows_its_rule_when_a_program_builds_the_value() {
    for (name, value, good) in TEXTS {
        let built = |claim: &str, trigger: &str, remedy: &str| {
            Finding::new(
                None,
                Place::new("a.rs".into(), None)?,
                vec![],
                Kind::MustFix,
                claim.into(),
                trigger.into(),
                remedy.into(),
            )
            .map(|_| ())
        };
        let json = format!(r#"{{"point":1,"reason":{}}}"#, serde_json::json!(value));
        for (field, result) in [
            ("claim", built(value, "t", "r")),
            ("trigger", built("c", value, "r")),
            ("remedy", built("c", "t", value)),
            ("reason", Decline::new(number(1), value.into()).map(|_| ())),
            ("reason", Decline::from_json(&json).map(|_| ())),
        ] {
            let wanted = if good {
                Ok(())
            } else {
                Err(Fault::BadText(field))
            };
            assert_eq!(result, wanted, "{field}: {name}");
        }
        for said in [
            said(serde_json::from_str::<Decline>(&json)),
            stored::<Decline>(&json),
        ] {
            let wanted = if good {
                "read as ".into()
            } else {
                text_fault("reason")
            };
            assert!(said.contains(&wanted), "{name}: {said}");
        }
    }
}

#[test]
fn a_decline_settles_an_open_must_fix_only_with_a_readable_reason() {
    let mut wrong = vec![];
    for (name, reason, good) in TEXTS {
        let history = [read(&[must("a.rs", 3, "c")]), decline(1, reason)];
        let wanted = if good {
            Ok(Step::Clean)
        } else {
            Err(Fault::BadText("reason"))
        };
        let result = step(&history);
        if result != wanted {
            wrong.push(format!("{name}: {result:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_history_gives_each_decline_with_the_newest_words_of_its_point() -> Result<(), Fault> {
    let history = recorded(&[
        read(&[must("src/a.rs", 1, "a"), must("src/b.rs", 1, "old")]),
        read(&[named(2, must("src/b.rs", 2, "new"))]),
        decline(2, "not reachable"),
        read(&[must("src/c.rs", 1, "c")]),
    ])?;
    let told: Vec<_> = history
        .declines()
        .into_iter()
        .map(|(finding, decline)| (decline.point().get(), finding.claim(), decline.reason()))
        .collect();
    assert_eq!(told, [(2, "new", "not reachable")]);
    assert!(recorded(&[read(&[])])?.declines().is_empty());
    Ok(())
}

#[test]
fn a_good_text_is_kept_as_it_was_given() -> Result<(), Box<dyn Error>> {
    for (name, text, _) in TEXTS.iter().filter(|(_, _, good)| *good) {
        let json = serde_json::json!(text);
        let decline = Decline::new(number(1), text.to_string())?;
        assert_eq!(decline.reason(), *text, "{name}");
        let read: Decline = serde_json::from_str(&format!(r#"{{"point":1,"reason":{json}}}"#))?;
        assert_eq!(read, decline, "{name}");
        let reply = FINDING
            .replace(r#""claim":"c""#, &format!(r#""claim":{json}"#))
            .replace(r#""trigger":"t""#, &format!(r#""trigger":{json}"#))
            .replace(r#""remedy":"r""#, &format!(r#""remedy":{json}"#));
        let finding: Finding = serde_json::from_str(&reply)?;
        let kept = [finding.claim(), finding.trigger(), finding.remedy()];
        assert_eq!(kept, [*text; 3], "{name}");
    }
    Ok(())
}

const PATH_SET: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 ._-+@~#=,()[]{}!$&'";

#[test]
fn a_file_name_holds_only_the_characters_of_the_closed_set() {
    let bad = |name: String| matches!(Place::new(name, None), Err(Fault::BadPath));
    let mut good = 0;
    for c in '\0'..=char::MAX {
        if PATH_SET.contains(c) {
            good += 1;
            assert!(!bad(format!("src/a{c}b.rs")), "{c:?} is in the set");
        } else {
            let names = [
                format!("{c}"),
                format!("{c}a.rs"),
                format!("a.rs{c}"),
                format!("a{c} b.rs"),
            ];
            assert!(names.map(bad) == [true; 4], "{c:?} is not in the set");
        }
    }
    assert_eq!(good, 82);
}

#[test]
fn each_path_follows_its_rule_in_a_place_and_in_the_files_of_the_change() {
    for (name, path, good) in PATHS {
        let wanted = || {
            if good { Ok(()) } else { Err(Fault::BadPath) }
        };
        let built = Place::new(path.into(), None).map(|_| ());
        assert_eq!(built, wanted(), "{name}");
        for state in [FileState::Changed(Changed::default()), FileState::Left] {
            let files = BTreeMap::from([("a.rs".into(), state.clone()), (path.into(), state)]);
            let decision = decided(&[read(&[]), read(&[])], files).map(|_| ());
            assert_eq!(decision, wanted(), "{name}");
        }
    }
}

#[test]
fn a_bad_file_name_is_told_after_a_missing_round_and_before_a_later_state() {
    let repair = Changed {
        branch: lines(&[1]),
        repair: lines(&[1]),
    };
    let files = BTreeMap::from([("./a.rs".into(), FileState::Changed(repair))]);
    let bad = Err(Fault::BadPath);
    assert_eq!(decided(&[], files.clone()), Err(Fault::NoRound));
    assert_eq!(decided(&[read(&[])], files), bad);
    let around = touched(&["a.rs", "b//b.rs", "c.rs"]);
    assert_eq!(decided(&[read(&[])], around), bad);
}

#[test]
fn no_file_of_the_first_round_has_repair_lines_or_left_the_change() {
    let changed = || FileState::Changed(Changed::default());
    let repaired = || {
        FileState::Changed(Changed {
            branch: lines(&[1]),
            repair: lines(&[1]),
        })
    };
    let refused = Err(Fault::LaterStateInFirstRound);
    let clean = Ok(Step::Clean);
    for (row, first, last, in_first) in [
        ("both changed", changed(), changed(), clean.clone()),
        (
            "repair lines in the first file",
            repaired(),
            changed(),
            refused.clone(),
        ),
        (
            "repair lines in the last file",
            changed(),
            repaired(),
            refused.clone(),
        ),
        (
            "the first file left",
            FileState::Left,
            changed(),
            refused.clone(),
        ),
        ("the last file left", changed(), FileState::Left, refused),
    ] {
        let files = BTreeMap::from([("a.rs".into(), first), ("b.rs".into(), last)]);
        let step = |events: &[Event]| decided(events, files.clone()).map(|decision| decision.step);
        assert_eq!(step(&[read(&[])]), in_first, "{row}");
        assert_eq!(
            step(&[read(&[]), Event::Carried]),
            in_first,
            "{row}, carried"
        );
        assert_eq!(step(&[read(&[]), read(&[])]), clean, "{row}, second round");
    }
}

/// The next fault in the list; a new fault does not compile here before it has its own row.
fn sentence_and_next(fault: &Fault) -> (&'static str, Option<Fault>) {
    let point = number(4_071);
    match fault {
        Fault::BadText(_) => (
            "the claim needs an ASCII letter or digit, and no control character but a tab or a line end",
            Some(Fault::BadPath),
        ),
        Fault::BadPath => (PATH_FAULT, Some(Fault::BadShape)),
        Fault::BadShape => (SHAPE_FAULT, Some(Fault::NoRound)),
        Fault::NoRound => ("no review round is recorded", Some(Fault::CarriedAfterOpen)),
        Fault::CarriedAfterOpen => (
            "a carried result follows a round with an open must-fix point",
            Some(Fault::LaterStateInFirstRound),
        ),
        Fault::LaterStateInFirstRound => (
            "the first round has repair lines or a file that left the change",
            Some(Fault::UnknownPoint(point)),
        ),
        Fault::UnknownPoint(_) => (
            "a finding names a point that does not exist",
            Some(Fault::DeclinedPoint(point)),
        ),
        Fault::DeclinedPoint(_) => (
            "the named point is already declined",
            Some(Fault::ClosedPoint(point)),
        ),
        Fault::ClosedPoint(_) => (
            "the named point is already closed",
            Some(Fault::PointNamedTwice(point)),
        ),
        Fault::PointNamedTwice(_) => (
            "two findings of one reply name the same point",
            Some(Fault::DeclineOfUnknownPoint(point)),
        ),
        Fault::DeclineOfUnknownPoint(_) => (
            "a decline names a point that does not exist",
            Some(Fault::HistoryDamaged),
        ),
        Fault::HistoryDamaged => (DAMAGED, None),
    }
}

#[test]
fn each_fault_prints_one_plain_sentence_that_repeats_no_input() {
    let mut next = Some(Fault::BadText("claim"));
    let mut rows = 0;
    while let Some(fault) = next {
        let (sentence, after) = sentence_and_next(&fault);
        let printed = fault.to_string();
        assert_eq!(printed, sentence, "{fault:?}");
        assert!(!printed.contains("4071"));
        next = after;
        rows += 1;
    }
    assert_eq!(rows, 12);
}

#[test]
fn a_later_state_of_the_middle_file_is_refused_in_the_first_round() {
    let repaired = FileState::Changed(Changed {
        branch: lines(&[1]),
        repair: lines(&[1]),
    });
    for middle in [repaired, FileState::Left] {
        let mut files = touched(&["a.rs", "c.rs"]);
        files.insert("b.rs".into(), middle);
        let refused = Err(Fault::LaterStateInFirstRound);
        assert_eq!(decided(&[read(&[])], files), refused);
    }
}

#[test]
fn a_decline_with_a_form_fault_is_refused() {
    for text in [
        r#"[1,"why"]"#,
        r#"{"point":0,"reason":"why"}"#,
        r#"{"reason":"why"}"#,
        r#"{"point":1}"#,
        r#"{"point":1,"reason":"why","claim":"c"}"#,
    ] {
        assert_eq!(Decline::from_json(text), Err(Fault::BadShape), "{text}");
        for said in heard_by_serde::<Decline>(text) {
            assert!(said.starts_with(SHAPE_FAULT), "{text}: {said}");
        }
    }
}

#[test]
fn a_list_in_place_of_an_object_is_refused_at_each_door() {
    let list = finding_list();
    let mut wrong = vec![];
    for (row, said) in [
        ("a reply", said(serde_json::from_str::<Reply>("[[]]"))),
        ("a finding", said(serde_json::from_str::<Finding>(&list))),
        ("a place", said(serde_json::from_str::<Place>(PLACE_LIST))),
        ("a stored reply", stored::<Reply>("[[]]")),
        ("a stored finding", stored::<Finding>(&list)),
        ("a stored place", stored::<Place>(PLACE_LIST)),
        (
            "a stored list of findings",
            stored::<Vec<Finding>>(&format!("[{list}]")),
        ),
    ] {
        if !said.contains(SHAPE_FAULT) {
            wrong.push(format!("{row}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    let good = [
        stored::<Reply>(&reply_text(FINDING)),
        stored::<Finding>(FINDING),
        stored::<Place>(PLACE),
    ];
    for said in good {
        assert!(said.starts_with("read as Stored"), "{said}");
    }
}

#[test]
fn the_newest_round_with_no_open_must_fix_is_clean() {
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "c");
    for newest in [vec![], vec![worth.clone()], vec![worth.clone(), worth]] {
        let first = read(&newest);
        assert_eq!(step(std::slice::from_ref(&first)), Ok(Step::Clean));
        let later = [read(&[must("a.rs", 3, "c")]), first];
        assert_eq!(step(&later), Ok(Step::Clean));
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
            step(std::slice::from_ref(&round)),
            Ok(Step::Repair),
            "{round:?}"
        );
        assert_eq!(
            step(&[read(&[]), round.clone()]),
            Ok(Step::Repair),
            "{round:?}"
        );
    }
}

#[test]
fn a_loop_that_no_reviewer_read_is_refused_and_not_clean() {
    assert_eq!(step(&[]), Err(Fault::NoRound));
    assert_eq!(step(&[Event::Carried]), Err(Fault::NoRound));
    assert_eq!(step(&[Event::Carried, Event::Carried]), Err(Fault::NoRound));
}

#[test]
fn a_carried_result_is_valid_only_directly_after_a_clean_result() {
    let open = || read(&[must("a.rs", 3, "c")]);
    let outside = || read(&[must("not-in-the-change.rs", 0, "c")]);
    let clean = || read(&[]);
    let worth = || read(&[finding(Kind::WorthFixing, place("a.rs", 3), &[], "w")]);
    let settled = || decline(1, "why");
    let carried = || Event::Carried;
    for (row, history, wanted) in [
        ("clean", vec![clean(), carried()], Ok(Step::Clean)),
        (
            "clean, two times",
            vec![clean(), carried(), carried()],
            Ok(Step::Clean),
        ),
        ("worth fixing", vec![worth(), carried()], Ok(Step::Clean)),
        (
            "declined",
            vec![open(), settled(), carried()],
            Ok(Step::Clean),
        ),
        (
            "a new round after it",
            vec![clean(), carried(), open()],
            Ok(Step::Repair),
        ),
        (
            "open",
            vec![open(), carried()],
            Err(Fault::CarriedAfterOpen),
        ),
        (
            "open outside the change",
            vec![outside(), carried()],
            Err(Fault::CarriedAfterOpen),
        ),
        (
            "declined too late",
            vec![open(), carried(), settled()],
            Err(Fault::CarriedAfterOpen),
        ),
        (
            "a clean round after it",
            vec![open(), carried(), clean()],
            Err(Fault::CarriedAfterOpen),
        ),
        ("first", vec![carried(), clean()], Err(Fault::NoRound)),
        (
            "first, then open",
            vec![carried(), open()],
            Err(Fault::NoRound),
        ),
    ] {
        assert_eq!(step(&history), wanted, "{row}");
    }
}

fn lines(numbers: &[u32]) -> BTreeSet<NonZeroU32> {
    numbers
        .iter()
        .filter_map(|line| NonZeroU32::new(*line))
        .collect()
}

fn origins(history: &[Event], repair: &[u32]) -> Result<Origins, Fault> {
    let mut files = touched(&["a.rs", "b.rs"]);
    files.insert(
        "a.rs".into(),
        FileState::Changed(Changed {
            branch: lines(&[10, 11, 12]),
            repair: lines(repair),
        }),
    );
    decided(history, files).map(|decision| decision.origins)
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
    let refused = Err(Fault::LaterStateInFirstRound);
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
                (&one[..], &[12, 20][..], refused.clone()),
                (&two[..], &[12, 20][..], Ok(later)),
            ] {
                rows += 1;
                assert_eq!(
                    origins(rounds, repair),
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
    let open = read(&[must("a.rs", 12, "c")]);
    let one = [read(&[]), Event::Carried];
    assert_eq!(origins(&one, &[12]), Err(Fault::LaterStateInFirstRound));
    assert_eq!(origins(&one, &[]), Ok(NONE));
    let two = [read(&[]), Event::Carried, open];
    assert_eq!(origins(&two, &[12]), Ok(REPAIR));
}

fn approach(files: &[&str]) -> Result<Step, Fault> {
    Ok(Step::ChangeApproach {
        files: files.iter().map(|file| file.to_string()).collect(),
    })
}

fn musts(files: &[&str], claim: &str) -> Event {
    let findings: Vec<Draft> = files.iter().map(|file| must(file, 3, claim)).collect();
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

fn events_of(pattern: &[Sign]) -> Vec<Event> {
    pattern
        .iter()
        .enumerate()
        .map(|(index, sign)| {
            let claim = format!("claim {index}");
            match sign {
                Sign::A => musts(&["a.rs"], &claim),
                Sign::B => musts(&["b.rs"], &claim),
                Sign::Both => musts(&["b.rs", "a.rs"], &claim),
                Sign::Clean => read(&[]),
                Sign::Carried => Event::Carried,
            }
        })
        .collect()
}

#[test]
fn each_pattern_of_rounds_names_exactly_the_files_of_both_newest_rounds() {
    let (mut rows, mut valid, mut carried_first, mut carried_after_open) = (0, 0, 0, 0);
    for pattern in (1..=4).flat_map(patterns) {
        let rounds = events_of(&pattern);
        let after_open = pattern.iter().enumerate().any(|(index, sign)| {
            let before = pattern.iter().take(index).copied();
            *sign == Sign::Carried
                && matches!(
                    before.rev().find(|sign| *sign != Sign::Carried),
                    Some(Sign::A | Sign::B | Sign::Both)
                )
        });
        let read_rounds: Vec<Sign> = pattern
            .iter()
            .copied()
            .filter(|sign| *sign != Sign::Carried)
            .collect();
        let wanted = match read_rounds.as_slice() {
            _ if pattern.first() == Some(&Sign::Carried) => Err(Fault::NoRound),
            _ if after_open => Err(Fault::CarriedAfterOpen),
            [] => Err(Fault::NoRound),
            [only] => expected(None, *only),
            [.., before, newest] => expected(Some(*before), *newest),
        };
        match &wanted {
            Ok(_) => valid += 1,
            Err(Fault::NoRound) => carried_first += 1,
            Err(_) => carried_after_open += 1,
        }
        assert_eq!(step(&rounds), wanted, "{pattern:?}");
        rows += 1;
    }
    assert_eq!((valid, carried_first, carried_after_open), (408, 156, 216));
    assert_eq!(rows, 5 + 25 + 125 + 625);
}

#[test]
fn a_file_is_repeated_only_by_two_read_rounds_with_nothing_between() {
    let files = touched(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs"]);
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
            "a carried result after the first of two rounds",
            vec![a("1"), Event::Carried, a("2")],
            Err(Fault::CarriedAfterOpen),
        ),
        (
            "a carried result after a clean round between",
            vec![a("1"), read(&[]), Event::Carried, a("3")],
            Ok(Step::Repair),
        ),
    ] {
        assert_eq!(
            decided(&rounds, files.clone()).map(|decision| decision.step),
            wanted,
            "{row}"
        );
    }
}

#[test]
fn a_must_fix_of_every_origin_counts_for_the_repeated_file() {
    let mut files = touched(&["a.rs"]);
    files.insert(
        "a.rs".into(),
        FileState::Changed(Changed {
            branch: lines(&[10]),
            repair: lines(&[20]),
        }),
    );
    for (line, origin) in [(20, REPAIR), (10, FIRST), (30, BASE), (0, NO_PLACE)] {
        let rounds = [
            read(&[must("a.rs", 5, "1")]),
            read(&[must("a.rs", line, "2")]),
        ];
        let decision = decided(&rounds, files.clone());
        assert_eq!(
            decision.map(|decision| (Ok(decision.step), decision.origins)),
            Ok((approach(&["a.rs"]), origin)),
            "line {line}"
        );
    }
}

#[test]
fn only_a_file_that_was_in_the_change_and_is_not_in_it_now_is_dropped() {
    let changed = || Some(FileState::Changed(Changed::default()));
    let mut rows = 0;
    for (earlier, now, state, when_repeated) in [
        ("in", "in", changed(), approach(&["a.rs"])),
        ("in", "not in", Some(FileState::Left), Ok(Step::Repair)),
        ("not in", "in", changed(), approach(&["a.rs"])),
        ("not in", "not in", None, approach(&["a.rs"])),
    ] {
        for (first, wanted) in [("a.rs", when_repeated), ("b.rs", Ok(Step::Repair))] {
            let files = state.iter().map(|state| ("a.rs".into(), state.clone()));
            let rounds = [musts(&[first], "1"), musts(&["a.rs"], "2")];
            let decision = decided(&rounds, files.collect());
            assert_eq!(
                decision.map(|decision| (Ok(decision.step), decision.origins)),
                Ok((wanted, BASE)),
                "{earlier} the change, {now} the change now, first round in {first}"
            );
            rows += 1;
        }
    }
    assert_eq!(rows, 8);
}

#[test]
fn a_file_that_left_the_change_keeps_the_other_repeated_file_and_blocks_clean() {
    let history = vec![musts(&["a.rs", "b.rs"], "1"), musts(&["a.rs", "b.rs"], "2")];
    for (left, wanted) in [
        (&["a.rs"][..], approach(&["b.rs"])),
        (&["a.rs", "b.rs"][..], Ok(Step::Repair)),
        (&["c.rs"][..], approach(&["a.rs", "b.rs"])),
    ] {
        let files = left
            .iter()
            .map(|file| (file.to_string(), FileState::Left))
            .collect();
        let decision = decided(&history, files);
        assert_eq!(decision.map(|decision| decision.step), wanted, "{left:?}");
    }
}

#[test]
fn a_must_fix_counts_for_the_repeated_file_in_every_file_that_it_lists() {
    let both = |claim| finding(Kind::MustFix, place("b.rs", 3), &[place("a.rs", 0)], claim);
    let only = must("a.rs", 3, "a");
    let others = [place("c.rs", 1), place("d.rs", 1), place("a.rs", 0)];
    let last = || finding(Kind::MustFix, place("b.rs", 3), &others, "3");
    let around = [place("c.rs", 1), place("a.rs", 0), place("d.rs", 1)];
    let middle = || finding(Kind::MustFix, place("b.rs", 3), &around, "4");
    for rounds in [
        [read(&[both("1")]), read(std::slice::from_ref(&only))],
        [read(std::slice::from_ref(&only)), read(&[both("2")])],
        [read(&[last()]), read(std::slice::from_ref(&only))],
        [read(std::slice::from_ref(&only)), read(&[last()])],
        [read(&[middle()]), read(std::slice::from_ref(&only))],
        [read(&[only]), read(&[middle()])],
    ] {
        assert_eq!(step(&rounds), approach(&["a.rs"]));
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
        finding(Kind::MustFix, place("a.rs", 0), &[place("a.rs", 12)], "c"),
    ];
    let mut history = vec![read(&[must("a.rs", 11, "older")]), read(&newest)];
    let expected = Origins {
        repair: 2,
        first_change: 1,
        base: 3,
        no_place: 1,
    };
    assert_eq!(origins(&history, &[12, 20]), Ok(expected));
    history.push(decline(3, "why"));
    assert_eq!(origins(&history, &[12, 20]), Ok(expected));
    for point in [2, 4, 5, 6, 7, 8] {
        history.push(decline(point, "why"));
    }
    assert_eq!(step(&history), Ok(Step::Clean));
    assert_eq!(origins(&history, &[12, 20]), Ok(expected));
}

fn numbers(history: &[Event]) -> Result<Vec<u32>, Fault> {
    judge(history).map(|decision| {
        decision
            .points
            .iter()
            .map(|point| point.number.get())
            .collect()
    })
}

#[test]
fn each_new_point_gets_the_next_number_in_reply_order_and_keeps_it() {
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "w");
    let new = |claim| must("a.rs", 3, claim);
    let mut history = vec![read(&[new("1"), worth, new("3")])];
    assert_eq!(numbers(&history), Ok(vec![1, 2, 3]));
    let other_words = named(2, must("b.rs", 9, "the same point in other words"));
    history.push(read(&[new("4"), other_words, new("5")]));
    assert_eq!(numbers(&history), Ok(vec![4, 2, 5]));
    history.push(read(&[named(5, new("5")), new("6"), named(4, new("4"))]));
    assert_eq!(numbers(&history), Ok(vec![5, 6, 4]));
    history.push(read(&[]));
    assert_eq!(numbers(&history), Ok(vec![]));
    history.push(read(&[new("7")]));
    assert_eq!(numbers(&history), Ok(vec![7]));
}

#[test]
fn the_decision_shows_each_point_of_the_newest_round_and_whether_it_is_open() {
    let first = must("a.rs", 3, "same words");
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "w");
    let mut history = vec![read(&[first.clone(), first.clone(), worth.clone()])];
    for (point, open, wanted) in [
        (None, [true, true, true], Step::Repair),
        (Some(2), [true, false, true], Step::Repair),
        (Some(3), [true, false, false], Step::Repair),
        (Some(1), [false, false, false], Step::Clean),
    ] {
        history.extend(point.map(|point| decline(point, "why")));
        assert_eq!(
            judge(&history).map(|decision| {
                let points = decision.points.iter();
                let shown = points.map(|point| {
                    let finding = &point.finding;
                    (
                        point.number.get(),
                        finding.kind(),
                        finding.claim().into(),
                        point.open,
                    )
                });
                (
                    shown.collect::<Vec<(u32, Kind, String, bool)>>(),
                    decision.step,
                )
            }),
            Ok((
                vec![
                    (1, Kind::MustFix, "same words".into(), open[0]),
                    (2, Kind::MustFix, "same words".into(), open[1]),
                    (3, Kind::WorthFixing, "w".into(), open[2]),
                ],
                wanted
            )),
            "declined {point:?}"
        );
    }
}

#[test]
fn a_point_holds_its_whole_finding_as_the_reviewer_gave_it() -> Result<(), Box<dyn Error>> {
    let text = FINDING
        .replace(r#""trigger":"t""#, r#""trigger":"when""#)
        .replace(r#""remedy":"r""#, r#""remedy":"how""#);
    let reply = Reply::from_json(&reply_text(&format!("{text},{FINDING}")))?;
    let given = reply.findings().to_vec();
    let mut history = History::default();
    history.add(Entry::Read(reply))?;
    let files = BTreeMap::new();
    let points = decide(&Loop { history, files })?.points;
    let shown: Vec<Finding> = points.into_iter().map(|point| point.finding).collect();
    assert_eq!(shown, given);
    Ok(())
}

#[test]
fn a_must_fix_with_no_line_has_no_place_in_every_state_of_its_file() {
    let rounds = [read(&[]), read(&[must("a.rs", 0, "c")])];
    for state in [
        Some(FileState::Changed(Changed::default())),
        Some(FileState::Left),
        None,
    ] {
        let files = state.iter().map(|state| ("a.rs".into(), state.clone()));
        let decision = decided(&rounds, files.collect());
        let origins = decision.map(|decision| decision.origins);
        assert_eq!(origins, Ok(NO_PLACE), "{state:?}");
    }
}

#[test]
fn a_new_point_never_gets_the_number_of_a_higher_point_that_closed() {
    let new = |claim| must("a.rs", 3, claim);
    let mut rounds = vec![
        read(&[new("1"), new("2"), new("3")]),
        read(&[named(1, new("1"))]),
        read(&[named(1, new("1")), new("4")]),
    ];
    let points = judge(&rounds).map(|decision| decision.points);
    let numbers = points.map(|points| {
        let numbers = points.iter().map(|point| point.number.get());
        numbers.collect::<Vec<_>>()
    });
    assert_eq!(numbers, Ok(vec![1, 4]));
    for closed in [2, 3] {
        rounds[2] = read(&[named(closed, new("again"))]);
        assert_eq!(judge(&rounds), Err(Fault::ClosedPoint(number(closed))));
    }
}

#[test]
fn a_finding_that_names_a_point_that_is_not_open_is_refused() {
    let new = || must("a.rs", 3, "c");
    let held = |point| named(point, new());
    let one = || read(&[new()]);
    let settled = || decline(1, "why");
    for (row, history, fault) in [
        (
            "first round",
            vec![read(&[held(1)])],
            Fault::UnknownPoint(number(1)),
        ),
        (
            "never given",
            vec![one(), read(&[held(2)])],
            Fault::UnknownPoint(number(2)),
        ),
        (
            "given in the same reply",
            vec![one(), read(&[new(), held(2)])],
            Fault::UnknownPoint(number(2)),
        ),
        (
            "given in the first reply",
            vec![read(&[new(), held(1)])],
            Fault::UnknownPoint(number(1)),
        ),
        (
            "declined",
            vec![one(), settled(), read(&[held(1)])],
            Fault::DeclinedPoint(number(1)),
        ),
        (
            "declined two rounds before",
            vec![one(), settled(), one(), read(&[held(1)])],
            Fault::DeclinedPoint(number(1)),
        ),
        (
            "closed by a clean round",
            vec![one(), read(&[]), read(&[held(1)])],
            Fault::ClosedPoint(number(1)),
        ),
        (
            "closed by a round with another point",
            vec![one(), one(), read(&[held(1)])],
            Fault::ClosedPoint(number(1)),
        ),
        (
            "named two times",
            vec![one(), read(&[held(1), new(), held(1)])],
            Fault::PointNamedTwice(number(1)),
        ),
    ] {
        assert_eq!(judge(&history), Err(fault.clone()), "{row}");
        let later = [history, vec![read(&[])]].concat();
        assert_eq!(judge(&later), Err(fault), "{row}, then a clean round");
    }
}

#[test]
fn a_decline_needs_a_point_that_exists() {
    let one = || read(&[must("a.rs", 3, "c")]);
    let unknown = |point| Fault::DeclineOfUnknownPoint(number(point));
    for (row, history, fault) in [
        ("no round", vec![decline(1, "why")], unknown(1)),
        (
            "before its round",
            vec![decline(1, "why"), one()],
            unknown(1),
        ),
        ("never given", vec![one(), decline(2, "why")], unknown(2)),
        (
            "the first fault of the history is the answer",
            vec![one(), decline(2, "why"), decline(3, "why")],
            unknown(2),
        ),
    ] {
        assert_eq!(judge(&history), Err(fault), "{row}");
    }
}

#[test]
fn a_declined_point_stays_settled_and_a_new_point_at_its_place_is_open() {
    let same = || must("a.rs", 3, "c");
    let mut history = vec![read(&[same()]), read(&[named(1, same())])];
    history.push(decline(1, "why"));
    assert_eq!(
        step(&history),
        Ok(Step::Clean),
        "declined after it was named again"
    );
    for _ in 0..8 {
        history.push(read(&[]));
        assert_eq!(step(&history), Ok(Step::Clean));
    }
    history.push(read(&[same()]));
    assert_eq!(numbers(&history), Ok(vec![2]));
    assert_eq!(step(&history), Ok(Step::Repair));
}

#[test]
fn only_an_open_point_can_be_declined() {
    let a = || must("a.rs", 3, "c");
    let worth = || finding(Kind::WorthFixing, place("a.rs", 3), &[], "w");
    let why = |point| decline(point, "why");
    let clean = Ok(Step::Clean);
    for (row, history, wanted) in [
        ("open must fix", vec![read(&[a()]), why(1)], clean.clone()),
        (
            "open worth fixing",
            vec![read(&[worth()]), why(1)],
            clean.clone(),
        ),
        (
            "open and named again",
            vec![read(&[a()]), read(&[named(1, a())]), why(1)],
            clean,
        ),
        (
            "unknown",
            vec![read(&[a()]), why(2)],
            Err(Fault::DeclineOfUnknownPoint(number(2))),
        ),
        (
            "already declined",
            vec![read(&[a()]), why(1), why(1)],
            Err(Fault::DeclinedPoint(number(1))),
        ),
        (
            "declined, then closed",
            vec![read(&[a()]), why(1), read(&[]), why(1)],
            Err(Fault::DeclinedPoint(number(1))),
        ),
        (
            "closed by a clean round",
            vec![read(&[a()]), read(&[]), why(1)],
            Err(Fault::ClosedPoint(number(1))),
        ),
        (
            "closed by a new point in the same file",
            vec![read(&[a()]), read(&[a()]), why(1)],
            Err(Fault::ClosedPoint(number(1))),
        ),
    ] {
        assert_eq!(step(&history), wanted, "{row}");
    }
}

#[test]
fn a_point_that_is_named_again_is_read_as_the_newest_round_tells_it() {
    let worth = finding(Kind::WorthFixing, place("a.rs", 3), &[], "c");
    let must_a = must("a.rs", 3, "c");
    for (row, first, again, wanted) in [
        (
            "same point",
            must_a.clone(),
            must_a.clone(),
            approach(&["a.rs"]),
        ),
        (
            "other file",
            must_a.clone(),
            must("b.rs", 3, "c"),
            Ok(Step::Repair),
        ),
        (
            "now worth fixing",
            must_a.clone(),
            worth.clone(),
            Ok(Step::Clean),
        ),
        ("now must fix", worth, must_a, Ok(Step::Repair)),
    ] {
        let history = [read(&[first]), read(&[named(1, again)])];
        assert_eq!(step(&history), wanted, "{row}");
        assert_eq!(numbers(&history), Ok(vec![1]), "{row}");
    }
}

#[test]
fn only_a_must_fix_that_is_not_declined_makes_a_file_repeated() {
    let a = || must("a.rs", 3, "c");
    let b = || must("b.rs", 3, "c");
    let worth = || finding(Kind::WorthFixing, place("a.rs", 3), &[], "w");
    let why = |point| decline(point, "why");
    for (row, history, wanted) in [
        (
            "open in both",
            vec![read(&[a()]), read(&[a(), b()])],
            approach(&["a.rs"]),
        ),
        (
            "first declined before the next round",
            vec![read(&[a()]), why(1), read(&[a(), b()])],
            Ok(Step::Repair),
        ),
        (
            "declined after both rounds held it",
            vec![read(&[a()]), read(&[named(1, a()), b()]), why(1)],
            Ok(Step::Repair),
        ),
        (
            "second declined",
            vec![read(&[a()]), read(&[a(), b()]), why(2)],
            Ok(Step::Repair),
        ),
        (
            "worth fixing in the second",
            vec![read(&[a()]), read(&[worth(), b()])],
            Ok(Step::Repair),
        ),
        (
            "worth fixing in the first",
            vec![read(&[worth(), b()]), read(&[a()])],
            Ok(Step::Repair),
        ),
    ] {
        assert_eq!(step(&history), wanted, "{row}");
    }
}

#[test]
fn no_count_of_rounds_ends_the_loop_with_an_open_must_fix() {
    let a = || must("a.rs", 3, "c");
    let mut new_points = vec![];
    let mut one_point = vec![];
    let mut turns = vec![];
    for round in 1..=100 {
        new_points.push(read(&[a()]));
        one_point.push(read(&[if round == 1 { a() } else { named(1, a()) }]));
        turns.push(musts(&[if round % 2 == 0 { "a.rs" } else { "b.rs" }], "c"));
        let wanted = if round == 1 {
            Ok(Step::Repair)
        } else {
            approach(&["a.rs"])
        };
        assert_eq!(step(&new_points), wanted, "round {round}");
        assert_eq!(step(&one_point), wanted, "round {round}");
        assert_eq!(step(&turns), Ok(Step::Repair), "round {round}");
    }
    one_point.push(read(&[]));
    assert_eq!(step(&one_point), Ok(Step::Clean));
}

#[test]
fn a_refused_entry_changes_nothing_in_the_history() -> Result<(), Box<dyn Error>> {
    let a = || must("a.rs", 3, "c");
    let mut empty = History::default();
    for refused in [
        Event::Carried,
        decline(1, "why"),
        read(&[a(), named(1, a())]),
    ] {
        assert!(empty.add(refused.build()?).is_err(), "{refused:?}");
        assert_eq!(empty, History::default(), "{refused:?}");
    }
    let mut history = recorded(&[read(&[a()])])?;
    let before = history.clone();
    for refused in [
        Event::Carried,
        decline(2, "why"),
        read(&[a(), a(), named(99, a())]),
        read(&[a(), named(1, a()), named(1, a())]),
    ] {
        assert!(history.add(refused.build()?).is_err(), "{refused:?}");
        assert_eq!(history, before, "{refused:?}");
    }
    history.add(read(&[a()]).build()?)?;
    let files = BTreeMap::new();
    let decision = decide(&Loop { history, files })?;
    let given: Vec<u32> = decision.points.iter().map(|p| p.number.get()).collect();
    assert_eq!(given, [2]);
    Ok(())
}

fn long_history() -> Vec<Event> {
    let worth = finding(
        Kind::WorthFixing,
        place("a.rs", 0),
        &[place("b.rs", 4)],
        "w",
    );
    vec![
        read(&[must("a.rs", 3, "1"), worth, must("b.rs", 5, "3")]),
        decline(1, "not real:\n\t\u{65e5}"),
        decline(3, "the owner chose it"),
        Event::Carried,
        read(&[named(2, must("a.rs", 9, "2 again")), must("b.rs", 6, "4")]),
        read(&[]),
        read(&[must("c.rs", 1, "5")]),
        decline(5, "not real"),
    ]
}

#[test]
fn a_stored_history_reads_back_equal_with_the_same_decision() -> Result<(), Box<dyn Error>> {
    let mut stored_forms = 0;
    let long = long_history();
    let starts = (0..=long.len()).filter_map(|length| long.get(..length));
    let signs = (1..=3)
        .flat_map(patterns)
        .map(|pattern| events_of(&pattern));
    for events in starts.map(<[Event]>::to_vec).chain(signs) {
        let Ok(history) = recorded(&events) else {
            continue;
        };
        let read: History = serde_json::from_str(&serde_json::to_string(&history)?)?;
        assert_eq!(read, history, "{events:?}");
        let files = touched(&["a.rs", "b.rs"]);
        assert_eq!(
            decide(&Loop {
                history: read,
                files: files.clone()
            }),
            decide(&Loop { history, files }),
            "{events:?}"
        );
        stored_forms += 1;
    }
    assert_eq!(stored_forms, 9 + 4 + 17 + 73);
    Ok(())
}

#[test]
fn the_stored_form_holds_the_number_of_each_finding() -> Result<(), Box<dyn Error>> {
    let form = serde_json::to_value(recorded(&long_history())?)?;
    let numbers: Vec<Vec<Option<u64>>> = form["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["findings"].as_array())
        .map(|round| round.iter().map(|held| held["number"].as_u64()).collect())
        .collect();
    assert_eq!(
        numbers,
        [
            vec![Some(1), Some(2), Some(3)],
            vec![Some(2), Some(4)],
            vec![],
            vec![Some(5)]
        ]
    );
    Ok(())
}

const DAMAGED: &str = "the history is damaged";

/// The answer of both doors, which must be the same.
fn read_history(form: &serde_json::Value) -> String {
    let text = form.to_string();
    let first = said(History::from_json(&text));
    assert_eq!(said(serde_json::from_str::<History>(&text)), first);
    first
}

#[test]
fn each_damage_of_a_stored_history_is_the_one_fault() -> Result<(), Box<dyn Error>> {
    let good = serde_json::to_value(recorded(&long_history())?)?;
    assert!(read_history(&good).starts_with("read as"));
    let entries = good["entries"].as_array().cloned().unwrap_or_default();
    let with = |entries: Vec<serde_json::Value>| serde_json::json!({"digest": good["digest"], "entries": entries});
    let mut damages = vec![];
    for first in 0..entries.len() {
        let mut fewer = entries.clone();
        fewer.remove(first);
        damages.push((format!("entry {first} lost"), with(fewer)));
        for second in first + 1..entries.len() {
            let mut swapped = entries.clone();
            swapped.swap(first, second);
            damages.push((
                format!("entries {first} and {second} swapped"),
                with(swapped),
            ));
        }
    }
    for place in 0..=entries.len() {
        for (name, refused) in [
            (
                "a decline of no point",
                serde_json::json!({"type": "declined", "decline": {"point": 99, "reason": "why"}}),
            ),
            (
                "a reply that names no point",
                serde_json::json!({"type": "read", "findings": [{
                    "number": 99,
                    "finding": {
                        "point": 99, "place": {"file": "a.rs"}, "kind": "must_fix",
                        "claim": "c", "trigger": "t", "remedy": "r",
                    },
                }]}),
            ),
        ] {
            let mut more = entries.clone();
            more.insert(place, refused);
            damages.push((format!("{name} at {place}"), with(more)));
        }
    }
    for (path, value) in [
        ("/entries/0/findings/0/number", 2),
        ("/entries/0/findings/2/number", 4),
        ("/entries/4/findings/0/number", 4),
        ("/entries/4/findings/1/number", 5),
        ("/entries/6/findings/0/number", 6),
        ("/entries/4/findings/0/finding/point", 1),
        ("/entries/1/decline/point", 2),
        ("/entries/2/decline/point", 2),
        ("/entries/7/decline/point", 4),
        ("/entries/0/findings/0/finding/place/line", 4),
    ] {
        let mut changed = good.clone();
        if let Some(number) = changed.pointer_mut(path) {
            *number = value.into();
        }
        assert_ne!(changed, good, "{path}");
        damages.push((format!("{path} is {value}"), changed));
    }
    let mut other_digest = good.clone();
    other_digest["digest"] = "0".into();
    damages.push(("another digest".into(), other_digest));
    assert_eq!(damages.len(), 8 + 28 + 18 + 10 + 1);
    for (name, form) in damages {
        let said = read_history(&form);
        assert!(said.contains(DAMAGED), "{name}: {said}");
    }
    Ok(())
}

fn sealed(entries: &[String]) -> String {
    let entries = format!("[{}]", entries.join(","));
    let digest = sha256_hex(entries.as_bytes());
    format!(r#"{{"digest":"{digest}","entries":{entries}}}"#)
}

fn stored_round(findings: &[(u32, u32)]) -> String {
    let held: Vec<String> = findings
        .iter()
        .map(|(number, point)| {
            let point = if *point == 0 {
                "null".into()
            } else {
                point.to_string()
            };
            let finding = FINDING.replace(r#""point":null"#, &format!(r#""point":{point}"#));
            format!(r#"{{"number":{number},"finding":{finding}}}"#)
        })
        .collect();
    format!(r#"{{"type":"read","findings":[{}]}}"#, held.join(","))
}

#[test]
fn a_faulty_stored_history_is_damaged_also_when_its_digest_matches() {
    let one = || stored_round(&[(1, 0)]);
    let clean = || stored_round(&[]);
    let carried = || r#"{"type":"carried"}"#.to_string();
    let settled = |point: u32| {
        format!(r#"{{"type":"declined","decline":{{"point":{point},"reason":"why"}}}}"#)
    };
    let good = [
        one(),
        stored_round(&[(1, 1), (2, 0)]),
        settled(1),
        settled(2),
        carried(),
    ];
    assert!(said(serde_json::from_str::<History>(&sealed(&good))).starts_with("read as"));
    for (row, entries) in [
        ("a carried result first", vec![carried()]),
        (
            "a carried result after an open point",
            vec![one(), carried()],
        ),
        (
            "a finding names an unknown point",
            vec![one(), stored_round(&[(2, 2)])],
        ),
        (
            "a finding names a declined point",
            vec![one(), settled(1), stored_round(&[(1, 1)])],
        ),
        (
            "a finding names a closed point",
            vec![one(), clean(), stored_round(&[(1, 1)])],
        ),
        (
            "a point named twice",
            vec![one(), stored_round(&[(1, 1), (1, 1)])],
        ),
        ("a decline of an unknown point", vec![one(), settled(2)]),
        (
            "a decline of a declined point",
            vec![one(), settled(1), settled(1)],
        ),
        (
            "a decline of a closed point",
            vec![one(), clean(), settled(1)],
        ),
        (
            "a first number that is not 1",
            vec![stored_round(&[(2, 0)])],
        ),
        (
            "a new point with an old number",
            vec![one(), stored_round(&[(1, 0)])],
        ),
        (
            "a named point with another number",
            vec![one(), stored_round(&[(2, 1)])],
        ),
        ("two numbers swapped", vec![stored_round(&[(2, 0), (1, 0)])]),
    ] {
        let said = said(serde_json::from_str::<History>(&sealed(&entries)));
        assert!(said.contains(DAMAGED), "{row}: {said}");
    }
}

type Door = fn(&str) -> Vec<String>;

const MARK: &str = "zq9mark";
const MARK_NUMBER: &str = "4071";

fn heard<T: std::fmt::Debug, E: std::fmt::Display + std::fmt::Debug>(read: Result<T, E>) -> String {
    match read {
        Ok(value) => format!("read as {value:?}"),
        Err(error) => format!("{error}; {error:?}"),
    }
}

fn heard_by_serde<T: DeserializeOwned + std::fmt::Debug>(text: &str) -> Vec<String> {
    let held = format!(r#"{{"value":{text}}}"#);
    vec![
        heard(serde_json::from_str::<T>(text)),
        heard(serde_json::from_str::<Stored<T>>(&held)),
    ]
}

/// The serde doors, and the door that gives a `Fault`.
fn heard_at_each_door<T: DeserializeOwned + std::fmt::Debug>(
    text: &str,
    from_json: fn(&str) -> Result<T, Fault>,
) -> Vec<String> {
    let mut said = heard_by_serde::<T>(text);
    said.push(heard(from_json(text)));
    said
}

/// Each row puts the marker, or the marker number, in one place of a good text.
fn marked() -> Vec<(&'static str, String)> {
    let keys = [
        r#""findings":"#,
        r#""claim":"#,
        r#""file":"src/a.rs""#,
        r#""file":"src/b.rs""#,
        r#""reason":"#,
        r#""digest":"#,
        r#""number":"#,
        r#""type":"read""#,
        r#""type":"declined""#,
        r#""type":"carried""#,
    ];
    let keys = keys.map(|from| (from, format!(r#""{MARK}":1,{from}"#)));
    let values = [
        (r#""kind":"must_fix""#, format!(r#""kind":"{MARK}""#)),
        (r#""type":"read""#, format!(r#""type":"{MARK}""#)),
        (r#""file":"src/a.rs""#, format!(r#""file":"{MARK}:""#)),
        (r#""file":"src/b.rs""#, format!(r#""file":"{MARK}:""#)),
        (r#""claim":"c""#, format!(r#""claim":"{MARK}\u0000""#)),
        (r#""trigger":"t""#, format!(r#""trigger":"{MARK}\u0000""#)),
        (r#""remedy":"r""#, format!(r#""remedy":"{MARK}\u0000""#)),
        (r#""reason":"why""#, format!(r#""reason":"{MARK}\u0000""#)),
        (r#""digest":""#, format!(r#""digest":"{MARK}"#)),
    ];
    let types = [
        r#""findings":"#,
        r#""place":"#,
        r#""other_places":"#,
        r#""entries":"#,
        r#""finding":"#,
        r#""decline":"#,
        r#""line":"#,
        r#""point":"#,
        r#""number":"#,
    ];
    let types = types.map(|from| (from, format!(r#"{from}"{MARK}","x":"#)));
    let numbers = [
        r#""line":"#,
        r#""point":"#,
        r#""number":"#,
        r#""claim":"#,
        r#""reason":"#,
    ];
    let below = numbers.map(|from| (from, format!(r#"{from}-{MARK_NUMBER},"x":"#)));
    let above = numbers.map(|from| (from, format!(r#"{from}500000{MARK_NUMBER},"x":"#)));
    [&keys[..], &values, &types, &below, &above].concat()
}

#[test]
fn no_fault_repeats_a_key_a_value_or_a_number_of_its_input() {
    let decline = r#"{"point":1,"reason":"why"}"#;
    let settled = format!(r#"{{"type":"declined","decline":{decline}}}"#);
    let carried = r#"{"type":"carried"}"#.to_string();
    let history = sealed(&[stored_round(&[(1, 0)]), settled, carried]);
    let doors: [(&str, String, Door); 5] = [
        ("reply", reply_text(FINDING), |text| {
            heard_at_each_door(text, Reply::from_json)
        }),
        ("finding", FINDING.into(), heard_by_serde::<Finding>),
        ("place", PLACE.into(), heard_by_serde::<Place>),
        ("decline", decline.into(), |text| {
            heard_at_each_door(text, Decline::from_json)
        }),
        ("history", history, |text| {
            heard_at_each_door(text, History::from_json)
        }),
    ];
    let mut unused: BTreeSet<String> = marked().into_iter().map(|(_, to)| to).collect();
    let mut wrong = vec![];
    for (name, good, read) in doors {
        for said in read(&good) {
            assert!(said.starts_with("read as"), "{name}: {said}");
        }
        let mut texts = vec![
            format!(r#""{MARK}""#),
            format!(r#"["{MARK}"]"#),
            format!("{good} {MARK}"),
        ];
        for (from, to) in marked().into_iter().filter(|(from, _)| good.contains(from)) {
            texts.push(good.replacen(from, &to, 1));
            unused.remove(&to);
        }
        for text in texts {
            for said in read(&text) {
                let repeats = said.contains(MARK) || said.contains(MARK_NUMBER);
                if repeats || said.starts_with("read as") {
                    wrong.push(format!("{name}: {said}"));
                }
            }
        }
    }
    assert!(unused.is_empty(), "{unused:?}");
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_refused_file_name_is_not_in_its_fault() {
    let name = format!("{MARK}:");
    let files = BTreeMap::from([(name.clone(), FileState::Changed(Changed::default()))]);
    for said in [
        heard(Place::new(name, None)),
        heard(decided(&[read(&[])], files)),
    ] {
        assert!(
            said.starts_with(PATH_FAULT) && !said.contains(MARK),
            "{said}"
        );
    }
}

#[test]
fn a_lost_round_never_moves_a_decline_to_another_point() -> Result<(), Box<dyn Error>> {
    let history = recorded(&[
        read(&[must("a.rs", 3, "1")]),
        read(&[named(1, must("a.rs", 3, "1")), must("b.rs", 3, "2")]),
        decline(1, "why"),
    ])?;
    let mut form = serde_json::to_value(&history)?;
    let files = BTreeMap::new();
    let decision = decide(&Loop { history, files })?;
    assert_eq!(decision.step, Step::Repair);
    if let Some(entries) = form["entries"].as_array_mut() {
        entries.remove(0);
    }
    assert!(read_history(&form).contains(DAMAGED));
    form["entries"][0]["findings"] = serde_json::json!([form["entries"][0]["findings"][1]]);
    assert!(read_history(&form).contains(DAMAGED));
    Ok(())
}

#[test]
fn a_stored_history_with_a_form_fault_is_refused() -> Result<(), Box<dyn Error>> {
    let good = serde_json::to_string(&recorded(&[
        read(&[must("a.rs", 3, "c")]),
        decline(1, "why"),
    ])?)?;
    let held = r#"{"number":1,"finding":{"point":null,"place":{"file":"a.rs","line":3},"other_places":[],"kind":"must_fix","claim":"c","trigger":"t","remedy":"r"}}"#;
    let entry = format!(r#"{{"type":"read","findings":[{held}]}}"#);
    let entry_list = format!(r#"["read",[{held}]]"#);
    let held_list = held
        .replace(r#"{"number":1,"finding":"#, "[1,")
        .replace(r#""remedy":"r"}}"#, r#""remedy":"r"}]"#);
    let finding = held
        .replace(r#"{"number":1,"finding":"#, "")
        .replace("}}", "}");
    let claim_fault = text_fault("claim");
    for (row, from, to, fault) in [
        (
            "an entry as a list",
            entry.as_str(),
            entry_list.as_str(),
            SHAPE_FAULT,
        ),
        (
            "a numbered finding as a list",
            held,
            held_list.as_str(),
            SHAPE_FAULT,
        ),
        (
            "the finding of a number as a list",
            finding.as_str(),
            r#"[null,{"file":"a.rs","line":3},[],"must_fix","c","t","r"]"#,
            SHAPE_FAULT,
        ),
        (
            "a decline as a list",
            r#"{"point":1,"reason":"why"}"#,
            r#"[1,"why"]"#,
            SHAPE_FAULT,
        ),
        (
            "a bad text",
            r#""claim":"c""#,
            r#""claim":".""#,
            claim_fault.as_str(),
        ),
        (
            "a bad path",
            r#""file":"a.rs""#,
            r#""file":"./a.rs""#,
            PATH_FAULT,
        ),
        (
            "an unknown entry",
            r#""type":"read""#,
            r#""type":"lost""#,
            SHAPE_FAULT,
        ),
        (
            "an unknown field of an entry",
            r#""type":"read""#,
            r#""type":"read","x":1"#,
            SHAPE_FAULT,
        ),
        (
            "an unknown field",
            r#""number":1"#,
            r#""number":1,"x":1"#,
            SHAPE_FAULT,
        ),
        ("another digest name", r#""digest""#, r#""x""#, SHAPE_FAULT),
        ("no number", r#""number":1,"#, "", SHAPE_FAULT),
        (
            "a null for a number",
            r#""number":1"#,
            r#""number":null"#,
            SHAPE_FAULT,
        ),
    ] {
        let text = good.replacen(from, to, 1);
        assert_ne!(text, good, "{row}");
        assert_eq!(said(History::from_json(&text)), fault, "{row}");
        for said in heard_by_serde::<History>(&text) {
            assert!(said.starts_with(fault), "{row}: {said}");
        }
    }
    let empty = sealed(&[]);
    let empty_list = format!(r#"["{}",[]]"#, sha256_hex(b"[]"));
    let round = sealed(&[stored_round(&[])]);
    let no_findings = round.replace(r#","findings":[]"#, "");
    assert_ne!(no_findings, round);
    for good in [&empty, &round] {
        assert!(said(History::from_json(good)).starts_with("read as"));
    }
    for text in [
        &empty_list,
        &no_findings,
        r#"{"entries":[]}"#,
        r#"{"digest":""}"#,
    ] {
        assert_eq!(History::from_json(text), Err(Fault::BadShape), "{text}");
        for said in heard_by_serde::<History>(text) {
            assert!(said.starts_with(SHAPE_FAULT), "{text}: {said}");
        }
    }
    Ok(())
}

#[test]
fn a_point_blocks_only_when_it_is_open_and_must_fix() -> Result<(), Fault> {
    for (kind, open, blocks) in [
        (Kind::MustFix, true, true),
        (Kind::MustFix, false, false),
        (Kind::WorthFixing, true, false),
        (Kind::WorthFixing, false, false),
    ] {
        let point = Point {
            number: number(1),
            finding: finding(kind, place("a.rs", 3), &[], "c").build()?,
            open,
        };
        assert_eq!(point.blocks(), blocks, "{kind:?}, open {open}");
    }
    Ok(())
}
