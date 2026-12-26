//! What the migrations of one folder define and the database then runs on its own: functions,
//! procedures, views, triggers, policies, rules, events, generated columns, index expressions and
//! foreign keys. The last definition of each one is code that runs, so it is a use of what it names.

use super::pieces::{self, Dialect, is_blank};
use super::uses::{Of, Removal};
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

mod alter;
mod create;
mod drop;
mod names;
pub(super) mod read;

pub(super) use names::shows_mysql;
use read::{Code, Lines};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Function,
    Procedure,
    View,
    Trigger,
    Policy,
    Rule,
    Event,
    Index,
    Generated,
    ForeignKey,
    /// The end of a file that cannot be cut into statements.
    Rest,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    kind: Kind,
    /// The table that it goes away with, or an empty text.
    table: String,
    /// The name, with the types of the arguments for a routine of PostgreSQL.
    name: String,
    /// Not 0 for one that no later statement replaces.
    extra: usize,
}

/// A part of a definition as it is written.
#[derive(Clone)]
pub(super) struct Text {
    clause: &'static str,
    pub(super) path: String,
    /// The line of the file on which the text starts.
    pub(super) line: u32,
    pub(super) text: String,
}

#[derive(Default)]
struct Definition {
    texts: Vec<Text>,
    /// The tables of which a view takes each column with `*`.
    stars: Vec<String>,
    /// The columns of a table of `stars` that the view does not hold.
    later: BTreeSet<(String, String)>,
    /// The table and columns that a foreign key points at.
    target: Option<(String, Vec<String>)>,
    /// The columns of its own table that an index or a foreign key is made of.
    own: Vec<String>,
    /// The function that a trigger runs, or an empty text.
    runs: String,
}

/// How a definition can use a removed thing.
pub(super) enum How<'a> {
    /// When one of its texts names the thing.
    Words(Cow<'a, [Text]>),
    /// By its form, at this place.
    Surely(&'a str, u32),
}

/// The name of the part of a migration that no statement can be cut from.
pub(super) const REST: &str = "a part that cannot be read";

pub(super) struct Definitions {
    dialect: Dialect,
    items: BTreeMap<Key, Definition>,
    tables: BTreeSet<String>,
    count: usize,
    /// Set for a folder of `MySQL`, which names a foreign key its own way.
    pub(super) is_mysql: bool,
    /// The columns that the change dropped and did not add again.
    gone: BTreeSet<(String, String)>,
}

impl Definitions {
    pub(super) fn new(dialect: Dialect) -> Definitions {
        Definitions {
            dialect,
            items: BTreeMap::new(),
            tables: BTreeSet::new(),
            count: 0,
            is_mysql: dialect == Dialect::MySql,
            gone: BTreeSet::new(),
        }
    }

    /// Call for each migration in the order in which they run. `is_new` is set for one of the change,
    /// whose dropped columns are still judged, so what is made of them stays.
    pub(super) fn run(&mut self, path: &str, text: &str, is_new: bool) {
        let sources = pieces::sources(text, self.dialect);
        let lines = Lines::of(&sources.text);
        for tokens in &sources.statements {
            let code = Code::new(&sources.text, &lines, tokens, sources.dialect, path, 0);
            if code.word(0) == "DO" {
                self.block(tokens, path);
            } else {
                self.apply(&code, is_new);
            }
        }
        if sources.is_cut_off {
            let last = sources.statements.last();
            let end = last.map_or(0, |tokens| {
                Code::new(&sources.text, &lines, tokens, sources.dialect, path, 0).end()
            });
            let rest = sources.text.get(end..).unwrap_or_default();
            let line = sources.text.get(..end).unwrap_or_default();
            let line = u32::try_from(line.matches('\n').count() + 1).unwrap_or(u32::MAX);
            let definition = Definition {
                texts: vec![Text {
                    clause: "",
                    path: path.to_owned(),
                    line,
                    text: rest.to_owned(),
                }],
                ..Definition::default()
            };
            self.add_beside(Kind::Rest, String::new(), String::new(), definition);
        }
    }

    fn apply(&mut self, code: &Code<'_>, is_new: bool) {
        match code.word(0).as_str() {
            "CREATE" => self.create(code, 0, false),
            "DROP" => self.drop(code),
            "ALTER" => self.alter(code, is_new),
            "RENAME" if code.word(1) == "TABLE" => self.rename_tables(code),
            _ => {}
        }
    }

    /// What a `DO` block makes runs only when its conditions hold, so it replaces nothing.
    fn block(&mut self, tokens: &[TokenWithSpan], path: &str) {
        for token in tokens.iter().filter(|token| !is_blank(token)) {
            let body = match &token.token {
                Token::DollarQuotedString(body) => &body.value,
                Token::SingleQuotedString(body) => body,
                _ => continue,
            };
            let above = u32::try_from(token.span.start.line.saturating_sub(1)).unwrap_or(u32::MAX);
            let sources = pieces::sources(body, self.dialect);
            let lines = Lines::of(&sources.text);
            for tokens in &sources.statements {
                let code = Code::new(&sources.text, &lines, tokens, sources.dialect, path, above);
                if let Some(at) = (0..code.len()).find(|at| code.word(*at) == "CREATE") {
                    self.create(&code, at, true);
                }
            }
        }
    }

    fn add(&mut self, kind: Kind, table: String, name: String, definition: Definition) {
        let key = Key {
            kind,
            table,
            name,
            extra: 0,
        };
        self.items.insert(key, definition);
    }

    fn add_beside(&mut self, kind: Kind, table: String, name: String, definition: Definition) {
        self.count += 1;
        let key = Key {
            kind,
            table,
            name,
            extra: self.count,
        };
        self.items.insert(key, definition);
    }

    fn has(&self, kind: Kind, table: &str, name: &str) -> bool {
        self.items.contains_key(&Key {
            kind,
            table: table.to_owned(),
            name: name.to_owned(),
            extra: 0,
        })
    }

    /// Gives each definition whose key `change` rewrites its new key.
    fn rekey(&mut self, change: impl Fn(&Key) -> Option<Key>) {
        let moved: Vec<(Key, Key)> = self
            .items
            .keys()
            .filter_map(|key| Some((key.clone(), change(key)?)))
            .collect();
        for (from, to) in moved {
            if let Some(definition) = self.items.remove(&from) {
                self.items.insert(to, definition);
            }
        }
    }

    /// Each definition that can use the removal, and how.
    pub(super) fn that_can_use<'a>(
        &'a self,
        removal: &'a Removal,
    ) -> impl Iterator<Item = (&'a Key, How<'a>)> {
        let column = removal.names.first();
        self.items.iter().filter_map(move |(key, definition)| {
            let how = match &removal.of {
                Of::Bucket => return None,
                Of::Table(table) => definition.uses_table(key, table)?,
                Of::Column(table) => definition.uses_column(key, table, column?)?,
            };
            Some((key, how))
        })
    }
}

impl Definition {
    fn words(&self) -> How<'_> {
        How::Words(Cow::Borrowed(&self.texts))
    }

    /// In a definition on another table, a name with that table in front is a column of that table.
    fn words_beside(&self, key: &Key, table: &str, column: &str) -> How<'_> {
        let last = |name: &str| name.rsplit('.').next().unwrap_or_default().to_owned();
        if key.table.is_empty() || last(&key.table) == last(table) {
            return self.words();
        }
        let mut texts = self.texts.clone();
        let mut has_one = false;
        for one in &mut texts {
            if let Some(left) = names::without_of_table(&one.text, &key.table, column) {
                one.text = left;
                has_one = true;
            }
        }
        if has_one {
            How::Words(Cow::Owned(texts))
        } else {
            self.words()
        }
    }

    fn surely(&self) -> Option<How<'_>> {
        self.texts
            .first()
            .map(|one| How::Surely(&one.path, one.line))
    }

    /// What is on the table itself goes with it.
    fn uses_table(&self, key: &Key, table: &str) -> Option<How<'_>> {
        match key.kind {
            Kind::Index | Kind::Generated => None,
            _ if key.table == table => None,
            Kind::ForeignKey => {
                let points_at = self.target.as_ref().is_some_and(|(to, _)| to == table);
                self.surely().filter(|_| points_at)
            }
            _ => Some(self.words()),
        }
    }

    fn uses_column(&self, key: &Key, table: &str, column: &str) -> Option<How<'_>> {
        match key.kind {
            // Only its own table can stand in the expression of an index or a generated column.
            Kind::Index => (key.table == table).then(|| self.words()),
            Kind::Generated => (key.table == table && key.name != column).then(|| self.words()),
            Kind::ForeignKey => {
                let points_at = self.target.as_ref().is_some_and(|(to, columns)| {
                    to == table && columns.iter().any(|one| one == column)
                });
                self.surely().filter(|_| points_at)
            }
            Kind::View if self.stars.iter().any(|one| one == table) => {
                let is_later = self.later.contains(&(table.to_owned(), column.to_owned()));
                if is_later {
                    Some(self.words())
                } else {
                    self.surely()
                }
            }
            _ => Some(self.words_beside(key, table, column)),
        }
    }
}

/// `name(types)` as the name and the types with their `(`, or an empty text.
fn parts(name: &str) -> (&str, &str) {
    let at = name.find('(').unwrap_or(name.len());
    (
        name.get(..at).unwrap_or(name),
        name.get(at..).unwrap_or_default(),
    )
}

impl Key {
    /// The thing, as a finding names it.
    pub(super) fn shown(&self) -> String {
        let name = self.name.split('(').next().unwrap_or_default();
        let table = &self.table;
        match self.kind {
            Kind::Function => format!("the function {name}"),
            Kind::Procedure => format!("the procedure {name}"),
            Kind::View => format!("the view {name}"),
            Kind::Trigger => format!("the trigger {name} on {table}"),
            Kind::Policy => format!("the policy {name} on {table}"),
            Kind::Rule => format!("the rule {name} on {table}"),
            Kind::Event => format!("the event {name}"),
            Kind::Index => format!("the index {name}"),
            Kind::Generated => format!("the generated column {table}.{name}"),
            Kind::ForeignKey => format!("the foreign key {name} of {table}"),
            Kind::Rest => REST.to_owned(),
        }
    }
}
