//! The questions on the design library, and what the person said to each change.

use crate::approval::{self, Answer, Answered};
use crate::design_library::{Delta, Item, RULES_FILE, What, lead_of};
use crate::design_parts::lang_of;
use crate::tools::sha256_hex;
use crate::work::CheckError;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;

const PART_ACT: &str = "design-part:";
const RULES_ACT: &str = "design-rules:";
const PAGES_ACT: &str = "design-pages:";
/// The act of one yes to all parts that a branch changes.
const MANY_ACT: &str = "design-library";
/// The most changes of parts that are asked for one by one.
const MOST_ASKED: usize = 8;
const NAMED: usize = 8;
/// The most signs of a list of names in a question.
const MOST_LIST: usize = 300;

/// What the person said to one change.
pub(crate) enum Standing {
    Yes,
    No(String),
    Open(String),
    NotAsked,
}

pub(crate) type Asked = (Delta, Standing);

/// Where an answer counts: the branch, or without one the texts that hold the change.
pub(crate) fn scope(branch: Option<&str>, text: &str) -> String {
    let scope = match branch {
        Some(branch) => format!("branch {branch}"),
        None => format!("the files with the digest {text}"),
    };
    if scope.chars().count() <= 200 {
        return scope;
    }
    format!("branch {}", sha256_hex(scope.as_bytes()))
}

/// A list of names for a question. What is cut off is held by the digest.
fn listed(names: &[&str], between: &str) -> String {
    let whole = names.join(between);
    if whole.chars().count() <= MOST_LIST {
        return whole;
    }
    let mut shown = String::new();
    let mut count = 0;
    for name in names {
        if shown.chars().count() + name.chars().count() > MOST_LIST {
            break;
        }
        shown.push_str(name);
        shown.push_str(between);
        count += 1;
    }
    let digest: String = sha256_hex(whole.as_bytes()).chars().take(12).collect();
    format!("{shown}{} more [{digest}]", names.len() - count)
}

fn names(delta: &Delta) -> Vec<&str> {
    let all: BTreeSet<&str> = delta.items.iter().map(|item| item.name.as_str()).collect();
    all.into_iter().collect()
}

/// The names beside the one that stands for the component.
fn others(delta: &Delta) -> String {
    let others: Vec<&str> = names(delta)
        .into_iter()
        .filter(|name| *name != delta.lead)
        .collect();
    listed(&others, ", ")
}

/// The change in the words of a finding.
pub(crate) fn said(delta: &Delta) -> String {
    let what = delta.what.words();
    match delta.what {
        What::Folder => what.to_owned(),
        What::Variant => format!("{what} {} {}", delta.lead, listed(&names(delta), " ")),
        What::Added | What::Removed => {
            let others = others(delta);
            let with = if others.is_empty() { "" } else { " with " };
            format!("{what} {}{with}{others}", delta.lead)
        }
        What::Pages | What::Rules => format!("{what} {}", delta.lead),
    }
}

/// The act of a question. It holds at most 200 characters.
fn act(delta: &Delta) -> String {
    let lead = &delta.lead;
    let act = match delta.what {
        What::Rules => return format!("{RULES_ACT}{}", delta.more),
        What::Pages => format!("{PAGES_ACT}{lead}"),
        What::Variant => format!("{PART_ACT}{lead} {}", names(delta).join(" ")),
        What::Folder | What::Removed => format!("{PART_ACT}{lead}"),
        What::Added => {
            // Two parts of one name have two questions.
            let own = delta.items.iter().find(|item| item.name == *lead);
            if own.is_some_and(|item| item.now_in.len() > 1) {
                format!("{PART_ACT}{lead} in {}", delta.place)
            } else {
                format!("{PART_ACT}{lead}")
            }
        }
    };
    if act.chars().count() <= 200 {
        return act;
    }
    let start = act.split_once(':').map_or(PART_ACT, |(start, _)| start);
    format!(
        "{}:{}",
        start.trim_end_matches(':'),
        sha256_hex(act.as_bytes())
    )
}

const NO_OTHER: &str = "The library holds no other part.";
const CLOSEST: &str = "The closest part is ";
const TO_LIBRARY: &str = " to the design library? ";
const FROM_LIBRARY: &str = " from the design library? ";
const ADD: &str = "Add the new part ";
const REMOVE: &str = "Remove the part ";
const VARIANTS: &str = "Add new variants to a part of the design library: ";
const HAS_THESE: &str = "? It has these: ";
const FOLDER: (&str, &str) = ("Make the folder ", " a part of the design library?");
const PAGES: (&str, &str) = ("End the check of the pages in the folder ", "?");

fn question(delta: &Delta) -> String {
    let (lead, place) = (&delta.lead, &delta.place);
    let nearest = delta.closest.as_ref().map_or_else(
        || NO_OTHER.to_owned(),
        |part| format!("{CLOSEST}{}.", part.shown()),
    );
    let others = others(delta);
    let with = if others.is_empty() {
        String::new()
    } else {
        format!(" with {others}")
    };
    match delta.what {
        What::Variant => {
            let has: Vec<&str> = delta.more.split(' ').collect();
            let new = listed(&names(delta), " ");
            format!(
                "{VARIANTS}{lead} {new} ({place}){HAS_THESE}{}.",
                listed(&has, " ")
            )
        }
        What::Rules => format!("Change the design rules in {lead} as this change does?"),
        What::Added => format!("{ADD}{lead} ({place}){with}{TO_LIBRARY}{nearest}"),
        What::Removed => format!("{REMOVE}{lead} ({place}){with}{FROM_LIBRARY}{nearest}"),
        What::Folder => format!("{}{lead}{}", FOLDER.0, FOLDER.1),
        What::Pages => format!("{}{lead}{}", PAGES.0, PAGES.1),
    }
}

/// What a yes and a no do.
fn consequences(what: What) -> (&'static str, &'static str) {
    match what {
        What::Variant => (
            "The part has these variants too.",
            "The task uses the variants that exist.",
        ),
        What::Rules => (
            "Each screen follows the changed rules.",
            "The design rules stay as they are.",
        ),
        What::Added => (
            "The part stays in the library.",
            "The task uses the parts that exist.",
        ),
        What::Removed => ("The part leaves the library.", "The part stays."),
        What::Folder => (
            "Its parts are parts of the design.",
            "The library keeps its folders.",
        ),
        What::Pages => (
            "A new page there needs no template of the library.",
            "The pages there are still judged.",
        ),
    }
}

fn record_of(what: What, act: &str, scope: &str, question: &str) -> String {
    let (yes, no) = consequences(what);
    json!({
        "act": act,
        "scope": scope,
        "question": question,
        "options": [
            {"label": "Yes", "consequence": yes},
            {"label": "No", "consequence": no},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

/// The record of `hard-eng ask` for one change.
pub(crate) fn record(delta: &Delta, branch: Option<&str>) -> String {
    let scope = scope(branch, &delta.text);
    record_of(delta.what, &act(delta), &scope, &question(delta))
}

/// What a question names. It is read back from its words, which are all fixed except for names, paths and the closest part.
struct Said {
    what: What,
    lead: String,
    place: String,
    /// The names beside the lead, or the variants, as the question lists them.
    list: String,
    scope: String,
    is_yes: bool,
    id: String,
}

fn is_nearest(text: &str) -> bool {
    let named = text
        .strip_prefix(CLOSEST)
        .and_then(|it| it.strip_suffix(")."));
    let part = named.and_then(|it| it.split_once(" ("));
    text == NO_OTHER || part.is_some_and(|(name, _)| !name.contains(char::is_whitespace))
}

fn read_part(rest: &str, end: &str) -> Option<(String, String, String)> {
    let (head, nearest) = rest.split_once(end)?;
    let (lead, head) = head.split_once(" (")?;
    let (place, list) = match head.split_once(") with ") {
        Some(found) => found,
        None => (head.strip_suffix(')')?, ""),
    };
    (is_nearest(nearest) && !lead.contains(' '))
        .then(|| (lead.to_owned(), place.to_owned(), list.to_owned()))
}

fn read_variants(rest: &str) -> Option<(String, String, String)> {
    let (head, has) = rest.split_once(&format!("){HAS_THESE}"))?;
    let (named, place) = head.split_once(" (")?;
    let (lead, list) = named.split_once(' ')?;
    let mut has = has.strip_suffix('.')?.split(' ');
    let is_count =
        |word: &str| word == "more" || word.starts_with('[') || word.parse::<u32>().is_ok();
    has.all(|word| word.contains('=') || is_count(word))
        .then(|| (lead.to_owned(), place.to_owned(), list.to_owned()))
}

impl Said {
    /// Nothing for a question that this program did not print.
    fn read(answer: &Answered) -> Result<Option<Said>, CheckError> {
        let text = answer.given.question.as_str();
        let folder = |(start, end): (&str, &str)| {
            let name = text.strip_prefix(start)?.strip_suffix(end)?;
            Some((name.to_owned(), name.to_owned(), String::new()))
        };
        let rules = format!("Change the design rules in {RULES_FILE} as this change does?");
        let found = if let Some(rest) = text.strip_prefix(ADD) {
            read_part(rest, TO_LIBRARY).map(|it| (What::Added, it))
        } else if let Some(rest) = text.strip_prefix(REMOVE) {
            read_part(rest, FROM_LIBRARY).map(|it| (What::Removed, it))
        } else if let Some(rest) = text.strip_prefix(VARIANTS) {
            read_variants(rest).map(|it| (What::Variant, it))
        } else if text == rules {
            let digests = answer.act.strip_prefix(RULES_ACT).unwrap_or_default();
            let all = (
                RULES_FILE.to_owned(),
                RULES_FILE.to_owned(),
                digests.to_owned(),
            );
            Some((What::Rules, all))
        } else if let Some(all) = folder(FOLDER) {
            Some((What::Folder, all))
        } else {
            folder(PAGES).map(|it| (What::Pages, it))
        };
        let Some((what, (lead, place, list))) = found else {
            return Ok(None);
        };
        let printed = record_of(what, &answer.act, &answer.scope, text);
        let id = approval::id_of(&printed).map_err(CheckError)?;
        Ok((id == answer.given.id).then(|| Said {
            what,
            lead,
            place,
            list,
            scope: answer.scope.clone(),
            is_yes: answer.is_yes,
            id,
        }))
    }

    /// Whether the question names the item. A branch can move a part after its answer, and another branch cannot.
    fn names(&self, delta: &Delta, item: &Item, is_own: bool) -> bool {
        if self.what != delta.what {
            return false;
        }
        let place = [self.place.clone()];
        let holds = |file: &str| file == self.place || crate::design_library::under(&place, file);
        // The place that the person read has to be a path in the same library folder, for the same language.
        let is_place = || {
            let lang = lang_of(&self.place);
            crate::design_library::under(std::slice::from_ref(&item.folder), &self.place)
                && !self.place.contains(char::is_whitespace)
                && lang.is_some()
                && lang == lang_of(&item.file)
        };
        let is_kept = matches!(delta.what, What::Added | What::Variant);
        let has_moved =
            || is_own && is_kept && !item.now_in.iter().any(|file| holds(file)) && is_place();
        if !holds(&item.file) && !has_moved() {
            return false;
        }
        let between = if delta.what == What::Variant {
            " "
        } else {
            ", "
        };
        let is_listed = self.list.split(between).any(|name| name == item.name);
        match delta.what {
            What::Variant => {
                self.lead == delta.lead && (is_listed || self.list == listed(&names(delta), " "))
            }
            What::Added | What::Removed => {
                self.lead == item.name
                    || is_listed
                    || self.lead == delta.lead
                        && !self.list.is_empty()
                        && self.list == others(delta)
            }
            What::Folder | What::Pages => self.lead == delta.lead,
            What::Rules => self.list == delta.more,
        }
    }
}

const MANY_START: &str = "Let this branch change the design library in many places? It has ";
const MANY_END: &str = ". The yes also holds for the parts that this branch changes later.";

/// The question on all changes of parts at once. Its counts are those of the time when it was asked.
fn many_record(scope: &str, question: &str) -> String {
    json!({
        "act": MANY_ACT,
        "scope": scope,
        "question": question,
        "options": [
            {"label": "Yes", "consequence": "Each change of a part in this branch stands, also a later one."},
            {"label": "No", "consequence": "The library keeps its parts, and the task uses them."},
        ],
        "recommended": 2,
        "kind": "act",
    })
    .to_string()
}

const KINDS: [(What, &str); 4] = [
    (What::Added, "new parts"),
    (What::Variant, "parts with new variants"),
    (What::Removed, "removed parts"),
    (What::Folder, "new library folders"),
];

/// The number of the changes of each kind, and the first names.
fn many_said(deltas: &[&Delta]) -> String {
    let counts = KINDS.iter().filter_map(|(what, words)| {
        let count = deltas.iter().filter(|delta| delta.what == *what).count();
        (count > 0).then(|| format!("{count} {words}"))
    });
    let counts: Vec<String> = counts.collect();
    let names = deltas.iter().take(NAMED);
    let names = names.map(|delta| delta.lead.chars().take(60).collect::<String>());
    let names: Vec<String> = names.collect();
    format!("{}. The first are {}", counts.join(", "), names.join(", "))
}

fn is_for_many(answer: &Answered) -> Result<bool, CheckError> {
    let text = &answer.given.question;
    let inner = text
        .strip_prefix(MANY_START)
        .and_then(|it| it.strip_suffix(MANY_END));
    let is_count = |one: &str| {
        let found = one.split_once(' ');
        found.is_some_and(|(count, words)| {
            count.parse::<u32>().is_ok() && KINDS.iter().any(|(_, kind)| *kind == words)
        })
    };
    let is_printed = inner
        .and_then(|it| it.split_once(". The first are "))
        .is_some_and(|(counts, names)| {
            counts.split(", ").all(is_count) && names.split(", ").all(|name| !name.contains(' '))
        });
    let id = approval::id_of(&many_record(&answer.scope, text)).map_err(CheckError)?;
    Ok(answer.act == MANY_ACT && is_printed && id == answer.given.id)
}

/// The question for all changes of parts of a branch, when they are too many to ask for each.
pub(crate) struct Many<'d> {
    pub deltas: Vec<&'d Delta>,
    pub standing: Standing,
    pub said: String,
    pub record: String,
}

/// The changes that get one question together, and those that get their own.
pub(crate) fn split<'d>(
    root: &Path,
    owed: Vec<&'d Asked>,
    branch: Option<&str>,
) -> Result<(Option<Many<'d>>, Vec<&'d Asked>), CheckError> {
    let is_one_of_many = |(delta, standing): &Asked| {
        KINDS.iter().any(|(what, _)| *what == delta.what) && !matches!(standing, Standing::No(_))
    };
    let count = owed.iter().filter(|one| is_one_of_many(one)).count();
    // Without a branch each question stands for its own files.
    if count <= MOST_ASKED || branch.is_none() {
        return Ok((None, owed));
    }
    let (many, single): (Vec<_>, Vec<_>) = owed.into_iter().partition(|one| is_one_of_many(one));
    let deltas: Vec<&Delta> = many.into_iter().map(|(delta, _)| delta).collect();
    let scope = scope(branch, "");
    let said = many_said(&deltas);
    let answers = answers(root)?;
    let mut own = answers.all.iter().filter(|one| one.scope == scope);
    let standing = match own.next_back() {
        Some(one) if !one.is_yes && is_for_many(one)? => Standing::No(one.given.id.clone()),
        _ => match approval::find(root, MANY_ACT, &scope).map_err(CheckError)? {
            Answer::Open(id) => Standing::Open(id),
            _ => Standing::NotAsked,
        },
    };
    let record = many_record(&scope, &format!("{MANY_START}{said}{MANY_END}"));
    let many = Many {
        deltas,
        standing,
        said,
        record,
    };
    Ok((Some(many), single))
}

struct Answers {
    /// Those to the question on many parts.
    all: Vec<Answered>,
    each: Vec<Said>,
}

fn answers(root: &Path) -> Result<Answers, CheckError> {
    let starts = [PART_ACT, RULES_ACT, PAGES_ACT, MANY_ACT];
    let wanted = |act: &str| starts.iter().any(|start| act.starts_with(start));
    let given = approval::answered(root, &wanted).map_err(CheckError)?;
    let (all, each): (Vec<_>, Vec<_>) = given.into_iter().partition(|one| one.act == MANY_ACT);
    let mut found = Vec::new();
    for answer in &each {
        found.extend(Said::read(answer)?);
    }
    Ok(Answers { all, each: found })
}

/// What an answer means for one item.
type Verdict = Option<Result<(), String>>;

fn verdict(answer: Option<&Said>) -> Verdict {
    answer.map(|said| {
        if said.is_yes {
            Ok(())
        } else {
            Err(said.id.clone())
        }
    })
}

/// Whether a line of approved changes leads from the old rules to the new ones.
fn is_chained(each: &[Said], more: &str) -> bool {
    let Some((from, to)) = more.split_once('-') else {
        return false;
    };
    let mut steps: Vec<(&str, &str)> = Vec::new();
    for said in each.iter().filter(|said| said.what == What::Rules) {
        let Some(step) = said.list.split_once('-') else {
            continue;
        };
        steps.retain(|known| *known != step);
        if said.is_yes {
            steps.push(step);
        }
    }
    let mut reached = BTreeSet::from([from]);
    loop {
        let next = steps
            .iter()
            .find(|(start, end)| reached.contains(start) && !reached.contains(end));
        match next {
            Some((_, end)) => reached.insert(end),
            None => return reached.contains(to),
        };
    }
}

/// What the person said to each change. What a delta still owes is all that it holds afterwards. The yes of a task also counts in a release, for a change that landed as the person saw it.
pub(crate) fn standings(
    root: &Path,
    deltas: Vec<Delta>,
    branch: Option<&str>,
    landed: impl FnOnce() -> Result<Vec<Delta>, CheckError>,
) -> Result<Vec<Asked>, CheckError> {
    if deltas.is_empty() {
        return Ok(Vec::new());
    }
    let answers = answers(root)?;
    let branch_scope = branch.map(|_| scope(branch, ""));
    let mut has_all = false;
    for answer in &answers.all {
        if Some(&answer.scope) == branch_scope.as_ref() && is_for_many(answer)? {
            has_all = answer.is_yes;
        }
    }
    let is_many = |what: What| KINDS.iter().any(|(kind, _)| *kind == what);
    let own = |delta: &Delta, item: &Item| -> Verdict {
        // An answer that was given without a branch stands for the same files on each branch.
        let texts = scope(None, &delta.text);
        let is_here =
            |said: &&Said| Some(&said.scope) == branch_scope.as_ref() || said.scope == texts;
        let mut found = answers.each.iter().rev().filter(is_here);
        let found = verdict(found.find(|said| said.names(delta, item, true)));
        found.or_else(|| (has_all && is_many(delta.what)).then_some(Ok(())))
    };
    let mut all: Vec<(Delta, Vec<Verdict>)> = Vec::new();
    for delta in deltas {
        let verdicts = delta.items.iter().map(|item| own(&delta, item)).collect();
        all.push((delta, verdicts));
    }
    if all.iter().any(|(_, verdicts)| verdicts.contains(&None)) {
        let landed = landed()?;
        let mut for_many = false;
        for answer in &answers.all {
            for_many |= answer.is_yes && is_for_many(answer)?;
        }
        for (delta, verdicts) in &mut all {
            let same = landed.iter().filter(|old| {
                old.what == delta.what && (delta.what != What::Rules || old.more == delta.more)
            });
            let same: Vec<&Delta> = same.collect();
            for (item, verdict_now) in delta.items.iter().zip(verdicts) {
                let has_landed = same.iter().any(|old| {
                    let is_part = delta.what != What::Variant || old.lead == delta.lead;
                    let mut items = old.items.iter();
                    is_part && items.any(|one| (&one.name, &one.file) == (&item.name, &item.file))
                });
                if verdict_now.is_some() || !has_landed {
                    continue;
                }
                if delta.what == What::Rules {
                    *verdict_now = is_chained(&answers.each, &delta.more).then_some(Ok(()));
                    continue;
                }
                let mut found = answers.each.iter().rev();
                // A no of another task is no answer here, but it takes an older yes back.
                let newest = found.find(|said| said.names(delta, item, false));
                *verdict_now = match newest {
                    Some(said) => said.is_yes.then_some(Ok(())),
                    None => (for_many && is_many(delta.what)).then_some(Ok(())),
                };
            }
        }
    }
    let mut asked = Vec::new();
    for (mut delta, verdicts) in all {
        let refused = verdicts.iter().flatten().find_map(|one| one.clone().err());
        let open = delta.items.iter().zip(&verdicts);
        let open: Vec<Item> = open
            .filter(|(_, verdict)| !matches!(verdict, Some(Ok(()))))
            .map(|(item, _)| item.clone())
            .collect();
        if open.is_empty() {
            asked.push((delta, Standing::Yes));
            continue;
        }
        if open.len() < delta.items.len() && delta.what != What::Variant {
            delta.lead = lead_of(&delta.place, &open);
            if let Some(first) = open.iter().find(|item| item.name == delta.lead) {
                delta.file.clone_from(&first.file);
                delta.line = None;
            }
        }
        delta.items = open;
        let standing = match refused {
            Some(id) => Standing::No(id),
            None => match approval::find(root, &act(&delta), &scope(branch, &delta.text)) {
                Ok(Answer::Open(id)) => Standing::Open(id),
                Ok(_) => Standing::NotAsked,
                Err(why) => return Err(CheckError(why)),
            },
        };
        asked.push((delta, standing));
    }
    Ok(asked)
}
