use crate::forms::{is_digest, is_name};
use crate::screen::{CaptureFacts, Check, Fault, Finding, Part, Print};
use crate::tools::sha256_hex;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const AUDIT_TAGS: &str = "wcag2aa,wcag22aa";
pub(crate) const PAGE_SCRIPT: &str = include_str!("screen_page.js");
/// Waits for the fonts and stops each animation where its element is visible, so that two captures of one page are the same.
pub(crate) const SETTLE_SCRIPT: &str = include_str!("screen_settle.js");
/// Keeps each click from the page, so that only the look of a pointer on the element is left.
pub(crate) const BLOCK_SCRIPT: &str = include_str!("screen_block.js");
/// The audit runs one rule for each `Check`.
const AUDIT_RULES: usize = 2;
const CONTRAST_RULE: &str = "color-contrast";
const TOUCH_RULE: &str = "target-size";
/// The part of each console error: the browser does not tell the script of each one.
const CONSOLE: &str = "console";

/// Why a page cannot be measured. It never holds text of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unread {
    ToolFailed,
    AnswerForm,
    AuditIsShort,
    AuditIsEmpty,
    AuditNumber,
    ElementIsGone,
    ElementName,
    PageMissing,
    PageStatus(u16),
    PageMoved,
    PageIsMoving,
    PageBlank,
    PageWidth(u32),
}

impl fmt::Display for Unread {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::ToolFailed => out.write_str("the browser tool reports a failure"),
            Unread::AnswerForm => out.write_str("an answer of the browser tool has another form"),
            Unread::AuditIsShort => out.write_str("the audit does not list every element"),
            Unread::AuditIsEmpty => out.write_str("the audit did not run both of its rules"),
            Unread::AuditNumber => out.write_str("the audit names a fault with no number"),
            Unread::ElementIsGone => {
                out.write_str("an element of the audit is not on the page any more")
            }
            Unread::ElementName => out.write_str("the page script gave a bad name"),
            Unread::PageMissing => out.write_str("the app has no such page"),
            Unread::PageStatus(status) => write!(out, "the app answers with status {status}"),
            Unread::PageMoved => out.write_str("the app opens another address"),
            Unread::PageIsMoving => out.write_str("the page starts new animations without end"),
            Unread::PageBlank => out.write_str("the page shows nothing"),
            Unread::PageWidth(width) => write!(out, "the page is {width} px wide"),
        }
    }
}

#[derive(Deserialize)]
struct Answer<T> {
    success: bool,
    data: Option<T>,
}

fn data<T: DeserializeOwned>(text: &str) -> Result<T, Unread> {
    let answer: Answer<Value> = serde_json::from_str(text).map_err(|_| Unread::AnswerForm)?;
    if !answer.success {
        return Err(Unread::ToolFailed);
    }
    let data = answer.data.ok_or(Unread::AnswerForm)?;
    serde_json::from_value(data).map_err(|_| Unread::AnswerForm)
}

/// An answer that only has to be a success.
pub fn done(text: &str) -> Result<(), Unread> {
    data::<Value>(text).map(|_| ())
}

/// The page stands still.
pub fn is_still(text: &str) -> Result<(), Unread> {
    match data::<EvalData>(text)?.result.as_str() {
        "still" => Ok(()),
        "moving" => Err(Unread::PageIsMoving),
        _ => Err(Unread::AnswerForm),
    }
}

/// The digest of all that the page shows, from a page script with no element to name.
pub fn look(text: &str) -> Result<String, Unread> {
    let page: PageData = page(text)?;
    Some(page.look)
        .filter(|look| is_digest(look))
        .ok_or(Unread::AnswerForm)
}

#[derive(Deserialize)]
struct AuditData {
    counts: BTreeMap<String, usize>,
    violations: Vec<RuleData>,
    incomplete: Vec<RuleData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuleData {
    id: String,
    node_count: usize,
    nodes: Vec<NodeData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NodeData {
    target: Vec<Value>,
    failure_summary: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    Contrast(u32),
    TouchSize(u32),
    TouchSpace(u32),
    Undecided(Check),
}

impl Measure {
    fn fault(self, element: String) -> Fault {
        match self {
            Measure::Contrast(ratio) => Fault::Contrast { element, ratio },
            Measure::TouchSize(pixels) => Fault::TouchSize { element, pixels },
            Measure::TouchSpace(pixels) => Fault::TouchSpace { element, pixels },
            Measure::Undecided(check) => Fault::Undecided { element, check },
        }
    }
}

/// The contrast and touch faults of an axe-core report, each with the address of its element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audit(Vec<(Vec<Value>, Vec<Measure>)>);

impl Audit {
    pub fn read(text: &str) -> Result<Self, Unread> {
        let audit: AuditData = data(text)?;
        if audit.counts.values().sum::<usize>() < AUDIT_RULES {
            return Err(Unread::AuditIsEmpty);
        }
        let mut found = Vec::new();
        for (rules, is_decided) in [(audit.violations, true), (audit.incomplete, false)] {
            for rule in rules {
                let Some(check) = check_of(&rule.id) else {
                    continue;
                };
                if rule.nodes.len() != rule.node_count {
                    return Err(Unread::AuditIsShort);
                }
                for node in rule.nodes {
                    if node.target.is_empty() {
                        return Err(Unread::AnswerForm);
                    }
                    let measures = if is_decided {
                        measures(check, node.failure_summary.as_deref().unwrap_or_default())?
                    } else {
                        vec![Measure::Undecided(check)]
                    };
                    found.push((node.target, measures));
                }
            }
        }
        Ok(Self(found))
    }

    /// The page script, with the addresses of the elements that it must name.
    pub fn script(&self) -> String {
        let targets: Vec<&Vec<Value>> = self.0.iter().map(|(target, _)| target).collect();
        script_for(&targets)
    }
}

pub(crate) fn look_script() -> String {
    script_for(&[])
}

fn script_for(targets: &[&Vec<Value>]) -> String {
    PAGE_SCRIPT.replace("TARGETS", &serde_json::json!(targets).to_string())
}

fn check_of(rule: &str) -> Option<Check> {
    match rule {
        CONTRAST_RULE => Some(Check::Contrast),
        TOUCH_RULE => Some(Check::Touch),
        _ => None,
    }
}

/// The report gives its numbers only in its words, so words with no number are refused.
fn measures(check: Check, summary: &str) -> Result<Vec<Measure>, Unread> {
    let mut found = Vec::new();
    match check {
        Check::Contrast => {
            if let Some(text) = after(summary, "contrast of ") {
                found.push(Measure::Contrast(hundredths(text)?));
            }
        }
        Check::Touch => {
            let size = after(summary, "insufficient size (")
                .or_else(|| after(summary, "(smallest space is "));
            if let Some(text) = size {
                let (width, rest) = text.split_once("px by ").ok_or(Unread::AuditNumber)?;
                let sides = [hundredths(width)?, hundredths(rest)?];
                found.push(Measure::TouchSize(sides[0].min(sides[1]) / 100));
            }
            if let Some(text) = after(summary, "has a diameter of ") {
                found.push(Measure::TouchSpace(hundredths(text)? / 100));
            }
        }
    }
    if found.is_empty() {
        return Err(Unread::AuditNumber);
    }
    Ok(found)
}

fn after<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.split_once(words).map(|(_, rest)| rest)
}

/// The number at the start of the text, times 100. Digits after the second one are cut.
fn hundredths(text: &str) -> Result<u32, Unread> {
    let number: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let number = number.strip_suffix('.').unwrap_or(&number);
    let (whole, part) = number.split_once('.').unwrap_or((number, ""));
    let part: String = part.chars().chain("00".chars()).take(2).collect();
    format!("{whole}{part}")
        .parse()
        .ok()
        .filter(|_| !whole.is_empty())
        .ok_or(Unread::AuditNumber)
}

#[derive(Deserialize)]
struct EvalData {
    result: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PageData {
    status: u16,
    origin: String,
    path: String,
    width: u32,
    is_blank: bool,
    look: String,
    parts: BTreeMap<String, PartData>,
    places: Vec<Option<PlaceData>>,
    overflow: Vec<OverflowData>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartData {
    print: PrintData,
    elements: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum PrintData {
    Digest(String),
    Hidden,
    OwnContent,
}

impl From<PartData> for Part {
    fn from(told: PartData) -> Self {
        let print = match told.print {
            PrintData::Digest(digest) => Print::Digest(digest),
            PrintData::Hidden => Print::Hidden,
            PrintData::OwnContent => Print::OwnContent,
        };
        Self {
            print,
            elements: told.elements,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceData {
    part: String,
    element: String,
    way: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverflowData {
    part: String,
    element: String,
    way: String,
    pixels: u32,
}

#[derive(Deserialize)]
struct ConsoleData {
    messages: Vec<MessageData>,
}

#[derive(Deserialize)]
struct MessageData {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

#[derive(Deserialize)]
struct ErrorsData {
    errors: Vec<ErrorData>,
}

#[derive(Deserialize)]
struct ErrorData {
    text: String,
}

/// The answers of the browser tool for one open page.
pub struct Answers<'a> {
    pub page: &'a str,
    pub console: &'a str,
    pub errors: &'a str,
}

/// The screen that was asked for. `origin` is the address of the app, with no slash at its end.
pub struct Asked<'a> {
    pub origin: &'a str,
    pub route: &'a str,
    /// The path of the route as a browser writes it.
    pub path: &'a str,
    pub state: Option<&'a str>,
    pub width: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub facts: CaptureFacts,
    /// The digest of all that the page shows, its own content included.
    pub look: String,
    /// The look when the last click of the state does nothing.
    pub dead_look: Option<String>,
    /// The way from the page to each element with a finding, by `place_key`.
    pub ways: BTreeMap<String, String>,
}

pub(crate) fn place_key(part: &str, element: &str) -> String {
    format!("{part} {element}")
}

/// A way holds names of elements and numbers, and no text of the page.
pub(crate) fn is_way(text: &str) -> bool {
    let is_mark = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || " >:()*-".contains(c);
    text.starts_with("body") && text.len() <= 4000 && text.chars().all(is_mark)
}

fn page(text: &str) -> Result<PageData, Unread> {
    serde_json::from_str(&data::<EvalData>(text)?.result).map_err(|_| Unread::AnswerForm)
}

/// Every reason why the page cannot be measured comes in one answer.
pub fn capture(
    asked: &Asked<'_>,
    audit: Audit,
    answers: &Answers<'_>,
) -> Result<Capture, Vec<Unread>> {
    let page = page(answers.page);
    let messages = messages(asked.origin, answers);
    let (page, messages) = match (page, messages) {
        (Ok(page), Ok(messages)) => (page, messages),
        (page, messages) => {
            let all: BTreeSet<Unread> = page.err().into_iter().chain(messages.err()).collect();
            return Err(all.into_iter().collect());
        }
    };
    let mut unread = BTreeSet::from_iter(visit_faults(asked, &page));
    let look = page.look;
    if !is_digest(&look) {
        unread.insert(Unread::AnswerForm);
    }
    let mut measured: BTreeMap<String, Part> = page
        .parts
        .into_iter()
        .map(|(name, part)| (name, part.into()))
        .collect();
    let mut findings = Vec::new();
    let mut ways = BTreeMap::new();
    if page.places.len() != audit.0.len() {
        unread.insert(Unread::AnswerForm);
    }
    for (place, (_, measures)) in page.places.into_iter().zip(audit.0) {
        let Some(place) = place else {
            unread.insert(Unread::ElementIsGone);
            continue;
        };
        let Some(part) = measured.get_mut(&place.part) else {
            unread.insert(Unread::AnswerForm);
            continue;
        };
        part.elements.insert(place.element.clone());
        ways.insert(place_key(&place.part, &place.element), place.way);
        findings.extend(measures.into_iter().map(|measure| Finding {
            part: place.part.clone(),
            fault: measure.fault(place.element.clone()),
        }));
    }
    for one in page.overflow {
        ways.insert(place_key(&one.part, &one.element), one.way);
        findings.push(Finding {
            part: one.part,
            fault: Fault::Overflow {
                element: one.element,
                pixels: one.pixels,
            },
        });
    }
    let all: Vec<&str> = messages.iter().map(String::as_str).collect();
    measured.insert(
        CONSOLE.into(),
        Part {
            print: Print::Digest(sha256_hex(all.join("\n").as_bytes())),
            elements: BTreeSet::new(),
        },
    );
    findings.extend(messages.into_iter().map(|digest| Finding {
        part: CONSOLE.into(),
        fault: Fault::ConsoleError { digest },
    }));
    if !measured
        .iter()
        .flat_map(|(name, part)| std::iter::once(name).chain(&part.elements))
        .all(|name| is_name(name))
        || !ways.values().all(|way| is_way(way))
    {
        unread.insert(Unread::ElementName);
    }
    if !unread.is_empty() {
        return Err(unread.into_iter().collect());
    }
    let facts = CaptureFacts {
        route: asked.route.into(),
        state: asked.state.map(String::from),
        width: asked.width,
        measured,
        findings,
    };
    Ok(Capture {
        facts,
        look,
        dead_look: None,
        ways,
    })
}

/// A page that is not there is the only fault: the rest of the answer is about another page.
fn visit_faults(asked: &Asked<'_>, page: &PageData) -> Vec<Unread> {
    match page.status {
        200..=299 => {}
        404 | 410 => return vec![Unread::PageMissing],
        status => return vec![Unread::PageStatus(status)],
    }
    let mut faults = Vec::new();
    let is_path = without_end_slash(&page.path) == without_end_slash(asked.path);
    if page.origin != asked.origin || !is_path {
        faults.push(Unread::PageMoved);
    }
    if page.is_blank {
        faults.push(Unread::PageBlank);
    }
    if page.width != asked.width {
        faults.push(Unread::PageWidth(page.width));
    }
    faults
}

fn without_end_slash(path: &str) -> &str {
    path.strip_suffix('/').unwrap_or(path)
}

/// The digest of each different error, from the console and from the scripts.
fn messages(origin: &str, answers: &Answers<'_>) -> Result<BTreeSet<String>, Unread> {
    let console: ConsoleData = data(answers.console)?;
    let errors: ErrorsData = data(answers.errors)?;
    Ok(console
        .messages
        .into_iter()
        .filter(|message| message.kind == "error")
        .map(|message| message.text)
        .chain(errors.errors.into_iter().map(|error| error.text))
        .map(|text| sha256_hex(steady(&text, origin).as_bytes()))
        .collect())
}

/// The error without the address of the app, without stack lines and without places in a file, as these differ between two builds.
fn steady(text: &str, origin: &str) -> String {
    let text = text.replace(origin, "");
    let lines = text.lines().map(str::trim);
    let kept: Vec<String> = lines
        .filter(|line| !line.starts_with("at "))
        .map(without_places)
        .collect();
    kept.join("\n")
}

fn without_places(line: &str) -> String {
    let mut pieces = line.split(':');
    let mut kept = pieces.next().unwrap_or_default().to_owned();
    let mut is_in_place = false;
    for piece in pieces {
        let rest = piece.trim_start_matches(|c: char| c.is_ascii_digit());
        let is_number = rest.len() < piece.len() && !rest.starts_with(char::is_alphanumeric);
        if is_number && (is_in_place || ends_with_file(&kept)) {
            is_in_place = rest.is_empty();
            kept.push_str(rest);
        } else {
            is_in_place = false;
            kept.push(':');
            kept.push_str(piece);
        }
    }
    kept
}

/// The last word has a name, a point and letters after its last slash, such as `/app.js`.
fn ends_with_file(text: &str) -> bool {
    let is_edge = |c: char| c.is_whitespace() || "()\"'`/".contains(c);
    let word = text.rsplit(is_edge).next().unwrap_or_default();
    word.rsplit_once('.').is_some_and(|(name, end)| {
        !name.is_empty()
            && end.starts_with(|c: char| c.is_ascii_alphabetic())
            && end.chars().all(|c| c.is_ascii_alphanumeric())
    })
}
