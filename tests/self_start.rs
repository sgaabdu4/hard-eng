mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const CONFIG: &str = "appwrite.json";
const RULE: &str = "self-starting-function: the function writes to a source of its own events, so each write starts it again. Write to a source that they do not watch (own-rules)";
const OLD: &str = "own-rules: 1 old finding on lines that this change does not touch";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

/// A project with good settings of each environment, so that only the functions can be wrong.
fn project(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    put(
        &repo,
        "environments/local.json",
        r#"{"sentry": {"dsn": null, "environment": "local"}}"#,
    )?;
    put(
        &repo,
        "environments/production.json",
        r#"{"sentry": {"dsn": "https://abc456@o1.ingest.sentry.io/12", "environment": "production"}}"#,
    )?;
    Ok(repo)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// The config of functions that each have the folder `functions/<name>`.
fn config(functions: &[(&str, &[&str])]) -> String {
    let all: Vec<String> = functions
        .iter()
        .map(|(name, events)| {
            let events: Vec<String> = events.iter().map(|one| format!("\"{one}\"")).collect();
            format!(
                "{{\"$id\": \"{name}\", \"path\": \"functions/{name}\", \"events\": [{}]}}",
                events.join(", ")
            )
        })
        .collect();
    format!("{{\"functions\": [{}]}}\n", all.join(",\n"))
}

fn found(place: &str) -> String {
    format!("{place} {RULE}")
}

fn writes(file: &str, function: &str, method: &str, event: &str) -> String {
    format!("own-rules: {file}: function `{function}` writes with `{method}` and runs on `{event}`")
}

fn old(file: &str, function: &str, method: &str, event: &str) -> String {
    let named = writes(file, function, method, event);
    format!("{named}, so each write starts it again. It does not stop this change")
}

fn not_known(file: &str, function: &str) -> String {
    format!(
        "own-rules: {file}: not known if function `{function}` writes to the source of its own event"
    )
}

type Said = (Vec<String>, Vec<String>, Option<Outcome>);

/// The finding lines and the other lines of the job, each sorted.
fn said(repo: &Repo) -> Result<Said, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let mut findings: Vec<String> = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)"))
        .map(str::to_owned)
        .collect();
    let mut notes: Vec<String> = said
        .lines()
        .filter(|line| line.starts_with("own-rules: "))
        .map(str::to_owned)
        .collect();
    findings.sort();
    notes.sort();
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    Ok((findings, notes, record.map(|it| it.result)))
}

fn assert_said(repo: &Repo, places: &[&str], notes: &[String]) -> Fine {
    let mut wanted: Vec<String> = places.iter().map(|place| found(place)).collect();
    wanted.sort();
    let mut notes = notes.to_vec();
    notes.sort();
    let outcome = if places.is_empty() {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(said(repo)?, (wanted, notes, Some(outcome)));
    Ok(())
}

const ON_POSTS: &str = "databases.main.collections.posts.documents.*.create";
const ON_ROWS: &str = "tablesdb.main.tables.posts.rows.*.update";
const ON_MEDIA: &str = "buckets.media.files.*.create";

#[test]
fn a_write_to_the_own_source_is_found_in_each_language() -> Fine {
    let repo = project("self-languages")?;
    let all = [
        ("js", &[ON_POSTS][..]),
        ("ts", &[ON_ROWS][..]),
        ("dart", &[ON_MEDIA][..]),
        ("py", &[ON_ROWS][..]),
    ];
    put(&repo, CONFIG, &config(&all))?;
    put(
        &repo,
        "functions/js/src/main.js",
        "export default ({ databases }) => {\n  databases.createDocument('main', 'posts', 'a', {});\n  databases.createDocument({ databaseId: 'main', collectionId: 'posts' });\n  databases.createDocument('main', 'state', 'a', {});\n  databases.createDocument({ databaseId: 'other', collectionId: 'posts' });\n};\n",
    )?;
    put(
        &repo,
        "functions/ts/src/ids.ts",
        "export const DB = 'main';\nexport const Tables = { posts: 'posts', state: 'state' } as const;\n",
    )?;
    put(
        &repo,
        "functions/ts/src/main.ts",
        "import { DB, Tables } from './ids';\nexport default (tables: any) => {\n  tables.updateRow({ databaseId: DB, tableId: Tables.posts, rowId: 'a' });\n  tables.updateRow(DB!, Tables.posts as string, 'a');\n  tables.updateRow({ databaseId: DB, tableId: Tables.state, rowId: 'a' });\n  tables?.updateRows<object>(`main`, 'posts', []);\n};\n",
    )?;
    put(
        &repo,
        "functions/dart/lib/main.dart",
        "class Ids {\n  static const media = 'media';\n  static const state = 'state';\n}\n\nFuture main(context, storage) async {\n  await storage.createFile(bucketId: Ids.media, fileId: 'a');\n  storage.createFile(bucketId: Ids.state, fileId: 'a');\n  storage.updateFile(bucketId: Ids.media, fileId: 'a');\n}\n",
    )?;
    put(
        &repo,
        "functions/py/src/main.py",
        "DB = 'main'\n\n\nclass Ids:\n    posts = 'posts'\n\n\ndef main(context, tables):\n    tables.update_row(DB, Ids.posts, 'a', {})\n    tables.increment_row_column(database_id=DB, table_id=Ids.posts, row_id='a', column='n')\n    tables.update_row(DB, 'state', 'a', {})\n",
    )?;
    let js = "functions/js/src/main.js";
    let ts = "functions/ts/src/main.ts";
    let dart = "functions/dart/lib/main.dart";
    let py = "functions/py/src/main.py";
    let places = [
        format!("{js}:2"),
        format!("{js}:3"),
        format!("{ts}:3"),
        format!("{ts}:4"),
        format!("{ts}:6"),
        format!("{dart}:7"),
        format!("{py}:9"),
        format!("{py}:10"),
    ];
    let places: Vec<&str> = places.iter().map(String::as_str).collect();
    assert_said(
        &repo,
        &places,
        &[
            writes(dart, "dart", "createFile", ON_MEDIA),
            writes(js, "js", "createDocument", ON_POSTS),
            writes(js, "js", "createDocument", ON_POSTS),
            writes(py, "py", "update_row", ON_ROWS),
            writes(py, "py", "increment_row_column", ON_ROWS),
            writes(ts, "ts", "updateRow", ON_ROWS),
            writes(ts, "ts", "updateRow", ON_ROWS),
            writes(ts, "ts", "updateRows", ON_ROWS),
        ],
    )
}

/// One function for each event, which all run the same code.
fn each_event(repo: &Repo, events: &[&str], code: &str) -> Fine {
    let names: Vec<String> = (0..events.len()).map(|at| format!("f{at}")).collect();
    let all: Vec<(&str, Vec<&str>)> = names
        .iter()
        .zip(events)
        .map(|(name, event)| (name.as_str(), vec![*event]))
        .collect();
    let all: Vec<(&str, &[&str])> = all.iter().map(|(n, e)| (*n, e.as_slice())).collect();
    put(repo, CONFIG, &config(&all))?;
    for name in &names {
        put(repo, &format!("functions/{name}/main.js"), code)?;
    }
    Ok(())
}

#[test]
fn each_form_of_an_event_that_a_write_fires_is_found() -> Fine {
    let repo = project("self-forms")?;
    let events = [
        "databases.main.collections.posts.documents.*",
        "databases.main.collections.posts.documents",
        "databases.main.collections.posts",
        "databases.main",
        "databases.*",
        "databases.*.collections.*.documents.*.create",
        "tablesdb.main.tables.posts.rows.*.create",
        "tablesdb.*.tables.posts",
        "databases.main.collections.posts.documents.a.create",
    ];
    let code = "export default (db) => db.createDocument('main', 'posts', 'a', {});\n";
    each_event(&repo, &events, code)?;
    let files: Vec<String> = (0..events.len())
        .map(|at| format!("functions/f{at}/main.js"))
        .collect();
    let places: Vec<String> = files.iter().map(|file| format!("{file}:1")).collect();
    let places: Vec<&str> = places.iter().map(String::as_str).collect();
    let notes: Vec<String> = events
        .iter()
        .enumerate()
        .map(|(at, event)| writes(&files[at], &format!("f{at}"), "createDocument", event))
        .collect();
    assert_said(&repo, &places, &notes)?;

    let buckets = ["buckets.media.files.*", "buckets.media", "buckets.*"];
    let code = "export default (storage) => storage.createFile('media', 'a', file);\n";
    each_event(&repo, &buckets, code)?;
    let notes: Vec<String> = buckets
        .iter()
        .enumerate()
        .map(|(at, event)| {
            writes(
                &format!("functions/f{at}/main.js"),
                &format!("f{at}"),
                "createFile",
                event,
            )
        })
        .collect();
    assert_said(&repo, &places[..3], &notes)
}

#[test]
fn an_event_that_no_write_fires_passes_and_an_unknown_form_is_named() -> Fine {
    let repo = project("self-other-forms")?;
    let events = [
        "databases.other.collections.posts.documents.*",
        "databases.main.collections.state.documents.*",
        "databases.main.create",
        "databases.main.collections.posts.update",
        "databases.*.collections.*.attributes.*.create",
        "buckets.*.files.*.create",
        "users.*.create",
        "databases.main.collections.posts.documents.b.create",
        "databases.main.collections.posts.documents.*.create.title",
        "nightly.tick",
    ];
    let code = "export default (db) => db.createDocument('main', 'posts', 'a', {});\n";
    each_event(&repo, &events, code)?;
    let unread = |at: usize| {
        format!(
            "own-rules: appwrite.json: function `f{at}` has the event `{}`, and its form is not understood",
            events[at]
        )
    };
    assert_said(&repo, &[], &[unread(8), unread(9)])
}

#[test]
fn each_action_of_an_event_takes_only_the_writes_that_fire_it() -> Fine {
    let repo = project("self-pairs")?;
    let code = "export default (t) => {\n  t.createRow('main', 'posts', 'a');\n  t.updateRow('main', 'posts', 'a');\n  t.upsertRow('main', 'posts', 'a');\n  t.decrementRowColumn('main', 'posts', 'a');\n  t.deleteRow('main', 'posts', 'a');\n};\n";
    let pairs = [
        ("create", &[2][..]),
        ("update", &[3, 5][..]),
        ("upsert", &[4][..]),
        ("delete", &[6][..]),
        ("*", &[2, 3, 4, 5, 6][..]),
    ];
    for (action, lines) in pairs {
        let event = format!("tablesdb.main.tables.posts.rows.*.{action}");
        each_event(&repo, &[&event], code)?;
        let places: Vec<String> = lines
            .iter()
            .map(|line| format!("functions/f0/main.js:{line}"))
            .collect();
        let places: Vec<&str> = places.iter().map(String::as_str).collect();
        let (found, _, _) = said(&repo)?;
        let wanted: Vec<String> = places.iter().map(|place| self::found(place)).collect();
        assert_eq!(found, wanted, "{action}");
    }
    Ok(())
}

#[test]
fn a_target_that_the_code_does_not_tell_is_named_and_passes() -> Fine {
    let repo = project("self-unknown")?;
    let all = [
        ("body", &[ON_ROWS][..]),
        ("twice", &[ON_ROWS][..]),
        ("opaque", &["tablesdb.*.tables.*.rows.*"][..]),
        ("any", &["tablesdb.*.tables.*.rows.*.update"][..]),
        ("far", &[ON_ROWS][..]),
    ];
    put(&repo, CONFIG, &config(&all))?;
    put(
        &repo,
        "functions/body/main.js",
        "export default ({ req, tables }) => {\n  const { table } = req.body;\n  tables.updateRow('main', table, 'a');\n  tables.updateRow({ ...req.body });\n};\n",
    )?;
    put(&repo, "functions/twice/a.js", "export const T = 'posts';\n")?;
    put(&repo, "functions/twice/b.js", "export const T = 'state';\n")?;
    put(
        &repo,
        "functions/twice/main.js",
        "import { T } from './a';\nexport default (tables) => tables.updateRow('main', T, 'a');\n",
    )?;
    put(
        &repo,
        "functions/opaque/main.js",
        "export default (repo, change) => {\n  repo.updateRow(change);\n  updateRow('main', 'posts');\n};\n",
    )?;
    put(
        &repo,
        "functions/any/main.js",
        "export default ({ req, tables }) => tables.updateRow(req.db, req.table, 'a');\n",
    )?;
    put(
        &repo,
        "functions/far/main.js",
        "export default ({ req, tables }) => tables.updateRow(req.db, 'state', 'a');\n",
    )?;
    assert_said(
        &repo,
        &["functions/any/main.js:1"],
        &[
            writes(
                "functions/any/main.js",
                "any",
                "updateRow",
                "tablesdb.*.tables.*.rows.*.update",
            ),
            not_known("functions/body/main.js", "body"),
            not_known("functions/opaque/main.js", "opaque"),
            not_known("functions/twice/main.js", "twice"),
        ],
    )
}

#[test]
fn a_function_that_writes_the_source_of_another_function_passes() -> Fine {
    let repo = project("self-two")?;
    let other = "databases.main.collections.state.documents.*";
    put(
        &repo,
        CONFIG,
        &config(&[("a", &[ON_POSTS]), ("b", &[other])]),
    )?;
    let code = "export default (db) => db.createDocument('main', 'state', 'a', {});\n";
    put(&repo, "functions/a/main.js", code)?;
    put(
        &repo,
        "functions/b/main.js",
        "export default (db) => db.createDocument('main', 'log', 'a', {});\n",
    )?;
    assert_said(&repo, &[], &[])
}

#[test]
fn tests_generated_files_and_installed_modules_are_not_read() -> Fine {
    let repo = project("self-left-out")?;
    put(&repo, CONFIG, &config(&[("a", &[ON_POSTS])]))?;
    let code = "export default (db) => db.createDocument('main', 'posts', 'a', {});\n";
    put(&repo, "functions/a/main.test.js", code)?;
    put(&repo, "functions/a/test/fake.js", code)?;
    put(&repo, "functions/a/node_modules/sdk/index.js", code)?;
    put(
        &repo,
        "functions/a/made.js",
        &format!("// @generated\n{code}"),
    )?;
    put(&repo, "functions/a/main.js", "export default () => 1;\n")?;
    let made = "own-rules: 1 file not judged, written by a tool: functions/a/made.js";
    assert_said(&repo, &[], &[made.to_owned()])
}

#[test]
fn an_old_write_is_named_and_a_new_event_makes_it_new() -> Fine {
    let mut repo = project("self-old")?;
    let file = "functions/a/main.js";
    let code = "export default (t) => {\n  t.updateRow('main', 'posts', 'a');\n  t.createRow('main', 'state', 'a');\n};\n";
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS])]))?;
    put(&repo, file, code)?;
    commit(&mut repo)?;
    repo.append(file, "// later\n")?;
    let told = old(file, "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), told.clone()])?;

    repo.edit(file, |text| {
        text.replace("'a');\n  t.create", "'b');\n  t.create")
    })?;
    let place = format!("{file}:2");
    let note = writes(file, "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[&place], std::slice::from_ref(&note))?;

    put(&repo, file, code)?;
    git(&repo.root, &["mv", file, "functions/a/run.js"])?;
    let moved = old("functions/a/run.js", "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), moved])?;
    git(&repo.root, &["mv", "functions/a/run.js", file])?;

    let state = "tablesdb.main.tables.state.rows.*.create";
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS, state])]))?;
    let place = format!("{file}:3");
    let new = writes(file, "a", "createRow", state);
    assert_said(&repo, &[&place], &[new, OLD.to_owned(), told])
}

#[test]
fn a_function_folder_that_the_change_does_not_touch_is_not_judged() -> Fine {
    let mut repo = project("self-outside")?;
    let code = "export default (t) => t.updateRow('main', 'posts', 'a');\n";
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS]), ("b", &[])]))?;
    put(&repo, "functions/a/main.js", code)?;
    commit(&mut repo)?;
    put(&repo, "functions/b/main.js", code)?;
    assert_said(&repo, &[], &[])?;
    put(
        &repo,
        "functions/a/more.js",
        "export default (t) => t.updateRow('main', 'state', 'a');\n",
    )?;
    let told = old("functions/a/main.js", "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), told])
}

#[test]
fn a_name_counts_when_one_constant_with_a_literal_holds_it() -> Fine {
    let repo = project("self-constants")?;
    let event = "databases.main.collections.posts.documents.*.create";
    let functions = [("ts", event), ("js", event), ("dart", event), ("py", event)];
    let listed: Vec<String> = functions
        .iter()
        .map(|(name, event)| {
            format!(
                "{{\"$id\": \"{name}\", \"path\": \"./fn/{name}/\", \"events\": [\"{event}\"]}}"
            )
        })
        .collect();
    let config = format!("{{\"functions\": [{}]}}\n", listed.join(", "));
    put(&repo, "backend/appwrite.config.json", &config)?;
    put(
        &repo,
        "backend/fn/ts/main.ts",
        "enum Db { main = 'main' }\nclass Ids { static readonly posts = 'posts'; }\nexport default async (db: any) => {\n  await db.createDocument<object>(Db.main, Ids.posts, 'a', {});\n};\n",
    )?;
    put(
        &repo,
        "backend/fn/js/main.js",
        "const { Client } = require('node-appwrite');\nconst table = 'posts';\nconst row = 'posts';\nexport default (db, rows, { env }) => {\n  const main = 'main';\n  db.createDocument(main, table, 'a', {});\n  for (const row of rows) db.createDocument(main, row, 'a', {});\n};\nexport const other = ({ first, main: x }, id = row) => first;\n",
    )?;
    put(
        &repo,
        "backend/fn/dart/main.dart",
        "final posts = 'posts';\n\nvoid main(databases) {\n  const db = 'main';\n  databases.createDocument(databaseId: db, collectionId: posts);\n}\n",
    )?;
    put(
        &repo,
        "backend/fn/py/main.py",
        "from ids import TABLE\n\n\ndef main(context, db):\n    db.create_document(\"main\", TABLE, \"a\", {})\n    for table in context.req.body:\n        db.create_document(\"main\", table, \"a\", {})\n",
    )?;
    put(
        &repo,
        "backend/fn/py/ids.py",
        "TABLE = 'posts'\ntable = 'posts'\n",
    )?;
    let (found_lines, notes, _) = said(&repo)?;
    let places = [
        "backend/fn/dart/main.dart:5",
        "backend/fn/js/main.js:6",
        "backend/fn/py/main.py:5",
        "backend/fn/ts/main.ts:4",
    ];
    assert_eq!(found_lines, places.map(found), "{notes:?}");
    // A name that a loop also binds does not count as that constant.
    let unknown: Vec<String> = notes
        .into_iter()
        .filter(|it| it.contains("not known"))
        .collect();
    let wanted = [
        not_known("backend/fn/js/main.js", "js"),
        not_known("backend/fn/py/main.py", "py"),
    ];
    assert_eq!(unknown, wanted);
    Ok(())
}

#[test]
fn a_config_that_cannot_be_read_and_a_file_in_part_are_named() -> Fine {
    let mut repo = project("self-unread")?;
    put(&repo, CONFIG, "{\"functions\": [,]}\n")?;
    commit(&mut repo)?;
    put(&repo, "functions/a/main.js", "export default () => 1;\n")?;
    let (found, notes, _) = said(&repo)?;
    assert!(found.is_empty(), "{found:?}");
    let named = |notes: &[String], start: &str| notes.iter().any(|it| it.starts_with(start));
    let start = "own-rules: appwrite.json: not judged for self-starting functions, ";
    assert!(named(&notes, start), "{notes:?}");

    let odd =
        "{\"functions\": [{\"$id\": \"a\", \"path\": \"functions/a\", \"events\": \"all\"}]}\n";
    put(&repo, CONFIG, odd)?;
    let note = "own-rules: appwrite.json: not judged for self-starting functions, function `a` has events that are no list of texts";
    // The schema step also names the base, which it cannot compare.
    let base = "own-rules: appwrite.json:1 not read, the base version cannot be read, Unexpected comma on line 1 column 16";
    assert_said(&repo, &[], &[note.to_owned(), base.to_owned()])?;

    put(&repo, CONFIG, &config(&[("a", &[ON_POSTS])]))?;
    put(&repo, "functions/a/broken.js", "export const = ;\n")?;
    commit(&mut repo)?;
    repo.append("functions/a/main.js", "// later\n")?;
    let note = "own-rules: functions/a/broken.js: not judged for self-starting functions, the grammar did not read all of it";
    assert_said(&repo, &[], &[note.to_owned()])
}
