//! Queries of the Supabase client against the types that Supabase generates from the database.
use super::{Found, NO_TABLE, Texts, UNKNOWN, grammar, line};
use crate::plain;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser, Tree};

/// Stands at the start of a line in each file that `supabase gen types` writes.
pub(super) const TYPES: &str = "export type Database = {";
const FROM: &str = "from";
const SELECT: &str = "select";
/// The calls that name a column first.
const METHODS: [&str; 23] = [
    SELECT,
    "contains",
    "containedBy",
    "eq",
    "filter",
    "gt",
    "gte",
    "ilike",
    "in",
    "is",
    "like",
    "lt",
    "lte",
    "neq",
    "not",
    "order",
    "overlaps",
    "rangeAdjacent",
    "rangeGt",
    "rangeGte",
    "rangeLt",
    "rangeLte",
    "textSearch",
];

/// The tables and views, each with the columns that a row gives. `None` when the types do not list them.
type Tables = BTreeMap<String, Option<BTreeSet<String>>>;

pub(super) fn has_types(text: &str) -> bool {
    text.lines().any(|line| line == TYPES)
}

/// `storage.from` names a bucket, and `Buffer.from` or `Array.from` is no query.
fn is_client(name: &str) -> bool {
    name != "storage" && !name.starts_with(char::is_uppercase)
}

/// Whether the text can hold a query, before it is parsed.
pub(super) fn asks(text: &str) -> bool {
    text.match_indices(FROM).any(|(at, _)| {
        let before = text.get(..at).unwrap_or_default().trim_end();
        let name = before.trim_end_matches(['.', '?']).trim_end();
        let start = name
            .rfind(|sign: char| !sign.is_alphanumeric() && sign != '_' && sign != '$')
            .map_or(0, |at| at + 1);
        before.ends_with('.') && is_client(name.get(start..).unwrap_or_default())
    })
}

fn parsed(file: &str, text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&grammar(file)).ok()?;
    parser.parse(text, None)
}

fn said<'t>(node: Node<'_>, text: &'t str) -> &'t str {
    text.get(node.byte_range()).unwrap_or_default()
}

/// All nodes of this kind, in the order of the text.
fn of_kind<'t>(root: Node<'t>, kind: &str) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        if node.kind() == kind {
            found.push(node);
        }
        waiting.extend(node.children(&mut node.walk()));
    }
    found.sort_by_key(Node::start_byte);
    found
}

/// The properties of a type that is written out, each with its own type.
fn properties<'t>(node: Node<'t>, text: &str) -> Vec<(String, Option<Node<'t>>)> {
    let mut walk = node.walk();
    let children = node.named_children(&mut walk);
    let signs = children.filter(|child| child.kind() == "property_signature");
    signs
        .filter_map(|child| {
            let name = said(child.child_by_field_name("name")?, text);
            let kept = child.child_by_field_name("type");
            let object = kept
                .and_then(|kept| kept.named_child(0))
                .filter(|kept| kept.kind() == "object_type");
            Some((name.trim_matches(['"', '\'']).to_owned(), object))
        })
        .collect()
}

/// `None` when no file holds a table.
pub(super) fn tables(schemas: &Texts) -> Option<Tables> {
    let mut all = Tables::new();
    for (file, text) in schemas {
        let Some(tree) = parsed(file, text) else {
            continue;
        };
        let aliases = of_kind(tree.root_node(), "type_alias_declaration");
        let database = aliases.into_iter().filter_map(|alias| {
            let name = alias.child_by_field_name("name")?;
            let value = alias.child_by_field_name("value")?;
            (said(name, text) == "Database").then_some(value)
        });
        let lists = database
            .flat_map(|value| properties(value, text))
            .filter_map(|(_, schema)| schema)
            .flat_map(|schema| properties(schema, text))
            .filter(|(name, _)| name == "Tables" || name == "Views")
            .filter_map(|(_, list)| list);
        for (table, held) in lists.flat_map(|list| properties(list, text)) {
            let parts = held.map(|held| properties(held, text)).unwrap_or_default();
            let row = parts
                .into_iter()
                .find_map(|(name, row)| row.filter(|_| name == "Row"));
            let columns = row.map(|row| properties(row, text).into_iter().map(|(name, _)| name));
            // Two schemas can hold a table of the same name.
            let kept = all.entry(table).or_insert_with(|| Some(BTreeSet::new()));
            match (kept.as_mut(), columns) {
                (Some(kept), Some(columns)) => kept.extend(columns),
                _ => *kept = None,
            }
        }
    }
    (!all.is_empty()).then_some(all)
}

fn is_plain(name: &str) -> bool {
    let is_sign = |sign: char| sign.is_alphanumeric() || sign == '_';
    name.starts_with(|sign: char| sign.is_alphabetic() || sign == '_') && name.chars().all(is_sign)
}

/// The columns that a `select` names. An embedded table, a count and each other form is passed over.
fn selected(select: &str) -> Vec<&str> {
    let mut depth = 0_usize;
    let parts = select.split(|sign| {
        match sign {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        sign == ',' && depth == 0
    });
    parts
        .filter(|part| !part.contains('('))
        .filter_map(|part| {
            let part = part.trim();
            let named = part
                .split_once(':')
                .filter(|(alias, rest)| is_plain(alias) && !rest.starts_with(':'));
            column(named.map_or(part, |(_, name)| name))
        })
        .collect()
}

/// The column without its cast and without the path into its JSON.
fn column(name: &str) -> Option<&str> {
    let name = name.split("::").next()?.split("->").next()?.trim();
    is_plain(name).then_some(name)
}

/// The arguments of a call, with the comments left out.
fn arguments(call: Node<'_>) -> Vec<Node<'_>> {
    let Some(list) = call.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut walk = list.walk();
    let each = list.named_children(&mut walk);
    each.filter(|node| node.kind() != "comment").collect()
}

fn literal<'t>(node: Node<'_>, text: &'t str) -> Option<&'t str> {
    let said = said(node, text);
    (node.kind() == "string").then(|| said.get(1..said.len().checked_sub(1)?))?
}

/// The method that a call calls, and what it is called on.
fn called<'t>(call: Node<'t>) -> Option<(Node<'t>, Node<'t>)> {
    let member = call
        .child_by_field_name("function")
        .filter(|member| member.kind() == "member_expression")?;
    Some((
        member.child_by_field_name("object")?,
        member.child_by_field_name("property")?,
    ))
}

/// The table that this call asks for: `client.from('table')`.
fn asked<'t>(call: Node<'t>, text: &'t str) -> Option<(Node<'t>, &'t str)> {
    let (object, method) = called(call)?;
    let client = match object.kind() {
        "member_expression" => object.child_by_field_name("property")?,
        "identifier" | "this" => object,
        _ => return None,
    };
    let arguments = arguments(call);
    let [table] = arguments.as_slice() else {
        return None;
    };
    let table = literal(*table, text).filter(|table| is_plain(table))?;
    (said(method, text) == FROM && is_client(said(client, text))).then_some((method, table))
}

/// The calls that follow in the same chain.
fn chained(mut at: Node<'_>) -> Vec<Node<'_>> {
    let mut calls = Vec::new();
    while let Some(member) = at.parent().filter(|parent| {
        parent.kind() == "member_expression" && parent.child_by_field_name("object") == Some(at)
    }) {
        let call = member.parent().filter(|parent| {
            parent.kind() == "call_expression"
                && parent.child_by_field_name("function") == Some(member)
        });
        calls.extend(call);
        at = call.unwrap_or(member);
    }
    calls
}

pub(super) fn judged(file: &str, text: &str, tables: &Tables) -> Vec<Found> {
    let mut found = Vec::new();
    let Some(tree) = parsed(file, text) else {
        return found;
    };
    let mut add = |node: Node<'_>, rule, said| {
        found.push(Found {
            file: file.to_owned(),
            line: line(&node),
            rule,
            said,
        });
    };
    for call in of_kind(tree.root_node(), "call_expression") {
        let Some((at, table)) = asked(call, text) else {
            continue;
        };
        let shown = plain::one_line(table);
        let Some(columns) = tables.get(table) else {
            let said =
                format!(".from names `{shown}`, a table that the generated types do not hold");
            add(at, NO_TABLE, said);
            continue;
        };
        let Some(columns) = columns else {
            continue;
        };
        for next in chained(call) {
            let Some((_, method)) = called(next) else {
                continue;
            };
            let named = said(method, text);
            let arguments = arguments(next);
            let Some((first, rest)) = arguments.split_first() else {
                continue;
            };
            // The order of an embedded table names a column of that table.
            let is_other = rest.iter().any(|node| {
                ["referencedTable", "foreignTable"]
                    .iter()
                    .any(|key| said(*node, text).contains(key))
            });
            let Some(first) = literal(*first, text).filter(|_| !is_other) else {
                continue;
            };
            let names = match named {
                SELECT => selected(first),
                _ if METHODS.contains(&named) => column(first).into_iter().collect(),
                _ => continue,
            };
            for name in names.into_iter().filter(|name| !columns.contains(*name)) {
                let name = plain::one_line(name);
                let said = format!(
                    ".{named} names `{name}`, a column that the generated types of `{shown}` do not hold"
                );
                add(method, UNKNOWN, said);
            }
        }
    }
    found
}
