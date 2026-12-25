//! Routines behind a `DELIMITER` line, definitions with no name of their own, views made after a
//! drop, what a `CASCADE` takes, and the order in which the migrations of a folder run.

use super::super::ws::{Repo, ready};
use super::uses::{blocked, let_through};
use super::{Fine, assert_found, commit, put, used};
use std::error::Error;

const PLACE: &str = "migrations/9.sql:1 schema-removes-data";
const NEW: &str = "migrations/9.sql";
const TABLE: &str = "CREATE TABLE people (id int PRIMARY KEY, nick text, o int);\n";
const MY_TABLE: &str = "CREATE TABLE `people` (`id` int PRIMARY KEY, `nick` text) ENGINE=InnoDB;\n";
const DROP_NICK: &str = "ALTER TABLE people DROP COLUMN nick;\n";

/// A repository whose base holds these migrations.
fn base(name: &str, migrations: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    for (file, text) in migrations {
        put(&repo, &format!("migrations/{file}"), text)?;
    }
    commit(&mut repo)?;
    Ok(repo)
}

fn stops(repo: &Repo, new: &str, parts: &[&str]) -> Fine {
    put(repo, NEW, new)?;
    blocked(repo, PLACE, parts)
}

fn passes(repo: &Repo, new: &str, thing: &str) -> Fine {
    put(repo, NEW, new)?;
    let_through(repo, thing)
}

#[test]
fn a_routine_behind_a_delimiter_line_is_read_and_one_that_is_dropped_there_is_no_use() -> Fine {
    for (name, word) in [
        ("delimiter-dollars", "$$"),
        ("delimiter-slashes", "//"),
        ("delimiter-word", "END_OF"),
    ] {
        let made = format!(
            "DELIMITER {word}
CREATE TRIGGER t BEFORE INSERT ON people FOR EACH ROW
BEGIN
  SET NEW.nick = lower(NEW.nick);
END{word}
DELIMITER ;
"
        );
        let repo = base(name, &[("1.sql", MY_TABLE), ("2.sql", &made)])?;
        stops(
            &repo,
            DROP_NICK,
            &["the trigger t on people", "migrations/2.sql:4"],
        )?;
        let gone = format!("DELIMITER {word}\nDROP TRIGGER IF EXISTS t {word}\nDELIMITER ;\n");
        passes(
            &repo,
            &format!("{gone}{DROP_NICK}"),
            "the column people.nick",
        )?;
    }
    // A statement that stands between the lines is judged.
    let repo = base("delimiter-drop", &[("1.sql", MY_TABLE)])?;
    super::used(&repo, "nick")?;
    let new = "DELIMITER $$\nSELECT 1; ALTER TABLE people DROP COLUMN nick$$\nDELIMITER ;\n";
    put(&repo, NEW, new)?;
    let place = "migrations/9.sql:2 schema-removes-data";
    blocked(&repo, place, &["app/uses.txt:1"])?;
    Ok(())
}

#[test]
fn two_ends_that_cannot_be_cut_do_not_hide_each_other() -> Fine {
    let first = "INSERT INTO s VALUES ('it\\'s');
CREATE TRIGGER t BEFORE INSERT ON people FOR EACH ROW SET NEW.nick = 'x';
";
    let second = "INSERT INTO s VALUES ('that\\'s');\nCREATE TABLE pets (id int);\n";
    let repo = base(
        "nameless-rest",
        &[("1.sql", TABLE), ("2.sql", first), ("3.sql", second)],
    )?;
    stops(
        &repo,
        DROP_NICK,
        &["a part that cannot be read at migrations/2.sql:"],
    )?;
    Ok(())
}

#[test]
fn two_indexes_with_no_name_get_the_names_of_postgres() -> Fine {
    let made = "CREATE UNIQUE INDEX ON people (id) WHERE nick IS NULL;
CREATE UNIQUE INDEX ON people (id) WHERE o IS NULL;
";
    let repo = base("nameless-index", &[("1.sql", TABLE), ("2.sql", made)])?;
    stops(
        &repo,
        DROP_NICK,
        &["the index people_id_idx", "migrations/2.sql:1"],
    )?;
    stops(
        &repo,
        &format!("{DROP_NICK}DROP INDEX people_id_idx1;\n"),
        &["the index people_id_idx"],
    )?;
    passes(
        &repo,
        &format!("DROP INDEX people_id_idx;\n{DROP_NICK}"),
        "the column people.nick",
    )?;
    Ok(())
}

#[test]
fn a_foreign_key_with_no_name_in_mysql_is_dropped_by_the_name_that_mysql_gives_it() -> Fine {
    let posts = "CREATE TABLE posts (id int, author int, FOREIGN KEY (author) REFERENCES people (id)) ENGINE=InnoDB;\n";
    let table = "CREATE TABLE people (id int PRIMARY KEY, nick text) ENGINE=InnoDB;\n";
    let repo = base("ibfk", &[("1.sql", table), ("2.sql", posts)])?;
    let drop = "DROP TABLE people;\n";
    stops(&repo, drop, &["the foreign key posts_ibfk_1 of posts"])?;
    passes(
        &repo,
        &format!("ALTER TABLE posts DROP FOREIGN KEY posts_ibfk_1;\n{drop}"),
        "the table people",
    )?;
    Ok(())
}

#[test]
fn a_view_with_a_star_that_is_made_after_the_drop_is_no_use() -> Fine {
    let view = "CREATE VIEW v AS SELECT * FROM people;\n";
    let repo = base("star-after", &[("1.sql", TABLE), ("2.sql", view)])?;
    let anew = format!("DROP VIEW v;\n{DROP_NICK}{view}");
    passes(&repo, &anew, "the column people.nick")?;

    // The column is there again when the view is made, so the view takes it.
    let back = format!("DROP VIEW v;\n{DROP_NICK}ALTER TABLE people ADD COLUMN nick int;\n{view}");
    put(&repo, NEW, &back)?;
    let ran = super::check(&repo)?;
    assert!(ran.said.contains("the view v"), "{}", ran.said);

    put(&repo, NEW, &format!("DROP VIEW v;\n{DROP_NICK}"))?;
    put(&repo, "migrations/10.sql", view)?;
    let_through(&repo, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_cascade_takes_the_triggers_and_functions_that_go_with_it() -> Fine {
    let made =
        "CREATE FUNCTION touched() RETURNS trigger LANGUAGE plpgsql AS 'begin return new; end';
CREATE TRIGGER t BEFORE UPDATE OF nick ON people FOR EACH ROW EXECUTE FUNCTION touched();
CREATE SCHEMA priv;
CREATE FUNCTION priv.named() RETURNS text LANGUAGE sql AS 'select nick from public.people';
";
    let repo = base("cascade", &[("1.sql", TABLE), ("2.sql", made)])?;
    let kept = format!("{DROP_NICK}DROP FUNCTION IF EXISTS touched();\n");
    stops(
        &repo,
        &kept,
        &["the function priv.named", "the trigger t on people"],
    )?;

    let dropped = "DROP SCHEMA priv CASCADE;\n";
    let repo = base(
        "cascade-schema",
        &[("1.sql", TABLE), ("2.sql", made), ("3.sql", dropped)],
    )?;
    let gone = format!("DROP FUNCTION touched() CASCADE;\n{DROP_NICK}");
    passes(&repo, &gone, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_name_with_the_table_of_the_definition_in_front_is_not_the_column_of_another_table() -> Fine {
    let posts = "CREATE TABLE posts (id int, nick text);
ALTER TABLE posts ENABLE ROW LEVEL SECURITY;
CREATE POLICY own ON posts USING (posts.nick = current_user);
";
    let repo = base("other-table", &[("1.sql", TABLE), ("2.sql", posts)])?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    let both = "CREATE POLICY both ON posts USING (posts.nick IN (SELECT nick FROM people));\n";
    put(&repo, "migrations/3.sql", both)?;
    stops(&repo, DROP_NICK, &["the policy both on posts", "(1 place)"])?;
    Ok(())
}

#[test]
fn a_definition_of_a_rollback_file_is_no_use() -> Fine {
    let view = "CREATE VIEW v AS SELECT nick FROM people;\n";
    let repo = base("guards-back", &[("1.sql", TABLE), ("2.down.sql", view)])?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_definition_in_a_do_block_hides_none_of_the_same_name() -> Fine {
    let made = "CREATE POLICY own ON people USING (nick IS NOT NULL);
DO $$ BEGIN
  IF false THEN CREATE POLICY own ON people USING (true); END IF;
END $$;
";
    let repo = base("guards-do", &[("1.sql", TABLE), ("2.sql", made)])?;
    stops(&repo, DROP_NICK, &["the policy own on people"])?;
    Ok(())
}

#[test]
fn a_prefix_of_a_column_in_a_mysql_index_is_no_expression() -> Fine {
    let index = "CREATE INDEX i ON `people` (`nick`(10), id);\n";
    let repo = base("guards-prefix", &[("1.sql", MY_TABLE), ("2.sql", index)])?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_table_that_is_known_is_not_made_again_by_if_not_exists() -> Fine {
    let made = "CREATE TABLE posts (author text);
CREATE TABLE IF NOT EXISTS posts (author text REFERENCES people (nick));
";
    let repo = base("guards-kept", &[("1.sql", TABLE), ("2.sql", made)])?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    Ok(())
}

#[test]
fn old_and_new_migrations_are_read_together_in_run_order() -> Fine {
    let view = "CREATE VIEW v AS SELECT nick FROM people;\n";
    let repo = base("guards-order", &[("1.sql", TABLE), ("3.sql", view)])?;
    put(&repo, "migrations/2.sql", "DROP VIEW IF EXISTS v;\n")?;
    stops(&repo, DROP_NICK, &["the view v at migrations/3.sql:1"])?;
    Ok(())
}

#[test]
fn a_clause_of_copy_alone_on_its_line_is_no_delimiter_line() -> Fine {
    let view = "COPY people FROM '/x.csv'
DELIMITER '|';
CREATE VIEW v AS SELECT id, nick FROM people;
";
    let repo = base("copy-base", &[("1.sql", TABLE), ("2.sql", view)])?;
    stops(&repo, DROP_NICK, &["the view v at migrations/2.sql:3"])?;

    let view = "CREATE VIEW v AS SELECT id, nick FROM people;\n";
    let repo = base("copy-change", &[("1.sql", TABLE), ("2.sql", view)])?;
    let new = format!(
        "COPY people FROM '/x.csv'
DELIMITER '|'
CSV HEADER;
CREATE OR REPLACE FUNCTION f() RETURNS int LANGUAGE sql AS $$ SELECT 1 $$;
{DROP_NICK}"
    );
    put(&repo, NEW, &new)?;
    blocked(
        &repo,
        "migrations/9.sql:5 schema-removes-data",
        &["the view v"],
    )?;

    let copy = "COPY people FROM '/x.csv'
DELIMITER '|'
CSV HEADER;
CREATE FUNCTION f() RETURNS text LANGUAGE sql AS $$ SELECT nick FROM people $$;
";
    let repo = base("copy-function", &[("1.sql", TABLE), ("2.sql", copy)])?;
    let honest = "CREATE OR REPLACE FUNCTION f() RETURNS text LANGUAGE sql AS $$ SELECT 'x' $$;\n";
    passes(
        &repo,
        &format!("{honest}{DROP_NICK}"),
        "the column people.nick",
    )?;
    Ok(())
}

#[test]
fn a_delimiter_in_quotes_between_statements_is_a_delimiter_line() -> Fine {
    let made = "DELIMITER '//'
CREATE TRIGGER t BEFORE INSERT ON people FOR EACH ROW
BEGIN
  SET NEW.nick = lower(NEW.nick);
END//
DELIMITER ;
";
    let repo = base("delimiter-quoted", &[("1.sql", MY_TABLE), ("2.sql", made)])?;
    stops(&repo, DROP_NICK, &["the trigger t on people"])?;
    Ok(())
}

#[test]
fn a_definition_of_a_rollback_file_of_the_change_is_no_use_of_its_own_step() -> Fine {
    let repo = base("back-change", &[("1.sql", TABLE)])?;
    let view = "CREATE VIEW v AS SELECT nick FROM people;\n";
    put(&repo, "migrations/2.down.sql", view)?;
    put(&repo, "migrations/2.up.sql", DROP_NICK)?;
    let_through(&repo, "the column people.nick")?;
    Ok(())
}

#[test]
fn two_removals_of_one_statement_are_two_findings_that_each_name_their_own_column() -> Fine {
    let made = "CREATE TABLE people (id int PRIMARY KEY, nick text, town text);\n";
    let repo = base("two-on-one-line", &[("1.sql", made)])?;
    used(&repo, "nick town")?;
    put(
        &repo,
        NEW,
        "ALTER TABLE people DROP COLUMN nick, DROP COLUMN town;\n",
    )?;
    let ran = assert_found(&repo, &[PLACE, PLACE])?;
    for name in ["people.nick", "people.town"] {
        let count = ran.said.lines().filter(|line| line.contains(name)).count();
        assert_eq!(count, 1, "{name} in {}", ran.said);
    }

    put(&repo, NEW, "ALTER TABLE people ADD COLUMN city text;\n")?;
    assert_found(&repo, &[])?;
    Ok(())
}
