//! A read of a Supabase function by `rpc()` that its client does not send again after a lost connection.
//! `@supabase/postgrest-js` tries GET, HEAD and OPTIONS again, and `rpc()` sends a POST without `{ get: true }`.

use crate::design_parts::{line, nodes, text};
use crate::test_calls::{self, is_test_file};
use crate::work::Loaded;
use crate::{foreign, git, tsc};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const CALL: &str = "rpc";

struct Read {
    line: u32,
    name: String,
}

pub(crate) fn note(loaded: &Loaded) -> Option<String> {
    let mut places = Vec::new();
    for change in loaded.changes.iter().filter(|change| !change.deleted) {
        let path = &change.path;
        if !tsc::is_source(path) || is_test_file(path) || foreign::is_foreign(&loaded.root, path) {
            continue;
        }
        let Some(source) = loaded.text(path).filter(|text| text.contains(".rpc(")) else {
            continue;
        };
        let before = loaded.base_text(path).unwrap_or_default();
        let added = git::inserted_lines(&before, &source);
        let reads = reads(path, &source).into_iter();
        let new = reads.filter(|read| added.contains(&read.line));
        places.extend(new.map(|read| (path, read)));
    }
    if places.is_empty() {
        return None;
    }
    let only_read = only_read(loaded);
    places.retain(|(_, read)| only_read.contains(&read.name));
    let (path, first) = places.first()?;
    let rest = match places.len() - 1 {
        0 => String::new(),
        more => format!(" (and {more} more)"),
    };
    Some(format!(
        "supabase: {path}:{} calls {}(\"{}\"){rest}, a function that only reads, with a POST, which the client does \
         not send again after a lost connection, as it does a GET from version 2.102 on. Add {{ get: true }}, unless an argument can be null or an object, must not \
         stand in an address (a phone number, an email, a token) or the caller runs again by itself",
        first.line, CALL, first.name
    ))
}

/// The calls by POST with a plain name. A value inside a value and `null` cannot go into an address, so such a call stays out.
fn reads(path: &str, source: &str) -> Vec<Read> {
    let Ok(tree) = test_calls::parsed(path, source) else {
        return Vec::new();
    };
    let read = |node: Node<'_>| {
        let callee = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression")?;
        let method = callee.child_by_field_name("property")?;
        if text(source, method) != CALL {
            return None;
        }
        let given = node.child_by_field_name("arguments")?;
        let mut walk = given.walk();
        let mut given = given
            .named_children(&mut walk)
            .filter(|one| one.kind() != "comment");
        let name = test_calls::literal(given.next()?, source)?.to_owned();
        let (values, options) = (given.next(), given.next());
        let is_nested = values.is_some_and(|values| {
            let inner = nodes(values).into_iter().skip(1);
            inner
                .into_iter()
                .any(|node| ["array", "null", "object", "undefined"].contains(&node.kind()))
        });
        let is_told = options.is_some_and(|options| {
            let words = text(source, options);
            options.kind() != "object"
                || ["get", "head", "..."]
                    .iter()
                    .any(|word| words.contains(word))
        });
        (!is_nested && !is_told).then(|| Read {
            line: line(node),
            name,
        })
    };
    let mut found: Vec<Read> = nodes(tree.root_node())
        .into_iter()
        .filter_map(read)
        .collect();
    found.sort_by_key(|read| read.line);
    found
}

/// By the name of a function and the text of its arguments: whether it only reads.
type Functions = BTreeMap<String, BTreeMap<String, bool>>;

/// The functions of which each definition in the migrations says that it only reads.
fn only_read(loaded: &Loaded) -> BTreeSet<String> {
    let mut found = Functions::new();
    let is_migration = |file: &&String| file.contains("migrations/") && file.ends_with(".sql");
    for file in loaded.listed.iter().filter(is_migration) {
        if let Some(sql) = loaded.text(file) {
            definitions(&sql, &mut found);
        }
    }
    found.retain(|_, all| !all.is_empty() && all.values().all(|reads| *reads));
    found.into_keys().collect()
}

/// The words and signs of the text, without comments, quoted texts and bodies. A word in double quotes keeps its case.
fn tokens(sql: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = sql;
    while let Some(sign) = rest.chars().next() {
        let is_word = |sign: char| sign.is_alphanumeric() || sign == '_';
        let behind = |start: &str, end: &str| -> &str {
            let inner = rest.get(start.len()..).unwrap_or_default();
            inner.split_once(end).map_or("", |(_, rest)| rest)
        };
        rest = if rest.starts_with("--") {
            behind("--", "\n")
        } else if rest.starts_with("/*") {
            behind("/*", "*/")
        } else if sign == '\'' {
            behind("'", "'")
        } else if sign == '"' {
            let inner = rest.get(1..).unwrap_or_default();
            let (name, rest) = inner.split_once('"').unwrap_or((inner, ""));
            found.push(name.to_owned());
            rest
        } else if sign == '$' {
            let inner = rest.get(1..).unwrap_or_default();
            let tag = inner.split_once('$').map(|(tag, _)| tag);
            match tag.filter(|tag| tag.chars().all(is_word)) {
                Some(tag) => {
                    let quote = format!("${tag}$");
                    behind(&quote, &quote)
                }
                None => inner,
            }
        } else {
            let end = rest.find(|sign: char| !is_word(sign)).unwrap_or(rest.len());
            let end = end.max(sign.len_utf8());
            let (word, rest) = rest.split_at_checked(end).unwrap_or((rest, ""));
            if !sign.is_whitespace() {
                found.push(word.to_lowercase());
            }
            rest
        };
    }
    found
}

fn definitions(sql: &str, found: &mut Functions) {
    let tokens = tokens(sql);
    for statement in tokens.split(|token| token == ";") {
        let words: Vec<&str> = statement.iter().map(String::as_str).collect();
        let (is_new, rest) = match words.as_slice() {
            ["create", "or", "replace", "function", rest @ ..]
            | ["create", "function", rest @ ..] => (true, rest),
            ["alter", "function", rest @ ..] => (false, rest),
            ["drop", "function", "if", "exists", rest @ ..] | ["drop", "function", rest @ ..] => {
                found.remove(name_of(rest).0);
                continue;
            }
            _ => continue,
        };
        let (name, rest) = name_of(rest);
        // The arguments and the columns of `returns table (…)` can have any name.
        let mut depth = 0_usize;
        let mut arguments: Option<String> = None;
        let mut said = None;
        for word in rest {
            match *word {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        arguments.get_or_insert_default();
                    }
                }
                "stable" | "immutable" if depth == 0 => said = Some(true),
                "volatile" if depth == 0 => said = Some(false),
                word if depth > 0 && said.is_none() => {
                    arguments.get_or_insert_default().push_str(word);
                }
                _ => {}
            }
        }
        let all = found.entry(name.to_owned()).or_default();
        if is_new {
            all.insert(arguments.unwrap_or_default(), said.unwrap_or(false));
        } else if let Some(reads) = said {
            // The types alone do not say which of several definitions is meant.
            let is_one = all.len() == 1;
            all.values_mut()
                .for_each(|old| *old = reads && (is_one || *old));
        }
    }
}

/// The last part of a name such as `public.seen`, and what stands behind it.
fn name_of<'a, 'w>(words: &'w [&'a str]) -> (&'a str, &'w [&'a str]) {
    match words {
        [_, ".", name, rest @ ..] | [name, rest @ ..] => (name, rest),
        [] => ("", &[]),
    }
}

#[cfg(test)]
mod tests {
    use super::{Functions, definitions, reads};

    #[test]
    fn the_last_definition_says_whether_a_function_only_reads() {
        let mut found = Functions::new();
        for sql in [
            "create function public.seen(a int) returns int language sql stable as $$ select 1; $$;\n",
            "CREATE OR REPLACE\nFUNCTION \"getLate\"() returns int as $x$ select 'a;$$' $x$ language sql\nImmutable;",
            "create function writes() returns void as $$ insert into stable values (1); $$ language sql;",
            "create function turned() returns int stable as $$ select 1 $$ language sql;",
            "create or replace function turned() returns int as $$ select 1 $$ language sql; -- stable",
            "create function plain() returns int as 'select 1; select 2' language sql stable;",
            "create function later() returns int stable as $$ select 1 $$ language sql;",
            "alter function later() volatile;",
            "create function lists() returns table(id int, stable boolean) as $$ insert into t $$ language sql;",
            "create function two(a int) returns int stable as $$ $$; create function two(a text) returns int as $$ $$;",
            "create function gone() returns int stable as $$ $$; drop function if exists public.gone();",
        ] {
            definitions(sql, &mut found);
        }
        let mut told: Vec<&str> = Vec::new();
        for (name, all) in &found {
            if all.values().all(|reads| *reads) {
                told.push(name);
            }
        }
        assert_eq!(told, ["getLate", "plain", "seen"]);
    }

    #[test]
    fn a_call_that_goes_by_get_or_cannot_is_left_out() {
        let source = "db.rpc('one');\ndb.rpc('two', { id });\ndb.rpc('three', { id }, { get: true });\n\
                      db.rpc('four', { ids: [1] });\ndb.rpc('five', {}, { count: 'exact' });\ndb.rpc(name);\nrpc('six');\ndb.rpc('seven', { cursor: null });\n";
        let found: Vec<(u32, String)> = reads("a.ts", source)
            .into_iter()
            .map(|read| (read.line, read.name))
            .collect();
        let want = [(1, "one"), (2, "two"), (5, "five")];
        assert_eq!(found, want.map(|(line, name)| (line, name.to_owned())));
    }
}
