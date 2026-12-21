use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::num::NonZeroU32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    #[serde(deserialize_with = "objects")]
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub point: Option<NonZeroU32>,
    #[serde(deserialize_with = "object")]
    pub place: Place,
    #[serde(default, deserialize_with = "objects")]
    pub other_places: Vec<Place>,
    pub kind: Kind,
    #[serde(deserialize_with = "claim")]
    pub claim: String,
    #[serde(deserialize_with = "trigger")]
    pub trigger: String,
    #[serde(deserialize_with = "remedy")]
    pub remedy: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    #[serde(deserialize_with = "plain_path")]
    pub file: String,
    pub line: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    MustFix,
    WorthFixing,
}

fn plain_path<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let file = String::deserialize(from)?;
    if file.is_empty() {
        return Err(Error::custom("the file name is empty"));
    }
    if file.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(Error::custom(format!(
            "the file name {file:?} is not a plain path from the repository root"
        )));
    }
    Ok(file)
}

fn claim<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    told("claim", from)
}

fn trigger<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    told("trigger", from)
}

fn remedy<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    told("remedy", from)
}

fn told<'de, D: Deserializer<'de>>(field: &str, from: D) -> Result<String, D::Error> {
    let text = String::deserialize(from)?;
    if text.trim().is_empty() {
        return Err(Error::custom(format!("the {field} is blank")));
    }
    Ok(text)
}

/// A derived reader also takes a list of values for a struct, so `[[]]` would read as a reply with no finding.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_map(ObjectVisitor(PhantomData))
    }
}

struct ObjectVisitor<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
    type Value = Object<T>;

    fn expecting(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Object<T>, A::Error> {
        T::deserialize(MapAccessDeserializer::new(map)).map(Object)
    }
}

fn object<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Object::deserialize(from).map(|Object(value)| value)
}

fn objects<'de, D, T>(from: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let list = Vec::<Object<T>>::deserialize(from)?;
    Ok(list.into_iter().map(|Object(value)| value).collect())
}

impl Reply {
    pub fn from_json(text: &str) -> Result<Reply, serde_json::Error> {
        serde_json::from_str(text).map(|Object(reply)| reply)
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decline {
    pub point: NonZeroU32,
    pub reason: String,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    NoRound,
    CarriedAfterOpen,
    RepairInFirstRound,
    UnknownPoint(NonZeroU32),
    DeclinedPoint(NonZeroU32),
    ClosedPoint(NonZeroU32),
    PointNamedTwice(NonZeroU32),
    DeclineOfUnknownPoint(NonZeroU32),
    DeclineWithoutReason(NonZeroU32),
}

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
        if decline.reason.trim().is_empty() {
            return Err(Fault::DeclineWithoutReason(decline.point));
        }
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
