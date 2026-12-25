//! Each statement that makes a definition.

use super::read::Code;
use super::{Definition, Definitions, Dialect, Kind};
use sqlparser::tokenizer::Token;
use std::ops::Range;

/// The kinds of `CREATE` whose definitions can name a column only through a function.
const NAMES_NOTHING: [&str; 8] = [
    "DATABASE",
    "DOMAIN",
    "EXTENSION",
    "PUBLICATION",
    "ROLE",
    "SCHEMA",
    "SEQUENCE",
    "TYPE",
];

/// The two words of one type, and the one name that stands for each spelling of it.
const ALIASES: [(&str, &str); 15] = [
    ("int", "integer"),
    ("int4", "integer"),
    ("int2", "smallint"),
    ("int8", "bigint"),
    ("bool", "boolean"),
    ("float8", "double precision"),
    ("float4", "real"),
    ("float", "double precision"),
    ("decimal", "numeric"),
    ("varchar", "character varying"),
    ("char", "character"),
    ("timestamptz", "timestamp with time zone"),
    ("timestamp without time zone", "timestamp"),
    ("timetz", "time with time zone"),
    ("time without time zone", "time"),
];

/// A table, a view or a `CREATE` that names a thing: its kind and the place after the kind.
fn kind_of(code: &Code<'_>, create: usize) -> Option<(&'static str, usize)> {
    for at in create + 1..code.len().min(create + 16) {
        let word = code.word(at);
        if NAMES_NOTHING.contains(&word.as_str()) || word.starts_with("TEMP") {
            return None;
        }
        let found = match word.as_str() {
            "EVENT" if code.word(at + 1) == "TRIGGER" => continue,
            "FUNCTION" => "FUNCTION",
            "PROCEDURE" => "PROCEDURE",
            "VIEW" => "VIEW",
            "TRIGGER" => "TRIGGER",
            "POLICY" => "POLICY",
            "INDEX" => "INDEX",
            "RULE" => "RULE",
            "EVENT" => "EVENT",
            "TABLE" => "TABLE",
            _ => continue,
        };
        return Some((found, at + 1));
    }
    None
}

impl Definitions {
    /// The `CREATE` at `create`. One `in_block` stands beside what has its name.
    pub(super) fn create(&mut self, code: &Code<'_>, create: usize, in_block: bool) {
        let Some((kind, at)) = kind_of(code, create) else {
            return;
        };
        let at = code.after(at, &["CONCURRENTLY"]);
        let is_kept = code.is(at, &["IF", "NOT", "EXISTS"]);
        let at = code.after(at, &["IF", "NOT", "EXISTS"]);
        match kind {
            "TABLE" => self.table(code, at, is_kept),
            "INDEX" => self.index(code, at, is_kept, in_block),
            "TRIGGER" => self.on_a_table(code, at, Kind::Trigger, "ON", in_block),
            "POLICY" => self.on_a_table(code, at, Kind::Policy, "ON", in_block),
            "RULE" => self.on_a_table(code, at, Kind::Rule, "TO", in_block),
            "VIEW" => self.named(code, at, Kind::View, is_kept, in_block),
            "FUNCTION" => self.named(code, at, Kind::Function, is_kept, in_block),
            "PROCEDURE" => self.named(code, at, Kind::Procedure, is_kept, in_block),
            _ => self.named(code, at, Kind::Event, is_kept, in_block),
        }
    }

    fn put(
        &mut self,
        kind: Kind,
        table: String,
        name: String,
        definition: Definition,
        in_block: bool,
    ) {
        if in_block && self.has(kind, &table, &name) {
            self.add_beside(kind, table, name, definition);
        } else {
            self.add(kind, table, name, definition);
        }
    }

    /// A routine, a view or an event: its text starts after its name.
    fn named(&mut self, code: &Code<'_>, at: usize, kind: Kind, is_kept: bool, in_block: bool) {
        let (mut name, after) = code.name(at).unwrap_or_default();
        let is_routine = matches!(kind, Kind::Function | Kind::Procedure);
        if is_routine && code.dialect == Dialect::Postgres {
            name = signature(code, name, after);
        }
        let mut definition = Definition::default();
        definition.texts.extend(code.part("", after..code.len()));
        if kind == Kind::View {
            definition.stars = stars(code, after);
            let gone = self.gone.iter();
            let of_stars = gone.filter(|(table, _)| definition.stars.contains(table));
            definition.later = of_stars.cloned().collect();
        }
        if name.is_empty() {
            self.add_beside(kind, String::new(), name, definition);
        } else if !(is_kept && self.has(kind, "", &name)) {
            self.put(kind, String::new(), name, definition, in_block);
        }
    }

    /// A trigger, policy or rule stands on the table after `word`.
    fn on_a_table(&mut self, code: &Code<'_>, at: usize, kind: Kind, word: &str, in_block: bool) {
        let (name, after) = code.name(at).unwrap_or_default();
        let on = code.find(after..code.len(), &[word]);
        let table = on.and_then(|on| {
            let at = code.after(on + 1, &["ONLY"]);
            code.name(at).map(|(table, _)| table)
        });
        let mut definition = Definition::default();
        if kind == Kind::Trigger {
            let runs = code.find(after..code.len(), &["EXECUTE"]);
            definition.runs = runs
                .and_then(|at| code.name(at + 2))
                .map_or_else(String::new, |(name, _)| name);
        }
        if kind == Kind::Policy {
            definition.texts = clauses(code, after);
        } else {
            definition.texts.extend(code.part("", after..code.len()));
        }
        self.put(kind, table.unwrap_or_default(), name, definition, in_block);
    }

    /// Only the expressions of an index and its `WHERE` are uses: a plain column goes with it.
    fn index(&mut self, code: &Code<'_>, at: usize, is_kept: bool, in_block: bool) {
        let named = (code.word(at) != "ON").then(|| code.name(at)).flatten();
        let at = named.as_ref().map_or(at, |(_, after)| *after);
        let Some(on) = code.find(at..code.len(), &["ON"]) else {
            return;
        };
        let Some((table, mut open)) = code.name(code.after(on + 1, &["ONLY"])) else {
            return;
        };
        if code.word(open) == "USING" {
            open += 2;
        }
        let close = code.close(open);
        let mut definition = Definition::default();
        let mut columns = Vec::new();
        for element in code.list(open + 1..close) {
            let first = element.start;
            // `name(10)` is a prefix of a column in MySQL, not a call.
            let is_prefix = matches!(code.token(first + 2), Some(Token::Number(..)));
            let is_plain = code.ident(first).is_some()
                && (code.token(first + 1) != Some(&Token::LParen) || is_prefix);
            columns.extend(code.ident(first));
            for at in element.clone() {
                definition.own.extend(code.ident(at));
            }
            if !is_plain {
                definition.texts.extend(code.part("", element));
            }
        }
        if let Some(from) = code.find(close + 1..code.len(), &["WHERE"]) {
            definition.texts.extend(code.part("", from..code.len()));
        }
        let name = named.map_or_else(|| self.index_name(&table, &columns), |(name, _)| name);
        // A plain index is no use, but it holds its name.
        if !(is_kept && self.has(Kind::Index, &table, &name)) {
            self.put(Kind::Index, table, name, definition, in_block);
        }
    }

    fn table(&mut self, code: &Code<'_>, at: usize, is_kept: bool) {
        let Some((table, open)) = code.name(at) else {
            return;
        };
        if is_kept && self.tables.contains(&table) {
            return;
        }
        self.tables.insert(table.clone());
        if code.token(open) != Some(&Token::LParen) {
            return;
        }
        for element in code.list(open + 1..code.close(open)) {
            self.element(code, &table, element, false);
        }
    }

    /// A column or a constraint of a `CREATE TABLE` or an `ALTER TABLE`.
    pub(super) fn element(
        &mut self,
        code: &Code<'_>,
        table: &str,
        element: Range<usize>,
        is_kept: bool,
    ) {
        let mut at = element.start;
        let mut constraint = None;
        if code.word(at) == "CONSTRAINT" {
            // `MySQL` lets the name after `CONSTRAINT` be left out.
            let has_name = code.word(at + 1) != "FOREIGN";
            constraint = has_name.then(|| code.ident(at + 1)).flatten();
            at += if has_name { 2 } else { 1 };
        }
        if code.is(at, &["FOREIGN", "KEY"]) {
            let Some(open) = (at..element.end).find(|at| code.token(*at) == Some(&Token::LParen))
            else {
                return;
            };
            let columns = code.names(open);
            let from = code.close(open) + 1;
            let name = constraint.unwrap_or_else(|| self.key_name(table, &columns, false, is_kept));
            self.foreign_key(code, table, name, columns, from..element.end);
            return;
        }
        if code.word(at) == "CHECK" || code.word(at) == "LIKE" {
            return;
        }
        let Some(column) = code.ident(at) else {
            return;
        };
        if let Some(references) = code.find(at..element.end, &["REFERENCES"]) {
            let named = code.find(at..references, &["CONSTRAINT"]);
            let constraint = named.and_then(|at| code.ident(at + 1));
            let columns = vec![column.clone()];
            let name = constraint.unwrap_or_else(|| self.key_name(table, &columns, true, is_kept));
            self.foreign_key(code, table, name, columns, references..element.end);
        }
        let computed = code
            .find(at..element.end, &["AS"])
            .filter(|at| code.token(at + 1) == Some(&Token::LParen));
        if let Some(from) = computed {
            let mut definition = Definition::default();
            definition
                .texts
                .extend(code.part("", from..code.close(from + 1) + 1));
            self.add(Kind::Generated, table.to_owned(), column, definition);
        }
    }

    /// `from` starts at or before `REFERENCES`.
    fn foreign_key(
        &mut self,
        code: &Code<'_>,
        table: &str,
        name: String,
        columns: Vec<String>,
        from: Range<usize>,
    ) {
        let Some(references) = code.find(from.clone(), &["REFERENCES"]) else {
            return;
        };
        let Some((target, after)) = code.name(references + 1) else {
            return;
        };
        let mut definition = Definition {
            target: Some((target, code.names(after))),
            own: columns,
            ..Definition::default()
        };
        definition.texts.extend(code.part("", references..from.end));
        self.add(Kind::ForeignKey, table.to_owned(), name, definition);
    }
}

/// The clauses of a policy, which `ALTER POLICY` replaces one by one.
pub(super) fn clauses(code: &Code<'_>, from: usize) -> Vec<super::Text> {
    let end = code.len();
    let using = code.find(from..end, &["USING"]);
    let check = code.find(from..end, &["WITH", "CHECK"]);
    let head = using.into_iter().chain(check).min().unwrap_or(end);
    let parts = [
        Some(("on", from..head)),
        using.map(|at| {
            (
                "using",
                at..check.filter(|check| *check > at).unwrap_or(end),
            )
        }),
        check.map(|at| ("check", at..end)),
    ];
    let parts = parts.into_iter().flatten();
    parts
        .filter_map(|(clause, range)| code.part(clause, range))
        .collect()
}

/// `name(types)` of a routine, by which PostgreSQL tells two of one name apart.
pub(super) fn signature(code: &Code<'_>, name: String, open: usize) -> String {
    if code.token(open) != Some(&Token::LParen) {
        return name;
    }
    let types: Vec<String> = code
        .list(open + 1..code.close(open))
        .into_iter()
        .filter_map(|argument| type_of(code, argument))
        .collect();
    format!("{name}({})", types.join(","))
}

/// The type of one argument, or `None` for one that only comes out.
fn type_of(code: &Code<'_>, argument: Range<usize>) -> Option<String> {
    let mut at = argument.start;
    if code.word(at) == "OUT" {
        return None;
    }
    if matches!(code.word(at).as_str(), "IN" | "INOUT" | "VARIADIC") {
        at += 1;
    }
    let end = (at..argument.end)
        .find(|at| code.word(*at) == "DEFAULT" || code.token(*at) == Some(&Token::Eq))
        .unwrap_or(argument.end);
    // A name stands before the type when a second word follows that does not go on with the first.
    let goes_on = ["PRECISION", "VARYING", "WITH", "WITHOUT"];
    let is_named = at + 1 < end
        && code.ident(at + 1).is_some()
        && !goes_on.contains(&code.word(at + 1).as_str());
    if is_named {
        at += 1;
    }
    let mut words = Vec::new();
    let mut depth = 0_usize;
    for at in at..end {
        match code.token(at) {
            Some(Token::LParen) => depth += 1,
            Some(Token::RParen) => depth = depth.saturating_sub(1),
            // A quoted type is the same type: a dump of Supabase quotes each one.
            Some(Token::Word(word)) if depth == 0 => words.push(word.value.to_lowercase()),
            Some(token) if depth == 0 => words.push(token.to_string()),
            _ => {}
        }
    }
    let written = words.join(" ");
    let written = written
        .replace("pg_catalog . ", "")
        .replace("public . ", "");
    let at = written.find(" [").unwrap_or(written.len());
    let (base, brackets) = (written.get(..at)?, written.get(at..)?);
    let alias = ALIASES.iter().find(|(from, _)| *from == base);
    Some(format!("{}{brackets}", alias.map_or(base, |(_, to)| to)))
}

/// The tables of which a view of PostgreSQL takes each column, so the database ties it to them.
fn stars(code: &Code<'_>, from: usize) -> Vec<String> {
    if code.dialect != Dialect::Postgres {
        return Vec::new();
    }
    // Each table after `FROM`, `JOIN` or a comma, with its other name.
    let mut read: Vec<(String, String)> = Vec::new();
    for at in from..code.len() {
        let starts = matches!(code.word(at).as_str(), "FROM" | "JOIN")
            || code.token(at) == Some(&Token::Comma);
        if !starts {
            continue;
        }
        if let Some((table, after)) = code.name(code.after(at + 1, &["ONLY"])) {
            let other = code.ident(code.after(after, &["AS"]));
            let last = table.rsplit('.').next().unwrap_or_default().to_owned();
            read.push((table.clone(), other.unwrap_or(last.clone())));
            read.push((table, last));
        }
    }
    let mut found = Vec::new();
    for at in from..code.len() {
        if code.token(at) != Some(&Token::Mul) {
            continue;
        }
        let before = at.checked_sub(1);
        let is_after = |words: &[&str]| before.is_some_and(|at| words.contains(&&*code.word(at)));
        let is_listed = before.and_then(|at| code.token(at)) == Some(&Token::Comma);
        if before.and_then(|at| code.token(at)) == Some(&Token::Period) {
            let of = at.checked_sub(2).and_then(|at| code.ident(at));
            let tables = read.iter().filter(|(_, other)| Some(other) == of.as_ref());
            found.extend(tables.map(|(table, _)| table.clone()));
        } else if is_listed || is_after(&["SELECT", "DISTINCT", "ALL"]) {
            found.extend(read.iter().map(|(table, _)| table.clone()));
        }
    }
    found
}
