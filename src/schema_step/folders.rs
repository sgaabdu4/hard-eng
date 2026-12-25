//! Which paths are schema files, in which order their migrations run, and which ones only moved.

use super::is_supabase_config;
use crate::work::has_modules_folder;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Kind<'a> {
    Appwrite,
    /// `root` is the folder of the migrations.
    Sql {
        root: &'a str,
        needs_journal: bool,
    },
}

/// `appwrite.staging.config.json` is the config of one more environment.
pub(super) fn is_config(name: &str) -> bool {
    let environment = name
        .strip_prefix("appwrite.")
        .and_then(|rest| rest.strip_suffix(".config.json"));
    matches!(name, "appwrite.config.json" | "appwrite.json")
        || environment.is_some_and(|name| !name.is_empty())
}

pub(super) fn is_sql(path: &str) -> bool {
    !has_modules_folder(path)
        && path
            .rsplit_once('.')
            .is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("sql"))
}

/// Flyway runs a file `V<version>__<words>.sql` once.
fn is_versioned(name: &str) -> bool {
    name.strip_prefix('V')
        .and_then(|rest| rest.split_once("__"))
        .is_some_and(|(version, _)| {
            version.starts_with(|c: char| c.is_ascii_digit())
                && version
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.' || c == '_')
        })
}

/// The path up to and with the first folders that are `wanted`.
fn up_to<'a>(path: &'a str, folders: &str, wanted: &str) -> Option<&'a str> {
    let marked = format!("/{folders}/");
    let at = marked.find(&format!("/{wanted}/"))?;
    path.get(..at + wanted.len())
}

pub(super) fn kind(path: &str) -> Option<Kind<'_>> {
    if has_modules_folder(path) {
        return None;
    }
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    if is_config(name) {
        return Some(Kind::Appwrite);
    }
    if !is_sql(path) {
        return None;
    }
    let sql = |root, needs_journal| Kind::Sql {
        root,
        needs_journal,
    };
    if let Some(root) = up_to(path, folders, "migrations") {
        return Some(sql(root, false));
    }
    if is_versioned(name)
        && let Some(root) = up_to(path, folders, "db/migration")
    {
        return Some(sql(root, false));
    }
    up_to(path, folders, "drizzle").map(|root| sql(root, true))
}

/// The kind of a path, when `named` holds the folders that a D1 binding names.
pub(super) fn kind_in<'a>(path: &'a str, named: &'a BTreeSet<String>) -> Option<Kind<'a>> {
    let by_name = kind(path);
    let is_settled = matches!(
        by_name,
        Some(
            Kind::Appwrite
                | Kind::Sql {
                    needs_journal: false,
                    ..
                }
        )
    );
    if is_settled || !is_sql(path) {
        return by_name;
    }
    let holding = named.iter().find(|folder| is_in(path, folder));
    holding.map_or(by_name, |root| {
        Some(Kind::Sql {
            root,
            needs_journal: false,
        })
    })
}

/// The root of the project is named by an empty text, and then only its own files count.
pub(super) fn is_in(path: &str, folder: &str) -> bool {
    if folder.is_empty() {
        return !path.contains('/');
    }
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

pub(crate) fn is_schema(path: &str) -> bool {
    kind(path).is_some()
}

/// `true` for each path whose change can be a finding. A `.sql` file in any folder counts, because
/// a `wrangler` file can name that folder. The config of Supabase names the schemas that strangers reach.
pub(crate) fn may_read(path: &str) -> bool {
    is_schema(path) || is_sql(path) || is_supabase_config(path)
}

/// A rollback file runs only by hand.
pub(super) fn is_rollback(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "down.sql" || name.ends_with(".down.sql")
}

/// The order of the paths, with each run of digits read as one number.
pub(super) fn natural(a: &str, b: &str) -> Ordering {
    // Flyway ends a version with `__`, so `V1__x` comes before `V1_1__x`.
    let (first, second) = (a.replacen("__", "\u{1}", 1), b.replacen("__", "\u{1}", 1));
    let (mut left, mut right) = (first.as_str(), second.as_str());
    loop {
        let after = |text| str::trim_start_matches(text, |c: char| c.is_ascii_digit());
        let (rest, other) = (after(left), after(right));
        if rest.len() < left.len() && other.len() < right.len() {
            let number = |text: &str, rest| {
                let digits = text.strip_suffix(rest).unwrap_or(text);
                let digits = digits.trim_start_matches('0');
                (digits.len(), digits.to_owned())
            };
            let by_value = number(left, rest).cmp(&number(right, other));
            if by_value != Ordering::Equal {
                return by_value;
            }
            (left, right) = (rest, other);
            continue;
        }
        let (mut x, mut y) = (left.chars(), right.chars());
        match (x.next(), y.next()) {
            (Some(p), Some(q)) if p == q => (left, right) = (x.as_str(), y.as_str()),
            (p, q) => return p.cmp(&q).then_with(|| a.cmp(b)),
        }
    }
}

/// The order in which the migrations of one folder run: the rollback files last and backwards.
pub(super) fn run_order(a: &str, b: &str) -> Ordering {
    is_rollback(a)
        .cmp(&is_rollback(b))
        .then_with(|| match is_rollback(a) {
            true => natural(b, a),
            false => natural(a, b),
        })
}

/// The migration folders that are gone from one place and stand whole at another, with the same
/// names and the same text. Gives the old paths and the new ones with their text.
pub(super) fn moved(
    old: &BTreeMap<&str, Vec<&str>>,
    gone: &BTreeMap<&str, &str>,
    added: &BTreeMap<&str, String>,
) -> (BTreeSet<String>, BTreeMap<String, String>) {
    let (mut left, mut arrived) = (BTreeSet::new(), BTreeMap::new());
    for (folder, files) in old {
        let is_gone = files.iter().all(|path| gone.contains_key(path));
        let relative: Vec<(&str, &str)> = files
            .iter()
            .filter_map(|path| Some((*path, path.strip_prefix(folder)?)))
            .collect();
        let Some((_, first)) = relative.first().filter(|_| is_gone) else {
            continue;
        };
        let at_new_place = added.keys().filter_map(|path| path.strip_suffix(first));
        let new = at_new_place.into_iter().find(|place| {
            relative.iter().all(|(path, rest)| {
                let there = added.get(format!("{place}{rest}").as_str());
                there.map(String::as_str) == gone.get(path).copied()
            })
        });
        let Some(new) = new else {
            continue;
        };
        for (path, rest) in relative {
            let to = format!("{new}{rest}");
            if let Some(text) = added.get(to.as_str()) {
                arrived.insert(to, text.clone());
                left.insert(path.to_owned());
            }
        }
    }
    (left, arrived)
}

#[cfg(test)]
mod tests {
    use super::{Kind, is_schema, kind, run_order};

    #[test]
    fn a_path_is_a_schema_file_only_by_its_name_or_its_folder() {
        for path in [
            "appwrite.json",
            "apps/shop/appwrite.config.json",
            "apps/shop/appwrite.staging.config.json",
            "migrations/1.sql",
            "supabase/migrations/1_a.SQL",
            "prisma/migrations/1_a/migration.sql",
            "api/drizzle/0001.sql",
            "src/main/resources/db/migration/V1__a.sql",
            "db/migration/V2.1__a.sql",
        ] {
            assert!(is_schema(path), "{path}");
        }
        for path in [
            "tsconfig.json",
            "appwrite.lock.json",
            "appwrite..config.json",
            "my-appwrite.config.json",
            "schema.sql",
            "migrations.sql",
            "old-migrations/1.sql",
            "migrations/1.ts",
            "migrations/meta/_journal.json",
            "node_modules/x/migrations/1.sql",
            "node_modules/x/appwrite.json",
            "db/migration/R__view.sql",
            "db/migration/V__a.sql",
            "other/migration/V1__a.sql",
        ] {
            assert!(!is_schema(path), "{path}");
        }
        let root = |path| match kind(path) {
            Some(Kind::Sql {
                root,
                needs_journal,
            }) => Some((root, needs_journal)),
            _ => None,
        };
        assert_eq!(
            root("a/migrations/b/migrations/1.sql"),
            Some(("a/migrations", false))
        );
        assert_eq!(root("a/drizzle/1.sql"), Some(("a/drizzle", true)));
        assert_eq!(
            root("drizzle/migrations/1.sql"),
            Some(("drizzle/migrations", false))
        );
        assert_eq!(
            root("x/db/migration/V1__a.sql"),
            Some(("x/db/migration", false))
        );
    }

    #[test]
    fn migrations_run_by_their_numbers_and_rollback_files_last_and_backwards() {
        let mut paths = vec![
            "m/10.down.sql",
            "m/10.up.sql",
            "m/2.down.sql",
            "m/2.up.sql",
            "m/V1_1__b.sql",
            "m/V1__a.sql",
        ];
        paths.sort_by(|a, b| run_order(a, b));
        assert_eq!(
            paths,
            [
                "m/2.up.sql",
                "m/10.up.sql",
                "m/V1__a.sql",
                "m/V1_1__b.sql",
                "m/10.down.sql",
                "m/2.down.sql",
            ]
        );
    }
}
