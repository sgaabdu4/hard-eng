use crate::forms::{is_digest, is_name};
use crate::screen::{
    CaptureFacts, Check, Fault, Finding, Part, Print, RequestKind, Rule, is_route,
};
use crate::screen_layout::{BOXES_SCRIPT, LAYOUT_SCRIPT};
use crate::screen_moved::Shapes;
use crate::tools::sha256_hex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::Duration;

pub const AUDIT_TAGS: &str = "wcag2a,wcag2aa,wcag21a,wcag21aa,wcag22aa";
pub(crate) const PAGE_SCRIPT: &str = include_str!("screen_page.js");
/// Waits for the fonts and stops each animation where its element is visible, so that two captures of one page are the same.
pub(crate) const SETTLE_SCRIPT: &str = include_str!("screen_settle.js");
/// Keeps each click and key from the page, so that only the look of a pointer and of the focus on the element is left.
pub(crate) const BLOCK_SCRIPT: &str = include_str!("screen_block.js");
/// Runs before the scripts of the page and keeps the content of each object that is thrown or logged as an error, because the browser tool gives only its kind.
pub(crate) const START_SCRIPT: &str = include_str!("screen_start.js");
/// The views that `--views` adds to each route.
pub(crate) const VIEWS: [&str; 2] = ["data-waits", "data-fails"];

/// `data-fails` once more, with time for each further try of the page.
pub(crate) const LATE_VIEW: &str = "data-fails-late";
/// Ends when the page has made its last try to get its data.
pub(crate) const LAST_TRY_SCRIPT: &str = "window[Symbol.for('hard-eng')].quiet()";

/// Ends when the scripts of the page have no work left, or after five seconds for a page that never rests.
pub(crate) const IDLE_SCRIPT: &str =
    "new Promise((done) => requestIdleCallback(() => done('idle'), { timeout: 5000 }))";

/// The addresses of the workers that the page started.
pub(crate) const WORKERS_SCRIPT: &str = "JSON.stringify(window[Symbol.for('hard-eng')].workers)";

pub(crate) fn is_view(state: &str) -> bool {
    VIEWS.contains(&state) || state == LATE_VIEW
}

/// The start script for a page, whose data waits or fails when the state is a view.
pub(crate) fn start_script(state: Option<&str>, path: &str) -> String {
    let view = state.filter(|state| is_view(state)).unwrap_or("");
    START_SCRIPT.replace("VIEW", &serde_json::json!([view, path]).to_string())
}

pub(crate) const SAVED_SCRIPT: &str = include_str!("screen_saved.js");
/// Makes the short texts where data stands about 60 letters long, and gives a function that brings their words back.
pub(crate) const LONG_SCRIPT: &str = include_str!("screen_long.js");
/// The audit runs more than the one rule for each `Check`.
const AUDIT_RULES: usize = 2;
const CONTRAST_RULE: &str = "color-contrast";
const TOUCH_RULE: &str = "target-size";
/// The part of each console error: the browser does not tell the script of each one.
const CONSOLE: &str = "console";
/// The element of a fault of a whole part, which no element of the page stands for.
const WHOLE: &str = "screen";
const PAGE: &str = "page";
const PAGE_BODY: &str = "body";

/// Why a page cannot be measured. It never holds text of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unread {
    ToolFailed,
    AnswerLost,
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
    PageIsLoading,
    PageIsWaiting,
    PageChanges,
    PageBlank,
    CanvasApp,
    PageWidth(u32),
}

impl fmt::Display for Unread {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unread::ToolFailed => out.write_str("the browser tool reports a failure"),
            Unread::AnswerLost => {
                out.write_str("the answer of the browser tool was lost, so it is not known if the step ran; run the same command again")
            }
            Unread::AnswerForm => out.write_str("an answer of the browser tool has another form"),
            Unread::AuditIsShort => out.write_str("the audit does not list every element; more than ten elements with one fault can only be read when they are not in a frame or a shadow tree"),
            Unread::AuditIsEmpty => out.write_str("the audit did not run both of its rules"),
            Unread::AuditNumber => out.write_str("the audit names a fault with no number"),
            Unread::ElementIsGone => {
                out.write_str("an element of the audit is not on the page any more")
            }
            Unread::ElementName => out.write_str("the page script gave a bad name"),
            Unread::PageMissing => out.write_str("the app has no such page"),
            Unread::PageStatus(status) => write!(out, "the app answers with status {status}"),
            Unread::PageMoved => out.write_str("the app opens another address; a page that needs a sign-in gets it with --sign-in and --as"),
            Unread::PageIsMoving => out.write_str("the page starts new animations without end"),
            Unread::PageIsLoading => {
                out.write_str("a font or an image of the page is not there after 10 seconds")
            }
            Unread::PageIsWaiting => out.write_str(
                "a request of the page has no answer after 10 seconds; when the app holds a request open, name an element of the finished page with --see",
            ),
            Unread::PageChanges => out.write_str(
                "the page changes while it is measured, three times one after the other; give the app fixed data and a fixed time",
            ),
            Unread::PageBlank => out.write_str("the page shows nothing"),
            Unread::CanvasApp => {
                out.write_str("not checked: canvas app, the page draws all it shows on a canvas")
            }
            Unread::PageWidth(width) => write!(out, "the page is {width} px wide"),
        }
    }
}

#[derive(Deserialize)]
struct Answer<T> {
    success: bool,
    /// The answers of a batch have another word for it.
    #[serde(alias = "result")]
    data: Option<T>,
    error: Option<Value>,
}

/// The words of the browser tool when a command can have run and only its answer is gone.
const LOST: &str = "no response came back";
/// The words of the browser tool when a selector finds nothing.
const NO_ELEMENT: &str = "No element matches selector";

pub(crate) fn data<T: DeserializeOwned>(text: &str) -> Result<T, Unread> {
    data_of(serde_json::from_str(text).map_err(|_| Unread::AnswerForm)?)
}

fn data_of<T: DeserializeOwned>(answer: Answer<Value>) -> Result<T, Unread> {
    if !answer.success {
        let told = answer.error.as_ref().and_then(Value::as_str);
        return Err(match told {
            Some(told) if told.contains(LOST) => Unread::AnswerLost,
            _ => Unread::ToolFailed,
        });
    }
    let data = answer.data.ok_or(Unread::AnswerForm)?;
    serde_json::from_value(data).map_err(|_| Unread::AnswerForm)
}

/// An answer that only has to be a success.
pub fn done(text: &str) -> Result<(), Unread> {
    data::<Value>(text).map(|_| ())
}

/// The text that a script gives.
pub(crate) fn said(text: &str) -> Result<String, Unread> {
    Ok(data::<EvalData>(text)?.result)
}

/// The field of a secret was found and filled.
pub(crate) fn is_filled(text: &str) -> Result<(), Unread> {
    match data::<EvalData>(text)?.result.as_str() {
        "filled" => Ok(()),
        _ => Err(Unread::ToolFailed),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedData {
    status: u16,
    origin: String,
    open: u32,
    #[serde(default)]
    timer: u64,
    kept: String,
}

#[derive(Deserialize)]
struct CookiesData {
    cookies: Vec<CookieData>,
}

#[derive(Deserialize)]
struct CookieData {
    name: String,
    value: String,
    domain: String,
    path: String,
}

#[derive(Deserialize)]
struct ShownData {
    visible: bool,
}

/// Whether the page shows an element. The tool fails for one that is not there.
pub(crate) fn is_shown(text: &str) -> Result<bool, Unread> {
    match data::<ShownData>(text) {
        Ok(told) => Ok(told.visible),
        Err(Unread::ToolFailed) => Ok(false),
        Err(why) => Err(why),
    }
}

/// What a page has saved, as a digest, because it can hold the key of a sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Saved {
    pub status: u16,
    pub origin: String,
    /// No work of the page's own database is open.
    pub is_quiet: bool,
    /// A timer that can still save something is set.
    pub timer: Duration,
    pub digest: String,
}

impl Saved {
    pub(crate) fn read(page: &str, cookies: &str) -> Result<Self, Unread> {
        let page: SavedData = serde_json::from_str(&data::<EvalData>(page)?.result)
            .map_err(|_| Unread::AnswerForm)?;
        let cookies: CookiesData = data(cookies)?;
        let mut all: Vec<String> = cookies
            .cookies
            .iter()
            .map(|one| format!("{:?}", (&one.domain, &one.path, &one.name, &one.value)))
            .collect();
        all.sort_unstable();
        all.push(page.kept);
        Ok(Self {
            status: page.status,
            origin: page.origin,
            is_quiet: page.open == 0,
            timer: Duration::from_millis(page.timer),
            digest: sha256_hex(all.join("\n").as_bytes()),
        })
    }
}

/// The page stands still.
pub fn is_still(text: &str) -> Result<(), Unread> {
    match data::<EvalData>(text)?.result.as_str() {
        "still" => Ok(()),
        "moving" => Err(Unread::PageIsMoving),
        "loading" => Err(Unread::PageIsLoading),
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Measure {
    Contrast(u32),
    TouchSize(u32),
    TouchSpace(u32),
    Undecided(Check),
    /// A contrast that is told and does not block.
    Unchecked,
    /// The name of another rule of the audit.
    Broken(String),
}

impl Measure {
    /// The fault that is left when the page script could compute what the audit could not decide.
    fn decided(self, contrast: Option<i32>) -> Option<Self> {
        match (self, contrast) {
            (Measure::Undecided(Check::Contrast), Some(0)) => None,
            (Measure::Undecided(Check::Contrast), Some(read)) => {
                Some(u32::try_from(read).map_or(Measure::Unchecked, Measure::Contrast))
            }
            (measure, _) => Some(measure),
        }
    }

    fn fault(self, element: String) -> Fault {
        match self {
            Measure::Contrast(ratio) => Fault::Contrast { element, ratio },
            Measure::TouchSize(pixels) => Fault::TouchSize { element, pixels },
            Measure::TouchSpace(pixels) => Fault::TouchSpace { element, pixels },
            Measure::Undecided(check) => Fault::Undecided { element, check },
            Measure::Broken(rule) => Fault::Audit { element, rule },
            Measure::Unchecked => Fault::Layout {
                element,
                rule: Rule::ContrastUnchecked,
                amount: 1,
                resized: None,
            },
        }
    }
}

/// The faults of an axe-core report, each with the address of its element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audit(Vec<(Vec<Value>, Vec<Measure>)>);

type Listed = (Vec<Value>, Vec<Measure>);
/// A rule, and true for its undecided elements.
type ListKey = (bool, String);

/// One list of the report: the violations or the undecided elements of one rule.
#[derive(Debug, Default)]
struct RuleList {
    count: usize,
    found: Vec<Listed>,
    last: Option<String>,
}

impl RuleList {
    /// The list grows no more. Contrast and touch must be whole. Another rule keeps what it has, so its old faults never stop the measure.
    fn end(&mut self, (_, rule): &ListKey) -> Result<(), Unread> {
        if check_of(rule).is_some() {
            return Err(Unread::AuditIsShort);
        }
        self.count = self.found.len();
        Ok(())
    }
}

/// The browser tool names the first ten elements of each list in the order of the page, and gives the count of all. So a longer list is read in parts, each with the elements after the last one that is named.
#[derive(Debug)]
pub struct AuditParts {
    lists: BTreeMap<ListKey, RuleList>,
    asked: Option<ListKey>,
}

impl AuditParts {
    pub fn read(text: &str) -> Result<Self, Unread> {
        let lists = lists(data(text)?)?;
        Ok(Self { lists, asked: None })
    }

    /// The elements of the next part as a CSS selector, or none when each list is whole.
    pub fn next_part(&mut self) -> Result<Option<String>, Unread> {
        for (key, list) in &mut self.lists {
            if list.found.len() == list.count {
                continue;
            }
            // No selector goes into a frame or a shadow tree, so the next part begins after an element of the page itself.
            match &list.last {
                Some(last) if list.found.len() < list.count => {
                    self.asked = Some(key.clone());
                    return Ok(Some(format!(
                        ":has(:is({last})) ~ *, :is({last}) ~ *, :is({last}) > *"
                    )));
                }
                _ => list.end(key)?,
            }
        }
        Ok(None)
    }

    /// The answer to a batch that audits only the elements of `next_part`.
    pub fn add(&mut self, text: &str) -> Result<(), Unread> {
        let answers: Vec<Answer<Value>> =
            serde_json::from_str(text).map_err(|_| Unread::AnswerForm)?;
        let [answer]: [Answer<Value>; 1] = answers.try_into().map_err(|_| Unread::AnswerForm)?;
        let told = answer.error.as_ref().and_then(Value::as_str);
        let is_end = told.is_some_and(|told| told.starts_with(NO_ELEMENT));
        let asked = self.asked.take().ok_or(Unread::AuditIsShort)?;
        let mut grows = false;
        let parts = if is_end {
            BTreeMap::new()
        } else {
            lists(data_of(answer)?)?
        };
        for (key, part) in parts {
            let Some(list) = self.lists.get_mut(&key) else {
                // A rule can judge an element in another way when it sees only a part of the page.
                check_of(&key.1).map_or(Ok(()), |_| Err(Unread::AuditIsShort))?;
                continue;
            };
            for one in part.found {
                if list.found.iter().all(|(target, _)| *target != one.0) {
                    list.found.push(one);
                    grows |= key == asked;
                }
            }
            if key == asked {
                list.last = part.last;
            }
        }
        match self.lists.get_mut(&asked) {
            Some(list) if !grows => list.end(&asked),
            _ => Ok(()),
        }
    }

    pub fn whole(self) -> Result<Audit, Unread> {
        let mut found = Vec::new();
        for list in self.lists.into_values() {
            if list.found.len() != list.count {
                return Err(Unread::AuditIsShort);
            }
            found.extend(list.found);
        }
        Ok(Audit(found))
    }
}

fn lists(audit: AuditData) -> Result<BTreeMap<ListKey, RuleList>, Unread> {
    if audit.counts.values().sum::<usize>() < AUDIT_RULES {
        return Err(Unread::AuditIsEmpty);
    }
    let mut lists = BTreeMap::new();
    for (rules, is_undecided) in [(audit.violations, false), (audit.incomplete, true)] {
        for rule in rules {
            let check = check_of(&rule.id);
            if check.is_none() && is_undecided {
                continue;
            }
            let list: &mut RuleList = lists.entry((is_undecided, rule.id.clone())).or_default();
            list.count += rule.node_count;
            for node in rule.nodes {
                if node.target.is_empty() {
                    return Err(Unread::AnswerForm);
                }
                let measures = match check {
                    None => vec![Measure::Broken(rule.id.clone())],
                    Some(check) if is_undecided => vec![Measure::Undecided(check)],
                    Some(check) => {
                        measures(check, node.failure_summary.as_deref().unwrap_or_default())?
                    }
                };
                if let [Value::String(target)] = node.target.as_slice() {
                    list.last = Some(target.clone());
                }
                list.found.push((node.target, measures));
            }
        }
    }
    Ok(lists)
}

impl Audit {
    pub fn read(text: &str) -> Result<Self, Unread> {
        AuditParts::read(text)?.whole()
    }

    /// The page script, with the addresses of the elements that it must name.
    pub fn script(&self) -> String {
        let targets: Vec<&Vec<Value>> = self.0.iter().map(|(target, _)| target).collect();
        page_script(&serde_json::json!(targets).to_string(), true)
    }
}

pub(crate) fn look_script() -> String {
    page_script("[]", false)
}

/// The page script that also names each element with its own digest.
pub(crate) fn elements_script() -> String {
    page_script("[]", true)
}

/// The box and the digest of each element that is shown, by its way.
pub(crate) fn elements(text: &str) -> Result<BTreeMap<String, String>, Unread> {
    let elements = page(text)?.elements;
    if elements.keys().all(|way| is_way(way)) {
        Ok(elements)
    } else {
        Err(Unread::ElementName)
    }
}

/// Measures the open page with long texts, and gives it its own words back after.
pub(crate) fn long_script() -> String {
    format!(
        "(async () => {{ const undo = {}(); try {{ return await {}; }} finally {{ undo(); }} }})()",
        as_value(LONG_SCRIPT),
        as_value(&resized_script())
    )
}

pub(crate) fn resized_script() -> String {
    page_script("null", false)
}

/// Names the elements of the open page and reads nothing else of it.
pub(crate) fn names_script() -> String {
    page_script("\"names\"", false)
}

fn page_script(targets: &str, is_listed: bool) -> String {
    // The targets hold text of the page, so they come last.
    PAGE_SCRIPT
        .replace("LAYOUT", &as_value(LAYOUT_SCRIPT))
        .replace("MORE_RULES", &as_value(BOXES_SCRIPT))
        .replace("IS_LISTED", if is_listed { "true" } else { "false" })
        .replace("TARGETS", targets)
}

/// The formatter ends a file with a semicolon and takes brackets away that the file alone does not need.
pub(super) fn as_value(script: &str) -> String {
    format!("({})", script.trim_end().trim_end_matches(';'))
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

/// A part that the pages of a site have in common. A page shows it when a person sees something in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shared {
    Header,
    Nav,
    Footer,
}

impl Shared {
    pub(crate) const ALL: [Self; 3] = [Self::Header, Self::Nav, Self::Footer];

    pub(crate) fn word(self) -> &'static str {
        match self {
            Shared::Header => "header",
            Shared::Nav => "navigation",
            Shared::Footer => "footer",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PageData {
    status: u16,
    origin: String,
    path: String,
    #[serde(default)]
    hash: String,
    width: u32,
    is_blank: bool,
    is_canvas: bool,
    look: String,
    parts: BTreeMap<String, Part>,
    shared: BTreeSet<Shared>,
    places: Vec<Option<PlaceData>>,
    overflow: Vec<OverflowData>,
    layout: Vec<Found>,
    /// The content of each object that was thrown or logged as an error.
    objects: Vec<String>,
    /// Each script, style and image that the page did not use, although it got it.
    refused: Vec<RefusedData>,
    /// In the view of failed data, the page has set a timer after the failure.
    #[serde(default)]
    may_ask_again: bool,
    #[serde(default, deserialize_with = "by_way")]
    elements: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedData {
    kind: String,
    /// `inline` for the text of the page itself.
    address: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceData {
    part: String,
    element: String,
    way: String,
    /// The element is in a frame of another site.
    #[serde(default, rename = "isForeign")]
    is_foreign: bool,
    /// The element is inert, or an open window holds it back.
    #[serde(default, rename = "isBehind")]
    is_behind: bool,
    /// What code reads of the contrast: 0 is good, a ratio times 100 is bad, and -1 means that it cannot tell.
    #[serde(default)]
    contrast: Option<i32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverflowData {
    part: String,
    element: String,
    way: String,
    pixels: u32,
}

/// One measured fault of an element, as a page script tells it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Found {
    part: String,
    element: String,
    way: String,
    rule: Rule,
    amount: u32,
}

impl Found {
    /// A fault of the whole page.
    pub(crate) fn screen(rule: Rule, amount: u32) -> Self {
        Self {
            part: PAGE.into(),
            element: WHOLE.into(),
            way: PAGE_BODY.into(),
            rule,
            amount,
        }
    }

    /// The same fault of the same element, whatever its amount.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        self.rule == other.rule && self.part == other.part && self.element == other.element
    }

    /// The address of the script that did the harm, when it is one of the app.
    pub(crate) fn with_script(mut self, script: &str) -> Self {
        if script.starts_with('/') && is_way(script) {
            script.clone_into(&mut self.way);
        }
        self
    }

    fn finding(self, resized: Option<u32>, ways: &mut BTreeMap<String, String>) -> Finding {
        if self.element != WHOLE || self.way != PAGE_BODY {
            ways.insert(place_key(&self.part, &self.element), self.way);
        }
        Finding {
            part: self.part,
            fault: Fault::Layout {
                element: self.element,
                rule: self.rule,
                amount: self.amount,
                resized,
            },
        }
    }
}

/// What the open page shows after a resize to another width.
pub struct Resized {
    width: u32,
    parts: BTreeMap<String, Part>,
    found: Vec<Found>,
}

impl Resized {
    pub fn read(text: &str, width: u32) -> Result<Self, Unread> {
        let page = page(text)?;
        if page.width != width {
            return Err(Unread::PageWidth(page.width));
        }
        let wide = page.overflow.into_iter().map(|one| Found {
            part: one.part,
            element: one.element,
            way: one.way,
            rule: Rule::Cut,
            amount: one.pixels,
        });
        Ok(Self {
            width,
            parts: page.parts,
            found: wide.chain(page.layout).collect(),
        })
    }

    pub fn is_clean(&self) -> bool {
        self.found.is_empty()
    }
}

impl Capture {
    /// A fault of another width counts for the screen of this capture.
    pub fn add(&mut self, resized: Resized) -> Result<(), Unread> {
        for (name, part) in resized.parts {
            // A part that only another width shows has no digest, so no other page can prove it old.
            let known = self.facts.measured.entry(name).or_insert(Part {
                print: Print::OwnContent,
                elements: BTreeSet::new(),
            });
            known.elements.extend(part.elements);
        }
        self.note_at(Some(resized.width), resized.found)
    }

    /// What stands past the screen only with long texts. What already stands past it without them is told once, as it is.
    pub fn add_long(&mut self, long: Resized) -> Result<(), Unread> {
        let wide: BTreeSet<&str> = self
            .facts
            .findings
            .iter()
            .filter_map(|finding| match &finding.fault {
                Fault::Overflow { element, .. } => Some(element.as_str()),
                Fault::Layout {
                    element,
                    rule: Rule::Cut,
                    ..
                } => Some(element.as_str()),
                _ => None,
            })
            .collect();
        let found: Vec<Found> = long
            .found
            .into_iter()
            .filter(|one| one.rule == Rule::Cut && !wide.contains(one.element.as_str()))
            .map(|one| Found {
                rule: Rule::LongCut,
                ..one
            })
            .collect();
        self.note(found)
    }

    /// Adds the faults that the page showed in time. One that a moment before told already counts once.
    pub(crate) fn note(&mut self, found: Vec<Found>) -> Result<(), Unread> {
        self.note_at(None, found)
    }

    fn note_at(&mut self, width: Option<u32>, found: Vec<Found>) -> Result<(), Unread> {
        for one in found {
            let known = self.facts.measured.entry(one.part.clone()).or_insert(Part {
                print: Print::OwnContent,
                elements: BTreeSet::new(),
            });
            known.elements.insert(one.element.clone());
            let finding = one.finding(width, &mut self.ways);
            if !self.facts.findings.iter().any(|old| old.is_same(&finding)) {
                self.facts.findings.push(finding);
            }
        }
        let are_names = self
            .facts
            .measured
            .iter()
            .flat_map(|(name, part)| std::iter::once(name).chain(&part.elements))
            .all(|name| is_name(name));
        let are_ways = self.ways.values().all(|way| is_way(way));
        (are_names && are_ways)
            .then_some(())
            .ok_or(Unread::ElementName)
    }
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

#[derive(Deserialize)]
struct RequestsData {
    requests: Vec<RequestData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RequestData {
    method: String,
    pub(crate) url: String,
    pub(crate) resource_type: String,
    mime_type: Option<String>,
    pub(crate) status: Option<u16>,
    error: Option<String>,
    headers: Option<Value>,
}

impl RequestData {
    /// Code that a router gets before anyone asks for its page.
    fn is_prefetch(&self) -> bool {
        let query = self.url.split_once('?').map_or("", |(_, query)| query);
        let asked = self.headers.as_ref().and_then(Value::as_object);
        query.split('&').any(|part| part.starts_with("_rsc="))
            || asked.is_some_and(|all| {
                all.iter().any(|(name, value)| {
                    let name = name.to_ascii_lowercase();
                    name == "next-router-prefetch"
                        || name.ends_with("purpose") && value.as_str() == Some("prefetch")
                })
            })
    }

    /// A data request is one that a script makes for what the page shows.
    fn is_data(&self) -> bool {
        matches!(self.resource_type.as_str(), "Fetch" | "XHR") && !self.is_prefetch()
    }

    /// The browser asks for an icon by itself and gives such a request no kind.
    fn is_icon(&self) -> bool {
        let path = self.url.split(['?', '#']).next().unwrap_or_default();
        self.resource_type == "Other"
            && [".ico", ".png", ".svg", ".webp"]
                .iter()
                .any(|end| path.to_ascii_lowercase().ends_with(end))
    }
}

fn by_way<'de, D: serde::Deserializer<'de>>(from: D) -> Result<BTreeMap<String, String>, D::Error> {
    let pairs: Vec<(String, String)> = Vec::deserialize(from)?;
    Ok(pairs.into_iter().collect())
}

/// The answers of the browser tool for one open page.
pub struct Answers<'a> {
    pub page: &'a str,
    pub console: &'a str,
    pub errors: &'a str,
    pub requests: &'a str,
}

/// The screen that was asked for. `origin` is the address of the app, with no slash at its end.
pub struct Asked<'a> {
    pub origin: &'a str,
    pub route: &'a str,
    /// The path of the route as a browser writes it.
    pub path: &'a str,
    pub state: Option<&'a str>,
    pub width: u32,
    /// The page is opened after a sign-in.
    pub is_signed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capture {
    pub facts: CaptureFacts,
    /// The digest of all that the page shows, its own content included.
    pub look: String,
    pub shared: BTreeSet<Shared>,
    /// The look when the last click of the state and each key after it do nothing.
    pub dead_look: Option<String>,
    /// The way from the page to each element with a finding, by `place_key`.
    pub ways: BTreeMap<String, String>,
    /// The box and the look of each element, by its way.
    pub shapes: Shapes,
    pub may_ask_again: bool,
    /// The hosts of the calls that the browser did not let out of this machine.
    pub blocked: BTreeSet<String>,
}

pub(crate) fn place_key(part: &str, element: &str) -> String {
    format!("{part} {element}")
}

/// A way holds names of elements and numbers, or the address of a request, and no text of the page.
pub(crate) fn is_way(text: &str) -> bool {
    let is_mark = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || " >:()*-".contains(c);
    let is_element = text.starts_with("body") && text.chars().all(is_mark);
    text.len() <= 4000 && (is_element || is_request(text))
}

/// A path of the app, or an address of another host. It has no query, which can hold a secret.
fn is_request(text: &str) -> bool {
    let path = match text.split_once("://") {
        Some(("http" | "https", rest)) => {
            let host = rest.split('/').next().unwrap_or_default();
            let is_host = |c: char| c.is_ascii_alphanumeric() || "-.:[]".contains(c);
            if host.is_empty() || !host.chars().all(is_host) {
                return false;
            }
            rest.strip_prefix(host).unwrap_or_default()
        }
        Some(_) => return false,
        None => text,
    };
    is_route(path) || path.is_empty() && text != path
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
    let told = messages(asked.origin, answers);
    let blocked = blocked(answers.requests).unwrap_or_default();
    let requests = requests(asked, answers.requests);
    let (page, mut errors, requests) = match (page, told, requests) {
        (Ok(page), Ok(errors), Ok(requests)) => (page, errors, requests),
        (page, told, requests) => {
            let all = [page.err(), told.err(), requests.err()];
            let all: BTreeSet<Unread> = all.into_iter().flatten().collect();
            return Err(all.into_iter().collect());
        }
    };
    let objects = page.objects.iter();
    let objects = objects.filter(|text| !is_of_blocked(text, !blocked.is_empty()));
    errors.extend(objects.map(|text| error(text, asked.origin)));
    let (requests, told) = requests;
    let own = page.refused.iter();
    let own = own.filter(|one| !blocked.contains_key(&one.address));
    let refused = refused(asked.origin, own, &told).map_err(|why| vec![why])?;
    errors.extend(requests.into_iter().chain(refused));
    let mut unread = BTreeSet::from_iter(visit_faults(asked, &page));
    let look = page.look;
    if !is_digest(&look) {
        unread.insert(Unread::AnswerForm);
    }
    let mut measured = page.parts;
    let mut findings = Vec::new();
    let shown = told.into_iter().filter(|(_, address)| is_request(address));
    let mut ways: BTreeMap<String, String> = shown
        .map(|(digest, address)| (place_key(CONSOLE, &digest), address))
        .collect();
    if page.places.len() != audit.0.len() {
        unread.insert(Unread::AnswerForm);
    }
    for (place, (_, measures)) in page.places.into_iter().zip(audit.0) {
        let Some(place) = place else {
            unread.insert(Unread::ElementIsGone);
            continue;
        };
        if place.is_foreign {
            continue;
        }
        let Some(part) = measured.get_mut(&place.part) else {
            unread.insert(Unread::AnswerForm);
            continue;
        };
        part.elements.insert(place.element.clone());
        ways.insert(place_key(&place.part, &place.element), place.way);
        let decided = measures
            .into_iter()
            .filter_map(|one| one.decided(place.contrast));
        for measure in decided {
            if place.is_behind && matches!(measure, Measure::Broken(_)) {
                continue;
            }
            let one = Finding {
                part: place.part.clone(),
                fault: measure.fault(place.element.clone()),
            };
            // What stands outside of the body has the name of the body, so two of them can be one.
            if !findings.iter().any(|old| one.is_same(old)) {
                findings.push(one);
            }
        }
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
    for one in page.layout {
        findings.push(one.finding(None, &mut ways));
    }
    let all: Vec<String> = errors.iter().map(|fault| format!("{fault:?}")).collect();
    measured.insert(
        CONSOLE.into(),
        Part {
            print: Print::Digest(sha256_hex(all.join("\n").as_bytes())),
            elements: BTreeSet::new(),
        },
    );
    findings.extend(errors.into_iter().map(|fault| Finding {
        part: CONSOLE.into(),
        fault,
    }));
    if !measured
        .iter()
        .flat_map(|(name, part)| std::iter::once(name).chain(&part.elements))
        .all(|name| is_name(name))
        || !ways
            .values()
            .chain(page.elements.keys())
            .all(|way| is_way(way))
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
        shared: page.shared,
        dead_look: None,
        ways,
        shapes: page.elements,
        may_ask_again: page.may_ask_again,
        blocked: blocked.into_values().collect(),
    })
}

/// A page that is not there is the only fault: the rest of the answer is about another page.
fn visit_faults(asked: &Asked<'_>, page: &PageData) -> Vec<Unread> {
    match page.status {
        200..=299 => {}
        status if is_error_page(asked.path, status) => {}
        404 | 410 => return vec![Unread::PageMissing],
        status => return vec![Unread::PageStatus(status)],
    }
    let mut faults = Vec::new();
    // An app can add a hash by itself, so it counts only where the route has one.
    let path = asked.path.split('#').next().unwrap_or_default();
    let hash = asked.path.strip_prefix(path).unwrap_or_default();
    let is_path = path_and_query(&page.path) == path_and_query(path);
    let is_hash = hash.is_empty() || page.hash == hash;
    if page.origin != asked.origin || !is_path || !is_hash {
        faults.push(Unread::PageMoved);
    }
    if page.is_canvas {
        faults.push(Unread::CanvasApp);
    }
    if page.is_blank {
        faults.push(Unread::PageBlank);
    }
    if page.width != asked.width {
        faults.push(Unread::PageWidth(page.width));
    }
    faults
}

/// The page that an app shows for a missing page or a fault has the status in its own name, such as `/404`.
fn is_error_page(path: &str, status: u16) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    matches!(status, 404 | 500) && without_end_slash(path) == format!("/{status}")
}

/// An app can take the end slash off a path, also when a query follows it.
fn path_and_query(address: &str) -> (&str, &str) {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    (without_end_slash(path), query)
}

fn without_end_slash(path: &str) -> &str {
    path.strip_suffix('/').unwrap_or(path)
}

/// Each different error, from the console and from the scripts.
fn messages(origin: &str, answers: &Answers<'_>) -> Result<BTreeSet<Fault>, Unread> {
    let console: ConsoleData = data(answers.console)?;
    let errors: ErrorsData = data(answers.errors)?;
    let has_blocked = !blocked(answers.requests)?.is_empty();
    Ok(console
        .messages
        .into_iter()
        .filter(|message| message.kind == "error")
        .map(|message| message.text)
        .chain(errors.errors.into_iter().map(|error| error.text))
        .filter(|text| !is_of_blocked(text, has_blocked))
        .map(|text| error(&text, origin))
        .collect())
}

fn error(text: &str, origin: &str) -> Fault {
    Fault::ConsoleError {
        digest: sha256_hex(steady(text, origin).as_bytes()),
    }
}

/// What the browser says of a call that goes to `NOWHERE`. No other call ends with it, because the pages get no other proxy.
const BLOCKED: &str = "net::ERR_PROXY_CONNECTION_FAILED";

/// The address of each call that the browser did not let out of this machine, with its host.
pub(crate) fn blocked(requests: &str) -> Result<BTreeMap<String, String>, Unread> {
    let own = sent(requests)?.into_iter().filter(|one| {
        one.error
            .as_deref()
            .is_some_and(|why| why.starts_with(BLOCKED))
    });
    Ok(own
        .filter_map(|one| {
            let host = url::Url::parse(&one.url).ok()?.host_str()?.to_owned();
            Some((one.url, host))
        })
        .collect())
}

/// Whether an error only says that a blocked call failed. The words of `fetch` name no address, so they count only on a page with such a call, and only as the whole sentence of the browser at the end of the first line.
fn is_of_blocked(text: &str, has_blocked: bool) -> bool {
    const FAILED: [&str; 2] = ["Failed to fetch", "Network Error"];
    let line = text.lines().next().unwrap_or_default().trim_end();
    // A browser can name the host after the sentence.
    let line = line
        .strip_suffix(')')
        .and_then(|line| line.rsplit_once(" ("))
        .filter(|(_, host)| !host.contains(' '))
        .map_or(line, |(line, _)| line);
    let is_sentence = |words: &&str| {
        line.strip_suffix(*words)
            .is_some_and(|before| before.is_empty() || before.ends_with(": "))
    };
    text.contains(BLOCKED) || has_blocked && FAILED.iter().any(is_sentence)
}

pub(crate) fn sent(answer: &str) -> Result<Vec<RequestData>, Unread> {
    Ok(data::<RequestsData>(answer)?.requests)
}

/// True when the page asked for data with a script, so it has a time before the data.
pub(crate) fn asks_data(requests: &str) -> Result<bool, Unread> {
    let told: RequestsData = data(requests)?;
    Ok(told.requests.iter().any(RequestData::is_data))
}

/// Each different request of the page that failed, and its address by its digest. The page itself ends a request without a status, so that is no fault.
fn requests(
    asked: &Asked<'_>,
    answer: &str,
) -> Result<(BTreeSet<Fault>, BTreeMap<String, String>), Unread> {
    let origin = asked.origin;
    let told: RequestsData = data(answer)?;
    let mut addresses = BTreeMap::new();
    let own = told.requests.into_iter().filter(|one| !one.is_prefetch());
    let failed = own.filter_map(|request| {
        let kind = match request.resource_type.as_str() {
            "Script" => RequestKind::Script,
            "Stylesheet" => RequestKind::Stylesheet,
            "Image" => RequestKind::Image,
            "Font" => RequestKind::Font,
            "Document" => RequestKind::Page,
            _ if request.is_icon() => RequestKind::Image,
            _ => RequestKind::Data,
        };
        let status = request.status.unwrap_or_default();
        let kind = match (kind, status) {
            (RequestKind::Data, 401) if !asked.is_signed => RequestKind::SignedOut,
            _ => kind,
        };
        // An app often answers with its start page when a file is missing.
        let is_page = matches!(kind, RequestKind::Script | RequestKind::Stylesheet)
            && request.mime_type.as_deref() == Some("text/html");
        let is_lost = status == 0
            && request.error.as_deref().is_some_and(|why| {
                !why.starts_with("net::ERR_ABORTED") && !why.starts_with(BLOCKED)
            });
        let is_own = matches!(kind, RequestKind::Page)
            && is_error_page(asked.path, status)
            && without_end_slash(&short_address(&request.url, origin))
                == without_end_slash(&short_address(asked.path, origin));
        if is_own || status < 400 && !is_page && !is_lost {
            return None;
        }
        let address = short_address(&request.url, origin);
        let text = format!("{} {address} {kind:?} {status}", request.method);
        let digest = sha256_hex(text.as_bytes());
        addresses.insert(digest.clone(), address);
        Some(Fault::FailedRequest {
            digest,
            kind,
            status,
        })
    });
    let failed = failed.collect();
    Ok((failed, addresses))
}

/// Whether the page has no answer yet to a request that can change what it shows. Until then the tool names neither a status nor an error.
/// The end of the request for the script of a worker is never told, so `workers` names their addresses.
pub(crate) fn waiting(answer: &str, workers: &[String]) -> Result<(usize, bool), Unread> {
    let told: RequestsData = data(answer)?;
    let is_open = told.requests.iter().any(|request| {
        let kinds = ["Document", "Script", "Stylesheet", "Fetch", "XHR"];
        kinds.contains(&request.resource_type.as_str())
            && request.status.is_none()
            && request.error.is_none()
            && !workers.contains(&request.url)
    });
    Ok((told.requests.len(), is_open))
}

/// The answer to `WORKERS_SCRIPT`.
pub(crate) fn workers(answer: &str) -> Result<Vec<String>, Unread> {
    let told: EvalData = data(answer)?;
    serde_json::from_str(&told.result).map_err(|_| Unread::AnswerForm)
}

/// The address without the one of the app and without a query.
fn short_address(address: &str, origin: &str) -> String {
    let address = address.replace(origin, "");
    let address = address.split(['?', '#']).next().unwrap_or_default();
    address.to_owned()
}

/// A file counts once, and not when its request failed already. Each text of the page itself counts.
fn refused<'a>(
    origin: &str,
    all: impl Iterator<Item = &'a RefusedData>,
    told: &BTreeMap<String, String>,
) -> Result<BTreeSet<Fault>, Unread> {
    let mut texts: BTreeMap<RequestKind, usize> = BTreeMap::new();
    let mut found = BTreeSet::new();
    for one in all {
        let kind = match one.kind.as_str() {
            "script" => RequestKind::Script,
            "stylesheet" => RequestKind::Stylesheet,
            "image" => RequestKind::Image,
            "font" => RequestKind::Font,
            "data" => RequestKind::Data,
            _ => return Err(Unread::AnswerForm),
        };
        let place = match one.address.split_once(':') {
            None => {
                let count = texts.entry(kind).or_default();
                *count += 1;
                format!("{} {count}", one.address)
            }
            Some(("http" | "https", _)) => short_address(&one.address, origin),
            Some((other, _)) => other.to_owned(),
        };
        if !told.values().any(|address| *address == place) {
            found.insert(Fault::FailedRequest {
                digest: sha256_hex(format!("refused {place} {kind:?}").as_bytes()),
                kind,
                status: 0,
            });
        }
    }
    Ok(found)
}

/// The error without the address of the app, without stack lines and without places in a file, as these differ between two builds.
fn steady(text: &str, origin: &str) -> String {
    let text = text.replace(origin, "");
    let lines = text.lines().map(str::trim);
    let kept: Vec<String> = lines
        .filter(|line| !is_stack_line(line))
        .map(without_places)
        .collect();
    kept.join("\n")
}

/// Such as `at run (/app.js:4:115)`, `at /app.js:4:115` or `at new Promise (<anonymous>)`.
fn is_stack_line(line: &str) -> bool {
    let Some(place) = line.strip_prefix("at ") else {
        return false;
    };
    let place = place.strip_suffix(')').unwrap_or(place);
    let mut parts = place.rsplitn(3, ':');
    let is_number = |part: Option<&str>| {
        part.is_some_and(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    };
    place.ends_with("(<anonymous>")
        || place.ends_with("(native code")
        || (is_number(parts.next()) && is_number(parts.next()) && parts.next().is_some())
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

/// The last word is a file of a web page, such as `/app.js`. A host such as `db.local` is none.
fn ends_with_file(text: &str) -> bool {
    const ENDINGS: [&str; 14] = [
        "astro", "cjs", "css", "cts", "htm", "html", "js", "jsx", "mjs", "mts", "svelte", "ts",
        "tsx", "vue",
    ];
    let is_edge = |c: char| c.is_whitespace() || "()\"'`/".contains(c);
    // No file name is longer, and a long line with no space would be read again at each of its marks.
    const LONGEST: usize = 256;
    let end = text.chars().rev().take(LONGEST);
    let word: Vec<char> = end.take_while(|c| !is_edge(*c)).collect();
    let word: String = word.into_iter().rev().collect();
    let word = word.split(['?', '#']).next().unwrap_or_default();
    word.rsplit_once('.')
        .is_some_and(|(name, end)| !name.is_empty() && ENDINGS.contains(&end))
}
