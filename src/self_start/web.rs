//! The writes that go to the address of a row by a plain web request, with no method of the SDK.

use super::code::{Node, Write, bare, camel, literal, parts};
use super::events::{Action, Ids, Kind};
use super::names::Seen;
use std::cell::Cell;

/// These write a line for people to read, also when a method stands in it.
const LOGS: [&str; 8] = [
    "debug", "error", "info", "log", "print", "trace", "warn", "warning",
];
/// How many names stand between a request and the text of its address.
const STEPS: usize = 4;
/// How many expressions one address may be made of.
const MOST: usize = 200;
/// A part of an address that the code does not tell.
const GAP: char = '\0';
/// These give their first argument in another form.
const FORMS: [&str; 11] = [
    "String",
    "URL",
    "Uri",
    "encodeComponent",
    "encodeFull",
    "encodeURI",
    "encodeURIComponent",
    "parse",
    "quote",
    "str",
    "tryParse",
];
/// These give the text before them, or an address with the same path.
const KEEPS: [&str; 4] = ["replace", "strip", "toString", "trim"];
/// `delete` and `put` of these are no request.
const STORES: [&str; 6] = ["cache", "map", "redis", "seen", "set", "store"];

fn verb(word: &str) -> Option<Action> {
    match word {
        "POST" | "post" | "postUrl" => Some(Action::Create),
        "PATCH" | "patch" | "patchUrl" => Some(Action::Update),
        "PUT" | "put" | "putUrl" => Some(Action::Upsert),
        "DELETE" | "delete" | "deleteUrl" => Some(Action::Delete),
        _ => None,
    }
}

fn is_call(node: &Node<'_>) -> bool {
    matches!(node.kind().as_ref(), "call_expression" | "call")
}

/// Whether the name before the method is one of a store in memory.
fn is_store(callee: &Node<'_>) -> bool {
    let owner = parts(callee).into_iter().next();
    let owner = owner.filter(|_| callee.kind() != "identifier");
    owner.is_some_and(|owner| {
        let text = owner.text().to_lowercase();
        let last = text.rsplit(['.', '_']).next().unwrap_or(&text);
        STORES.iter().any(|store| last.ends_with(store))
    })
}

/// The method that a call names: by its own name, or as a text such as `'PATCH'` among its arguments.
fn method(call: &Node<'_>, arguments: &Node<'_>) -> Option<(String, Action)> {
    let callee = parts(call).into_iter().next()?;
    let name = parts(&callee).pop().unwrap_or(callee.clone());
    if let Some(action) = verb(&camel(&name.text())) {
        return (!is_store(&callee)).then(|| (name.text().into_owned(), action));
    }
    if LOGS.contains(&&*name.text()) {
        return None;
    }
    // The way down is walked by hand: to ask each text for the call around it goes through the whole depth again.
    let mut open = vec![arguments.clone()];
    while let Some(node) = open.pop() {
        if is_call(&node) {
            continue;
        }
        let word = literal(&node);
        let action = word
            .as_ref()
            .and_then(|word| verb(&word.to_ascii_uppercase()));
        if let (Some(word), Some(action)) = (word, action)
            && (word.chars().all(|letter| letter.is_ascii_uppercase()) || is_method(&node))
        {
            return Some((word, action));
        }
        let inner: Vec<_> = node.children().collect();
        open.extend(inner.into_iter().rev());
    }
    None
}

/// Whether the text is the value of the key `method`.
fn is_method(word: &Node<'_>) -> bool {
    word.parent().is_some_and(|above| {
        let key = parts(&above).into_iter().next();
        key.is_some_and(|key| key.text().trim_matches(['"', '\'', ':', ' ']) == "method")
    })
}

/// A part of an address between two marks.
fn id(part: &str) -> Option<String> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    (!part.is_empty() && part.chars().all(is_plain)).then(|| part.to_owned())
}

/// The ids in an address such as `/tablesdb/main/tables/posts/rows/a`.
fn address(text: &str) -> Option<Ids> {
    for [holder, row] in [["/tables/", "/rows"], ["/collections/", "/documents"]] {
        for (at, _) in text.match_indices(holder) {
            let before = text.get(..at)?;
            let after = text.get(at + holder.len()..)?;
            let Some((table, rest)) = after.split_once(row) else {
                continue;
            };
            if rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let database = ["/tablesdb/", "/databases/"]
                .iter()
                .find_map(|mark| before.rsplit_once(mark));
            // Other services have tables and collections too, but no database stands before them.
            let (_, database) = database?;
            let row = rest.strip_prefix('/').and_then(|rest| {
                let end = rest.find(['/', '?']).unwrap_or(rest.len());
                id(rest.get(..end)?)
            });
            return Some(vec![id(database), id(table), row]);
        }
    }
    None
}

/// Whether an address that is known in part goes to another service for sure.
fn is_elsewhere(text: &str) -> bool {
    let Some((_, rest)) = text.split_once("://") else {
        return false;
    };
    let shown = rest.split(GAP).next().unwrap_or(rest);
    let (host, path) = shown.split_once('/').unwrap_or((shown, ""));
    if host.is_empty() || host.contains("appwrite") {
        return false;
    }
    // The server of the project can have a host name of its own.
    match path.strip_prefix("v1") {
        Some(path) => {
            let path = path.trim_start_matches('/');
            !path.is_empty()
                && !["tablesdb", "databases"]
                    .iter()
                    .any(|it| path.starts_with(it))
        }
        None => true,
    }
}

pub(super) fn holds_address(text: &str) -> bool {
    let has = |all: [&str; 2]| all.iter().any(|one| text.contains(one));
    has(["/tablesdb/", "/databases/"]) && has(["/tables/", "/collections/"])
}

/// Builds the text of an address from the code, with a gap for each part that it does not tell.
struct Builder {
    /// A part comes from an import that leads to nothing here.
    is_lost: Cell<bool>,
    left: Cell<usize>,
}

impl Builder {
    fn text<'a>(&self, node: &Node<'a>, names: Seen<'_, 'a>, steps: usize) -> String {
        let gap = || GAP.to_string();
        if self.left.get() == 0 || node.kind() == "await_expression" {
            return gap();
        }
        self.left.set(self.left.get() - 1);
        let node = &bare(node.clone());
        if let Some(value) = names.value(node) {
            return value;
        }
        let callee = parts(node).into_iter().next().filter(|_| is_call(node));
        if names.is_lost(callee.as_ref().unwrap_or(node)) {
            self.is_lost.set(true);
        }
        let from = |name: &str| {
            let steps = steps.checked_sub(1)?;
            let (made, there) = names.made(name, node.range().start)?;
            // A name that is changed by itself, or a function around this place.
            let is_around =
                names.is_same_file(&there) && made.range().contains(&node.range().start);
            (!is_around).then(|| self.text(&returned(made), there, steps))
        };
        match node.kind().as_ref() {
            "string" | "template_string" | "string_literal" | "concatenated_string" => {
                self.pieces(node, names, steps)
            }
            "identifier" | "shorthand_property_identifier" | "identifier_dollar_escaped" => {
                from(&node.text()).unwrap_or_else(gap)
            }
            "binary_expression" | "additive_expression" | "binary_operator" => parts(node)
                .iter()
                .filter(|part| part.kind() != "additive_operator")
                .map(|part| self.text(part, names, steps))
                .collect(),
            "call_expression" | "call" | "new_expression" => {
                self.called(node, names, steps, &from).unwrap_or_else(gap)
            }
            _ => gap(),
        }
    }

    fn called<'a>(
        &self,
        call: &Node<'a>,
        names: Seen<'_, 'a>,
        steps: usize,
        from: &dyn Fn(&str) -> Option<String>,
    ) -> Option<String> {
        let callee = parts(call).into_iter().next()?;
        let words = parts(&callee);
        let name = words.last().unwrap_or(&callee).text().into_owned();
        if FORMS.contains(&&*name) {
            let mut all = parts(call).into_iter();
            let list =
                all.find(|it| matches!(it.kind().as_ref(), "arguments" | "argument_list"))?;
            return Some(self.text(parts(&list).first()?, names, steps));
        }
        if words.is_empty() {
            return from(&name);
        }
        if KEEPS.contains(&&*name) {
            return Some(self.text(words.first()?, names, steps));
        }
        // A function of another file, called by the name of that file.
        from(&callee.text())
    }

    /// A text with its inner expressions, without its marks.
    fn pieces<'a>(&self, node: &Node<'a>, names: Seen<'_, 'a>, steps: usize) -> String {
        let is_hole = |node: &Node<'_>| {
            matches!(
                node.kind().as_ref(),
                "template_substitution" | "interpolation"
            )
        };
        let start = node.range().start;
        let raw = node.text();
        let mut text = String::new();
        let mut at = 0;
        let marks = |raw: &str| raw.replace(['"', '\'', '`', '\n', ' '], "");
        for hole in node.dfs().filter(is_hole) {
            let range = hole.range();
            let Some(before) = range
                .start
                .checked_sub(start)
                .and_then(|to| raw.get(at..to))
            else {
                continue;
            };
            text.push_str(&marks(before));
            match parts(&hole).first() {
                Some(inner) => text.push_str(&self.text(inner, names, steps)),
                None => text.push(GAP),
            }
            at = range.end - start;
        }
        text.push_str(&marks(raw.get(at..).unwrap_or_default()));
        text
    }
}

/// What a function gives back. Anything else stays as it is.
fn returned<'a>(node: Node<'a>) -> Node<'a> {
    let body = node.field("body");
    let Some(body) = body.or_else(|| {
        let mut all = node.children();
        all.find(|part| part.kind() == "function_body")
    }) else {
        return node;
    };
    let given = body.dfs().find(|part| part.kind() == "return_statement");
    let inner = given.or_else(|| (body.kind() == "function_body").then(|| body.clone()));
    let inner = inner.map(|it| parts(&it).into_iter().next().unwrap_or(it));
    inner.unwrap_or(body)
}

/// The argument that holds the address: the one named `url`, also in an object that stands first, or the first that is no method.
fn place<'a>(arguments: &Node<'a>) -> Option<Node<'a>> {
    let mut first = None;
    for argument in parts(arguments) {
        let is_object = argument.kind() == "object";
        if is_object && first.is_some() {
            continue;
        }
        let entries = if is_object {
            parts(&argument)
        } else {
            vec![argument.clone()]
        };
        for entry in entries {
            let words = parts(&entry);
            let is_named = matches!(
                entry.kind().as_ref(),
                "named_argument" | "keyword_argument" | "pair"
            );
            if let (true, [name, .., value]) = (is_named, words.as_slice()) {
                if name.text().trim_matches(['"', '\'', ':', ' ']) == "url" {
                    return Some(value.clone());
                }
            } else if entry.kind() == "shorthand_property_identifier" {
                if entry.text() == "url" {
                    return Some(entry);
                }
            } else if first.is_none() && literal(&entry).is_none_or(|word| verb(&word).is_none()) {
                first = Some(entry);
            }
        }
    }
    first
}

pub(super) fn written<'a>(file: &str, call: &Node<'a>, names: &Seen<'_, 'a>) -> Option<Write> {
    let arguments = parts(call)
        .into_iter()
        .find(|part| matches!(part.kind().as_ref(), "arguments" | "argument_list"))?;
    let (method, action) = method(call, &arguments)?;
    let builder = Builder {
        is_lost: Cell::new(false),
        left: Cell::new(MOST),
    };
    let text = builder.text(&place(&arguments)?, *names, STEPS);
    let address = address(&text);
    // Without the address of a row in the code, the request most likely goes to another service.
    let is_guess = address.is_none();
    let can_be_row = builder.is_lost.get() && names.all.iter().any(|one| one.holds_address);
    if is_guess && (!can_be_row || is_elsewhere(&text)) {
        return None;
    }
    Some(Write {
        file: file.to_owned(),
        line: u32::try_from(call.start_pos().line() + 1).unwrap_or(u32::MAX),
        method,
        kind: Kind::Database,
        action,
        ids: address,
        is_guess,
    })
}
