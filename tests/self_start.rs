mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use std::time::{Duration, Instant};
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const CONFIG: &str = "appwrite.json";
const RULE: &str = "self-starting-function: the function writes to a source of its own events, so each write starts it again. Write to a source that they do not watch (own-rules)";
const CIRCLE: &str = "functions-in-a-circle: this write starts another function, which leads back to this one without end. Let one of them write to a source that none of them watches (own-rules)";
const UNNAMED: &str = "events-not-named: the code reads its event, and the project names none";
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
    assert_lines(
        repo,
        places.iter().map(|place| found(place)).collect(),
        notes,
    )
}

fn assert_lines(repo: &Repo, mut wanted: Vec<String>, notes: &[String]) -> Fine {
    wanted.sort();
    let mut notes = notes.to_vec();
    notes.sort();
    let outcome = if wanted.is_empty() {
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
fn a_target_that_the_code_does_not_tell_is_named_and_stops_nothing() -> Fine {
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
    assert_lines(
        &repo,
        vec![
            found("functions/any/main.js:1"),
            found("functions/twice/main.js:2"),
        ],
        &[
            writes(
                "functions/any/main.js",
                "any",
                "updateRow",
                "tablesdb.*.tables.*.rows.*.update",
            ),
            unsure("functions/body/main.js", "body", "updateRow"),
            unsure("functions/opaque/main.js", "opaque", "updateRow"),
            writes("functions/twice/main.js", "twice", "updateRow", ON_ROWS),
        ],
    )
}

fn unsure(file: &str, function: &str, method: &str) -> String {
    format!(
        "own-rules: {file}: not judged whether function `{function}` starts itself with `{method}`, because neither the code nor `functions` of hard-eng.json shows the one table that it writes"
    )
}

/// One function that runs on changes of `posts`, and its files.
fn feed(name: &str, files: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let repo = project(name)?;
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS])]))?;
    for (file, code) in files {
        put(&repo, &format!("functions/a/{file}"), code)?;
    }
    Ok(repo)
}

#[test]
fn ids_that_the_code_holds_as_constants_are_read_in_each_usual_form() -> Fine {
    let ids =
        "export const DB = 'main';\nexport const LOG = 'log';\nexport const POSTS = 'posts';\n";
    let main = "import * as ids from './ids.js';
import { DB, LOG } from './ids.js';
const config = { db: 'main', tables: { log: 'log', posts: 'posts' } };
const table = 'log';
export default async (t, http, id) => {
  await t.updateRow(ids.DB, ids.LOG, id, {});
  await t.updateRow(config.db, config.tables.log, id, {});
  await t.updateRow('main', table, id, {});
  await fetch('/tablesdb/' + DB + '/tables/' + LOG + '/rows/' + id, { method: 'PATCH' });
  await fetch(`/tablesdb/main/tables/${encodeURIComponent(LOG)}/rows/${id}`, { method: 'PATCH' });
  await t.updateRow(ids.DB, ids.POSTS, id, {});
  await t.updateRow(config.db, config.tables.posts, id, {});
};
";
    let other = "const table = 'posts';\nexport const name = (table) => table + 1;\nexport const it = table;\n";
    let python = "import ids\n\n\ndef main(t, row):\n    t.update_row(ids.DB, ids.LOG, row, {})\n    t.update_row(ids.DB, ids.POSTS, row, {})\n";
    let repo = feed(
        "self-usual-constants",
        &[
            ("ids.js", ids),
            ("main.js", main),
            ("other.js", other),
            (
                "ids.py",
                "DB = \"main\"\nLOG = \"log\"\nPOSTS = \"posts\"\n",
            ),
            ("main.py", python),
        ],
    )?;
    let own = ["main.js:11", "main.js:12", "main.py:6"];
    let wanted: Vec<String> = own
        .iter()
        .map(|place| found(&format!("functions/a/{place}")))
        .collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    Ok(())
}

#[test]
fn a_call_that_is_no_write_of_a_row_is_no_finding() -> Fine {
    let main = "const url = '/tablesdb/main/tables/posts/rows/a';
export class Rows {
  updateRow(table, id, change) {
    return this.t.updateRow('main', 'log', id, change);
  }
}
export default async (sheet, repo, cache, name) => {
  const res = await fetch(url);
  const row = await res.json();
  await fetch(row.webhook, { method: 'PATCH' });
  await fetch(`https://api.example.com/items/${row.id}`, { method: 'PATCH' });
  sheet.updateRow(5);
  repo.updateRow(name, row.id, {});
  log('PATCH', url);
  axios.patch(row.hook, { url });
  await fetch(`${process.env.SEARCH}/collections/posts/documents/a`, { method: 'PATCH' });
  await fetch(`https://sheets.example.com/tables/posts/rows/${row.id}`, { method: 'PATCH' });
  await fetch(`/tablesdb/main/tables/posts/rowset/${row.id}`, { method: 'PATCH' });
};
";
    let python = "import requests


def main(base):
    got = requests.get(f\"{base}/tablesdb/main/tables/posts/rows/a\", timeout=5).json()
    requests.patch(got[\"hook\"], timeout=5)
";
    let repo = feed("self-no-write", &[("main.js", main), ("main.py", python)])?;
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, Vec::<String>::new(), "{notes:?}");
    let note = unsure("functions/a/main.js", "a", "updateRow");
    assert_eq!(notes, [note]);
    Ok(())
}

#[test]
fn a_row_address_as_the_key_of_a_store_is_no_finding() -> Fine {
    let repo = project("self-store")?;
    let event = "tablesdb.main.tables.posts.rows.*";
    put(&repo, CONFIG, &config(&[("a", &[event])]))?;
    let main = "const url = '/tablesdb/main/tables/posts/rows/a';
export default (cache, http) => {
  cache.delete(url);
  http.delete(url);
};
";
    put(&repo, "functions/a/main.js", main)?;
    let note = writes("functions/a/main.js", "a", "delete", event);
    assert_said(&repo, &["functions/a/main.js:4"], &[note])
}

#[test]
fn a_name_from_another_file_has_the_value_of_that_file() -> Fine {
    let ids = "export const LOG = 'log';\nexport const POSTS = 'posts';\n";
    // Names that stand for the watched table here, and not in the files that the code imports from.
    let seed = "const LOG = 'posts';\nconst TABLE = 'posts';\nconst OUTER = 'posts';\n";
    let main = "import { LOG } from './ids.js';
import { LOG as TABLE, POSTS as OTHER } from './ids.js';
import { OUTER } from '../../shared/ids.js';
export default (t) => {
  t.updateRow('main', LOG, 'a');
  t.updateRow('main', TABLE, 'a');
  t.updateRow('main', OUTER, 'a');
  t.updateRow('main', OTHER, 'a');
};
";
    let common = "const { LOG, POSTS: OTHER } = require('./ids');
const all = require('./ids');
module.exports = (t) => {
  t.updateRow('main', LOG, 'a');
  t.updateRow('main', all.LOG, 'a');
  t.updateRow('main', OTHER, 'a');
};
";
    let python = "from ids import LOG, POSTS as OTHER
import ids as names


def main(t):
    t.update_row(\"main\", LOG, \"a\")
    t.update_row(\"main\", names.LOG, \"a\")
    t.update_row(\"main\", OTHER, \"a\")
";
    let repo = feed(
        "self-imports",
        &[
            ("ids.js", ids),
            ("seed.js", seed),
            ("main.js", main),
            ("common.cjs", common),
            ("ids.py", "LOG = \"log\"\nPOSTS = \"posts\"\n"),
            ("seed.py", "LOG = \"posts\"\n"),
            ("main.py", python),
        ],
    )?;
    let own = ["common.cjs:6", "main.js:8", "main.py:8"];
    let wanted: Vec<String> = own
        .iter()
        .map(|place| found(&format!("functions/a/{place}")))
        .collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    Ok(())
}

#[test]
fn an_import_counts_where_it_stands_and_only_for_the_file_that_it_names() -> Fine {
    let python = "from config import TABLE_ID
from shared.audit.config import TABLE_ID as AUDIT_ID


def audit(t):
    from log import TABLE
    t.update_row('main', TABLE, 'a', {})
    t.update_row('main', AUDIT_ID, 'a', {})
    t.update_row('main', TABLE_ID, row_id='a', data={})


def read(t):
    from posts import TABLE
    t.update_row('main', TABLE, 'a', {})
";
    let main = "import { TABLE_ID as AUDIT_ID } from '@acme/audit/config';
import { TABLE_ID as OWN } from '@/config';
export const audit = (t) => {
  const { TABLE } = require('./log');
  t.updateRow('main', TABLE, 'a', {});
  t.updateRow('main', AUDIT_ID, 'a', {});
  t.updateRow('main', OWN, 'a', {});
};
export const read = (t) => {
  const { TABLE } = require('./posts');
  return t.listRows('main', TABLE);
};
";
    let repo = feed(
        "self-import-scope",
        &[
            ("config.py", "TABLE_ID = 'posts'\n"),
            ("log.py", "TABLE = 'log'\n"),
            ("posts.py", "TABLE = 'posts'\n"),
            ("main.py", python),
            ("config.js", "export const TABLE_ID = 'posts';\n"),
            ("log.js", "export const TABLE = 'log';\n"),
            ("posts.js", "export const TABLE = 'posts';\n"),
            ("main.js", main),
        ],
    )?;
    let own = ["main.js:7", "main.py:14", "main.py:9"];
    let wanted: Vec<String> = own
        .iter()
        .map(|place| found(&format!("functions/a/{place}")))
        .collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    Ok(())
}

#[test]
fn what_another_file_makes_is_read_with_the_names_of_that_file() -> Fine {
    let address = |table: &str| {
        format!(
            "const TABLE = '{table}';\nexport const {table}Url = (id) => `/v1/tablesdb/main/tables/${{TABLE}}/rows/${{id}}`;\n"
        )
    };
    let main = "import { logUrl } from './log.js';
import { postsUrl, POSTS } from './lib/index.js';
import { again } from './lib/index.js';
const TABLE = 'posts';
export default async (t, id) => {
  await fetch(logUrl(id), { method: 'PATCH' });
  await fetch(postsUrl(id), { method: 'PATCH' });
  await fetch(again(id), { method: 'PATCH' });
  await t.updateRow('main', POSTS, id, {});
  return t.listRows('main', TABLE);
};
";
    let short = "import { url } from './short.js';\nexport default (id) => fetch(url(id), { method: 'PATCH' });\n";
    let python =
        "from lib import POSTS\n\n\ndef main(t):\n    t.update_row('main', POSTS, 'a', {})\n";
    let repo = feed(
        "self-other-names",
        &[
            ("log.js", &address("log")),
            ("lib/posts.js", &address("posts")),
            ("lib/ids.js", "export const POSTS = 'posts';\n"),
            (
                "lib/index.js",
                "export * from './posts.js';\nexport { postsUrl as again } from './posts.js';\nexport * from './ids.js';\n",
            ),
            ("main.js", main),
            (
                "short.js",
                "export const url = (id) => '/tablesdb/main/tables/posts/rows/' + encodeURIComponent(id);\n",
            ),
            ("start.js", short),
            ("lib/__init__.py", "from .ids import POSTS\n"),
            ("lib/ids.py", "POSTS = 'posts'\n"),
            ("main.py", python),
            (
                "whole.js",
                "import * as urls from './lib/posts.js';\nexport default (id) => fetch(urls.postsUrl(id), { method: 'PATCH' });\n",
            ),
        ],
    )?;
    let own = [
        "main.js:7",
        "main.js:8",
        "main.js:9",
        "main.py:5",
        "start.js:2",
        "whole.js:2",
    ];
    let wanted: Vec<String> = own
        .iter()
        .map(|place| found(&format!("functions/a/{place}")))
        .collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    Ok(())
}

#[test]
fn a_request_whose_address_comes_from_code_that_is_not_followed_is_named() -> Fine {
    let urls = "exports.row = (id) => '/tablesdb/main/tables/posts/rows/' + id;\n";
    let main = "const { row } = require('./lib');
const { hook } = require('./settings');
module.exports = async (id, other) => {
  await fetch(row(id), { method: 'PATCH' });
  await fetch(other, { method: 'PATCH' });
  await fetch(hook, { method: 'PATCH' });
  await http.put(`https://hooks.example.com/${row(id)}`);
  await http.put(`https://example.com/v1/orders/${row(id)}`);
};
";
    let other =
        "const { row } = require('./lib');\nmodule.exports = (id, http) => http.patch(row(id));\n";
    let settings = "const hook = process.env.HOOK;\nmodule.exports = { hook };\nmodule.exports.send = (http) => http.put(hook);\n";
    let python = "import os
import requests


def main(id):
    requests.put(os.getenv('HOOK'), timeout=5)
    requests.put(os.environ.get('HOOK'), timeout=5)
";
    // The key has the name of another function, so what it stands for is not known.
    let keys = "const url = (id) => '/tablesdb/main/tables/posts/rows/' + id;
const logUrl = (id) => '/tablesdb/main/tables/log/rows/' + id;
export default { posts: url, url: logUrl };
";
    let repo = feed(
        "self-not-followed",
        &[
            ("lib/urls.js", urls),
            ("lib/index.js", "module.exports = require('./urls');\n"),
            ("settings.js", settings),
            ("main.js", main),
            ("other.js", other),
            ("main.py", python),
            ("keys.js", keys),
            (
                "use.js",
                "import urls from './keys.js';\nexport default (id) => fetch(urls.url(id), { method: 'PATCH' });\n",
            ),
        ],
    )?;
    let notes = [
        ("main.js", "PATCH"),
        ("other.js", "patch"),
        ("use.js", "PATCH"),
    ];
    let notes = notes.map(|(file, method)| unsure(&format!("functions/a/{file}"), "a", method));
    assert_said(&repo, &[], &notes)
}

#[test]
fn a_named_argument_that_the_server_does_not_know_makes_no_write() -> Fine {
    let repo = project("self-other-service")?;
    let event = "buckets.*.files.*.create";
    put(&repo, CONFIG, &config(&[("a", &[event])]))?;
    let code = "def main(repo, storage, name, body):
    repo.create_file(f'files/{name}.json', message='Add', content=body)
    storage.create_file('media', file_id=name, file=body)
";
    put(&repo, "functions/a/main.py", code)?;
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, [found("functions/a/main.py:3")], "{notes:?}");
    Ok(())
}

#[test]
fn a_new_loop_beside_a_removed_one_is_new() -> Fine {
    let mut repo = project("self-new-beside-old")?;
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS])]))?;
    let old = "export default async ({ req, t }) => {\n  const name = req.body.name;\n  await t.updateRow('main', 'posts', name, { seen: true });\n};\n";
    put(&repo, "functions/a/main.js", old)?;
    commit(&mut repo)?;
    fs::remove_dir_all(repo.root.join("functions/a"))?;
    put(&repo, CONFIG, &config(&[("b", &[ON_ROWS])]))?;
    let new = "import { count } from './count.js';\nexport default async (context) => {\n  const total = await count(context);\n  const change = { total };\n  return context.tables.updateRow('main', 'posts', 'sum', change);\n};\n";
    put(&repo, "functions/b/main.js", new)?;
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, [found("functions/b/main.js:5")], "{notes:?}");
    Ok(())
}

#[test]
fn an_old_write_of_a_function_that_only_the_project_file_names_stays_old_when_it_moves() -> Fine {
    let mut repo = project("self-moved-named")?;
    let settings = |folder: &str| {
        format!(
            "{{\"schema_version\": 1, \"base_branch\": \"main\", \"environments\": [\"local\", \"staging\", \"production\"], \"functions\": [{{\"folder\": \"{folder}\", \"events\": [\"{ON_ROWS}\"]}}], \"deploy_units\": []}}\n"
        )
    };
    put(&repo, "hard-eng.json", &settings("functions/a"))?;
    let code = "export default (t) => t.updateRow('main', 'posts', 'a');\n";
    put(&repo, "functions/a/main.js", code)?;
    commit(&mut repo)?;
    git(&repo.root, &["mv", "functions/a", "functions/sync"])?;
    put(&repo, "hard-eng.json", &settings("functions/sync"))?;
    let name = "functions/sync";
    let note = old("functions/sync/main.js", name, "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), note])
}

#[test]
fn an_old_write_stays_old_when_its_folder_moves_or_the_project_file_repeats_its_event() -> Fine {
    let mut repo = project("self-moved")?;
    put(&repo, CONFIG, &config(&[("a", &[ON_ROWS])]))?;
    let code = "export default (t) => t.updateRow('main', 'posts', 'a');\n";
    put(&repo, "functions/a/main.js", code)?;
    commit(&mut repo)?;
    let settings = format!(
        "{{\"schema_version\": 1, \"base_branch\": \"main\", \"environments\": [\"local\", \"staging\", \"production\"], \"functions\": [{{\"folder\": \"./functions/a/\", \"events\": [\"{ON_ROWS}\"]}}], \"deploy_units\": []}}\n"
    );
    let before = fs::read_to_string(repo.root.join("hard-eng.json"))?;
    put(&repo, "hard-eng.json", &settings)?;
    let note = old("functions/a/main.js", "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), note])?;

    put(&repo, "hard-eng.json", &before)?;
    fs::create_dir_all(repo.root.join("backend"))?;
    git(&repo.root, &["mv", "functions/a", "backend/a"])?;
    let moved = config(&[("a", &[ON_ROWS])]).replace("functions/a", "backend/a");
    put(&repo, CONFIG, &moved)?;
    let note = old("backend/a/main.js", "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[], &[OLD.to_owned(), note])
}

#[test]
fn an_address_is_read_through_names_functions_and_files() -> Fine {
    let main = "import { ROW } from './ids.js';
function row(id) {
  return `/tablesdb/main/tables/posts/rows/${id}`;
}
const other = (id) => '/tablesdb/main/tables/posts/rows/' + id;
export default async (axios, id) => {
  const url = row(id);
  await fetch(row(id), { method: 'PATCH' });
  await fetch(other(id), { method: 'PATCH' });
  await axios({ method: 'patch', url });
  await fetch(ROW, { method: 'PATCH' });
  await fetch(new URL(url, 'https://example.com'), { method: 'PATCH' });
};
";
    let dart = "Uri rowUrl(String id) => Uri.parse('/tablesdb/main/tables/posts/rows/$id');

Future<void> main(dynamic client, String id) async {
  await client.patchUrl(rowUrl(id));
}
";
    let repo = feed(
        "self-address",
        &[
            (
                "ids.js",
                "export const ROW = '/tablesdb/main/tables/posts/rows/a';\n",
            ),
            ("main.dart", dart),
            ("main.js", main),
        ],
    )?;
    let own = [
        "main.dart:4",
        "main.js:10",
        "main.js:11",
        "main.js:12",
        "main.js:8",
        "main.js:9",
    ];
    let wanted: Vec<String> = own
        .iter()
        .map(|place| found(&format!("functions/a/{place}")))
        .collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    Ok(())
}

#[test]
fn a_project_names_the_tables_that_its_code_gets_from_outside() -> Fine {
    let main = "export default (t) => t.updateRow(process.env.DB, process.env.TABLE, 'a', {});\n";
    let repo = feed("self-outside-ids", &[("main.js", main)])?;
    let settings = |writes: &str| {
        format!(
            "{{\"schema_version\": 1, \"base_branch\": \"main\", \"environments\": [\"local\", \"staging\", \"production\"], \"functions\": [{{\"folder\": \"functions/a\", \"writes\": [{writes}]}}], \"deploy_units\": []}}\n"
        )
    };
    let place = "functions/a/main.js:1";
    let hidden = unsure("functions/a/main.js", "a", "updateRow");
    assert_said(&repo, &[], &[hidden])?;
    put(
        &repo,
        "hard-eng.json",
        &settings("\"databases.main.tables.log\""),
    )?;
    assert_said(&repo, &[], &[])?;
    let posts = "\"tablesdb.main.tables.posts\"";
    put(&repo, "hard-eng.json", &settings(posts))?;
    let note = writes("functions/a/main.js", "a", "updateRow", ON_ROWS);
    assert_said(&repo, &[place], &[note])?;
    // With two tables it is not known which call writes which one.
    let both = format!("\"databases.main.tables.log\", {posts}");
    put(&repo, "hard-eng.json", &settings(&both))?;
    let hidden = unsure("functions/a/main.js", "a", "updateRow");
    assert_said(&repo, &[], &[hidden])?;

    // The named table can also start another function that leads back to this one.
    let on_log = "tablesdb.main.tables.log.rows.*.update";
    put(
        &repo,
        CONFIG,
        &config(&[("a", &[ON_ROWS]), ("b", &[on_log])]),
    )?;
    let back = "export default (t) => t.updateRow('main', 'posts', 'a');\n";
    put(&repo, "functions/b/main.js", back)?;
    let log = "\"databases.main.tables.log\"";
    put(&repo, "hard-eng.json", &settings(log))?;
    let (lines, _, _) = said(&repo)?;
    let circle = |name: &str| format!("functions/{name}/main.js:1 {CIRCLE}");
    assert_eq!(lines, [circle("a"), circle("b")]);
    // One table beside others is a guess, so it is named and stops nothing.
    let more = format!("{log}, \"tablesdb.main.tables.state\"");
    put(&repo, "hard-eng.json", &settings(&more))?;
    let hidden = unsure("functions/a/main.js", "a", "updateRow");
    let (lines, notes, _) = said(&repo)?;
    assert!(
        lines.is_empty() && notes.contains(&hidden),
        "{lines:?} {notes:?}"
    );
    for wrong in ["\"databases.main.tables.*\"", "\"log\""] {
        put(&repo, "hard-eng.json", &settings(wrong))?;
        let out = repo.run("check")?;
        let told = text(&out.stdout) + &text(&out.stderr);
        assert!(told.contains("of functions needs a folder"), "{told}");
    }
    Ok(())
}

#[test]
fn functions_of_two_servers_make_no_circle() -> Fine {
    let repo = project("self-two-servers")?;
    for (app, listens, writes) in [("one", "a", "b"), ("two", "b", "a")] {
        let events = format!("databases.main.tables.{listens}.rows.*.update");
        put(
            &repo,
            &format!("{app}/{CONFIG}"),
            &config(&[(app, &[&events])]),
        )?;
        let code = format!("export default (t) => t.updateRow('main', '{writes}', 'x', {{}});\n");
        put(&repo, &format!("{app}/functions/{app}/main.js"), &code)?;
    }
    assert_said(&repo, &[], &[])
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
        &format!("// @generated by a tool\n{code}"),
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
    // A name that a loop also binds does not count as that constant.
    let shown = [
        ("dart", "main.dart", 5),
        ("js", "main.js", 6),
        ("py", "main.py", 5),
        ("ts", "main.ts", 4),
    ]
    .map(|(name, file, line)| found(&format!("backend/fn/{name}/{file}:{line}")));
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, shown, "{notes:?}");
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

const HOME: &str = "databases.content.tables.properties.rows.*.update";

/// The address of a row, written by hand, as the function that looped had it.
const FEED: &str = "import 'dart:convert';
import 'dart:io';

class Rows {
  Rows(this.endpoint, this.databaseId, this.tableId, this.client);
  final String endpoint;
  final String databaseId;
  final String tableId;
  final HttpClient client;

  Future<void> page() async {
    final uri = Uri.parse('$endpoint/tablesdb/$databaseId/tables/$tableId/rows');
    await client.getUrl(uri);
  }

  Future<int> update(String rowId, Map<String, Object?> data) async {
    final uri = Uri.parse(
      '$endpoint'
      '/tablesdb/${Uri.encodeComponent(databaseId)}'
      '/tables/${Uri.encodeComponent(tableId)}/rows/${Uri.encodeComponent(rowId)}',
    );
    final request = await client.patchUrl(uri);
    request.write(jsonEncode(data));
    return (await request.close()).statusCode;
  }
}
";

#[test]
fn a_write_by_a_plain_web_request_counts() -> Fine {
    let repo = project("self-web")?;
    let all = ["dart", "ts", "js", "py"].map(|name| (name, &[HOME][..]));
    put(&repo, CONFIG, &config(&all))?;
    put(&repo, "functions/dart/lib/rows.dart", FEED)?;
    put(
        &repo,
        "functions/ts/main.ts",
        "const DB = 'content';
export default async (base: string, portal: string, id: string) => {
  const rows = await fetch(`${base}/tablesdb/${DB}/tables/properties/rows`);
  await fetch(portal, { method: 'POST', body: await rows.text() });
  await fetch(`${base}/tablesdb/${DB}/tables/properties/rows/${id}`, { method: 'PATCH' });
  await fetch(`${base}/tablesdb/${DB}/tables/log/rows/${id}`, { method: 'PATCH' });
  await fetch(`${base}/tablesdb/${DB}/tables/properties/rows/${id}`, { method: 'DELETE' });
};
",
    )?;
    put(
        &repo,
        "functions/js/main.js",
        "export default (http, id) => {
  const path = '/databases/content/collections/properties/documents/' + id;
  http.patch(path, {});
  http.request('PATCH', path);
  http({ method: 'PATCH', url: path });
  http.get(path);
};
",
    )?;
    put(
        &repo,
        "functions/py/main.py",
        "import requests


def main(base, row):
    url = f\"{base}/tablesdb/content/tables/properties/rows/{row}\"
    requests.get(url, timeout=5)
    requests.patch(url, json={}, timeout=5)
",
    )?;
    let own = [
        "functions/js/main.js:3",
        "functions/js/main.js:4",
        "functions/js/main.js:5",
        "functions/py/main.py:7",
        "functions/ts/main.ts:5",
    ];
    let wanted: Vec<String> = own.into_iter().map(found).collect();
    let (lines, notes, _) = said(&repo)?;
    assert_eq!(lines, wanted, "{notes:?}");
    let hidden = unsure("functions/dart/lib/rows.dart", "dart", "patchUrl");
    assert!(notes.contains(&hidden), "{notes:?}");
    Ok(())
}

#[test]
fn functions_that_start_each_other_are_found() -> Fine {
    let mut repo = project("self-circle")?;
    let on = |table: &str| format!("databases.main.tables.{table}.rows.*.create");
    let [a, b, c] = ["a", "b", "c"].map(on);
    let all = [("a", &[&*a][..]), ("b", &[&*b]), ("c", &[&*c])];
    put(&repo, CONFIG, &config(&all))?;
    let to = |table: &str| format!("export default (t) => t.createRow('main', '{table}', 'x');\n");
    put(&repo, "functions/a/main.js", &to("b"))?;
    put(&repo, "functions/b/main.js", &to("c"))?;
    put(&repo, "functions/c/main.js", &to("log"))?;
    commit(&mut repo)?;
    repo.append("functions/a/main.js", "// later\n")?;
    assert_said(&repo, &[], &[])?;

    put(&repo, "functions/c/main.js", &to("a"))?;
    let line = |name: &str| format!("functions/{name}/main.js:1 {CIRCLE}");
    let note = |name: &str, next: &str| {
        let event = on(next);
        format!(
            "own-rules: functions/{name}/main.js: function `{name}` writes with `createRow` and starts function `{next}` by `{event}`, which leads back to it"
        )
    };
    // Each function that the change touches is named: the comment in `a`, the write in `c`.
    assert_lines(
        &repo,
        vec![line("a"), line("c")],
        &[note("a", "b"), note("c", "a")],
    )?;

    commit(&mut repo)?;
    repo.append("functions/c/main.js", "// later\n")?;
    let told = note("c", "a") + ", so each write starts it again. It does not stop this change";
    assert_said(&repo, &[], &[OLD.to_owned(), told])
}

#[test]
fn functions_that_share_a_folder_make_no_circle() -> Fine {
    let repo = project("self-shared")?;
    let named = "{\"functions\": [
  {\"$id\": \"a\", \"path\": \"functions\", \"events\": [\"databases.main.tables.a.rows.*.create\"]},
  {\"$id\": \"b\", \"path\": \"functions\", \"events\": [\"databases.main.tables.b.rows.*.update\"]}
]}\n";
    put(&repo, CONFIG, named)?;
    let code = "export const a = (t) => t.updateRow('main', 'b', 'x');\nexport const b = (t) => t.createRow('main', 'a', 'x', {});\n";
    put(&repo, "functions/main.js", code)?;
    let (lines, _, _) = said(&repo)?;
    assert!(
        lines.iter().all(|line| !line.contains("circle")),
        "{lines:?}"
    );
    Ok(())
}

/// The lines about events that nothing names, without the way out.
fn unnamed(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let (lines, _, _) = said(repo)?;
    let mark = format!(" {UNNAMED}");
    Ok(lines
        .iter()
        .filter_map(|line| line.split_once(&mark))
        .map(|(place, _)| place.to_owned())
        .collect())
}

const READS: &str = "export default ({ req, t }) => {
  const event = req.headers['x-appwrite-event'] ?? '';
  if (event) t.updateRow('content', 'log', 'a');
};
";

#[test]
fn a_function_that_reads_its_event_needs_its_events_in_the_project() -> Fine {
    let mut repo = project("self-unnamed")?;
    let file = "functions/feed/main.js";
    put(&repo, file, READS)?;
    put(
        &repo,
        "functions/feed/test/main.test.js",
        "export const event = 'x-appwrite-event';\n",
    )?;
    put(
        &repo,
        "scripts/send.js",
        "// Sends x-appwrite-event.\nexport const headers = { 'x-appwrite-event': 'a' };\nexport const allowed = ['x-appwrite-event'];\nexport const send = (all, h) => {\n  all.set('x-appwrite-event', 'a');\n  h['x-appwrite-event'] = 'a';\n};\n",
    )?;
    let place = format!("{file}:2");
    assert_eq!(unnamed(&repo)?, [place.as_str()]);

    let variable = "export default () => process.env.APPWRITE_FUNCTION_EVENT;\n";
    put(&repo, file, variable)?;
    assert_eq!(unnamed(&repo)?, [format!("{file}:1")]);
    put(&repo, file, READS)?;

    // An entry with no events says that nothing starts it, and the code says otherwise.
    put(&repo, CONFIG, &config(&[("feed", &[])]))?;
    assert_eq!(unnamed(&repo)?, [place.as_str()]);
    // A schedule alone can start it. Then there is no event to name, and the other way out is the true one.
    let (lines, _, _) = said(&repo)?;
    let way = "If none starts it, take this reading out (own-rules)";
    assert!(lines.iter().all(|line| line.ends_with(way)), "{lines:?}");
    put(&repo, CONFIG, &config(&[("feed", &[HOME])]))?;
    assert_said(&repo, &[], &[])?;

    commit(&mut repo)?;
    put(&repo, CONFIG, &config(&[("feed", &[])]))?;
    assert_eq!(unnamed(&repo)?, [place.as_str()]);
    commit(&mut repo)?;
    repo.append(file, "// later\n")?;
    assert_said(&repo, &[], &[OLD.to_owned()])
}

/// 0.1.9 went through the whole depth again for each text, and needed 20 seconds for this file.
#[test]
fn a_very_deep_text_is_judged_at_once() -> Fine {
    let repo = project("self-deep")?;
    put(&repo, CONFIG, &config(&[("feed", &[HOME])]))?;
    let deep = format!("{}'b'{}", "('a' + ".repeat(3_000), ")".repeat(3_000));
    let code = format!("Future<void> main(send) async {{\n  await send({deep});\n}}\n");
    put(&repo, "functions/feed/lib/main.dart", &code)?;
    let begun = Instant::now();
    assert_said(&repo, &[], &[])?;
    let took = begun.elapsed();
    assert!(took < Duration::from_secs(10), "{took:?}");
    Ok(())
}

#[test]
fn a_shared_file_passes_when_a_function_of_the_project_names_events() -> Fine {
    let repo = project("self-shared-reader")?;
    put(
        &repo,
        "shared/headers.py",
        "def event(headers):\n    return headers.get(\"x-appwrite-event\")\n",
    )?;
    put(&repo, CONFIG, &config(&[("feed", &[HOME])]))?;
    assert_said(&repo, &[], &[])
}

#[test]
fn events_in_the_project_file_are_judged_like_those_of_the_settings() -> Fine {
    let repo = project("self-elsewhere")?;
    let settings = |events: &str| {
        format!(
            "{{\"schema_version\": 1, \"base_branch\": \"main\", \"environments\": [\"local\", \"staging\", \"production\"], \"functions\": [{{\"folder\": \"src\", \"events\": [{events}]}}], \"deploy_units\": []}}\n"
        )
    };
    put(&repo, "hard-eng.json", &settings(&format!("\"{HOME}\"")))?;
    put(&repo, "src/main.js", READS)?;
    assert_said(&repo, &[], &[])?;
    put(
        &repo,
        "src/main.js",
        &READS.replace("'log'", "'properties'"),
    )?;
    let note = writes("src/main.js", "src", "updateRow", HOME);
    assert_said(&repo, &["src/main.js:3"], &[note])?;

    put(&repo, "hard-eng.json", &settings(""))?;
    let out = repo.run("check")?;
    let told = text(&out.stdout) + &text(&out.stderr);
    assert!(told.contains("of functions needs a folder"), "{told}");
    Ok(())
}
