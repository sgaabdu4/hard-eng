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

const TYPES_FILE: &str = "src/database.types.ts";
const TYPES: &str = r#"export type Json = string | { [key: string]: Json | undefined }

export type Database = {
  __InternalSupabase: { PostgrestVersion: "13.0.4" }
  public: {
    Tables: {
      orders: {
        Row: { id: string; status: string; "first name": string | null }
        Insert: { id?: string; draft?: string }
        Relationships: []
      }
      people: {
        Row: {
          id: string
          fullName: string
        }
      }
    }
    Views: {
      open_orders: { Row: { id: string | null } }
    }
    Enums: { [_ in never]: never }
  }
}
"#;

/// The findings as `file:line rule`, with the name that the job tells beside it.
fn found(project: &Project) -> Result<Vec<String>, Box<dyn Error>> {
    let said = project.check()?;
    let notes: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("own-rules: "))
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

fn sorted(mut findings: Vec<String>) -> Vec<String> {
    findings.sort();
    findings
}

fn project(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
    let config = [(CONFIG, TABLES)];
    Project::new(name, &[&config, files].concat())
}

#[test]
fn a_query_of_a_column_that_no_table_holds_is_refused() -> Tested {
    let project = project("query-unknown", &[])?;
    let (ts, dart) = ("src/orders@.ts", "lib/orders@.dart");
    let rows = [
        (ts, "Query.equal('state', ['open']);", "state"),
        (ts, "sdk.Query.orderDesc(\"createdOn\");", "createdOn"),
        (ts, "Query.select(['$id', 'status', 'total']);", "total"),
        (ts, "Query.select([FIRST, 'total']);", "total"),
        (ts, "Query\n    .equal(\n 'state',\n [1]);", "state"),
        ("web/a@.js", "Query.search('state', 'a');", "state"),
        (
            "web/a@.jsx",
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
        // A comment is no part of the query.
        (ts, "Query.select(['customer', /* c */ 'state']);", "state"),
        (ts, "Query.select(['status', // a, b\n 'state']);", "state"),
        (ts, "Query.equal(/* column */ 'state', 1);", "state"),
        (dart, "final a = Query.equal('state' /* c */, 1);", "state"),
        // The grammar does not read this file in full.
        (
            dart,
            "final a = Query.equal('state', 1);\nfinal b = ((;\n",
            "state",
        ),
    ];
    let mut wanted = Vec::new();
    for (at, (file, text, name)) in rows.iter().enumerate() {
        let file = file.replace('@', &at.to_string());
        project.write(&file, &format!("{text}\n"))?;
        wanted.push(format!("{file}:1 query-unknown-column {name}"));
    }
    assert_eq!(sorted(found(&project)?), sorted(wanted));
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
        (
            ts,
            "Query.select([\n 'status', // was 'state', 'kind'\n 'customer',\n]);",
        ),
        (
            dart,
            "final a = Query.select([\n 'status', /* 'state', */ 'customer']);",
        ),
        (ts, "Query.select(['sta' + 'tus', 'customer']);"),
        (dart, "final a = Query.select(['sta' 'tus', 'customer']);"),
        (
            "src/made.ts",
            "// Code generated by a tool. DO NOT EDIT.\nQuery.equal('state', 1);",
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

#[test]
fn an_old_query_stops_nothing_when_the_first_tables_come() -> Tested {
    let old = ("src/old.ts", "export const a = Query.equal('state', 1);\n");
    for (name, config, files) in [
        ("query-first-config", CONFIG, vec![old]),
        (
            "query-first-tables",
            CONFIG,
            vec![old, (CONFIG, "{\"projectId\": \"demo\"}\n")],
        ),
        ("query-first-other-name", "appwrite.json", vec![old]),
    ] {
        let project = Project::new(name, &files)?;
        project.write(config, TABLES)?;
        assert!(found(&project)?.is_empty(), "{name}");
        project.write("src/new.ts", "export const b = Query.equal('stage', 1);\n")?;
        let new = "src/new.ts:1 query-unknown-column stage";
        assert_eq!(found(&project)?, [new], "{name}");
    }
    Ok(())
}

fn typed(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
    let types = [(TYPES_FILE, TYPES)];
    Project::new(name, &[&types, files].concat())
}

#[test]
fn a_query_of_a_table_or_column_that_the_generated_types_lack_is_refused() -> Tested {
    let project = typed("query-typed-unknown", &[])?;
    let rows = [
        ("supabase.from('order').select('id');", 1, "table", "order"),
        ("this.db.from('state');", 1, "table", "state"),
        (
            "db.from('orders').select('id, colour');",
            1,
            "column",
            "colour",
        ),
        (
            "db.from('orders').select('id, label:state');",
            1,
            "column",
            "state",
        ),
        (
            "db.from('orders').select('id, state::text');",
            1,
            "column",
            "state",
        ),
        (
            "db.from('orders').select('meta->kind');",
            1,
            "column",
            "meta",
        ),
        (
            "db.from('orders').select('id, people(id), total');",
            1,
            "column",
            "total",
        ),
        // The line is that of the name.
        (
            "db.from('orders').delete().eq(\n  'state',\n  1,\n);",
            2,
            "column",
            "state",
        ),
        // Only what a row gives can be asked for.
        ("db.from('orders').select('draft');", 1, "column", "draft"),
        (
            "db.from('open_orders').select('status');",
            1,
            "column",
            "status",
        ),
        (
            "const { data } = await db\n  .from(\"orders\")\n  .select(\"id\") // all\n  .eq(\"state\", 1);",
            4,
            "column",
            "state",
        ),
        (
            "db.from('orders').insert({}).select('id').order('at');",
            1,
            "column",
            "at",
        ),
        (
            "db.from('orders').select('id').not('state', 'is', null);",
            1,
            "column",
            "state",
        ),
        (
            "db.from('orders').delete().in(/* c */ 'state', []);",
            1,
            "column",
            "state",
        ),
    ];
    let mut wanted = Vec::new();
    for (at, (text, line, rule, name)) in rows.iter().enumerate() {
        let file = format!("src/orders{at}.ts");
        project.write(&file, &format!("{text}\n"))?;
        wanted.push(format!("{file}:{line} query-unknown-{rule} {name}"));
    }
    assert_eq!(sorted(found(&project)?), sorted(wanted));
    Ok(())
}

#[test]
fn a_query_that_the_generated_types_hold_or_that_cannot_be_read_passes() -> Tested {
    let project = typed("query-typed-known", &[])?;
    let rows = [
        "db.from('orders').select('id, label:status, people(name), buyer:people!inner(age)').eq('status', 1).order('id');",
        "db.from('orders').select('*, count()').eq('people.name', 'x');",
        "db.from('open_orders').select('id');",
        "db.from('orders').select('id, people(fullName)').order('fullName', { referencedTable: 'people' });",
        "db.from('orders').select(FIELDS).eq(field, 1); db.from(table).select('state');",
        "db.from('orders').select('sta' + 'te'); db.from('ord' + kind);",
        "db.storage.from('photos').upload(path, file); Buffer.from('text'); Array.from('abc');",
        "client.schema('other').from('things').select('state');",
        // A filter for the rows that have an embedded one.
        "db.from('orders').select('*, people(*)').not('people', 'is', null);",
        "db.from('orders').select('id, buyer:people!inner(id)').is('buyer', null).eq('people', 1);",
        "db.from('orders').select(FIELDS).not('people', 'is', null);",
        "db.from('orders').select('count'); db.from('orders').select('total:count', { head: true });",
        "db.from('orders').select('id').order('fullName', options);",
        "const bucket = db.storage; bucket.from('avatars').list(); storageClient.from('avatars').upload(path, file);",
        "const api = db.schema('private'); api.from('jobs').select('at');",
        "const api = createClient(url, key, { db: { schema: 'private' } }); api.from('jobs').select('at');",
        "class Jobs { api = db.schema(NAME); all() { return this.api.from('jobs').select('at'); } }",
        "const code = \"db.from('order')\"; // db.from('order')",
        "const { data } = await db.from('orders').select('id')\nconst on = list.contains('active')\nconst b = rows.filter('open')",
        "const names = (await db.from('orders').select('id')).data.filter('open');",
    ];
    for (at, text) in rows.iter().enumerate() {
        project.write(&format!("src/orders{at}.ts"), &format!("{text}\n"))?;
    }
    assert_eq!(found(&project)?, Vec::<String>::new());
    project.clean()?;
    project.write("src/orders.test.ts", "db.from('order');\n")?;
    assert!(found(&project)?.is_empty(), "a test");
    fs::remove_file(project.root.join(TYPES_FILE))?;
    project.write("src/orders.ts", "db.from('order');\n")?;
    assert!(found(&project)?.is_empty(), "no table is known");
    Ok(())
}

#[test]
fn a_query_beside_a_form_that_passes_is_still_refused() -> Tested {
    let project = typed("query-typed-beside", &[])?;
    let file = "src/orders.ts";
    for (text, rule, name) in [
        (
            "db.from('orders').select('id, people(*)').not('person', 'is', null);",
            "column",
            "person",
        ),
        (
            "db.from('orders').select('id').not('people', 'is', null);",
            "column",
            "people",
        ),
        (
            "db.from('orders').select('id').eq('count', 1);",
            "column",
            "count",
        ),
        ("db.from('order').upsert({});", "table", "order"),
        ("const all = db.from('order');", "table", "order"),
        (
            "const api = db.schema('public'); api.from('jobs').select('id');",
            "table",
            "jobs",
        ),
        (
            "const api = db.schema('private'); db.from('jobs').select('id');",
            "table",
            "jobs",
        ),
    ] {
        project.clean()?;
        project.write(file, &format!("{text}\n"))?;
        let wanted = format!("{file}:1 query-unknown-{rule} {name}");
        assert_eq!(found(&project)?, [wanted], "{text}");
    }
    Ok(())
}

#[test]
fn new_types_stop_the_code_that_asks_for_what_they_lost() -> Tested {
    let query = "export const a = db.from('people').select('fullName');\n";
    let old = ("src/old.ts", "export const a = db.from('order');\n");
    let project = typed("query-typed-removed", &[("src/a.ts", query), old])?;
    project.write(
        TYPES_FILE,
        &TYPES.replace("fullName: string", "name: string"),
    )?;
    let removed = "src/a.ts:1 query-unknown-column fullName";
    assert_eq!(found(&project)?, [removed]);
    project.write(
        TYPES_FILE,
        &TYPES.replace("      people: {", "      persons: {"),
    )?;
    assert_eq!(found(&project)?, ["src/a.ts:1 query-unknown-table people"]);
    project.clean()?;
    project.write("src/old.ts", &format!("// A line.\n{}", old.1))?;
    assert!(found(&project)?.is_empty(), "an old query");
    // The first types of a project make no query new, and neither does a move of them.
    let first = Project::new("query-typed-first", &[old])?;
    first.write(TYPES_FILE, TYPES)?;
    assert!(found(&first)?.is_empty(), "the first types");
    project.clean()?;
    fs::remove_file(project.root.join(TYPES_FILE))?;
    project.write("src/types/db.ts", TYPES)?;
    assert!(found(&project)?.is_empty(), "moved types");
    project.write("src/new.ts", "db.from('stage');\n")?;
    assert_eq!(found(&project)?, ["src/new.ts:1 query-unknown-table stage"]);
    Ok(())
}
