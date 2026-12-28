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
const PYTHON: &str = "requires-python";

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
                    "it does not hold what {manifest} asks for: {}. Another machine then installs other packages than you tested. Run `uv lock` in that folder and commit the file. If it leaves requires-python as it is, `uv lock --upgrade` writes it, with newer packages",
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
        let mut both = (named(&manifest)?, held(&lock)?);
        if let Some(groups) = grouped(&manifest) {
            both.0.extend(groups);
            both.1.extend(held_groups(&lock)?);
        }
        let python = [
            manifest.get("project").and_then(|one| one.get(PYTHON)),
            lock.get(PYTHON),
        ];
        // uv joins the ranges of a workspace.
        let is_python_other = of_uv(&manifest, "workspace").is_none()
            && match python.map(|one| versions(one?.as_str()?)) {
                [Some(of_manifest), Some(of_lock)] => {
                    ends(&of_manifest) != ends(&of_lock)
                        || both_take(&of_manifest, &of_lock) != of_manifest
                }
                _ => false,
            };
        Some((both, sources(&manifest), is_python_other))
    };
    let Some(((named, held), sources, is_python_other)) = read() else {
        return BTreeSet::new();
    };
    let names = named.keys().chain(held.keys());
    let is_other = |name: &&String| match (named.get(*name), held.get(*name)) {
        // uv leaves out the range of a package that a folder or a repository gives.
        // It also writes a version with a letter in a form of its own.
        (Some(named), Some(held)) => {
            let has_letter = |part: &String| part.contains(|sign: char| sign.is_ascii_alphabetic());
            let mut parts = named.iter().chain(held).flatten();
            !sources.contains(plain(name)) && named != held && !parts.any(has_letter)
        }
        _ => true,
    };
    let python = is_python_other.then(|| PYTHON.to_owned());
    names.filter(is_other).cloned().chain(python).collect()
}

/// `rich` of `rich (group dev)`.
fn plain(name: &str) -> &str {
    name.split(' ').next().unwrap_or_default()
}

fn of_group(name: &str, group: &str) -> String {
    format!("{name} (group {})", List::PyPi.normal(group))
}

fn of_uv<'t>(manifest: &'t Table, key: &str) -> Option<&'t Value> {
    manifest.get("tool")?.get("uv")?.get(key)
}

/// The packages of each `[dependency-groups]`, a group with the packages of those that it includes. `None` when a part is not known.
fn grouped(manifest: &Table) -> Option<Asked> {
    // uv joins its own older list with the group `dev`.
    if of_uv(manifest, "dev-dependencies").is_some() {
        return None;
    }
    let mut asked = Asked::new();
    let Some(groups) = manifest.get("dependency-groups") else {
        return Some(asked);
    };
    let groups: BTreeMap<String, &Vec<Value>> = groups
        .as_table()?
        .iter()
        .map(|(name, list)| Some((List::PyPi.normal(name), list.as_array()?)))
        .collect::<Option<_>>()?;
    for name in groups.keys() {
        let (mut pending, mut seen) = (vec![name.clone()], BTreeSet::new());
        while let Some(group) = pending.pop() {
            if !seen.insert(group.clone()) {
                continue;
            }
            for one in *groups.get(&group)? {
                if let Some(other) = one.get("include-group") {
                    pending.push(List::PyPi.normal(other.as_str()?));
                    continue;
                }
                let (package, range) = requirement(one.as_str()?);
                asked
                    .entry(of_group(&package, name))
                    .or_default()
                    .insert(range);
            }
        }
    }
    Some(asked)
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
    let sources = of_uv(manifest, "sources").and_then(Value::as_table);
    let names = sources.into_iter().flat_map(Table::keys);
    names.map(|name| List::PyPi.normal(name)).collect()
}

/// The part of the lock that says what the project beside it asked for.
fn own_metadata(lock: &Table) -> Option<Option<&Value>> {
    let is_own = |package: &&Value| {
        ["virtual", "editable", "directory"].iter().any(|kind| {
            let source = package.get("source").and_then(|source| source.get(kind));
            source.and_then(Value::as_str) == Some(".")
        })
    };
    let own = lock.get("package")?.as_array()?.iter().find(is_own)?;
    Some(own.get("metadata"))
}

fn held(lock: &Table) -> Option<Asked> {
    let asked = own_metadata(lock)?.and_then(|one| one.get("requires-dist"));
    let mut held = Asked::new();
    for one in asked.and_then(Value::as_array).into_iter().flatten() {
        let (name, range) = locked(one)?;
        held.entry(name).or_default().insert(range);
    }
    Some(held)
}

fn held_groups(lock: &Table) -> Option<Asked> {
    let groups = own_metadata(lock)?.and_then(|one| one.get("requires-dev")?.as_table());
    let mut held = Asked::new();
    for (group, list) in groups.into_iter().flatten() {
        for one in list.as_array()? {
            let (name, range) = locked(one)?;
            held.entry(of_group(&name, group))
                .or_default()
                .insert(range);
        }
    }
    Some(held)
}

fn locked(one: &Value) -> Option<(String, BTreeSet<String>)> {
    let limits = one.get("specifier").and_then(Value::as_str);
    let name = List::PyPi.normal(one.get("name")?.as_str()?);
    Some((name, range(limits.unwrap_or_default())))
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

/// A place between two versions: before the version, or after it with `true`. `None` is the open end.
type Cut = (Vec<u32>, bool);
type Versions = Vec<(Cut, Option<Cut>)>;

/// The versions that a range takes, because uv writes `>=3.11,<3.12` as `==3.11.*`. `None` for a
/// form that is not known, such as a version with a letter.
fn versions(text: &str) -> Option<Versions> {
    let mut taken: Versions = vec![((Vec::new(), false), None)];
    for part in text.split(',').map(str::trim).filter(|one| !one.is_empty()) {
        let start = part.find(|sign| !"<>=!~".contains(sign))?;
        let (sign, version) = part.split_at_checked(start)?;
        let part = of_part(sign, version.trim())?;
        taken = both_take(&taken, &part);
    }
    Some(taken)
}

fn both_take(one: &Versions, other: &Versions) -> Versions {
    one.iter()
        .flat_map(|one| other.iter().filter_map(move |other| shared(one, other)))
        .collect()
}

/// The start and the end of a range. A gap between them that the lock lacks stops no install, and `uv lock` never adds it
/// to a lock that is there (uv 0.11.32 and 0.14.0).
fn ends(all: &Versions) -> (Option<&Cut>, Option<&Cut>) {
    let start = all.first().map(|(start, _)| start);
    (start, all.last().and_then(|(_, end)| end.as_ref()))
}

fn of_part(sign: &str, version: &str) -> Option<Versions> {
    let (version, is_any) = version
        .strip_suffix(".*")
        .map_or((version, false), |version| (version, true));
    let numbers: Vec<u32> = version
        .split('.')
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;
    let least: Cut = (Vec::new(), false);
    let (before, after) = (cut(numbers.clone(), false), cut(numbers.clone(), true));
    // The end of all versions that begin with these numbers.
    let next = |mut numbers: Vec<u32>| {
        let last = numbers.last_mut()?;
        *last = last.checked_add(1)?;
        Some(cut(numbers, false))
    };
    let end = if is_any {
        next(numbers.clone())?
    } else {
        after.clone()
    };
    Some(match (sign, is_any) {
        (">=", false) => vec![(before, None)],
        (">", false) => vec![(after, None)],
        ("<", false) => vec![(least, Some(before))],
        ("<=", false) => vec![(least, Some(after))],
        ("==", _) => vec![(before, Some(end))],
        ("!=", _) => vec![(least, Some(before)), (end, None)],
        ("~=", false) if numbers.len() > 1 => {
            let mut series = numbers;
            series.pop();
            vec![(before, Some(next(series)?))]
        }
        _ => return None,
    })
}

/// `3.11` and `3.11.0` are the same version.
fn cut(mut numbers: Vec<u32>, is_after: bool) -> Cut {
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    (numbers, is_after)
}

fn shared(one: &(Cut, Option<Cut>), other: &(Cut, Option<Cut>)) -> Option<(Cut, Option<Cut>)> {
    let start = one.0.clone().max(other.0.clone());
    let end = one.1.iter().chain(&other.1).min().cloned();
    end.as_ref()
        .is_none_or(|end| start < *end)
        .then_some((start, end))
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

    #[test]
    fn a_lock_behind_a_group_or_the_python_of_its_manifest_is_named() {
        let own = "{ name = \"httpx\" }";
        let held = |python: &str, groups: &str| {
            let lock = lock(own).replacen(
                "version = 1\n",
                &format!("version = 1\nrequires-python = \"{python}\"\n"),
                1,
            );
            format!("{lock}\n[package.metadata.requires-dev]\n{groups}\n")
        };
        let manifest = |python: &str, rest: &str| {
            format!(
                "[project]\nname = \"api\"\nrequires-python = \"{python}\"\ndependencies = [\"httpx\"]\n{rest}\n"
            )
        };
        let both = "dev = [{ name = \"iniconfig\", specifier = \">=2\" }, { name = \"six\" }]\ntest = [{ name = \"iniconfig\", specifier = \">=2\" }]\nempty-g = []";
        let groups = "[dependency-groups]\ntest = [\"iniconfig>=2\"]\ndev = [\"six\", { include-group = \"test\" }]\nEmpty_G = []";
        let rows = [
            (">=3.11", groups.to_owned(), ">=3.11", ""),
            ("<3.14, >=3.10", groups.to_owned(), ">=3.10, <3.14", ""),
            ("<4,>=3.12,>=3.11", groups.to_owned(), ">=3.12, <4", ""),
            ("~=3.11", groups.to_owned(), ">=3.11, <4", ""),
            (">=3.13", groups.to_owned(), ">=3.11", "requires-python"),
            // The right side is what uv 0.14.0 wrote for the left one.
            (">=3.11,<3.12", groups.to_owned(), "==3.11.*", ""),
            (">=3.11.0,<3.12.0", groups.to_owned(), "==3.11.*", ""),
            ("~=3.11.0", groups.to_owned(), "==3.11.*", ""),
            ("~=3.11.4", groups.to_owned(), ">=3.11.4, <3.12", ""),
            ("==3.*", groups.to_owned(), ">=3, <4", ""),
            (">=3.10,<3.12,!=3.11.*", groups.to_owned(), "==3.10.*", ""),
            (">=3.10,!=3.10.*,<4", groups.to_owned(), ">=3.11, <4", ""),
            (">=3.10,!=3.10.0", groups.to_owned(), ">3.10.0", ""),
            (
                ">=3.11,<3.12,!=3.11.3",
                groups.to_owned(),
                "==3.11.*, !=3.11.3",
                "",
            ),
            // `uv lock` changes none of the first four locks. The last two of them keep out a Python that the manifest takes.
            (">=3.9,!=3.10.*,!=3.11.*", groups.to_owned(), ">=3.9", ""),
            (">=3.9,!=3.10.*", groups.to_owned(), ">=3.9", ""),
            (
                ">=3.9",
                groups.to_owned(),
                ">=3.9, !=3.10.*",
                "requires-python",
            ),
            (
                ">=3.9,!=3.11.*",
                groups.to_owned(),
                ">=3.9, !=3.10.*",
                "requires-python",
            ),
            (
                ">=3.9,!=3.10.*,<3.14",
                groups.to_owned(),
                ">=3.9, !=3.10.*",
                "requires-python",
            ),
            (
                ">=3.9,!=3.10.*",
                groups.to_owned(),
                ">=3.10",
                "requires-python",
            ),
            (">=3.11.0b1", groups.to_owned(), ">=3.11.0", ""),
            (
                ">=3.11,<3.13",
                groups.to_owned(),
                "==3.11.*",
                "requires-python",
            ),
            (
                ">=3.11.2,<3.12",
                groups.to_owned(),
                "==3.11.*",
                "requires-python",
            ),
            ("~=3.12", groups.to_owned(), ">=3.11, <4", "requires-python"),
            (
                ">=3.11,<=3.12",
                groups.to_owned(),
                "==3.11.*",
                "requires-python",
            ),
            (
                "<4,>=3.12,>=3.11",
                groups.to_owned(),
                ">=3.11, <4",
                "requires-python",
            ),
            (
                ">=3.11",
                groups.replace("\"six\"", "\"six\", \"rich\""),
                ">=3.11",
                "rich (group dev)",
            ),
            (
                ">=3.11",
                String::new(),
                ">=3.11",
                "iniconfig (group dev), iniconfig (group test), six (group dev)",
            ),
            (
                ">=3.11",
                "[tool.uv]\ndev-dependencies = [\"a\"]".to_owned(),
                ">=3.11",
                "",
            ),
            (
                ">=3.13",
                format!("{groups}\n[tool.uv.workspace]\nmembers = [\"a\"]"),
                ">=3.11",
                "",
            ),
        ];
        for (python, rest, locked, wanted) in rows {
            let found = differ(&manifest(python, &rest), &held(locked, both));
            let found: Vec<String> = found.into_iter().collect();
            assert_eq!(found.join(", "), wanted, "{python} {rest}");
        }
    }
}
