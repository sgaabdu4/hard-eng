use crate::forms;
use crate::tools::sha256_hex;
use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeOwned, Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::num::NonZeroU32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reply {
    findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub diff: Option<String>,
    /// The mark that stands only at the end of the brief.
    pub end: Option<String>,
    pub reply: Reply,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    point: Option<NonZeroU32>,
    place: Place,
    other_places: Vec<Place>,
    kind: Kind,
    claim: String,
    trigger: String,
    remedy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    file: String,
    line: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    MustFix,
    WorthFixing,
}

impl Reply {
    pub fn new(findings: Vec<Finding>) -> Reply {
        Reply { findings }
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub fn from_json(text: &str) -> Result<Reply, Fault> {
        from_text::<RawReply, Reply>(text)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

impl Answer {
    pub fn from_json(text: &str) -> Result<Answer, Fault> {
        from_text::<RawAnswer, Answer>(text)
    }
}

impl Finding {
    pub fn new(
        point: Option<NonZeroU32>,
        place: Place,
        other_places: Vec<Place>,
        kind: Kind,
        claim: String,
        trigger: String,
        remedy: String,
    ) -> Result<Finding, Fault> {
        Ok(Finding {
            point,
            place,
            other_places,
            kind,
            claim: told("claim", claim)?,
            trigger: told("trigger", trigger)?,
            remedy: told("remedy", remedy)?,
        })
    }

    pub fn point(&self) -> Option<NonZeroU32> {
        self.point
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    pub fn other_places(&self) -> &[Place] {
        &self.other_places
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn claim(&self) -> &str {
        &self.claim
    }

    pub fn trigger(&self) -> &str {
        &self.trigger
    }

    pub fn remedy(&self) -> &str {
        &self.remedy
    }
}

impl Place {
    pub fn new(file: String, line: Option<NonZeroU32>) -> Result<Place, Fault> {
        plain_path(&file)?;
        Ok(Place { file, line })
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn line(&self) -> Option<NonZeroU32> {
        self.line
    }
}

impl Decline {
    pub fn from_json(text: &str) -> Result<Decline, Fault> {
        from_text::<RawDecline, Decline>(text)
    }

    pub fn new(point: NonZeroU32, reason: String) -> Result<Decline, Fault> {
        Ok(Decline {
            point,
            reason: told("reason", reason)?,
        })
    }

    pub fn point(&self) -> NonZeroU32 {
        self.point
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }
}

fn plain_path(file: &str) -> Result<(), Fault> {
    if forms::is_path(file) {
        Ok(())
    } else {
        Err(Fault::BadPath)
    }
}

fn told(field: &'static str, text: String) -> Result<String, Fault> {
    if forms::told_faults(&text).is_empty() {
        Ok(text)
    } else {
        Err(Fault::BadText(field))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReply {
    findings: Vec<Object<RawFinding>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnswer {
    diff: Option<String>,
    end: Option<String>,
    findings: Vec<Object<RawFinding>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFinding {
    point: Option<NonZeroU32>,
    place: Object<RawPlace>,
    #[serde(default)]
    other_places: Vec<Object<RawPlace>>,
    #[serde(with = "RawKind")]
    kind: Kind,
    claim: String,
    trigger: String,
    remedy: String,
}

#[derive(Deserialize)]
#[serde(remote = "Kind", rename_all = "snake_case")]
enum RawKind {
    MustFix,
    WorthFixing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlace {
    file: String,
    line: Option<NonZeroU32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDecline {
    point: NonZeroU32,
    reason: String,
}

impl TryFrom<RawReply> for Reply {
    type Error = Fault;

    fn try_from(raw: RawReply) -> Result<Reply, Fault> {
        built(raw.findings).map(Reply::new)
    }
}

impl TryFrom<RawAnswer> for Answer {
    type Error = Fault;

    fn try_from(raw: RawAnswer) -> Result<Answer, Fault> {
        Ok(Answer {
            diff: raw.diff,
            end: raw.end,
            reply: built(raw.findings).map(Reply::new)?,
        })
    }
}

impl TryFrom<RawFinding> for Finding {
    type Error = Fault;

    fn try_from(raw: RawFinding) -> Result<Finding, Fault> {
        Finding::new(
            raw.point,
            raw.place.0.try_into()?,
            built(raw.other_places)?,
            raw.kind,
            raw.claim,
            raw.trigger,
            raw.remedy,
        )
    }
}

impl TryFrom<RawPlace> for Place {
    type Error = Fault;

    fn try_from(raw: RawPlace) -> Result<Place, Fault> {
        Place::new(raw.file, raw.line)
    }
}

impl TryFrom<RawDecline> for Decline {
    type Error = Fault;

    fn try_from(raw: RawDecline) -> Result<Decline, Fault> {
        Decline::new(raw.point, raw.reason)
    }
}

fn built<Raw, T: TryFrom<Raw, Error = Fault>>(list: Vec<Object<Raw>>) -> Result<Vec<T>, Fault> {
    list.into_iter().map(|Object(raw)| raw.try_into()).collect()
}

impl<'de> Deserialize<'de> for Reply {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Reply, D::Error> {
        checked::<D, RawReply, Reply>(from)
    }
}

impl<'de> Deserialize<'de> for Finding {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Finding, D::Error> {
        checked::<D, RawFinding, Finding>(from)
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Place, D::Error> {
        checked::<D, RawPlace, Place>(from)
    }
}

impl<'de> Deserialize<'de> for Decline {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Decline, D::Error> {
        checked::<D, RawDecline, Decline>(from)
    }
}

/// The error text of the JSON library repeats input, so no door passes it on.
fn checked<'de, D, Raw, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    Raw: Deserialize<'de>,
    T: TryFrom<Raw, Error = Fault>,
{
    let raw = Object::<Raw>::deserialize(from).map_err(|_| Fault::BadShape);
    raw.and_then(|Object(raw)| raw.try_into())
        .map_err(Error::custom)
}

/// Only this door gives the fault as a value; an error of serde holds a text.
fn from_text<Raw, T>(text: &str) -> Result<T, Fault>
where
    Raw: DeserializeOwned,
    T: TryFrom<Raw, Error = Fault>,
{
    let Object(raw) = serde_json::from_str(text).map_err(|_| Fault::BadShape)?;
    T::try_from(raw)
}

/// A derived reader also takes a list of values for a struct, so `[[]]` would read as a reply with no finding.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_map(ObjectVisitor(PhantomData)).map(Object)
    }
}

struct ObjectVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
    type Value = T;

    fn expecting(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
        T::deserialize(MapAccessDeserializer::new(map))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Read(Reply),
    Carried,
    Declined(Decline),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    entries: Vec<Recorded>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Recorded {
    Read { findings: Vec<Numbered> },
    Carried {},
    Declined { decline: Decline },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Numbered {
    number: NonZeroU32,
    finding: Finding,
}

/// Line numbers are those of the head that the newest read round saw; a file with no changed line still has its entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    pub branch: BTreeSet<NonZeroU32>,
    pub repair: BTreeSet<NonZeroU32>,
}

/// A file with no state was never in the change; `Left` was in it at an earlier read round, not at the newest one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    Changed(Changed),
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decline {
    point: NonZeroU32,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    pub history: History,
    pub files: BTreeMap<String, FileState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub step: Step,
    pub origins: Origins,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub number: NonZeroU32,
    pub finding: Finding,
    pub open: bool,
}

impl Point {
    pub fn blocks(&self) -> bool {
        self.open && self.finding.kind == Kind::MustFix
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Clean,
    Repair,
    ChangeApproach { files: BTreeSet<String> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Origins {
    pub repair: usize,
    pub first_change: usize,
    pub base: usize,
    pub no_place: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    BadText(&'static str),
    BadPath,
    BadShape,
    NoRound,
    CarriedAfterOpen,
    LaterStateInFirstRound,
    UnknownPoint(NonZeroU32),
    DeclinedPoint(NonZeroU32),
    ClosedPoint(NonZeroU32),
    PointNamedTwice(NonZeroU32),
    DeclineOfUnknownPoint(NonZeroU32),
    HistoryDamaged,
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let sentence = match self {
            Fault::BadText(field) => {
                return write!(
                    out,
                    "the {field} needs an ASCII letter or digit, and no control character but a tab or a line end"
                );
            }
            Fault::BadPath => "a file name is not a plain ASCII path from the repository root",
            Fault::BadShape => "the input does not have the expected JSON shape",
            Fault::NoRound => "no review round is recorded",
            Fault::CarriedAfterOpen => {
                "a carried result follows a round with an open must-fix point"
            }
            Fault::LaterStateInFirstRound => {
                "the first round has repair lines or a file that left the change"
            }
            Fault::UnknownPoint(_) => "a finding names a point that does not exist",
            Fault::DeclinedPoint(_) => "the named point is already declined",
            Fault::ClosedPoint(_) => "the named point is already closed",
            Fault::PointNamedTwice(_) => "two findings of one reply name the same point",
            Fault::DeclineOfUnknownPoint(_) => "a decline names a point that does not exist",
            Fault::HistoryDamaged => "the history is damaged",
        };
        out.write_str(sentence)
    }
}

impl std::error::Error for Fault {}

impl History {
    pub fn from_json(text: &str) -> Result<History, Fault> {
        from_text::<RawHistory, History>(text)
    }

    pub fn add(&mut self, entry: Entry) -> Result<(), Fault> {
        let recorded = match entry {
            Entry::Read(reply) => Recorded::Read {
                findings: self.numbered(reply)?,
            },
            Entry::Carried => {
                let newest = self.rounds().next_back().ok_or(Fault::NoRound)?;
                if self.points(newest).iter().any(Point::blocks) {
                    return Err(Fault::CarriedAfterOpen);
                }
                Recorded::Carried {}
            }
            Entry::Declined(decline) => {
                self.check_open(decline.point, Fault::DeclineOfUnknownPoint)?;
                Recorded::Declined { decline }
            }
        };
        self.entries.push(recorded);
        Ok(())
    }

    fn numbered(&self, reply: Reply) -> Result<Vec<Numbered>, Fault> {
        let mut given = self.given();
        let mut round = vec![];
        for finding in reply.findings {
            let number = match finding.point {
                Some(number) => {
                    self.check_open(number, Fault::UnknownPoint)?;
                    if holds(&round, number) {
                        return Err(Fault::PointNamedTwice(number));
                    }
                    number
                }
                None => {
                    let next = NonZeroU32::MIN.saturating_add(given);
                    given = next.get();
                    next
                }
            };
            round.push(Numbered { number, finding });
        }
        Ok(round)
    }

    fn check_open(
        &self,
        number: NonZeroU32,
        unknown: fn(NonZeroU32) -> Fault,
    ) -> Result<(), Fault> {
        let newest = self.rounds().next_back().unwrap_or_default();
        if number.get() > self.given() {
            Err(unknown(number))
        } else if self.declined(number) {
            Err(Fault::DeclinedPoint(number))
        } else if !holds(newest, number) {
            Err(Fault::ClosedPoint(number))
        } else {
            Ok(())
        }
    }

    fn rounds(&self) -> impl DoubleEndedIterator<Item = &[Numbered]> {
        self.entries.iter().filter_map(|entry| match entry {
            Recorded::Read { findings } => Some(findings.as_slice()),
            Recorded::Carried {} | Recorded::Declined { .. } => None,
        })
    }

    /// Each entry of the other history stands at the start of this one.
    pub(crate) fn goes_on_from(&self, other: &History) -> bool {
        self.entries.starts_with(&other.entries)
    }

    /// How many rounds have a must-fix point that no reason declined.
    pub(crate) fn blocked_rounds(&self) -> usize {
        let blocked = |round: &&[Numbered]| self.points(round).iter().any(Point::blocks);
        self.rounds().filter(blocked).count()
    }

    fn given(&self) -> u32 {
        let numbers = self.rounds().flatten().map(|held| held.number.get());
        numbers.max().unwrap_or(0)
    }

    fn declined(&self, number: NonZeroU32) -> bool {
        self.entries.iter().any(|entry| match entry {
            Recorded::Declined { decline } => decline.point == number,
            Recorded::Read { .. } | Recorded::Carried {} => false,
        })
    }

    /// Each decline with the newest finding of its point, in the order of the declines.
    pub fn declines(&self) -> Vec<(&Finding, &Decline)> {
        let finding = |number| {
            let mut told = self.rounds().rev().flatten();
            told.find(|held| held.number == number)
        };
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                Recorded::Declined { decline } => Some((&finding(decline.point)?.finding, decline)),
                Recorded::Read { .. } | Recorded::Carried {} => None,
            })
            .collect()
    }

    /// The must-fix points that an earlier round gave and the newest one no longer has, each in its last words.
    pub fn repaired(&self) -> Vec<Point> {
        let mut rounds = self.rounds().rev();
        let newest = rounds.next().unwrap_or_default();
        let mut found: Vec<Point> = Vec::new();
        for held in rounds.flatten() {
            let number = held.number;
            let is_told = holds(newest, number) || found.iter().any(|one| one.number == number);
            if held.finding.kind == Kind::MustFix && !is_told && !self.declined(number) {
                let finding = held.finding.clone();
                found.push(Point {
                    number,
                    finding,
                    open: false,
                });
            }
        }
        found.sort_by_key(|point| point.number);
        found
    }

    fn points(&self, round: &[Numbered]) -> Vec<Point> {
        round
            .iter()
            .map(|held| Point {
                number: held.number,
                finding: held.finding.clone(),
                open: !self.declined(held.number),
            })
            .collect()
    }

    fn digest(&self) -> Result<String, serde_json::Error> {
        serde_json::to_vec(&self.entries).map(|bytes| sha256_hex(&bytes))
    }
}

fn holds(round: &[Numbered], number: NonZeroU32) -> bool {
    round.iter().any(|held| held.number == number)
}

impl From<Recorded> for Entry {
    fn from(recorded: Recorded) -> Entry {
        match recorded {
            Recorded::Read { findings } => Entry::Read(Reply::new(
                findings.into_iter().map(|held| held.finding).collect(),
            )),
            Recorded::Carried {} => Entry::Carried,
            Recorded::Declined { decline } => Entry::Declined(decline),
        }
    }
}

#[derive(Serialize)]
struct SavedHistory<'a> {
    digest: String,
    entries: &'a [Recorded],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHistory {
    digest: String,
    entries: Vec<Object<RawRecorded>>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum RawRecorded {
    Read { findings: Vec<Object<RawNumbered>> },
    Carried {},
    Declined { decline: Object<RawDecline> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNumbered {
    number: NonZeroU32,
    finding: Object<RawFinding>,
}

impl TryFrom<RawRecorded> for Recorded {
    type Error = Fault;

    fn try_from(raw: RawRecorded) -> Result<Recorded, Fault> {
        Ok(match raw {
            RawRecorded::Read { findings } => Recorded::Read {
                findings: built(findings)?,
            },
            RawRecorded::Carried {} => Recorded::Carried {},
            RawRecorded::Declined { decline } => Recorded::Declined {
                decline: decline.0.try_into()?,
            },
        })
    }
}

impl TryFrom<RawNumbered> for Numbered {
    type Error = Fault;

    fn try_from(raw: RawNumbered) -> Result<Numbered, Fault> {
        Ok(Numbered {
            number: raw.number,
            finding: raw.finding.0.try_into()?,
        })
    }
}

impl TryFrom<RawHistory> for History {
    type Error = Fault;

    fn try_from(raw: RawHistory) -> Result<History, Fault> {
        replayed(&built(raw.entries)?, &raw.digest).ok_or(Fault::HistoryDamaged)
    }
}

impl Serialize for History {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        SavedHistory {
            digest: self.digest().map_err(<S::Error as ser::Error>::custom)?,
            entries: &self.entries,
        }
        .serialize(to)
    }
}

impl<'de> Deserialize<'de> for History {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<History, D::Error> {
        checked::<D, RawHistory, History>(from)
    }
}

/// `add` records no refused entry, so the compare finds one; a lost last entry or clean round shows only in the digest.
fn replayed(entries: &[Recorded], digest: &str) -> Option<History> {
    let mut history = History::default();
    for entry in entries {
        let _ = history.add(entry.clone().into());
    }
    let same = history.entries == entries && history.digest().ok()? == digest;
    same.then_some(history)
}

pub fn decide(input: &Loop) -> Result<Decision, Fault> {
    let history = &input.history;
    let mut read = history.rounds().rev().map(|round| history.points(round));
    let newest = read.next().ok_or(Fault::NoRound)?;
    let before = read.next();
    for file in input.files.keys() {
        plain_path(file)?;
    }
    if before.is_none() && input.files.values().any(is_later) {
        return Err(Fault::LaterStateInFirstRound);
    }
    let files: BTreeSet<String> = blocking_files(&before.unwrap_or_default())
        .intersection(&blocking_files(&newest))
        .filter(|file| input.files.get(**file) != Some(&FileState::Left))
        .map(|file| file.to_string())
        .collect();
    let step = if !newest.iter().any(Point::blocks) {
        Step::Clean
    } else if files.is_empty() {
        Step::Repair
    } else {
        Step::ChangeApproach { files }
    };
    Ok(Decision {
        step,
        origins: origins(&newest, &input.files),
        points: newest,
    })
}

fn blocking_files(points: &[Point]) -> BTreeSet<&str> {
    let findings = points.iter().filter(|point| point.blocks());
    findings
        .flat_map(|Point { finding, .. }| {
            std::iter::once(&finding.place).chain(&finding.other_places)
        })
        .map(|place| place.file.as_str())
        .collect()
}

fn is_later(file: &FileState) -> bool {
    match file {
        FileState::Changed(lines) => !lines.repair.is_empty(),
        FileState::Left => true,
    }
}

fn origins(newest: &[Point], files: &BTreeMap<String, FileState>) -> Origins {
    let mut counts = Origins::default();
    for Point { finding, .. } in newest {
        let Finding { place, kind, .. } = finding;
        if *kind == Kind::WorthFixing {
            continue;
        }
        let changed = match files.get(&place.file) {
            Some(FileState::Changed(lines)) => Some(lines),
            Some(FileState::Left) | None => None,
        };
        let class = match place.line {
            None => &mut counts.no_place,
            Some(line) if changed.is_some_and(|lines| lines.repair.contains(&line)) => {
                &mut counts.repair
            }
            Some(line) if changed.is_some_and(|lines| lines.branch.contains(&line)) => {
                &mut counts.first_change
            }
            Some(_) => &mut counts.base,
        };
        *class += 1;
    }
    counts
}
