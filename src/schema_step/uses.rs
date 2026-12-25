//! A removal of a column, table or bucket passes when no file of the base and no file of the
//! present tree names it, and no last definition of the migrations. The schema files themselves,
//! the type files that a tool writes from them, prose and lock files are not asked.

use super::definitions::{Definitions, How, Key, REST, Text as Written};
use super::dumps::is_dump;
use super::escapes::behind;
use super::files;
use super::folders::{Kind, is_in, is_rollback, kind_in};
use super::tool_types::is_tool_types;
use super::{Finding, REMOVES};
use crate::own_rules::Judged;
use crate::work::CheckError;
use crate::{git, rules};
use jsonc_parser::{CollectOptions, ParseOptions, ast, parse_to_ast};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Of {
    Table(String),
    /// A column, with the table that holds it.
    Column(String),
    Bucket,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Removal {
    /// The thing, as the finding and the note name it.
    pub(super) thing: String,
    /// The words by which a file can name it.
    pub(super) names: Vec<String>,
    /// A name for people, which code holds only as an identifier.
    pub(super) label: Option<String>,
    pub(super) of: Of,
}

/// A removal that waits until each changed schema file is judged.
pub(super) struct Held {
    pub(super) path: String,
    /// The migrations folder, or the config file, inside which a table name means one table.
    pub(super) folder: String,
    pub(super) finding: Finding,
    pub(super) removal: Removal,
    /// A later statement of the change makes the thing again, so it is emptied.
    pub(super) is_remade: bool,
}

/// A file and a line, where line 0 stands for a file that cannot be read.
type Places = BTreeSet<(String, u32)>;

struct Wanted {
    words: BTreeMap<String, Vec<usize>>,
    /// Names with a space or another mark, which are also looked for as they are written.
    marked: Vec<(String, usize)>,
    longest: usize,
    /// The folded names of the things that stay.
    staying: BTreeSet<String>,
}

/// A name without case and without its marks.
fn folded(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_of_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

impl Wanted {
    fn of<'a>(removals: impl Iterator<Item = &'a Removal>, staying: &BTreeSet<String>) -> Wanted {
        let mut wanted = Wanted {
            words: BTreeMap::new(),
            marked: Vec::new(),
            longest: 0,
            staying: staying.iter().map(|name| folded(name)).collect(),
        };
        for (at, removal) in removals.enumerate() {
            let names = removal.names.iter().map(|name| (name, true));
            for (name, is_written) in names.chain(removal.label.iter().map(|name| (name, false))) {
                let squashed = folded(name);
                if is_written && (squashed.is_empty() || !name.chars().all(is_of_word)) {
                    wanted.marked.push((name.to_lowercase(), at));
                }
                if !squashed.is_empty() {
                    wanted.longest = wanted.longest.max(squashed.len());
                    wanted.words.entry(squashed).or_default().push(at);
                }
            }
        }
        wanted
    }

    /// Adds each line of the file at `path` that names a thing.
    fn search(&self, path: &str, text: &[u8], found: &mut [Places]) {
        self.each(text, &mut |at, number| {
            if let Some(places) = found.get_mut(at) {
                places.insert((path.to_owned(), number));
            }
        });
    }

    /// Calls `hit` with each thing that a line names, and the number of the line. A name is one word or a run of words of an identifier,
    /// so `user_name` is in `getUserName` and `id` is not in `width`. An identifier that is the
    /// whole name of a thing that stays holds no shorter name. A byte that is not UTF-8 ends a word.
    fn each(&self, text: &[u8], hit: &mut impl FnMut(usize, u32)) {
        let (mut joined, mut ends) = (String::new(), Vec::new());
        for (number, line) in (1..).zip(text.split(|byte| *byte == b'\n')) {
            let mut add = |at| hit(at, number);
            for part in line.utf8_chunks().map(|chunk| chunk.valid()) {
                let behind = behind(part).filter_map(|tail| tail.split(|c| !is_of_word(c)).next());
                for identifier in part.split(|c| !is_of_word(c)).chain(behind) {
                    split_words(identifier, &mut joined, &mut ends);
                    let is_stayer = self.staying.contains(&joined);
                    let shortest = if is_stayer { joined.len() } else { 0 };
                    self.runs(&joined, &ends, shortest, &mut add);
                }
                if !self.marked.is_empty() {
                    let part = part.to_lowercase();
                    for (name, at) in &self.marked {
                        if part.contains(name) {
                            add(*at);
                        }
                    }
                }
            }
        }
    }

    fn runs(&self, joined: &str, ends: &[usize], shortest: usize, add: &mut impl FnMut(usize)) {
        for (first, start) in ends.iter().enumerate() {
            for end in ends.iter().skip(first + 1) {
                let run = joined.get(*start..*end);
                let Some(run) = run.filter(|run| run.len() <= self.longest) else {
                    break;
                };
                self.words
                    .get(run)
                    .filter(|_| run.len() >= shortest)
                    .into_iter()
                    .flatten()
                    .copied()
                    .for_each(&mut *add);
            }
        }
    }
}

/// The words of `identifier` in lower case, joined, with the place where each one starts and ends.
/// `getUserID_2` has the words get, user, id and 2, and `userIDs` the words user, id and s.
fn split_words(identifier: &str, joined: &mut String, ends: &mut Vec<usize>) {
    joined.clear();
    ends.clear();
    ends.push(0);
    let mut before: Option<char> = None;
    let mut two_before: Option<char> = None;
    let mut rest = identifier.chars().peekable();
    while let Some(here) = rest.next() {
        if here == '_' || here == '-' {
            (before, two_before) = (None, None);
            continue;
        }
        let mut ahead = rest.clone();
        let (next, after) = (ahead.next(), ahead.next());
        // An `s` alone behind an acronym is its plural, not the start of its last word.
        let is_plural = |s: Option<char>, then: Option<char>| {
            s == Some('s') && !then.is_some_and(char::is_lowercase)
        };
        let starts = before.map_or(!joined.is_empty(), |before| {
            let ends_acronym = before.is_uppercase()
                && next.is_some_and(char::is_lowercase)
                && !is_plural(next, after);
            here.is_uppercase() && (before.is_lowercase() || ends_acronym)
                || here.is_numeric() != before.is_numeric()
                || is_plural(Some(here), next)
                    && before.is_uppercase()
                    && two_before.is_some_and(char::is_uppercase)
        });
        if starts {
            ends.push(joined.len());
        }
        joined.extend(here.to_lowercase());
        (before, two_before) = (Some(here), before);
    }
    if !joined.is_empty() {
        ends.push(joined.len());
    }
}

enum Text<'a> {
    Binary,
    Unreadable,
    Read(Cow<'a, [u8]>),
}

fn text_of<'a>(path: &str, bytes: &'a [u8]) -> Text<'a> {
    let wide = |from: fn([u8; 2]) -> u16| {
        let (units, odd) = bytes.as_chunks::<2>();
        let units: Vec<u16> = units.iter().skip(1).map(|two| from(*two)).collect();
        match String::from_utf16(&units) {
            Ok(text) if odd.is_empty() => Text::Read(Cow::Owned(text.into_bytes())),
            _ => Text::Unreadable,
        }
    };
    if bytes.starts_with(&[0xff, 0xfe]) {
        return wide(u16::from_le_bytes);
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return wide(u16::from_be_bytes);
    }
    // Git calls a file binary by a zero byte near its start. A file that a rule reads is code.
    let is_binary =
        bytes.iter().take(8000).any(|byte| *byte == 0) && rules::reading(path).is_none();
    if is_binary {
        Text::Binary
    } else {
        Text::Read(Cow::Borrowed(bytes))
    }
}

/// The settings of the code that a config file holds beside the stored things, on their lines.
/// The roles and scopes of a function name no stored thing.
fn code_of(text: &str) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parsed = parse_to_ast(text, &CollectOptions::default(), &ParseOptions::default());
    let Some(ast::Value::Object(object)) = parsed.ok().and_then(|parsed| parsed.value) else {
        return text.to_owned();
    };
    let settings = ["functions", "sites", "webhooks"];
    let kept: Vec<_> = settings
        .iter()
        .filter_map(|name| object.get(name))
        .map(|property| property.range.start..property.range.end)
        .collect();
    let left: Vec<_> = settings
        .iter()
        .filter_map(|name| object.get_array(name))
        .flat_map(|list| &list.elements)
        .filter_map(|element| match element {
            ast::Value::Object(one) => Some(one),
            _ => None,
        })
        .flat_map(|one| {
            ["execute", "scopes"]
                .iter()
                .filter_map(|name| one.get(name))
        })
        .map(|property| property.range.start..property.range.end)
        .collect();
    text.char_indices()
        .map(|(at, c)| {
            let is_in =
                |ranges: &[std::ops::Range<usize>]| ranges.iter().any(|one| one.contains(&at));
            if c == '\n' || is_in(&kept) && !is_in(&left) {
                c
            } else {
                ' '
            }
        })
        .collect()
}

fn is_prose(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ending)| {
        ["md", "markdown", "rst", "adoc", "asciidoc"]
            .iter()
            .any(|one| ending.eq_ignore_ascii_case(one))
    })
}

fn is_lock(name: &str) -> bool {
    name.ends_with(".lock")
        || matches!(
            name,
            "package-lock.json"
                | "npm-shrinkwrap.json"
                | "pnpm-lock.yaml"
                | "packages.lock.json"
                | "bun.lockb"
                | "Package.resolved"
                | "go.sum"
                | "atlas.sum"
        )
}

/// A file that a tool of migrations writes beside them.
fn is_record(name: &str) -> bool {
    matches!(
        name,
        "migration_lock.toml" | "_journal.json" | "snapshot.json"
    ) || name.ends_with("_snapshot.json")
}

enum Counted {
    Not,
    Whole,
    Code,
}

/// Which files of the repository are schema files.
struct Schema {
    d1: BTreeSet<String>,
    folders: BTreeSet<String>,
    included: BTreeSet<String>,
}

impl Schema {
    /// `configs` are the config files of the base and of the present tree with their text.
    fn of<'a>(
        top: &Path,
        paths: impl Iterator<Item = &'a String> + Clone,
        configs: &[(String, String)],
    ) -> Result<Schema, CheckError> {
        let d1 = files::d1_folders(top)?;
        let journals: BTreeSet<&str> = paths.clone().map(String::as_str).collect();
        let folders = paths
            .filter_map(|path| match kind_in(path, &d1) {
                Some(Kind::Sql {
                    root,
                    needs_journal,
                }) => {
                    let journal = format!("{root}/meta/_journal.json");
                    (!needs_journal || journals.contains(journal.as_str())).then(|| root.to_owned())
                }
                _ => None,
            })
            .collect();
        let included = configs
            .iter()
            .flat_map(|(path, text)| files::includes(path, text))
            .filter_map(|(_, at)| at.ok())
            .collect();
        Ok(Schema {
            d1,
            folders,
            included,
        })
    }

    fn counts(&self, path: &str) -> Counted {
        let name = path.rsplit('/').next().unwrap_or(path);
        if is_prose(path) || is_lock(name) || self.included.contains(path) {
            return Counted::Not;
        }
        let under = |folder: &String| is_in(path, folder);
        match kind_in(path, &self.d1) {
            Some(Kind::Appwrite) => Counted::Code,
            Some(Kind::Sql { root, .. }) if self.folders.contains(root) => Counted::Not,
            _ if is_record(name) && self.folders.iter().any(under) => Counted::Not,
            _ => Counted::Whole,
        }
    }

    /// Adds the places of one file. A text that cannot be read counts as a use of each thing.
    fn search(&self, wanted: &Wanted, path: &str, bytes: Option<&[u8]>, found: &mut [Places]) {
        let counted = self.counts(path);
        if matches!(counted, Counted::Not) {
            return;
        }
        match bytes.map_or(Text::Unreadable, |bytes| text_of(path, bytes)) {
            Text::Binary => {}
            Text::Unreadable => {
                for places in found {
                    places.insert((path.to_owned(), 0));
                }
            }
            Text::Read(text) if is_tool_types(path, &text) || is_dump(path, &text) => {}
            Text::Read(text) => match (counted, std::str::from_utf8(&text)) {
                (Counted::Code, Ok(config)) => {
                    wanted.search(path, code_of(config).as_bytes(), found);
                }
                _ => wanted.search(path, &text, found),
            },
        }
    }
}

fn is_config(path: &str) -> bool {
    matches!(kind_in(path, &BTreeSet::new()), Some(Kind::Appwrite))
}

/// Where the present tree and where the base name each of the wanted things, in the whole
/// repository, also outside the folder of the project.
fn places(
    root: &Path,
    base: &str,
    wanted: &Wanted,
    count: usize,
) -> Result<[Vec<Places>; 2], CheckError> {
    let top = git::repository(root)?;
    let present: BTreeSet<String> = git::tree_paths(&top, "")?.into_iter().collect();
    let ids = git::blob_ids(&top, base)?;
    // The includes of a config file that is not UTF-8 are not known, so their files count.
    let mut configs = Vec::new();
    for path in present.iter().filter(|path| is_config(path)) {
        let bytes = git::read_project_file(&top, path);
        if let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
            configs.push((path.clone(), text));
        }
    }
    let (paths, held): (Vec<&String>, Vec<&str>) = ids
        .iter()
        .filter(|(path, _)| is_config(path))
        .map(|(path, id)| (path, id.as_str()))
        .unzip();
    for (path, bytes) in paths.into_iter().zip(git::blobs(&top, &held)?) {
        if let Ok(text) = String::from_utf8(bytes) {
            configs.push((path.clone(), text));
        }
    }
    let schema = Schema::of(&top, present.iter().chain(ids.keys()), &configs)?;
    let mut now = vec![Places::new(); count];
    for path in &present {
        if matches!(schema.counts(path), Counted::Not) || !git::is_project_file(&top, path) {
            continue;
        }
        let bytes = fs::read(top.join(path)).ok();
        schema.search(wanted, path, bytes.as_deref(), &mut now);
    }
    // A file of the base that is the same now was searched above.
    let changed: BTreeSet<String> = git::changes(&top, base)?
        .into_iter()
        .map(|change| change.path)
        .collect();
    let (paths, held): (Vec<&String>, Vec<&str>) = ids
        .iter()
        .filter(|(path, _)| changed.contains(*path) || !present.contains(*path))
        .filter(|(path, _)| !matches!(schema.counts(path), Counted::Not))
        .map(|(path, id)| (path, id.as_str()))
        .unzip();
    let mut before = vec![Places::new(); count];
    for (path, bytes) in paths.into_iter().zip(git::blobs(&top, &held)?) {
        schema.search(wanted, path, Some(&bytes), &mut before);
    }
    Ok([now, before])
}

/// Where the definitions of its folder name each removed thing, with what they are called.
fn defined(
    held: &[Held],
    wanted: &Wanted,
    definitions: &BTreeMap<String, Definitions>,
) -> Vec<BTreeMap<(String, u32), String>> {
    let mut found = vec![BTreeMap::new(); held.len()];
    for (folder, definitions) in definitions {
        // One search of a definition answers for each removal of the folder.
        let mut searched: BTreeMap<&Key, BTreeMap<usize, Places>> = BTreeMap::new();
        let mine = held.iter().enumerate().zip(&mut found);
        for ((index, one), found) in mine.filter(|((_, one), _)| one.folder == *folder) {
            for (key, how) in definitions.that_can_use(&one.removal) {
                match how {
                    How::Surely(path, line) => {
                        found.insert((path.to_owned(), line), key.shown());
                    }
                    How::Words(texts) => {
                        let search = |texts: &[Written]| {
                            let mut hits: BTreeMap<usize, Places> = BTreeMap::new();
                            for one in texts {
                                wanted.each(one.text.as_bytes(), &mut |removal, line| {
                                    let line = one.line.saturating_add(line - 1);
                                    let places = hits.entry(removal).or_default();
                                    places.insert((one.path.clone(), line));
                                });
                            }
                            hits
                        };
                        // A text that was cut for this removal answers for no other one.
                        let cut;
                        let hits = match texts {
                            Cow::Borrowed(texts) => {
                                &*searched.entry(key).or_insert_with(|| search(texts))
                            }
                            Cow::Owned(texts) => {
                                cut = search(&texts);
                                &cut
                            }
                        };
                        for place in hits.get(&index).into_iter().flatten() {
                            found.insert(place.clone(), key.shown());
                        }
                    }
                }
            }
        }
    }
    found
}

/// The first two definitions that name a thing.
fn listed(found: &BTreeMap<(String, u32), String>) -> String {
    let first: Vec<String> = found
        .iter()
        .take(2)
        .map(|((path, line), name)| format!("{name} at {path}:{line}"))
        .collect();
    let (word, verb) = if found.len() == 1 {
        ("place", "names")
    } else {
        ("places", "name")
    };
    format!(
        "{} still {verb} it ({} {word})",
        first.join(" and "),
        found.len()
    )
}

fn shown(places: &Places) -> String {
    let first: Vec<String> = places
        .iter()
        .take(2)
        .map(|(path, line)| match line {
            0 => format!("{path}, which cannot be read"),
            line => format!("{path}:{line}"),
        })
        .collect();
    let word = if places.len() == 1 { "place" } else { "places" };
    format!("{} ({} {word})", first.join(" and "), places.len())
}

/// Blocks each removal of a thing that a file names, and names each one that passes.
pub(super) fn settle(
    root: &Path,
    base: &str,
    mut held: Vec<Held>,
    staying: &BTreeSet<String>,
    definitions: &BTreeMap<String, Definitions>,
    judged: &mut Judged,
) -> Result<(), CheckError> {
    if held.is_empty() {
        return Ok(());
    }
    // A column of a table that goes whole is judged with its table. A rollback file does not run.
    let whole: BTreeSet<(String, String)> = held
        .iter()
        .filter(|one| !is_rollback(&one.path))
        .filter_map(|one| match &one.removal.of {
            Of::Table(table) => Some((one.folder.clone(), table.clone())),
            _ => None,
        })
        .collect();
    held.retain(|one| match &one.removal.of {
        Of::Column(table) => !whole.contains(&(one.folder.clone(), table.clone())),
        _ => true,
    });
    let wanted = Wanted::of(held.iter().map(|one| &one.removal), staying);
    let [now, before] = places(root, base, &wanted, held.len())?;
    let defined = defined(&held, &wanted, definitions);
    let found = now.into_iter().zip(before).zip(defined);
    for (one, ((now, before), defined)) in held.into_iter().zip(found) {
        let Held {
            path,
            finding,
            removal,
            is_remade,
            ..
        } = one;
        let mut said = vec![finding.message];
        if !now.is_empty() {
            said.push(format!("it is still named at {}", shown(&now)));
            said.push("take these uses out in a change of its own first".into());
        } else if !before.is_empty() {
            said.push(format!(
                "the code that runs now names it at {} and still runs while the push happens",
                shown(&before)
            ));
            said.push("take these uses out in a change of its own first".into());
        }
        let is_unread = defined.values().any(|name| name == REST);
        if !defined.is_empty() {
            said.push(listed(&defined));
            said.push(if is_unread {
                "a migration that ran cannot be changed, so keep it".into()
            } else {
                "put a new definition without the name into a migration first, or drop it there"
                    .into()
            });
        }
        if said.len() == 1 {
            let emptied = if is_remade {
                format!("; {} is made again, so it is emptied", removal.thing)
            } else {
                String::new()
            };
            judged.let_through(format!(
                "{path}:{} the removal of {} is let through, because no use of it was found{emptied}; its stored values are gone after the push",
                finding.line, removal.thing
            ));
            continue;
        }
        said.push(if is_unread {
            "no approval exists".into()
        } else {
            "then remove it; no other approval exists".into()
        });
        judged.report(&path, finding.line, REMOVES, said.join("; "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Of, Places, Removal, Schema, Wanted, split_words};
    use std::collections::BTreeSet;

    fn wanted(name: &str) -> Wanted {
        let removal = Removal {
            thing: name.to_owned(),
            names: vec![name.to_owned()],
            label: None,
            of: Of::Bucket,
        };
        Wanted::of(std::iter::once(&removal), &BTreeSet::new())
    }

    fn lines(name: &str, path: &str, bytes: Option<&[u8]>) -> Vec<u32> {
        let schema = Schema {
            d1: BTreeSet::new(),
            folders: BTreeSet::new(),
            included: BTreeSet::new(),
        };
        let mut found = [Places::new()];
        schema.search(&wanted(name), path, bytes, &mut found);
        found.iter().flatten().map(|(_, line)| *line).collect()
    }

    #[test]
    fn an_identifier_is_split_into_its_words() {
        for (identifier, words) in [
            ("getUserID_2", vec!["get", "user", "id", "2"]),
            ("HTTPServer-url", vec!["http", "server", "url"]),
            ("userIDs", vec!["user", "id", "s"]),
            ("SKUsByID", vec!["sku", "s", "by", "id"]),
            ("IPsec", vec!["i", "psec"]),
            ("__a__b", vec!["a", "b"]),
            ("v2Name", vec!["v", "2", "name"]),
            ("_", vec![]),
        ] {
            let (mut joined, mut ends) = (String::new(), Vec::new());
            split_words(identifier, &mut joined, &mut ends);
            let found: Vec<&str> = ends
                .windows(2)
                .filter_map(|two| joined.get(*two.first()?..*two.last()?))
                .collect();
            assert_eq!(found, words, "{identifier}");
        }
    }

    #[test]
    fn a_text_is_read_also_when_it_is_not_utf_8_and_a_binary_file_is_not() {
        let wide: Vec<u8> = std::iter::once(0xfeff)
            .chain("a\nnick = 1".encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(lines("nick", "a.cs", Some(&wide)), [2]);
        assert_eq!(lines("nick", "a.txt", Some(b"caf\xe9 nick")), [1]);
        assert_eq!(lines("nick", "a.bin", Some(b"\0 nick")), [0; 0]);
        assert_eq!(lines("nick", "a.ts", Some(b"\0 nick")), [1]);
    }

    #[test]
    fn the_types_that_a_tool_wrote_are_read_in_utf_16_too() {
        // PowerShell writes UTF-16 with a byte-order mark.
        let wide = |text: &str| -> Vec<u8> {
            let units = std::iter::once(0xfeff).chain(text.encode_utf16());
            units.flat_map(u16::to_le_bytes).collect()
        };
        let types = "export type Database = {\n  public: { Tables: { p: { nick: string } } }\n}\n";
        assert_eq!(lines("nick", "a.ts", Some(&wide(types))), [0; 0]);
        let beside = format!("{types}export const nick = 1\n");
        assert_eq!(lines("nick", "a.ts", Some(&wide(&beside))), [2, 4]);
    }

    #[test]
    fn a_text_that_cannot_be_read_counts_as_a_use() {
        assert_eq!(lines("nick", "a.ts", None), [0]);
        assert_eq!(lines("nick", "a.cs", Some(b"\xff\xfe\x00\xd8")), [0]);
        assert_eq!(lines("nick", "README.md", None), [0; 0]);
    }

    #[test]
    fn a_name_with_a_space_is_found_as_written_and_as_an_identifier() {
        for text in ["SELECT \"Nick Name\"", "nickName", "NICK_NAME"] {
            assert_eq!(
                lines("nick name", "a.sql", Some(text.as_bytes())),
                [1],
                "{text}"
            );
        }
        assert_eq!(lines("nick name", "a.sql", Some(b"nick, name")), [0; 0]);
    }
}
