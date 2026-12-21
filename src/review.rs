use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::num::NonZeroU32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reply {
    findings: Vec<Finding>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

    pub fn from_json(text: &str) -> Result<Reply, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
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
    let plain = file.trim() == file
        && !file.contains(|c: char| c.is_control() || c == '\\')
        && !file.split('/').any(|part| matches!(part, "" | "." | ".."));
    if plain {
        Ok(())
    } else {
        Err(Fault::BadPath(file.into()))
    }
}

fn told(field: &'static str, text: String) -> Result<String, Fault> {
    let hidden = |c: char| c.is_control() && c != '\n' && c != '\t';
    if text.contains(char::is_alphanumeric) && !text.contains(hidden) {
        Ok(text)
    } else {
        Err(Fault::BadText(field))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReply {
    findings: Vec<Finding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFinding {
    point: Option<NonZeroU32>,
    place: Place,
    #[serde(default)]
    other_places: Vec<Place>,
    kind: Kind,
    claim: String,
    trigger: String,
    remedy: String,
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

impl<'de> Deserialize<'de> for Reply {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Reply, D::Error> {
        checked(from, |raw: RawReply| Ok(Reply::new(raw.findings)))
    }
}

impl<'de> Deserialize<'de> for Finding {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Finding, D::Error> {
        checked(from, |raw: RawFinding| {
            Finding::new(
                raw.point,
                raw.place,
                raw.other_places,
                raw.kind,
                raw.claim,
                raw.trigger,
                raw.remedy,
            )
        })
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Place, D::Error> {
        checked(from, |raw: RawPlace| Place::new(raw.file, raw.line))
    }
}

impl<'de> Deserialize<'de> for Decline {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Decline, D::Error> {
        checked(from, |raw: RawDecline| Decline::new(raw.point, raw.reason))
    }
}

/// A derived reader also takes a list of values for a struct, so `[[]]` would read as a reply with no finding.
fn checked<'de, D, Raw, T>(
    from: D,
    build: impl FnOnce(Raw) -> Result<T, Fault>,
) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    Raw: Deserialize<'de>,
{
    let raw = from.deserialize_map(ObjectVisitor(PhantomData))?;
    build(raw).map_err(Error::custom)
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

/// Line numbers are those of the head that the newest read round saw; a file with no changed line still has its entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    pub branch: BTreeSet<NonZeroU32>,
    pub repair: BTreeSet<NonZeroU32>,
}

/// A file with no state was never in the change; `Left` was in it at an earlier read round and is not in it now.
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
    pub history: Vec<Entry>,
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
    BadPath(String),
    NoRound,
    CarriedAfterOpen,
    RepairInFirstRound,
    UnknownPoint(NonZeroU32),
    DeclinedPoint(NonZeroU32),
    ClosedPoint(NonZeroU32),
    PointNamedTwice(NonZeroU32),
    DeclineOfUnknownPoint(NonZeroU32),
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Fault::BadText(field) => write!(
                out,
                "the {field} needs a letter or a digit, and no control character but a line feed or a tab"
            ),
            Fault::BadPath(path) => write!(
                out,
                "the file name {path:?} is not a plain path from the repository root"
            ),
            other => write!(out, "{other:?}"),
        }
    }
}

impl std::error::Error for Fault {}

type Round<'a> = Vec<(NonZeroU32, &'a Finding)>;

#[derive(Default)]
struct Ledger<'a> {
    rounds: Vec<Round<'a>>,
    given: u32,
    declined: BTreeSet<NonZeroU32>,
}

impl<'a> Ledger<'a> {
    fn read(&mut self, reply: &'a Reply) -> Result<(), Fault> {
        let known = self.given;
        let mut round = Round::new();
        for finding in &reply.findings {
            let number = match finding.point {
                Some(number) => {
                    self.open(number, known, Fault::UnknownPoint)?;
                    if holds(&round, number) {
                        return Err(Fault::PointNamedTwice(number));
                    }
                    number
                }
                None => {
                    let next = NonZeroU32::MIN.saturating_add(self.given);
                    self.given += 1;
                    next
                }
            };
            round.push((number, finding));
        }
        self.rounds.push(round);
        Ok(())
    }

    fn open(
        &self,
        number: NonZeroU32,
        known: u32,
        unknown: fn(NonZeroU32) -> Fault,
    ) -> Result<(), Fault> {
        if number.get() > known {
            Err(unknown(number))
        } else if self.declined.contains(&number) {
            Err(Fault::DeclinedPoint(number))
        } else if !self.rounds.last().is_some_and(|last| holds(last, number)) {
            Err(Fault::ClosedPoint(number))
        } else {
            Ok(())
        }
    }

    fn carried(&self) -> Result<(), Fault> {
        let newest = self.rounds.last().ok_or(Fault::NoRound)?;
        if self.open_files(newest).is_empty() {
            Ok(())
        } else {
            Err(Fault::CarriedAfterOpen)
        }
    }

    fn decline(&mut self, decline: &Decline) -> Result<(), Fault> {
        self.open(decline.point, self.given, Fault::DeclineOfUnknownPoint)?;
        self.declined.insert(decline.point);
        Ok(())
    }

    fn open_files(&self, round: &Round<'a>) -> BTreeSet<&'a str> {
        round
            .iter()
            .filter(|(number, _)| !self.declined.contains(number))
            .filter(|(_, finding)| finding.kind == Kind::MustFix)
            .flat_map(|(_, finding)| std::iter::once(&finding.place).chain(&finding.other_places))
            .map(|place| place.file.as_str())
            .collect()
    }
}

fn holds(round: &Round, number: NonZeroU32) -> bool {
    round.iter().any(|(held, _)| *held == number)
}

pub fn decide(input: &Loop) -> Result<Decision, Fault> {
    let mut ledger = Ledger::default();
    for entry in &input.history {
        match entry {
            Entry::Read(reply) => ledger.read(reply)?,
            Entry::Carried => ledger.carried()?,
            Entry::Declined(decline) => ledger.decline(decline)?,
        }
    }
    let mut read = ledger.rounds.iter().rev();
    let newest = read.next().ok_or(Fault::NoRound)?;
    let before = read.next();
    for file in input.files.keys() {
        plain_path(file)?;
    }
    if before.is_none() && input.files.values().any(repaired) {
        return Err(Fault::RepairInFirstRound);
    }
    let newest_files = ledger.open_files(newest);
    let files: BTreeSet<String> = before
        .map(|before| ledger.open_files(before))
        .unwrap_or_default()
        .intersection(&newest_files)
        .filter(|file| input.files.get(**file) != Some(&FileState::Left))
        .map(|file| file.to_string())
        .collect();
    let step = if newest_files.is_empty() {
        Step::Clean
    } else if files.is_empty() {
        Step::Repair
    } else {
        Step::ChangeApproach { files }
    };
    Ok(Decision {
        step,
        origins: origins(newest, &input.files),
        points: newest
            .iter()
            .map(|(number, finding)| Point {
                number: *number,
                finding: Finding::clone(finding),
                open: !ledger.declined.contains(number),
            })
            .collect(),
    })
}

fn repaired(file: &FileState) -> bool {
    match file {
        FileState::Changed(lines) => !lines.repair.is_empty(),
        FileState::Left => false,
    }
}

fn origins(newest: &Round, files: &BTreeMap<String, FileState>) -> Origins {
    let mut counts = Origins::default();
    for (_, Finding { place, kind, .. }) in newest {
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
