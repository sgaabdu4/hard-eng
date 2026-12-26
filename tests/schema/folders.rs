//! Which folders hold migrations, in which order they run, and which change of them counts.

use super::super::ws::{self, git, ready};
use super::{Fine, assert_found, check, commit, put, used};
use std::fs;

const DROP: &str = "DROP TABLE legacy;\n";

#[test]
fn rollback_files_run_after_the_others_and_in_falling_order() -> Fine {
    let mut repo = ready("schema-rollback")?;
    put(
        &repo,
        "migrations/0.up.sql",
        "CREATE TABLE users (name text NOT NULL);\n",
    )?;
    commit(&mut repo)?;
    let files = [
        ("1.up.sql", "CREATE TABLE a (i int PRIMARY KEY);"),
        ("1.down.sql", "DROP TABLE a;"),
        (
            "2.up.sql",
            "ALTER TABLE a ADD c int; ALTER TABLE users ALTER name DROP NOT NULL;",
        ),
        (
            "2.down.sql",
            "ALTER TABLE a DROP COLUMN c; ALTER TABLE users ALTER name SET NOT NULL;",
        ),
    ];
    for (name, body) in files {
        put(&repo, &format!("migrations/{name}"), body)?;
    }
    assert_found(&repo, &[])?;

    // A column that no migration made keeps what is known of it under its new name.
    put(
        &repo,
        "migrations/3.up.sql",
        "ALTER TABLE a ADD d int; ALTER TABLE carts ALTER total DROP NOT NULL; ALTER TABLE carts RENAME total TO amount;",
    )?;
    put(
        &repo,
        "migrations/3.down.sql",
        "ALTER TABLE a DROP COLUMN d; ALTER TABLE carts ALTER amount SET NOT NULL;",
    )?;
    let renamed = "migrations/3.up.sql:1 schema-breaks-old-code";
    assert_found(&repo, &[renamed])?;
    fs::remove_file(repo.root.join("migrations/3.up.sql"))?;
    fs::remove_file(repo.root.join("migrations/3.down.sql"))?;

    let bad = "ALTER TABLE users DROP COLUMN name;";
    put(&repo, "migrations/2.down.sql", bad)?;
    assert_found(&repo, &["migrations/2.down.sql:1 schema-removes-data"])?;
    Ok(())
}

#[test]
fn a_folder_that_a_wrangler_binding_names_holds_migrations() -> Fine {
    let mut repo = ready("schema-wrangler")?;
    let binding = "[[d1_databases]]\nbinding = \"DB\"\nmigrations_dir = \"db/d1\"\n";
    put(&repo, "api/wrangler.toml", binding)?;
    commit(&mut repo)?;

    put(&repo, "api/db/other/0001.sql", DROP)?;
    put(&repo, "db/d1/0001.sql", DROP)?;
    assert_found(&repo, &[])?;

    put(&repo, "api/db/d1/0001.sql", DROP)?;
    assert_found(&repo, &["api/db/d1/0001.sql:1 schema-removes-data"])?;
    commit(&mut repo)?;

    put(&repo, "api/db/d1/0001.sql", "SELECT 1;\n")?;
    assert_found(&repo, &["api/db/d1/0001.sql:1 migration-changed"])?;

    let records = hard_eng::git::path_text(&repo.records)?;
    ws::hard_eng(&repo.root, &["whole", "--records", records])?;
    let run = ws::single_entry(&repo.records.join("whole"))?.ok_or("no records of whole")?;
    let report = fs::read_to_string(run.join("whole.json"))?;
    let read_by_no_rule = report
        .split("\"files_read_only_by_the_secret_scan\"")
        .nth(1)
        .unwrap_or("");
    let read_by_no_rule = read_by_no_rule.split(']').next().unwrap_or("");
    assert!(read_by_no_rule.contains("\"db/d1/0001.sql\""), "{report}");
    assert!(!read_by_no_rule.contains("api/db/d1/0001.sql"), "{report}");
    Ok(())
}

#[test]
fn a_change_that_only_deletes_a_migration_is_judged() -> Fine {
    let mut repo = ready("schema-deleted")?;
    put(&repo, "migrations/1.sql", "SELECT 1;\n")?;
    put(&repo, "db/schema.sql", "SELECT 1;\n")?;
    commit(&mut repo)?;

    fs::remove_file(repo.root.join("db/schema.sql"))?;
    let ran = check(&repo)?;
    assert_eq!(ran.findings(), [""; 0], "{}", ran.said);

    git(&repo.root, &["checkout", "-q", "--", "db/schema.sql"])?;
    fs::remove_file(repo.root.join("migrations/1.sql"))?;
    assert_found(&repo, &["migrations/1.sql:1 migration-changed"])?;
    Ok(())
}

#[test]
fn flyway_migrations_are_read_in_the_order_of_their_versions() -> Fine {
    let mut repo = ready("schema-flyway")?;
    let folder = "src/main/resources/db/migration";
    put(
        &repo,
        &format!("{folder}/V2__notes.sql"),
        "CREATE TABLE notes (body varchar(10), at int);\n",
    )?;
    put(
        &repo,
        &format!("{folder}/V10__longer.sql"),
        "ALTER TABLE notes ALTER body TYPE varchar(20);\n",
    )?;
    commit(&mut repo)?;

    put(&repo, &format!("{folder}/notes.sql"), DROP)?;
    let next = format!("{folder}/V11__next.sql");
    put(
        &repo,
        &next,
        "ALTER TABLE notes ALTER body TYPE varchar(30);\n",
    )?;
    assert_found(&repo, &[])?;

    put(
        &repo,
        &next,
        "ALTER TABLE notes ALTER body TYPE varchar(15);\n",
    )?;
    assert_found(&repo, &[&format!("{next}:1 schema-changes-type")])?;
    put(&repo, &next, "ALTER TABLE notes DROP COLUMN at;\n")?;
    assert_found(&repo, &[&format!("{next}:1 schema-removes-data")])?;
    Ok(())
}

#[test]
fn a_migrations_folder_that_moves_whole_with_the_same_text_is_no_change() -> Fine {
    let mut repo = ready("schema-folder-moved")?;
    let one = "CREATE TABLE users (id int, name varchar(10));\n";
    put(&repo, "migrations/1_a/migration.sql", one)?;
    put(&repo, "migrations/2_b/migration.sql", DROP)?;
    commit(&mut repo)?;

    fs::create_dir_all(repo.root.join("api"))?;
    git(&repo.root, &["mv", "migrations", "api/migrations"])?;
    let next = "api/migrations/3_c/migration.sql";
    put(&repo, next, "ALTER TABLE users ALTER name TYPE text;\n")?;
    assert_found(&repo, &[])?;

    let edited = "api/migrations/2_b/migration.sql";
    put(&repo, edited, "SELECT 1;\n")?;
    let ran = check(&repo)?;
    let gone = [
        "migrations/1_a/migration.sql:1 migration-changed",
        "migrations/2_b/migration.sql:1 migration-changed",
    ];
    for place in gone {
        assert!(ran.findings().contains(&place), "{}", ran.said);
    }
    Ok(())
}

#[test]
fn the_provider_of_the_lock_file_picks_the_grammar() -> Fine {
    let repo = ready("schema-provider")?;
    let lock = "prisma/migrations/migration_lock.toml";
    let next = "prisma/migrations/1_a/migration.sql";
    put(&repo, next, "DROP SCHEMA shop;\n")?;
    put(&repo, lock, "provider = \"postgresql\"\n")?;
    assert_found(&repo, &[])?;

    put(&repo, lock, "provider = \"mysql\"\n")?;
    assert_found(&repo, &[&format!("{next}:1 schema-removes-data")])?;
    Ok(())
}

#[test]
fn a_sql_server_folder_is_named_and_not_judged() -> Fine {
    let mut repo = ready("schema-sqlserver")?;
    used(&repo, "legacy")?;
    let lock = "prisma/migrations/migration_lock.toml";
    put(&repo, lock, "provider = \"sqlserver\"\n")?;
    commit(&mut repo)?;

    let next = "prisma/migrations/1_a/migration.sql";
    let altered =
        "ALTER TABLE [dbo].[User] ALTER COLUMN [email] NVARCHAR(10) NULL;\nDROP TABLE legacy;\n";
    put(&repo, next, altered)?;
    let ran = assert_found(&repo, &[])?;
    assert!(
        ran.notes()
            .iter()
            .any(|note| note.contains(next) && note.contains("SQL Server")),
        "{}",
        ran.said
    );

    put(&repo, lock, "provider = \"postgresql\"\n")?;
    put(&repo, next, DROP)?;
    assert_found(&repo, &[&format!("{next}:1 schema-removes-data")])?;

    fs::remove_file(repo.root.join(lock))?;
    put(&repo, next, "DROP TABLE [dbo].[User];\n")?;
    let ran = assert_found(&repo, &[])?;
    assert!(ran.said.contains("SQL Server"), "{}", ran.said);
    Ok(())
}

#[test]
fn a_migration_that_an_agent_skill_ships_is_no_migration_of_the_project() -> Fine {
    let mut repo = ready("schema-skill")?;
    put(&repo, "app/uses.txt", "zz_nick\n")?;
    commit(&mut repo)?;
    let drop = "ALTER TABLE zz DROP COLUMN zz_nick;\n";
    put(&repo, ".claude/skills/demo/migrations/1.sql", drop)?;
    assert_found(&repo, &[])?;
    put(&repo, "migrations/1.sql", drop)?;
    assert_found(&repo, &["migrations/1.sql:1 schema-removes-data"])?;
    Ok(())
}
