//! Tables and views that strangers can reach, access rules that run for each row, and tables with
//! no primary key.

use super::super::ws::{Repo, ready};
use super::{Fine, assert_found, commit, put};
use std::fs;

const CONFIG: &str = "supabase/config.toml";
const OLD: &str = "supabase/migrations/001_old.sql";
const NEW: &str = "supabase/migrations/002_new.sql";
const KEYED: &str = "id uuid primary key, owner uuid";
const INVOKER: &str = "with (security_invoker = true)";

/// A Supabase project whose database holds what `old` makes.
fn supabase(name: &str, old: &str) -> Result<Repo, Box<dyn std::error::Error>> {
    let mut repo = ready(name)?;
    put(&repo, CONFIG, "project_id = \"shop\"\n")?;
    put(&repo, OLD, old)?;
    commit(&mut repo)?;
    Ok(repo)
}

fn on(table: &str) -> String {
    format!("alter table {table} enable row level security;\n")
}

fn table(name: &str) -> String {
    format!("create table {name} ({KEYED});\n")
}

/// Each text as the new migration, with the findings that it must bring.
fn assert_each(repo: &Repo, cases: &[(&str, &[&str])]) -> Fine {
    for (sql, wanted) in cases {
        put(repo, NEW, sql)?;
        let places: Vec<String> = wanted.iter().map(|it| format!("{NEW}:{it}")).collect();
        let places: Vec<&str> = places.iter().map(String::as_str).collect();
        assert_found(repo, &places).map_err(|error| format!("{sql}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_new_supabase_table_that_strangers_can_reach_fails_and_a_closed_one_passes() -> Fine {
    let old = table("public.old_open") + "create view old_view as select id from old_open;\n";
    let repo = supabase("open-table", &old)?;
    put(
        &repo,
        NEW,
        "create table public.notes (id int, body text);\n",
    )?;
    let open = format!("{NEW}:1 database-open-table");
    let ran = assert_found(&repo, &[&open, &format!("{NEW}:1 database-no-key")])?;
    let said = ran.line_of(&open);
    assert!(
        said.contains("alter table public.notes enable row level security;"),
        "{said}"
    );

    let notes = table("notes");
    let closed = notes.clone() + &on("notes");
    let hidden = "create schema private;\n".to_owned() + &table("private.notes");
    assert_each(
        &repo,
        &[
            (&notes, &["1 database-open-table"]),
            (&closed, &[]),
            (&hidden, &[]),
            (
                &(hidden.clone() + "alter table private.notes set schema public;\n"),
                &["3 database-open-table", "3 schema-unread"],
            ),
            (
                &(hidden.clone() + "alter schema private rename to public;\n"),
                &["3 database-open-table"],
            ),
            (
                &(closed.clone() + "alter table notes disable row level security;\n"),
                &["3 database-open-table"],
            ),
            (
                "alter table made_elsewhere disable row level security;\n",
                &["1 database-open-table"],
            ),
            ("create temp table notes (id int);\n", &[]),
            (
                "create unlogged table notes (id int);\n",
                &["1 database-open-table"],
            ),
            ("alter table old_open add column note text;\n", &[]),
            (
                "alter table old_open rename to renamed;\n",
                &["1 schema-breaks-old-code"],
            ),
            (
                "select 'create table a (b int)'; -- create table c (d int);\n",
                &[],
            ),
            (&(notes.clone() + "drop table notes;\n"), &[]),
        ],
    )
}

#[test]
fn a_view_with_the_rights_of_its_owner_fails_and_one_with_those_of_the_reader_passes() -> Fine {
    let old = table("notes")
        + &on("notes")
        + "create view held with (security_invoker = on) as select id from notes;\n";
    let repo = supabase("open-view", &old)?;
    let good = format!("create view shown {INVOKER} as select id from notes;\n");
    let plain = "create view shown as select id from notes;\n";
    assert_each(
        &repo,
        &[
            (plain, &["1 database-open-view"]),
            (&good, &[]),
            (
                &format!("{plain}alter view shown set (security_invoker = true);\n"),
                &[],
            ),
            (
                &format!("{plain}alter table shown set (security_invoker);\n"),
                &[],
            ),
            (
                "alter view held reset (security_invoker);\n",
                &["1 database-open-view"],
            ),
            (
                "alter view held set (security_invoker = false);\n",
                &["1 database-open-view"],
            ),
            (
                "create or replace view held as select id from notes;\n",
                &["1 database-open-view"],
            ),
            (
                "create materialized view shown as select id from notes;\n",
                &[],
            ),
            (&format!("{plain}drop view shown;\n"), &[]),
        ],
    )
}

#[test]
fn the_option_of_a_view_may_stand_in_quotes_as_a_dump_writes_it() -> Fine {
    let old = table("notes") + &on("notes");
    let repo = supabase("quoted-option", &old)?;
    let plain = "create view shown as select id from notes;\n";
    let with = |value: &str| {
        format!(
            "create view \"public\".\"shown\" with (\"security_invoker\"={value}) as select id from notes;\n"
        )
    };
    let set = |value: &str| {
        format!("{plain}alter view \"public\".\"shown\" set (\"security_invoker\"={value});\n")
    };
    let open: &[&str] = &["1 database-open-view"];
    assert_each(
        &repo,
        &[
            (&with("'true'"), &[]),
            (&with("true"), &[]),
            (&with("'on'"), &[]),
            (&set("'true'"), &[]),
            (&set("true"), &[]),
            (&set("'on'"), &[]),
            (&with("'false'"), open),
            (&with("'off'"), open),
            (&set("'false'"), open),
            (&set("'off'"), open),
        ],
    )
}

#[test]
fn an_access_rule_that_runs_for_each_row_fails_and_one_that_runs_once_passes() -> Fine {
    let old = table("notes")
        + &on("notes")
        + "create policy slow on notes using (owner = auth.uid());\n"
        + "create table members (member uuid primary key, team uuid);\n"
        + &on("members");
    let repo = supabase("slow-policy", &old)?;
    let policy = |clause: &str| format!("create policy p on notes for select using ({clause});\n");
    let slow: &[&str] = &["1 database-slow-policy"];
    assert_each(
        &repo,
        &[
            (&policy("owner = auth.uid()"), slow),
            (&policy("owner = (select auth.uid())"), &[]),
            (
                &policy("owner = (select auth.uid() where owner is not null)"),
                slow,
            ),
            (&policy("(select auth.jwt() ->> 'role') = 'admin'"), &[]),
            (&policy("(auth.jwt() ->> 'role') = 'admin'"), slow),
            (
                &policy("owner = (select (auth.jwt() ->> 'sub')::uuid)"),
                &[],
            ),
            (
                &policy("owner in (select member from members where member = (select auth.uid()))"),
                &[],
            ),
            (
                &policy("owner in (select m.team from members m where m.member = auth.uid())"),
                &[],
            ),
            (
                &policy(
                    "exists (select 1 from members m where m.team = notes.owner and m.member = auth.uid())",
                ),
                slow,
            ),
            (
                &policy(
                    "exists (select 1 from members where team = owner and member = auth.uid())",
                ),
                slow,
            ),
            (
                "create policy p on notes for insert with check (owner = auth.uid());\n",
                slow,
            ),
            (
                "alter policy slow on notes using (owner = (select auth.uid()));\n",
                &[],
            ),
            ("alter policy slow on notes to authenticated;\n", &[]),
            (
                "alter policy slow on notes using (auth.uid() = owner);\n",
                slow,
            ),
        ],
    )
}

/// `key` and `index` begin no constraint in Postgres, so they are columns.
#[test]
fn a_column_with_the_name_key_or_index_is_known_to_an_access_rule() -> Fine {
    let old = "create table notes (id uuid primary key, index int, key uuid);\n".to_owned()
        + &on("notes")
        + "create table members (member uuid primary key, team uuid);\n"
        + &on("members");
    let repo = supabase("policy-key", &old)?;
    let policy = "create policy p on notes for select using (exists (select 1 from members where team = key and member = auth.uid()));\n";
    let slow: &[&str] = &["1 database-slow-policy"];
    let named = policy.replace("= key", "= id");
    assert_each(&repo, &[(&named, slow), (policy, slow)])
}

#[test]
fn a_block_that_closes_or_opens_a_table_counts() -> Fine {
    let repo = supabase("table-blocks", "select 1;\n")?;
    let two = table("a") + &table("b");
    let looped = |body: &str| format!("{two}do $$ declare t text;\nbegin\n{body}\nend $$;\n");
    let named = looped(
        "foreach t in array array['a', 'b'] loop\nexecute format('alter table %I enable row level security', t);\nend loop;",
    );
    let half = looped(
        "foreach t in array array['a'] loop\nexecute 'alter table public.' || quote_ident(t) || ' enable row level security';\nend loop;",
    );
    let all = looped(
        "for t in select tablename from pg_tables where schemaname = 'public' loop\nexecute format('alter table public.%I enable row level security', t);\nend loop;",
    );
    let rule = "create function private.close_new() returns event_trigger language plpgsql as $$ begin execute format('alter table %s enable row level security', 'x'); end $$;\ncreate event trigger close_new on ddl_command_end when tag in ('CREATE TABLE') execute function private.close_new();\n".to_owned();
    assert_each(
        &repo,
        &[
            (&named, &[]),
            (&half, &["2 database-open-table"]),
            (&all, &[]),
            (&(rule + &two), &[]),
            (
                "do $$\nbegin\n  if true then\n    create table c (id int primary key);\n  end if;\nend $$;\n",
                &["4 database-open-table"],
            ),
            (
                &(table("d")
                    + &on("d")
                    + "do $$ begin\nif not exists (select 1) then\ncreate policy p on d using (owner = auth.uid());\nend if; end $$;\n"),
                &["5 database-slow-policy"],
            ),
        ],
    )
}

#[test]
fn a_name_is_looked_for_in_the_schemas_of_the_search_path() -> Fine {
    let repo = supabase("search-path", &(table("accounts") + &on("accounts")))?;
    let off = "alter table accounts disable row level security;\n";
    assert_each(
        &repo,
        &[
            (
                &format!("set search_path to app, public;\n{off}"),
                &["2 database-open-table"],
            ),
            (
                &format!(
                    "create schema app;\nset search_path to app, public;\n{}{off}",
                    table("accounts")
                ),
                &[],
            ),
            (
                &format!(
                    "set local search_path = pg_catalog, app, public;\n{}",
                    table("other")
                ),
                &["2 database-open-table"],
            ),
            (
                "create schema app;\nselect pg_catalog.set_config('search_path', 'app, public', false);\ncreate view v as select 1;\n",
                &["3 database-open-view"],
            ),
        ],
    )
}

#[test]
fn a_table_with_no_primary_key_fails_in_each_project_but_not_in_sqlite() -> Fine {
    let mut repo = ready("no-key")?;
    let one = "migrations/001.sql";
    put(
        &repo,
        one,
        "create table t (id uuid primary key);\ncreate table old (a int);\n",
    )?;
    put(
        &repo,
        "app/lite/migrations/1.sql",
        "pragma foreign_keys = on;\n",
    )?;
    commit(&mut repo)?;
    let two = "migrations/002.sql";
    let none: &[&str] = &[];
    for (sql, wanted) in [
        (
            "create table events (name text, at timestamptz);\n",
            &["1"][..],
        ),
        ("alter table t drop constraint t_pkey;\n", &["1"]),
        (
            "alter table t rename constraint t_pkey to k;\nalter table t drop constraint k;\n",
            &["2"],
        ),
        (
            "alter table t drop constraint t_pkey, add primary key (id);\n",
            none,
        ),
        (
            "create table a (b int, c int, constraint k primary key (b, c));\n",
            none,
        ),
        (
            "create table a (b int);\nalter table only a add constraint k primary key (b);\n",
            none,
        ),
        (
            "create table a (b int);\nalter table a add primary key using index i;\nalter table a drop constraint i;\n",
            &["3"],
        ),
        ("create table a (like t including all);\n", none),
        ("create table a (b text) inherits (t);\n", none),
        (
            "create table a partition of t for values from (1) to (2);\n",
            none,
        ),
        (
            "create temporary table a (b int);\ncreate unlogged table c (d int);\n",
            none,
        ),
        ("alter table old add column b int;\n", none),
        ("create policy p on t using (true);\n", &["1 idle"]),
        (
            "alter table t enable row level security;\ncreate policy p on t using (true);\n",
            none,
        ),
        ("create view v as select id from t;\n", none),
    ] {
        put(&repo, two, sql)?;
        let rule = |it: &str| match it.split_once(" idle") {
            Some((line, _)) => format!("{two}:{line} database-idle-policy"),
            None => format!("{two}:{it} database-no-key"),
        };
        let wanted: Vec<String> = wanted.iter().map(|it| rule(it)).collect();
        let wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
        assert_found(&repo, &wanted).map_err(|error| format!("{sql}: {error}"))?;
    }
    fs::remove_file(repo.root.join(two))?;
    put(
        &repo,
        "app/lite/migrations/2.sql",
        "create table notes (body text);\n",
    )?;
    put(&repo, "tests/make.sql", "create table notes (body text);\n")?;
    assert_found(&repo, &[])?;
    put(&repo, "db/make.sql", "create table notes (body text);\n")?;
    assert_found(&repo, &["db/make.sql:1 database-no-key"])?;
    Ok(())
}

#[test]
fn the_config_file_names_the_open_schemas_and_a_broken_one_fails() -> Fine {
    let old = "create schema api;\n".to_owned() + &table("api.notes") + &table("private.a");
    let repo = supabase("open-schemas", &old)?;
    put(&repo, CONFIG, "[api]\nschemas = [\"public\", \"api\"]\n")?;
    assert_found(&repo, &[&format!("{OLD}:2 database-open-table")])?;
    put(&repo, CONFIG, "[api\n")?;
    assert_found(&repo, &[&format!("{CONFIG}:1 schema-unread")])?;
    put(&repo, CONFIG, "project_id = \"shop\"\n")?;
    let other = "supabase/config.jsonc";
    put(
        &repo,
        other,
        "{ // one\n  \"api\": { \"schemas\": [\"api\",], },\n}\n",
    )?;
    assert_found(&repo, &[&format!("{OLD}:2 database-open-table")])?;
    Ok(())
}

#[test]
fn a_file_beside_the_migrations_repairs_none_of_them_and_is_judged_too() -> Fine {
    let repo = supabase("beside", "select 1;\n")?;
    let beside = "supabase/schemas/notes.sql";
    put(&repo, beside, &(table("notes") + &on("notes")))?;
    assert_found(&repo, &[])?;
    put(&repo, NEW, &table("notes"))?;
    assert_found(&repo, &[&format!("{NEW}:1 database-open-table")])?;
    put(&repo, NEW, &(table("notes") + &on("notes")))?;
    put(&repo, beside, &table("more"))?;
    assert_found(&repo, &[&format!("{beside}:1 database-open-table")])?;
    Ok(())
}

#[test]
fn a_dump_among_the_migrations_is_judged_and_one_beside_them_is_not() -> Fine {
    let repo = supabase("dumped", "select 1;\n")?;
    let dump = "--\n-- PostgreSQL database dump\n--\n".to_owned() + &table("notes");
    put(&repo, "db/structure.sql", &dump)?;
    assert_found(&repo, &[])?;
    put(&repo, NEW, &dump)?;
    assert_found(&repo, &[&format!("{NEW}:4 database-open-table")])?;
    put(&repo, NEW, &(dump + &on("notes")))?;
    assert_found(&repo, &[])?;
    Ok(())
}

#[test]
fn a_folder_that_moves_brings_no_old_finding_back() -> Fine {
    let mut repo = ready("moved-tables")?;
    let text = "create table old (a int);\n";
    put(&repo, "db/a.sql", text)?;
    commit(&mut repo)?;
    fs::remove_file(repo.root.join("db/a.sql"))?;
    put(&repo, "sql/a.sql", text)?;
    assert_found(&repo, &[])?;
    put(&repo, "sql/b.sql", "create table more (a int);\n")?;
    assert_found(&repo, &["sql/b.sql:1 database-no-key"])?;
    Ok(())
}

#[test]
fn a_column_named_like_a_word_of_postgres_makes_no_sqlite_database_one_of_postgres() -> Fine {
    let repo = ready("sqlite-words")?;
    let drizzle = "export default { dialect: \"sqlite\", out: \"./drizzle\" };\n";
    put(&repo, "drizzle.config.ts", drizzle)?;
    let policy = "create table n (body text, policy text);\n";
    for (path, text) in [
        ("a/one.sql", format!("pragma foreign_keys = on;\n{policy}")),
        (
            "b/two.sql",
            "create table a (id integer primary key autoincrement);\ncreate table n (body text, schema text, serial text);\n".into(),
        ),
        ("db/sqlite.sql", "create table n (body text, security text);\n".into()),
        ("drizzle/one.sql", policy.to_owned()),
        ("drizzle/two.sql", "create table m (body json);\n".into()),
    ] {
        put(&repo, path, &text)?;
    }
    assert_found(&repo, &[])?;
    put(
        &repo,
        "c/of_sqlite.sql",
        "create table n (at timestamptz);\n",
    )?;
    put(
        &repo,
        "drizzle/two.sql",
        "create schema app;\ncreate table m (a int);\n",
    )?;
    let wanted = [
        "c/of_sqlite.sql:1 database-no-key",
        "drizzle/one.sql:1 database-no-key",
        "drizzle/two.sql:2 database-no-key",
    ];
    assert_found(&repo, &wanted)?;
    Ok(())
}
