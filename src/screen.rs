use crate::forms::{is_digest, is_name, is_path};
pub use crate::screen_layout::Rule;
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
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
    /// The element breaks another rule of the audit.
    Audit { element: String, rule: String },
    /// A measure of the standing page. `resized` is the width that the open page was resized to before it.
    Layout {
        element: String,
        rule: Rule,
        amount: u32,
        resized: Option<u32>,
    },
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
    /// A request for data that gets 401 on a page with no sign-in, such as the question who is signed in.
    SignedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Check {
    Contrast,
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind<'a> {
    Overflow,
    Contrast,
    TouchSize,
    TouchSpace,
    Undecided(Check),
    Audit(&'a str),
    Layout(Rule, Option<u32>),
    ConsoleError,
}

type Key<'a> = (&'a str, &'a str, Kind<'a>);

impl Finding {
    fn key(&self) -> Key<'_> {
        let (name, kind) = match &self.fault {
            Fault::Overflow { element, .. } => (element, Kind::Overflow),
            Fault::Contrast { element, .. } => (element, Kind::Contrast),
            Fault::TouchSize { element, .. } => (element, Kind::TouchSize),
            Fault::TouchSpace { element, .. } => (element, Kind::TouchSpace),
            Fault::Undecided { element, check } => (element, Kind::Undecided(*check)),
            Fault::Audit { element, rule } => (element, Kind::Audit(rule)),
            Fault::Layout {
                element,
                rule,
                resized,
                ..
            } => (element, Kind::Layout(*rule, *resized)),
            Fault::ConsoleError { digest } | Fault::FailedRequest { digest, .. } => {
                (digest, Kind::ConsoleError)
            }
        };
        (&self.part, name, kind)
    }

    /// The same element with the same rule, so the judge would count it twice.
    pub(crate) fn is_same(&self, other: &Finding) -> bool {
        self.key() == other.key()
    }

    /// A part that stood elsewhere while the page opened.
    pub(crate) fn is_jump(&self) -> bool {
        matches!(
            self.fault,
            Fault::Layout {
                rule: Rule::OpenJump,
                ..
            }
        )
    }

    /// A part that came or changed after the first view and so can move others.
    fn is_push(&self) -> bool {
        matches!(
            self.fault,
            Fault::Layout {
                rule: Rule::LateControl | Rule::ChangedHeading,
                ..
            }
        )
    }

    /// Told to the person and never blocks.
    fn is_told(&self) -> bool {
        matches!(self.fault, Fault::Layout { rule, .. } if rule.is_told())
    }

    fn weight(&self) -> Option<i64> {
        let is_weight = matches!(
            self.fault,
            Fault::Layout {
                rule: Rule::ScriptWeight,
                ..
            }
        );
        is_weight.then(|| self.harm())
    }

    fn is_signed_out(&self) -> bool {
        matches!(
            self.fault,
            Fault::FailedRequest {
                kind: RequestKind::SignedOut,
                ..
            }
        )
    }

    /// A contrast that neither the audit nor the page script could tell.
    pub(crate) fn is_unchecked(&self) -> bool {
        matches!(
            self.fault,
            Fault::Layout {
                rule: Rule::ContrastUnchecked,
                ..
            }
        )
    }

    /// A page that asks for a sign-in, so what lies behind it is another page.
    pub(crate) fn is_sign_in_page(&self) -> bool {
        matches!(
            self.fault,
            Fault::Layout {
                rule: Rule::SignInPage,
                ..
            }
        )
    }

    /// A larger number is a worse fault.
    fn harm(&self) -> i64 {
        match self.fault {
            Fault::Overflow { pixels, .. } => i64::from(pixels),
            Fault::Layout { amount, .. } => i64::from(amount),
            Fault::Contrast { ratio, .. } => -i64::from(ratio),
            Fault::TouchSize { pixels, .. } | Fault::TouchSpace { pixels, .. } => {
                -i64::from(pixels)
            }
            Fault::Undecided { .. }
            | Fault::Audit { .. }
            | Fault::ConsoleError { .. }
            | Fault::FailedRequest { .. } => 0,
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
        let is_route = is_address(&facts.route);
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
            | Fault::Undecided { element, .. }
            | Fault::Layout { element, .. } => (is_name(element), FindingField::Element),
            Fault::Audit { element, rule } => {
                (is_name(element) && is_name(rule), FindingField::Element)
            }
            Fault::ConsoleError { digest } | Fault::FailedRequest { digest, .. } => {
                (is_digest(digest), FindingField::Digest)
            }
        };
        if !is_named {
            refuse(field, Why::Form);
        }
        let is_amount = match finding.fault {
            Fault::Overflow { pixels: amount, .. } | Fault::Layout { amount, .. } => amount > 0,
            Fault::Contrast { ratio, .. } => CONTRAST_RANGE.contains(&ratio),
            Fault::TouchSize { .. }
            | Fault::TouchSpace { .. }
            | Fault::Undecided { .. }
            | Fault::Audit { .. }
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

/// The path of an address, and its query and hash with their marks. A hash starts with `#/`, as routers in the browser write it: a `#` alone can stand in the name of a folder.
pub(crate) fn split_address(text: &str) -> (&str, &str) {
    let path = text.split('?').next().unwrap_or_default();
    let path = path.split_once("#/").map_or(path, |(path, _)| path);
    (path, text.strip_prefix(path).unwrap_or_default())
}

/// A route, with or without a query and a hash. So two views of one page are two screens.
pub(crate) fn is_address(text: &str) -> bool {
    let (path, rest) = split_address(text);
    let is_end = |c: char| c.is_ascii_alphanumeric() || "-._~!$&()*+,;=:@/?%#".contains(c);
    is_route(path) && !matches!(rest, "?" | "#") && rest.chars().all(is_end)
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
    told: Vec<Seen>,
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
    /// The same finding at the base, when the head only makes it worse.
    pub was: Option<Finding>,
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

    pub fn told(&self) -> &[Seen] {
        &self.told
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

/// A fault at the base of an element that the head does not show, and that no head fault stands for yet.
type Gone<'a> = Vec<(Key<'a>, i64)>;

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
    fn weight(&self) -> i64 {
        let mut all = self.facts.findings.iter().filter_map(Finding::weight);
        all.next().unwrap_or_default()
    }

    fn gone(&self, head: &CaptureFacts, used: &BTreeSet<Key<'a>>) -> Gone<'a> {
        let faults = self.facts.findings.iter();
        let gone = faults.filter(|one| !has_measured(head, one) && !used.contains(&one.key()));
        gone.map(|one| (one.key(), one.harm())).collect()
    }

    /// How the base shows the element of a head finding, and nothing when it does not show it.
    fn read(&self, finding: &Finding) -> Option<Reading> {
        has_measured(self.facts, finding).then(|| match self.harms.get(&finding.key()) {
            None => Reading::Clean,
            Some(harm) if *harm < finding.harm() => Reading::Better,
            Some(_) => Reading::Same,
        })
    }

    /// The head findings that the base has on an equal element, whatever its number: an equal element that comes before moves the numbers. Each base finding stands for one of them, the worst first. The second set names those base findings.
    fn matched<'h>(&self, head: &'h CaptureFacts) -> (BTreeSet<Key<'h>>, BTreeSet<Key<'a>>) {
        let mut left: BTreeMap<Key<'_>, Vec<(i64, bool, Key<'a>)>> = BTreeMap::new();
        for finding in &self.facts.findings {
            let key = finding.key();
            if key.2 != Kind::ConsoleError {
                let is_gone = !has_measured(head, finding);
                let all = left.entry(unnumbered(key)).or_default();
                all.push((finding.harm(), is_gone, key));
            }
        }
        left.values_mut().for_each(|all| all.sort_unstable());
        let mut open: Vec<_> = head
            .findings
            .iter()
            .map(|one| (one.harm(), one.key()))
            .collect();
        open.sort_unstable_by(|one, other| other.cmp(one));
        let (mut old, mut used) = (BTreeSet::new(), BTreeSet::new());
        for (harm, key) in open {
            let Some(all) = left.get_mut(&unnumbered(key)) else {
                continue;
            };
            // The least one that is as bad leaves the worse ones for worse faults.
            if let Some(at) = all.iter().position(|one| one.0 >= harm) {
                used.insert(all.remove(at).2);
                old.insert(key);
            }
        }
        (old, used)
    }
}

/// The page script writes `li-0123456789abcdef` for the first element of a name and `li-0123456789abcdef-2` for the second.
fn unnumbered(key: Key<'_>) -> Key<'_> {
    let (part, element, kind) = key;
    let is_digest_end = |text: &str| {
        let end = text.rsplit('-').next().unwrap_or_default();
        end.len() == 16 && end.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let name = element
        .rsplit_once('-')
        .filter(|(name, number)| {
            is_digest_end(name) && number.len() < 16 && number.bytes().all(|b| b.is_ascii_digit())
        })
        .map_or(element, |(name, _)| name);
    (part, name, kind)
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

/// How much more script a page may load than at the base, in 1000 bytes before compression.
const MORE_SCRIPT: i64 = 250;

/// Every finding at the head is in one list at most: the weight of a page counts only when it grew.
pub fn judge(screens: &Screens) -> Judged {
    let facts = &screens.0;
    let base = Base::new(facts);
    let mut judged = Judged {
        new: Vec::new(),
        old: Vec::new(),
        told: Vec::new(),
    };
    for capture in &facts.head {
        let near = base.near(capture);
        let (old, used) = near.map(|one| one.matched(capture)).unwrap_or_default();
        let mut gone = near
            .filter(|one| one.facts.state == capture.state)
            .map(|one| one.gone(capture, &used))
            .unwrap_or_default();
        for finding in &capture.findings {
            if let Some(weight) = finding.weight()
                && near
                    .filter(|one| one.facts.state == capture.state)
                    .is_none_or(|one| weight - one.weight() <= MORE_SCRIPT)
            {
                continue;
            }
            let cause = match near.and_then(|one| one.read(finding)) {
                _ if old.contains(&finding.key()) => None,
                // The base fault of this number stands for another head fault.
                Some(Reading::Same) if finding.key().2 != Kind::ConsoleError => {
                    Some(Cause::CleanAtBase)
                }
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
            if finding.is_told() || near.is_none() && finding.is_signed_out() {
                judged.told.push(seen);
                continue;
            }
            match cause {
                Some(cause) => {
                    let was = near
                        .filter(|_| cause == Cause::WorseThanBase)
                        .and_then(|one| one.facts.findings.iter().find(|old| old.is_same(finding)))
                        .cloned();
                    judged.new.push(New { seen, cause, was });
                }
                None => judged.old.push(seen),
            }
        }
    }
    // A library in the shared script weighs on each page, so the page that grew most stands for all.
    let grown = judged.new.iter().filter_map(|one| {
        let old = one.was.as_ref().and_then(Finding::weight);
        Some(one.seen.finding.weight()? - old.unwrap_or_default())
    });
    if let Some(most) = grown.max() {
        let mut is_told = false;
        judged.new.retain(|one| {
            let old = one.was.as_ref().and_then(Finding::weight);
            let weight = one.seen.finding.weight();
            weight.is_none_or(|weight| {
                weight - old.unwrap_or_default() == most && !std::mem::replace(&mut is_told, true)
            })
        });
    }
    // A new control that comes late, or a heading that gets other words, is told as the cause of what it moved.
    let place = |seen: &Seen| (seen.route.clone(), seen.state.clone(), seen.width);
    let causes = judged.new.iter().filter(|one| one.seen.finding.is_push());
    let causes: BTreeSet<_> = causes.map(|one| place(&one.seen)).collect();
    judged
        .new
        .retain(|one| !one.seen.finding.is_jump() || !causes.contains(&place(&one.seen)));
    judged.new.sort_unstable();
    judged.old.sort_unstable();
    judged.told.sort_unstable();
    judged
}

/// An element with other words has another name, and a part with another label or place has too. The old fault is then that of an element that is gone: the same one in another part, or one of its tag in its part. Each one that is gone counts one time.
fn is_renamed(gone: &mut Gone<'_>, finding: &Finding) -> bool {
    let now @ (part, element, kind) = finding.key();
    let (harm, Some(tagged)) = (finding.harm(), tag(element)) else {
        return false;
    };
    let is_moved = |(old, was): &(Key<'_>, i64)| {
        unnumbered(*old).1 == unnumbered(now).1 && old.2 == kind && *was >= harm
    };
    let is_reworded = |(old, was): &(Key<'_>, i64)| {
        old.0 == part && tag(old.1) == Some(tagged) && old.2 == kind && *was == harm
    };
    let at = gone.iter().position(is_moved);
    let at = at.or_else(|| gone.iter().position(is_reworded));
    at.map(|at| gone.swap_remove(at)).is_some()
}

fn cause_of(reading: Reading) -> Option<Cause> {
    match reading {
        Reading::Clean => Some(Cause::CleanAtBase),
        Reading::Better => Some(Cause::WorseThanBase),
        Reading::Same => None,
    }
}

/// The width that showed the fault.
fn shown_at(seen: &Seen) -> u32 {
    match seen.finding.fault {
        Fault::Layout {
            resized: Some(width),
            ..
        } => width,
        _ => seen.width,
    }
}

/// One fault for all widths that show it: the finding with the most harm, and the widths.
pub(crate) fn by_fault<'a, T>(
    all: impl IntoIterator<Item = &'a T>,
    seen: impl Fn(&'a T) -> &'a Seen,
) -> Vec<(&'a T, BTreeSet<u32>)> {
    let mut found = BTreeMap::new();
    for one in all {
        let shown = seen(one);
        let (part, element, kind) = shown.finding.key();
        let kind = match kind {
            Kind::Layout(rule, _) => Kind::Layout(rule, None),
            other => other,
        };
        let key = (&shown.route, &shown.state, part, element, kind);
        let (worst, widths) = found.entry(key).or_insert_with(|| (one, BTreeSet::new()));
        widths.insert(shown_at(shown));
        if shown.finding.harm() > seen(worst).finding.harm() {
            *worst = one;
        }
    }
    found.into_values().collect()
}

/// The widths as a line names them.
pub(crate) fn width_list(widths: &BTreeSet<u32>) -> String {
    let all: Vec<String> = widths.iter().map(ToString::to_string).collect();
    all.join(", ")
}
