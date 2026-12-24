use crate::forms;
use crate::tools::sha256_hex;
use serde::de::{Deserializer, Error, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

const SCORE_FLOOR: &str = "test_per_1000";
const FEWEST_RUNS: usize = 3;
const FEWEST_HELD_OUT: usize = 5;
/// About 30 of 100 cases have a first hash byte below this one.
const HELD_OUT_BELOW: &str = "4d";
const MOST: u64 = 1_000_000_000;

pub(crate) const MEASURE: &str = "hard-eng eval --feature";

/// `hard-eng-eval.json`: what the project says about one AI feature.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eval {
    schema_version: u32,
    pub(crate) feature: String,
    model: String,
    effort: Option<String>,
    pub(crate) files: Vec<String>,
    pub(crate) score: String,
    #[serde(deserialize_with = "once")]
    floors: BTreeMap<String, Floor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Floor {
    Least(u64),
    Most(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    of: u64,
    runs: Vec<u64>,
}

/// What the scorer of the project writes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Marks {
    digest: String,
    #[serde(deserialize_with = "once")]
    cases: BTreeMap<String, Case>,
    #[serde(deserialize_with = "once")]
    measured: BTreeMap<String, u64>,
}

/// What was measured: the settings and the blob of each listed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Measured {
    feature: String,
    model: String,
    effort: Option<String>,
    score: String,
    #[serde(deserialize_with = "once")]
    files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    schema_version: u32,
    /// Of `on`. Two changes that each measured write this line, so Git cannot join their records in silence.
    digest: String,
    on: Measured,
    #[serde(deserialize_with = "once")]
    cases: BTreeMap<String, Case>,
    #[serde(deserialize_with = "once")]
    measured: BTreeMap<String, u64>,
}

/// An object in which each key stands one time. Without it, the last of two equal keys wins in silence.
fn once<'de, D, V>(from: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Once<V>(PhantomData<V>);
    impl<'de, V: Deserialize<'de>> Visitor<'de> for Once<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let mut found = BTreeMap::new();
            while let Some((key, value)) = entries.next_entry::<String, V>()? {
                if found.contains_key(&key) {
                    return Err(A::Error::custom(format!("{key:?} stands two times")));
                }
                found.insert(key, value);
            }
            Ok(found)
        }
    }
    from.deserialize_map(Once(PhantomData))
}

impl Eval {
    pub(crate) fn read(text: &[u8]) -> Result<Eval, String> {
        let eval: Eval = serde_json::from_slice(text).map_err(|error| error.to_string())?;
        if eval.schema_version != 1 {
            return Err("its schema_version is not 1".into());
        }
        if !forms::is_name(&eval.feature) {
            return Err("its feature is no name of letters, digits and ._-/+@#=".into());
        }
        let told = [&eval.model, &eval.score];
        for text in told.into_iter().chain(&eval.effort) {
            if !forms::told_faults(text).is_empty() {
                return Err("its model, effort or score holds no word or a control sign".into());
            }
        }
        if eval.files.is_empty() {
            return Err("its files are an empty list".into());
        }
        let mut seen = BTreeSet::new();
        for file in &eval.files {
            if !forms::is_path(file) {
                return Err(format!(
                    "its files hold {file:?}, which is no plain path from the project root"
                ));
            }
            if !seen.insert(file) {
                return Err(format!("its files hold {file} two times"));
            }
        }
        if !matches!(eval.floors.get(SCORE_FLOOR), Some(Floor::Least(_))) {
            return Err(format!(
                "its floors have no {SCORE_FLOOR} with a least value"
            ));
        }
        Ok(eval)
    }

    /// `blobs` gives the Git blob of a listed file.
    pub(crate) fn on<'b>(
        &self,
        blobs: impl Fn(&str) -> Option<&'b String>,
    ) -> Result<Measured, String> {
        let files = self.files.iter().map(|file| match blobs(file) {
            Some(blob) => Ok((file.clone(), blob.clone())),
            None => Err(format!(
                "its files hold {file}, which is no regular file of the project"
            )),
        });
        Ok(Measured {
            feature: self.feature.clone(),
            model: self.model.clone(),
            effort: self.effort.clone(),
            score: self.score.clone(),
            files: files.collect::<Result<_, _>>()?,
        })
    }

    /// The floors, for a person.
    pub(crate) fn floors_told(&self) -> String {
        let floors = self.floors.iter().map(|(name, floor)| match floor {
            Floor::Least(least) => format!("{name} at least {least}"),
            Floor::Most(most) => format!("{name} at most {most}"),
        });
        floors.collect::<Vec<_>>().join(", ")
    }

    /// The floors of `base` that this eval removes or loosens.
    fn loosened(&self, base: &Eval) -> Vec<String> {
        let is_kept = |name: &str, old: Floor| match (old, self.floors.get(name)) {
            (Floor::Least(old), Some(Floor::Least(new))) => *new >= old,
            (Floor::Most(old), Some(Floor::Most(new))) => *new <= old,
            _ => false,
        };
        let floors = base.floors.iter();
        floors
            .filter(|(name, old)| !is_kept(name, **old))
            .map(|(name, _)| name.clone())
            .collect()
    }
}

impl Measured {
    pub(crate) fn digest(&self) -> Result<String, String> {
        let text = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        Ok(sha256_hex(&text))
    }

    /// What is another one now than when it was measured.
    fn moved(&self, now: &Measured) -> Vec<String> {
        let settings = [
            ("feature", self.feature == now.feature),
            ("model", self.model == now.model),
            ("effort", self.effort == now.effort),
            ("score", self.score == now.score),
            ("files", self.files.keys().eq(now.files.keys())),
        ];
        let settings = settings
            .into_iter()
            .filter(|(_, is_same)| !is_same)
            .map(|(name, _)| format!("another {name} setting"));
        let files = self.files.iter().filter_map(|(file, blob)| {
            let own = now.files.get(file)?;
            (own != blob).then(|| format!("another {file}"))
        });
        settings.chain(files).collect()
    }
}

fn is_held_out(feature: &str, case: &str) -> bool {
    sha256_hex(format!("{feature}/{case}").as_bytes()).as_str() < HELD_OUT_BELOW
}

/// The checks that all runs passed, and the checks that they had.
#[derive(Clone, Copy)]
struct Sum {
    passed: u64,
    of: u64,
}

impl Sum {
    fn per_1000(self) -> u64 {
        (self.passed * 1000).checked_div(self.of).unwrap_or(0)
    }
}

impl Record {
    pub(crate) fn read(text: &[u8]) -> Result<Record, String> {
        let record: Record = serde_json::from_slice(text).map_err(|error| error.to_string())?;
        if record.schema_version != 1 {
            return Err("its schema_version is not 1".into());
        }
        if record.digest != record.on.digest()? {
            return Err("its digest is not that of its files and settings".into());
        }
        record.is_whole()?;
        Ok(record)
    }

    pub(crate) fn of(marks: Marks, on: Measured) -> Result<Record, String> {
        let record = Record {
            schema_version: 1,
            digest: marks.digest,
            on,
            cases: marks.cases,
            measured: marks.measured,
        };
        record.is_whole()?;
        Ok(record)
    }

    pub(crate) fn text(&self) -> Result<String, String> {
        let text = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        Ok(text + "\n")
    }

    fn is_whole(&self) -> Result<(), String> {
        let count = self.runs();
        for (name, case) in &self.cases {
            if !forms::is_name(name) {
                return Err(format!(
                    "the case {name:?} is no name of letters, digits and ._-/+@#="
                ));
            }
            if case.runs.len() != count || count < FEWEST_RUNS {
                return Err(format!(
                    "the case {name} has {} runs, and each case needs the same number, at least {FEWEST_RUNS}",
                    case.runs.len()
                ));
            }
            if case.of == 0 || case.of > MOST / 1000 {
                return Err(format!("the case {name} has {} checks", case.of));
            }
            if case.runs.iter().any(|passed| *passed > case.of) {
                return Err(format!("the case {name} passes more checks than it has"));
            }
        }
        let held_out = self.held_out().count();
        if held_out < FEWEST_HELD_OUT {
            return Err(format!(
                "{held_out} of the {} cases are held-out cases, and at least {FEWEST_HELD_OUT} are needed, so add cases",
                self.cases.len()
            ));
        }
        if self.cases.len() > 100_000 || count > 1000 {
            return Err("it has more than 100000 cases or 1000 runs".into());
        }
        Ok(())
    }

    fn runs(&self) -> usize {
        self.cases.values().next().map_or(0, |case| case.runs.len())
    }

    fn held_out(&self) -> impl Iterator<Item = (&String, &Case)> {
        let feature = &self.on.feature;
        self.cases
            .iter()
            .filter(move |(name, _)| is_held_out(feature, name))
    }

    fn sum<'c>(&self, cases: impl Iterator<Item = &'c Case>) -> Sum {
        let runs = self.runs() as u64;
        cases.fold(Sum { passed: 0, of: 0 }, |sum, case| Sum {
            passed: sum.passed + case.runs.iter().sum::<u64>(),
            of: sum.of + case.of * runs,
        })
    }

    fn test(&self) -> Sum {
        self.sum(self.held_out().map(|(_, case)| case))
    }

    fn train(&self) -> Sum {
        let feature = &self.on.feature;
        let cases = self.cases.iter();
        self.sum(cases.filter_map(|(name, case)| (!is_held_out(feature, name)).then_some(case)))
    }

    /// The scores, for a person.
    pub(crate) fn told(&self) -> String {
        format!(
            "held-out score {} of 1000 checks, train score {}",
            self.test().per_1000(),
            self.train().per_1000()
        )
    }
}

impl Marks {
    /// Marks of other files say nothing about these.
    pub(crate) fn read(text: &[u8], digest: &str) -> Result<Marks, String> {
        let marks: Marks =
            serde_json::from_slice(text).map_err(|error| format!("the marks: {error}"))?;
        if marks.digest != digest {
            return Err("the marks carry another digest, so they measured other files or settings than the present ones".into());
        }
        Ok(marks)
    }

    pub(crate) fn lacks(&self, eval: &Eval) -> Option<String> {
        let mut names = eval.floors.keys().filter(|name| *name != SCORE_FLOOR);
        names
            .find(|name| !self.measured.contains_key(*name))
            .cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    Stale,
    Worse,
    Floor,
    Cases,
    Missing,
    Unreadable,
}

impl Word {
    pub fn text(self) -> &'static str {
        match self {
            Word::Stale => "eval-stale",
            Word::Worse => "eval-worse",
            Word::Floor => "eval-floor",
            Word::Cases => "eval-cases",
            Word::Missing => "eval-missing",
            Word::Unreadable => "eval-unreadable",
        }
    }
}

/// `why` is a whole sentence with its next step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub word: Word,
    pub why: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: {}", self.word.text(), self.why)
    }
}

/// One feature at one commit. `place` is the path of its `hard-eng-eval.json`.
pub(crate) struct Side<'s> {
    pub(crate) place: &'s str,
    pub(crate) eval: &'s Eval,
    pub(crate) record: Option<&'s Record>,
}

#[derive(Default)]
pub(crate) struct Verdict {
    pub(crate) faults: Vec<Fault>,
    pub(crate) notes: Vec<String>,
}

/// `now` is what stands at the head. `base` is the same feature before the change.
pub(crate) fn judge(head: &Side, now: &Measured, base: Option<&Side>) -> Verdict {
    let mut verdict = Verdict::default();
    let place = head.place;
    let feature = &head.eval.feature;
    let mut add = |word, why: String| verdict.faults.push(Fault { word, why });
    if let Some(base) = base {
        for name in head.eval.loosened(base.eval) {
            add(
                Word::Floor,
                format!(
                    "{place} removes or loosens the floor {name} of the base. Next step: put the old floor back. Only the person can loosen a floor."
                ),
            );
        }
    }
    let again = format!(
        "Next step: run `{MEASURE} {feature}` and do what it prints. When a paid run is not worth it for this change, only the person can allow the merge without it."
    );
    let Some(record) = head.record else {
        add(
            Word::Stale,
            format!("{place}: the feature {feature} was never measured. {again}"),
        );
        return verdict;
    };
    let moved = record.on.moved(now);
    if !moved.is_empty() {
        add(
            Word::Stale,
            format!("{place} was measured on {}. {again}", moved.join(", ")),
        );
        return verdict;
    }
    for (name, floor) in &head.eval.floors {
        let value = if name == SCORE_FLOOR {
            Some(record.test().per_1000())
        } else {
            record.measured.get(name).copied()
        };
        let why = match (value, floor) {
            (None, _) => "was not measured".to_owned(),
            (Some(value), Floor::Least(least)) if value < *least => {
                format!("is {value} and its floor is at least {least}")
            }
            (Some(value), Floor::Most(most)) if value > *most => {
                format!("is {value} and its floor is at most {most}")
            }
            _ => continue,
        };
        add(
            Word::Floor,
            format!("{place}: {name} {why}. Next step: repair the feature and measure it again."),
        );
    }
    verdict.notes.push(record.told());
    if let Some((base, old)) = base.and_then(|base| Some((base, base.record?))) {
        against(&mut verdict, head, record, old);
        let dropped = base
            .eval
            .files
            .iter()
            .filter(|file| !head.eval.files.contains(file));
        let dropped: Vec<&str> = dropped.map(String::as_str).collect();
        if !dropped.is_empty() {
            let note = format!("it no longer lists {}", dropped.join(", "));
            verdict.notes.push(note);
        }
        if record.cases == old.cases && record.on != old.on {
            verdict
                .notes
                .push("every mark equals the base, which is rare for a model".into());
        }
    }
    verdict
}

fn against(verdict: &mut Verdict, head: &Side, new: &Record, old: &Record) {
    let place = head.place;
    let mut pairs = Vec::new();
    let mut more = Vec::new();
    for (name, was) in old.held_out() {
        match new.cases.get(name) {
            Some(is) if is.of == was.of => pairs.push((is, was)),
            Some(is) if is.of > was.of => more.push(name.as_str()),
            found => {
                let what = if found.is_some() {
                    "has fewer checks in"
                } else {
                    "is gone from"
                };
                verdict.faults.push(Fault {
                    word: Word::Cases,
                    why: format!(
                        "the held-out case {name} {what} the record beside {place}. Next step: put it back and measure again."
                    ),
                });
            }
        }
    }
    if !more.is_empty() {
        verdict.notes.push(format!(
            "not compared, because they have more checks now: {}",
            more.join(", ")
        ));
    }
    let is = new.sum(pairs.iter().map(|(is, _)| *is));
    let was = old.sum(pairs.iter().map(|(_, was)| *was));
    let each = |run: usize| -> u64 {
        let runs = pairs.iter().filter_map(|(_, was)| was.runs.get(run));
        runs.sum()
    };
    let totals = || (0..old.runs()).map(each);
    let spread = totals().max().unwrap_or(0) - totals().min().unwrap_or(0);
    let noise = spread.max(1);
    let (new_runs, old_runs) = (new.runs() as u64, old.runs() as u64);
    if is.passed * old_runs + noise * new_runs * old_runs < was.passed * new_runs {
        verdict.faults.push(Fault {
            word: Word::Worse,
            why: format!(
                "{place}: the held-out cases pass {} of 1000 checks, the base {}, noise {noise} of the {} checks of a run. Next step: repair the prompt or the call and measure again.",
                is.per_1000(),
                was.per_1000(),
                was.of.checked_div(old_runs).unwrap_or(0)
            ),
        });
    }
}
