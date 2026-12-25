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

/// The calls that ask a table. Behind another one, `from` names a bucket or something of another kit.
const ASKS: [&str; 5] = ["delete", "insert", SELECT, "update", "upsert"];

#[derive(Default)]
pub(super) struct Tables {
    /// The tables and views, each with the columns that a row gives. `None` when the types do not list them.
    all: BTreeMap<String, Option<BTreeSet<String>>>,
    schemas: BTreeSet<String>,
}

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
    let mut tables = Tables::default();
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
        let schemas = database.flat_map(|value| properties(value, text));
        let mut lists = Vec::new();
        for (name, schema) in schemas.filter_map(|(name, schema)| Some((name, schema?))) {
            let held = properties(schema, text).into_iter();
            let held: Vec<_> = held
                .filter(|(name, _)| name == "Tables" || name == "Views")
                .filter_map(|(_, list)| list)
                .flat_map(|list| properties(list, text))
                .collect();
            if !held.is_empty() {
                tables.schemas.insert(name);
            }
            lists.extend(held);
        }
        for (table, held) in lists {
            let parts = held.map(|held| properties(held, text)).unwrap_or_default();
            let row = parts
                .into_iter()
                .find_map(|(name, row)| row.filter(|_| name == "Row"));
            let columns = row.map(|row| properties(row, text).into_iter().map(|(name, _)| name));
            // Two schemas can hold a table of the same name.
            let kept = tables
                .all
                .entry(table)
                .or_insert_with(|| Some(BTreeSet::new()));
            match (kept.as_mut(), columns) {
                (Some(kept), Some(columns)) => kept.extend(columns),
                _ => *kept = None,
            }
        }
    }
    (!tables.all.is_empty()).then_some(tables)
}

fn is_plain(name: &str) -> bool {
    let is_sign = |sign: char| sign.is_alphanumeric() || sign == '_';
    name.starts_with(|sign: char| sign.is_alphabetic() || sign == '_') && name.chars().all(is_sign)
}

/// The parts of a `select`, split at each comma that stands in no brackets.
fn parts(select: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0_usize;
    let parts = select.split(move |sign| {
        match sign {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        sign == ',' && depth == 0
    });
    parts.map(str::trim)
}

/// The alias of a part, and what it stands for.
fn unnamed(part: &str) -> (Option<&str>, &str) {
    part.split_once(':')
        .filter(|(alias, rest)| is_plain(alias) && !rest.starts_with(':'))
        .map_or((None, part), |(alias, rest)| (Some(alias), rest))
}

/// The columns that a `select` names. An embedded table and each other form is passed over, and so is `count`, the older form of `count()`.
fn selected(select: &str) -> Vec<&str> {
    parts(select)
        .filter(|part| !part.contains('('))
        .filter_map(|part| column(unnamed(part).1))
        .filter(|name| *name != "count")
        .collect()
}

/// The embedded tables of a `select`, each with its alias. A filter can name them.
fn embedded(select: &str) -> Vec<&str> {
    let parts = parts(select).filter(|part| part.contains('('));
    parts
        .flat_map(|part| {
            let (alias, table) = unnamed(part.trim_start_matches("..."));
            [alias, table.split(['(', '!']).next()]
        })
        .flatten()
        .map(str::trim)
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

struct Asked<'t> {
    client: &'t str,
    at: Node<'t>,
    table: &'t str,
}

/// The table that this call asks for: `client.from('table')`.
fn asked<'t>(call: Node<'t>, text: &'t str) -> Option<Asked<'t>> {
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
    let at = *table;
    let table = literal(at, text).filter(|table| is_plain(table))?;
    let client = said(client, text);
    (said(method, text) == FROM && is_client(client)).then_some(Asked { client, at, table })
}

/// The names of this file that hold a client of a schema that the types do not hold, such as `const api = db.schema('private')`.
fn other_clients<'t>(root: Node<'_>, text: &'t str, tables: &Tables) -> BTreeSet<&'t str> {
    let is_other =
        |name: Node<'_>| literal(name, text).is_none_or(|name| !tables.schemas.contains(name));
    let mut names = BTreeSet::new();
    for (kind, name, value) in [
        ("variable_declarator", "name", "value"),
        ("public_field_definition", "name", "value"),
        ("field_definition", "property", "value"),
        ("assignment_expression", "left", "right"),
    ] {
        for node in of_kind(root, kind) {
            let (Some(name), Some(value)) = (
                node.child_by_field_name(name),
                node.child_by_field_name(value),
            ) else {
                continue;
            };
            let has_call = of_kind(value, "call_expression").into_iter().any(|call| {
                called(call).is_some_and(|(_, method)| said(method, text) == "schema")
                    && arguments(call).first().is_some_and(|name| is_other(*name))
            });
            let has_option = of_kind(value, "pair").into_iter().any(|pair| {
                let key = pair.child_by_field_name("key");
                key.is_some_and(|key| said(key, text) == "schema")
                    && pair.child_by_field_name("value").is_some_and(is_other)
            });
            if has_call || has_option {
                let name = name.child_by_field_name("property").unwrap_or(name);
                names.insert(said(name, text));
            }
        }
    }
    names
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
    let others = other_clients(tree.root_node(), text, tables);
    for call in of_kind(tree.root_node(), "call_expression") {
        let Some(Asked { client, at, table }) = asked(call, text) else {
            continue;
        };
        let calls = chained(call);
        let first = calls.first().and_then(|call| called(*call));
        let is_query = first.is_none_or(|(_, method)| ASKS.contains(&said(method, text)));
        if !is_query || others.contains(client) {
            continue;
        }
        let shown = plain::one_line(table);
        let Some(columns) = tables.all.get(table) else {
            let said =
                format!(".from names `{shown}`, a table that the generated types do not hold");
            add(at, NO_TABLE, said);
            continue;
        };
        let Some(columns) = columns else {
            continue;
        };
        let calls: Vec<_> = calls
            .into_iter()
            .filter_map(|call| Some((called(call)?.1, arguments(call))))
            .collect();
        let selects = calls
            .iter()
            .filter(|(method, _)| said(*method, text) == SELECT);
        let selects: Vec<_> = selects
            .filter_map(|(_, arguments)| arguments.first())
            .map(|select| literal(*select, text))
            .collect();
        let rows: BTreeSet<&str> = selects
            .iter()
            .flatten()
            .flat_map(|it| embedded(it))
            .collect();
        // A `select` that cannot be read here can embed each table.
        let is_row = |name: &str| {
            rows.contains(name) || selects.contains(&None) && tables.all.contains_key(name)
        };
        for (method, arguments) in &calls {
            let named = said(*method, text);
            let Some((first, rest)) = arguments.split_first() else {
                continue;
            };
            // The order of an embedded table names a column of that table.
            let is_other = named == "order"
                && rest.iter().any(|node| {
                    let options = said(*node, text);
                    node.kind() != "object"
                        || options.contains("referencedTable")
                        || options.contains("foreignTable")
                });
            let Some(asked) = literal(*first, text).filter(|_| !is_other) else {
                continue;
            };
            let names: Vec<_> = match named {
                SELECT => selected(asked),
                _ if METHODS.contains(&named) => column(asked)
                    .into_iter()
                    .filter(|name| !is_row(name))
                    .collect(),
                _ => continue,
            };
            for name in names.into_iter().filter(|name| !columns.contains(*name)) {
                let name = plain::one_line(name);
                let said = format!(
                    ".{named} names `{name}`, a column that the generated types of `{shown}` do not hold"
                );
                add(*first, UNKNOWN, said);
            }
        }
    }
    found
}
