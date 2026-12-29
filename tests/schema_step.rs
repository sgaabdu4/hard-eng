mod schema;
mod scratch;
mod ws;

use hard_eng::record::Outcome;
use schema::{Fine, assert_found, check, commit, put, used};
use std::fs;
use ws::{ready, text};

const CONFIG: &str = "appwrite.config.json";
const SQL: &str = "supabase/migrations";

const APPWRITE: &str = r#"{
  "projectId": "shop",
  "tablesDB": [{ "$id": "main", "name": "Main" }],
  "tables": [
    {
      "$id": "users",
      "databaseId": "main",
      "name": "Users",
      "$permissions": [],
      "columns": [
        { "key": "email", "type": "string", "size": 120, "required": true },
        { "key": "nick", "type": "string", "size": 40, "required": false },
        { "key": "age", "type": "integer" },
        { "key": "role", "type": "string", "format": "enum", "elements": ["admin", "member"] }
      ],
      "indexes": []
    },
    { "$id": "logs", "databaseId": "main", "name": "Logs", "columns": [] }
  ],
  "buckets": [{ "$id": "avatars", "name": "Avatars" }]
}
"#;

#[test]
fn an_appwrite_change_that_drops_or_narrows_stored_data_fails_and_an_added_thing_passes() -> Fine {
    let mut repo = ready("schema-appwrite")?;
    put(&repo, CONFIG, APPWRITE)?;
    used(&repo, "logs avatars")?;
    commit(&mut repo)?;

    let safe = APPWRITE
        .replace("\"size\": 40", "\"size\": 80")
        .replace("\"name\": \"Users\"", "\"name\": \"People\"")
        .replace("\"$permissions\": []", "\"$permissions\": [\"read(any)\"]")
        .replace(
            "\"indexes\": []",
            "\"indexes\": [{ \"key\": \"mail\", \"type\": \"key\" }]",
        )
        .replace(
            "{ \"key\": \"age\", \"type\": \"integer\" },",
            "{ \"key\": \"age\", \"type\": \"integer\" },\n        { \"key\": \"city\", \"type\": \"string\", \"size\": 40 },",
        )
        .replace("\"member\"]", "\"member\", \"guest\"]");
    put(&repo, CONFIG, &safe)?;
    assert_found(&repo, &[])?;

    let bad = APPWRITE
        .replace("\"size\": 120", "\"size\": 60")
        .replace(
            "\"size\": 40, \"required\": false",
            "\"size\": 40, \"required\": true",
        )
        .replace(
            "{ \"key\": \"age\", \"type\": \"integer\" },",
            "{ \"key\": \"age\", \"type\": \"double\" },\n        { \"key\": \"city\", \"type\": \"string\", \"size\": 40, \"required\": true },",
        )
        .replace("[\"admin\", \"member\"]", "[\"admin\"]")
        .replace(
            ",\n    { \"$id\": \"logs\", \"databaseId\": \"main\", \"name\": \"Logs\", \"columns\": [] }",
            "",
        )
        .replace("\"$id\": \"avatars\"", "\"$id\": \"pictures\"");
    put(&repo, CONFIG, &bad)?;
    let ran = assert_found(
        &repo,
        &[
            "appwrite.config.json:11 schema-changes-type",
            "appwrite.config.json:12 schema-breaks-old-code",
            "appwrite.config.json:13 schema-changes-type",
            "appwrite.config.json:14 schema-breaks-old-code",
            "appwrite.config.json:15 schema-changes-type",
            "appwrite.config.json:4 schema-removes-data",
            "appwrite.config.json:20 schema-removes-data",
        ],
    )?;
    let said = ran.line_of("appwrite.config.json:4 schema-removes-data");
    assert!(said.contains("logs"), "{said}");
    assert!(said.contains("still named at app/uses.txt:1"), "{said}");
    assert!(said.contains("no other approval exists"), "{said}");
    Ok(())
}

#[test]
fn a_secret_column_in_a_table_that_an_app_can_read_fails_and_a_table_for_the_server_passes() -> Fine
{
    let mut repo = ready("schema-secret")?;
    put(&repo, CONFIG, APPWRITE)?;
    commit(&mut repo)?;
    let age = "{ \"key\": \"age\", \"type\": \"integer\" },";
    let key =
        format!("{age}\n        {{ \"key\": \"apiKey\", \"type\": \"string\", \"size\": 40 }},");
    let for_server = APPWRITE.replace(age, &key);
    put(&repo, CONFIG, &for_server)?;
    assert_found(&repo, &[])?;
    let readable = for_server.replace(
        "\"$permissions\": []",
        "\"$permissions\": [], \"rowSecurity\": true",
    );
    put(&repo, CONFIG, &readable)?;
    assert_found(&repo, &["appwrite.config.json:14 schema-shows-secret"])?;
    commit(&mut repo)?;
    fs::remove_file(repo.root.join(CONFIG))?;
    put(&repo, "appwrite.json", &readable)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[test]
fn an_appwrite_file_that_goes_fails_unless_another_config_file_holds_its_content() -> Fine {
    let mut repo = ready("schema-moved")?;
    put(&repo, "shop/appwrite.json", APPWRITE)?;
    used(&repo, "users logs avatars")?;
    commit(&mut repo)?;

    fs::remove_file(repo.root.join("shop/appwrite.json"))?;
    let ran = check(&repo)?;
    let gone = "shop/appwrite.json:1 schema-removes-data";
    assert_eq!(ran.findings(), [gone; 4], "{}", ran.said);
    assert_eq!(ran.result, Some(Outcome::Failure));

    put(&repo, "shop/appwrite.config.json", APPWRITE)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[test]
fn a_config_split_into_included_files_is_read_as_one() -> Fine {
    let mut repo = ready("schema-included")?;
    let whole = r#"{ "projectId": "shop", "tables": [{ "$id": "users", "databaseId": "main", "columns": [{ "key": "email", "type": "string" }] }] }"#;
    put(&repo, "shop/appwrite.config.json", whole)?;
    used(&repo, "email")?;
    commit(&mut repo)?;

    let split = r#"{ "projectId": "shop", "includes": { "tables": "./appwrite/tables.json" } }"#;
    let part = "shop/appwrite/tables.json";
    let tables = r#"[{ "$id": "users", "databaseId": "main", "columns": [{ "key": "email", "type": "string" }] }]"#;
    put(&repo, "shop/appwrite.config.json", split)?;
    put(&repo, part, tables)?;
    assert_found(&repo, &[])?;
    commit(&mut repo)?;

    put(
        &repo,
        part,
        &tables.replace("{ \"key\": \"email\", \"type\": \"string\" }", ""),
    )?;
    assert_found(&repo, &["shop/appwrite.config.json:1 schema-removes-data"])?;

    fs::remove_file(repo.root.join(part))?;
    put(
        &repo,
        "shop/appwrite.config.json",
        &(split.to_owned() + "\n"),
    )?;
    assert_found(&repo, &["shop/appwrite.config.json:1 schema-unread"])?;
    Ok(())
}

#[test]
fn the_config_of_a_second_environment_and_its_included_file_are_read_too() -> Fine {
    let mut repo = ready("schema-environment")?;
    let config = "shop/appwrite.staging.config.json";
    let text = r#"{ "projectId": "shop-staging", "includes": { "buckets": "./buckets.json" }, "databases": [{ "$id": "main" }] }"#;
    put(&repo, config, text)?;
    put(&repo, "shop/buckets.json", r#"[{ "$id": "avatars" }]"#)?;
    used(&repo, "avatars")?;
    commit(&mut repo)?;

    put(&repo, "shop/buckets.json", "[]")?;
    let lost = "shop/appwrite.staging.config.json:1 schema-removes-data";
    assert_found(&repo, &[lost])?;
    put(&repo, config, &text.replace("{ \"$id\": \"main\" }", ""))?;
    assert_found(&repo, &[lost, lost])?;
    Ok(())
}

#[test]
fn a_new_migration_that_loses_data_or_breaks_old_code_fails_with_its_line() -> Fine {
    let repo = ready("schema-sql")?;
    used(&repo, "email logs")?;
    let bad = "ALTER TABLE users DROP COLUMN email;\n\
        DROP TABLE logs;\n\
        TRUNCATE sessions;\n\
        DELETE FROM carts;\n\
        ALTER TABLE users ALTER COLUMN age TYPE bigint;\n\
        ALTER TABLE users RENAME COLUMN nick TO alias;\n\
        ALTER TABLE users ADD COLUMN city text NOT NULL;\n\
        ALTER TABLE users ALTER COLUMN name SET NOT NULL;\n";
    let path = format!("{SQL}/0002_bad.sql");
    put(&repo, &path, bad)?;
    let wanted: Vec<String> = [
        (1, "removes-data"),
        (2, "removes-data"),
        (3, "removes-data"),
        (4, "removes-data"),
        (5, "changes-type"),
        (6, "breaks-old-code"),
        (7, "breaks-old-code"),
        (8, "breaks-old-code"),
    ]
    .iter()
    .map(|(line, rule)| format!("{path}:{line} schema-{rule}"))
    .collect();
    let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    assert_found(&repo, &wanted)?;

    let good = "CREATE TEMP TABLE scratch (id int);\n\
        DROP TABLE scratch;\n\
        CREATE TABLE notes (id int PRIMARY KEY);\n\
        ALTER TABLE notes ADD COLUMN body text NOT NULL;\n\
        DELETE FROM carts WHERE total = 0;\n\
        DROP INDEX carts_total;\n\
        DROP VIEW totals;\n\
        ALTER TABLE users ADD COLUMN city text NOT NULL DEFAULT '';\n\
        CREATE FUNCTION empty_carts() RETURNS void LANGUAGE sql AS $$\n\
        DELETE FROM carts;\n\
        DROP TABLE users;\n\
        $$;\n";
    put(&repo, &path, good)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[test]
fn a_statement_that_cannot_be_read_is_named_and_blocks_only_when_it_can_remove() -> Fine {
    let repo = ready("schema-unread")?;
    used(&repo, "old_logs")?;
    let path = format!("{SQL}/0001_odd.sql");
    put(
        &repo,
        &path,
        "FROBNICATE everything;\nDROP TABLE IF EXISTS old_logs;\n",
    )?;
    let drop = format!("{path}:2 schema-removes-data");
    let ran = assert_found(&repo, &[&drop])?;
    assert!(
        ran.notes()
            .iter()
            .any(|note| note.starts_with(&format!("{path}:1 not read"))),
        "{}",
        ran.said
    );

    put(&repo, &path, "FROBNICATE everything;\nSELECT 1;\n")?;
    let ran = assert_found(&repo, &[])?;
    assert_eq!(ran.notes().len(), 1, "{}", ran.said);

    put(&repo, &path, "SELECT 1;\nALTER TABLE users FROBNICATE;\n")?;
    assert_found(&repo, &[&format!("{path}:2 schema-unread")])?;
    Ok(())
}

#[test]
fn a_rollback_file_that_drops_what_the_change_made_is_no_finding() -> Fine {
    let repo = ready("schema-down")?;
    used(&repo, "users")?;
    for (up, down) in [
        (
            "migrations/2026_add_notes/up.sql",
            "migrations/2026_add_notes/down.sql",
        ),
        (
            "db/migrations/0002_tags.up.sql",
            "db/migrations/0002_tags.down.sql",
        ),
    ] {
        put(&repo, up, "CREATE TABLE notes (id int PRIMARY KEY);\n")?;
        put(&repo, down, "DROP TABLE notes;\n")?;
    }
    assert_found(&repo, &[])?;

    let down = "db/migrations/0002_tags.down.sql";
    put(&repo, down, "DROP TABLE users;\n")?;
    assert_found(&repo, &[&format!("{down}:1 schema-removes-data")])?;
    Ok(())
}

#[test]
fn a_migration_that_the_base_holds_may_not_be_edited_renamed_or_deleted() -> Fine {
    let mut repo = ready("schema-old")?;
    let one = format!("{SQL}/0001_users.sql");
    let two = format!("{SQL}/0002_logs.sql");
    let body = "CREATE TABLE users (id int PRIMARY KEY);\nDROP TABLE legacy;\n";
    put(&repo, &one, body)?;
    put(&repo, &two, "CREATE TABLE logs (id int PRIMARY KEY);\n")?;
    commit(&mut repo)?;

    put(&repo, &format!("{SQL}/0003_more.sql"), "SELECT 1;\n")?;
    assert_found(&repo, &[])?;

    repo.append(&one, "SELECT 2;\n")?;
    fs::remove_file(repo.root.join(&two))?;
    let edited = format!("{one}:1 migration-changed");
    let gone = format!("{two}:1 migration-changed");
    assert_found(&repo, &[&edited, &gone])?;

    put(&repo, &one, body)?;
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(
        text(&listed.stdout).contains("\"job\":\"own-rules\""),
        "{listed:?}"
    );
    assert_found(&repo, &[&gone])?;

    let moved = format!("{SQL}/0002_events.sql");
    put(&repo, &moved, "CREATE TABLE logs (id int PRIMARY KEY);\n")?;
    assert_found(&repo, &[&gone])?;
    Ok(())
}

const REBUILD: &str = "PRAGMA foreign_keys=OFF;--> statement-breakpoint\n\
CREATE TABLE `__new_users` (`id` integer PRIMARY KEY NOT NULL, `name` text);\n\
--> statement-breakpoint\n\
INSERT INTO `__new_users`(\"id\", \"name\") SELECT \"id\", \"name\" FROM `users`;--> statement-breakpoint\n\
DROP TABLE `users`;--> statement-breakpoint\n\
ALTER TABLE `__new_users` RENAME TO `users`;--> statement-breakpoint\n\
PRAGMA foreign_keys=ON;\n";

#[test]
fn a_rebuild_of_an_sqlite_table_passes_only_when_it_copies_each_old_column() -> Fine {
    let mut repo = ready("schema-rebuild")?;
    let journal = "{\"version\":\"7\",\"dialect\":\"sqlite\",\"entries\":[]}\n";
    put(&repo, "api/drizzle/meta/_journal.json", journal)?;
    let two = "api/drizzle/0001_users.sql";
    put(
        &repo,
        "api/drizzle/0000_first.sql",
        "CREATE TABLE `users` (`id` integer PRIMARY KEY NOT NULL, `name` text);\n",
    )?;
    commit(&mut repo)?;

    put(&repo, two, REBUILD)?;
    let ran = assert_found(&repo, &[])?;
    assert_eq!(ran.notes(), Vec::<&str>::new(), "{}", ran.said);

    let lost = REBUILD
        .replace(", `name` text);", ");")
        .replace("(\"id\", \"name\")", "(\"id\")")
        .replace("SELECT \"id\", \"name\"", "SELECT \"id\"");
    put(&repo, two, &lost)?;
    let place = format!("{two}:5 schema-removes-data");
    let ran = assert_found(&repo, &[&place])?;
    let said = ran.line_of(&place);
    assert!(said.contains("name"), "{said}");

    put(&repo, two, &lost.replace("`users`", "`carts`"))?;
    let ran = assert_found(&repo, &[])?;
    assert!(
        ran.notes()
            .iter()
            .any(|note| note.contains("carts") && note.contains("not judged")),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_drizzle_folder_with_no_journal_is_named_and_the_folder_of_a_d1_binding_is_read_as_sqlite()
-> Fine {
    let mut repo = ready("schema-folders")?;
    used(&repo, "users")?;
    let loose = "api/drizzle/0001.sql";
    put(&repo, loose, "DROP TABLE users;\n")?;
    let ran = assert_found(&repo, &[])?;
    assert!(
        ran.notes()
            .iter()
            .any(|note| note.contains(loose) && note.contains("_journal.json")),
        "{}",
        ran.said
    );
    fs::remove_file(repo.root.join(loose))?;

    // In the base, because a changed deploy file asks for the settings of each environment.
    put(
        &repo,
        "api/wrangler.jsonc",
        "{ // the database\n  \"d1_databases\": [{ \"binding\": \"DB\", \"database_name\": \"shop\" }]\n}\n",
    )?;
    commit(&mut repo)?;
    let tables = "CREATE TABLE \"Users\" (id integer PRIMARY KEY);\nDROP TABLE users;\n";
    put(&repo, "api/migrations/0001.sql", tables)?;
    assert_found(&repo, &[])?;

    fs::remove_file(repo.root.join("api/wrangler.jsonc"))?;
    assert_found(&repo, &["api/migrations/0001.sql:2 schema-removes-data"])?;
    Ok(())
}

#[test]
fn a_check_of_the_whole_project_finds_nothing_in_old_migrations() -> Fine {
    let mut repo = ready("schema-whole")?;
    let path = format!("{SQL}/0001.sql");
    put(&repo, &path, "DROP TABLE legacy;\nDROP OWNED BY legacy;\n")?;
    put(&repo, CONFIG, APPWRITE)?;
    commit(&mut repo)?;
    let records = hard_eng::git::path_text(&repo.records)?;
    let out = ws::hard_eng(&repo.root, &["whole", "--records", records])?;
    let said = text(&out.stdout) + &text(&out.stderr);
    assert!(said.contains(&format!("{path}:2 not read")), "{said}");
    for rule in [
        "schema-removes-data",
        "schema-changes-type",
        "schema-breaks-old-code",
        "schema-unread",
        "migration-changed",
    ] {
        assert!(!said.contains(rule), "{said}");
    }
    Ok(())
}
