//! The addresses that a Dart file imports, exports or takes in as a part.

/// The address of adjacent literals, which Dart joins.
pub(super) fn joined(text: &str) -> Option<String> {
    let mut lexer = Lexer { rest: text };
    let address = lexer.address()?;
    lexer.space()?;
    lexer.rest.is_empty().then_some(address)
}

/// The addresses, read from the top of a file up to its first declaration. None when the text is not understood.
pub(crate) fn head(source: &str) -> Option<Vec<String>> {
    Some(directives(source)?.into_iter().flatten().collect())
}

/// The addresses of the directives that have no other one for another platform.
pub(crate) fn always(source: &str) -> Option<Vec<String>> {
    let all = directives(source)?.into_iter();
    Some(all.filter(|one| one.len() == 1).flatten().collect())
}

/// The platforms that a `@TestOn` above the first directive or declaration names.
pub(crate) fn test_on(source: &str) -> Option<String> {
    let mut lexer = Lexer {
        rest: source.strip_prefix('\u{feff}').unwrap_or(source),
    };
    loop {
        lexer.space()?;
        if !lexer.skip("@") {
            return None;
        }
        let before = lexer.rest;
        if lexer.word() == "TestOn" && lexer.skip("(") {
            return lexer.address();
        }
        lexer.rest = before;
        lexer.metadata()?;
    }
}

/// The addresses of each directive, the first one before those after `if (…)`.
fn directives(source: &str) -> Option<Vec<Vec<String>>> {
    let mut lexer = Lexer {
        rest: source.strip_prefix('\u{feff}').unwrap_or(source),
    };
    if lexer.rest.starts_with("#!") {
        lexer.line();
    }
    let mut found = Vec::new();
    loop {
        lexer.space()?;
        if lexer.skip("@") {
            lexer.metadata()?;
            continue;
        }
        match lexer.word() {
            "library" => lexer.until_end()?,
            "import" | "export" => {
                let mut addresses = vec![lexer.address()?];
                lexer.conditions(&mut addresses)?;
                found.push(addresses);
                lexer.until_end()?;
            }
            "part" => {
                lexer.space()?;
                if !lexer.rest.starts_with("of") {
                    found.push(vec![lexer.address()?]);
                } else {
                    lexer.word();
                    lexer.space()?;
                    if lexer.rest.starts_with(['\'', '"', 'r']) && lexer.is_literal() {
                        found.push(vec![lexer.address()?]);
                    }
                }
                lexer.until_end()?;
            }
            _ => break,
        }
    }
    (!lexer.rest.lines().any(names_a_file)).then_some(found)
}

/// Dart also reads a misplaced directive, so one below the first declaration is left to the full reader.
fn names_a_file(line: &str) -> bool {
    let line = line.trim_start();
    ["import", "export", "part"].iter().any(|word| {
        line.strip_prefix(word)
            .is_some_and(|rest| rest.trim_start().starts_with(['\'', '"']))
    })
}

struct Lexer<'a> {
    rest: &'a str,
}

impl<'a> Lexer<'a> {
    fn skip(&mut self, text: &str) -> bool {
        let rest = self.rest.strip_prefix(text);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    fn line(&mut self) {
        self.rest = self.rest.split_once('\n').map_or("", |(_, rest)| rest);
    }

    /// Goes past white space and comments, which nest.
    fn space(&mut self) -> Option<()> {
        loop {
            self.rest = self.rest.trim_start();
            if self.rest.starts_with("//") {
                self.line();
            } else if self.skip("/*") {
                let mut depth = 1;
                while depth > 0 {
                    self.rest = self.rest.get(self.rest.find(['/', '*'])?..)?;
                    if self.skip("/*") {
                        depth += 1;
                    } else if self.skip("*/") {
                        depth -= 1;
                    } else {
                        self.rest = self.rest.get(1..)?;
                    }
                }
            } else {
                return Some(());
            }
        }
    }

    fn word(&mut self) -> &'a str {
        let is_end = |c: char| !c.is_alphanumeric() && c != '_' && c != '$';
        let end = self.rest.find(is_end).unwrap_or(self.rest.len());
        let word = self.rest.get(..end).unwrap_or_default();
        self.skip(word);
        word
    }

    fn is_literal(&self) -> bool {
        let text = self.rest.strip_prefix('r').unwrap_or(self.rest);
        text.starts_with(['\'', '"'])
    }

    /// Goes past one literal and gives its text, or None when the text has a part that only Dart can work out.
    fn literal(&mut self) -> Option<Option<&'a str>> {
        let is_raw = self.skip("r");
        let quote = ["'''", "\"\"\"", "'", "\""]
            .into_iter()
            .find(|quote| self.skip(quote))?;
        let start = self.rest;
        let mut is_plain = quote.len() == 1;
        loop {
            let before = self.rest;
            if self.skip(quote) {
                let text = start.get(..start.len() - before.len())?;
                return Some(is_plain.then_some(text));
            }
            let next = self.rest.chars().next()?;
            if next == '\n' && quote.len() == 1 {
                return None;
            }
            self.rest = self.rest.get(next.len_utf8()..)?;
            if is_raw {
                continue;
            }
            is_plain &= !matches!(next, '\\' | '$');
            if next == '\\' {
                let escaped = self.rest.chars().next()?;
                self.rest = self.rest.get(escaped.len_utf8()..)?;
            } else if next == '$' && self.skip("{") {
                self.balanced('}')?;
            }
        }
    }

    fn address(&mut self) -> Option<String> {
        self.space()?;
        let mut address = self.literal()??.to_owned();
        loop {
            self.space()?;
            if !self.is_literal() {
                return Some(address);
            }
            address.push_str(self.literal()??);
        }
    }

    /// Goes past the closing bracket of a group that is open.
    fn balanced(&mut self, close: char) -> Option<()> {
        loop {
            self.space()?;
            if self.is_literal() {
                self.literal()?;
                continue;
            }
            if !self.word().is_empty() {
                continue;
            }
            let next = self.rest.chars().next()?;
            self.rest = self.rest.get(next.len_utf8()..)?;
            match next {
                '(' => self.balanced(')')?,
                '[' => self.balanced(']')?,
                '{' => self.balanced('}')?,
                _ if next == close => return Some(()),
                ')' | ']' | '}' => return None,
                _ => {}
            }
        }
    }

    fn metadata(&mut self) -> Option<()> {
        self.word();
        while self.skip(".") {
            self.word();
        }
        if self.rest.starts_with('<') {
            return None;
        }
        if self.skip("(") {
            self.balanced(')')?;
        }
        Some(())
    }

    /// The addresses after `if (…)`, one of which can stand in for the first.
    fn conditions(&mut self, found: &mut Vec<String>) -> Option<()> {
        loop {
            self.space()?;
            let before = self.rest;
            if self.word() != "if" {
                self.rest = before;
                return Some(());
            }
            self.space()?;
            if !self.skip("(") {
                return None;
            }
            self.balanced(')')?;
            found.push(self.address()?);
        }
    }

    /// Goes past the names that end a directive.
    fn until_end(&mut self) -> Option<()> {
        loop {
            self.space()?;
            if self.skip(";") {
                return Some(());
            }
            if self.word().is_empty() && !self.skip(",") && !self.skip(".") {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::head;

    fn read(source: &str) -> Option<Vec<String>> {
        head(source)
    }

    fn some(uris: &[&str]) -> Option<Vec<String>> {
        Some(uris.iter().map(|&uri| uri.to_owned()).collect())
    }

    #[test]
    fn the_top_of_a_dart_file_gives_each_address_that_dart_reads() {
        for (source, want) in [
            ("", &[][..]),
            ("int a = 1;", &[]),
            ("#!/usr/bin/env dart\nimport 'a.dart';", &["a.dart"]),
            (
                "import 'package:a' '/b.dart' as c show D;",
                &["package:a/b.dart"],
            ),
            (
                "import\n  'package:a/' // one\n  \"b.dart\";",
                &["package:a/b.dart"],
            ),
            (
                "import 'a.dart'\n  if (dart.library.io) 'b.dart'\n  if (dart.library.js == \"x\") 'c' 'd.dart' deferred as e hide F, G;",
                &["a.dart", "b.dart", "cd.dart"],
            ),
            ("import r'a.dart';", &["a.dart"]),
            (
                "/* a /* import 'no.dart'; */ */\n/// Text.\n@Tag('a;${b('}')}', [1])\n@a.b.c\nlibrary a.b;\nexport 'a.dart';\npart 'b.dart';",
                &["a.dart", "b.dart"],
            ),
            ("part of 'a.dart';\nclass A {}", &["a.dart"]),
            ("part of a.b;", &[]),
            ("@A()\nclass B { final a = ''' text '''; }", &[]),
            ("importer() {}", &[]),
        ] {
            assert_eq!(read(source), some(want), "{source}");
        }
    }

    #[test]
    fn a_text_that_is_not_understood_or_a_misplaced_import_is_left_to_the_full_reader() {
        for source in [
            "import 'a$b.dart';",
            "import 'a\\x.dart';",
            "import 'a.dart'",
            "import a;",
            "import 'a.dart' if dart 'b.dart';",
            "/* open",
            "@A<B>()\nimport 'a.dart';",
            "@A(')\nimport 'a.dart';",
            "int a = 1;\nimport 'a.dart';",
            "int a = 1;\n  export  \"a.dart\";",
        ] {
            assert_eq!(read(source), None, "{source}");
        }
    }
}
