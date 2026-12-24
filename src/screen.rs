use crate::forms::{is_digest, is_name, is_path};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const CONTRAST_RANGE: std::ops::RangeInclusive<u32> = 100..=2100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub head: Vec<CaptureFacts>,
    pub base: Vec<CaptureFacts>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureFacts {
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
    /// Every element that the capture measured, by its part.
    pub measured: BTreeMap<String, Part>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub print: Print,
    pub elements: BTreeSet<String>,
}

/// What tells whether a part is the same in two captures of one page.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Print {
    /// The digest of all that the page shows of the part: its elements, texts, styles and sizes.
    Digest(String),
    /// The part holds content that the page script cannot see, such as a frame.
    Hidden,
    /// The content of this page alone. No other page shares it.
    OwnContent,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub part: String,
    pub fault: Fault,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Fault {
    /// The pixels past the edge of the element's box.
    Overflow { element: String, pixels: u32 },
    /// The ratio times 100.
    Contrast { element: String, ratio: u32 },
    /// The smaller side of the touch target.
    TouchSize { element: String, pixels: u32 },
    /// The free circle around the touch target.
    TouchSpace { element: String, pixels: u32 },
    /// The audit could not decide this check, so it proves nothing.
    Undecided { element: String, check: Check },
    /// The digest of the message. The part is the script that raised it.
    ConsoleError { digest: String },
    /// The digest of the address and the result. The status is 0 when no answer came.
    FailedRequest {
        digest: String,
        kind: RequestKind,
        status: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum RequestKind {
    Script,
    Stylesheet,
    Image,
    Font,
    Page,
    Data,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Check {
    Contrast,
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Overflow,
    Contrast,
    TouchSize,
    TouchSpace,
    Undecided(Check),
    ConsoleError,
}

type Key<'a> = (&'a str, &'a str, Kind);

impl Finding {
    fn key(&self) -> Key<'_> {
        let (name, kind) = match &self.fault {
            Fault::Overflow { element, .. } => (element, Kind::Overflow),
            Fault::Contrast { element, .. } => (element, Kind::Contrast),
            Fault::TouchSize { element, .. } => (element, Kind::TouchSize),
            Fault::TouchSpace { element, .. } => (element, Kind::TouchSpace),
            Fault::Undecided { element, check } => (element, Kind::Undecided(*check)),
            Fault::ConsoleError { digest } | Fault::FailedRequest { digest, .. } => {
                (digest, Kind::ConsoleError)
            }
        };
        (&self.part, name, kind)
    }

    /// A larger number is a worse fault.
    fn harm(&self) -> i64 {
        match self.fault {
            Fault::Overflow { pixels, .. } => i64::from(pixels),
            Fault::Contrast { ratio, .. } => -i64::from(ratio),
            Fault::TouchSize { pixels, .. } | Fault::TouchSpace { pixels, .. } => {
                -i64::from(pixels)
            }
            Fault::Undecided { .. } | Fault::ConsoleError { .. } | Fault::FailedRequest { .. } => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Head,
    Base,
}

/// The place of a refused fact. The numbers count from 0, in the order of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    HeadCaptures,
    Capture {
        side: Side,
        capture: usize,
        field: Field,
    },
    Finding {
        side: Side,
        capture: usize,
        finding: usize,
        field: FindingField,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Route,
    State,
    Width,
    MeasuredPart(usize),
    MeasuredPrint(usize),
    MeasuredElement { part: usize, element: usize },
    Whole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingField {
    Part,
    Element,
    Digest,
    Amount,
    Whole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Missing,
    Form,
    Amount,
    Repeated,
    NotMeasured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Refused {
    pub place: Place,
    pub why: Why,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screens(Facts);

impl Screens {
    pub fn new(facts: &Facts) -> Result<Self, Vec<Refused>> {
        let mut refused = Vec::new();
        if facts.head.is_empty() {
            refused.push(Refused {
                place: Place::HeadCaptures,
                why: Why::Missing,
            });
        }
        for (side, captures) in [(Side::Head, &facts.head), (Side::Base, &facts.base)] {
            judge_captures(side, captures, &mut refused);
        }
        refused.sort_unstable();
        if refused.is_empty() {
            Ok(Self(facts.clone()))
        } else {
            Err(refused)
        }
    }
}

fn judge_captures(side: Side, captures: &[CaptureFacts], refused: &mut Vec<Refused>) {
    let mut seen = BTreeSet::new();
    for (capture, facts) in captures.iter().enumerate() {
        let mut refuse = |field, why| {
            let place = Place::Capture {
                side,
                capture,
                field,
            };
            refused.push(Refused { place, why });
        };
        let is_route = is_route(&facts.route);
        let is_state = facts.state.as_deref().is_none_or(is_name);
        for (is_good, field, why) in [
            (is_route, Field::Route, Why::Form),
            (is_state, Field::State, Why::Form),
            (facts.width > 0, Field::Width, Why::Amount),
        ] {
            if !is_good {
                refuse(field, why);
            }
        }
        if is_route
            && is_state
            && facts.width > 0
            && !seen.insert((&facts.route, &facts.state, facts.width))
        {
            refuse(Field::Whole, Why::Repeated);
        }
        for (at, (name, part)) in facts.measured.iter().enumerate() {
            if !is_name(name) {
                refuse(Field::MeasuredPart(at), Why::Form);
            }
            if matches!(&part.print, Print::Digest(digest) if !is_digest(digest)) {
                refuse(Field::MeasuredPrint(at), Why::Form);
            }
            for (element, name) in part.elements.iter().enumerate() {
                if !is_name(name) {
                    refuse(Field::MeasuredElement { part: at, element }, Why::Form);
                }
            }
        }
        judge_findings(side, capture, facts, refused);
    }
}

fn judge_findings(side: Side, capture: usize, facts: &CaptureFacts, refused: &mut Vec<Refused>) {
    let mut seen = BTreeSet::new();
    for (at, finding) in facts.findings.iter().enumerate() {
        let mut refuse = |field, why| {
            let place = Place::Finding {
                side,
                capture,
                finding: at,
                field,
            };
            refused.push(Refused { place, why });
        };
        let is_part = is_name(&finding.part);
        if !is_part {
            refuse(FindingField::Part, Why::Form);
        }
        let (is_named, field) = match &finding.fault {
            Fault::Overflow { element, .. }
            | Fault::Contrast { element, .. }
            | Fault::TouchSize { element, .. }
            | Fault::TouchSpace { element, .. }
            | Fault::Undecided { element, .. } => (is_name(element), FindingField::Element),
            Fault::ConsoleError { digest } | Fault::FailedRequest { digest, .. } => {
                (is_digest(digest), FindingField::Digest)
            }
        };
        if !is_named {
            refuse(field, Why::Form);
        }
        let is_amount = match finding.fault {
            Fault::Overflow { pixels, .. } => pixels > 0,
            Fault::Contrast { ratio, .. } => CONTRAST_RANGE.contains(&ratio),
            Fault::TouchSize { .. }
            | Fault::TouchSpace { .. }
            | Fault::Undecided { .. }
            | Fault::ConsoleError { .. }
            | Fault::FailedRequest { .. } => true,
        };
        if !is_amount {
            refuse(FindingField::Amount, Why::Amount);
        }
        if is_part && is_named {
            if !seen.insert(finding.key()) {
                refuse(FindingField::Whole, Why::Repeated);
            }
            if !has_measured(facts, finding) {
                refuse(FindingField::Whole, Why::NotMeasured);
            }
        }
    }
}

/// A page address without a host, with or without `/` at its end. A character outside the path form is `%XX`.
pub(crate) fn is_route(text: &str) -> bool {
    text == "/"
        || text
            .strip_prefix('/')
            .map(|path| path.strip_suffix('/').unwrap_or(path))
            .is_some_and(is_path)
}

fn has_measured(capture: &CaptureFacts, finding: &Finding) -> bool {
    let (part, name, kind) = finding.key();
    capture
        .measured
        .get(part)
        .is_some_and(|part| kind == Kind::ConsoleError || part.elements.contains(name))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    new: Vec<New>,
    old: Vec<Seen>,
}

/// A finding at the head, with the capture that shows it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seen {
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
    pub finding: Finding,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct New {
    pub seen: Seen,
    pub cause: Cause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    /// The base shows the element without this fault.
    CleanAtBase,
    /// The base shows the same fault with a smaller harm.
    WorseThanBase,
    /// No base capture that counts shows the element.
    NotAtBase,
    /// Only other captures show the element at the base, and they do not agree.
    PagesDisagree,
    /// Other captures show the fault at the base, but a page of both apps shows the part changed.
    EditedPart,
    /// Other captures show the fault at the base, but no page of both apps shows the part.
    NoCommonPage,
    /// Other captures show the fault at the base, but no unchanged page shows the part with this look.
    PageLook,
    /// Other captures show the fault at the base, but the part holds content that no digest covers.
    HiddenContent,
    /// Other captures show the fault at the base, but in their own content.
    OwnContent,
}

impl Judged {
    pub fn new_findings(&self) -> &[New] {
        &self.new
    }

    pub fn old_findings(&self) -> &[Seen] {
        &self.old
    }

    pub fn blocks(&self) -> bool {
        !self.new.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Clean,
    Better,
    Same,
}

struct Base<'a> {
    screens: BTreeMap<Screen<'a>, Capture<'a>>,
    /// All base captures of one width together, by width and part.
    shared: BTreeMap<(u32, &'a str), Shared<'a>>,
}

struct Capture<'a> {
    facts: &'a CaptureFacts,
    harms: BTreeMap<Key<'a>, i64>,
}

#[derive(Default)]
struct Shared<'a> {
    captures: usize,
    elements: BTreeMap<&'a str, usize>,
    harms: BTreeMap<Key<'a>, Harms>,
    doubts: BTreeSet<Cause>,
    unchanged: BTreeSet<&'a str>,
}

struct Harms {
    captures: usize,
    least: i64,
    most: i64,
}

impl<'a> Base<'a> {
    fn new(facts: &'a Facts) -> Self {
        let mut base = Self {
            screens: BTreeMap::new(),
            shared: BTreeMap::new(),
        };
        for capture in &facts.base {
            let harms: BTreeMap<_, _> = capture
                .findings
                .iter()
                .map(|finding| (finding.key(), finding.harm()))
                .collect();
            for (name, part) in &capture.measured {
                let shared = base.shared.entry((capture.width, name)).or_default();
                shared.captures += 1;
                for element in &part.elements {
                    *shared.elements.entry(element).or_default() += 1;
                }
            }
            for (key, harm) in &harms {
                let shared = base.shared.entry((capture.width, key.0)).or_default();
                let seen = shared.harms.entry(*key).or_insert(Harms {
                    captures: 0,
                    least: *harm,
                    most: *harm,
                });
                seen.captures += 1;
                seen.least = seen.least.min(*harm);
                seen.most = seen.most.max(*harm);
            }
            let facts = capture;
            base.screens
                .insert(screen(capture), Capture { facts, harms });
        }
        for head in &facts.head {
            let Some(same) = base.screens.get(&screen(head)) else {
                continue;
            };
            for (name, part) in &head.measured {
                // A page that only gains or loses the part tells nothing about the part itself.
                if let Some(old) = same.facts.measured.get(name) {
                    let shared = base.shared.entry((head.width, name)).or_default();
                    shared.compare(&part.print, &old.print);
                }
            }
        }
        base
    }

    /// The base capture of the same screen. A state that the base does not have is compared with the plain page.
    fn near(&self, head: &'a CaptureFacts) -> Option<&Capture<'a>> {
        self.screens
            .get(&screen(head))
            .or_else(|| self.screens.get(&(&head.route, None, head.width)))
    }

    fn elsewhere(&self, head: &CaptureFacts, finding: &Finding) -> Option<Cause> {
        let shared = self.shared.get(&(head.width, finding.part.as_str()));
        match shared {
            Some(shared) => shared
                .cause(finding)
                .or_else(|| shared.doubt(&head.measured.get(&finding.part)?.print)),
            None => Some(Cause::NotAtBase),
        }
    }
}

/// The faults at the base of elements that the head does not show: part, tag, kind and harm.
type Gone<'a> = Vec<(&'a str, &'a str, Kind, i64)>;

/// The tag in the name of an element. The rest of the name is a digest of its words.
fn tag(element: &str) -> Option<&str> {
    let starts = element.match_indices('-').map(|(at, _)| at);
    let is_name = |at: &usize| {
        let digest = element.as_bytes().get(at + 1..at + 17);
        digest.is_some_and(|digest| digest.iter().all(u8::is_ascii_hexdigit))
    };
    starts
        .into_iter()
        .find(is_name)
        .and_then(|at| element.get(..at))
}

impl<'a> Capture<'a> {
    fn gone(&self, head: &CaptureFacts) -> Gone<'a> {
        let faults = self.facts.findings.iter();
        let gone = faults.filter(|finding| !has_measured(head, finding));
        gone.filter_map(renamed).collect()
    }
}

fn renamed(finding: &Finding) -> Option<(&str, &str, Kind, i64)> {
    let (part, element, kind) = finding.key();
    Some((part, tag(element)?, kind, finding.harm()))
}

impl Capture<'_> {
    /// How the base shows the element of a head finding, and nothing when it does not show it.
    fn read(&self, finding: &Finding) -> Option<Reading> {
        has_measured(self.facts, finding).then(|| match self.harms.get(&finding.key()) {
            None => Reading::Clean,
            Some(harm) if *harm < finding.harm() => Reading::Better,
            Some(_) => Reading::Same,
        })
    }
}

impl<'a> Shared<'a> {
    fn compare(&mut self, head: &'a Print, base: &'a Print) {
        match [head, base] {
            [Print::OwnContent, _] | [_, Print::OwnContent] => {
                self.doubts.insert(Cause::OwnContent);
            }
            [Print::Hidden, _] | [_, Print::Hidden] => {
                self.doubts.insert(Cause::HiddenContent);
            }
            [Print::Digest(head), Print::Digest(base)] if head == base => {
                self.unchanged.insert(head);
            }
            [Print::Digest(_), Print::Digest(_)] => {
                self.doubts.insert(Cause::EditedPart);
            }
        }
    }

    /// Nothing when each capture that shows the element has the fault, and none has less harm.
    fn cause(&self, finding: &Finding) -> Option<Cause> {
        let key = finding.key();
        let shows = match key.2 {
            Kind::ConsoleError => self.captures,
            _ => self.elements.get(key.1).copied().unwrap_or_default(),
        };
        if shows == 0 {
            return Some(Cause::NotAtBase);
        }
        let Some(harms) = self.harms.get(&key) else {
            return Some(Cause::CleanAtBase);
        };
        let harm = finding.harm();
        if harms.captures == shows && harms.least >= harm {
            None
        } else if harms.captures == shows && harms.most < harm {
            Some(Cause::WorseThanBase)
        } else {
            Some(Cause::PagesDisagree)
        }
    }

    /// Why the change can have made a fault of this part, and nothing when each page of both apps shows
    /// the part unchanged and one of them shows it with the same look.
    fn doubt(&self, shown: &Print) -> Option<Cause> {
        let look = match shown {
            Print::OwnContent => return Some(Cause::OwnContent),
            Print::Hidden => return Some(Cause::HiddenContent),
            Print::Digest(look) => look,
        };
        if let Some(doubt) = self.doubts.first() {
            Some(*doubt)
        } else if self.unchanged.is_empty() {
            Some(Cause::NoCommonPage)
        } else {
            (!self.unchanged.contains(look.as_str())).then_some(Cause::PageLook)
        }
    }
}

type Screen<'a> = (&'a str, Option<&'a str>, u32);

fn screen(capture: &CaptureFacts) -> Screen<'_> {
    (&capture.route, capture.state.as_deref(), capture.width)
}

/// Every finding at the head is in exactly one list.
pub fn judge(screens: &Screens) -> Judged {
    let facts = &screens.0;
    let base = Base::new(facts);
    let mut judged = Judged {
        new: Vec::new(),
        old: Vec::new(),
    };
    for capture in &facts.head {
        let near = base.near(capture);
        let mut gone = near
            .filter(|one| one.facts.state == capture.state)
            .map(|one| one.gone(capture))
            .unwrap_or_default();
        for finding in &capture.findings {
            let cause = match near.and_then(|one| one.read(finding)) {
                Some(reading) => cause_of(reading),
                None => base
                    .elsewhere(capture, finding)
                    .filter(|_| !is_renamed(&mut gone, finding)),
            };
            let seen = Seen {
                route: capture.route.clone(),
                state: capture.state.clone(),
                width: capture.width,
                finding: finding.clone(),
            };
            match cause {
                Some(cause) => judged.new.push(New { seen, cause }),
                None => judged.old.push(seen),
            }
        }
    }
    judged.new.sort_unstable();
    judged.old.sort_unstable();
    judged
}

/// An element with other words has another name. It has an old fault when one element of its tag is gone with the same fault, and each one that is gone counts one time.
fn is_renamed(gone: &mut Gone<'_>, finding: &Finding) -> bool {
    let now = renamed(finding);
    let at = gone.iter().position(|one| Some(*one) == now);
    at.map(|at| gone.swap_remove(at)).is_some()
}

fn cause_of(reading: Reading) -> Option<Cause> {
    match reading {
        Reading::Clean => Some(Cause::CleanAtBase),
        Reading::Better => Some(Cause::WorseThanBase),
        Reading::Same => None,
    }
}
