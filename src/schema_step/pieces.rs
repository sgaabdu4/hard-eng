//! The statements of a migration, each parsed alone, so that one that cannot be read hides no other.

use sqlparser::ast::Statement;
use sqlparser::dialect::{self, MySqlDialect, PostgreSqlDialect, SQLiteDialect};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan, Tokenizer, Whitespace};
use unknown::{changes_no_data, holds_no_row, without_unknown_clauses};

mod delimiter;
mod unknown;

/// A longer statement is not parsed, so that no tree gets too deep for the stack.
const TOKENS: usize = 50_000;
/// A statement that starts with one of these words can remove, so it blocks when it is not read.
const REMOVING: [&str; 4] = ["DROP", "ALTER", "TRUNCATE", "DELETE"];
/// What `DROP` and `ALTER` of these kinds change holds no stored row.
const NO_DATA: [&str; 14] = [
    "AGGREGATE",
    "CAST",
    "EVENT",
    "FUNCTION",
    "INDEX",
    "POLICY",
    "PROCEDURE",
    "PUBLICATION",
    "ROLE",
    "STATISTICS",
    "SUBSCRIPTION",
    "TEXT",
    "TRIGGER",
    "VIEW",
];
const ALTERED_ONLY: [&str; 3] = ["DEFAULT", "EXTENSION", "SEQUENCE"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Dialect {
    #[default]
    Postgres,
    Sqlite,
    MySql,
}

impl Dialect {
    /// A name as the database keeps it: PostgreSQL keeps the case of a quoted one.
    pub(super) fn name(self, value: &str, is_quoted: bool) -> String {
        if self == Dialect::Postgres && is_quoted {
            value.to_owned()
        } else {
            value.to_lowercase()
        }
    }

    fn parser(self) -> &'static dyn dialect::Dialect {
        match self {
            Dialect::Postgres => &PostgreSqlDialect {},
            Dialect::Sqlite => &SQLiteDialect {},
            Dialect::MySql => &MySqlDialect {},
        }
    }
}

pub(super) enum Read {
    Statement(Box<Statement>),
    /// Its first words show that it can remove no stored row and break no table.
    Settled,
    Unread {
        why: String,
        blocks: bool,
    },
}

pub(super) struct Piece {
    pub(super) line: u32,
    pub(super) read: Read,
    /// The words in lower case, kept only for a statement that is not read.
    pub(super) words: String,
}

fn tokens(text: &str, dialect: Dialect) -> (Vec<TokenWithSpan>, Option<(u32, String)>) {
    let mut found = Vec::new();
    let read = Tokenizer::new(dialect.parser(), text).tokenize_with_location_into_buf(&mut found);
    let stopped = read
        .err()
        .map(|error| (line_of(error.location.line), error.message));
    (found, stopped)
}

fn line_of(line: u64) -> u32 {
    u32::try_from(line).unwrap_or(u32::MAX)
}

fn word(token: &TokenWithSpan) -> Option<String> {
    match &token.token {
        Token::Word(word) if word.quote_style.is_none() => Some(word.value.to_ascii_uppercase()),
        _ => None,
    }
}

pub(super) fn is_blank(token: &TokenWithSpan) -> bool {
    matches!(token.token, Token::Whitespace(_))
}

struct Cut {
    pieces: Vec<Vec<TokenWithSpan>>,
    /// The tokens after the last `;`.
    last: Vec<TokenWithSpan>,
    /// The count of the bodies that are still open.
    depth: usize,
    /// The lines on which `psql` runs another file or a command.
    runs: Vec<u64>,
}

/// `\i`, `\ir` and `\!` of `psql` run what this check does not read.
fn runs_more(next: Option<&TokenWithSpan>) -> bool {
    next.is_some_and(|token| {
        let said = token.token.to_string().to_ascii_lowercase();
        matches!(said.as_str(), "i" | "ir" | "include" | "include_relative")
            || said.starts_with('!')
    })
}

/// Takes the word after an `END`, and tells whether that `END` closes a body or a `CASE`.
fn closes(
    rest: &mut std::iter::Peekable<std::vec::IntoIter<TokenWithSpan>>,
    open: &mut Vec<TokenWithSpan>,
) -> bool {
    while rest.peek().is_some_and(is_blank) {
        open.extend(rest.next());
    }
    let next = rest.peek().and_then(word).unwrap_or_default();
    // `END IF` and its like close a step that opened no body here.
    let is_of_a_step = matches!(next.as_str(), "IF" | "LOOP" | "WHILE" | "REPEAT");
    if is_of_a_step || next == "CASE" {
        open.extend(rest.next());
    }
    !is_of_a_step
}

/// Cuts at each `;` outside a `BEGIN ... END` body of a trigger or a function. `MySQL` writes the
/// body of each routine without a string around it.
fn split(tokens: Vec<TokenWithSpan>, dialect: Dialect) -> Cut {
    let (kinds, within): (&[&str], usize) = if dialect == Dialect::MySql {
        (&["TRIGGER", "PROCEDURE", "FUNCTION", "EVENT"], 12)
    } else {
        (&["TRIGGER"], 4)
    };
    let mut pieces = Vec::new();
    let mut open: Vec<TokenWithSpan> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut depth = 0_usize;
    let mut skipped_line = None;
    let mut runs = Vec::new();
    let mut rest = tokens.into_iter().peekable();
    while let Some(mut token) = rest.next() {
        let line = token.span.start.line;
        if skipped_line == Some(line) {
            continue;
        }
        if words.is_empty() && token.token == Token::Backslash {
            skipped_line = Some(line);
            if runs_more(rest.peek()) {
                runs.push(line);
            }
            continue;
        }
        // Behind a `DELIMITER` line only a routine holds its `;` up to the stated delimiter.
        let mut is_held = false;
        if token.token == Token::Char(delimiter::INNER) {
            token.token = Token::SemiColon;
            is_held = words.first().is_some_and(|it| it == "CREATE")
                && words.iter().any(|it| kinds.contains(&it.as_str()));
        }
        let is_end_mark = token.token == Token::Char(delimiter::END);
        if is_end_mark || token.token == Token::SemiColon && depth == 0 && !is_held {
            if !words.is_empty() {
                pieces.push(std::mem::take(&mut open));
            }
            open.clear();
            words.clear();
            depth = 0;
            continue;
        }
        if !is_blank(&token) {
            let found = word(&token).unwrap_or_default();
            let starts_body =
                found == "BEGIN" && words.first().is_some_and(|it| it == "CREATE") && {
                    while rest.peek().is_some_and(is_blank) {
                        open.extend(rest.next());
                    }
                    words.iter().any(|it| kinds.contains(&it.as_str()))
                        || rest.peek().and_then(word).is_some_and(|it| it == "ATOMIC")
                };
            let is_end = found == "END";
            if starts_body || depth > 0 && found == "CASE" {
                depth += 1;
            }
            if words.len() < within {
                words.push(found);
            }
            if is_end {
                open.push(token);
                if depth == 0 || closes(&mut rest, &mut open) {
                    depth = depth.saturating_sub(1);
                }
                continue;
            }
        }
        open.push(token);
    }
    if words.is_empty() {
        open.clear();
    }
    Cut {
        pieces,
        last: open,
        depth,
        runs,
    }
}

/// `true` for the line that starts the part that runs, `false` for the one that starts the other.
fn marker(comment: &str) -> Option<bool> {
    let mut words = comment.split_whitespace();
    let said = match words.next()? {
        "+goose" => words.next()?,
        first => first.strip_prefix("migrate:")?,
    };
    match said.to_ascii_lowercase().as_str() {
        "up" => Some(true),
        "down" => Some(false),
        _ => None,
    }
}

/// A file of dbmate or goose holds the way back too, which does not run.
fn without_down_part(mut tokens: Vec<TokenWithSpan>) -> Vec<TokenWithSpan> {
    let (mut has_up, mut is_down) = (false, false);
    tokens.retain(|token| {
        if let Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) = &token.token
            && token.span.start.column == 1
            && let Some(is_up) = marker(comment)
        {
            has_up |= is_up;
            is_down = has_up && !is_up;
        }
        !is_down
    });
    tokens
}

fn parsed(tokens: Vec<TokenWithSpan>, dialect: Dialect) -> Result<Statement, String> {
    let mut parser = Parser::new(dialect.parser()).with_tokens_with_locations(tokens);
    let statement = parser
        .parse_statement()
        .map_err(|error| error.to_string())?;
    match parser.peek_token().token {
        Token::EOF => Ok(statement),
        other => Err(format!("the parser stops before {other}")),
    }
}

fn piece(tokens: Vec<TokenWithSpan>, dialect: Dialect) -> Piece {
    let solid: Vec<&TokenWithSpan> = tokens.iter().filter(|token| !is_blank(token)).collect();
    let line = solid
        .first()
        .map_or(1, |token| line_of(token.span.start.line));
    let start = |at: usize| {
        solid
            .get(at)
            .and_then(|token| word(token))
            .unwrap_or_default()
    };
    let (first, second) = (start(0), start(1));
    let has_no_data = matches!(first.as_str(), "DROP" | "ALTER")
        && (NO_DATA.contains(&second.as_str())
            || first == "ALTER" && ALTERED_ONLY.contains(&second.as_str()));
    if first == "PRAGMA" || has_no_data {
        return Piece {
            line,
            read: Read::Settled,
            words: String::new(),
        };
    }
    let is_safe = first == "ALTER" && changes_no_data(&solid);
    let is_long = solid.len() > TOKENS;
    let unread = |why: String, tokens: &[TokenWithSpan]| Piece {
        line,
        read: Read::Unread {
            why,
            blocks: REMOVING.contains(&first.as_str()),
        },
        words: tokens
            .iter()
            .map(|token| token.token.to_string())
            .collect::<String>()
            .to_lowercase(),
    };
    if first == "DO" {
        return unread("a DO block".into(), &tokens);
    }
    if is_long {
        return unread("the statement is too long to read".into(), &tokens);
    }
    let statement = |statement| Piece {
        line,
        read: Read::Statement(Box::new(statement)),
        words: String::new(),
    };
    match parsed(tokens.clone(), dialect) {
        Ok(read) => statement(read),
        Err(why) if holds_no_row(&solid) => Piece {
            line,
            read: Read::Unread { why, blocks: false },
            words: String::new(),
        },
        Err(_) if is_safe => Piece {
            line,
            read: Read::Settled,
            words: String::new(),
        },
        Err(why) => without_unknown_clauses(&tokens)
            .and_then(|shorter| parsed(shorter, dialect).ok())
            .map_or_else(|| unread(why, &tokens), statement),
    }
}

struct Whole {
    /// The text that the tokens stand in.
    text: String,
    cut: Cut,
    dialect: Dialect,
    /// Why the end of the file is not cut into statements, and on which line.
    stopped: Option<(u32, String)>,
}

/// A backtick is no part of Postgres, so a file with one for a name is read as `MySQL`.
fn cut(text: &str, dialect: Dialect) -> Whole {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // drizzle writes this mark between statements, and MySQL takes `--` with no blank as two minus.
    let text = text.replace("--> statement-breakpoint", "-- statement-breakpoint");
    let marked = delimiter::mark(&text);
    let mut dialect = dialect;
    if marked.is_some() {
        dialect = Dialect::MySql;
    }
    let text = marked.as_deref().unwrap_or(&text);
    let (mut found, mut stopped) = tokens(text, dialect);
    if dialect == Dialect::Postgres && found.iter().any(|one| one.token == Token::Char('`')) {
        dialect = Dialect::MySql;
        (found, stopped) = tokens(text, dialect);
    }
    let cut = split(without_down_part(found), dialect);
    // A body with no end would hide each statement after it.
    if stopped.is_none() && cut.depth > 0 {
        stopped = Some((1, "a body has no END".into()));
    }
    Whole {
        text: text.to_owned(),
        cut,
        dialect,
        stopped,
    }
}

/// The text of each statement with its tokens, and the rest of a file that cannot be cut.
pub(super) struct Sources {
    pub(super) text: String,
    pub(super) statements: Vec<Vec<TokenWithSpan>>,
    pub(super) dialect: Dialect,
    pub(super) is_cut_off: bool,
}

pub(super) fn sources(text: &str, dialect: Dialect) -> Sources {
    let Whole {
        text,
        cut,
        stopped,
        dialect,
    } = cut(text, dialect);
    let mut statements = cut.pieces;
    let is_cut_off = stopped.is_some();
    if !is_cut_off && !cut.last.is_empty() {
        statements.push(cut.last);
    }
    Sources {
        text,
        statements,
        dialect,
        is_cut_off,
    }
}

pub(super) fn statements(text: &str, dialect: Dialect) -> (Vec<Piece>, Dialect) {
    let Whole {
        text,
        cut,
        dialect,
        stopped,
    } = cut(text, dialect);
    let Cut {
        pieces: whole,
        last,
        runs,
        ..
    } = cut;
    let mut pieces: Vec<Piece> = whole.into_iter().map(|one| piece(one, dialect)).collect();
    pieces.extend(runs.into_iter().map(|line| Piece {
        line: line_of(line),
        read: Read::Unread {
            why: "a psql line that runs another file or a command".into(),
            blocks: false,
        },
        words: String::new(),
    }));
    pieces.sort_by_key(|piece| piece.line);
    if let Some((line, message)) = stopped {
        let first = last.iter().find(|token| !is_blank(token));
        pieces.push(Piece {
            line: first.map_or(line, |token| line_of(token.span.start.line)),
            read: Read::Unread {
                why: format!("the rest of the file cannot be read: {message}"),
                blocks: true,
            },
            words: text.to_lowercase(),
        });
    } else if !last.is_empty() {
        pieces.push(piece(last, dialect));
    }
    (pieces, dialect)
}

#[cfg(test)]
mod tests;
