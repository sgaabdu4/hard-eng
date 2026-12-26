//! When a removal of stored data passes: nothing outside the schema files names the thing.

use super::super::ws::{Repo, ready};
use super::{Fine, Ran, assert_found, commit, put};
use std::fs;

const CONFIG: &str = "appwrite.config.json";
const APP: &str = "app/users.py";

const SHOP: &str = r#"{
  "projectId": "shop",
  "tablesDB": [{ "$id": "main" }],
  "tables": [
    { "$id": "people", "databaseId": "main", "name": "People", "columns": [
      { "key": "user_name", "type": "string" },
      { "key": "id", "type": "string" }
    ] },
    { "$id": "65f1c2a9000b7", "databaseId": "main", "name": "Order Lines", "columns": [
      { "key": "name", "type": "string" }
    ] }
  ],
  "buckets": [{ "$id": "avatars", "name": "Profile Pictures" }]
}
"#;

const USER_NAME: &str = "      { \"key\": \"user_name\", \"type\": \"string\" },\n";
const ID: &str = ",\n      { \"key\": \"id\", \"type\": \"string\" }";
const LINES: &str = ",\n    { \"$id\": \"65f1c2a9000b7\", \"databaseId\": \"main\", \"name\": \"Order Lines\", \"columns\": [\n      { \"key\": \"name\", \"type\": \"string\" }\n    ] }";
const BUCKET: &str = "{ \"$id\": \"avatars\", \"name\": \"Profile Pictures\" }";

const COLUMN_GONE: &str = "appwrite.config.json:5 schema-removes-data";

fn without(part: &str) -> String {
    SHOP.replace(part, "")
}

fn shop(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn std::error::Error>> {
    shop_of(name, SHOP, files)
}

pub(super) fn shop_of(
    name: &str,
    config: &str,
    files: &[(&str, &str)],
) -> Result<Repo, Box<dyn std::error::Error>> {
    let mut repo = ready(name)?;
    put(&repo, CONFIG, config)?;
    for (path, text) in files {
        put(&repo, path, text)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

/// Ends of names, one for each row of a table, so that no two rows have the same name.
pub(super) fn tags() -> impl Iterator<Item = String> {
    ('a'..='z').flat_map(|first| ('a'..='z').map(move |second| format!("{first}{second}")))
}

/// The findings are exactly these, each of `blocked` with its parts, and the removals of
/// exactly the things in `passed` pass with a note.
pub(super) fn judged(repo: &Repo, blocked: &[(String, String)], passed: &[&str]) -> Fine {
    let places: Vec<&str> = blocked.iter().map(|(place, _)| place.as_str()).collect();
    let ran = assert_found(repo, &places)?;
    for (place, part) in blocked {
        let start = format!("{place}: ");
        let lines = ran.said.lines();
        let found = lines.filter(|line| line.starts_with(&start) && line.contains(part));
        assert_eq!(found.count(), 1, "{part} in {}", ran.said);
    }
    let notes: Vec<&str> = let_through_notes(&ran);
    assert_eq!(notes.len(), passed.len(), "{}", ran.said);
    for thing in passed {
        let named = notes.iter().filter(|note| note.contains(thing));
        assert_eq!(named.count(), 1, "{thing} in {}", ran.said);
    }
    for said in notes {
        assert!(said.contains("no use of it was found"), "{said}");
        assert!(said.contains("gone after the push"), "{said}");
    }
    Ok(())
}

/// The removal passes and one note names it.
pub(super) fn let_through(repo: &Repo, thing: &str) -> Fine {
    judged(repo, &[], &[thing])
}

fn let_through_notes(ran: &Ran) -> Vec<&str> {
    let notes = ran.notes().into_iter();
    notes.filter(|note| note.contains("let through")).collect()
}

/// The removal blocks and the finding holds each of `parts`.
pub(super) fn blocked(repo: &Repo, place: &str, parts: &[&str]) -> Fine {
    let ran = assert_found(repo, &[place])?;
    let said = ran.line_of(place);
    for part in parts {
        assert!(said.contains(part), "{part} in {said}");
    }
    assert_eq!(let_through_notes(&ran), Vec::<&str>::new(), "{}", ran.said);
    Ok(())
}

#[test]
fn a_column_that_no_file_names_may_go_and_one_that_code_names_may_not() -> Fine {
    let repo = shop("uses-column", &[])?;
    put(&repo, CONFIG, &without(USER_NAME))?;
    let_through(&repo, "the column main.people.user_name")?;

    put(&repo, APP, "# one\nrow['user_name']\nprint(row.userName)\n")?;
    put(&repo, "web/b.yaml", "field: user-name\n")?;
    blocked(
        &repo,
        COLUMN_GONE,
        &[
            "still named",
            "app/users.py:2 and app/users.py:3",
            "(3 places)",
            "take these uses out in a change of its own first",
            "no other approval",
        ],
    )?;
    Ok(())
}

#[test]
fn a_use_that_the_same_change_takes_out_still_blocks() -> Fine {
    let repo = shop("uses-base", &[(APP, "print(row.UserName)\n")])?;
    fs::remove_file(repo.root.join(APP))?;
    put(&repo, CONFIG, &without(USER_NAME))?;
    blocked(
        &repo,
        COLUMN_GONE,
        &[
            "the code that runs now",
            "app/users.py:1",
            "(1 place)",
            "still runs",
        ],
    )?;

    put(&repo, APP, "print(row.nick)\n")?;
    blocked(
        &repo,
        COLUMN_GONE,
        &["the code that runs now", "app/users.py:1"],
    )?;
    Ok(())
}

#[test]
fn migrations_prose_lock_files_and_ignored_files_are_no_use() -> Fine {
    let repo = shop(
        "uses-none",
        &[
            ("db/migrations/1.sql", "CREATE TABLE p (user_name text);\n"),
            ("db/migrations/meta/1_snapshot.json", "{\"user_name\":1}\n"),
            ("api/drizzle/meta/_journal.json", "{\"user_name\":1}\n"),
            ("api/drizzle/0000.sql", "CREATE TABLE q (user_name text);\n"),
            ("README.md", "The column `user_name` holds the name.\n"),
            ("docs/data.rst", "user_name\n"),
            ("poetry.lock", "user_name\n"),
            (".gitignore", "out/\nnode_modules/\n"),
        ],
    )?;
    put(&repo, "out/build.js", "row.user_name\n")?;
    put(&repo, "assets/logo.bin", "\0\0 user_name \0")?;
    put(&repo, CONFIG, &without(USER_NAME))?;
    let_through(&repo, "user_name")?;
    Ok(())
}

#[test]
fn code_of_each_kind_is_a_use() -> Fine {
    let uses = [
        ("db/seed.sql", "INSERT INTO p (USER_NAME@) VALUES ('a');\n"),
        ("prisma/schema.prisma", "  userName@ String\n"),
        ("src/types.ts", "export type Row = { UserName@: string };\n"),
        ("tests/a_test.go", "func getUserName@ById() {}\n"),
        ("config/fields.json", "{\"show\":[\"user-name@\"]}\n"),
        (
            "supabase/functions/a/index.sql",
            "select username@ from p;\n",
        ),
        ("db/migrations/backfill.ts", "row.userName@;\n"),
        ("web/page.mdx", "{row.userName@}\n"),
    ];
    let columns: String = tags()
        .take(uses.len())
        .map(|tag| format!("      {{ \"key\": \"user_name{tag}\", \"type\": \"string\" }},\n"))
        .collect();
    let config = SHOP.replace(USER_NAME, &format!("{USER_NAME}{columns}"));
    let repo = shop_of("uses-kinds", &config, &[])?;
    put(&repo, CONFIG, &without(USER_NAME))?;
    let mut blocked = Vec::new();
    for ((path, text), tag) in uses.iter().zip(tags()) {
        put(&repo, path, &text.replace('@', &tag))?;
        blocked.push((COLUMN_GONE.to_owned(), format!("{path}:1 (1 place)")));
    }
    for (text, tag) in [
        "user names = 1\n",
        "row.user; row.name\n",
        "superusername\n",
        "user.name\n",
    ]
    .iter()
    .zip(tags())
    {
        put(&repo, &format!("app/{tag}.py"), text)?;
    }
    judged(&repo, &blocked, &["the column main.people.user_name "])
}

#[test]
fn a_short_name_is_found_as_a_word_and_not_inside_another_word() -> Fine {
    let mut repo = shop("uses-id", &[])?;
    // The fixture names `id` itself.
    for path in [
        "packages/shared/src/list.ts",
        "packages/shared/src/list.test.ts",
    ] {
        fs::remove_file(repo.root.join(path))?;
    }
    commit(&mut repo)?;
    put(&repo, CONFIG, &without(ID))?;
    put(&repo, APP, "width = valid + identity + ids\n")?;
    let_through(&repo, "main.people.id")?;

    for text in ["userId = 1\n", "user_id = 1\n", "row['$id']\n", "ID = 2\n"] {
        put(&repo, APP, text)?;
        blocked(&repo, COLUMN_GONE, &["app/users.py:1"])?;
    }
    Ok(())
}

#[test]
fn a_common_name_is_used_somewhere() -> Fine {
    let repo = shop("uses-common", &[])?;
    put(
        &repo,
        CONFIG,
        &SHOP.replace("      { \"key\": \"name\", \"type\": \"string\" }\n", ""),
    )?;
    // The config files of the fixture hold the key `name`.
    blocked(
        &repo,
        "appwrite.config.json:9 schema-removes-data",
        &["still named", "places)"],
    )?;
    Ok(())
}

#[test]
fn a_table_that_goes_whole_is_judged_by_its_own_names_only() -> Fine {
    let repo = shop("uses-table", &[])?;
    put(&repo, CONFIG, &without(LINES))?;
    put(&repo, APP, "print(name, order, lines)\n")?;
    let_through(&repo, "the table main.65f1c2a9000b7")?;

    let place = "appwrite.config.json:4 schema-removes-data";
    for text in [
        "db.list('65f1c2a9000b7')\n",
        "OrderLines = 1\n",
        "order_lines = 1\n",
    ] {
        put(&repo, APP, text)?;
        blocked(&repo, place, &["app/users.py:1"])?;
    }
    Ok(())
}

#[test]
fn a_bucket_is_found_by_its_id_and_by_its_name() -> Fine {
    let repo = shop("uses-bucket", &[])?;
    put(&repo, CONFIG, &without(BUCKET))?;
    let_through(&repo, "the bucket avatars")?;

    let place = "appwrite.config.json:13 schema-removes-data";
    put(&repo, APP, "title = 'Upload your profile pictures'\n")?;
    let_through(&repo, "the bucket avatars")?;
    for text in ["AVATARS = 1\n", "profilePictures = 1\n"] {
        put(&repo, APP, text)?;
        blocked(&repo, place, &["app/users.py:1"])?;
    }
    Ok(())
}

#[test]
fn the_settings_of_a_function_in_the_config_file_are_a_use_and_an_included_table_is_none() -> Fine {
    let mut repo = ready("uses-functions")?;
    let config = |functions: &str, tables: &str| {
        format!(
            "{{\"projectId\":\"shop\",\"includes\":{{\"tables\":\"tables.json\"}},\"buckets\":[{tables}],\"functions\":[{functions}]}}"
        )
    };
    let tables = r#"[{ "$id": "orders", "databaseId": "main", "columns": [] }]"#;
    let function = r#"{ "$id": "f", "events": ["databases.main.collections.orders.documents.*"], "vars": { "BUCKET": "avatars" } }"#;
    put(&repo, CONFIG, &config(function, r#"{ "$id": "avatars" }"#))?;
    put(&repo, "tables.json", tables)?;
    commit(&mut repo)?;

    put(&repo, "tables.json", "[]")?;
    put(&repo, CONFIG, &config(function, ""))?;
    let place = "appwrite.config.json:1 schema-removes-data";
    let ran = assert_found(&repo, &[place, place])?;
    assert!(ran.said.contains("still named"), "{}", ran.said);

    put(&repo, CONFIG, &config("", ""))?;
    let ran = assert_found(&repo, &[place, place])?;
    assert!(ran.said.contains("the code that runs now"), "{}", ran.said);
    commit(&mut repo)?;

    put(&repo, CONFIG, &config(function, ""))?;
    put(&repo, "tables.json", tables)?;
    commit(&mut repo)?;
    put(&repo, CONFIG, &config("", ""))?;
    commit(&mut repo)?;
    put(&repo, "tables.json", "[]")?;
    let_through(&repo, "the table main.orders")?;
    Ok(())
}

#[test]
fn the_roles_and_scopes_of_a_function_are_no_use() -> Fine {
    let mut repo = ready("uses-roles")?;
    let config = |tables: &str, event: &str| {
        format!(
            "{{\"tables\":[{tables}],\"functions\":[{{\"$id\":\"f\",\"execute\":[\"users\"],\"scopes\":[\"users.read\"],\"events\":[{event}]}}]}}"
        )
    };
    let table = r#"{ "$id": "users", "databaseId": "main" }"#;
    put(&repo, CONFIG, &config(table, ""))?;
    commit(&mut repo)?;

    put(&repo, CONFIG, &config("", ""))?;
    let_through(&repo, "the table main.users")?;
    put(
        &repo,
        CONFIG,
        &config("", "\"databases.main.tables.users.rows.*\""),
    )?;
    blocked(
        &repo,
        "appwrite.config.json:1 schema-removes-data",
        &["appwrite.config.json:1"],
    )?;
    Ok(())
}

#[test]
fn a_dropped_sql_column_or_table_passes_only_when_no_file_names_it() -> Fine {
    let mut repo = ready("uses-sql")?;
    put(
        &repo,
        "migrations/1.sql",
        "CREATE TABLE audit.visits (name text, visit_count int);\n",
    )?;
    commit(&mut repo)?;
    let next = "migrations/2.sql";
    let place = format!("{next}:1 schema-removes-data");

    put(
        &repo,
        next,
        "ALTER TABLE audit.visits DROP COLUMN visit_count;\n",
    )?;
    let_through(&repo, "the column audit.visits.visit_count")?;
    put(&repo, APP, "row.visitCount\n")?;
    blocked(&repo, &place, &["app/users.py:1"])?;

    // The table goes whole, so the generic name of its column does not count.
    put(
        &repo,
        next,
        "ALTER TABLE audit.visits DROP COLUMN name; DROP TABLE audit.visits;\n",
    )?;
    let_through(&repo, "the table audit.visits")?;
    put(&repo, APP, "from audit import Visits\n")?;
    blocked(&repo, &place, &["app/users.py:1"])?;
    Ok(())
}

#[test]
fn a_rebuild_that_leaves_a_column_out_passes_only_when_no_file_names_it() -> Fine {
    let mut repo = ready("uses-rebuild")?;
    let journal = "{\"version\":\"7\",\"dialect\":\"sqlite\",\"entries\":[]}\n";
    put(&repo, "api/drizzle/meta/_journal.json", journal)?;
    put(
        &repo,
        "api/drizzle/0000.sql",
        "CREATE TABLE `users` (`id` integer PRIMARY KEY, `nick_name` text);\n",
    )?;
    commit(&mut repo)?;
    let rebuild = |new: &str, copy: &str| {
        format!(
            "CREATE TABLE `__new_users` ({new});\n{copy};\nDROP TABLE `users`;\nALTER TABLE `__new_users` RENAME TO `users`;\n"
        )
    };
    let next = "api/drizzle/0001.sql";
    let place = format!("{next}:3 schema-removes-data");
    let left_out = rebuild(
        "`id` integer PRIMARY KEY",
        "INSERT INTO `__new_users` (`id`) SELECT `id` FROM `users`",
    );
    put(&repo, next, &left_out)?;
    let_through(&repo, "the column users.nick_name")?;
    put(&repo, APP, "row.nickName\n")?;
    blocked(&repo, &place, &["app/users.py:1"])?;
    fs::remove_file(repo.root.join(APP))?;

    // The old table is renamed first and dropped at the end.
    let aside = "ALTER TABLE `users` RENAME TO `__old`;\nCREATE TABLE `users` (`id` integer PRIMARY KEY);\nINSERT INTO `users` (`id`) SELECT `id` FROM `__old`;\nDROP TABLE `__old`;\n";
    put(&repo, next, aside)?;
    let_through(&repo, "the column users.nick_name")?;
    put(&repo, APP, "row.nickName\n")?;
    blocked(
        &repo,
        &format!("{next}:4 schema-removes-data"),
        &["app/users.py:1"],
    )?;
    fs::remove_file(repo.root.join(APP))?;

    // The column stays, and the copy does not fill it: that is no removal of the column.
    let emptied = rebuild(
        "`id` integer PRIMARY KEY, `nick_name` text",
        "INSERT INTO `__new_users` (`id`, `nick_name`) SELECT `id`, NULL FROM `users`",
    );
    put(&repo, next, &emptied)?;
    blocked(&repo, &place, &["no approval lets this pass"])?;
    Ok(())
}

#[test]
fn only_a_named_column_table_or_bucket_can_pass() -> Fine {
    let repo = ready("uses-never")?;
    let path = "migrations/1.sql";
    for bad in [
        "TRUNCATE zz_things;",
        "DROP SCHEMA zz_things CASCADE;",
        "DROP DATABASE zz_things;",
        "DROP TYPE zz_things CASCADE;",
        "DROP MATERIALIZED VIEW zz_things;",
    ] {
        put(&repo, path, bad)?;
        blocked(
            &repo,
            &format!("{path}:1 schema-removes-data"),
            &["no approval lets this pass"],
        )?;
    }
    put(&repo, path, "DELETE FROM zz_things;")?;
    let place = format!("{path}:1 schema-removes-data");
    blocked(&repo, &place, &["the rows that are meant"])?;
    put(
        &repo,
        path,
        "ALTER TABLE zz_things ALTER zz_column TYPE int;",
    )?;
    blocked(
        &repo,
        &format!("{path}:1 schema-changes-type"),
        &["a later change"],
    )?;

    let repo = shop("uses-database", &[])?;
    put(&repo, CONFIG, &SHOP.replace("{ \"$id\": \"main\" }", ""))?;
    blocked(
        &repo,
        "appwrite.config.json:3 schema-removes-data",
        &["no approval lets this pass"],
    )?;
    Ok(())
}

#[test]
fn a_use_outside_the_folder_of_the_project_counts_too() -> Fine {
    let mut repo = ready("uses-outside")?;
    let top = repo.root.clone();
    put(
        &repo,
        "server/migrations/1.sql",
        "CREATE TABLE zz_things (a int);\n",
    )?;
    put(&repo, "web/a.py", "zz_things\n")?;
    commit(&mut repo)?;
    put(&repo, "server/migrations/2.sql", "DROP TABLE zz_things;\n")?;
    let records = hard_eng::git::path_text(&repo.records)?;
    let out = super::super::ws::hard_eng(
        &top.join("server"),
        &["check", "--base", &repo.base, "--records", records],
    )?;
    let said = super::super::ws::text(&out.stdout) + &super::super::ws::text(&out.stderr);
    assert!(said.contains("web/a.py:1"), "{said}");
    Ok(())
}

#[test]
fn a_two_way_relation_is_found_by_the_key_of_its_other_side_too() -> Fine {
    let mut repo = ready("uses-relation")?;
    let config =
        |columns: &str| format!("{{\"tables\":[{{\"$id\":\"posts\",\"columns\":[{columns}]}}]}}");
    let author = r#"{ "key": "zz_writer", "type": "relationship", "twoWay": true, "twoWayKey": "zz_works" }"#;
    put(&repo, CONFIG, &config(author))?;
    commit(&mut repo)?;

    put(&repo, CONFIG, &config(""))?;
    let_through(&repo, "the column .posts.zz_writer")?;
    put(&repo, APP, "user['zzWorks']\n")?;
    blocked(
        &repo,
        "appwrite.config.json:1 schema-removes-data",
        &["app/users.py:1"],
    )?;
    Ok(())
}

#[test]
fn a_rollback_file_that_drops_the_table_does_not_let_its_column_go() -> Fine {
    let mut repo = ready("uses-rollback")?;
    put(
        &repo,
        "migrations/1.up.sql",
        "CREATE TABLE zz_things (zz_column int);\n",
    )?;
    put(&repo, APP, "row.zz_column\n")?;
    commit(&mut repo)?;

    let up = "migrations/2.up.sql";
    put(&repo, up, "ALTER TABLE zz_things DROP COLUMN zz_column;\n")?;
    put(&repo, "migrations/2.down.sql", "DROP TABLE zz_things;\n")?;
    let ran = assert_found(&repo, &[&format!("{up}:1 schema-removes-data")])?;
    assert!(
        ran.said.contains("still named at app/users.py:1"),
        "{}",
        ran.said
    );
    Ok(())
}
