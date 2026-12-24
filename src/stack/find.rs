//! Where the backends of a project are. It reads files only.
use super::compose;
use std::path::Path;

pub(crate) const COMPOSE: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];
pub(crate) const SUPABASE: [&str; 3] = ["config.toml", "config.json", "config.jsonc"];
pub(crate) const APPWRITE: [&str; 2] = ["appwrite.config.json", "appwrite.json"];
const APPWRITE_IMAGE: &str = "appwrite/appwrite";
/// Folders whose files are not the project's own.
const OTHERS: [&str; 6] = [
    "__fixtures__",
    "fixtures",
    "node_modules",
    "testdata",
    "third_party",
    "vendor",
];

pub(crate) enum Kind {
    Supabase {
        config: String,
    },
    Appwrite {
        configs: Vec<String>,
        /// The compose file and then each override of it.
        compose: Vec<String>,
    },
}

pub(crate) struct Backend {
    /// The folder of the app that this backend belongs to.
    pub folder: String,
    pub kind: Kind,
}

impl Backend {
    pub(crate) fn files(&self) -> Vec<&str> {
        match &self.kind {
            Kind::Supabase { config } => vec![config],
            Kind::Appwrite { configs, compose } => {
                configs.iter().chain(compose).map(String::as_str).collect()
            }
        }
    }

    /// The file that a finding and a message name.
    pub(crate) fn file(&self) -> &str {
        self.files().first().copied().unwrap_or_default()
    }
}

#[derive(Default)]
pub(crate) struct Found {
    pub backends: Vec<Backend>,
    /// Compose files that name an Appwrite image and cannot be read.
    pub unread: Vec<String>,
}

pub(crate) fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

pub(crate) fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// The folder and each folder above it, up to the root.
pub(crate) fn upward(folder: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(folder), |at| (!at.is_empty()).then(|| split(at).0))
}

pub(crate) fn is_own(path: &str) -> bool {
    !path.split('/').any(|part| OTHERS.contains(&part))
}

// A listing by Git is one process more on every check, so a project with no config file of a backend gets none.
pub(crate) fn may_have_backend(root: &Path) -> bool {
    let mut open = vec![root.to_owned()];
    while let Some(folder) = open.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        let is_supabase = folder.file_name().is_some_and(|name| name == "supabase");
        for entry in entries.flatten() {
            let held = entry.file_name();
            let Some(name) = held.to_str() else { continue };
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if !name.starts_with('.') && !OTHERS.contains(&name) && name != "target" {
                    open.push(entry.path());
                }
            } else if APPWRITE.contains(&name) || is_supabase && SUPABASE.contains(&name) {
                return true;
            }
        }
    }
    false
}

fn overrides<'f>(files: &'f [String], compose: &str) -> impl Iterator<Item = &'f String> {
    let (folder, name) = split(compose);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let names = ["yaml", "yml"].map(|end| joined(folder, &format!("{stem}.override.{end}")));
    files.iter().filter(move |file| names.contains(file))
}

/// The compose file of each folder that Docker takes, when it names an Appwrite image.
fn composes(
    files: &[String],
    read: &dyn Fn(&str) -> Option<String>,
    unread: &mut Vec<String>,
) -> Vec<Vec<String>> {
    let mut folders: Vec<&str> = files
        .iter()
        .filter(|file| is_own(file) && COMPOSE.contains(&split(file).1))
        .map(|file| split(file).0)
        .collect();
    folders.sort_unstable();
    folders.dedup();
    let mut found = Vec::new();
    for folder in folders {
        let Some(main) = COMPOSE
            .iter()
            .map(|name| joined(folder, name))
            .find(|path| files.contains(path))
        else {
            continue;
        };
        let group: Vec<String> = std::iter::once(main.clone())
            .chain(overrides(files, &main).cloned())
            .collect();
        for path in &group {
            let text = read(path).unwrap_or_default();
            match compose::names_image(&text, APPWRITE_IMAGE) {
                Ok(true) => {
                    found.push(group.clone());
                    break;
                }
                Ok(false) => {}
                Err(_) if text.contains(APPWRITE_IMAGE) => unread.push(path.clone()),
                Err(_) => {}
            }
        }
    }
    found
}

/// How many folders from the root both paths share.
fn shared(one: &str, two: &str) -> usize {
    one.split('/')
        .zip(two.split('/'))
        .take_while(|(one, two)| one == two && !one.is_empty())
        .count()
}

pub(crate) fn find(files: &[String], read: &dyn Fn(&str) -> Option<String>) -> Found {
    let mut found = Found::default();
    let mut folders: Vec<&str> = Vec::new();
    for name in SUPABASE {
        for file in files.iter().filter(|file| is_own(file)) {
            let (parent, last) = split(file);
            let (folder, supabase) = split(parent);
            if last == name && supabase == "supabase" && !folders.contains(&folder) {
                folders.push(folder);
                found.backends.push(Backend {
                    folder: folder.to_owned(),
                    kind: Kind::Supabase {
                        config: file.clone(),
                    },
                });
            }
        }
    }
    let mut configs: Vec<&String> = files
        .iter()
        .filter(|file| is_own(file) && APPWRITE.contains(&split(file).1))
        .collect();
    for compose in composes(files, read, &mut found.unread) {
        let at = split(compose.first().map_or("", String::as_str)).0;
        let rank = |config: &&String| {
            let folder = split(config).0;
            (
                shared(folder, at),
                std::cmp::Reverse(folder.split('/').count()),
            )
        };
        let best = configs.iter().map(rank).max();
        let chosen: Vec<String> = configs
            .iter()
            .filter(|config| Some(rank(config)) == best)
            .map(|config| (*config).clone())
            .collect();
        configs.retain(|config| !chosen.contains(config));
        let folder = chosen.first().map_or(at, |config| split(config).0);
        found.backends.push(Backend {
            folder: folder.to_owned(),
            kind: Kind::Appwrite {
                configs: chosen,
                compose,
            },
        });
    }
    found
        .backends
        .extend(configs.into_iter().map(|config| Backend {
            folder: split(config).0.to_owned(),
            kind: Kind::Appwrite {
                configs: vec![config.clone()],
                compose: Vec::new(),
            },
        }));
    found
}
