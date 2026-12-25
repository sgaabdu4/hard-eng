//! A name behind an escape or a percent code is a use.

use super::super::ws::ready;
use super::uses::{blocked, let_through};
use super::{Fine, commit, put};

const APP: &str = "app/users.ts";

#[test]
fn a_name_right_after_or_before_an_escape_is_a_use() -> Fine {
    let mut repo = ready("escapes")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE zz (id int, nick text);\n",
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        "migrations/2.sql",
        "ALTER TABLE zz DROP COLUMN nick;\n",
    )?;
    let place = "migrations/2.sql:1 schema-removes-data";

    for text in [
        r#""select id,\nnick\nfrom zz""#,
        r#""id\tnick\n""#,
        r#""a\r\nnick""#,
        r#""\bnick\b""#,
        r#""\\nnick""#,
        r#""\u002cnick""#,
        r#""\x2cnick""#,
        r#""\U0000002cnick""#,
        r#""\054nick""#,
        r#""\2cnick""#,
        r#""\cJnick""#,
        "'/zz?select=id%2Cnick'",
        "'/zz?select=id%252Cnick'",
        "'/zz?select=id%u002Cnick'",
        "'%snick'",
        "'%dnick'",
        "'%ldnick'",
        "'%-10snick'",
        "'%(prefix)snick'",
        "'%[1]snick'",
        "'%1$snick'",
        "'%.2fnick'",
        r"nick\n",
        "nick%2C",
        "nick%s",
        r"nick\u002c",
    ] {
        put(&repo, APP, text)?;
        blocked(&repo, place, &["app/users.ts:1", "(1 place)"])?;
    }
    // With no escape in front, the longer word is another word.
    for text in ["nnick tnick u002cnick x2cnick", "snick 2cnick % nnick"] {
        put(&repo, APP, text)?;
        let_through(&repo, "the column zz.nick")?;
    }
    Ok(())
}
