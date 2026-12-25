//! The words, names and groups of one statement, with the text that they stand in.

use super::{Dialect, Text};
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Whitespace};
use std::ops::Range;

pub(in crate::schema_step) fn is_blank(token: &TokenWithSpan) -> bool {
    matches!(
        token.token,
        Token::Whitespace(
            Whitespace::Space
                | Whitespace::Newline
                | Whitespace::Tab
                | Whitespace::SingleLineComment { .. }
                | Whitespace::MultiLineComment(_)
        )
    )
}

/// Where each line of a text starts, and whether a column of it is a byte.
pub(in crate::schema_step) struct Lines {
    starts: Vec<(usize, bool)>,
}

impl Lines {
    pub(in crate::schema_step) fn of(text: &str) -> Lines {
        let lines = text.split_inclusive('\n');
        let starts = lines.scan(0, |at, line| {
            let start = *at;
            *at += line.len();
            Some((start, line.is_ascii()))
        });
        Lines {
            starts: starts.collect(),
        }
    }
}

/// One statement without its blanks.
pub(in crate::schema_step) struct Code<'a> {
    text: &'a str,
    lines: &'a Lines,
    solid: Vec<&'a TokenWithSpan>,
    pub(in crate::schema_step) dialect: Dialect,
    path: &'a str,
    /// The lines of the file above `text`.
    above: u32,
}

impl<'a> Code<'a> {
    pub(in crate::schema_step) fn new(
        text: &'a str,
        lines: &'a Lines,
        tokens: &'a [TokenWithSpan],
        dialect: Dialect,
        path: &'a str,
        above: u32,
    ) -> Code<'a> {
        Code {
            text,
            lines,
            solid: tokens.iter().filter(|token| !is_blank(token)).collect(),
            dialect,
            path,
            above,
        }
    }

    /// The part of the statement that starts at `at`.
    pub(in crate::schema_step) fn from(&self, at: usize) -> Code<'a> {
        Code {
            solid: self.solid.get(at..).unwrap_or_default().to_vec(),
            ..*self
        }
    }

    pub(in crate::schema_step) fn len(&self) -> usize {
        self.solid.len()
    }

    pub(in crate::schema_step) fn token(&self, at: usize) -> Option<&'a Token> {
        self.solid.get(at).map(|one| &one.token)
    }

    /// The line of the file on which the token at `at` stands.
    pub(in crate::schema_step) fn line(&self, at: usize) -> u32 {
        let line = self.solid.get(at).map_or(1, |one| one.span.start.line);
        u32::try_from(line)
            .unwrap_or(u32::MAX)
            .saturating_add(self.above)
    }

    /// The word at `at` in upper case when it is not quoted, else an empty text.
    pub(in crate::schema_step) fn word(&self, at: usize) -> String {
        match self.token(at) {
            Some(Token::Word(word)) if word.quote_style.is_none() => word.value.to_uppercase(),
            _ => String::new(),
        }
    }

    pub(in crate::schema_step) fn is(&self, at: usize, words: &[&str]) -> bool {
        (at..).zip(words).all(|(at, word)| self.word(at) == *word)
    }

    /// The place after `words` when they stand at `at`, else `at`.
    pub(in crate::schema_step) fn after(&self, at: usize, words: &[&str]) -> usize {
        if self.is(at, words) {
            at + words.len()
        } else {
            at
        }
    }

    /// One part of a name, as the database keeps it.
    pub(in crate::schema_step) fn ident(&self, at: usize) -> Option<String> {
        match self.token(at)? {
            Token::Word(word) => Some(self.dialect.name(&word.value, word.quote_style.is_some())),
            Token::SingleQuotedString(value) | Token::DoubleQuotedString(value) => {
                Some(self.dialect.name(value, true))
            }
            _ => None,
        }
    }

    /// A name with its schema, without `public` or `main`, and the place after it.
    pub(in crate::schema_step) fn name(&self, mut at: usize) -> Option<(String, usize)> {
        let mut parts = vec![self.ident(at)?];
        at += 1;
        while self.token(at) == Some(&Token::Period) {
            parts.push(self.ident(at + 1)?);
            at += 2;
        }
        let has_default_schema = parts
            .first()
            .is_some_and(|it| it == "public" || it == "main");
        if parts.len() > 1 && has_default_schema {
            parts.remove(0);
        }
        Some((parts.join("."), at))
    }

    /// The place of the `)` that closes the `(` at `open`, or the end.
    pub(in crate::schema_step) fn close(&self, open: usize) -> usize {
        let mut depth = 0_usize;
        for at in open..self.len() {
            match self.token(at) {
                Some(Token::LParen) => depth += 1,
                Some(Token::RParen) if depth <= 1 => return at,
                Some(Token::RParen) => depth -= 1,
                _ => {}
            }
        }
        self.len()
    }

    /// The parts of `range` between the commas that stand in no `( )`.
    pub(in crate::schema_step) fn list(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut parts = Vec::new();
        let (mut depth, mut from) = (0_usize, range.start);
        for at in range.clone() {
            match self.token(at) {
                Some(Token::LParen) => depth += 1,
                Some(Token::RParen) => depth = depth.saturating_sub(1),
                Some(Token::Comma) if depth == 0 => {
                    parts.push(from..at);
                    from = at + 1;
                }
                _ => {}
            }
        }
        parts.push(from..range.end);
        parts.retain(|part| !part.is_empty());
        parts
    }

    /// The first place in `range` where `words` stand outside each `( )`.
    pub(in crate::schema_step) fn find(
        &self,
        range: Range<usize>,
        words: &[&str],
    ) -> Option<usize> {
        let mut depth = 0_usize;
        for at in range {
            match self.token(at) {
                Some(Token::LParen) => depth += 1,
                Some(Token::RParen) => depth = depth.saturating_sub(1),
                _ if depth == 0 && self.is(at, words) => return Some(at),
                _ => {}
            }
        }
        None
    }

    /// The names in the `( )` that opens at `open`, one for each part.
    pub(in crate::schema_step) fn names(&self, open: usize) -> Vec<String> {
        if self.token(open) != Some(&Token::LParen) {
            return Vec::new();
        }
        let parts = self.list(open + 1..self.close(open));
        parts
            .into_iter()
            .filter_map(|part| self.ident(part.start))
            .collect()
    }

    fn offset(&self, at: Location) -> usize {
        let line = usize::try_from(at.line).unwrap_or(usize::MAX);
        let column = usize::try_from(at.column).unwrap_or(usize::MAX);
        let before = column.saturating_sub(1);
        let start = line
            .checked_sub(1)
            .and_then(|line| self.lines.starts.get(line));
        let Some((start, is_ascii)) = start.copied() else {
            return self.text.len();
        };
        if is_ascii {
            return self.text.len().min(start + before);
        }
        let rest = self.text.get(start..).unwrap_or_default();
        let found = rest.char_indices().nth(before);
        found.map_or(self.text.len(), |(at, _)| start + at)
    }

    /// Where the statement ends in its text.
    pub(in crate::schema_step) fn end(&self) -> usize {
        self.solid
            .last()
            .map_or(0, |last| self.offset(last.span.end))
    }

    /// The tokens of `range` as they are written.
    pub(in crate::schema_step) fn part(
        &self,
        clause: &'static str,
        range: Range<usize>,
    ) -> Option<Text> {
        let first = self.solid.get(range.start)?;
        let last = self.solid.get(range.end.min(self.len()).checked_sub(1)?)?;
        let written = self
            .text
            .get(self.offset(first.span.start)..self.offset(last.span.end))?;
        let line = u32::try_from(first.span.start.line).unwrap_or(u32::MAX);
        Some(Text {
            clause,
            path: self.path.to_owned(),
            line: line.saturating_add(self.above),
            text: written.to_owned(),
        })
    }
}
