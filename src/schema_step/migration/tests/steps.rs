use super::super::super::{BREAKS, REMOVES};
use super::{Dialect, rules, told};

fn pg(old: &str, new: &str) -> Vec<&'static str> {
    rules(Dialect::Postgres, old, new)
}

fn named(old: &str, new: &str) -> Vec<String> {
    let told = told(Dialect::Postgres, old, new);
    assert_eq!(told.findings, [], "{new}");
    told.unread.into_iter().map(|one| one.why).collect()
}

#[test]
fn a_temporary_table_does_not_hide_the_table_of_the_same_name_in_a_schema() {
    let temp = "CREATE TEMP TABLE a (i int);";
    for bad in [
        "TRUNCATE public.a;",
        "DELETE FROM public.a;",
        "DROP TABLE public.a;",
    ] {
        assert_eq!(pg("", &format!("{temp} {bad}")), [REMOVES], "{bad}");
    }
    for good in [
        "TRUNCATE a;",
        "DELETE FROM a;",
        "DROP TABLE pg_temp.a;",
        "ALTER TABLE a ADD b int NOT NULL;",
        "ALTER TABLE a RENAME TO b; DROP TABLE b;",
    ] {
        assert_eq!(pg("", &format!("{temp} {good}")), [""; 0], "{good}");
    }
    let dropped = format!("{temp} DROP TABLE a; TRUNCATE a;");
    assert_eq!(pg("", &dropped), [REMOVES]);
}

#[test]
fn a_materialized_view_that_the_file_makes_again_may_be_dropped() {
    let made = "DROP MATERIALIZED VIEW m; CREATE MATERIALIZED VIEW m AS SELECT 1;";
    assert_eq!(pg("", made), [""; 0]);
    for end in ["WITH DATA", "WITH NO DATA"] {
        let filled =
            format!("DROP MATERIALIZED VIEW m; CREATE MATERIALIZED VIEW m AS SELECT 1 {end};");
        assert_eq!(pg("", &filled), [""; 0], "{end}");
    }
    let other = "DROP MATERIALIZED VIEW m; CREATE MATERIALIZED VIEW other AS SELECT 1;";
    assert_eq!(pg("", other), [REMOVES]);
    let before = "CREATE MATERIALIZED VIEW m AS SELECT 1; DROP MATERIALIZED VIEW m;";
    assert_eq!(pg("", before), [""; 0]);
}

#[test]
fn a_drop_of_a_mysql_schema_is_a_drop_of_a_database() {
    let drop = "DROP SCHEMA s;";
    assert_eq!(rules(Dialect::MySql, "", drop), [REMOVES]);
    assert_eq!(pg("", drop), [""; 0]);
}

#[test]
fn a_statement_that_runs_a_delete_in_another_form_is_found_or_named() {
    for bad in [
        "EXPLAIN ANALYZE DELETE FROM a;",
        "EXPLAIN (ANALYZE, BUFFERS) DELETE FROM a;",
        "EXPLAIN ANALYZE TRUNCATE a;",
    ] {
        assert_eq!(pg("", bad), [REMOVES], "{bad}");
    }
    for good in [
        "EXPLAIN DELETE FROM a;",
        "EXPLAIN (ANALYZE false) DELETE FROM a;",
        "EXPLAIN ANALYZE DELETE FROM a WHERE i = 1;",
    ] {
        assert_eq!(pg("", good), [""; 0], "{good}");
    }
    let old = "CREATE TABLE a (i int);";
    let replace = "CREATE OR REPLACE TABLE a (i int);";
    assert_eq!(rules(Dialect::MySql, old, replace), [REMOVES]);
    let fresh = "CREATE TABLE n (i int); CREATE OR REPLACE TABLE n (i int);";
    assert_eq!(rules(Dialect::MySql, old, fresh), [""; 0]);
    let unknown = named("", "CREATE OR REPLACE TABLE n (i int);");
    assert!(unknown.iter().any(|why| why.contains("not judged")));
    let merge = "MERGE INTO a USING b ON true WHEN MATCHED THEN DELETE;";
    let said = named(old, merge);
    assert!(said.iter().any(|why| why.contains("MERGE")), "{said:?}");
    let insert = "MERGE INTO a USING b ON true WHEN NOT MATCHED THEN INSERT (i) VALUES (1);";
    assert_eq!(named(old, insert), [""; 0]);
}

#[test]
fn a_new_migration_that_a_down_step_puts_back_is_no_finding() {
    let old = "CREATE TABLE u (name text NOT NULL, nick text);";
    let back = "ALTER TABLE u ALTER name DROP NOT NULL; ALTER TABLE u ALTER name SET NOT NULL;";
    assert_eq!(pg(old, back), [""; 0]);
    assert_eq!(pg("", back), [""; 0]);
    let tighter = "ALTER TABLE u ALTER nick DROP NOT NULL; ALTER TABLE u ALTER nick SET NOT NULL;";
    assert_eq!(pg(old, tighter), [BREAKS]);
    assert_eq!(pg(old, "ALTER TABLE u ALTER name SET NOT NULL;"), [""; 0]);
}
