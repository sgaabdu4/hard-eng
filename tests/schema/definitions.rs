//! The last definition of a function, view, trigger, policy and the like in the migrations is code
//! that runs, so it is a use of what it names.

use super::super::ws::{Repo, ready};
use super::uses::{blocked, let_through};
use super::{Fine, commit, put};
use std::error::Error;

const ONE: &str = "supabase/migrations/1.sql";
const TWO: &str = "supabase/migrations/2.sql";
const PLACE: &str = "supabase/migrations/2.sql:1 schema-removes-data";
const TABLE: &str = "CREATE TABLE people (id uuid PRIMARY KEY, nick text);\n";
const NEXT: &str = "put a new definition without the name into a migration first";
const DROP_NICK: &str = "ALTER TABLE people DROP COLUMN nick;\n";

fn made(name: &str, base: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    put(&repo, ONE, &format!("{TABLE}{base}"))?;
    commit(&mut repo)?;
    Ok(repo)
}

/// The second migration is blocked, and the finding holds each of `parts`.
fn stops(repo: &Repo, second: &str, parts: &[&str]) -> Fine {
    put(repo, TWO, second)?;
    blocked(repo, PLACE, parts)
}

fn passes(repo: &Repo, second: &str, thing: &str) -> Fine {
    put(repo, TWO, second)?;
    let_through(repo, thing)
}

const SIGN_UP: &str = "CREATE FUNCTION public.handle_new_user() RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path = '' AS $$
BEGIN
  INSERT INTO public.people (id, nick)
  VALUES (new.id, new.email);
  RETURN new;
END;
$$;
CREATE TRIGGER on_sign_up AFTER INSERT ON auth.users FOR EACH ROW EXECUTE FUNCTION public.handle_new_user();
";

#[test]
fn a_function_of_the_migrations_that_names_the_column_keeps_it_until_it_is_made_again() -> Fine {
    let repo = made("definitions-function", SIGN_UP)?;
    stops(
        &repo,
        DROP_NICK,
        &[
            "the function handle_new_user",
            "supabase/migrations/1.sql:4",
            NEXT,
        ],
    )?;

    let anew = SIGN_UP
        .replace("CREATE FUNCTION", "CREATE OR REPLACE FUNCTION")
        .replace("(id, nick)", "(id)")
        .replace("(new.id, new.email)", "(new.id)");
    let anew = anew.split("CREATE TRIGGER").next().unwrap_or_default();
    passes(
        &repo,
        &format!("{DROP_NICK}{anew}"),
        "the column people.nick",
    )?;
    passes(
        &repo,
        &format!("{DROP_NICK}DROP FUNCTION IF EXISTS handle_new_user() CASCADE;\n"),
        "the column people.nick",
    )?;
    // Made again with the name, in the file of the drop.
    let same = "CREATE OR REPLACE FUNCTION public.handle_new_user() RETURNS trigger LANGUAGE sql AS 'select nick from people';\n";
    stops(
        &repo,
        &format!("{DROP_NICK}{same}"),
        &[
            "the function handle_new_user",
            "supabase/migrations/2.sql:2",
        ],
    )?;
    // Another function of the same name, with other arguments, does not take its place.
    let other = "CREATE FUNCTION handle_new_user(a int) RETURNS int LANGUAGE sql AS 'select a';\n";
    stops(
        &repo,
        &format!("{DROP_NICK}{other}"),
        &["supabase/migrations/1.sql:4"],
    )?;
    Ok(())
}

#[test]
fn a_cascade_passes_only_when_no_view_or_policy_names_the_column() -> Fine {
    let base = "CREATE VIEW actives AS SELECT id, nick FROM people;
CREATE POLICY \"read own\" ON people FOR SELECT USING (nick IS NOT NULL);
";
    let repo = made("definitions-cascade", base)?;
    let drop = "ALTER TABLE people DROP COLUMN nick CASCADE;\n";
    stops(
        &repo,
        drop,
        &[
            "the policy read own on people",
            "supabase/migrations/1.sql:3",
            "the view actives",
            "supabase/migrations/1.sql:2",
        ],
    )?;
    let anew = "DROP VIEW actives;\nCREATE VIEW actives AS SELECT id FROM people;\n";
    stops(&repo, &format!("{drop}{anew}"), &["the policy read own"])?;
    let policy = "ALTER POLICY \"read own\" ON people USING (id IS NOT NULL);\n";
    passes(
        &repo,
        &format!("{drop}{anew}{policy}"),
        "the column people.nick",
    )?;
    Ok(())
}

#[test]
fn a_dropped_table_is_used_by_what_stays_and_not_by_what_goes_with_it() -> Fine {
    let base = "CREATE POLICY own ON people USING (id = auth.uid());
CREATE TRIGGER touch BEFORE UPDATE ON people FOR EACH ROW EXECUTE FUNCTION touched();
CREATE INDEX people_nick ON people (lower(nick));
CREATE TABLE posts (id int, author uuid REFERENCES public.people (id));
CREATE POLICY seen ON posts USING (author IN (SELECT id FROM people));
";
    let repo = made("definitions-table", base)?;
    let drop = "DROP TABLE people CASCADE;\n";
    stops(
        &repo,
        drop,
        &[
            "the foreign key posts_author_fkey of posts",
            "the policy seen on posts",
            "(2 places)",
        ],
    )?;
    let policy = "DROP POLICY seen ON posts;\n";
    stops(
        &repo,
        &format!("{drop}{policy}"),
        &["the foreign key posts_author_fkey of posts", "(1 place)"],
    )?;
    let key = "ALTER TABLE posts DROP CONSTRAINT posts_author_fkey;\n";
    passes(&repo, &format!("{drop}{policy}{key}"), "the table people")?;
    Ok(())
}

#[test]
fn a_generated_column_and_an_index_expression_are_uses_and_a_plain_index_is_none() -> Fine {
    for (name, base, said, undone) in [
        (
            "definitions-generated",
            "ALTER TABLE people ADD COLUMN big text GENERATED ALWAYS AS (upper(nick)) STORED;\n",
            "the generated column people.big",
            "ALTER TABLE people DROP COLUMN big;\n",
        ),
        (
            "definitions-expression",
            "CREATE UNIQUE INDEX low ON people (lower(nick));\n",
            "the index low",
            "DROP INDEX low;\n",
        ),
        (
            "definitions-partial",
            "CREATE INDEX part ON public.people USING btree (id) WHERE nick IS NOT NULL;\n",
            "the index part",
            "DROP INDEX IF EXISTS public.part;\n",
        ),
    ] {
        let repo = made(name, base)?;
        stops(&repo, DROP_NICK, &[said, "supabase/migrations/1.sql:2"])?;
        // `big` holds stored data too, so its own removal is a second note.
        put(&repo, TWO, &format!("{DROP_NICK}{undone}"))?;
        let ran = super::assert_found(&repo, &[])?;
        assert!(ran.said.contains("the column people.nick"), "{}", ran.said);
    }
    let plain = "CREATE INDEX people_nick ON people (nick DESC, id);
ALTER TABLE people ADD CONSTRAINT short CHECK (length(nick) < 9);
CREATE TABLE pets (nick text CHECK (nick <> ''), UNIQUE (nick));
CREATE INDEX pets_low ON pets (lower(nick));
ALTER TABLE pets ADD COLUMN big text GENERATED ALWAYS AS (upper(nick)) STORED;
";
    let repo = made("definitions-own", plain)?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_definition_in_a_do_block_and_a_view_with_a_star_are_uses() -> Fine {
    let block = "DO $$ BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_policies) THEN
    CREATE POLICY guarded ON people USING (nick IS NOT NULL);
  END IF;
END $$;
";
    let repo = made("definitions-do", block)?;
    stops(
        &repo,
        DROP_NICK,
        &[
            "the policy guarded on people",
            "supabase/migrations/1.sql:4",
        ],
    )?;

    let star = "CREATE VIEW everyone AS SELECT p.* FROM people AS p;\n";
    let repo = made("definitions-star", star)?;
    stops(&repo, DROP_NICK, &["the view everyone"])?;
    let other = "CREATE TABLE pets (id int);
CREATE VIEW owners AS SELECT pets.*, people.id AS owner FROM pets, people;
CREATE VIEW counted AS SELECT count(*) FROM people;
";
    let repo = made("definitions-no-star", other)?;
    passes(&repo, DROP_NICK, "the column people.nick")?;
    Ok(())
}

#[test]
fn a_routine_of_mysql_is_read_to_its_end() -> Fine {
    let base = "CREATE TABLE `seen` (`id` int);
CREATE PROCEDURE `greet`()
BEGIN
  IF 1 THEN
    SELECT 1;
  END IF;
  CASE 1 WHEN 1 THEN SELECT 2; END CASE;
  SELECT `nick` FROM `people`;
END;
";
    let repo = made("definitions-mysql", base)?;
    let drop = "ALTER TABLE `people` DROP COLUMN `nick`;\n";
    stops(
        &repo,
        drop,
        &["the procedure greet", "supabase/migrations/1.sql:9"],
    )?;
    passes(
        &repo,
        &format!("{drop}DROP PROCEDURE `greet`;\n"),
        "the column people.nick",
    )?;
    Ok(())
}

#[test]
fn a_migration_that_cannot_be_cut_keeps_what_it_names_and_offers_no_repair() -> Fine {
    let repo = made("definitions-unread", "SELECT 'open nick;\n")?;
    stops(
        &repo,
        DROP_NICK,
        &[
            "a part that cannot be read at supabase/migrations/1.sql:",
            "a migration that ran cannot be changed, so keep it; no approval exists",
        ],
    )?;
    Ok(())
}
