//! A longer identifier that is exactly the name of another thing that stays is no use of the shorter one.

use super::super::ws::ready;
use super::uses::{blocked, let_through, shop_of};
use super::{Fine, commit, put};
use std::fs;

const CONFIG: &str = "appwrite.config.json";
const APP: &str = "app/users.py";
const PLACE: &str = "appwrite.config.json:2 schema-removes-data";

const NICKS: &str = r#"{"tables":[
  {"$id":"people","databaseId":"main","columns":[{"key":"nick"},{"key":"nick_name"}]},
  {"$id":"nick_list","databaseId":"main","name":"Nick Book","columns":[{"key":"zz_writer","type":"relationship","twoWay":true,"twoWayKey":"nick_works"}]}
],"buckets":[{"$id":"nick_files","name":"Nick Photos"}]}
"#;

const NICK: &str = "{\"key\":\"nick\"},";

#[test]
fn an_identifier_that_names_a_thing_that_stays_is_no_use_of_the_shorter_name() -> Fine {
    let repo = shop_of("longer", NICKS, &[])?;
    put(&repo, CONFIG, &NICKS.replace(NICK, ""))?;
    // A column, a table and its display name, a bucket and its, and the far side of a relation.
    for text in [
        "row.nickName\n",
        "row['NICK_NAME'] = row['nick-name']\n",
        "nickList = nickBook\n",
        "nickFiles + nickPhotos + user.nickWorks\n",
    ] {
        put(&repo, APP, text)?;
        let_through(&repo, "the column main.people.nick")?;
    }
    for text in [
        "find_by_nick\n",
        "findByNickName\n",
        "nickNames\n",
        "nickNameList\n",
        "row.nick\n",
        "row.nickName; row.Nick\n",
    ] {
        put(&repo, APP, text)?;
        blocked(&repo, PLACE, &["app/users.py:1", "(1 place)"])?;
    }
    Ok(())
}

#[test]
fn a_longer_name_that_goes_too_keeps_the_shorter_one_in_use() -> Fine {
    let repo = shop_of("longer-goes", NICKS, &[(APP, "row.nickName\n")])?;
    let both = NICKS.replace(",{\"key\":\"nick_name\"}", "");
    put(&repo, CONFIG, &both.replace("{\"key\":\"nick\"}", ""))?;
    let ran = super::assert_found(&repo, &[PLACE, PLACE])?;
    assert_eq!(
        ran.said.matches("still named at app/users.py:1").count(),
        2,
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn a_name_that_stays_in_sql_is_read_from_the_migrations_after_the_change() -> Fine {
    let mut repo = ready("longer-sql")?;
    put(
        &repo,
        "migrations/1.up.sql",
        "CREATE TABLE zz (nick text, nick_name text);\nCREATE TABLE audit.zz_log (a int);\nCREATE TABLE zz_logs (a int);\n",
    )?;
    commit(&mut repo)?;
    let next = "migrations/2.up.sql";
    let place = format!("{next}:1 schema-removes-data");

    put(&repo, APP, "row.nickName\n")?;
    put(&repo, next, "ALTER TABLE zz DROP COLUMN nick;\n")?;
    let_through(&repo, "the column zz.nick")?;
    put(
        &repo,
        next,
        "ALTER TABLE zz DROP COLUMN nick;\nALTER TABLE zz DROP COLUMN nick_name;\n",
    )?;
    super::assert_found(&repo, &[&place, &format!("{next}:2 schema-removes-data")])?;

    // A column that the change adds stays, and one that only a rollback file adds does not.
    put(
        &repo,
        next,
        "ALTER TABLE zz DROP COLUMN nick;\nALTER TABLE zz ADD COLUMN nick_more text;\n",
    )?;
    put(&repo, APP, "row.nickMore\n")?;
    let_through(&repo, "the column zz.nick")?;
    put(&repo, next, "ALTER TABLE zz DROP COLUMN nick;\n")?;
    let down = "migrations/2.down.sql";
    put(&repo, down, "ALTER TABLE zz ADD COLUMN nick_more text;\n")?;
    blocked(&repo, &place, &["app/users.py:1"])?;
    fs::remove_file(repo.root.join(down))?;

    // A table that stays, in a schema of its own.
    put(&repo, next, "DROP TABLE zz;\n")?;
    put(&repo, APP, "zzLog = zzLogs\n")?;
    let_through(&repo, "the table zz")?;
    put(&repo, next, "DROP TABLE zz;\nDROP TABLE audit.zz_log;\n")?;
    let ran = super::check(&repo)?;
    assert!(ran.said.contains("the table zz is dropped"), "{}", ran.said);
    Ok(())
}
