//! Queries of the Appwrite kits against the tables of the project's own config, and those of the Supabase client against the generated types. The service refuses a query that names a column it does not hold.
mod supabase;

use crate::foreign;
use crate::git::{self, Change};
use crate::plain;
use crate::tsc;
use crate::work::{CheckError, has_modules_folder};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

pub(crate) const UNKNOWN: &str = "query-unknown-column";
pub(crate) const LONG: &str = "query-too-long";
pub(crate) const NO_TABLE: &str = "query-unknown-table";
pub(crate) const RULES: [&str; 3] = [UNKNOWN, LONG, NO_TABLE];

const CONFIGS: [&str; 2] = ["appwrite.config.json", "appwrite.json"];
const TABLES: [(&str, &str); 2] = [("tables", "columns"), ("collections", "attributes")];
/// Each row has these, and no config lists them.
const SYSTEM: [&str; 9] = [
    "",
    "$id",
    "$sequence",
    "$createdAt",
    "$updatedAt",
    "$permissions",
    "$tableId",
    "$collectionId",
    "$databaseId",
];
/// The service takes no longer query.
const LONGEST: usize = 4096;
const CLASS: &str = "Query";
const SELECT: &str = "select";
const METHODS: [&str; 21] = [
    "between",
    "contains",
    "containsAll",
    "containsAny",
    "endsWith",
    "equal",
    "greaterThan",
    "greaterThanEqual",
    "isNotNull",
    "isNull",
    "lessThan",
    "lessThanEqual",
    "notBetween",
    "notContains",
    "notEndsWith",
    "notEqual",
    "notSearch",
    "notStartsWith",
    "orderAsc",
    "orderDesc",
    "startsWith",
];
const SEARCH: &str = "search";
/// The lists of the other services take queries too, and their fields stand in no config.
const SERVICES: [(&str, &str, &str); 6] = [
    (
        "Users",
        "users",
        "name email phone status passwordUpdate registration emailVerification phoneVerification passwordPwned labels impersonator accessedAt userId provider providerUid providerEmail providerAccessTokenExpiry providerId identifier providerType",
    ),
    (
        "Teams",
        "teams",
        "name total billingPlan userId teamId invited joined confirm roles",
    ),
    (
        "Storage",
        "storage",
        "enabled name fileSecurity maximumFileSize encryption antivirus transformations stripMetadata folder signature mimeType sizeOriginal chunksTotal chunksUploaded",
    ),
    (
        "Messaging",
        "messaging",
        "scheduledAt deliveredAt deliveredTotal status description providerType users targets name emailTotal smsTotal pushTotal targetId topicId userId provider type enabled providerId identifier",
    ),
    (
        "Functions",
        "functions",
        "name enabled runtime deploymentId schedule scheduleNext schedulePrevious timeout entrypoint commands installationId trigger status responseStatusCode duration requestMethod requestPath buildSize sourceSize totalSize buildDuration activate type key resourceType resourceId secret",
    ),
    (
        "Account",
        "account",
        "userId provider providerUid providerEmail providerAccessTokenExpiry",
    ),
];
const TEST_FOLDERS: [&str; 5] = [
    "__tests__",
    "integration_test",
    "test",
    "test_driver",
    "tests",
];

type Texts = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) rule: &'static str,
    /// What is wrong, for the person. The same words in the base make an old finding.
    said: String,
}

/// Where the tables of a project are written.
#[derive(Clone, Copy)]
enum Backend {
    Appwrite,
    Supabase,
}

fn is_config(path: &str) -> bool {
    CONFIGS.contains(&path.rsplit('/').next().unwrap_or(path)) && !has_modules_folder(path)
}

fn is_source(root: &Path, path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let is_test = folders.split('/').any(|part| TEST_FOLDERS.contains(&part))
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.starts_with("test_")
        || name.ends_with("_test.dart");
    (tsc::is_source(path) || path.ends_with(".dart"))
        && !is_test
        && !has_modules_folder(path)
        && !foreign::is_foreign(root, path)
}

/// The names of all columns. `None` when no config holds a table.
fn columns(configs: &Texts) -> Option<BTreeSet<String>> {
    let mut all = BTreeSet::new();
    let mut has_table = false;
    for text in configs.values() {
        let Ok(config) = serde_json::from_str::<Value>(text) else {
            continue;
        };
        for (list, inner) in TABLES {
            let tables = config.get(list).and_then(Value::as_array);
            for table in tables.into_iter().flatten() {
                let Some(held) = table.get(inner).and_then(Value::as_array) else {
                    continue;
                };
                has_table = true;
                let keys = held.iter().filter_map(|it| it.get("key")?.as_str());
                all.extend(keys.map(str::to_owned));
            }
        }
    }
    has_table.then_some(all)
}

/// The rest of the text after `sign`, with the space before it left out.
fn after<'t>(text: &'t str, sign: &str) -> Option<&'t str> {
    text.trim_start().strip_prefix(sign)
}

fn word(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let end = text
        .find(|sign: char| !sign.is_alphanumeric() && sign != '_' && sign != '$')
        .unwrap_or(text.len());
    (
        text.get(..end).unwrap_or_default(),
        text.get(end..).unwrap_or_default(),
    )
}

/// A text in quotes and what follows it. The inner `None` is one that is put together at run time.
fn quoted(text: &str, is_dart: bool) -> Option<(Option<String>, &str)> {
    let text = text.trim_start();
    let raw = text
        .strip_prefix('r')
        .filter(|rest| is_dart && rest.starts_with(['\'', '"']));
    let body = raw.unwrap_or(text);
    let quote = body.chars().next().filter(|sign| "'\"".contains(*sign))?;
    let body = body.get(1..)?;
    let mut said = String::new();
    let mut is_known = true;
    let mut signs = body.char_indices();
    while let Some((at, sign)) = signs.next() {
        match sign {
            '\n' => return None,
            '\\' if raw.is_none() => match signs.next()?.1 {
                'n' => said.push('\n'),
                't' => said.push('\t'),
                'r' => said.push('\r'),
                'u' | 'x' => is_known = false,
                other => said.push(other),
            },
            '$' if is_dart && raw.is_none() => is_known = false,
            sign if sign == quote => {
                return Some((is_known.then_some(said), body.get(at + 1..)?));
            }
            other => said.push(other),
        }
    }
    None
}

/// The values of a query up to its end, when each one stands there as written.
fn literals(mut text: &str, is_dart: bool) -> Option<Vec<Value>> {
    let mut all = Vec::new();
    let Some(rest) = after(text, ",") else {
        return after(text, ")").map(|_| all);
    };
    text = rest;
    let is_list = after(text, "[");
    text = is_list.unwrap_or(text);
    loop {
        let end = if is_list.is_some() { "]" } else { ")" };
        if after(text, end).is_some() {
            return Some(all);
        }
        if let Some((said, rest)) = quoted(text, is_dart) {
            all.push(Value::String(said?));
            text = rest;
        } else {
            let end = text.find([',', ']', ')'])?;
            all.push(serde_json::from_str(text.get(..end)?.trim()).ok()?);
            text = text.get(end..)?;
        }
        match after(text, ",") {
            Some(rest) => text = rest,
            None => after(text, end).map(|_| ())?,
        }
    }
}

fn grammar(file: &str) -> tree_sitter::Language {
    if file.ends_with(".dart") {
        tree_sitter_dart::LANGUAGE.into()
    } else if [".ts", ".mts", ".cts"]
        .iter()
        .any(|end| file.ends_with(end))
    {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    } else {
        tree_sitter_typescript::LANGUAGE_TSX.into()
    }
}

fn line(node: &Node<'_>) -> u32 {
    u32::try_from(node.start_position().row + 1).unwrap_or(u32::MAX)
}

fn names<'t>(root: Node<'t>) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        if node.child_count() == 0 && node.kind().ends_with("identifier") {
            found.push(node);
        }
        waiting.extend(node.children(&mut node.walk()));
    }
    found.sort_by_key(Node::start_byte);
    found
}

/// The text with spaces in the place of its comments, so that each other sign keeps its place.
fn without_comments(root: Node<'_>, text: &str) -> String {
    let mut comments = Vec::new();
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        if node.kind().ends_with("comment") {
            comments.push(node.byte_range());
        } else {
            waiting.extend(node.children(&mut node.walk()));
        }
    }
    comments.sort_by_key(|range| range.start);
    let mut clean = String::with_capacity(text.len());
    for range in comments {
        clean.push_str(text.get(clean.len()..range.start).unwrap_or_default());
        clean.extend(std::iter::repeat_n(' ', range.end - clean.len()));
    }
    clean.push_str(text.get(clean.len()..).unwrap_or_default());
    clean
}

/// A file that its grammar reads only in part is read too: a comment and a text still hold no name.
fn judged(file: &str, text: &str, columns: &BTreeSet<String>) -> Vec<Found> {
    let mut found = Vec::new();
    let mut parser = Parser::new();
    if !text.contains(CLASS) || parser.set_language(&grammar(file)).is_err() {
        return found;
    }
    let Some(tree) = parser.parse(text, None) else {
        return found;
    };
    let clean = without_comments(tree.root_node(), text);
    let text = clean.as_str();
    let names = names(tree.root_node());
    let said = |node: &Node<'_>| text.get(node.byte_range()).unwrap_or_default();
    let rest = |node: &Node<'_>| text.get(node.end_byte()..).unwrap_or_default();
    let lists = |node: &Node<'_>| {
        after(rest(node), ".").is_some_and(|rest| word(rest).0.starts_with("list"))
    };
    let fields: BTreeSet<&str> = SERVICES
        .iter()
        .filter(|(class, value, _)| {
            names
                .iter()
                .any(|node| said(node) == *class || said(node) == *value && lists(node))
        })
        .flat_map(|(.., fields)| fields.split(' '))
        .collect();
    let is_known = |name: &str| {
        let first = name.split('.').next().unwrap_or(name);
        name == "*" || SYSTEM.contains(&name) || columns.contains(first) || fields.contains(first)
    };
    let is_dart = file.ends_with(".dart");
    for node in names.iter().filter(|node| said(node) == CLASS) {
        let Some((method, rest)) = after(rest(node), ".").map(word) else {
            continue;
        };
        let Some(rest) = after(rest, "(") else {
            continue;
        };
        let mut add = |rule, name: String| {
            let name = plain::one_line(&name);
            let said = if rule == LONG {
                format!("Query.{method} on `{name}` is longer than {LONGEST} signs")
            } else {
                format!(
                    "Query.{method} names `{name}`, which no table of the Appwrite config holds"
                )
            };
            found.push(Found {
                file: file.to_owned(),
                line: line(node),
                rule,
                said,
            });
        };
        if method == SELECT {
            let mut rest = after(rest, "[").unwrap_or_default();
            while !rest.is_empty() && after(rest, "]").is_none() {
                if let Some((name, next)) = quoted(rest, is_dart) {
                    let is_joined = next.trim_start().starts_with(['+', '\'', '"']);
                    if let Some(name) = name.filter(|name| !is_joined && !is_known(name)) {
                        add(UNKNOWN, name);
                    }
                    rest = next;
                }
                // Another form of a name, such as a constant, is passed over.
                let Some(end) = rest.find([',', ']']) else {
                    break;
                };
                let step = usize::from(rest.get(end..).is_some_and(|it| it.starts_with(',')));
                rest = rest.get(end + step..).unwrap_or_default();
            }
            continue;
        }
        if !METHODS.contains(&method) && method != SEARCH {
            continue;
        }
        let Some((Some(name), rest)) = quoted(rest, is_dart) else {
            continue;
        };
        if after(rest, ",").is_none() && after(rest, ")").is_none() {
            continue;
        }
        if let Some(values) = literals(rest, is_dart) {
            let sent = serde_json::json!({"method": method, "attribute": name, "values": values});
            if sent.to_string().chars().count() > LONGEST {
                add(LONG, name.clone());
            }
        }
        if !is_known(&name) {
            add(UNKNOWN, name);
        }
    }
    found
}

impl Backend {
    fn is_schema(self, path: &str, text: &str) -> bool {
        match self {
            Self::Appwrite => is_config(path),
            Self::Supabase => tsc::is_source(path) && supabase::has_types(text),
        }
    }

    fn asks(self, path: &str, text: &str) -> bool {
        match self {
            Self::Appwrite => text.contains(CLASS),
            Self::Supabase => tsc::is_source(path) && supabase::asks(text),
        }
    }

    fn schemas(self, root: &Path) -> Result<Vec<String>, git::GitError> {
        match self {
            Self::Appwrite => {
                let mut paths = git::tree_paths(root, ".")?;
                paths.retain(|path| is_config(path));
                Ok(paths)
            }
            Self::Supabase => {
                let mut paths = git::paths_with(root, &[supabase::TYPES])?;
                paths.retain(|path| tsc::is_source(path) && !has_modules_folder(path));
                Ok(paths)
            }
        }
    }

    /// The faults of the sources. With no table in `schemas` those of `other` count.
    fn judged(self, sources: &Texts, schemas: &Texts, other: &Texts) -> Vec<Found> {
        let each = sources.iter();
        match self {
            Self::Appwrite => {
                let columns = columns(schemas).or_else(|| columns(other));
                let Some(columns) = columns else {
                    return Vec::new();
                };
                each.flat_map(|(file, text)| judged(file, text, &columns))
                    .collect()
            }
            Self::Supabase => {
                let tables = supabase::tables(schemas).or_else(|| supabase::tables(other));
                let Some(tables) = tables else {
                    return Vec::new();
                };
                each.flat_map(|(file, text)| supabase::judged(file, text, &tables))
                    .collect()
            }
        }
    }
}

pub(crate) fn is_read(path: &str) -> bool {
    is_config(path) || tsc::is_source(path) || path.ends_with(".dart")
}

/// A change of the config alone is judged too, because it can take a column away that code still asks for.
pub(crate) fn reads(changes: &[Change]) -> bool {
    changes.iter().any(|change| is_config(&change.path))
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
}

pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let mut all = Weighed::default();
    let mut texts = Texts::new();
    for change in changes.iter().filter(|change| is_read(&change.path)) {
        texts.extend(present(root, &change.path).map(|text| (change.path.clone(), text)));
    }
    for backend in [Backend::Appwrite, Backend::Supabase] {
        let one = weigh_one(backend, root, (base, changes), &texts)
            .map_err(|error| CheckError(error.0))?;
        all.new.extend(one.new);
        all.old += one.old;
    }
    Ok(all)
}

fn present(root: &Path, path: &str) -> Option<String> {
    String::from_utf8(git::read_project_file(root, path)?).ok()
}

/// `now` holds the changed files.
fn weigh_one(
    backend: Backend,
    root: &Path,
    (base, changes): (&str, &[Change]),
    now: &Texts,
) -> Result<Weighed, git::GitError> {
    let changed: BTreeSet<&str> = changes.iter().map(|change| change.path.as_str()).collect();
    let asks = |path: &str, text: &str| {
        is_source(root, path) && !backend.is_schema(path, text) && backend.asks(path, text)
    };
    let has_schema = matches!(backend, Backend::Appwrite) && reads(changes)
        || now.iter().any(|(path, text)| backend.is_schema(path, text));
    let mut sources = now.clone();
    sources.retain(|path, text| asks(path, text));
    if sources.is_empty() && !has_schema {
        return Ok(Weighed::default());
    }
    let mut schemas = Texts::new();
    for path in backend.schemas(root)? {
        let text = present(root, &path).filter(|text| backend.is_schema(&path, text));
        schemas.extend(text.map(|text| (path, text)));
    }
    if has_schema {
        for path in git::tree_paths(root, ".")? {
            if !changed.contains(path.as_str()) && is_source(root, &path) {
                let text = present(root, &path).filter(|text| asks(&path, text));
                sources.extend(text.map(|text| (path, text)));
            }
        }
    }
    let mut found = backend.judged(&sources, &schemas, &Texts::new());
    found.retain(|one| {
        !sources
            .get(&one.file)
            .is_some_and(|text| crate::tool_output::is_generated(&one.file, text))
    });
    if found.is_empty() {
        return Ok(Weighed::default());
    }
    let mut before = [sources, schemas.clone()];
    for held in &mut before {
        held.retain(|path, _| !changed.contains(path.as_str()));
    }
    for path in changed.iter().filter(|path| is_read(path)) {
        let bytes = git::file_at(root, base, path)?;
        let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            continue;
        };
        let [sources, schemas] = &mut before;
        if backend.is_schema(path, &text) {
            schemas.insert((*path).to_owned(), text);
        } else if is_source(root, path) {
            sources.insert((*path).to_owned(), text);
        }
    }
    // The first tables of a project make no query new.
    let [sources, base_schemas] = &before;
    let mut left = backend.judged(sources, base_schemas, &schemas);
    // The same query in the same file is old, and so is one that moved from another file.
    let mut take = |one: &Found, in_file: bool| {
        let at = left.iter().position(|it| {
            (it.rule, &it.said) == (one.rule, &one.said) && (!in_file || it.file == one.file)
        });
        at.map(|at| left.swap_remove(at)).is_some()
    };
    let total = found.len();
    found.retain(|one| !take(one, true));
    found.retain(|one| !take(one, false));
    Ok(Weighed {
        old: total - found.len(),
        new: found,
    })
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let told = |one: &Found| format!("{}:{}: {}", one.file, one.line, one.said);
        self.new.iter().map(told).collect()
    }
}
