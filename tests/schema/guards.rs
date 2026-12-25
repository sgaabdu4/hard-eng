//! What keeps the use search right in places that no other case reaches.

use super::super::ws::ready;
use super::uses::{blocked, let_through};
use super::{Fine, commit, put};

#[test]
fn old_migrations_of_a_folder_that_a_d1_binding_names_are_no_use() -> Fine {
    let mut repo = ready("guards-d1")?;
    put(
        &repo,
        "wrangler.toml",
        "[[d1_databases]]\nbinding = \"DB\"\nmigrations_dir = \"sql\"\n",
    )?;
    put(
        &repo,
        "sql/1.sql",
        "CREATE TABLE zz (id int, zz_nick text);\n",
    )?;
    commit(&mut repo)?;
    put(&repo, "sql/2.sql", "ALTER TABLE zz DROP COLUMN zz_nick;\n")?;
    let_through(&repo, "the column zz.zz_nick")?;
    Ok(())
}

#[test]
fn a_drizzle_folder_with_no_journal_is_code() -> Fine {
    let mut repo = ready("guards-drizzle")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE zz (id int, zz_nick text);\n",
    )?;
    put(&repo, "drizzle/0000.sql", "SELECT zz_nick FROM zz;\n")?;
    commit(&mut repo)?;
    put(
        &repo,
        "migrations/2.sql",
        "ALTER TABLE zz DROP COLUMN zz_nick;\n",
    )?;
    blocked(
        &repo,
        "migrations/2.sql:1 schema-removes-data",
        &["drizzle/0000.sql:1"],
    )?;
    Ok(())
}

#[test]
fn a_table_that_an_unread_statement_names_gives_no_name_that_stays() -> Fine {
    let mut repo = ready("guards-unread")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE zz (nick text);\nCREATE TABLE yy (nick_name text);\nALTER TABLE yy FROB;\n",
    )?;
    put(&repo, "app/users.py", "row.nickName\n")?;
    commit(&mut repo)?;
    put(
        &repo,
        "migrations/2.sql",
        "ALTER TABLE zz DROP COLUMN nick;\n",
    )?;
    blocked(
        &repo,
        "migrations/2.sql:1 schema-removes-data",
        &["app/users.py:1"],
    )?;
    Ok(())
}
