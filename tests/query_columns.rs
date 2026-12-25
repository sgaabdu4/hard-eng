mod bare;
mod command;
mod scratch;

use bare::{Project, Tested};
use std::error::Error;
use std::fs;

const CONFIG: &str = "appwrite.config.json";
const TABLES: &str = r#"{"projectId": "demo", "tables": [
  {"$id": "orders", "columns": [{"key": "status"}, {"key": "customer"}]},
  {"$id": "people", "columns": [{"key": "fullName"}]}
]}"#;

/// The findings as `file:line rule`, with the name that the job tells beside it.
fn found(project: &Project) -> Result<Vec<String>, Box<dyn Error>> {
    let said = project.check()?;
    let notes: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("own-rules: ") && line.contains("Query."))
        .collect();
    let places = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)") && line.contains(" query-"));
    Ok(places
        .map(|line| {
            let place = line.split(": ").next().unwrap_or_default();
            let at = place.split(' ').next().unwrap_or_default();
            let told = notes.iter().find(|note| note.contains(&format!("{at}: ")));
            let name = told.and_then(|note| note.split('`').nth(1));
            format!("{place} {}", name.unwrap_or("not told"))
        })
        .collect())
}

fn project(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
    let config = [(CONFIG, TABLES)];
    Project::new(name, &[&config, files].concat())
}

#[test]
fn a_query_of_a_column_that_no_table_holds_is_refused() -> Tested {
    let project = project("query-unknown", &[])?;
    let (ts, dart) = ("src/orders.ts", "lib/orders.dart");
    for (file, text, name) in [
        (ts, "Query.equal('state', ['open']);", "state"),
        (ts, "sdk.Query.orderDesc(\"createdOn\");", "createdOn"),
        (ts, "Query.select(['$id', 'status', 'total']);", "total"),
        (ts, "Query.select([FIRST, 'total']);", "total"),
        (ts, "Query\n    .equal(\n 'state',\n [1]);", "state"),
        ("web/a.js", "Query.search('state', 'a');", "state"),
        (
            "web/a.jsx",
            "const a = <b>{f(Query.isNull('state'))}</b>;",
            "state",
        ),
        (dart, "final a = Query.equal('\\$owner', ['a']);", "$owner"),
        (dart, "final a = Query.equal(r'$owner', ['a']);", "$owner"),
        (
            dart,
            "final a = Query.lessThan('dueOn', now.toIso8601String());",
            "dueOn",
        ),
        // The grammar does not read this file in full.
        (
            dart,
            "final a = Query.equal('state', 1);\nfinal b = ((;\n",
            "state",
        ),
    ] {
        project.clean()?;
        project.write(file, &format!("{text}\n"))?;
        let wanted = format!("{file}:1 query-unknown-column {name}");
        assert_eq!(found(&project)?, [wanted], "{text}");
    }
    Ok(())
}

#[test]
fn a_query_that_the_tables_hold_or_that_cannot_be_read_passes() -> Tested {
    let project = project("query-known", &[])?;
    let (ts, dart) = ("src/orders.ts", "lib/orders.dart");
    for (file, text) in [
        (
            ts,
            "Query.equal('status', ['open']); Query.select(['*', '$id', 'fullName', 'customer.*']);",
        ),
        (
            ts,
            "Query.equal(field, ['open']); Query.limit(5); Query.cursorAfter('state');",
        ),
        (
            ts,
            "Query.equal('state' + kind, ['open']); MyQuery.equal('state', 1);",
        ),
        (
            ts,
            "const code = \"Query.equal('state', ['open'])\"; // Query.equal('state', 1)",
        ),
        (
            ts,
            "const users = new Users(client);\nusers.list([Query.contains('labels', ['staff'])]);",
        ),
        (dart, "final a = Query.equal('$column', ['open']);"),
        (
            dart,
            "final a = await users.listMemberships(queries: [Query.equal('labels', 1)]);",
        ),
        ("src/orders.test.ts", "Query.equal('state', ['open']);"),
        (
            "test/orders.dart",
            "final a = Query.equal('state', ['open']);",
        ),
    ] {
        project.clean()?;
        project.write(file, &format!("{text}\n"))?;
        assert!(found(&project)?.is_empty(), "{file} {text}");
    }
    project.write(CONFIG, "{\"projectId\": \"demo\"}\n")?;
    project.write(ts, "Query.equal('state', 1);\n")?;
    assert!(found(&project)?.is_empty(), "no table is known");
    Ok(())
}

#[test]
fn a_query_that_is_longer_than_the_service_takes_is_refused() -> Tested {
    let project = project("query-long", &[])?;
    for (count, wanted) in [(90, vec![]), (100, vec!["src/a.ts:1 query-too-long $id"])] {
        let ids: Vec<String> = (0..count).map(|at| format!("'{at:040}'")).collect();
        project.write(
            "src/a.ts",
            &format!("Query.equal('$id', [{}]);\n", ids.join(", ")),
        )?;
        assert_eq!(found(&project)?, wanted);
    }
    Ok(())
}

#[test]
fn a_column_that_is_taken_away_stops_while_code_asks_for_it() -> Tested {
    let mut project = project(
        "query-removed",
        &[
            ("src/a.ts", "export const a = Query.equal('customer', 1);\n"),
            ("src/old.ts", "export const a = Query.equal('state', 1);\n"),
        ],
    )?;
    let less = TABLES.replace(", {\"key\": \"customer\"}", "");
    project.write(CONFIG, &less)?;
    let removed = "src/a.ts:1 query-unknown-column customer";
    assert_eq!(found(&project)?, [removed]);
    project.write("src/a.ts", "export const a = Query.equal('status', 1);\n")?;
    assert!(found(&project)?.is_empty());
    project.commit()?;
    // An old fault stays old when its line changes or its file moves, and a second one is new.
    fs::remove_file(project.root.join("src/old.ts"))?;
    project.write(
        "src/moved.ts",
        "\nexport const b = Query.equal('state', 2);\n",
    )?;
    assert!(found(&project)?.is_empty());
    project.write(
        "src/moved.ts",
        "export const b = Query.equal('state', 2);\nexport const c = Query.equal('stage', 2);\n",
    )?;
    let second = "src/moved.ts:2 query-unknown-column stage";
    assert_eq!(found(&project)?, [second]);
    Ok(())
}
