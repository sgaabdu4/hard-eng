//! An override or a catalog value that moves, with the packages that follow it or do not.

use super::{file, judge, said};

/// A lock where `beta` needs `mid`, and `mid`, `gam` and the workspace `top` need `delta`.
/// `gam` also needs it under the name `foo`, and Bun gives no override to such a need.
fn lock(tables: &str, deltas: &[(&str, &str)]) -> String {
    let deltas: String = deltas
        .iter()
        .map(|(key, version)| {
            let hash = version.replace('.', "");
            format!(r#""{key}": ["delta@{version}", "", {{}}, "sha512-delta{hash}"],"#)
        })
        .collect();
    format!(
        r#"{{
  "lockfileVersion": 3,
  "workspaces": {{ "": {{
    "name": "top",
    "dependencies": {{ "beta": "1.0.0", "delta": "catalog:", "gam": "1.0.0" }},
  }} }},
  {tables},
  "packages": {{
    "beta": ["beta@1.0.0", "", {{ "dependencies": {{ "mid": "^1.0.0" }} }}, "sha512-beta"],
    "foo": ["delta@1.4.0", "", {{}}, "sha512-delta140"],
    "gam": ["gam@1.0.0", "", {{ "dependencies": {{ "delta": "^1.0.0", "foo": "npm:delta@^1.0.0" }} }}, "sha512-gam"],
    "mid": ["mid@1.0.0", "", {{ "dependencies": {{ "delta": "^1.0.0" }} }}, "sha512-mid"],
    {deltas}
  }}
}}"#
    )
}

fn manifest(tables: &str) -> String {
    format!(
        r#"{{
  "name": "top",
  "dependencies": {{ "beta": "1.0.0", "delta": "catalog:", "gam": "1.0.0" }},
  {tables}
}}"#
    )
}

type Deltas = &'static [(&'static str, &'static str)];

struct Row {
    name: &'static str,
    /// The tables with a star in place of the version that moves.
    tables: &'static str,
    versions: (&'static str, &'static str),
    deltas: (Deltas, Deltas),
    wanted: Result<(), &'static str>,
}

const PLAIN: &str = r#""catalog": { "delta": "^1.0.0" }, "overrides": { "delta": "*" }"#;
const CATALOG: &str = r#""catalog": { "delta": "*" }"#;
const NESTED: &str =
    r#""catalog": { "delta": "^1.0.0" }, "overrides": { "mid": { "delta": "*" } }"#;
const BOTH: &str = r#""catalog": { "delta": "^1.0.0" }, "overrides": { "delta": "1.4.0", "mid": { "delta": "*" } }"#;
const GRAND: &str =
    r#""catalog": { "delta": "^1.0.0" }, "overrides": { "beta": { "delta": "*" } }"#;
const SPACE: &str = r#""catalog": { "delta": "^1.0.0" }, "overrides": { "top": { "delta": "*" } }"#;
const SELECTED: &str =
    r#""catalog": { "delta": "^1.0.0" }, "overrides": { "delta@^1": { ".": "*" } }"#;
const PARENT: &str =
    r#""catalog": { "delta": "^1.0.0" }, "overrides": { "mid@^1": { "delta": "*" } }"#;
const FROM_CATALOG: &str = r#""catalog": { "delta": "*" }, "overrides": { "delta": "catalog:" }"#;
const BY_DEFAULT: &str =
    r#""catalog": { "delta": "*" }, "overrides": { "delta": "catalog:default" }"#;
const IN_DEFAULT: &str =
    r#""catalogs": { "default": { "delta": "*" } }, "overrides": { "delta": "catalog:" }"#;
const SPACED: &str =
    r#""catalog": { "delta": "*" }, "overrides": { "delta": " catalog: default " }"#;
const LOST: &str = r#""catalog": { "delta": "*" }, "overrides": { "absent": "catalog:gone" }"#;
const ABSENT: &str =
    r#""catalog": { "delta": "1.4.0" }, "overrides": { "absent": "*", "mid": { "no": "*" } }"#;

const OLD: Deltas = &[("delta", "1.4.0")];
const HIGHER: Deltas = &[("delta", "1.6.0")];
const NEXT: Deltas = &[("delta", "2.0.0")];
const INNER: Deltas = &[("delta", "1.4.0"), ("mid/delta", "1.6.0")];

fn row(
    name: &'static str,
    tables: &'static str,
    versions: (&'static str, &'static str),
    deltas: (Deltas, Deltas),
    wanted: Result<(), &'static str>,
) -> Row {
    Row {
        name,
        tables,
        versions,
        deltas,
        wanted,
    }
}

#[test]
fn a_moved_override_or_catalog_is_followed_by_each_package_that_it_holds_for() {
    let minor = ("1.4.0", "1.6.0");
    let major = ("1.4.0", "2.0.0");
    let gam = "bun.lock has delta@1.4.0, which is not in the range 66.6.6 of gam";
    let mid = "bun.lock has delta@1.4.0, which is not in the range 1.6.0 of mid";
    let rows = [
        row("an override", PLAIN, major, (OLD, NEXT), Ok(())),
        row(
            "an override that no package follows",
            PLAIN,
            ("1.4.0", "66.6.6"),
            (OLD, OLD),
            Err(gam),
        ),
        row(
            "an override with another version in the range of the package",
            PLAIN,
            ("1.4.0", "1.5.0"),
            (OLD, HIGHER),
            Err("bun.lock has delta@1.6.0, which is not in the range 1.5.0 of gam"),
        ),
        row("a catalog", CATALOG, minor, (OLD, HIGHER), Ok(())),
        row(
            "a catalog that its package does not follow",
            CATALOG,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of the workspace ."),
        ),
        row(
            "an override from default by its name",
            BY_DEFAULT,
            major,
            (OLD, NEXT),
            Ok(()),
        ),
        row(
            "an override from default by its name that no package follows",
            BY_DEFAULT,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of gam"),
        ),
        row(
            "an override from the table default",
            IN_DEFAULT,
            major,
            (OLD, NEXT),
            Ok(()),
        ),
        row(
            "an override from the table default that no package follows",
            IN_DEFAULT,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of gam"),
        ),
        row(
            "an override from a name with spaces",
            SPACED,
            major,
            (OLD, NEXT),
            Ok(()),
        ),
        row(
            "an override from a name with spaces that no package follows",
            SPACED,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of gam"),
        ),
        row(
            "an override from a catalog that is not there",
            LOST,
            minor,
            (OLD, HIGHER),
            Err("bun.lock moves a catalog, and it has none that gives the catalog:gone of absent"),
        ),
        row(
            "an override from a catalog",
            FROM_CATALOG,
            major,
            (OLD, NEXT),
            Ok(()),
        ),
        row(
            "an override from a catalog that no package follows",
            FROM_CATALOG,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of gam"),
        ),
        row(
            "an override below one package",
            NESTED,
            minor,
            (OLD, INNER),
            Ok(()),
        ),
        row(
            "an override below one package that it does not follow",
            NESTED,
            minor,
            (OLD, OLD),
            Err(mid),
        ),
        row(
            "an override below one package beside one for all",
            BOTH,
            minor,
            (OLD, INNER),
            Ok(()),
        ),
        row(
            "the same that the package does not follow",
            BOTH,
            minor,
            (OLD, OLD),
            Err(mid),
        ),
        row(
            "the same with the inner version for all",
            BOTH,
            minor,
            (OLD, HIGHER),
            Err("bun.lock has delta@1.6.0, which is not in the range 1.4.0 of gam"),
        ),
        // Bun gives it to the direct needs of a package only.
        row(
            "an override below a package that needs it only through another",
            GRAND,
            minor,
            (OLD, OLD),
            Ok(()),
        ),
        row(
            "an override below a workspace",
            SPACE,
            minor,
            (OLD, HIGHER),
            Ok(()),
        ),
        row(
            "an override below a workspace that it does not follow",
            SPACE,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of the workspace ."),
        ),
        row(
            "an override of some versions",
            SELECTED,
            minor,
            (OLD, HIGHER),
            Ok(()),
        ),
        row(
            "an override of some versions that is not followed",
            SELECTED,
            minor,
            (OLD, OLD),
            Err("bun.lock has delta@1.4.0, which is not in the range 1.6.0 of gam"),
        ),
        row(
            "an override below some versions of a package",
            PARENT,
            minor,
            (OLD, INNER),
            Ok(()),
        ),
        row(
            "the same that it does not follow",
            PARENT,
            minor,
            (OLD, OLD),
            Err(mid),
        ),
        row(
            "an override of a package that the lock does not hold",
            ABSENT,
            minor,
            (OLD, OLD),
            Ok(()),
        ),
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let (from, to) = row.versions;
        let (old, new) = (row.tables.replace('*', from), row.tables.replace('*', to));
        let files = [
            file("package.json", &manifest(&old), &manifest(&new)),
            file(
                "bun.lock",
                &lock(&old, row.deltas.0),
                &lock(&new, row.deltas.1),
            ),
        ];
        let got = said(judge(&files));
        let is_right = match (&got, row.wanted) {
            (Ok(moves), Ok(())) => moves
                .first()
                .is_some_and(|one| one.starts_with("package.json: ")),
            (Err(why), Err(wanted)) => why == wanted,
            _ => false,
        };
        if !is_right {
            wrong.push(format!("{}: {got:?}, wanted {:?}", row.name, row.wanted));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One package that comes from a catalog, with `spaces` as the field `workspaces`.
fn with_catalogs(spaces: &str, top: &str) -> String {
    format!(
        r#"{{ "name": "top", "workspaces": {spaces}, {top} "dependencies": {{ "a": "catalog:" }} }}"#
    )
}

fn catalog_lock(version: &str) -> String {
    format!(
        r#"{{ "lockfileVersion": 3,
          "workspaces": {{ "": {{ "name": "top", "dependencies": {{ "a": "catalog:" }} }} }},
          "catalog": {{ "a": "{version}" }},
          "packages": {{ "a": ["a@{version}", "", {{}}, "sha512-a{}"] }} }}"#,
        version.replace('.', "")
    )
}

#[test]
fn a_catalog_of_the_workspaces_hides_those_at_the_top() {
    let top = r#""catalog": { "a": "1.0.0" },"#;
    let both = r#""catalog": { "a": "1.0.0" }, "catalogs": { "x": { "b": "1.0.0" } },"#;
    let own =
        |version: &str| format!(r#"{{ "packages": ["p/*"], "catalog": {{ "a": "{version}" }} }}"#);
    let other = |version: &str| {
        format!(r#"{{ "packages": ["p/*"], "catalogs": {{ "y": {{ "a": "{version}" }} }} }}"#)
    };
    let (old, new) = (catalog_lock("1.0.0"), catalog_lock("1.1.0"));
    let judged = |top: &str, before: &str, after: &str, held: &str| {
        said(judge(&[
            file(
                "package.json",
                &with_catalogs(before, top),
                &with_catalogs(after, top),
            ),
            file("bun.lock", &old, held),
        ]))
    };
    let behind = Err("bun.lock does not hold the catalog of the workspace .".to_owned());
    assert_eq!(judged(top, &own("1.0.0"), &own("1.1.0"), &old), behind);
    let moves = ["package.json", "bun.lock"].map(|file| format!("{file}: a 1.0.0 -> 1.1.0"));
    assert_eq!(
        judged(both, &own("1.0.0"), &own("1.1.0"), &new),
        Ok(moves.to_vec())
    );
    assert_eq!(judged(top, &other("1.0.0"), &other("1.1.0"), &old), behind);
}

#[test]
fn an_optional_peer_of_a_package_file_stands_in_the_lock() {
    let manifest = |version: &str| {
        format!(
            r#"{{ "name": "top", "dependencies": {{ "a": "{version}" }},
              "peerDependenciesMeta": {{ "x": {{ "optional": true }} }} }}"#
        )
    };
    let lock = |version: &str, peers: &str| {
        format!(
            r#"{{ "lockfileVersion": 3,
              "workspaces": {{ "": {{ "name": "top", "dependencies": {{ "a": "{version}" }}{peers} }} }},
              "packages": {{ "a": ["a@{version}", "", {{}}, "sha512-a{}"] }} }}"#,
            version.replace('.', "")
        )
    };
    let judged = |peers: &str| {
        said(judge(&[
            file("package.json", &manifest("1.0.0"), &manifest("1.1.0")),
            file("bun.lock", &lock("1.0.0", peers), &lock("1.1.0", peers)),
        ]))
    };
    let moves = ["package.json", "bun.lock"].map(|file| format!("{file}: a 1.0.0 -> 1.1.0"));
    for peers in [
        r#", "peerDependencies": { "x": "*" }, "optionalPeers": ["x"]"#,
        r#", "optionalPeers": ["x"]"#,
    ] {
        assert_eq!(judged(peers), Ok(moves.to_vec()), "{peers}");
    }
    let why = "bun.lock does not hold the peerDependencies of the workspace .";
    assert_eq!(judged(""), Err(why.into()));
}

#[test]
fn an_install_script_stays_with_its_package_and_a_new_one_is_a_no() {
    const SCRIPT: &str = r#""hasInstallScript": true"#;
    let judged = |top: &str, was: &str, now: &str| {
        let lock = |version: &str, facts: &str| {
            let start = r#"{ "lockfileVersion": 3,"#;
            catalog_lock(version)
                .replace("{},", &format!("{{ {facts} }},"))
                .replace(start, &format!("{start} {top}"))
        };
        let file_of = |version: &str| {
            let spaces = format!(r#"{{ "packages": [], "catalog": {{ "a": "{version}" }} }}"#);
            with_catalogs(&spaces, top)
        };
        said(judge(&[
            file("package.json", &file_of("1.0.0"), &file_of("1.1.0")),
            file("bun.lock", &lock("1.0.0", was), &lock("1.1.0", now)),
        ]))
    };
    let moves = ["package.json", "bun.lock"].map(|file| format!("{file}: a 1.0.0 -> 1.1.0"));
    let trusts = |name: &str| format!(r#""trustedDependencies": ["{name}"],"#);
    assert_eq!(judged("", SCRIPT, SCRIPT), Ok(moves.to_vec()));
    assert_eq!(judged("", SCRIPT, ""), Ok(moves.to_vec()));
    // The lock of an older Bun has no sign of a script at all.
    assert_eq!(judged(&trusts("a"), "", SCRIPT), Ok(moves.to_vec()));
    // A later Bun signs an entry that moves, and none that stays.
    let judged_beside = |top: &str| {
        let lock = |version: &str, facts: &str| {
            format!(
                r#"{{ "lockfileVersion": 3, {}
                  "workspaces": {{ "": {{ "name": "top", "dependencies": {{ "a": "^1.0.0", "b": "1.0.0" }} }} }},
                  "packages": {{ "a": ["a@{version}", "", {{ {facts} }}, "sha512-a{}"],
                    "b": ["b@1.0.0", "", {{ {SCRIPT} }}, "sha512-b"] }} }}"#,
                top,
                version.replace('.', "")
            )
        };
        let (before, after) = (lock("1.0.0", ""), lock("1.1.0", SCRIPT));
        said(judge(&[file("bun.lock", &before, &after)]))
    };
    let why = "bun.lock brings a@1.1.0 with an install script, and this lock names none for the version before, and trustedDependencies does not name it";
    for top in [String::new(), trusts("b")] {
        assert_eq!(judged(&top, "", SCRIPT), Err(why.to_owned()));
    }
    let moved = vec!["bun.lock: a 1.0.0 -> 1.1.0".to_owned()];
    assert_eq!(judged_beside(&trusts("a")), Ok(moved));
    assert_eq!(judged_beside(""), Err(why.to_owned()));
}

/// Bun writes the override of a range into its lock with a dot, and the package file has the text.
#[test]
fn an_override_of_a_range_is_the_same_in_the_form_of_the_lock() {
    let tables = |value: &str| {
        format!(r#""catalog": {{ "delta": "^1.0.0" }}, "overrides": {{ "gone@<1.2.2": {value} }}"#)
    };
    let (short, long) = (tables(r#""1.2.2""#), tables(r#"{ ".": "1.2.2" }"#));
    let files = |held: &str| {
        [
            file("package.json", &manifest(&short), &manifest(&short)),
            file("bun.lock", &lock(&long, OLD), &lock(held, HIGHER)),
        ]
    };
    let moved = vec!["bun.lock: delta 1.6.0 is new".to_owned()];
    assert_eq!(said(judge(&files(&long))), Ok(moved));
    let other = tables(r#"{ ".": "1.2.3" }"#);
    let why = said(judge(&files(&other))).err().unwrap_or_default();
    assert!(why.contains("does not hold the overrides"), "{why}");
}
