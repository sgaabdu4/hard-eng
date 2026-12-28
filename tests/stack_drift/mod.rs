//! `hard-eng drift`, and what `hard-eng stack` says of its tables after the push.
use super::command;
use super::stack_project::{APPWRITE_FILES, PROGRAM, Project, Server, Tested, Told, told};
use serde_json::{Value, json};
use std::error::Error;

const CONFIG: &str = "appwrite.config.json";
const TABLES: &str = "GET /v1/tablesdb/main/tables";

/// A config file as the CLI writes it: the older names, and nothing that the server adds.
fn stated() -> Value {
    json!({
        "projectId": "demo",
        "functions": [],
        "databases": [{ "$id": "main", "name": "Main" }],
        "collections": [{
            "$id": "notes", "databaseId": "main", "name": "Notes", "enabled": true, "documentSecurity": true,
            "$permissions": ["write(\"users\")", "read(\"any\")"],
            "attributes": [
                { "key": "title", "type": "string", "size": 64, "required": true, "array": false, "default": null },
                { "key": "count", "type": "double", "required": false, "min": 0, "max": 9, "default": 1 },
                { "key": "day", "type": "datetime", "required": false, "default": "2025-12-31 23:00-01:00" },
                { "key": "kind", "type": "string", "format": "enum", "elements": ["b", "a"], "size": 255, "required": false },
                { "key": "owner", "type": "relationship", "relatedCollection": "people", "relationType": "manyToOne", "twoWay": true, "twoWayKey": "notes" }
            ],
            "indexes": [{ "key": "by_title", "type": "key", "attributes": ["title"], "orders": ["asc"] }]
        }],
        "buckets": [{ "$id": "files", "enabled": true, "maximumFileSize": 500, "allowedFileExtensions": ["png", "jpg"] }]
    })
}

/// The same tables as the server gives them.
fn table() -> Value {
    json!({
        "$id": "notes", "databaseId": "main", "name": "Notes", "enabled": true, "rowSecurity": true, "bytesMax": 65535,
        "$permissions": ["read(\"any\")", "create(\"users\")", "update(\"users\")", "delete(\"users\")"],
        "columns": [
            { "key": "title", "type": "string", "status": "available", "error": "", "size": 64, "required": true, "array": false, "default": null, "encrypt": false },
            { "key": "count", "type": "double", "status": "available", "required": false, "min": 0.0, "max": 9.0, "default": 1.0 },
            { "key": "day", "type": "datetime", "status": "available", "required": false, "default": "2026-01-01T00:00:00.000+00:00" },
            { "key": "kind", "type": "string", "format": "enum", "status": "available", "elements": ["a", "b"], "required": false },
            { "key": "owner", "type": "relationship", "status": "available", "relatedTable": "people", "relationType": "manyToOne", "twoWay": true, "twoWayKey": "notes", "side": "parent" },
            { "key": "answers", "type": "relationship", "status": "available", "relatedTable": "replies", "relationType": "manyToOne", "twoWay": true, "twoWayKey": "note", "side": "child" }
        ],
        "indexes": [{ "key": "by_title", "type": "key", "status": "available", "columns": ["title"], "orders": ["ASC"] }]
    })
}

fn holds(server: &Server, tables: &[Value]) {
    let database = json!({ "total": 1, "databases": [{ "$id": "main", "name": "Main" }] });
    server.answers("GET /v1/tablesdb", 200, &database.to_string());
    let bucket = json!({
        "$id": "files", "enabled": true, "maximumFileSize": 500, "allowedFileExtensions": ["jpg", "png"], "antivirus": true
    });
    let buckets = json!({ "total": 1, "buckets": [bucket] });
    server.answers("GET /v1/storage/buckets", 200, &buckets.to_string());
    let tables = json!({ "total": tables.len(), "tables": tables });
    server.answers(TABLES, 200, &tables.to_string());
}

fn project(name: &str) -> Result<(Project, Server), Box<dyn Error>> {
    let project = Project::new(name, &APPWRITE_FILES)?;
    project.write(CONFIG, &stated().to_string())?;
    project.commit()?;
    let server = project.server()?;
    holds(&server, &[table()]);
    Ok((project, server))
}

fn drift(project: &Project, address: &str, more: &[&str]) -> Result<Told, Box<dyn Error>> {
    let mut command = command::program()?;
    command
        .args(["drift", "--endpoint", address])
        .args(more)
        .current_dir(&project.root)
        .env("APPWRITE_API_KEY", "PLANTEDKEY");
    let told = told(command)?;
    assert!(!told.all().contains("PLANTEDKEY"), "{}", told.all());
    Ok(told)
}

fn at(server: &Server) -> String {
    format!("http://localhost:{}/v1", server.port)
}

/// The table of the server with one place changed.
fn changed(place: &str, value: Value) -> Result<Value, Box<dyn Error>> {
    let mut table = table();
    *table.pointer_mut(place).ok_or(format!("no {place}"))? = value;
    Ok(table)
}

#[test]
fn the_same_tables_in_the_words_of_the_server_are_no_difference() -> Tested {
    let (project, server) = project("drift-same")?;
    let told = drift(&project, &at(&server), &["--strict"])?;
    told.says(
        0,
        &[
            "the project demo at http://localhost:",
            "holds the databases, tables, buckets",
            "Not compared: functions",
        ],
    );
    let asked = server.requests();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(asked.iter().all(|one| one.starts_with("GET ")), "{asked:?}");
    Ok(())
}

#[test]
fn each_change_that_a_push_left_out_is_named() -> Tested {
    let (project, server) = project("drift-differs")?;
    for (place, value, said) in [
        (
            "/columns/0/key",
            json!("titel"),
            "the column main.notes.title: live lacks it",
        ),
        (
            "/columns/0/type",
            json!("integer"),
            "main.notes.title: live has type \"integer\", the file \"string\"",
        ),
        (
            "/columns/0/size",
            json!(32),
            "main.notes.title: live has size 32, the file 64",
        ),
        (
            "/columns/1/max",
            json!(8.5),
            "main.notes.count: live has max 8.5, the file 9",
        ),
        (
            "/columns/2/status",
            json!("failed"),
            "main.notes.day: live calls it failed",
        ),
        (
            "/columns/3/elements",
            json!(["a"]),
            "main.notes.kind: live has elements",
        ),
        (
            "/columns/4/relatedTable",
            json!("pets"),
            "main.notes.owner: live has relatedTable \"pets\"",
        ),
        (
            "/columns/0/default",
            json!("x"),
            "main.notes.title: live has default \"x\", the file null",
        ),
        (
            "/columns/2/default",
            json!("2027-01-01T00:00:00Z"),
            "main.notes.day: live has default",
        ),
        (
            "/columns/2/default",
            json!("2026-01-01T01:00:00"),
            "main.notes.day: live has default",
        ),
        (
            "/columns/4/relationType",
            json!("oneToOne"),
            "main.notes.owner: live has relationType",
        ),
        (
            "/columns/4/twoWay",
            json!(false),
            "main.notes.owner: live has twoWay false",
        ),
        (
            "/columns/4/twoWayKey",
            json!("memos"),
            "main.notes.owner: live has twoWayKey \"memos\"",
        ),
        (
            "/indexes/0/columns",
            json!(["count"]),
            "the index main.notes.by_title: live has columns",
        ),
        (
            "/indexes",
            json!([]),
            "the index main.notes.by_title: live lacks it",
        ),
        (
            "/rowSecurity",
            json!(false),
            "the table main.notes: live has rowSecurity false",
        ),
        (
            "/$permissions",
            json!(["read(\"any\")"]),
            "the table main.notes: live has $permissions",
        ),
        (
            "/$id",
            json!("other"),
            "the table main.notes: live lacks it",
        ),
    ] {
        holds(&server, &[changed(place, value)?]);
        drift(&project, &at(&server), &[])?.says(1, &["differs from appwrite.config.json", said]);
    }
    holds(&server, &[table()]);
    server.answers(
        "GET /v1/storage/buckets",
        200,
        r#"{"total":0,"buckets":[]}"#,
    );
    drift(&project, &at(&server), &[])?.says(1, &["the bucket files: live lacks it"]);
    server.answers("GET /v1/tablesdb", 200, r#"{"total":0,"databases":[]}"#);
    drift(&project, &at(&server), &[])?.says(1, &["the database main: live lacks it"]);
    Ok(())
}

#[test]
fn a_removal_that_waits_is_told_and_stops_only_when_asked() -> Tested {
    let (project, server) = project("drift-more")?;
    let mut held = table();
    let columns = held.pointer_mut("/columns").and_then(Value::as_array_mut);
    let old = json!({ "key": "old\nname", "type": "string", "status": "available" });
    columns.ok_or("no columns")?.push(old);
    let mut other = table();
    other["$id"] = json!("spare");
    holds(&server, &[held, other]);
    let words = [
        "It holds more than the file",
        "the column main.notes.old",
        "the table main.spare",
    ];
    let told = drift(&project, &at(&server), &[])?;
    told.says(0, &words);
    assert!(!told.all().contains("old\nname"), "{}", told.all());
    drift(&project, &at(&server), &["--strict"])?.says(1, &words);
    Ok(())
}

#[test]
fn a_column_with_a_new_name_is_told_with_its_old_one() -> Tested {
    let (project, server) = project("drift-renamed")?;
    let text = stated().to_string().replace(
        r#""key":"title""#,
        r#""key":"heading","previousKey":"title""#,
    );
    project.write(CONFIG, &text)?;
    let told = drift(&project, &at(&server), &[])?;
    told.says(
        1,
        &["the column main.notes.heading: live still calls it title"],
    );
    assert!(!told.all().contains("holds more"), "{}", told.all());
    Ok(())
}

#[test]
fn a_list_that_comes_in_parts_is_read_to_its_end() -> Tested {
    let (project, server) = project("drift-pages")?;
    let mut other = table();
    other["$id"] = json!("spare");
    let part = |tables: Value| json!({ "total": 2, "tables": tables }).to_string();
    let from = |offset: usize| {
        let sign = |text: &str| {
            text.bytes()
                .map(|byte| format!("%{byte:02X}"))
                .collect::<String>()
        };
        let query = |method: &str, value: usize| {
            [
                &*sign("{\""),
                "method",
                &sign("\":\""),
                method,
                &sign("\",\""),
                "values",
                &sign("\":["),
                &value.to_string(),
                &sign("]}"),
            ]
            .concat()
        };
        format!(
            "{TABLES}?queries%5B0%5D={}&queries%5B1%5D={}",
            query("limit", 100),
            query("offset", offset)
        )
    };
    server.answers(TABLES, 200, &part(json!([])));
    server.answers(&from(0), 200, &part(json!([other])));
    drift(&project, &at(&server), &[])?.says(2, &["not known", "did not give its whole list"]);
    server.answers(&from(1), 200, &part(json!([table()])));
    drift(&project, &at(&server), &[])?.says(0, &["the table main.spare"]);
    Ok(())
}

#[test]
fn what_cannot_be_compared_is_never_called_the_same() -> Tested {
    let (project, server) = project("drift-unknown")?;
    let address = at(&server);
    for (status, body, said) in [
        (
            401,
            r#"{"message":"missing scopes ([\"tables.read\"])"}"#,
            "Next step: give the key the scopes",
        ),
        (
            404,
            r#"{"message":"Route not found, asked with PLANTEDKEY"}"#,
            "A server before Appwrite 1.8",
        ),
        (200, "<html>", "no JSON object"),
        (200, r#"{"tables":[]}"#, "gave no list of tables"),
        (302, "{}", "302"),
    ] {
        server.answers(TABLES, status, body);
        drift(&project, &address, &[])?.says(2, &["not known", said]);
    }
    server.requests();
    for (address, said) in [
        ("http://appwrite.example.com/v1", "not https"),
        ("https://name:word@appwrite.example.com/v1", "no address"),
        ("elsewhere", "no address"),
    ] {
        drift(&project, address, &[])?.says(2, &[said]);
    }
    for words in [
        &["--prune"][..],
        &["--project"],
        &["--project", "a", "--project", "b"],
    ] {
        drift(&project, &address, words)?.says(2, &["usage: hard-eng drift"]);
    }
    project.write(
        CONFIG,
        r#"{"projectId":"demo","buckets":[],"tables":{"notes":1}}"#,
    )?;
    drift(&project, &address, &[])?.says(2, &["tables is no list"]);
    project.write("other/appwrite.staging.config.json", "{}")?;
    drift(&project, &address, &[])?.says(2, &["more than one config file", "--config"]);
    let other = [
        "--config",
        "other/appwrite.staging.config.json",
        "--project",
        "demo",
    ];
    drift(&project, &address, &other)?.says(2, &["states no tables and no buckets"]);
    assert_eq!(server.requests(), [""; 0]);
    Ok(())
}

#[test]
fn a_file_with_databases_alone_is_compared_with_these_alone() -> Tested {
    let (project, server) = project("drift-databases")?;
    let file = |name: &str| format!(r#"{{"projectId":"demo","tablesDB":[{{"$id":"{name}"}}]}}"#);
    project.write(CONFIG, &file("main"))?;
    drift(&project, &at(&server), &["--strict"])?.says(0, &["holds the databases of"]);
    project.write(CONFIG, r#"{"projectId":"demo","tables":[]}"#)?;
    drift(&project, &at(&server), &["--strict"])?.says(1, &["the database main"]);
    project.write(CONFIG, &file("second"))?;
    drift(&project, &at(&server), &[])?.says(1, &["the database second: live lacks it"]);
    let sound = r#"{"$id":"main","name":"Main","enabled":false}"#;
    let held = format!(r#"{{"total":1,"databases":[{sound}]}}"#);
    server.answers("GET /v1/tablesdb", 200, &held);
    project.write(
        CONFIG,
        r#"{"projectId":"demo","tablesDB":[{"$id":"main","enabled":true}]}"#,
    )?;
    drift(&project, &at(&server), &[])?.says(1, &["the database main: live has enabled false"]);
    Ok(())
}

#[test]
fn a_local_stack_with_the_tables_of_an_older_start_runs_no_tests() -> Tested {
    let (project, server) = project("drift-stack")?;
    let run = || -> Result<(Told, String), Box<dyn Error>> {
        Ok((project.stack(&PROGRAM)?, project.log()))
    };
    let (told, log) = run()?;
    told.says(7, &[]);
    assert!(!told.all().contains("note"), "{}", told.all());
    assert!(log.contains("program"), "{log}");
    holds(&server, &[changed("/columns/0/type", json!("integer"))?]);
    let (told, log) = run()?;
    told.says(
        1,
        &[
            "main.notes.title: live has type",
            "Next step: `docker compose -p he-repo-",
            "down --volumes",
        ],
    );
    assert!(!log.contains("program"), "{log}");
    holds(
        &server,
        &[changed("/columns/4/relationType", json!("oneToOne"))?],
    );
    let (told, _) = run()?;
    told.says(1, &["main.notes.owner: live has relationType"]);
    holds(&server, &[changed("/columns/0/size", json!(32))?]);
    let (told, _) = run()?;
    told.says(7, &["note", "main.notes.title: live has size 32"]);
    server.answers(TABLES, 404, "{}");
    let (told, _) = run()?;
    told.says(7, &["note: the tables were not compared"]);
    Ok(())
}
