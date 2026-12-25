//! Cases that the second review found beside the two large ones.

use super::super::ws::ready;
use super::uses::{blocked, let_through, shop_of};
use super::{Fine, assert_found, commit, put};
use std::fs;

const APP: &str = "app/users.py";

#[test]
fn two_rebuilds_of_one_table_in_one_file_may_share_the_temporary_name() -> Fine {
    let mut repo = ready("repairs-rebuild")?;
    let journal = "{\"version\":\"7\",\"dialect\":\"sqlite\",\"entries\":[]}\n";
    put(&repo, "api/drizzle/meta/_journal.json", journal)?;
    put(
        &repo,
        "api/drizzle/0000.sql",
        "CREATE TABLE `users` (`id` integer PRIMARY KEY, `nick` text);\n",
    )?;
    commit(&mut repo)?;
    let rebuild = "CREATE TABLE `n` (`id` integer PRIMARY KEY, `nick` text);
INSERT INTO `n` (`id`, `nick`) SELECT `id`, `nick` FROM `users`;
DROP TABLE `users`;
ALTER TABLE `n` RENAME TO `users`;
";
    let next = "api/drizzle/0001.sql";
    put(&repo, next, &format!("{rebuild}{rebuild}"))?;
    assert_found(&repo, &[])?;

    let loses = rebuild.replace("(`id`, `nick`) SELECT `id`, `nick`", "(`id`) SELECT `id`");
    put(&repo, next, &format!("{rebuild}{loses}"))?;
    let place = format!("{next}:7 schema-removes-data");
    blocked(&repo, &place, &["does not copy the column nick"])?;
    Ok(())
}

#[test]
fn a_table_that_a_relation_still_points_at_may_not_go() -> Fine {
    for related in ["relatedTable", "relatedCollection"] {
        let relation = format!(
            "{{\"key\":\"zz_writer\",\"type\":\"relationship\",\"{related}\":\"zz_people\"}}"
        );
        let config = format!(
            "{{\"tables\":[
{{\"$id\":\"zz_people\",\"databaseId\":\"main\",\"columns\":[]}},
{{\"$id\":\"posts\",\"databaseId\":\"main\",\"columns\":[{relation}]}}
]}}"
        );
        let repo = shop_of(&format!("repairs-{related}"), &config, &[])?;
        let people = "{\"$id\":\"zz_people\",\"databaseId\":\"main\",\"columns\":[]},\n";
        let without = config.replace(people, "");
        put(&repo, "appwrite.config.json", &without)?;
        blocked(
            &repo,
            "appwrite.config.json:1 schema-removes-data",
            &[
                "the relation main.posts.zz_writer",
                "take the relation out in a change of its own first",
            ],
        )?;
        put(
            &repo,
            "appwrite.config.json",
            &without.replace(&relation, ""),
        )?;
        assert_found(&repo, &[])?;
    }
    Ok(())
}

const PG_DUMP: &str = "--\n-- PostgreSQL database dump\n--\n\n\\restrict abc\n\nSET client_encoding = 'UTF8';\n\nCREATE TABLE public.zz (\n    zz_nick text\n);\nALTER TABLE ONLY public.zz ADD CONSTRAINT zz_pkey PRIMARY KEY (zz_nick);\n";
const MY_DUMP: &str = "-- MySQL dump 10.13  Distrib 8.4.0\n--\nDROP TABLE IF EXISTS `zz`;\nCREATE TABLE `zz` (\n  `zz_nick` text\n);\n";
const LITE_DUMP: &str = "CREATE TABLE IF NOT EXISTS \"schema_migrations\" (version varchar(128) primary key);\nCREATE TABLE zz (zz_nick text);\n-- Dbmate schema migrations\nINSERT INTO \"schema_migrations\" (version) VALUES\n  ('1');\n";

#[test]
fn a_dump_of_the_database_that_a_tool_wrote_is_no_use_and_other_sql_is() -> Fine {
    let mut repo = ready("repairs-dump")?;
    put(
        &repo,
        "db/migrations/1.sql",
        "CREATE TABLE zz (id int, zz_nick text);\n",
    )?;
    commit(&mut repo)?;
    let next = "db/migrations/2.sql";
    put(&repo, next, "ALTER TABLE zz DROP COLUMN zz_nick;\n")?;
    let place = format!("{next}:1 schema-removes-data");
    let dbmate = format!(
        "{PG_DUMP}\n--\n-- Dbmate schema migrations\n--\n\nINSERT INTO public.schema_migrations (version) VALUES\n    ('1');\n"
    );
    for (path, text) in [
        ("db/schema.sql", dbmate.as_str()),
        ("db/structure.sql", PG_DUMP),
        ("db/structure.sql", MY_DUMP),
        ("db/schema.sql", LITE_DUMP),
    ] {
        put(&repo, path, text)?;
        let_through(&repo, "the column zz.zz_nick")?;
        fs::remove_file(repo.root.join(path))?;
    }
    let by_hand = "CREATE TABLE zz (zz_nick text PRIMARY KEY);\n";
    let with_rows = format!("{PG_DUMP}\nINSERT INTO public.zz (zz_nick) VALUES ('a');\n");
    let with_copy = format!("{PG_DUMP}\nCOPY public.zz (zz_nick) FROM stdin;\na\n\\.\n");
    let unclosed = format!("{PG_DUMP}\nSELECT 'open;\n");
    let below = format!("{}{PG_DUMP}", "SELECT 1;\n".repeat(20));
    for (path, text) in [
        ("db/schema.sql", by_hand),
        ("db/seed.sql", with_rows.as_str()),
        ("db/seed.sql", with_copy.as_str()),
        ("db/schema.sql", unclosed.as_str()),
        ("db/schema.sql", below.as_str()),
        ("db/schema.py", PG_DUMP),
    ] {
        put(&repo, path, text)?;
        blocked(&repo, &place, &[&format!("{path}:")])?;
        fs::remove_file(repo.root.join(path))?;
    }
    Ok(())
}

#[test]
fn a_thing_that_is_made_again_is_noted_as_emptied() -> Fine {
    let mut repo = ready("repairs-emptied")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE zz (id int, zz_nick text);\n",
    )?;
    commit(&mut repo)?;
    let next = "migrations/2.sql";
    for (text, thing, is_emptied) in [
        (
            "DROP TABLE zz;\nCREATE TABLE zz (id int);\n",
            "the table zz",
            true,
        ),
        (
            "ALTER TABLE zz DROP COLUMN zz_nick;\nALTER TABLE zz ADD COLUMN zz_nick text;\n",
            "the column zz.zz_nick",
            true,
        ),
        ("DROP TABLE zz;\n", "the table zz", false),
        (
            "ALTER TABLE zz DROP COLUMN zz_nick;\n",
            "the column zz.zz_nick",
            false,
        ),
    ] {
        put(&repo, next, text)?;
        let ran = assert_found(&repo, &[])?;
        let emptied = format!("{thing} is made again, so it is emptied");
        assert_eq!(ran.said.contains(&emptied), is_emptied, "{}", ran.said);
    }
    Ok(())
}

#[test]
fn the_plural_of_an_acronym_still_holds_the_word() -> Fine {
    let mut repo = ready("repairs-acronym")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE zz (id int, zz_id int, sku text);\n",
    )?;
    commit(&mut repo)?;
    let next = "migrations/2.sql";
    let place = format!("{next}:1 schema-removes-data");
    for (column, code) in [
        ("zz_id", "const zzIDs = []\n"),
        ("sku", "const SKUs = []\n"),
    ] {
        put(
            &repo,
            next,
            &format!("ALTER TABLE zz DROP COLUMN {column};\n"),
        )?;
        put(&repo, APP, code)?;
        blocked(&repo, &place, &["app/users.py:1"])?;
        put(&repo, APP, "const zzIDsomething = SKUsage\n")?;
        let_through(&repo, column)?;
    }
    Ok(())
}
