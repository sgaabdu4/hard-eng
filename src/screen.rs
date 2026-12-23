use crate::forms::{is_digest, is_name, is_path};
use std::collections::{BTreeMap, BTreeSet};

const CONTRAST_RANGE: std::ops::RangeInclusive<u32> = 100..=2100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub head: Vec<CaptureFacts>,
    pub base: Vec<CaptureFacts>,
    /// The parts whose source the change edits.
    pub edited: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureFacts {
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
    /// Every element that the capture measured, by its part.
    pub measured: BTreeMap<String, BTreeSet<String>>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub part: String,
    pub fault: Fault,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
            Fault::ConsoleError { digest } => (digest, Kind::ConsoleError),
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
            Fault::Undecided { .. } | Fault::ConsoleError { .. } => 0,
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
    EditedPart(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Route,
    State,
    Width,
    MeasuredPart(usize),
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
        for (at, part) in facts.edited.iter().enumerate() {
            if !is_name(part) {
                refused.push(Refused {
                    place: Place::EditedPart(at),
                    why: Why::Form,
                });
            }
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
        let mut are_measured_good = true;
        for (at, (part, elements)) in facts.measured.iter().enumerate() {
            if !is_name(part) {
                refuse(Field::MeasuredPart(at), Why::Form);
                are_measured_good = false;
            }
            for (element, name) in elements.iter().enumerate() {
                if !is_name(name) {
                    refuse(Field::MeasuredElement { part: at, element }, Why::Form);
                    are_measured_good = false;
                }
            }
        }
        judge_findings(side, capture, facts, are_measured_good, refused);
    }
}

fn judge_findings(
    side: Side,
    capture: usize,
    facts: &CaptureFacts,
    are_measured_good: bool,
    refused: &mut Vec<Refused>,
) {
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
            Fault::ConsoleError { digest } => (is_digest(digest), FindingField::Digest),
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
            | Fault::ConsoleError { .. } => true,
        };
        if !is_amount {
            refuse(FindingField::Amount, Why::Amount);
        }
        if is_part && is_named {
            if !seen.insert(finding.key()) {
                refuse(FindingField::Whole, Why::Repeated);
            }
            if are_measured_good && !has_measured(facts, finding) {
                refuse(FindingField::Whole, Why::NotMeasured);
            }
        }
    }
}

/// A page address without a host. A character outside the path form is `%XX`.
pub(crate) fn is_route(text: &str) -> bool {
    text.strip_prefix('/')
        .is_some_and(|path| path.is_empty() || is_path(path))
}

fn has_measured(capture: &CaptureFacts, finding: &Finding) -> bool {
    let (part, name, kind) = finding.key();
    capture
        .measured
        .get(part)
        .is_some_and(|elements| kind == Kind::ConsoleError || elements.contains(name))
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
    /// Only other pages show the element at the base, and the change edits its part.
    EditedPart,
    /// Only other pages show the element at the base, and they do not agree.
    PagesDisagree,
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
    capture: &'a CaptureFacts,
    harms: BTreeMap<Key<'a>, i64>,
}

impl<'a> Base<'a> {
    fn new(capture: &'a CaptureFacts) -> Self {
        let harms = capture
            .findings
            .iter()
            .map(|finding| (finding.key(), finding.harm()))
            .collect();
        Self { capture, harms }
    }

    fn is_at(&self, head: &CaptureFacts, state: Option<&String>) -> bool {
        self.capture.route == head.route
            && self.capture.width == head.width
            && self.capture.state.as_ref() == state
    }

    /// How the base shows the element of a head finding, and nothing when it does not show it.
    fn read(&self, finding: &Finding) -> Option<Reading> {
        has_measured(self.capture, finding).then(|| match self.harms.get(&finding.key()) {
            None => Reading::Clean,
            Some(harm) if *harm < finding.harm() => Reading::Better,
            Some(_) => Reading::Same,
        })
    }
}

/// Every finding at the head is in exactly one list.
pub fn judge(screens: &Screens) -> Judged {
    let facts = &screens.0;
    let base: Vec<Base<'_>> = facts.base.iter().map(Base::new).collect();
    let mut judged = Judged {
        new: Vec::new(),
        old: Vec::new(),
    };
    for capture in &facts.head {
        let near = near(&base, capture);
        let others: Vec<&Base<'_>> = base
            .iter()
            .filter(|one| one.capture.width == capture.width)
            .collect();
        for finding in &capture.findings {
            let cause = match near.and_then(|one| one.read(finding)) {
                Some(reading) => cause_of(reading),
                None => cause_elsewhere(&others, finding, facts.edited.contains(&finding.part)),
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

/// The base capture of the same screen. A state that the base does not have is compared with the plain page.
fn near<'a, 'b>(base: &'b [Base<'a>], head: &CaptureFacts) -> Option<&'b Base<'a>> {
    let at = |state| base.iter().find(|one| one.is_at(head, state));
    at(head.state.as_ref()).or_else(|| at(None))
}

fn cause_of(reading: Reading) -> Option<Cause> {
    match reading {
        Reading::Clean => Some(Cause::CleanAtBase),
        Reading::Better => Some(Cause::WorseThanBase),
        Reading::Same => None,
    }
}

fn cause_elsewhere(others: &[&Base<'_>], finding: &Finding, is_edited: bool) -> Option<Cause> {
    let mut readings = others.iter().filter_map(|one| one.read(finding));
    let Some(first) = readings.next() else {
        return Some(Cause::NotAtBase);
    };
    if is_edited {
        Some(Cause::EditedPart)
    } else if readings.any(|reading| reading != first) {
        Some(Cause::PagesDisagree)
    } else {
        cause_of(first)
    }
}
