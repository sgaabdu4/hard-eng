//! The locks of Python, Dart and Deno: which release of which package a project uses.
use crate::packages::{List, Lock, Package};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Folders of a test hold locks that are made up on purpose.
const TEST_FOLDERS: [&str; 6] = [
    "test",
    "tests",
    "__tests__",
    "fixtures",
    "__fixtures__",
    "testdata",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Uv,
    /// Also the one of PDM, which has the same table.
    Poetry,
    Pylock,
    Pipfile,
    Requirements,
    Pub,
    Deno,
}

pub(crate) fn is_made_up(path: &str) -> bool {
    let mut folders = path.split('/').rev().skip(1);
    folders.any(|folder| TEST_FOLDERS.contains(&folder))
}

/// `None`: no lock of these languages, or one that a test made up.
pub(crate) fn format(path: &str) -> Option<Format> {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    if is_made_up(path) || folders.split('/').any(|folder| folder == "node_modules") {
        return None;
    }
    let is_requirements = name.ends_with(".txt")
        && (name.starts_with("requirements") || folders.rsplit('/').next() == Some("requirements"));
    match name {
        "uv.lock" => Some(Format::Uv),
        "poetry.lock" | "pdm.lock" => Some(Format::Poetry),
        "pylock.toml" => Some(Format::Pylock),
        "Pipfile.lock" => Some(Format::Pipfile),
        "pubspec.lock" => Some(Format::Pub),
        "deno.lock" => Some(Format::Deno),
        _ => is_requirements.then_some(Format::Requirements),
    }
}

impl Format {
    pub(crate) fn list(self) -> List {
        match self {
            Format::Pub => List::Pub,
            Format::Deno => List::Npm,
            _ => List::PyPi,
        }
    }
}

#[derive(Deserialize)]
struct Tables {
    #[serde(default, alias = "packages")]
    package: Vec<toml::Table>,
}

type Pairs = Vec<(String, String)>;

/// Each package with its release that comes from a registry.
pub(crate) fn read(path: &str, format: Format, text: &str) -> Result<Lock, String> {
    let pairs = match format {
        Format::Uv | Format::Poetry | Format::Pylock => tables(format, text),
        Format::Pipfile => pipfile(text),
        Format::Requirements => Ok(requirements(text)),
        Format::Pub => pubspec(text),
        Format::Deno => deno(text),
    };
    let pairs =
        pairs.map_err(|why| format!("{path} cannot be read: {}", crate::plain::one_line(&why)))?;
    let list = format.list();
    let published = pairs.into_iter().map(|(name, version)| Package {
        name: list.normal(&name),
        version,
        integrity: String::new(),
    });
    Ok(Lock {
        published: published.collect(),
        list,
        ..Lock::default()
    })
}

fn tables(format: Format, text: &str) -> Result<Pairs, String> {
    let read: Tables = toml::from_str(text).map_err(|error| error.to_string())?;
    let is_published = |package: &toml::Table| match format {
        Format::Uv => package
            .get("source")
            .is_some_and(|source| source.get("registry").is_some()),
        Format::Pylock => !["vcs", "directory", "archive"]
            .iter()
            .any(|key| package.contains_key(*key)),
        _ => {
            let kind = package.get("source").and_then(|source| source.get("type"));
            kind.is_none_or(|kind| kind.as_str() == Some("legacy"))
                && !["git", "path", "url"]
                    .iter()
                    .any(|key| package.contains_key(*key))
        }
    };
    let word = |package: &toml::Table, key: &str| Some(package.get(key)?.as_str()?.to_owned());
    let published = read.package.iter().filter(|package| is_published(package));
    published
        .map(|package| word(package, "name").zip(word(package, "version")))
        .collect::<Option<_>>()
        .ok_or_else(|| "a package has no name or no version".into())
}

fn pipfile(text: &str) -> Result<Pairs, String> {
    let file = crate::plain::object(text)?;
    let groups = file.iter().filter(|(name, _)| *name != "_meta");
    let packages = groups.filter_map(|(_, group)| group.as_object()).flatten();
    let pinned = packages.filter_map(|(name, package)| {
        let version = package.get("version")?.as_str()?.strip_prefix("==")?;
        Some((name.clone(), version.to_owned()))
    });
    Ok(pinned.collect())
}

/// Only a line that names one release says what is installed.
fn requirements(text: &str) -> Pairs {
    let pinned = text.lines().filter_map(|line| {
        let line = line.split(" #").next()?.split(';').next()?;
        let (name, version) = line.trim().split_once("==")?;
        let name = name.split('[').next()?.trim();
        let version = version.trim_start_matches('=').split_whitespace().next()?;
        let is_word = |text: &str, more: &str| {
            text.starts_with(|first: char| first.is_ascii_alphanumeric())
                && text
                    .chars()
                    .all(|one| one.is_ascii_alphanumeric() || more.contains(one))
        };
        (is_word(name, "-_.") && is_word(version, "-_.+!"))
            .then(|| (name.to_owned(), version.to_owned()))
    });
    pinned.collect()
}

#[derive(Deserialize)]
struct Pubspec {
    #[serde(default)]
    packages: BTreeMap<String, Hosted>,
}

#[derive(Deserialize)]
struct Hosted {
    source: String,
    version: String,
}

fn pubspec(text: &str) -> Result<Pairs, String> {
    let file: Pubspec = yaml_serde::from_str(text).map_err(|error| error.to_string())?;
    let hosted = file
        .packages
        .into_iter()
        .filter(|(_, package)| package.source == "hosted");
    Ok(hosted
        .map(|(name, package)| (name, package.version))
        .collect())
}

/// The packages of npm. No list of known faults covers those of JSR.
fn deno(text: &str) -> Result<Pairs, String> {
    let file = crate::plain::object(text)?;
    let version = file.get("version").and_then(Value::as_str);
    let packages = match version {
        Some("2") => file.get("npm").and_then(|npm| npm.get("packages")),
        Some("3") => file.get("packages").and_then(|all| all.get("npm")),
        Some("4" | "5") => file.get("npm"),
        _ => return Err("it has a version that the program does not know".into()),
    };
    let Some(packages) = packages else {
        return Ok(Pairs::new());
    };
    let packages = packages
        .as_object()
        .ok_or("its npm packages are no table")?;
    let read = packages.keys().map(|key| {
        let at = key.get(1..)?.find('@')? + 1;
        // The packages that it was resolved with stand behind the version.
        let version = key.get(at + 1..)?.split('_').next()?;
        Some((key.get(..at)?.to_owned(), version.to_owned()))
    });
    read.collect::<Option<_>>()
        .ok_or_else(|| "a package has no version".into())
}

/// Only the place that is shown.
pub(crate) fn line_of(text: &str, list: List, name: &str) -> usize {
    let names = |line: &str| {
        let line = line.trim_start_matches([' ', '"', '\'']);
        let line = line.strip_prefix("name = \"").unwrap_or(line);
        let end = line
            .char_indices()
            .find(|(at, one)| *at > 0 && !one.is_ascii_alphanumeric() && !"-_./".contains(*one))
            .map_or(line.len(), |(at, _)| at);
        line.get(..end)
            .is_some_and(|word| list.normal(word) == name)
    };
    text.lines().position(names).map_or(1, |at| at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(path: &str, text: &str) -> Result<Vec<String>, String> {
        let format = format(path).ok_or("no lock")?;
        let lock = read(path, format, text)?;
        let id = |package: &Package| format!("{}@{}", package.name, package.version);
        Ok(lock.published.iter().map(id).collect())
    }

    #[test]
    fn each_lock_names_its_published_packages_and_no_other() -> Result<(), String> {
        let uv = "version = 1\n[[package]]\nname = \"app\"\nsource = { virtual = \".\" }\n\
            [[package]]\nname = \"Zope.Event\"\nversion = \"5.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n\
            [[package]]\nname = \"g\"\nversion = \"1.0\"\nsource = { git = \"https://example.invalid/g\" }\n";
        assert_eq!(ids("api/uv.lock", uv)?, ["zope-event@5.0"]);
        let poetry = "[[package]]\nname = \"jinja2\"\nversion = \"2.4.1\"\n[[package]]\nname = \"own\"\nversion = \"1\"\n\
            [package.source]\ntype = \"directory\"\nurl = \"own\"\n";
        assert_eq!(ids("poetry.lock", poetry)?, ["jinja2@2.4.1"]);
        let pdm = "[[package]]\nname = \"a\"\nversion = \"1\"\n[[package]]\nname = \"b\"\nversion = \"1\"\npath = \"./b\"\n";
        assert_eq!(ids("pdm.lock", pdm)?, ["a@1"]);
        let pylock = "lock-version = \"1.0\"\n[[packages]]\nname = \"a\"\nversion = \"1\"\n\
            [[packages]]\nname = \"b\"\n[packages.directory]\npath = \"b\"\n";
        assert_eq!(ids("pylock.toml", pylock)?, ["a@1"]);
        let pipfile = r#"{"_meta": {"x": {"version": "==9"}}, "default": {"a": {"version": "==1.2"}, "b": {"git": "x"}}, "develop": {"c": {"version": "==3"}}}"#;
        assert_eq!(ids("Pipfile.lock", pipfile)?, ["a@1.2", "c@3"]);
        let requirements = "# a==1\n-r other.txt\nJinja2[i18n]==2.4.1 \\\n    --hash=sha256:aa\nflask\nrequests>=2\n\
            torch==2.1+cpu ; python_version > '3'\ndjango==4.*\nx @ https://example.invalid/x==1\n";
        for path in ["requirements-dev.txt", "requirements/prod.txt"] {
            assert_eq!(ids(path, requirements)?, ["jinja2@2.4.1", "torch@2.1+cpu"]);
        }
        let pubspec = "packages:\n  http:\n    dependency: \"direct main\"\n    source: hosted\n    version: \"0.13.2\"\n  \
            flutter:\n    dependency: \"direct main\"\n    source: sdk\n    version: \"0.0.0\"\n";
        assert_eq!(ids("app/pubspec.lock", pubspec)?, ["http@0.13.2"]);
        let npm = r#"{"lodash@4.17.15": {}, "@s/a@1.0.0_react@18.0.0": {}}"#;
        let two = ["@s/a@1.0.0", "lodash@4.17.15"];
        for text in [
            format!(r#"{{"version": "5", "jsr": {{"@std/a@1.0.0": {{}}}}, "npm": {npm}}}"#),
            format!(r#"{{"version": "3", "packages": {{"npm": {npm}}}}}"#),
            format!(r#"{{"version": "2", "npm": {{"packages": {npm}}}}}"#),
        ] {
            assert_eq!(ids("deno.lock", &text)?, two);
        }
        assert!(ids("deno.lock", r#"{"version": "99"}"#).is_err());
        assert!(ids("uv.lock", "[[package]]\nname").is_err());
        for path in [
            "tests/fixtures/uv.lock",
            "a/node_modules/b/deno.lock",
            "notes.txt",
        ] {
            assert_eq!(format(path), None);
        }
        Ok(())
    }

    #[test]
    fn the_line_of_a_package_is_the_one_with_its_whole_name() {
        let uv = "[[package]]\nname = \"zope-event-more\"\n\n[[package]]\nname = \"Zope.Event\"\n";
        assert_eq!(line_of(uv, List::PyPi, "zope-event"), 5);
        assert_eq!(
            line_of("packages:\n  http2:\n  http:\n", List::Pub, "http"),
            3
        );
        assert_eq!(line_of("a==1\nJinja2==2\n", List::PyPi, "jinja2"), 2);
        assert_eq!(line_of("a==1\n", List::PyPi, "gone"), 1);
    }
}
