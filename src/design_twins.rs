//! A part that a change builds again under a name that the app has, or puts beside the tiers of its parts.

use crate::added_places::is_test;
use crate::design_library::{likeness, pieces, under, without_platform};
use crate::design_parts::{ending, is_aside, parse, script};
use crate::design_proof::{COPY, LEAST_COPY};
use crate::git::{self, Change};
use crate::git_renames::Renames;
use crate::project::Screens;
use crate::report::Location;
use crate::work::CheckError;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const TWICE: &str = "part-twice";
const OUTSIDE: &str = "part-outside-tiers";
const COPIED: &str = "part-copy";
const TIERS: [(&str, &str); 8] = [
    ("atom", "atoms"),
    ("atoms", "atoms"),
    ("molecule", "molecules"),
    ("molecules", "molecules"),
    ("organism", "organisms"),
    ("organisms", "organisms"),
    ("template", "templates"),
    ("templates", "templates"),
];
const HOLDERS: [&str; 7] = [
    "components",
    "widgets",
    "ui",
    "atoms",
    "molecules",
    "organisms",
    "templates",
];
const SCREENS: [&str; 7] = [
    "screens", "screen", "pages", "page", "routes", "views", "features",
];
const PLAIN: [&str; 5] = ["index", "main", "types", "styles", "utils"];

/// What the check sees of the change.
pub(crate) struct Seen<'s> {
    pub root: &'s Path,
    pub base: &'s str,
    /// The files at the base, or none when the base is no commit.
    pub before: Option<&'s git::Listed>,
    /// The base texts that the design job has read.
    pub texts: &'s BTreeMap<String, Option<String>>,
    pub renames: &'s Renames<'s>,
    pub changes: &'s [Change],
    pub files: &'s BTreeSet<String>,
    pub read: &'s dyn Fn(&str) -> Option<String>,
}

fn tier(folder: &str) -> Option<&'static str> {
    TIERS
        .iter()
        .find(|(name, _)| *name == folder)
        .map(|(_, kind)| *kind)
}

/// The name of a part: its file name without the ending and without the ending of a platform.
fn name_of(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let plain = without_platform(file);
    plain
        .rsplit_once('.')
        .map_or(plain.clone(), |(name, _)| name.to_owned())
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The folder above the first folder of parts, or none when the file is no part.
fn app_of(path: &str) -> Option<&str> {
    let is_part = ["tsx", "jsx", "vue", "svelte", "astro", "dart"].contains(&ending(path))
        && !is_aside(path)
        && !is_test(path)
        && !PLAIN.contains(&name_of(path).as_str());
    let folders: Vec<&str> = path.split('/').collect();
    let folders = folders.get(..folders.len().saturating_sub(1))?;
    let is_aside_the_app = |folder: &&str| SCREENS.contains(folder) || folder.starts_with('.');
    if !is_part || folders.iter().any(is_aside_the_app) {
        return None;
    }
    let at = folders.iter().position(|folder| HOLDERS.contains(folder))?;
    let length: usize = folders
        .get(..at)?
        .iter()
        .map(|folder| folder.len() + 1)
        .sum();
    Some(path.get(..length)?.trim_end_matches('/'))
}

type Parents = BTreeMap<String, BTreeSet<&'static str>>;

/// The nearest folder above a file that holds tier folders, and its folder below that one, when that is no tier.
fn beside<'p>(path: &'p str, parents: &Parents) -> Option<(&'p str, &'p str)> {
    let parent = parents
        .keys()
        .filter(|parent| under(std::slice::from_ref(*parent), path))
        .max_by_key(|parent| parent.len())?;
    let rest = path.get(parent.len() + 1..)?;
    let (next, _) = rest.split_once('/')?;
    if tier(next).is_some() {
        return None;
    }
    Some((
        path.get(..parent.len())?,
        path.get(..parent.len() + 1 + next.len())?,
    ))
}

/// The folders that hold at least two kinds of tier, one of them atoms or molecules.
fn tier_parents(files: &BTreeSet<String>) -> Parents {
    let mut parents = Parents::new();
    for file in files.iter().filter(|file| app_of(file).is_some()) {
        let mut at = 0;
        for folder in file.split('/') {
            if let Some(kind) = tier(folder)
                && at > 0
                && at + folder.len() < file.len()
            {
                let parent = file.get(..at - 1).unwrap_or_default();
                parents.entry(parent.to_owned()).or_default().insert(kind);
            }
            at += folder.len() + 1;
        }
    }
    parents.retain(|_, kinds| {
        kinds.len() > 1 && (kinds.contains("atoms") || kinds.contains("molecules"))
    });
    parents
}

fn is_re_export(path: &str, text: &str) -> bool {
    let Some(tree) = script(path).and_then(|grammar| parse(text, &grammar)) else {
        return false;
    };
    let root = tree.root_node();
    let mut walk = root.walk();
    let statements: Vec<_> = root
        .named_children(&mut walk)
        .filter(|node| node.kind() != "comment")
        .collect();
    let source = |node: tree_sitter::Node<'_>| {
        let from = node.child_by_field_name("source")?;
        let quoted = text.get(from.byte_range())?;
        let spec = quoted.trim_matches(|sign| matches!(sign, '"' | '\''));
        let last = spec.rsplit('/').next().unwrap_or(spec);
        Some(last.split('.').next().unwrap_or(last).to_owned())
    };
    let own = name_of(path);
    !root.has_error()
        && !statements.is_empty()
        && statements
            .iter()
            .all(|node| node.kind() == "export_statement" && source(*node).is_some())
        && statements
            .iter()
            .any(|node| source(*node).as_deref() == Some(own.as_str()))
}

type Key<'f> = (&'f str, String);

/// Where a part stands: beside the tiers of the nearest folder that holds them, with its own folder there, or elsewhere.
#[derive(Clone, Copy)]
enum Place<'f> {
    Beside(&'f str, &'f str),
    Elsewhere,
}

/// One part: the files of one name, without the ending of a platform, in one folder.
struct Part<'f> {
    app: &'f str,
    files: Vec<&'f str>,
    place: Place<'f>,
}

/// The parts of one state, made once; every rule reads these.
struct Parts<'f> {
    parents: Parents,
    all: BTreeMap<Key<'f>, Part<'f>>,
    named: BTreeMap<(String, String), Vec<Key<'f>>>,
}

impl<'f> Parts<'f> {
    fn of(files: &'f BTreeSet<String>) -> Parts<'f> {
        let parents = tier_parents(files);
        let mut all: BTreeMap<Key<'f>, Part<'f>> = BTreeMap::new();
        for file in files {
            let Some(app) = app_of(file) else {
                continue;
            };
            let place = beside(file, &parents).map_or(Place::Elsewhere, |(parent, folder)| {
                Place::Beside(parent, folder)
            });
            let part = all.entry((folder_of(file), name_of(file))).or_insert(Part {
                app,
                files: Vec::new(),
                place,
            });
            part.files.push(file);
        }
        let mut named: BTreeMap<(String, String), Vec<Key<'f>>> = BTreeMap::new();
        for (key, part) in &all {
            named
                .entry((part.app.to_owned(), key.1.clone()))
                .or_default()
                .push(key.clone());
        }
        Parts {
            parents,
            all,
            named,
        }
    }

    fn same_name(&self, part: &Part<'_>, name: &str) -> &[Key<'f>] {
        self.named
            .get(&(part.app.to_owned(), name.to_owned()))
            .map_or(&[], Vec::as_slice)
    }
}

/// Each file read and parsed once: whether it is more than a re-export, and the pieces of each part.
struct Texts<'r> {
    read: &'r dyn Fn(&str) -> Option<String>,
    real: RefCell<BTreeMap<String, bool>>,
    pieces: RefCell<BTreeMap<String, Option<BTreeSet<String>>>>,
}

impl Texts<'_> {
    fn is_real_file(&self, path: &str) -> bool {
        if let Some(known) = self.real.borrow().get(path) {
            return *known;
        }
        let is_real = !(self.read)(path).is_some_and(|text| is_re_export(path, &text));
        self.real.borrow_mut().insert(path.to_owned(), is_real);
        is_real
    }

    /// A part whose files only re-export another one is none.
    fn is_real(&self, part: &Part<'_>) -> bool {
        part.files.iter().any(|file| self.is_real_file(file))
    }

    fn pieces(&self, part: &Part<'_>) -> Option<BTreeSet<String>> {
        let first = part.files.first()?;
        if let Some(known) = self.pieces.borrow().get(*first) {
            return known.clone();
        }
        let real = part.files.iter().filter(|file| self.is_real_file(file));
        let texts = real.filter_map(|file| Some(pieces(&(self.read)(file)?, &name_of(file))));
        let found = texts.reduce(|mut all, one| {
            all.extend(one);
            all
        });
        self.pieces
            .borrow_mut()
            .insert((*first).to_owned(), found.clone());
        found
    }
}

/// The part of the app that a new part nearly copies; the files of one part are never compared.
fn copied<'f>(
    key: &Key<'f>,
    part: &Part<'f>,
    now: &Parts<'f>,
    texts: &Texts<'_>,
) -> Option<&'f str> {
    let own = texts.pieces(part)?;
    if own.len() < LEAST_COPY {
        return None;
    }
    let others = now
        .all
        .iter()
        .filter(|(other, one)| *other != key && one.app == part.app);
    let alike = others.filter_map(|(_, other)| {
        let share = likeness(&own, &texts.pieces(other)?);
        (share >= COPY).then_some((share, other.files.first().copied()?))
    });
    alike
        .max_by(|one, two| one.0.total_cmp(&two.0))
        .map(|(_, file)| file)
}

fn found(path: &str, rule: &str, message: String) -> Location {
    Location {
        file: path.to_owned(),
        line: None,
        rule: Some(rule.to_owned()),
        message: Some(message),
    }
}

/// Drops the parts that Git calls moved from a file of the base under their name: they are old ones. Returns those that moved to a new name, which is all that is new in them.
fn drop_moved<'f>(
    seen: &Seen<'_>,
    suspects: &mut BTreeSet<Key<'f>>,
    now: &Parts<'f>,
    old: &BTreeSet<String>,
) -> Result<BTreeSet<Key<'f>>, CheckError> {
    let mut renamed = BTreeSet::new();
    let fresh: BTreeSet<&str> = suspects
        .iter()
        .filter_map(|key| now.all.get(key))
        .flat_map(|part| part.files.iter().copied())
        .filter(|file| !old.contains(*file))
        .collect();
    if fresh.is_empty() || !seen.changes.iter().any(|change| change.deleted) {
        return Ok(renamed);
    }
    let moved = seen.renames.sources(&fresh)?;
    suspects.retain(|key| {
        let files = now.all.get(key).into_iter().flat_map(|part| &part.files);
        let mut from = files.filter_map(|file| moved.get(*file)).peekable();
        if from.peek().is_none() {
            return true;
        }
        let is_renamed = !from.any(|source| name_of(source) == key.1);
        if is_renamed {
            renamed.insert(key.clone());
        }
        is_renamed
    });
    Ok(renamed)
}

/// The texts at the base of the changed files that the rules read there. Git starts only for one that the job has not read.
fn base_texts(
    seen: &Seen<'_>,
    suspects: &BTreeSet<Key<'_>>,
    now: &Parts<'_>,
    before: &Parts<'_>,
    old: &git::Listed,
) -> Result<BTreeMap<String, Option<String>>, CheckError> {
    let mut counted: BTreeSet<&str> = BTreeSet::new();
    for (key, part) in suspects
        .iter()
        .filter_map(|key| Some((key, now.all.get(key)?)))
    {
        let named = before.named.get(&(part.app.to_owned(), key.1.clone()));
        let named = named.into_iter().flatten();
        let read = named
            .filter_map(|key| before.all.get(key))
            .chain(before.all.get(key));
        counted.extend(read.flat_map(|part| part.files.iter().copied()));
    }
    let mut texts = BTreeMap::new();
    let mut unread: Vec<&str> = Vec::new();
    for change in seen.changes {
        let path = change.path.as_str();
        if !counted.contains(path) || !old.files.contains(path) || old.irregular.contains(path) {
            continue;
        }
        match seen.texts.get(path) {
            Some(text) => {
                texts.insert(path.to_owned(), text.clone());
            }
            None => unread.push(path),
        }
    }
    let read = git::bytes_at(seen.root, seen.base, &unread)?;
    let read = read.into_iter().map(|bytes| String::from_utf8(bytes).ok());
    texts.extend(unread.into_iter().map(str::to_owned).zip(read));
    Ok(texts)
}

/// The changed parts of the base outside the library whose text the rule on styles does not read: one that is gone,
/// and one of an ending that it does not know.
pub(crate) fn unstyled<'c>(
    before: &git::Listed,
    changes: &'c [Change],
    library: &[String],
) -> Vec<&'c str> {
    changes
        .iter()
        .filter(|change| change.deleted || !["tsx", "jsx"].contains(&ending(&change.path)))
        .map(|change| change.path.as_str())
        .filter(|path| app_of(path).is_some() && !under(library, path))
        .filter(|path| before.files.contains(*path) && !before.irregular.contains(*path))
        .collect()
}

/// Findings for the parts that a change adds twice or beside the tiers. Git starts only when a changed file may be one.
pub(crate) fn judge(
    seen: &Seen<'_>,
    screens: &Screens,
    library: &[String],
) -> Result<Vec<Location>, CheckError> {
    let texts = Texts {
        read: seen.read,
        real: RefCell::default(),
        pieces: RefCell::default(),
    };
    let now = Parts::of(seen.files);
    let mut suspects: BTreeSet<Key<'_>> = BTreeSet::new();
    for change in seen.changes.iter().filter(|change| !change.deleted) {
        let key = (folder_of(&change.path), name_of(&change.path));
        let Some(part) = now.all.get(&key) else {
            continue;
        };
        let twice = now.same_name(part, &key.1).len() > 1;
        let is_beside = matches!(part.place, Place::Beside(..));
        if (twice || is_beside) && texts.is_real(part) {
            suspects.insert(key);
        }
    }
    let Some(old) = seen.before.filter(|_| !suspects.is_empty()) else {
        return Ok(Vec::new());
    };
    let before = Parts::of(&old.files);
    let renamed = drop_moved(seen, &mut suspects, &now, &old.files)?;
    let bases = base_texts(seen, &suspects, &now, &before, old)?;
    let read_base = |path: &str| match bases.get(path) {
        Some(text) => text.clone(),
        None => (seen.read)(path),
    };
    let then = Texts {
        read: &read_base,
        real: RefCell::default(),
        pieces: RefCell::default(),
    };
    let declared: Vec<String> = screens
        .library
        .iter()
        .chain(&screens.pages)
        .cloned()
        .collect();
    let real_in = |parts: &Parts<'_>, texts: &Texts<'_>, keys: &[Key<'_>]| {
        keys.iter()
            .filter(|key| parts.all.get(*key).is_some_and(|part| texts.is_real(part)))
            .count()
    };
    let mut all = Vec::new();
    for key in &suspects {
        let Some(part) = now.all.get(key) else {
            continue;
        };
        let was_real = before.all.get(key).is_some_and(|part| then.is_real(part));
        let (Some(path), false) = (part.files.first().copied(), was_real) else {
            continue;
        };
        let same = now.same_name(part, &key.1);
        let had = before
            .named
            .get(&(part.app.to_owned(), key.1.clone()))
            .map_or(0, |keys| real_in(&before, &then, keys));
        let count = real_in(&now, &texts, same);
        if count > 1 && count > had {
            let others: Vec<&str> = same
                .iter()
                .filter(|other| *other != key)
                .filter_map(|other| now.all.get(other))
                .filter(|other| texts.is_real(other))
                .filter_map(|other| other.files.first().copied())
                .collect();
            all.push(found(
                path,
                TWICE,
                format!(
                    "this part has the name of {}, which the app already has. Next step: reuse that part, or give this one a name that says its own job; a file that only re-exports the other one is fine",
                    others.join(", ")
                ),
            ));
        }
        let Place::Beside(parent, folder) = part.place else {
            continue;
        };
        if renamed.contains(key) {
            continue;
        }
        let is_declared = declared.iter().any(|named| {
            under(&[parent.to_owned()], named)
                && (named == folder || under(std::slice::from_ref(named), path))
        });
        if is_declared {
            continue;
        }
        if !under(library, path)
            && let Some(original) = copied(key, part, &now, &texts)
        {
            all.push(found(
                path,
                COPIED,
                format!(
                    "this part is nearly a copy of {original}. Next step: give {original} what is missing and use it"
                ),
            ));
        }
        let tiers: Vec<&str> = now
            .parents
            .get(parent)
            .map_or(Vec::new(), |tiers| tiers.iter().copied().collect());
        all.push(found(
            path,
            OUTSIDE,
            format!(
                "this part is in {folder}, beside the tiers {} of {parent} and in none of them, so no tier order holds it. Next step: search those tiers for a part with the same job and reuse it, or move this one into the tier it belongs to",
                tiers.join(", ")
            ),
        ));
    }
    Ok(all)
}
