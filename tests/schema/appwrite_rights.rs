//! An Appwrite config change that opens a table or a bucket to everybody or to every signed-in
//! person.

use super::super::ws::{Repo, ready};
use super::uses::shop_of;
use super::{Fine, assert_found, commit, put};
use std::fs;

const CONFIG: &str = "appwrite.config.json";

const BASE: &str = r#"{
  "projectId": "shop",
  "tablesDB": [{ "$id": "main" }],
  "tables": [
    { "$id": "orders", "databaseId": "main", "rowSecurity": true,
      "$permissions": ["create(\"users\")"],
      "columns": [{ "key": "total", "type": "integer" }] },
    { "$id": "trainers", "databaseId": "main", "rowSecurity": false,
      "$permissions": ["read(\"any\")"], "columns": [] },
    { "$id": "logs", "databaseId": "main", "columns": [] }
  ],
  "buckets": [
    { "$id": "avatars", "fileSecurity": true,
      "$permissions": ["create(\"users\")"] }
  ]
}
"#;

const ORDERS: &str = r#""$permissions": ["create(\"users\")"],
      "columns""#;
const AVATARS: &str = r#""fileSecurity": true,
      "$permissions": ["create(\"users\")"]"#;
const ORDERS_LINE: &str = "appwrite.config.json:6 database-open-table";
const AVATARS_LINE: &str = "appwrite.config.json:14 storage-open-bucket";

/// The `$permissions` key with these permissions.
fn grants(permissions: &[&str]) -> String {
    let quoted: Vec<String> = permissions
        .iter()
        .map(|one| format!("\"{}\"", one.replace('"', "\\\"")))
        .collect();
    format!("\"$permissions\": [{}]", quoted.join(", "))
}

/// The base with other permissions for the table `orders`.
fn orders(permissions: &[&str]) -> String {
    let now = format!("{},\n      \"columns\"", grants(permissions));
    BASE.replace(ORDERS, &now)
}

/// The base with other permissions for the bucket `avatars`.
fn avatars(permissions: &[&str]) -> String {
    let now = format!("\"fileSecurity\": true,\n      {}", grants(permissions));
    BASE.replace(AVATARS, &now)
}

/// A config with these tables in the project `project`.
fn config(project: &str, tables: &[&str]) -> String {
    format!(
        "{{ \"projectId\": \"{project}\", \"tables\": [\n{}\n] }}\n",
        tables.join(",\n")
    )
}

fn table(id: &str, permissions: &[&str], rest: &str) -> String {
    let grants = grants(permissions);
    format!("{{ \"$id\": \"{id}\", \"databaseId\": \"main\", {grants}{rest} }}")
}

/// Each head config brings the one finding at `place`, which says `said`.
fn assert_each(repo: &Repo, cases: &[(String, &str, &str)]) -> Fine {
    for (head, place, said) in cases {
        put(repo, CONFIG, head)?;
        let ran = assert_found(repo, &[place]).map_err(|error| format!("{head}: {error}"))?;
        assert!(ran.line_of(place).contains(said), "{said} in {}", ran.said);
    }
    Ok(())
}

fn assert_passes(repo: &Repo, heads: &[String]) -> Fine {
    for head in heads {
        put(repo, CONFIG, head)?;
        assert_found(repo, &[]).map_err(|error| format!("{head}: {error}"))?;
    }
    Ok(())
}

#[test]
fn a_table_that_everybody_or_every_signed_in_person_can_newly_change_is_found() -> Fine {
    let repo = shop_of("rights-change", BASE, &[])?;
    assert_each(
        &repo,
        &[
            (
                orders(&["create(\"users\")", "update(\"users\")"]),
                ORDERS_LINE,
                "in main.orders, every signed-in person can change rows, by update(\"users\"); grant it per row, with rowSecurity on",
            ),
            (
                orders(&["write(\"users\")"]),
                ORDERS_LINE,
                "every signed-in person can change and delete rows, by write(\"users\")",
            ),
            (
                orders(&["delete(\"users/verified\")"]),
                ORDERS_LINE,
                "every signed-in person can delete rows, by delete(\"users/verified\")",
            ),
            (
                orders(&["create(\"any\")"]),
                ORDERS_LINE,
                "everybody can add rows, by create(\"any\"); give create to \"users\" instead",
            ),
            (
                orders(&["create(\"guests\")", "update(\"users\")"]),
                ORDERS_LINE,
                "everybody can add and every signed-in person can change rows, by create(\"guests\") and update(\"users\"); grant it per row, with rowSecurity on, and give create to \"users\"",
            ),
        ],
    )
}

#[test]
fn stored_rows_that_become_readable_are_found() -> Fine {
    let repo = shop_of("rights-read", BASE, &[])?;
    let logs = BASE.replace(
        r#""$id": "logs", "databaseId": "main","#,
        r#""$id": "logs", "databaseId": "main", "$permissions": ["read(\"any\")"],"#,
    );
    assert_each(
        &repo,
        &[
            (
                orders(&["create(\"users\")", "read(\"users\")"]),
                ORDERS_LINE,
                "in main.orders, every signed-in person can read rows, by read(\"users\")",
            ),
            (
                logs,
                "appwrite.config.json:10 database-open-table",
                "in main.logs, everybody can read rows, by read(\"any\")",
            ),
        ],
    )
}

#[test]
fn a_bucket_that_is_newly_open_is_found() -> Fine {
    let repo = shop_of("rights-bucket", BASE, &[])?;
    assert_each(
        &repo,
        &[
            (
                avatars(&["read(\"any\")"]),
                AVATARS_LINE,
                "in the bucket avatars, everybody can read files, by read(\"any\"); grant it per file, with fileSecurity on",
            ),
            (
                avatars(&["delete(\"users\")"]),
                AVATARS_LINE,
                "every signed-in person can delete files, by delete(\"users\")",
            ),
            (
                avatars(&["create(\"guests\")"]),
                AVATARS_LINE,
                "everybody can upload files, by create(\"guests\")",
            ),
        ],
    )
}

#[test]
fn a_new_table_or_bucket_that_everybody_can_change_is_found() -> Fine {
    let repo = shop_of("rights-new", BASE, &[])?;
    let drafts = BASE.replace(
        r#"{ "$id": "logs""#,
        "{ \"$id\": \"drafts\", \"databaseId\": \"main\",\n      \"$permissions\": [\"delete(\\\"any\\\")\"] },\n    { \"$id\": \"logs\"",
    );
    let uploads = BASE.replace(
        r#"{ "$id": "avatars""#,
        "{ \"$id\": \"uploads\", \"$permissions\": [\"write(\\\"any\\\")\"] },\n    { \"$id\": \"avatars\"",
    );
    assert_each(
        &repo,
        &[
            (
                drafts,
                "appwrite.config.json:11 database-open-table",
                "in main.drafts, everybody can delete rows",
            ),
            (
                uploads,
                "appwrite.config.json:13 storage-open-bucket",
                "in the bucket uploads, everybody can upload, change and delete files, by write(\"any\")",
            ),
        ],
    )
}

#[test]
fn a_first_config_file_that_opens_a_table_to_change_is_found_and_one_to_read_passes() -> Fine {
    let mut repo = ready("rights-first")?;
    put(&repo, "app/main.py", "print()\n")?;
    commit(&mut repo)?;
    let open = config("shop", &[&table("orders", &["update(\"users\")"], "")]);
    assert_each(
        &repo,
        &[(
            open,
            "appwrite.config.json:2 database-open-table",
            "in main.orders, every signed-in person can change rows",
        )],
    )?;
    let catalogue = config("shop", &[&table("orders", &["read(\"any\")"], "")]);
    assert_passes(&repo, &[catalogue])
}

#[test]
fn a_table_that_was_disabled_counts_as_closed_and_disabling_passes() -> Fine {
    let open = |enabled: bool| {
        let rest = format!(", \"enabled\": {enabled}");
        config("shop", &[&table("orders", &["update(\"any\")"], &rest)])
    };
    let repo = shop_of("rights-disabled", &open(false), &[])?;
    assert_passes(&repo, &[open(false) + "\n"])?;
    assert_each(
        &repo,
        &[(
            open(true),
            "appwrite.config.json:2 database-open-table",
            "everybody can change rows",
        )],
    )?;
    let repo = shop_of("rights-disable", &open(true), &[])?;
    assert_passes(&repo, &[open(false)])
}

#[test]
fn what_keeps_a_table_as_open_as_before_or_closed_passes() -> Fine {
    let repo = shop_of("rights-same", BASE, &[])?;
    let new_open = BASE
        .replace(
            r#"{ "$id": "logs""#,
            "{ \"$id\": \"news\", \"databaseId\": \"main\", \"$permissions\": [\"read(\\\"any\\\")\"] },\n    { \"$id\": \"feed\", \"databaseId\": \"main\", \"rowSecurity\": true,\n      \"$permissions\": [\"read(\\\"users\\\")\", \"create(\\\"users\\\")\"] },\n    { \"$id\": \"logs\"",
        )
        .replace(
            r#"{ "$id": "avatars""#,
            "{ \"$id\": \"images\", \"$permissions\": [\"read(\\\"any\\\")\"] },\n    { \"$id\": \"avatars\"",
        );
    let closed_roles = orders(&[
        "update(\"team:staff\")",
        "delete(\"user:abc\")",
        "write(\"label:admin\")",
    ]);
    assert_passes(
        &repo,
        &[
            new_open,
            closed_roles,
            orders(&["create(\"users/verified\")"]),
            orders(&[]),
            BASE.replace(
                &grants(&["read(\"any\")"]),
                &grants(&["read(\"guests\")", "read(\"users\")"]),
            ),
            BASE.replace("\"rowSecurity\": true", "\"rowSecurity\": false"),
            BASE.replace("\"rowSecurity\": false", "\"rowSecurity\": true"),
            BASE.replace("\"fileSecurity\": true", "\"fileSecurity\": false"),
        ],
    )?;
    let hook = "\"functions\": [{ \"$id\": \"hook\", \"execute\": [\"any\"] }],\n  \"tables\": [";
    put(&repo, CONFIG, &BASE.replace("\"tables\": [", hook))?;
    // A first function makes the project one that deploys, which other rules judge.
    let ran = super::check(&repo)?;
    assert!(!ran.said.contains("-open-"), "{}", ran.said);
    let opened = orders(&["update(\"any\")"]);
    assert_each(&repo, &[(opened, ORDERS_LINE, "everybody can change rows")])
}

#[test]
fn an_open_right_of_the_base_passes_through_edits_copies_renames_and_moves() -> Fine {
    let open = table("orders", &["update(\"users\")"], "");
    let other = table("logs", &[], "");
    let mut repo = ready("rights-moves")?;
    put(&repo, "appwrite.json", &config("shop", &[&open]))?;
    put(
        &repo,
        "appwrite.dev.config.json",
        &config("shop-dev", &[&other]),
    )?;
    commit(&mut repo)?;

    let copy = "appwrite.test.config.json";
    put(&repo, copy, &config("shop-test", &[&open]))?;
    assert_found(&repo, &[])?;
    fs::remove_file(repo.root.join(copy))?;

    put(
        &repo,
        "appwrite.dev.config.json",
        &config("shop-dev", &[&other, &open]),
    )?;
    put(&repo, "appwrite.json", &config("shop", &[]))?;
    let ran = super::check(&repo)?;
    assert!(!ran.said.contains("database-open-table"), "{}", ran.said);

    put(
        &repo,
        "appwrite.dev.config.json",
        &config("shop-dev", &[&other]),
    )?;
    fs::remove_file(repo.root.join("appwrite.json"))?;
    put(&repo, CONFIG, &config("shop", &[&open]))?;
    assert_found(&repo, &[])?;

    let wider = table("orders", &["update(\"users\")", "delete(\"users\")"], "");
    assert_each(
        &repo,
        &[(
            config("shop", &[&wider]),
            "appwrite.config.json:2 database-open-table",
            "every signed-in person can delete rows, by delete(\"users\")",
        )],
    )
}

#[test]
fn a_permission_that_cannot_be_read_is_named_and_not_judged() -> Fine {
    let repo = shop_of("rights-unread", BASE, &[])?;
    put(
        &repo,
        CONFIG,
        &orders(&["create(\"users\")", "update(any)"]),
    )?;
    let ran = assert_found(&repo, &[])?;
    let named = "permission 2 of main.orders is not kind(\"role\")";
    assert!(
        ran.notes().iter().any(|note| note.contains(named)),
        "{}",
        ran.said
    );
    Ok(())
}

#[test]
fn what_another_config_file_opens_does_not_open_what_this_file_held_closed() -> Fine {
    let closed = table("orders", &["create(\"users\")"], "");
    let opened = [
        "create(\"users\")",
        "update(\"users\")",
        "delete(\"any\")",
        "read(\"any\")",
    ];
    let open = table("orders", &opened, "");
    let dev = config("shop-dev", &[&open]);
    let repo = shop_of(
        "rights-sibling",
        &config("shop", &[&closed]),
        &[("appwrite.dev.config.json", &dev)],
    )?;
    assert_each(
        &repo,
        &[(
            config("shop", &[&open]),
            "appwrite.config.json:2 database-open-table",
            "everybody can read and delete and every signed-in person can change rows",
        )],
    )
}

#[test]
fn a_disabled_database_closes_its_tables_and_turning_it_on_is_found() -> Fine {
    let shop = |enabled: bool| {
        let open = table("orders", &["update(\"any\")"], "");
        format!(
            "{{ \"projectId\": \"shop\", \"tables\": [\n{open}\n], \"tablesDB\": [{{ \"$id\": \"main\", \"enabled\": {enabled} }}] }}\n"
        )
    };
    let repo = shop_of("rights-database", &shop(false), &[])?;
    assert_passes(&repo, &[shop(false) + "\n"])?;
    assert_each(
        &repo,
        &[(
            shop(true),
            "appwrite.config.json:2 database-open-table",
            "everybody can change rows",
        )],
    )?;
    let repo = shop_of("rights-database-off", &shop(true), &[])?;
    assert_passes(&repo, &[shop(false)])
}
