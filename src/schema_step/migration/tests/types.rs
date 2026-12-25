use super::super::super::{BREAKS, TYPE};
use super::{Dialect, rules};

const PG: &str = "CREATE TABLE u (i integer, s varchar(10), t text, n numeric(10,2), r role NOT NULL, b int PRIMARY KEY, at timestamp with time zone);";
const MY: &str = "CREATE TABLE `u` (`id` int AUTO_INCREMENT, `e` enum('a','b'), `n` varchar(10) NOT NULL, `d` int NOT NULL DEFAULT 0, `b` boolean, `t` text, `c` varchar(20) CHARACTER SET utf8mb4, PRIMARY KEY (`id`));";

fn pg(new: &str) -> Vec<&'static str> {
    rules(Dialect::Postgres, PG, new)
}

fn my(new: &str) -> Vec<&'static str> {
    rules(Dialect::MySql, MY, new)
}

#[test]
fn a_type_that_holds_each_old_value_is_no_finding() {
    for good in [
        "s TYPE varchar(10)",
        "s TYPE varchar(512)",
        "s TYPE character varying",
        "s TYPE text",
        "s SET DATA TYPE text USING s::text",
        "i TYPE bigint",
        "i TYPE int4",
        "n TYPE numeric(12,2)",
        "n TYPE numeric",
        "r TYPE \"public\".\"role\"",
        "at TYPE timestamptz",
        "r DROP NOT NULL",
        "b SET NOT NULL",
    ] {
        assert_eq!(
            pg(&format!("ALTER TABLE u ALTER {good};")),
            [""; 0],
            "{good}"
        );
    }
    for bad in [
        "s TYPE varchar(9)",
        "s TYPE int",
        "t TYPE varchar(10)",
        "i TYPE smallint",
        "n TYPE numeric(10,3)",
        "n TYPE integer",
        "r TYPE text",
        "s TYPE text USING upper(s)",
        "s TYPE text USING s::varchar(2)",
        "unknown TYPE text",
    ] {
        assert_eq!(pg(&format!("ALTER TABLE u ALTER {bad};")), [TYPE], "{bad}");
    }
}

#[test]
fn a_type_is_compared_with_the_one_before_the_change() {
    let twice = "ALTER TABLE u ALTER s TYPE varchar(100); ALTER TABLE u ALTER s TYPE varchar(50);";
    assert_eq!(pg(twice), [""; 0]);
    let renamed =
        "ALTER TABLE u ADD x int; ALTER TABLE u RENAME TO v; ALTER TABLE v ALTER s TYPE text;";
    assert_eq!(pg(renamed), [BREAKS]);
    let remade = "ALTER TYPE role RENAME TO role_old; CREATE TYPE role AS ENUM ('a'); ALTER TABLE u ALTER r TYPE role;";
    assert_eq!(pg(remade), [TYPE]);
}

#[test]
fn a_type_that_an_unread_statement_may_have_changed_is_not_known() {
    let old = format!("{PG} ALTER TABLE u FROB s;");
    let new = "ALTER TABLE u ALTER s TYPE text;";
    assert_eq!(rules(Dialect::Postgres, &old, new), [TYPE]);
    let added = "ALTER TABLE other ADD s varchar(10);";
    let new = "ALTER TABLE other ALTER s TYPE text;";
    assert_eq!(rules(Dialect::Postgres, added, new), [""; 0]);
}

#[test]
fn a_mysql_modify_that_keeps_each_value_is_no_finding() {
    for good in [
        "MODIFY `e` enum('a','b','c')",
        "MODIFY `e` enum('b','a')",
        "MODIFY `n` varchar(10)",
        "MODIFY `n` varchar(20) NOT NULL",
        "MODIFY `n` text NOT NULL",
        "MODIFY `d` bigint NOT NULL DEFAULT 1",
        "MODIFY `b` tinyint(1)",
        "MODIFY `id` int NOT NULL AUTO_INCREMENT",
        "MODIFY `id` bigint AUTO_INCREMENT",
        "MODIFY `t` longtext",
        "CHANGE `n` `n` varchar(30) NOT NULL",
    ] {
        assert_eq!(my(&format!("ALTER TABLE `u` {good};")), [""; 0], "{good}");
    }
    for (bad, rule) in [
        ("MODIFY `e` enum('a')", TYPE),
        ("MODIFY `n` varchar(5) NOT NULL", TYPE),
        ("MODIFY `d` int unsigned NOT NULL DEFAULT 0", TYPE),
        ("MODIFY `t` tinytext", TYPE),
        ("MODIFY `c` varchar(20) CHARACTER SET latin1", TYPE),
        ("MODIFY `d` int AS (1) STORED", TYPE),
        ("MODIFY `e` enum('a','b') NOT NULL", BREAKS),
        ("MODIFY `d` int NOT NULL", BREAKS),
        ("MODIFY `id` int NOT NULL", BREAKS),
        ("MODIFY `zz` int", TYPE),
    ] {
        assert_eq!(my(&format!("ALTER TABLE `u` {bad};")), [rule], "{bad}");
    }
}

#[test]
fn a_new_key_does_not_hide_that_the_column_becomes_required() {
    let both = "ALTER TABLE u ADD PRIMARY KEY (s); ALTER TABLE u ALTER s SET NOT NULL;";
    assert_eq!(pg(both), [BREAKS]);
    assert_eq!(pg("ALTER TABLE u ADD PRIMARY KEY (s);"), [""; 0]);
}

#[test]
fn a_column_that_counts_by_itself_needs_no_default() {
    let counted = "ALTER TABLE `u` ADD `seq` int NOT NULL AUTO_INCREMENT UNIQUE;";
    assert_eq!(my(counted), [""; 0]);
    assert_eq!(my("ALTER TABLE `u` ADD `seq` int NOT NULL;"), [BREAKS]);
}
