use super::super::uses::{Of, Removal};
use super::{Definitions, Dialect, How};

/// What can still use the removal after an old migration and a new one.
fn used(dialect: Dialect, old: &str, new: &str, of: Of, name: &str) -> Vec<String> {
    let mut definitions = Definitions::new(dialect);
    definitions.run("1.sql", old, false);
    definitions.run("2.sql", new, true);
    let removal = Removal {
        thing: name.to_owned(),
        names: vec![name.to_owned()],
        label: None,
        of,
    };
    let found = definitions.that_can_use(&removal);
    found
        .filter(|(_, how)| match how {
            How::Surely(..) => true,
            How::Words(texts) => texts.iter().any(|one| one.text.contains(name)),
        })
        .map(|(key, _)| key.shown())
        .collect()
}

fn nick(dialect: Dialect, old: &str, new: &str) -> Vec<String> {
    used(dialect, old, new, Of::Column("p".into()), "nick")
}

#[test]
fn each_way_to_take_a_definition_away_is_read_and_another_name_takes_nothing() {
    let function = "CREATE FUNCTION public.f(a int, b varchar(9) DEFAULT 'x', OUT c text, d double precision, e timestamptz[]) RETURNS text AS $$ select nick from p $$ LANGUAGE sql;";
    let types = "integer, character varying, double precision, timestamp with time zone[]";
    let view =
        "CREATE VIEW v AS SELECT nick FROM p; CREATE MATERIALIZED VIEW m AS SELECT nick FROM p;";
    let trigger = "CREATE TRIGGER t BEFORE UPDATE OF nick ON p FOR EACH ROW EXECUTE FUNCTION g();";
    let policy = "CREATE POLICY \"Own rows\" ON public.p USING (nick = current_user);";
    for (old, gone, stays) in [
        (
            function,
            "DROP FUNCTION \"public\".\"f\"(\"int4\", \"varchar\", float8, timestamptz[]);"
                .to_owned(),
            "DROP FUNCTION f(int, text); DROP FUNCTION g;".to_owned(),
        ),
        (
            function,
            "DROP ROUTINE IF EXISTS public.f;".into(),
            "DROP FUNCTION f();".into(),
        ),
        (
            function,
            format!("ALTER FUNCTION f({types}) RENAME TO g; DROP FUNCTION g;"),
            "ALTER FUNCTION f(int) RENAME TO g; DROP FUNCTION g;".into(),
        ),
        (
            function,
            "ALTER FUNCTION f SET SCHEMA audit; DROP FUNCTION audit.f;".into(),
            "DROP FUNCTION audit.f;".into(),
        ),
        (
            view,
            "DROP VIEW IF EXISTS v, w CASCADE; DROP MATERIALIZED VIEW m;".into(),
            "DROP VIEW w; ALTER VIEW v OWNER TO x;".into(),
        ),
        (
            view,
            "ALTER VIEW v RENAME TO w; DROP VIEW w, m;".into(),
            "DROP TABLE v;".into(),
        ),
        (
            trigger,
            "DROP TRIGGER IF EXISTS t ON public.p;".into(),
            "DROP TRIGGER t ON q;".into(),
        ),
        (
            trigger,
            "ALTER TRIGGER t ON p RENAME TO u; DROP TRIGGER u ON p;".into(),
            "DROP TRIGGER u ON p;".into(),
        ),
        (
            policy,
            "DROP POLICY \"Own rows\" ON p;".into(),
            "DROP POLICY \"own rows\" ON p;".into(),
        ),
        (
            policy,
            "ALTER POLICY \"Own rows\" ON p USING (true);".into(),
            "ALTER POLICY \"Own rows\" ON p TO admin;".into(),
        ),
        (
            "CREATE INDEX ON p (lower(nick));",
            "DROP INDEX p_lower_idx;".into(),
            "DROP INDEX p_nick_idx;".into(),
        ),
        (
            "CREATE INDEX i ON p (lower(nick));",
            "ALTER INDEX i RENAME TO j; DROP INDEX CONCURRENTLY j;".into(),
            "DROP INDEX j;".into(),
        ),
        (
            "ALTER TABLE p ADD big text GENERATED ALWAYS AS (upper(nick)) STORED;",
            "ALTER TABLE p ALTER COLUMN big DROP EXPRESSION;".into(),
            "ALTER TABLE p ALTER COLUMN big DROP NOT NULL;".into(),
        ),
        (
            "CREATE TABLE q (a text REFERENCES p (nick));",
            "ALTER TABLE q DROP COLUMN a;".into(),
            "ALTER TABLE q DROP COLUMN b;".into(),
        ),
        (
            "CREATE TABLE q (a text, CONSTRAINT k FOREIGN KEY (a) REFERENCES p (nick));",
            "ALTER TABLE q RENAME CONSTRAINT k TO l; ALTER TABLE q DROP CONSTRAINT IF EXISTS l;"
                .into(),
            "ALTER TABLE q DROP CONSTRAINT l;".into(),
        ),
        (
            "CREATE TABLE q (a text REFERENCES p (nick));",
            "DROP TABLE q;".into(),
            "DROP TABLE r;".into(),
        ),
    ] {
        assert!(!nick(Dialect::Postgres, old, "").is_empty(), "{old}");
        let after = nick(Dialect::Postgres, old, &gone);
        assert_eq!(after, Vec::<String>::new(), "{old} {gone}");
        let after = nick(Dialect::Postgres, old, &stays);
        assert!(!after.is_empty(), "{old} {stays}");
    }
}

#[test]
fn a_definition_of_mysql_is_taken_away_by_its_own_statements() {
    for (old, gone) in [
        (
            "CREATE DEFINER=`a`@`b` TRIGGER `t` BEFORE INSERT ON `p` FOR EACH ROW BEGIN SET new.nick = 1; END;",
            "DROP TRIGGER `t`;",
        ),
        (
            "CREATE EVENT `e` ON SCHEDULE EVERY 1 DAY DO DELETE FROM p WHERE nick = '';",
            "DROP EVENT `e`;",
        ),
        (
            "ALTER TABLE `p` ADD `big` text AS (upper(`nick`));",
            "ALTER TABLE `p` MODIFY `big` text;",
        ),
        (
            "CREATE TABLE `q` (`a` text, FOREIGN KEY `k` (`a`) REFERENCES `p` (`nick`));",
            "ALTER TABLE `q` DROP FOREIGN KEY `q_ibfk_1`;",
        ),
        (
            "CREATE TABLE `q` (`a` text REFERENCES `p` (`nick`));",
            "RENAME TABLE `q` TO `r`; DROP TABLE `r`;",
        ),
    ] {
        assert!(!nick(Dialect::MySql, old, "").is_empty(), "{old}");
        let after = nick(Dialect::MySql, old, gone);
        assert_eq!(after, Vec::<String>::new(), "{old} {gone}");
    }
}

#[test]
fn a_view_with_a_star_takes_the_columns_that_were_there_when_it_was_made() {
    let view = "CREATE VIEW v AS SELECT * FROM p;";
    let added = "ALTER TABLE p ADD COLUMN nick text;";
    let later = format!("{view} {added}");
    assert_eq!(nick(Dialect::Postgres, &later, ""), Vec::<String>::new());
    let before = format!("{added} {view}");
    assert_eq!(nick(Dialect::Postgres, &before, ""), ["the view v"]);
    // In the change the added column may be the one that is made again after its drop.
    assert_eq!(nick(Dialect::Postgres, view, added), ["the view v"]);
}

#[test]
fn a_renamed_table_keeps_what_stands_on_it_and_what_points_at_it() {
    let old = "CREATE TABLE q (a text REFERENCES o (nick)); CREATE INDEX i ON o (lower(nick));";
    let renamed = "ALTER TABLE o RENAME TO p;";
    assert_eq!(
        nick(Dialect::Postgres, old, renamed),
        ["the index i", "the foreign key q_a_fkey of q"]
    );
    let column = "ALTER TABLE p RENAME COLUMN nick TO alias;";
    let old = "CREATE TABLE q (a text REFERENCES p (nick));";
    let of = || Of::Column("p".into());
    let found = used(Dialect::Postgres, old, column, of(), "alias");
    assert_eq!(found, ["the foreign key q_a_fkey of q"]);
}

#[test]
fn a_part_that_is_not_cut_into_statements_counts_and_what_stands_before_it_does_not() {
    let old = "CREATE TABLE p (nick text);\nSELECT 'open nick";
    assert_eq!(
        nick(Dialect::Postgres, old, ""),
        ["a part that cannot be read"]
    );
    let closed = "CREATE TABLE p (nick text);\nSELECT 'nick';";
    assert_eq!(nick(Dialect::Postgres, closed, ""), Vec::<String>::new());
}

#[test]
fn names_that_a_database_gives_are_numbered_and_cut() {
    let long = "a_very_long_name_of_a_table_that_goes_on_and_on";
    let index = format!("CREATE INDEX ON {long} (lower(nick), another_long_column_name);");
    let cut = "a_very_long_name_of_a_table_t_lower_another_long_column_nam_idx";
    let old = format!("{index} {index}");
    let found = used(Dialect::Postgres, &old, "", Of::Column(long.into()), "nick");
    assert_eq!(found.len(), 2, "{found:?}");
    let is_cut = |one: &String| one.len() == "the index ".len() + 63;
    assert!(found.iter().all(is_cut), "{found:?}");
    assert_ne!(found.first(), found.last());
    let gone = format!("DROP INDEX {cut};");
    let left = used(
        Dialect::Postgres,
        &old,
        &gone,
        Of::Column(long.into()),
        "nick",
    );
    assert_eq!(left.len(), 1, "{left:?}");

    let keys = "CREATE TABLE q (a text REFERENCES p (nick)); ALTER TABLE q ADD FOREIGN KEY (a) REFERENCES o (id);";
    let found = used(Dialect::Postgres, keys, "", Of::Table("p".into()), "p");
    assert_eq!(found, ["the foreign key q_a_fkey of q"]);
}

#[test]
fn mysql_numbers_the_foreign_keys_of_each_table_from_one() {
    let old = "CREATE TABLE `q` (`a` int, `b` int, CONSTRAINT FOREIGN KEY (`a`) REFERENCES `p` (`id`), FOREIGN KEY (`b`) REFERENCES `p` (`id`));
CREATE TABLE `s` (`c` int REFERENCES `o` (`id`), `a` int, FOREIGN KEY (`a`) REFERENCES `p` (`id`));
RENAME TABLE `q` TO `r`;";
    let of = || Of::Table("p".into());
    let found = used(Dialect::MySql, old, "", of(), "p");
    assert_eq!(
        found,
        [
            "the foreign key r_ibfk_1 of r",
            "the foreign key r_ibfk_2 of r",
            "the foreign key s_ibfk_1 of s"
        ]
    );
}

#[test]
fn only_a_form_of_mysql_shows_that_a_folder_is_one() {
    for text in [
        "CREATE TABLE q (a int) ENGINE=InnoDB;",
        "ALTER TABLE q DROP FOREIGN KEY q_ibfk_1;",
    ] {
        assert!(super::shows_mysql(text, Dialect::Postgres), "{text}");
    }
    let text = "UPDATE cars SET engine = 'v8'; ALTER TABLE q DROP CONSTRAINT q_a_fkey;";
    assert!(!super::shows_mysql(text, Dialect::Postgres), "{text}");
}
