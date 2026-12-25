//! What the parser does not know, and what of it can lose nothing.

use super::word;
use sqlparser::tokenizer::{Token, TokenWithSpan};

/// Steps of an `ALTER` that the parser does not know and that change no stored row and break no
/// old code. A statement with a second step is none of them.
pub(super) fn changes_no_data(solid: &[&TokenWithSpan]) -> bool {
    let mut depth = 0_usize;
    for token in solid {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            Token::Comma if depth == 0 => return false,
            _ => {}
        }
    }
    let words: Vec<String> = solid
        .iter()
        .map(|token| word(token).unwrap_or_default())
        .collect();
    let at = |place: usize| words.get(place).map_or("", String::as_str);
    let has = |one: &str, next: &str| words.windows(2).any(|two| two == [one, next]);
    let gives_owner = words.len() > 3
        && words
            .get(words.len() - 3..words.len() - 1)
            .is_some_and(|two| two == ["OWNER", "TO"]);
    let is_storage = ["COMPRESSION", "STATISTICS", "STORAGE", "TABLESPACE"]
        .iter()
        .any(|one| has("SET", one));
    gives_owner
        || is_storage
        || has("ADD", "GENERATED")
        || has("ALTER", "CONSTRAINT")
        || has("CLUSTER", "ON")
        || has("WITHOUT", "CLUSTER")
        || at(1) == "DATABASE" && matches!(at(3), "SET" | "RESET")
}

/// What stands after the name of an `ALTER TABLE`, step by step.
const TABLE_STEPS: [&[&str]; 6] = [
    &["RENAME", "INDEX"],
    &["RENAME", "KEY"],
    &["DROP", "CHECK"],
    &["COMMENT"],
    &["ENGINE"],
    &["CONVERT", "TO"],
];
/// The words that change the numbers of an identity column.
const SEQUENCE_OPTIONS: [&str; 9] = [
    "CACHE",
    "CYCLE",
    "GENERATED",
    "INCREMENT",
    "MAXVALUE",
    "MINVALUE",
    "NO",
    "SEQUENCE",
    "START",
];

fn words(solid: &[&TokenWithSpan]) -> Vec<String> {
    solid
        .iter()
        .map(|token| word(token).unwrap_or_default())
        .collect()
}

/// The steps after the name that starts at `at`, cut at each `,` outside parentheses.
fn steps<'a>(solid: &'a [&'a TokenWithSpan], mut at: usize) -> Vec<Vec<String>> {
    while solid
        .get(at + 1)
        .is_some_and(|it| it.token == Token::Period)
    {
        at += 2;
    }
    let rest = solid.get(at + 1..).unwrap_or_default();
    let mut depth = 0_usize;
    let parts = rest.split(|token| {
        match token.token {
            Token::LParen => depth += 1,
            Token::RParen => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && token.token == Token::Comma
    });
    parts.map(words).collect()
}

fn is_identity_step(step: &[String]) -> bool {
    let at = |place: usize| step.get(place).map_or("", String::as_str);
    if at(0) != "ALTER" {
        return false;
    }
    let after_name = if at(1) == "COLUMN" { 3 } else { 2 };
    match (at(after_name), at(after_name + 1)) {
        ("RESTART", _) | ("DROP", "IDENTITY") => true,
        ("SET", option) => SEQUENCE_OPTIONS.contains(&option),
        _ => false,
    }
}

/// A valid statement that the parser does not know and that removes no stored row. It is named.
pub(super) fn holds_no_row(solid: &[&TokenWithSpan]) -> bool {
    let words = words(solid);
    let at = |place: usize| words.get(place).map_or("", String::as_str);
    if !matches!(at(0), "ALTER" | "DROP") {
        return false;
    }
    let is_of_no_table = matches!(at(1), "LANGUAGE" | "OPERATOR" | "SERVER")
        || (at(1), at(2)) == ("FOREIGN", "DATA")
        || (at(1), at(2)) == ("USER", "MAPPING");
    if is_of_no_table {
        return true;
    }
    match (at(0), at(1)) {
        ("ALTER", "DOMAIN" | "GROUP" | "SYSTEM") => true,
        ("ALTER", "TYPE") => steps(solid, 2)
            .iter()
            .all(|step| step.starts_with(&["ADD".into(), "ATTRIBUTE".into()])),
        ("ALTER", "TABLE") => {
            let mut name = 2;
            while matches!(at(name), "IF" | "EXISTS" | "ONLY") {
                name += 1;
            }
            steps(solid, name).iter().all(|step| {
                is_identity_step(step)
                    || TABLE_STEPS.iter().any(|wanted| {
                        step.len() >= wanted.len() && step.iter().zip(*wanted).all(|(a, b)| a == b)
                    })
            })
        }
        _ => false,
    }
}

/// The tokens without the clauses that the parser does not know and that change no name, column or
/// row that a rule looks at, or `None` when there are none.
pub(super) fn without_unknown_clauses(tokens: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let options = without_identity_options(tokens);
    let filled = without_data_clause(options.as_deref().unwrap_or(tokens));
    filled.or(options)
}

/// A new materialized view or table ends with `WITH DATA` or `WITH NO DATA`.
fn without_data_clause(tokens: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let solid: Vec<(usize, String)> = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| !matches!(token.token, Token::Whitespace(_)))
        .map(|(at, token)| (at, word(token).unwrap_or_default()))
        .collect();
    let at = |back: usize| {
        let found = solid.len().checked_sub(back).and_then(|at| solid.get(at));
        found.map_or("", |(_, word)| word.as_str())
    };
    let length = match (at(3), at(2), at(1)) {
        ("WITH", "NO", "DATA") => 3,
        (_, "WITH", "DATA") => 2,
        _ => return None,
    };
    let (end, _) = solid.get(solid.len().checked_sub(length)?)?;
    tokens.get(..*end).map(<[_]>::to_vec)
}

/// The options of each `GENERATED ... AS IDENTITY ( ... )`, of which the parser knows only some.
fn without_identity_options(tokens: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let mut kept = Vec::with_capacity(tokens.len());
    let mut before: [String; 4] = Default::default();
    let mut depth = 0_usize;
    let mut is_changed = false;
    for token in tokens {
        if depth == 0 && token.token == Token::LParen {
            let [first, second, third, fourth] = &before;
            let is_identity = third == "AS"
                && fourth == "IDENTITY"
                && (second == "ALWAYS" || (first.as_str(), second.as_str()) == ("BY", "DEFAULT"));
            if is_identity {
                (depth, is_changed) = (1, true);
                before = Default::default();
                continue;
            }
        } else if depth > 0 {
            match token.token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            continue;
        }
        if !matches!(token.token, Token::Whitespace(_)) {
            before.rotate_left(1);
            before[3] = word(token).unwrap_or_default();
        }
        kept.push(token.clone());
    }
    is_changed.then_some(kept)
}
