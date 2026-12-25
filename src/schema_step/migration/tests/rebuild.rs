use super::super::super::{BREAKS, REMOVES};
use super::{Dialect, rules};

const OLD: &str = "CREATE TABLE u (id integer, name text);";

fn lite(new: &str) -> Vec<&'static str> {
    rules(Dialect::Sqlite, OLD, new)
}

fn rebuild(table: &str, copy: &str) -> String {
    format!("CREATE TABLE n ({table}); {copy}; DROP TABLE u; ALTER TABLE n RENAME TO u;")
}

const BOTH: &str = "id integer, name text";

#[test]
fn a_copy_with_no_target_list_takes_the_columns_of_the_new_table_in_order() {
    let all = rebuild(BOTH, "INSERT INTO n SELECT id, name FROM u");
    assert_eq!(lite(&all), [""; 0]);
    let typed = rebuild(BOTH, "INSERT INTO n SELECT id, trim(name) FROM u");
    assert_eq!(lite(&typed), [""; 0]);
    let lost = rebuild(BOTH, "INSERT INTO n SELECT id, '' FROM u");
    assert_eq!(lite(&lost), [REMOVES]);
    let short = rebuild(
        "id integer, name text, at text",
        "INSERT INTO n SELECT id, name FROM u",
    );
    assert_eq!(lite(&short), [REMOVES, REMOVES]);
}

#[test]
fn rows_that_the_file_removes_from_the_new_table_are_not_copied() {
    let copy = "INSERT INTO n (id, name) SELECT id, name FROM u";
    for then in [
        "DELETE FROM n",
        "TRUNCATE n",
        "DROP TABLE n; CREATE TABLE n (id integer)",
        "ALTER TABLE n DROP COLUMN name",
    ] {
        let bad = rebuild(BOTH, &format!("{copy}; {then}"));
        assert_eq!(lite(&bad), [REMOVES], "{then}");
    }
    for then in [
        "DELETE FROM n WHERE id IS NULL",
        "CREATE TABLE IF NOT EXISTS n (id integer)",
        "DELETE FROM other WHERE 1",
    ] {
        let good = rebuild(BOTH, &format!("{copy}; {then}"));
        assert_eq!(lite(&good), [""; 0], "{then}");
    }
}

#[test]
fn a_copy_that_gives_one_row_for_many_is_no_copy_of_every_row() {
    for bad in [
        "SELECT max(id), max(name) FROM u",
        "SELECT id, group_concat(name) FROM u",
        "SELECT count(*) + id, name FROM u",
    ] {
        let new = rebuild(BOTH, &format!("INSERT INTO n (id, name) {bad}"));
        assert_eq!(lite(&new), [REMOVES], "{bad}");
    }
    for good in [
        "SELECT max(id, 0), name FROM u",
        "SELECT id + (SELECT count(*) FROM other), name FROM u",
        "SELECT sum(id) OVER (), name FROM u",
    ] {
        let new = rebuild(BOTH, &format!("INSERT INTO n (id, name) {good}"));
        assert_eq!(lite(&new), [""; 0], "{good}");
    }
}

fn aside(table: &str, copy: &str) -> String {
    format!("ALTER TABLE u RENAME TO u_old; CREATE TABLE u ({table}); {copy}; DROP TABLE u_old;")
}

#[test]
fn a_rebuild_that_renames_the_old_table_first_is_judged_like_the_other_form() {
    let copy = "INSERT INTO u (id, name) SELECT id, name FROM u_old";
    assert_eq!(lite(&aside(BOTH, copy)), [""; 0]);
    let all = "INSERT INTO u SELECT * FROM u_old";
    assert_eq!(lite(&aside(BOTH, all)), [""; 0]);

    let lost = aside("id integer", "INSERT INTO u (id) SELECT id FROM u_old");
    assert_eq!(lite(&lost), [REMOVES]);
    let none = aside(BOTH, "SELECT 1");
    assert_eq!(lite(&none), [BREAKS, REMOVES]);
    let kept = "ALTER TABLE u RENAME TO u_old; CREATE TABLE u (id integer);";
    assert_eq!(lite(kept), [BREAKS]);
    let after = aside(BOTH, copy) + " DELETE FROM u;";
    assert_eq!(lite(&after), [REMOVES]);
}
