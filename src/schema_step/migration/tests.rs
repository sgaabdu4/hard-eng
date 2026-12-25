use super::super::{BREAKS, REMOVES, TYPE, UNREAD};
use super::{Dialect, Tables, Told};

mod rebuild;
mod steps;
mod types;

fn told(dialect: Dialect, old: &str, new: &str) -> Told {
    let mut tables = Tables::new(dialect);
    tables.learn(old);
    let mut told = Told::default();
    tables.run(new, &mut told);
    told
}

fn rules(dialect: Dialect, old: &str, new: &str) -> Vec<&'static str> {
    let told = told(dialect, old, new);
    told.findings.iter().map(|one| one.rule).collect()
}

/// The bad statement, its rule and its twin that is safe.
const CASES: [(&str, &str, &str); 24] = [
    ("DROP TABLE a;", REMOVES, "DROP VIEW a;"),
    (
        "DROP TABLE IF EXISTS public.a CASCADE;",
        REMOVES,
        "CREATE TABLE a (i int); DROP TABLE public.a;",
    ),
    ("DROP SCHEMA s CASCADE;", REMOVES, "DROP SCHEMA s;"),
    ("DROP DATABASE d;", REMOVES, "DROP FUNCTION d;"),
    (
        "DROP TYPE t CASCADE;",
        REMOVES,
        "DROP TYPE IF EXISTS \"Role_old\";",
    ),
    ("DROP MATERIALIZED VIEW m;", REMOVES, "DROP INDEX m;"),
    ("DROP DOMAIN d CASCADE;", REMOVES, "DROP DOMAIN d;"),
    (
        "ALTER TABLE a DROP COLUMN b;",
        REMOVES,
        "ALTER TABLE a DROP CONSTRAINT b;",
    ),
    (
        "ALTER TABLE a DROP b;",
        REMOVES,
        "ALTER TABLE a ADD b int; ALTER TABLE a DROP b;",
    ),
    (
        "TRUNCATE TABLE a;",
        REMOVES,
        "CREATE TEMP TABLE a (i int); TRUNCATE a;",
    ),
    ("DELETE FROM a;", REMOVES, "DELETE FROM a WHERE i = 1;"),
    (
        "WITH d AS (DELETE FROM a RETURNING *) SELECT * FROM d;",
        REMOVES,
        "WITH d AS (DELETE FROM a WHERE i = 1 RETURNING *) SELECT * FROM d;",
    ),
    (
        "CREATE TABLE IF NOT EXISTS a (i int); DELETE FROM a;",
        REMOVES,
        "CREATE TABLE a (i int); DELETE FROM a;",
    ),
    (
        "ALTER TABLE a ALTER COLUMN b TYPE text;",
        TYPE,
        "ALTER TABLE a ALTER COLUMN b DROP NOT NULL;",
    ),
    (
        "ALTER TABLE a ALTER b SET DATA TYPE bigint USING b::bigint;",
        TYPE,
        "ALTER TABLE a ADD b int; ALTER TABLE a ALTER b TYPE bigint;",
    ),
    (
        "ALTER TABLE a RENAME TO c;",
        BREAKS,
        "ALTER INDEX a RENAME TO c;",
    ),
    (
        "ALTER TABLE a RENAME COLUMN b TO c;",
        BREAKS,
        "CREATE TABLE a (b int); ALTER TABLE a RENAME b TO c;",
    ),
    (
        "ALTER SCHEMA s RENAME TO t;",
        BREAKS,
        "ALTER SCHEMA s OWNER TO t;",
    ),
    (
        "ALTER TABLE a ADD b int NOT NULL;",
        BREAKS,
        "ALTER TABLE a ADD b int NOT NULL DEFAULT 0;",
    ),
    (
        "ALTER TABLE a ADD b int NOT NULL DEFAULT NULL;",
        BREAKS,
        "ALTER TABLE a ADD b serial NOT NULL;",
    ),
    (
        "ALTER TABLE a ADD b uuid PRIMARY KEY;",
        BREAKS,
        "ALTER TABLE a ADD b int GENERATED ALWAYS AS IDENTITY NOT NULL;",
    ),
    (
        "ALTER TABLE a ALTER b SET NOT NULL;",
        BREAKS,
        "ALTER TABLE a ADD b int DEFAULT 0; ALTER TABLE a ALTER b SET NOT NULL;",
    ),
    ("ALTER TABLE a FROB;", UNREAD, "FROB a;"),
    (
        "CREATE TABLE a (i int); DROP TABLE a; DROP TABLE a;",
        REMOVES,
        "CREATE TABLE \"A\" (i int); DROP TABLE \"A\";",
    ),
];

#[test]
fn each_rule_finds_its_bad_statement_and_not_the_safe_twin() {
    for (bad, rule, good) in CASES {
        assert_eq!(rules(Dialect::Postgres, "", bad), [rule], "{bad}");
        assert_eq!(rules(Dialect::Postgres, "", good), [""; 0], "{good}");
    }
}

const OLD: &str =
    "CREATE TABLE u (id integer, name text, size integer GENERATED ALWAYS AS (length(name)));";

fn rebuild(table: &str, insert: &str) -> String {
    format!("CREATE TABLE n ({table}); {insert}; DROP TABLE u; ALTER TABLE n RENAME TO u;")
}

#[test]
fn a_rebuild_passes_only_with_each_old_column_and_row() {
    let lite = |new: &str| rules(Dialect::Sqlite, OLD, new);
    let whole = rebuild(
        "id integer, name text",
        "INSERT INTO n (id, name) SELECT id, trim(name) FROM u",
    );
    assert_eq!(lite(&whole), [""; 0]);
    let all = rebuild("id integer, name text", "INSERT INTO n SELECT * FROM u");
    assert_eq!(lite(&all), [""; 0]);
    for (table, insert, rule) in [
        (
            "id integer",
            "INSERT INTO n (id) SELECT id FROM u",
            "schema-removes-data",
        ),
        (
            "id integer, name text",
            "INSERT INTO n (id, name) SELECT id, '' FROM u",
            "schema-removes-data",
        ),
        (
            "id integer",
            "INSERT INTO n SELECT * FROM u",
            "schema-removes-data",
        ),
        (
            "id integer, nick text",
            "INSERT INTO n (id, nick) SELECT id, name FROM u",
            "schema-breaks-old-code",
        ),
        (
            "id integer, name text",
            "INSERT INTO n (id, name) SELECT id, name FROM u WHERE id > 0",
            "schema-removes-data",
        ),
        (
            "id integer, name text",
            "INSERT OR IGNORE INTO n (id, name) SELECT id, name FROM u",
            "schema-removes-data",
        ),
    ] {
        assert_eq!(lite(&rebuild(table, insert)), [rule], "{insert}");
    }
    let after = whole + "ALTER TABLE u ADD c int NOT NULL; DELETE FROM u;";
    assert_eq!(
        lite(&after),
        ["schema-breaks-old-code", "schema-removes-data"]
    );
    let none = "CREATE TABLE n (id integer); DROP TABLE u; ALTER TABLE n RENAME TO u;";
    assert_eq!(lite(none), ["schema-removes-data"]);
}

#[test]
fn a_rebuild_of_a_table_with_unknown_columns_is_named_and_not_judged() {
    let new = rebuild("id integer", "INSERT INTO n (id) SELECT id FROM u");
    for old in ["", "CREATE TABLE u (id int); ALTER TABLE u FROB name;"] {
        let told = told(Dialect::Sqlite, old, &new);
        assert_eq!(told.findings, []);
        let named: Vec<&str> = told.unread.iter().map(|one| one.why.as_str()).collect();
        assert_eq!(
            named,
            ["not judged, the old columns of u are not known, so its rebuild is not checked"]
        );
    }
}

#[test]
fn if_not_exists_makes_nothing_when_an_earlier_migration_made_it() {
    let old = "CREATE TABLE a (b int);";
    let again = "CREATE TABLE IF NOT EXISTS a (b text); ALTER TABLE a ALTER b TYPE text;";
    assert_eq!(
        rules(Dialect::Postgres, old, again),
        ["schema-changes-type"]
    );
    let column = "ALTER TABLE a ADD COLUMN IF NOT EXISTS b int NOT NULL;";
    assert_eq!(rules(Dialect::Postgres, old, column), [""; 0]);
    assert_eq!(
        rules(Dialect::Postgres, "", column),
        ["schema-breaks-old-code"]
    );
    let new = "CREATE TABLE IF NOT EXISTS n (b int); ALTER TABLE n ALTER b TYPE text;";
    assert_eq!(rules(Dialect::Postgres, old, new), [""; 0]);
}

/// What `supabase db pull` writes for a new project, and what Drizzle writes for `SQLite`.
#[test]
fn the_first_migration_that_a_tool_writes_has_no_finding() {
    let dump = r#"SET statement_timeout = 0;
SELECT pg_catalog.set_config('search_path', '', false);
ALTER SCHEMA "public" OWNER TO "pg_database_owner";
CREATE TYPE "public"."role" AS ENUM ('a', 'b');
ALTER TYPE "public"."role" OWNER TO "postgres";
CREATE OR REPLACE FUNCTION "public"."f"() RETURNS "trigger" LANGUAGE "plpgsql" AS $$ begin delete from x; return new; end; $$;
CREATE TABLE IF NOT EXISTS "public"."n" ("id" bigint NOT NULL, "tags" "text"[] DEFAULT '{}'::"text"[]);
ALTER TABLE "public"."n" OWNER TO "postgres";
ALTER TABLE "public"."n" ALTER COLUMN "id" ADD GENERATED BY DEFAULT AS IDENTITY (SEQUENCE NAME "public"."s" START WITH 1 CACHE 1);
ALTER SEQUENCE "public"."s" OWNED BY "public"."n"."id";
ALTER TABLE ONLY "public"."n" ADD CONSTRAINT "n_pkey" PRIMARY KEY ("id");
CREATE OR REPLACE TRIGGER "t" BEFORE UPDATE ON "public"."n" FOR EACH ROW EXECUTE FUNCTION "public"."f"();
CREATE POLICY "read" ON "public"."n" FOR SELECT TO "authenticated" USING (true);
ALTER TABLE "public"."n" ENABLE ROW LEVEL SECURITY;
ALTER PUBLICATION "supabase_realtime" ADD TABLE ONLY "public"."n";
ALTER DEFAULT PRIVILEGES FOR ROLE "postgres" IN SCHEMA "public" GRANT ALL ON SEQUENCES TO "postgres";
"#;
    let told = told(Dialect::Postgres, "", dump);
    assert_eq!((told.findings, told.unread), (Vec::new(), Vec::new()));
    let drizzle = "PRAGMA foreign_keys=OFF;--> statement-breakpoint\nCREATE TABLE `t` (`id` integer PRIMARY KEY AUTOINCREMENT NOT NULL, `at` integer DEFAULT (unixepoch()) NOT NULL, FOREIGN KEY (`id`) REFERENCES `u`(`id`) ON UPDATE no action ON DELETE cascade);\n--> statement-breakpoint\nCREATE UNIQUE INDEX `i` ON `t` (`at`);";
    assert_eq!(rules(Dialect::Sqlite, "", drizzle), [""; 0]);
}
