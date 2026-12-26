//! Functions that read the event that started them, while no file of the project names their events.

use super::code::{self, Node, literal, parts};
use super::{Found, Function, Rule, State, is_below, is_code};
use crate::rules;
use crate::work::CheckError;
use ast_grep_core::AstGrep;

const MARKS: [&str; 2] = ["x-appwrite-event", "APPWRITE_FUNCTION_EVENT"];

/// These give the value of a header or a variable that they are asked for.
const GETS: [&str; 6] = ["get", "getenv", "getHeader", "get_header", "header", "pop"];

/// Whether the text is what the code asks for: `headers['..']`, `headers.get('..')` or a taken-apart field. Code that sets, sends or allows it does not read it.
fn is_read(node: &Node<'_>) -> bool {
    let Some(above) = node.parent() else {
        return false;
    };
    match above.kind().as_ref() {
        "subscript_expression" | "subscript" | "index_expression" => {
            let is_set = above.ancestors().any(|outer| {
                let kind = outer.kind();
                let left = outer.field("left").or_else(|| outer.child(0));
                kind.starts_with("assignment")
                    && left.is_some_and(|left| {
                        left.range().start <= above.range().start
                            && above.range().end <= left.range().end
                    })
            });
            !is_set
        }
        "pair_pattern" => true,
        "arguments" | "argument_list" | "argument" => {
            let call = above
                .ancestors()
                .find(|it| matches!(it.kind().as_ref(), "call_expression" | "call"));
            let callee = call.and_then(|call| parts(&call).into_iter().next());
            let name = callee.map(|callee| parts(&callee).pop().unwrap_or(callee));
            name.is_some_and(|name| GETS.contains(&&*name.text()))
        }
        _ => false,
    }
}

/// `process.env.APPWRITE_FUNCTION_EVENT`.
fn is_variable(node: &Node<'_>) -> bool {
    node.kind() == "property_identifier" && MARKS.contains(&&*node.text())
}

fn line(path: &str, text: &str) -> Option<u32> {
    if !MARKS.iter().any(|mark| text.contains(mark)) || rules::is_generated(path, text) {
        return None;
    }
    let tree = AstGrep::new(text, code::language(path)?);
    let place = tree.root().dfs().find(|node| {
        is_variable(node)
            || literal(node).is_some_and(|word| MARKS.contains(&&*word)) && is_read(node)
    })?;
    u32::try_from(place.start_pos().line() + 1).ok()
}

/// A shared file outside each named function passes when any function of the project names events.
fn is_named(path: &str, functions: &[Function]) -> bool {
    let mut over = functions
        .iter()
        .filter(|one| is_below(&one.folder, path))
        .peekable();
    if over.peek().is_some() {
        over.any(|one| !one.events.is_empty())
    } else {
        functions.iter().any(|one| !one.events.is_empty())
    }
}

pub(super) fn find<'a>(
    paths: impl Iterator<Item = &'a str>,
    state: &State<'_>,
    functions: impl FnOnce() -> Result<Vec<Function>, CheckError>,
) -> Result<Vec<Found>, CheckError> {
    let mut readers = Vec::new();
    for path in paths.filter(|path| is_code("", path)) {
        if let Some(text) = (state.text)(path)?
            && let Some(line) = line(path, &text)
        {
            readers.push((path, line));
        }
    }
    if readers.is_empty() {
        return Ok(Vec::new());
    }
    let functions = functions()?;
    let unnamed = readers
        .into_iter()
        .filter(|(path, _)| !is_named(path, &functions));
    Ok(unnamed
        .map(|(path, line)| Found {
            file: path.to_owned(),
            line,
            rule: Rule::EventsNotNamed,
            function: String::new(),
            method: String::new(),
            event: String::new(),
            target: None,
            folder: String::new(),
        })
        .collect())
}
