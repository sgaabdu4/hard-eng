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
pub enum Round {
    Read(Reply),
    Carried,
}

/// Line numbers are those of the head that the newest read round saw; a file with no changed line still has its entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changed {
    pub branch: BTreeSet<NonZeroU32>,
    pub repair: BTreeSet<NonZeroU32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decline {
    pub place: Place,
    pub claim: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    pub rounds: Vec<Round>,
    pub change: BTreeMap<String, Changed>,
    pub declines: Vec<Decline>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub step: Step,
    pub origins: Origins,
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
    RepairInFirstRound,
}

pub fn decide(input: &Loop) -> Result<Decision, Fault> {
    let mut read = input.rounds.iter().rev().filter_map(|round| match round {
        Round::Read(reply) => Some(reply),
        Round::Carried => None,
    });
    let newest = read.next().ok_or(Fault::NoRound)?;
    let before = read.next();
    if before.is_none() && input.change.values().any(|file| !file.repair.is_empty()) {
        return Err(Fault::RepairInFirstRound);
    }
    let newest_files = open_files(newest, &input.declines);
    let files: BTreeSet<String> = before
        .map(|before| open_files(before, &input.declines))
        .unwrap_or_default()
        .intersection(&newest_files)
        .filter(|file| input.change.contains_key(**file))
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
        origins: origins(newest, &input.change),
    })
}

fn origins(newest: &Reply, change: &BTreeMap<String, Changed>) -> Origins {
    let mut counts = Origins::default();
    for Finding { place, .. } in must_fix(newest) {
        let file = change.get(&place.file);
        let class = match place.line {
            None => &mut counts.no_place,
            Some(line) if file.is_some_and(|file| file.repair.contains(&line)) => {
                &mut counts.repair
            }
            Some(line) if file.is_some_and(|file| file.branch.contains(&line)) => {
                &mut counts.first_change
            }
            Some(_) => &mut counts.base,
        };
        *class += 1;
    }
    counts
}

fn must_fix(reply: &Reply) -> impl Iterator<Item = &Finding> {
    reply
        .findings
        .iter()
        .filter(|finding| finding.kind == Kind::MustFix)
}

fn open_files<'a>(reply: &'a Reply, declines: &[Decline]) -> BTreeSet<&'a str> {
    must_fix(reply)
        .filter(|finding| !declines.iter().any(|decline| settles(decline, finding)))
        .flat_map(|finding| std::iter::once(&finding.place).chain(&finding.other_places))
        .map(|place| place.file.as_str())
        .collect()
}

fn settles(decline: &Decline, finding: &Finding) -> bool {
    decline.place == finding.place
        && decline.claim == finding.claim
        && !decline.reason.trim().is_empty()
}
