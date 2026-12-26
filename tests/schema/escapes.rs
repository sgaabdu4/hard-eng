//! A name behind an escape or a percent code is a use.

use super::super::ws::ready;
use super::uses::{judged, tags};
use super::{Fine, commit, put};
use std::fs;

#[test]
fn a_name_right_after_or_before_an_escape_is_a_use() -> Fine {
    let uses = [
        r#""select id,\n@\nfrom zz""#,
        r#""id\t@\n""#,
        r#""a\r\n@""#,
        r#""\b@\b""#,
        r#""\\n@""#,
        r#""\u002c@""#,
        r#""\x2c@""#,
        r#""\U0000002c@""#,
        r#""\054@""#,
        r#""\2c@""#,
        r#""\cJ@""#,
        "'/zz?select=id%2C@'",
        "'/zz?select=id%252C@'",
        "'/zz?select=id%u002C@'",
        "'%s@'",
        "'%d@'",
        "'%ld@'",
        "'%-10s@'",
        "'%(prefix)s@'",
        "'%[1]s@'",
        "'%1$s@'",
        "'%.2f@'",
        r"@\n",
        "@%2C",
        "@%s",
        r"@\u002c",
    ];
    // With no escape in front, the longer word is another word.
    let others = ["nn@ tn@ u002c@ x2c@", "s@ 2c@ % n@"];
    let columns: Vec<String> = tags()
        .take(uses.len() + others.len())
        .map(|tag| format!("nick{tag}"))
        .collect();
    let mut repo = ready("escapes")?;
    let made: String = columns.iter().map(|it| format!(", {it} text")).collect();
    put(
        &repo,
        "migrations/1.sql",
        &format!("CREATE TABLE zz (id int{made});\n"),
    )?;
    commit(&mut repo)?;
    let next = "migrations/2.sql";
    let drops = |columns: &[String]| -> String {
        let each = columns.iter();
        each.map(|it| format!("ALTER TABLE zz DROP COLUMN {it};\n"))
            .collect()
    };

    let (named, unnamed) = columns.split_at(uses.len().min(columns.len()));
    put(&repo, next, &drops(named))?;
    let mut blocked = Vec::new();
    let mut files = Vec::new();
    for (at, (text, column)) in uses.iter().zip(named).enumerate() {
        let path = format!("app/{column}.ts");
        put(&repo, &path, &text.replace('@', column))?;
        let place = format!("{next}:{} schema-removes-data", at + 1);
        blocked.push((place, format!("{path}:1 (1 place)")));
        files.push(path);
    }
    judged(&repo, &blocked, &[])?;

    for path in files {
        fs::remove_file(repo.root.join(path))?;
    }
    put(&repo, next, &drops(unnamed))?;
    let mut passed = Vec::new();
    for (text, column) in others.iter().zip(unnamed) {
        put(
            &repo,
            &format!("app/{column}.ts"),
            &text.replace('@', column),
        )?;
        passed.push(format!("the column zz.{column} "));
    }
    let passed: Vec<&str> = passed.iter().map(String::as_str).collect();
    judged(&repo, &[], &passed)
}
