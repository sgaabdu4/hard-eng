//! Rule `lock-behind-manifest`: `uv.lock` was written from the packages that its `pyproject.toml` names.

use crate::git::{self, Change};
use crate::graph::{folder_of, join};
use crate::packages::List;
use crate::recordings::Finding;
use crate::work::{CheckError, base_name, has_modules_folder};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use toml::{Table, Value};

const RULE: &str = "lock-behind-manifest";
const MANIFEST: &str = "pyproject.toml";
const LOCK: &str = "uv.lock";

/// For each package the ranges that ask for it. An empty range takes any release.
type Asked = BTreeMap<String, BTreeSet<BTreeSet<String>>>;

pub(crate) fn reads(changes: &[Change]) -> bool {
    changes
        .iter()
        .any(|change| !change.deleted && [MANIFEST, LOCK].contains(&base_name(&change.path)))
}

/// The packages of each changed pair that the two files name in another way, when the base did not have the same.
pub(crate) fn judge(
    root: &Path,
    base: &str,
    changes: &[Change],
) -> Result<Vec<Finding>, CheckError> {
    let mut found = Vec::new();
    if !reads(changes) {
        return Ok(found);
    }
    let is_one = |path: &&str| {
        [MANIFEST, LOCK].contains(&base_name(path))
            && !has_modules_folder(path)
            && crate::rules::production(path)
    };
    let changed = changes.iter().map(|change| change.path.as_str());
    let folders: BTreeSet<&str> = changed.filter(is_one).map(folder_of).collect();
    for folder in folders {
        let (manifest, lock) = (join(folder, MANIFEST), join(folder, LOCK));
        let now = |file: &str| git::project_text(root, file);
        let (Some(asked), Some(held)) = (now(&manifest), now(&lock)) else {
            continue;
        };
        let mut behind = differ(&asked, &held);
        if behind.is_empty() {
            continue;
        }
        let before = |file: &str| -> Result<String, CheckError> {
            let bytes = git::file_at(root, base, file)?.unwrap_or_default();
            // A text that cannot be read was no good pair either.
            Ok(String::from_utf8(bytes).unwrap_or_default())
        };
        let old = differ(&before(&manifest)?, &before(&lock)?);
        behind.retain(|name| !old.contains(name));
        if !behind.is_empty() {
            let names: Vec<&str> = behind.iter().map(String::as_str).collect();
            found.push(Finding {
                file: lock,
                line: 1,
                rule: RULE,
                message: format!(
                    "it does not hold what {manifest} asks for: {}. Another machine then installs other packages than you tested. Run `uv lock` in that folder and commit the file",
                    names.join(", ")
                ),
            });
        }
    }
    Ok(found)
}

/// The packages that one of the two files names, or limits, in another way.
fn differ(manifest: &str, lock: &str) -> BTreeSet<String> {
    let read = || {
        let manifest: Table = manifest.parse().ok()?;
        let lock: Table = lock.parse().ok()?;
        Some((named(&manifest)?, held(&lock)?, sources(&manifest)))
    };
    let Some((named, held, sources)) = read() else {
        return BTreeSet::new();
    };
    let names = named.keys().chain(held.keys());
    let is_other = |name: &&String| match (named.get(*name), held.get(*name)) {
        // uv leaves out the range of a package that a folder or a repository gives.
        // It also writes a version with a letter in a form of its own.
        (Some(named), Some(held)) => {
            let has_letter = |part: &String| part.contains(|sign: char| sign.is_ascii_alphabetic());
            let mut parts = named.iter().chain(held).flatten();
            !sources.contains(*name) && named != held && !parts.any(has_letter)
        }
        _ => true,
    };
    names.filter(is_other).cloned().collect()
}

/// `None` when a program writes the list at the build.
fn named(manifest: &Table) -> Option<Asked> {
    let project = manifest.get("project")?.as_table()?;
    if project.contains_key("dynamic") {
        return None;
    }
    let extras = project
        .get("optional-dependencies")
        .and_then(Value::as_table);
    let lists = extras.into_iter().flat_map(Table::values);
    let lists = project.get("dependencies").into_iter().chain(lists);
    let mut asked = Asked::new();
    for text in lists.filter_map(Value::as_array).flatten() {
        let (name, range) = requirement(text.as_str()?);
        asked.entry(name).or_default().insert(range);
    }
    Some(asked)
}

/// The packages whose source the manifest names itself.
fn sources(manifest: &Table) -> BTreeSet<String> {
    let of_uv = manifest.get("tool").and_then(|tool| tool.get("uv"));
    let sources = of_uv.and_then(|uv| uv.get("sources")?.as_table());
    let names = sources.into_iter().flat_map(Table::keys);
    names.map(|name| List::PyPi.normal(name)).collect()
}

/// What the lock says that the project beside it asked for.
fn held(lock: &Table) -> Option<Asked> {
    let is_own = |package: &&Value| {
        ["virtual", "editable", "directory"].iter().any(|kind| {
            let source = package.get("source").and_then(|source| source.get(kind));
            source.and_then(Value::as_str) == Some(".")
        })
    };
    let own = lock.get("package")?.as_array()?.iter().find(is_own)?;
    let asked = own.get("metadata").and_then(|one| one.get("requires-dist"));
    let mut held = Asked::new();
    for one in asked.and_then(Value::as_array).into_iter().flatten() {
        let name = List::PyPi.normal(one.get("name")?.as_str()?);
        let limits = one.get("specifier").and_then(Value::as_str);
        held.entry(name)
            .or_default()
            .insert(range(limits.unwrap_or_default()));
    }
    Some(held)
}

/// The name and the range of `httpx[http2] >=0.27,<1 ; python_version > "3.9"`.
fn requirement(text: &str) -> (String, BTreeSet<String>) {
    let text = text.split(';').next().unwrap_or_default().trim();
    let is_part = |sign: char| sign.is_ascii_alphanumeric() || "-_.".contains(sign);
    let end = text.find(|sign| !is_part(sign)).unwrap_or(text.len());
    let name = text.get(..end).unwrap_or_default();
    let rest = text.get(end..).unwrap_or_default();
    let rest = match rest.trim_start().strip_prefix('[') {
        Some(extras) => extras.split_once(']').map_or("", |(_, rest)| rest),
        None => rest,
    };
    let limits = if rest.trim_start().starts_with('@') {
        ""
    } else {
        rest
    };
    (List::PyPi.normal(name), range(limits))
}

/// `>= 2024.01, <3` and `<3,>=2024.1` are the same range.
fn range(text: &str) -> BTreeSet<String> {
    let text = text.trim().trim_start_matches('(').trim_end_matches(')');
    let parts = text.split(',').map(|part| {
        let part: String = part.split_whitespace().collect();
        let numbers = part.split('.').map(|number| {
            let start = number.trim_start_matches(|sign: char| !sign.is_ascii_digit());
            let sign = number.strip_suffix(start).unwrap_or_default();
            let plain = start.trim_start_matches('0');
            let is_zero =
                !start.is_empty() && !plain.starts_with(|sign: char| sign.is_ascii_digit());
            format!("{sign}{}{plain}", if is_zero { "0" } else { "" })
        });
        numbers.collect::<Vec<_>>().join(".")
    });
    parts.filter(|part| !part.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::differ;

    fn lock(own: &str) -> String {
        format!(
            "version = 1\n\n[[package]]\nname = \"httpx\"\nversion = \"0.28.1\"\nsource = {{ registry = \"https://pypi.org/simple\" }}\n\n[[package]]\nname = \"api\"\nversion = \"0.1.0\"\nsource = {{ virtual = \".\" }}\n\n[package.metadata]\nrequires-dist = [{own}]\n"
        )
    }

    #[test]
    fn a_lock_that_was_not_written_from_its_manifest_is_named() {
        let manifest = |body: &str| format!("[project]\nname = \"api\"\n{body}\n");
        let httpx = "{ name = \"httpx\", specifier = \">=0.27,<1\" }";
        let rows = [
            ("dependencies = [\"httpx>=0.27,<1\"]", httpx, ""),
            ("dependencies = [\"HTTPX [http2] < 1, >= 0.27\"]", httpx, ""),
            ("dependencies = [\"httpx>=0.28\"]", httpx, "httpx"),
            ("dependencies = [\"httpx\"]", httpx, "httpx"),
            (
                "dependencies = [\"httpx>=0.27,<1\", \"rich\"]",
                httpx,
                "rich",
            ),
            ("dependencies = []", httpx, "httpx"),
            ("", "", ""),
            (
                "dependencies = [\"tz_data>=2024.01.0 ; sys_platform == 'win32'\"]",
                "{ name = \"tz-data\", marker = \"sys_platform == 'win32'\", specifier = \">=2024.1.0\" }",
                "",
            ),
            (
                "[project.optional-dependencies]\nweb = [\"httpx>=0.27,<1\"]",
                "{ name = \"httpx\", marker = \"extra == 'web'\", specifier = \">=0.27,<1\" }",
                "",
            ),
            (
                "dependencies = [\"own>=1\"]\n[tool.uv.sources]\nown = { path = \"../own\" }",
                "{ name = \"own\", directory = \"../own\" }",
                "",
            ),
            (
                "dependencies = [\"pydantic>=2.0.0-beta.1\", \"packaging>=v23.0\"]",
                "{ name = \"packaging\", specifier = \">=23.0\" }, { name = \"pydantic\", specifier = \">=2.0.0b1\" }",
                "",
            ),
            ("dynamic = [\"dependencies\"]", httpx, ""),
        ];
        for (body, own, wanted) in rows {
            let found: Vec<String> = differ(&manifest(body), &lock(own)).into_iter().collect();
            assert_eq!(found.join(", "), wanted, "{body}");
        }
        assert!(differ("[project", &lock(httpx)).is_empty());
        assert!(differ(&manifest("dependencies = [\"a\"]"), "version = 1\n").is_empty());
    }
}
