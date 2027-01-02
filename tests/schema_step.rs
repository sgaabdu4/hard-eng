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
    let said = ran.line_of("appwrite.config.json:11 schema-changes-type");
    let next =
        "after the push, run `hard-eng drift` with a key in APPWRITE_API_KEY that can only read";
    assert!(said.contains(next), "{said}");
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
    // The same table of another project does not make the column of this one old.
    let other = readable.replace("\"projectId\": \"shop\"", "\"projectId\": \"other\"");
    put(&repo, "other/appwrite.json", &other)?;
    commit(&mut repo)?;
    put(&repo, "appwrite.json", &for_server)?;
    commit(&mut repo)?;
    put(&repo, "appwrite.json", &readable)?;
    assert_found(&repo, &["appwrite.json:14 schema-shows-secret"])?;
    Ok(())
}

#[test]
fn a_renamed_config_file_keeps_the_secrets_of_the_files_that_it_includes() -> Fine {
    let mut repo = ready("schema-secret-renamed")?;
    let config = r#"{ "projectId": "shop", "includes": { "tables": "./tables.json" } }"#;
    let tables = r#"[{ "$id": "keys", "databaseId": "main", "rowSecurity": true, "columns": [{ "key": "apiKey", "type": "string" }] }]"#;
    put(&repo, "shop/appwrite.json", config)?;
    put(&repo, "shop/tables.json", tables)?;
    commit(&mut repo)?;
    fs::rename(
        repo.root.join("shop/appwrite.json"),
        repo.root.join("shop/appwrite.config.json"),
    )?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[test]
fn a_project_folder_that_moves_keeps_the_secrets_of_its_included_files() -> Fine {
    let mut repo = ready("schema-secret-folder")?;
    let config = r#"{ "projectId": "shop", "includes": { "tables": "./tables.json" } }"#;
    let tables = r#"[{ "$id": "keys", "databaseId": "main", "rowSecurity": true, "columns": [{ "key": "apiKey", "type": "string" }] }]"#;
    put(&repo, "shop/appwrite.json", config)?;
    put(&repo, "shop/tables.json", tables)?;
    used(&repo, "keys apiKey")?;
    commit(&mut repo)?;
    fs::rename(repo.root.join("shop"), repo.root.join("store"))?;
    assert_found(&repo, &[])?;
    Ok(())
}

const KEYS: &str = r#"[{ "$id": "users", "databaseId": "main", "rowSecurity": true, "columns": [{ "key": "apiKey", "type": "string" }] }]"#;
const SPLIT: &str = r#"{ "projectId": "shop", "includes": { "tables": "./tables.json" } }"#;

#[test]
fn a_base_part_that_cannot_be_read_makes_no_secret_old() -> Fine {
    let mut repo = ready("schema-secret-unread")?;
    put(
        &repo,
        "tpl/appwrite.json",
        r#"{ "includes": { "tables": "./{{name}}.json" } }"#,
    )?;
    put(&repo, "shop/appwrite.json", SPLIT)?;
    commit(&mut repo)?;
    let inline = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    put(&repo, CONFIG, &inline)?;
    assert_found(&repo, &["appwrite.config.json:1 schema-shows-secret"])?;
    fs::remove_file(repo.root.join(CONFIG))?;
    // The base of this file names a part that the base does not hold.
    put(&repo, "shop/appwrite.json", &inline)?;
    assert_found(&repo, &["shop/appwrite.json:1 schema-shows-secret"])?;
    Ok(())
}

#[test]
fn an_included_list_of_one_project_does_not_make_the_secret_of_another_old() -> Fine {
    let mut repo = ready("schema-secret-list")?;
    put(&repo, "a/appwrite.json", &SPLIT.replace("shop", "a"))?;
    put(&repo, "a/tables.json", KEYS)?;
    commit(&mut repo)?;
    let more = KEYS.replace(
        "{ \"key\": \"apiKey\", \"type\": \"string\" }",
        "{ \"key\": \"apiKey\", \"type\": \"string\" }, { \"key\": \"email\", \"type\": \"string\" }",
    );
    put(&repo, "a/tables.json", &more)?;
    let other = format!(r#"{{ "projectId": "b", "tables": {KEYS} }}"#);
    put(&repo, "b/appwrite.json", &other)?;
    assert_found(&repo, &["b/appwrite.json:1 schema-shows-secret"])?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_change_of_other_json_files_beside_a_new_config_file_reads_none_of_them() -> Fine {
    let mut repo = ready("schema-secret-other")?;
    put(
        &repo,
        "web/package.json",
        r#"{ "name": "web", "version": "1.0.0" }"#,
    )?;
    put(
        &repo,
        "web/package-lock.json",
        r#"{ "name": "web", "lockfileVersion": 3 }"#,
    )?;
    commit(&mut repo)?;
    put(
        &repo,
        "web/package.json",
        r#"{ "name": "web", "version": "1.0.1" }"#,
    )?;
    put(
        &repo,
        "web/package-lock.json",
        r#"{ "name": "web", "lockfileVersion": 2 }"#,
    )?;
    let keys = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    put(&repo, "shop/appwrite.json", &keys)?;
    assert_found(&repo, &["shop/appwrite.json:1 schema-shows-secret"])?;
    // Another text, so that no stored pass answers the run that is counted.
    put(&repo, "note.txt", "x")?;
    // The other jobs read each of the two files twice, and no read is added.
    let (reads, asked) = base_reads(&repo)?;
    let mut times = Vec::new();
    for path in ["web/package.json", "web/package-lock.json"] {
        let id = ws::git(&repo.root, &["rev-parse", &format!("{}:{path}", repo.base)])?;
        times.push(asked.iter().filter(|one| **one == id).count());
    }
    assert_eq!((reads, times), (3, vec![2, 2]), "{asked:?}");
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_json_file_that_is_no_config_file_makes_no_secret_old_and_is_not_read() -> Fine {
    let mut repo = ready("schema-secret-backup")?;
    let keys = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    put(&repo, "backup/shop-config.json", &keys)?;
    commit(&mut repo)?;
    fs::remove_file(repo.root.join("backup/shop-config.json"))?;
    put(&repo, "shop/appwrite.json", &keys)?;
    assert_found(&repo, &["shop/appwrite.json:1 schema-shows-secret"])?;
    // Another text, so that no stored pass answers the run that is counted.
    put(&repo, "note.txt", "x")?;
    let (reads, asked) = base_reads(&repo)?;
    let id = base_id(&repo, "backup/shop-config.json")?;
    let times = asked.iter().filter(|one| **one == id).count();
    // The finding makes the check look for a gone file that it came from, which reads it once.
    assert_eq!((reads, times), (2, 1), "{asked:?}");
    // With no finding, the gone file is not read, and no read is added.
    let hidden = keys.replace("\"rowSecurity\": true, ", "");
    put(&repo, "shop/appwrite.json", &hidden)?;
    let (reads, asked) = base_reads(&repo)?;
    let times = asked.iter().filter(|one| **one == id).count();
    assert_eq!((reads, times), (1, 0), "{asked:?}");
    Ok(())
}

#[test]
fn a_config_file_that_gives_up_all_its_tables_keeps_their_secrets_old() -> Fine {
    let mut repo = ready("schema-secret-given")?;
    let keys = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    let none = r#"{ "projectId": "shop" }"#;
    put(&repo, "a/appwrite.json", &keys)?;
    put(&repo, "b/appwrite.json", none)?;
    commit(&mut repo)?;
    put(&repo, "a/appwrite.json", none)?;
    put(&repo, "b/appwrite.json", &keys)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn json_files_deleted_beside_a_changed_config_file_are_not_read_for_it() -> Fine {
    let mut repo = ready("schema-secret-data")?;
    let keys = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    put(&repo, CONFIG, &keys)?;
    put(&repo, "data/one.json", r#"[{ "$id": "one" }]"#)?;
    put(&repo, "data/two.json", r#"[{ "$id": "two" }]"#)?;
    commit(&mut repo)?;
    fs::remove_dir_all(repo.root.join("data"))?;
    put(&repo, CONFIG, &format!("{keys}\n"))?;
    assert_found(&repo, &[])?;
    // Another text, so that no stored pass answers the run that is counted.
    put(&repo, "note.txt", "x")?;
    let (reads, asked) = base_reads(&repo)?;
    let mut times = Vec::new();
    for path in ["data/one.json", "data/two.json", CONFIG] {
        let id = base_id(&repo, path)?;
        times.push(asked.iter().filter(|one| **one == id).count());
    }
    // The other jobs read only the config file, and no read or object is added.
    assert_eq!((reads, times), (3, vec![0, 0, 2]), "{asked:?}");
    Ok(())
}

#[cfg(target_os = "linux")]
fn base_id(repo: &ws::Repo, path: &str) -> Result<String, Box<dyn std::error::Error>> {
    ws::git(&repo.root, &["rev-parse", &format!("{}:{path}", repo.base)])
}

#[test]
fn a_table_that_moves_out_of_the_list_of_an_unchanged_config_file_keeps_its_secret_old() -> Fine {
    let mut repo = ready("schema-secret-emptied")?;
    put(&repo, "shop/appwrite.json", SPLIT)?;
    put(&repo, "shop/tables.json", KEYS)?;
    commit(&mut repo)?;
    put(&repo, "shop/tables.json", "[]")?;
    let keys = format!(r#"{{ "projectId": "shop", "tables": {KEYS} }}"#);
    put(&repo, "app/appwrite.json", &keys)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_config_file_that_cannot_be_read_now_has_no_list_of_the_base_read_for_it() -> Fine {
    let mut repo = ready("schema-secret-head")?;
    put(&repo, CONFIG, SPLIT)?;
    put(&repo, "tables.json", KEYS)?;
    commit(&mut repo)?;
    // A first run links the tools.
    put(&repo, CONFIG, &format!("{SPLIT}\n"))?;
    assert_found(&repo, &[])?;
    fs::write(repo.root.join(CONFIG), b"{ \"x\": \"\xff\" }")?;
    let (bytes, _) = base_reads(&repo)?;
    fs::remove_file(repo.root.join(CONFIG))?;
    std::os::unix::fs::symlink("tables.json", repo.root.join(CONFIG))?;
    let (link, _) = base_reads(&repo)?;
    assert_eq!((bytes, link), (3, 2));
    Ok(())
}

#[test]
fn a_secret_added_while_an_included_file_moves_or_goes_inline_is_new() -> Fine {
    let mut repo = ready("schema-secret-include")?;
    let old = KEYS.replace("apiKey", "email");
    let more = old.replace(
        "[{ \"key\": \"email\", \"type\": \"string\" }",
        "[{ \"key\": \"email\", \"type\": \"string\" }, { \"key\": \"apiKey\", \"type\": \"string\" }",
    );
    put(&repo, "shop/appwrite.json", SPLIT)?;
    put(&repo, "shop/tables.json", &old)?;
    commit(&mut repo)?;
    let found = ["shop/appwrite.json:1 schema-shows-secret"];
    fs::remove_file(repo.root.join("shop/tables.json"))?;
    put(&repo, "shop/db/tables.json", &more)?;
    put(
        &repo,
        "shop/appwrite.json",
        &SPLIT.replace("./tables", "./db/tables"),
    )?;
    assert_found(&repo, &found)?;
    fs::remove_dir_all(repo.root.join("shop/db"))?;
    let inline = format!(r#"{{ "projectId": "shop", "tables": {more} }}"#);
    put(&repo, "shop/appwrite.json", &inline)?;
    assert_found(&repo, &found)?;
    // What was only moved into the file is not new.
    let inline = format!(r#"{{ "projectId": "shop", "tables": {old} }}"#);
    put(&repo, "shop/appwrite.json", &inline)?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_moved_config_file_asks_the_base_only_for_the_files_of_the_change() -> Fine {
    let mut repo = ready("schema-secret-reads")?;
    put(&repo, "appwrite.json", SPLIT)?;
    put(&repo, "tables.json", KEYS)?;
    put(&repo, "data/big.json", "[1, 2, 3]")?;
    commit(&mut repo)?;
    fs::create_dir(repo.root.join("backend"))?;
    for name in ["appwrite.json", "tables.json"] {
        fs::rename(repo.root.join(name), repo.root.join("backend").join(name))?;
    }
    assert_found(&repo, &[])?;
    // Another file, so that no stored pass answers the run that is counted.
    put(&repo, "note.txt", "x")?;
    let (_, asked) = base_reads(&repo)?;
    let id = |path: &str| ws::git(&repo.root, &["rev-parse", &format!("{}:{path}", repo.base)]);
    for moved in ["appwrite.json", "tables.json"] {
        assert!(asked.contains(&id(moved)?), "{moved}: {asked:?}");
    }
    assert!(!asked.contains(&id("data/big.json")?), "{asked:?}");
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_check_of_a_changed_appwrite_file_starts_git_to_read_the_base_only_as_often_as_before() -> Fine
{
    let mut repo = ready("schema-starts")?;
    put(&repo, CONFIG, APPWRITE)?;
    put(
        &repo,
        "shop/appwrite.json",
        r#"{ "projectId": "other", "includes": { "tables": "./tables.json" } }"#,
    )?;
    put(&repo, "shop/tables.json", "[]")?;
    commit(&mut repo)?;
    put(
        &repo,
        CONFIG,
        &APPWRITE.replace("\"size\": 40", "\"size\": 80"),
    )?;
    assert_found(&repo, &[])?;
    // Another text, so that no stored pass answers the run that is counted.
    put(
        &repo,
        CONFIG,
        &APPWRITE.replace("\"size\": 40", "\"size\": 90"),
    )?;

    assert_eq!(base_reads(&repo)?.0, 3);

    commit(&mut repo)?;
    let added = r#"{ "projectId": "next", "tables": [{ "$id": "notes", "databaseId": "main", "rowSecurity": true, "columns": [{ "key": "text", "type": "string" }] }] }"#;
    put(&repo, "next/appwrite.json", added)?;
    assert_eq!(base_reads(&repo)?.0, 1);
    Ok(())
}

/// How often one `check` starts Git to read texts, and which objects it asks for.
#[cfg(target_os = "linux")]
fn base_reads(repo: &ws::Repo) -> Result<(usize, Vec<String>), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let bin = repo.root.with_file_name("counted-git");
    fs::create_dir_all(&bin)?;
    let (wrapper, log, asked) = (bin.join("git"), bin.join("log"), bin.join("asked"));
    let old = std::env::var("PATH")?;
    let (log_path, asked_path) = (
        hard_eng::git::path_text(&log)?,
        hard_eng::git::path_text(&asked)?,
    );
    fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{log_path}'\ncase \"$*\" in *'cat-file --batch') t=$(mktemp) && cat >\"$t\" && cat \"$t\" >>'{asked_path}' && exec <\"$t\" && rm \"$t\" ;; esac\nPATH='{old}' exec git \"$@\"\n"
        ),
    )?;
    fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o755))?;
    fs::write(&log, "")?;
    fs::write(&asked, "")?;
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let path = format!("{}:{old}", hard_eng::git::path_text(&bin)?);
    repo.run_with_env("check", &[("PATH", &path)])?;
    let reads = fs::read_to_string(log)?
        .lines()
        .filter(|start| start.ends_with("cat-file --batch"))
        .count();
    let asked = fs::read_to_string(asked)?
        .lines()
        .map(str::to_owned)
        .collect();
    Ok((reads, asked))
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
