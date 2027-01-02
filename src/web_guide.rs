use serde::Deserialize;
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use zip::ZipArchive;

const ARCHIVE: &[u8] = include_bytes!("../text/library/guides.zip");
const INDEX: &str = "index.json";
/// The list of the guides of Supabase and Appwrite, apart so that they change no search of the web guides.
const MAKERS: &str = "makers.json";
const LICENCE: &str = "LICENSE";
/// Guides kept beside the archive as plain text, so that a new one leaves the archive as it is.
const BESIDE_MAKERS: &str = include_str!("../text/library/design/makers.json");
const BESIDE: [(&str, &str); 2] = [
    (
        "unslop/direction.md",
        include_str!("../text/library/design/unslop-direction.txt"),
    ),
    (
        "unslop/LICENSE",
        include_str!("../text/library/design/unslop-LICENSE.txt"),
    ),
];

const STOP_WORDS: &str = "a an and are as at be by can do for from how i in into is it its my of on or \
     so that the their this to use using via when with without your";
const ENDINGS: [&str; 11] = [
    "ations", "ation", "ating", "ated", "ates", "ate", "ings", "ing", "ed", "es", "e",
];
const IN_NAME: f64 = 4.0;
const IN_ABOUT: f64 = 2.0;
const IN_AREA: f64 = 1.0;
const IN_TEXT: f64 = 4.0;
const TEXT_ENOUGH: usize = 8;
const TEXT_FOUND: usize = 3;
const WHOLE_NAME: f64 = 8.0;
const IN_ORDER: f64 = 12.0;
const ORDER_ENOUGH: usize = 16;
const NEAREST: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub name: String,
    pub about: String,
    pub bytes: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    about: String,
}

type Archive = ZipArchive<Cursor<&'static [u8]>>;

fn broken(reason: impl std::fmt::Display) -> String {
    format!("the built-in guides cannot be read ({reason}). Next step: install hard-eng again.")
}

fn open() -> Result<Archive, String> {
    ZipArchive::new(Cursor::new(ARCHIVE)).map_err(broken)
}

fn listed(archive: &mut Archive, index: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = serde_json::from_str(&member(archive, index)?).map_err(broken)?;
    if index == MAKERS {
        entries.extend(serde_json::from_str::<Vec<Entry>>(BESIDE_MAKERS).map_err(broken)?);
    }
    Ok(entries)
}

fn beside(file: &str) -> Option<&'static str> {
    BESIDE
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, text)| *text)
}

fn member(archive: &mut Archive, file: &str) -> Result<String, String> {
    if let Some(text) = beside(file) {
        return Ok(text.to_owned());
    }
    let mut found = String::new();
    archive
        .by_name(file)
        .map_err(broken)?
        .read_to_string(&mut found)
        .map_err(broken)?;
    Ok(found)
}

fn file_of(name: &str) -> String {
    format!("{name}.md")
}

fn topic(archive: &mut Archive, entry: &Entry) -> Result<Topic, String> {
    let file = file_of(&entry.name);
    let bytes = match beside(&file) {
        Some(text) => text.len() as u64,
        None => archive.by_name(&file).map_err(broken)?.size(),
    };
    Ok(Topic {
        name: entry.name.clone(),
        about: entry.about.clone(),
        bytes,
    })
}

/// The guides of the web platform.
pub fn topics(word: Option<&str>) -> Result<Vec<Topic>, String> {
    of_list(INDEX, word)
}

/// The guides of Supabase and Appwrite.
pub fn maker_topics(word: Option<&str>) -> Result<Vec<Topic>, String> {
    of_list(MAKERS, word)
}

fn of_list(index: &str, word: Option<&str>) -> Result<Vec<Topic>, String> {
    let mut archive = open()?;
    let mut entries = listed(&mut archive, index)?;
    entries.sort_by(|one, other| one.name.cmp(&other.name));
    let chosen: Vec<&Entry> = match word {
        None => entries.iter().collect(),
        Some(word) => found_by(&mut archive, &entries, word)?,
    };
    chosen
        .into_iter()
        .map(|entry| topic(&mut archive, entry))
        .collect()
}

/// The whole name of the only guide whose last part is this word.
pub(crate) fn by_last_word(word: &str) -> Option<String> {
    let all = topics(None).ok()?;
    let mut same = all
        .into_iter()
        .filter(|topic| topic.name.rsplit('/').next() == Some(word));
    same.next()
        .filter(|_| same.next().is_none())
        .map(|topic| topic.name)
}

/// One guide, or the licence of one source.
pub fn text(name: &str) -> Result<String, String> {
    let mut archive = open()?;
    let is_licence = name.rsplit('/').next() == Some(LICENCE);
    if is_licence && (beside(name).is_some() || archive.index_for_name(name).is_some()) {
        return member(&mut archive, name);
    }
    let mut entries = listed(&mut archive, INDEX)?;
    entries.extend(listed(&mut archive, MAKERS)?);
    if entries.iter().any(|entry| entry.name == name) {
        return member(&mut archive, &file_of(name));
    }
    Err(format!(
        "no guide has the name {name:?}. Next step: ask for one of the nearest names: {}.",
        nearest(name, &entries).join(", ")
    ))
}

/// The asked words with each split word joined, and what the guides call the things that they name.
fn as_the_guides_say(asked: &str) -> (String, String) {
    let lower = asked.to_ascii_lowercase();
    let mut said = String::new();
    let mut before = "";
    for word in lower.split(|letter: char| !letter.is_ascii_alphanumeric()) {
        let joins = matches!(
            (before, word),
            ("pop", "up" | "ups") | ("side", "bar" | "bars")
        );
        if !joins && !said.is_empty() {
            said.push(' ');
        }
        said.push_str(word);
        before = word;
    }
    let also: Vec<&str> = said
        .split(' ')
        .filter_map(|word| match word {
            "popup" | "popups" => Some("dialog popover"),
            "sidebar" | "sidebars" => Some("navigation drawer"),
            _ => None,
        })
        .collect();
    let also = also.join(" ");
    (said, also)
}

fn stem(word: &str) -> &str {
    let long_enough = |rest: &&str| rest.len() >= 3;
    for ending in ENDINGS {
        let Some(rest) = word.strip_suffix(ending).filter(long_enough) else {
            continue;
        };
        if !matches!(ending, "ings" | "ing" | "ed") || rest.len() == 3 {
            return rest;
        }
        let mut letters = rest.chars().rev();
        return match (letters.next(), letters.next()) {
            (Some(last), Some(before)) if last == before && !"lsz".contains(last) => {
                rest.strip_suffix(last).unwrap_or(rest)
            }
            _ => rest,
        };
    }
    if word.ends_with("ss") {
        return word;
    }
    word.strip_suffix('s').filter(long_enough).unwrap_or(word)
}

fn words(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    lower
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .filter(|word| !STOP_WORDS.split_whitespace().any(|stop| stop == *word))
        .map(|word| stem(word).to_owned())
        .collect()
}

struct Known<'a> {
    entry: &'a Entry,
    area: BTreeSet<String>,
    slug: BTreeSet<String>,
    about: BTreeSet<String>,
}

fn known(entry: &Entry) -> Known<'_> {
    let (area, slug) = entry.name.split_once('/').unwrap_or(("", &entry.name));
    let set = |text: &str| words(text).into_iter().collect();
    Known {
        entry,
        area: set(area),
        slug: set(slug),
        about: set(&entry.about),
    }
}

fn share(found: usize, enough: usize) -> f64 {
    found.min(enough) as f64 / enough as f64
}

/// What the asked words find, and after it what the guides' own words for them find.
fn found_by<'a>(
    archive: &mut Archive,
    entries: &'a [Entry],
    word: &str,
) -> Result<Vec<&'a Entry>, String> {
    let (said, also) = as_the_guides_say(word);
    let mut found = ranked(archive, entries, &said)?;
    for entry in ranked(archive, entries, &also)? {
        if !found.iter().any(|one| one.name == entry.name) {
            found.push(entry);
        }
    }
    Ok(found)
}

/// Only a name or a one-line description makes a topic fit; the text of a guide that fits sets its place.
fn ranked<'a>(
    archive: &mut Archive,
    entries: &'a [Entry],
    word: &str,
) -> Result<Vec<&'a Entry>, String> {
    let ordered = words(word);
    let asked: BTreeSet<&String> = ordered.iter().collect();
    let pairs: BTreeSet<(&String, &String)> = ordered.iter().zip(ordered.iter().skip(1)).collect();
    let known: Vec<Known> = entries.iter().map(known).collect();
    let weights: Vec<(&String, f64)> = asked
        .iter()
        .map(|word| {
            let holders = known
                .iter()
                .filter(|topic| topic.slug.contains(*word) || topic.about.contains(*word))
                .count();
            (
                *word,
                (1.0 + known.len() as f64 / (1.0 + holders as f64)).ln(),
            )
        })
        .collect();
    let mut found = Vec::new();
    for topic in &known {
        let fields = |word: &String| {
            [
                (&topic.slug, IN_NAME),
                (&topic.about, IN_ABOUT),
                (&topic.area, IN_AREA),
            ]
            .into_iter()
            .filter(|(field, _)| field.contains(word))
            .map(|(_, value)| value)
            .sum::<f64>()
        };
        if !asked.iter().any(|word| fields(word) > 0.0) {
            continue;
        }
        let body = words(&member(archive, &file_of(&topic.entry.name))?);
        let mut covered = 0_usize;
        let mut score = 0.0;
        for (word, weight) in &weights {
            let named = fields(word);
            let in_text = body.iter().filter(|held| held == word).count();
            covered += usize::from(named > 0.0 || in_text >= TEXT_FOUND);
            score += weight * (named + IN_TEXT * share(in_text, TEXT_ENOUGH));
        }
        let of_name = asked
            .iter()
            .filter(|word| topic.slug.contains(**word))
            .count();
        score += WHOLE_NAME * of_name as f64 / topic.slug.len().max(1) as f64;
        let in_order = body
            .iter()
            .zip(body.iter().skip(1))
            .filter(|pair| pairs.contains(pair))
            .count();
        score += IN_ORDER * share(in_order, ORDER_ENOUGH) * ordered.len() as f64;
        found.push((covered, score, topic.slug.len(), topic.entry));
    }
    found.sort_by(|one, other| {
        other
            .0
            .cmp(&one.0)
            .then(other.1.total_cmp(&one.1))
            .then(one.2.cmp(&other.2))
            .then(one.3.name.cmp(&other.3.name))
    });
    Ok(found.into_iter().map(|found| found.3).collect())
}

fn nearest<'a>(asked: &str, entries: &'a [Entry]) -> Vec<&'a str> {
    let last = |name: &str| name.rsplit('/').next().unwrap_or_default().to_owned();
    let asked_slug = last(asked);
    let asked_words: BTreeSet<String> = words(&asked_slug).into_iter().collect();
    let likeness =
        |one: &str, other: &str| f64::from(similar::TextDiff::from_chars(one, other).ratio());
    let mut scored: Vec<(f64, &str)> = entries
        .iter()
        .map(|entry| {
            let slug = last(&entry.name);
            let shared = words(&slug)
                .iter()
                .filter(|word| asked_words.contains(*word))
                .count();
            let exact = if slug == asked_slug { 10.0 } else { 0.0 };
            let score = exact
                + likeness(asked, &entry.name)
                + likeness(&asked_slug, &slug)
                + shared as f64 / asked_words.len().max(1) as f64;
            (score, entry.name.as_str())
        })
        .collect();
    scored.sort_by(|one, other| other.0.total_cmp(&one.0).then(one.1.cmp(other.1)));
    scored
        .into_iter()
        .take(NEAREST)
        .map(|(_, name)| name)
        .collect()
}
