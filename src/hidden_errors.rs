use crate::git::{self, GitError};
use crate::rules;
use crate::work::has_modules_folder;
use ast_grep_language::{Language as _, LanguageExt, SupportLang as Language};
use std::ops::RangeInclusive;
use std::path::Path;
use tree_sitter::{Node, Parser};

const LISTED: usize = 10;
const QUESTION: &str = "Can the caller tell this failure from a normal answer? If not, what does the user or operator see during an outage? Answer this for each place below, where an added line turns the error of an outside call into an empty or fixed result. Report a place only when the answer is a defect: a harmless fallback is none, and a comment beside the code does not settle it.";

const TEST_FOLDERS: &str =
    "test tests __tests__ integration_test test_driver e2e fixtures __mocks__ cypress";
const FUNCTIONS: &str = "arrow_function function_expression function_declaration generator_function generator_function_declaration method_definition local_function_declaration function_definition lambda";
const CALLS: &str = "call_expression call cascade_call_expression";
const NAMES: &str = "identifier property_identifier private_property_identifier shorthand_property_identifier shorthand_property_identifier_pattern";
/// Forms that act or that build a value at run time, so a handler with one of them does more than give a fixed value.
const ACTS: &str = "await_expression await assignment_expression augmented_assignment_expression update_expression named_expression throw_expression yield_expression yield list_comprehension dictionary_comprehension set_comprehension generator_expression";

/// Calls that read a body that is already there, or that parse a text.
const READERS: &str = "json text formData arrayBuffer blob bytes clone parse tryParse parseAsync safeParse safeParseAsync stringify jsonDecode jsonEncode decode encode";
const CLEANUPS: &str = "delete remove unlink rm close cancel dispose abort rollback clean cleanup";
/// Calls that only pass on what their object or their arguments do.
const PASSES: &str =
    "all allSettled race any wait then catch catchError finally whenComplete resolve map";
const STORAGES: &str = "localStorage sessionStorage caches indexedDB";
const PYTHON_READS: &str = "urlopen open read_text read_bytes";
const PYTHON_CLIENTS: [&str; 6] = ["requests", "httpx", "aiohttp", "session", "client", "http"];

/// A caught type with one of these words names a wrong text or an absent value, and no outage.
const EXPECTED: &str =
    "Format Parse Syntax Decode NotFound ValueError KeyError TypeError ImportError";
const EMPTIES: &str = "dict list set tuple frozenset Set Map List empty";
/// Nodes below one expression. No code of a person has more, and a deeper one could end the stack.
const LEVELS: usize = 400;

/// The question of the brief with the added places that hide the error of an outside call, or an empty text without one.
pub(crate) fn question(root: &Path, from: &str, to: &str) -> Result<String, GitError> {
    let mut places = Vec::new();
    for file in git::texts_between(root, from, to, is_read)? {
        let found = hidden(&file.path, &file.text);
        if found.is_empty() || rules::is_generated(&file.path, &file.text) {
            continue;
        }
        let added = file.added();
        places.extend(found.into_iter().filter_map(|lines| {
            let line = added.range(lines).next()?;
            Some(format!("  {}:{line}\n", file.path))
        }));
    }
    places.dedup();
    if places.is_empty() {
        return Ok(String::new());
    }
    let more = places.len().saturating_sub(LISTED);
    let shown: String = places.into_iter().take(LISTED).collect();
    let rest = match more {
        0 => String::new(),
        _ => format!("  and {more} more\n"),
    };
    Ok(format!("{QUESTION}\n{shown}{rest}\n"))
}

pub(crate) fn has(list: &str, name: &str) -> bool {
    list.split(' ').any(|one| one == name)
}

pub(crate) fn language(path: &str) -> Option<Language> {
    Language::from_path(path).filter(|language| {
        matches!(
            language,
            Language::TypeScript
                | Language::Tsx
                | Language::JavaScript
                | Language::Python
                | Language::Dart
        )
    })
}

pub(crate) fn is_read(path: &str) -> bool {
    language(path).is_some() && !has_modules_folder(path) && !is_test(path)
}

pub(crate) fn is_test(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    folders.split('/').any(|folder| has(TEST_FOLDERS, folder))
        || [".test", ".spec", ".e2e", "_test", "_spec"]
            .iter()
            .any(|end| stem.ends_with(end))
        || name.starts_with("test_")
        || name == "conftest.py"
}

/// The first and the last line of each handler that hides an error, in the order of the text.
fn hidden(path: &str, text: &str) -> Vec<RangeInclusive<u32>> {
    let Some(language) = language(path) else {
        return Vec::new();
    };
    let is_possible = match language {
        Language::Python => text.contains("except"),
        Language::Dart => text.contains("catch") || text.contains("on "),
        _ => text.contains("catch"),
    };
    let mut parser = Parser::new();
    if !is_possible || parser.set_language(&language.get_ts_language()).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let source = Source { text, language };
    let mut found = Vec::new();
    let mut waiting = vec![tree.root_node()];
    while let Some(node) = waiting.pop() {
        waiting.extend(children(node));
        match node.kind() {
            "try_statement" if !node.has_error() => found.extend(source.tried(node)),
            "call_expression" if !node.has_error() => found.extend(source.promised(node)),
            _ => {}
        }
    }
    found.sort_by_key(|lines| (*lines.start(), *lines.end()));
    found
}

pub(crate) fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.named_children(&mut node.walk())
        .filter(|child| !child.kind().contains("comment"))
        .collect()
}

pub(crate) fn lines(first: Node<'_>, last: Node<'_>) -> RangeInclusive<u32> {
    let line = |row: usize| u32::try_from(row + 1).unwrap_or(u32::MAX);
    line(first.start_position().row)..=line(last.end_position().row)
}

fn is_cleanup(name: &str) -> bool {
    let name = name.trim_start_matches('_');
    CLEANUPS.split(' ').any(|word| {
        name.strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_lowercase()))
    })
}

/// Whether a name or a text says that something went wrong.
fn tells(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    ["error", "fail", "status", "reason"]
        .iter()
        .any(|word| text.contains(word))
        || text.match_indices("message").any(|(at, word)| {
            !text
                .get(at + word.len()..)
                .is_some_and(|it| it.starts_with('s'))
        })
}

/// A text of more than one word is one that a person reads.
fn is_sentence(text: &str) -> bool {
    let is_edge = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`');
    text.trim_matches(is_edge).contains(char::is_whitespace)
}

struct Handler<'t, 'a> {
    start: Node<'t>,
    body: Node<'t>,
    types: Vec<&'a str>,
    caught: Vec<&'a str>,
}

/// What an awaited expression does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Work {
    Inside,
    Outside,
    /// A cleanup, a start of media or the storage of the browser.
    Exempt,
}

impl Work {
    fn and(self, other: Work) -> Work {
        match (self, other) {
            (Work::Outside, _) | (_, Work::Outside) => Work::Outside,
            (Work::Exempt, _) | (_, Work::Exempt) => Work::Exempt,
            _ => Work::Inside,
        }
    }
}

struct Source<'a> {
    text: &'a str,
    language: Language,
}

impl<'a> Source<'a> {
    fn of(&self, node: Node<'_>) -> &'a str {
        self.text.get(node.byte_range()).unwrap_or_default()
    }

    fn names(&self, node: Node<'_>) -> Vec<&'a str> {
        let (mut found, mut waiting) = (Vec::new(), vec![node]);
        while let Some(node) = waiting.pop() {
            if has(NAMES, node.kind()) {
                found.push(self.of(node));
            }
            waiting.extend(children(node));
        }
        found
    }

    fn tried(&self, node: Node<'_>) -> Vec<RangeInclusive<u32>> {
        let body = node.child_by_field_name("body");
        if !body.is_some_and(|body| self.waits(body)) {
            return Vec::new();
        }
        let is_expected = |types: &[&str]| {
            let names_it = |kind: &&str| EXPECTED.split(' ').any(|word| kind.contains(word));
            !types.is_empty() && types.iter().all(names_it)
        };
        self.handlers(node)
            .into_iter()
            .filter(|one| !is_expected(&one.types) && self.hides(one.body, &one.caught))
            .map(|one| lines(one.start, one.body))
            .collect()
    }

    fn handlers<'t>(&self, node: Node<'t>) -> Vec<Handler<'t, 'a>> {
        match self.language {
            Language::Python => children(node)
                .into_iter()
                .filter(|clause| clause.kind() == "except_clause")
                .filter_map(|clause| self.except(clause))
                .collect(),
            Language::Dart => self.on_parts(node),
            _ => node
                .child_by_field_name("handler")
                .and_then(|start| {
                    let caught = start.child_by_field_name("parameter");
                    Some(Handler {
                        start,
                        body: start.child_by_field_name("body")?,
                        types: Vec::new(),
                        caught: caught.map_or(Vec::new(), |caught| self.names(caught)),
                    })
                })
                .into_iter()
                .collect(),
        }
    }

    fn except<'t>(&self, clause: Node<'t>) -> Option<Handler<'t, 'a>> {
        let body = children(clause).pop().filter(|it| it.kind() == "block")?;
        let mut types = Vec::new();
        let mut caught = clause.child_by_field_name("alias");
        for value in clause.children_by_field_name("value", &mut clause.walk()) {
            let mut value = value;
            if value.kind() == "as_pattern" {
                caught = value.child_by_field_name("alias");
                value = value.named_child(0)?;
            }
            if value.kind() == "tuple" {
                types.extend(children(value).into_iter().map(|one| self.of(one)));
            } else {
                types.push(self.of(value));
            }
        }
        Some(Handler {
            start: clause,
            body,
            types,
            caught: caught.map_or(Vec::new(), |caught| self.names(caught)),
        })
    }

    /// Dart has no node around `on Type catch (e) { ... }`: its parts stand beside each other in the `try`.
    fn on_parts<'t>(&self, node: Node<'t>) -> Vec<Handler<'t, 'a>> {
        let mut found = Vec::new();
        let (mut start, mut types, mut caught) = (None, Vec::new(), Vec::new());
        let body = node.child_by_field_name("body");
        for part in node.children(&mut node.walk()) {
            match part.kind() {
                _ if Some(part) == body => {}
                "on" => start = Some(part),
                "catch_clause" => {
                    start = start.or(Some(part));
                    caught = self.names(part);
                }
                "block" => {
                    if let Some(start) = start.take() {
                        found.push(Handler {
                            start,
                            body: part,
                            types: std::mem::take(&mut types),
                            caught: std::mem::take(&mut caught),
                        });
                    }
                }
                kind if part.is_named() && start.is_some() && !kind.contains("comment") => {
                    types = vec![self.of(part)];
                }
                _ => {}
            }
        }
        found
    }

    /// The place of a `.catch` that gives a fixed value for the error of an outside call.
    fn promised(&self, node: Node<'_>) -> Option<RangeInclusive<u32>> {
        let member = node.child_by_field_name("function")?;
        let name = member.child_by_field_name("property")?;
        if !matches!(self.of(name), "catch" | "catchError") {
            return None;
        }
        let object = member.child_by_field_name("object")?;
        let handler = *children(node.child_by_field_name("arguments")?).first()?;
        if !has(FUNCTIONS, handler.kind()) {
            return None;
        }
        let caught = ["parameter", "parameters"]
            .iter()
            .filter_map(|field| handler.child_by_field_name(field))
            .flat_map(|given| self.names(given))
            .collect::<Vec<_>>();
        let mut body = handler.child_by_field_name("body")?;
        if body.kind() == "function_expression_body" {
            body = *children(body).first()?;
        }
        let is_hidden = if matches!(body.kind(), "statement_block" | "block") {
            self.hides(body, &caught)
        } else {
            self.is_fixed(body, &caught)
        };
        (is_hidden && self.work(object, 0) == Work::Outside).then(|| lines(name, node))
    }

    /// Whether the block does nothing, goes on, or gives a fixed value.
    fn hides(&self, block: Node<'_>, caught: &[&str]) -> bool {
        let steps = children(block);
        let [step] = steps.as_slice() else {
            return steps.is_empty();
        };
        match step.kind() {
            "break_statement" | "continue_statement" | "pass_statement" | "empty_statement" => true,
            "return_statement" => children(*step)
                .iter()
                .all(|value| self.is_fixed(*value, caught)),
            "expression_statement" => children(*step)
                .iter()
                .all(|value| matches!(value.kind(), "ellipsis" | "string")),
            _ => false,
        }
    }

    /// Whether a value says nothing about the error: no run-time work, no caught name and no word for a failure.
    fn is_fixed(&self, value: Node<'_>, caught: &[&str]) -> bool {
        let mut waiting = vec![value];
        while let Some(node) = waiting.pop() {
            let (kind, text) = (node.kind(), self.of(node));
            let is_text = kind.contains("string") || kind == "jsx_text";
            let below = children(node);
            if has(FUNCTIONS, kind)
                || has(ACTS, kind)
                || (is_text && is_sentence(text))
                || ((is_text || below.is_empty()) && tells(text))
                || (has(NAMES, kind) && caught.contains(&text))
            {
                return false;
            }
            let Some(given) = node.child_by_field_name("arguments") else {
                waiting.extend(below);
                continue;
            };
            let is_empty = children(given).is_empty();
            match self.called(node) {
                _ if kind == "const_object_expression" => waiting.extend(below),
                Some((Some(_), "resolve" | "value")) => waiting.push(given),
                Some((_, name)) if is_empty && has(EMPTIES, name) => {}
                None if is_empty || self.is_future_value(node) => waiting.extend(below),
                _ => return false,
            }
        }
        true
    }

    fn is_future_value(&self, node: Node<'_>) -> bool {
        let part = |field| node.child_by_field_name(field).map(|part| self.of(part));
        part("type") == Some("Future") && part("constructor") == Some("value")
    }

    /// The object and the name of a call, or none for another node.
    fn called<'t>(&self, node: Node<'t>) -> Option<(Option<Node<'t>>, &'a str)> {
        if !has(CALLS, node.kind()) {
            return None;
        }
        let mut function = node
            .child_by_field_name("function")
            .or_else(|| node.child_by_field_name("property"))?;
        while matches!(
            function.kind(),
            "instantiation_expression"
                | "parenthesized_expression"
                | "non_null_expression"
                | "null_assertion_expression"
                | "await_expression"
        ) {
            function = function.named_child(0)?;
        }
        let name = function
            .child_by_field_name("property")
            .or_else(|| function.child_by_field_name("attribute"));
        Some(match name {
            Some(name) => (function.child_by_field_name("object"), self.of(name)),
            None if children(function).is_empty() => (None, self.of(function)),
            None => (Some(function), ""),
        })
    }

    /// Whether the code waits for an outside call whose error can reach the handler.
    fn waits(&self, body: Node<'_>) -> bool {
        let mut waiting = vec![body];
        while let Some(node) = waiting.pop() {
            if has(FUNCTIONS, node.kind()) {
                continue;
            }
            if self.reads_at_once(node)
                || awaited(node)
                    .into_iter()
                    .any(|awaited| self.work(awaited, 0) == Work::Outside)
            {
                return true;
            }
            waiting.extend(children(node));
        }
        false
    }

    /// Outside calls that need no `await`: a file read, and in Python a web client or another program.
    fn reads_at_once(&self, node: Node<'_>) -> bool {
        let Some((object, name)) = self.called(node) else {
            return false;
        };
        if self.language != Language::Python {
            return name.starts_with("read") && name.ends_with("Sync");
        }
        let owner = object.map_or("", |object| {
            let last = object.child_by_field_name("attribute").unwrap_or(object);
            self.of(last)
        });
        let small = owner.to_ascii_lowercase();
        has(PYTHON_READS, name)
            || owner == "subprocess"
            || PYTHON_CLIENTS.iter().any(|client| small.ends_with(client))
                && !has(READERS, name)
                && !is_cleanup(name)
    }

    fn work(&self, node: Node<'_>, level: usize) -> Work {
        if level > LEVELS {
            return Work::Inside;
        }
        let all = |node: Node<'_>| {
            children(node).into_iter().fold(Work::Inside, |sum, child| {
                sum.and(self.work(child, level + 1))
            })
        };
        let Some((object, name)) = self.called(node) else {
            return all(node);
        };
        let given = node.child_by_field_name("arguments");
        let before = object.map_or(Work::Inside, |object| self.work(object, level + 1));
        if before == Work::Exempt
            || name == "play"
            || is_cleanup(name)
            || object.is_some_and(|object| is_storage(self.of(object)))
            || given.is_some_and(|given| self.undoes(given))
        {
            return Work::Exempt;
        }
        let own = if has(PASSES, name) {
            if matches!(name, "catch" | "catchError") && !given.is_some_and(throws) {
                return Work::Inside;
            }
            given.map_or(Work::Inside, all)
        } else if has(READERS, name) || name.starts_with(char::is_uppercase) {
            Work::Inside
        } else {
            Work::Outside
        };
        before.and(own)
    }

    /// `rollback: true` or `method: "DELETE"` among the arguments.
    fn undoes(&self, given: Node<'_>) -> bool {
        let plain = |text: &str| -> String {
            let letters = text.chars().filter(|c| c.is_alphanumeric());
            letters.collect::<String>().to_ascii_lowercase()
        };
        let mut waiting = vec![given];
        while let Some(node) = waiting.pop() {
            if matches!(node.kind(), "pair" | "named_argument" | "keyword_argument") {
                let (key, value) = self.of(node).split_once([':', '=']).unwrap_or_default();
                if matches!(
                    (plain(key).as_str(), plain(value).as_str()),
                    ("rollback", "true") | ("method", "delete")
                ) {
                    return true;
                }
            }
            waiting.extend(children(node));
        }
        false
    }
}

fn is_storage(object: &str) -> bool {
    let last = object.rsplit(['.', '!', '?']).next().unwrap_or(object);
    has(STORAGES, last) || object.ends_with("navigator.storage")
}

fn throws(node: Node<'_>) -> bool {
    let mut waiting = vec![node];
    while let Some(node) = waiting.pop() {
        if matches!(
            node.kind(),
            "throw_statement" | "throw_expression" | "rethrow_statement"
        ) {
            return true;
        }
        waiting.extend(children(node));
    }
    false
}

/// The expressions that this node waits for, also those of a loop or a `with` that waits.
fn awaited(node: Node<'_>) -> Vec<Node<'_>> {
    match node.kind() {
        "await_expression" | "await" => children(node),
        // In `await get<T>(x)` the TypeScript grammar puts the call around the `await`.
        "call_expression" => {
            let function = node.child_by_field_name("function");
            let is_around = function.is_some_and(|it| it.kind() == "await_expression");
            is_around.then_some(node).into_iter().collect()
        }
        "for_in_statement" | "for_statement" | "for_in_clause" | "with_statement" => {
            let mut walk = node.walk();
            let is_late = node
                .children(&mut walk)
                .any(|word| !word.is_named() && matches!(word.kind(), "await" | "async"));
            let body = node.child_by_field_name("body");
            let mut found = children(node);
            found.retain(|child| is_late && Some(*child) != body);
            found
        }
        _ => Vec::new(),
    }
}
