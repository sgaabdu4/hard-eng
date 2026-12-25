//! Which SQL files run on one database, and what the project says about that database.

use super::files::joined;
use super::is_in;
use crate::plain::{self, Object};
use serde_json::Value;
use sqlparser::tokenizer::Token;
use std::collections::BTreeSet;

const ROOTS: [&str; 4] = ["supabase", "migrations", "migration", "drizzle"];
const TESTS: [&str; 7] = [
    "test",
    "tests",
    "__tests__",
    "fixtures",
    "__fixtures__",
    "testdata",
    "spec",
];
const CONFIGS: [&str; 3] = ["config.toml", "config.json", "config.jsonc"];
const DRIZZLE: [&str; 6] = ["ts", "js", "mjs", "cjs", "mts", "cts"];

/// The folder whose files run on one database.
pub(super) fn scope(path: &str) -> &str {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let marked = format!("/{folder}/");
    let at = |root: &&str| {
        let start = marked.find(&format!("/{root}/"))?;
        folder.get(..start + root.len())
    };
    ROOTS.iter().find_map(at).unwrap_or(folder)
}

/// SQL that a test runs is no part of the database.
pub(super) fn is_test(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    folder.split('/').any(|part| TESTS.contains(&part))
        || [".test", "_test", ".spec"]
            .iter()
            .any(|end| stem.ends_with(end))
}

/// `supabase/config.toml` and its other forms, which name the schemas that strangers can reach.
pub(crate) fn is_supabase_config(path: &str) -> bool {
    let Some((folder, name)) = path.rsplit_once('/') else {
        return false;
    };
    CONFIGS.contains(&name) && folder.rsplit('/').next() == Some("supabase")
}

/// The schemas that the config file opens to the web, or why it cannot be read.
pub(super) fn exposed(path: &str, text: &str) -> Result<BTreeSet<String>, String> {
    let settings: Object = if path.ends_with(".toml") {
        let table: toml::Table =
            toml::from_str(text).map_err(|error| error.message().to_owned())?;
        match serde_json::to_value(table).map_err(|error| error.to_string())? {
            Value::Object(object) => object,
            _ => Object::new(),
        }
    } else {
        plain::object(text)?
    };
    let of_api = settings.get("api").and_then(|api| api.get("schemas"));
    let named = of_api.or_else(|| settings.get("schemas"));
    let named = named.and_then(Value::as_array).into_iter().flatten();
    let named = named
        .filter_map(Value::as_str)
        .map(|one| one.trim().to_owned());
    Ok(named
        .filter(|one| !one.is_empty())
        .chain(["public".to_owned()])
        .collect())
}

/// The files that can say which database the files of `scope` run on, the nearest first.
pub(super) fn settings_of(scope: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut folder = scope;
    loop {
        let at = |name: &str| joined(folder, name);
        found.extend([at("schema.prisma"), at("prisma/schema.prisma")]);
        found.extend(
            DRIZZLE
                .iter()
                .map(|end| at(&format!("drizzle.config.{end}"))),
        );
        if folder.is_empty() {
            return found;
        }
        folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
    }
}

/// The text without the comments of a script, where a `//` in an address stays.
fn uncommented(text: &str) -> String {
    let mut found = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("/*") {
        found.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, behind)| behind);
    }
    found.push_str(rest);
    let lines = found.lines().map(|line| {
        let mut starts = line.match_indices("//").map(|(at, _)| at);
        let is_comment = |at: &usize| !line.get(..*at).unwrap_or_default().ends_with(':');
        starts
            .find(is_comment)
            .and_then(|at| line.get(..at))
            .unwrap_or(line)
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The strings of a piece of code.
fn quoted(code: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find(['"', '\'', '`']) {
        let mark = rest.get(at..=at).unwrap_or_default();
        let after = rest.get(at + 1..).unwrap_or_default();
        let Some((text, behind)) = after.split_once(mark) else {
            break;
        };
        found.push(text);
        rest = behind;
    }
    found
}

/// The code behind `key:`, up to the comma or the bracket that ends it.
fn value<'a>(code: &'a str, key: &str) -> Option<&'a str> {
    let mut places = code.match_indices(key).filter_map(|(at, _)| {
        let is_start = !code
            .get(..at)?
            .ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$');
        let after = code.get(at + key.len()..)?;
        let after = after.trim_start_matches(['"', '\'']).trim_start();
        let after = after.strip_prefix(':')?;
        is_start.then_some(after)
    });
    let after = places.next()?;
    let mut depth = 0_usize;
    let end = after.find(|c: char| {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return true,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        c == ',' && depth == 0
    });
    after.get(..end.unwrap_or(after.len())).map(str::trim)
}

/// The value of a constant of the file.
fn constant<'a>(code: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = code.split(['\n', ';']);
    lines.find_map(|line| {
        let words = line.trim().trim_start_matches("export ");
        let declared = ["const ", "let ", "var "]
            .iter()
            .find_map(|word| words.strip_prefix(word))?;
        let (left, right) = declared.split_once('=')?;
        let left = left.split(':').next()?.trim();
        (left == name).then(|| right.trim())
    })
}

/// Whether the config file of drizzle at `path` writes to `scope`.
fn writes_to(path: &str, code: &str, scope: &str) -> bool {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let out = value(code, "out").map(|out| constant(code, out).unwrap_or(out));
    let parts = out.map(quoted).unwrap_or_default();
    let Some(out) = out.filter(|_| !parts.is_empty()) else {
        let usual = joined(folder, "drizzle");
        return scope == usual || is_in(scope, &usual);
    };
    let named = parts.join("/");
    let is_same = |to: &str| scope == to || is_in(scope, to) || is_in(to, scope);
    out.contains("process.cwd") && is_same(&joined("", &named)) || is_same(&joined(folder, &named))
}

/// What a settings file says: `true` for `SQLite`, `false` for another database.
pub(super) fn is_sqlite(path: &str, text: &str, scope: &str) -> Option<bool> {
    let code = uncommented(text);
    if path.ends_with(".prisma") {
        let mut parts = code.split("datasource ").skip(1);
        return parts.find_map(|part| {
            let after = part.split_once("provider")?.1.trim_start();
            let said = quoted(after.strip_prefix('=')?);
            said.first().map(|said| *said == "sqlite")
        });
    }
    if !writes_to(path, &code, scope) {
        return None;
    }
    let said = |key| value(&code, key).and_then(|said| quoted(said).first().copied());
    let is_light = |said: &str| {
        [
            "sqlite",
            "turso",
            "better-sqlite",
            "libsql",
            "d1-http",
            "expo",
        ]
        .contains(&said)
    };
    let both = [said("dialect"), said("driver")];
    let named: Vec<&str> = both.into_iter().flatten().collect();
    (!named.is_empty()).then(|| named.into_iter().any(is_light))
}

/// What the SQL files say about their database, from the surest sign to the weakest.
#[derive(Default)]
pub(super) struct Signs {
    /// Words that only `PostgreSQL` knows, such as `create policy`.
    pub(super) is_postgres: bool,
    /// Words that only `SQLite` knows, such as `pragma foreign_keys`.
    pub(super) is_sqlite: bool,
    /// A column with a type of `PostgreSQL`. `SQLite` takes each word for a type.
    pub(super) has_postgres_type: bool,
}

impl Signs {
    /// Reads the tokens of one file, without its blanks.
    pub(super) fn read(&mut self, tokens: &[&Token]) {
        const OF_POSTGRES: [&[&str]; 3] = [
            &["CREATE", "POLICY"],
            &["ROW", "LEVEL", "SECURITY"],
            &["CREATE", "SCHEMA"],
        ];
        const TYPES: [&str; 6] = [
            "SERIAL",
            "BIGSERIAL",
            "SMALLSERIAL",
            "TIMESTAMPTZ",
            "JSONB",
            "JSON",
        ];
        let word = |at: usize| match tokens.get(at) {
            Some(Token::Word(word)) if word.quote_style.is_none() => word.value.to_uppercase(),
            _ => String::new(),
        };
        for (at, token) in tokens.iter().enumerate() {
            let Token::Word(this) = token else { continue };
            let is = |words: &[&str]| (at..).zip(words).all(|(at, one)| word(at) == *one);
            let is_catalog = this.value.eq_ignore_ascii_case("pg_catalog")
                && tokens.get(at + 1) == Some(&&Token::Period);
            self.is_postgres |= is_catalog || OF_POSTGRES.iter().any(|words| is(words));
            let is_pragma = is(&["PRAGMA"]) && matches!(tokens.get(at + 1), Some(Token::Word(_)));
            self.is_sqlite |= is_pragma || is(&["AUTOINCREMENT"]) || is(&["WITHOUT", "ROWID"]);
            // A type stands behind the name of its column, and a column behind a bracket or a comma.
            let before = at.checked_sub(1).and_then(|at| tokens.get(at));
            self.has_postgres_type |=
                matches!(before, Some(Token::Word(_))) && TYPES.contains(&word(at).as_str());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{exposed, is_sqlite, is_supabase_config, is_test, scope};

    #[test]
    fn the_files_of_one_database_share_a_scope() {
        for (path, wanted) in [
            ("supabase/migrations/1.sql", "supabase"),
            ("apps/api/supabase/schemas/a.sql", "apps/api/supabase"),
            ("prisma/migrations/1_a/migration.sql", "prisma/migrations"),
            ("db/schema.sql", "db"),
            ("a.sql", ""),
        ] {
            assert_eq!(scope(path), wanted, "{path}");
        }
        assert!(is_test("supabase/tests/a.sql") && is_test("db/a_test.sql"));
        assert!(!is_test("supabase/migrations/1_latest.sql"));
    }

    #[test]
    fn a_config_file_names_the_open_schemas_and_a_broken_one_says_why() {
        assert!(is_supabase_config("a/supabase/config.jsonc"));
        assert!(!is_supabase_config("a/config.toml"));
        let shown = |path, text| exposed(path, text).map(|all| all.into_iter().collect::<Vec<_>>());
        let toml = "[api]\nschemas = [\"api\"]\n";
        assert_eq!(
            shown("c.toml", toml),
            Ok(vec!["api".into(), "public".into()])
        );
        let json = "{ // one\n \"api\": { \"schemas\": [\"api\",], }, }";
        assert_eq!(
            shown("c.jsonc", json),
            Ok(vec!["api".into(), "public".into()])
        );
        assert!(shown("c.jsonc", "{ \"api\": [ }").is_err());
        assert!(shown("c.toml", "[api").is_err());
    }

    #[test]
    fn the_settings_of_a_tool_tell_its_database_only_for_its_own_folder() {
        let light = "// dialect: \"mysql\"\nconst OUT = \"./sql\";\nexport default { dialect: \"sqlite\", out: OUT };";
        assert_eq!(
            is_sqlite("app/drizzle.config.ts", light, "app/sql"),
            Some(true)
        );
        assert_eq!(
            is_sqlite("app/drizzle.config.ts", light, "app/server/migrations"),
            None
        );
        let rooted = "export default { dialect: 'sqlite', out: resolve(process.cwd(), \"app/db/migrations\") }";
        assert_eq!(
            is_sqlite("app/drizzle.config.ts", rooted, "app/db/migrations"),
            Some(true)
        );
        let other = "export default { dialect: 'postgresql', out: './drizzle' }";
        assert_eq!(
            is_sqlite("drizzle.config.ts", other, "drizzle"),
            Some(false)
        );
        let usual = "export default { dialect: 'turso', out: dir() }";
        assert_eq!(is_sqlite("drizzle.config.ts", usual, "drizzle"), Some(true));
        assert_eq!(
            is_sqlite("drizzle.config.ts", usual, "server/drizzle"),
            None
        );
        let prisma = "generator client {\n provider = \"x\"\n}\ndatasource db {\n  provider = \"sqlite\"\n}\n";
        assert_eq!(
            is_sqlite("schema.prisma", prisma, "db/migrations"),
            Some(true)
        );
    }
}
