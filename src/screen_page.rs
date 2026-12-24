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
/// Waits for the fonts and ends or stops each animation, so that two captures of one page are the same.
pub(crate) const SETTLE_SCRIPT: &str = include_str!("screen_settle.js");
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
    AuditNumber,
    ElementIsGone,
    ElementName,
    PageMissing,
    PageStatus(u16),
    PageMoved,
    PageBlank,
    PageWidth(u32),
}

impl fmt::Display for Unread {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::ToolFailed => out.write_str("the browser tool reports a failure"),
            Unread::AnswerForm => out.write_str("an answer of the browser tool has another form"),
            Unread::AuditIsShort => out.write_str("the audit does not list every element"),
            Unread::AuditNumber => out.write_str("the audit names a fault with no number"),
            Unread::ElementIsGone => {
                out.write_str("an element of the audit is not on the page any more")
            }
            Unread::ElementName => out.write_str("the page script gave a bad name"),
            Unread::PageMissing => out.write_str("the app has no such page"),
            Unread::PageStatus(status) => write!(out, "the app answers with status {status}"),
            Unread::PageMoved => out.write_str("the app opens another address"),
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

#[derive(Deserialize)]
struct AuditData {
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
        PAGE_SCRIPT.replace("TARGETS", &serde_json::json!(targets).to_string())
    }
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverflowData {
    part: String,
    element: String,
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
    pub state: Option<&'a str>,
    pub width: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub facts: CaptureFacts,
    /// The digest of all that the page shows, its own content included.
    pub look: String,
}

/// Every reason why the page cannot be measured comes in one answer.
pub fn capture(
    asked: &Asked<'_>,
    audit: Audit,
    answers: &Answers<'_>,
) -> Result<Capture, Vec<Unread>> {
    let page = data::<EvalData>(answers.page).and_then(|told| {
        serde_json::from_str::<PageData>(&told.result).map_err(|_| Unread::AnswerForm)
    });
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
        findings.extend(measures.into_iter().map(|measure| Finding {
            part: place.part.clone(),
            fault: measure.fault(place.element.clone()),
        }));
    }
    findings.extend(page.overflow.into_iter().map(|one| Finding {
        part: one.part,
        fault: Fault::Overflow {
            element: one.element,
            pixels: one.pixels,
        },
    }));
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
    Ok(Capture { facts, look })
}

/// A page that is not there is the only fault: the rest of the answer is about another page.
fn visit_faults(asked: &Asked<'_>, page: &PageData) -> Vec<Unread> {
    match page.status {
        200..=299 => {}
        404 | 410 => return vec![Unread::PageMissing],
        status => return vec![Unread::PageStatus(status)],
    }
    let mut faults = Vec::new();
    if without_end_slash(&page.path) != without_end_slash(asked.route) {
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

/// The first line without the address of the app and without places in a file, as both differ between two builds.
fn steady(text: &str, origin: &str) -> String {
    let line = text.lines().next().unwrap_or_default().replace(origin, "");
    let mut pieces = line.split(':');
    let mut kept = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        kept.push(':');
        kept.push_str(piece.trim_start_matches(|c: char| c.is_ascii_digit()));
    }
    kept
}
