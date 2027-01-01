use crate::git::{self, DetachedCheckout};
use crate::graph;
use crate::languages::python_types::ENVIRONMENTS;
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, TempFolder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NPM: &str = ".npmrc";
const LOCKS: [&str; 2] = ["bun.lock", "bun.lockb"];
const SOURCE_KEYS: [&str; 15] = [
    "always-auth",
    "ca",
    "cafile",
    "cert",
    "certfile",
    "email",
    "http-proxy",
    "https-proxy",
    "key",
    "keyfile",
    "noproxy",
    "proxy",
    "registry",
    "strict-ssl",
    "username",
];
/// What the person signs in with to a package registry or a Git host.
const SIGN_IN: [&str; 4] = [NPM, ".gitconfig", ".git-credentials", ".netrc"];

/// One commit in a folder of its own, with the packages of its own lock file.
pub(crate) struct Prepared {
    checkout: DetachedCheckout,
    folder: TempFolder,
    root: PathBuf,
}

impl Prepared {
    /// `start` runs the package install, so the caller decides who books its memory.
    pub(crate) fn new(
        root: &Path,
        commit: &str,
        bun: &Path,
        start: impl FnMut(Command) -> std::io::Result<Output>,
    ) -> Result<Prepared, CheckError> {
        Prepared::with_app(root, commit, "", bun, start)
    }

    /// The packages come from the lock file of the root, or else from that of the app folder.
    pub(crate) fn with_app(
        root: &Path,
        commit: &str,
        app: &str,
        bun: &Path,
        mut start: impl FnMut(Command) -> std::io::Result<Output>,
    ) -> Result<Prepared, CheckError> {
        let prepared = Prepared::without_packages(root, commit)?;
        let holds = |folder: &str, name: &str| {
            git::is_project_file(&prepared.root, &graph::join(folder, name))
        };
        let has_lock = |folder: &str| LOCKS.iter().any(|name| holds(folder, name));
        let first = if !has_lock("") && !app.is_empty() && has_lock(app) {
            app.to_owned()
        } else {
            String::new()
        };
        if !holds(&first, "package.json") {
            return Ok(prepared);
        }
        let listed = graph::separate(&prepared.root)
            .into_iter()
            .filter(|folder| *folder != first);
        for folder in std::iter::once(first.clone()).chain(listed) {
            if !holds(&folder, "package.json") {
                continue;
            }
            let mut install = work::tool_command(bun, &prepared.root.join(&folder));
            install.args(["install", "--frozen-lockfile", "--ignore-scripts"]);
            prepared.leave_personal_settings(&mut install)?;
            let output = start(install).map_err(work::bun_error)?;
            if !output.status.success() {
                let (of, place) = if folder.is_empty() {
                    (String::new(), " there".to_owned())
                } else {
                    (format!(" of {folder}"), format!(" in its folder {folder}"))
                };
                return Err(CheckError(format!(
                    "the packages{of} of the commit {commit} cannot be installed from its lock file. Next step: check out that commit in another folder with git worktree add, and run bun install --frozen-lockfile --ignore-scripts{place} to see the reason."
                )));
            }
        }
        Ok(prepared)
    }

    pub(crate) fn without_packages(root: &Path, commit: &str) -> Result<Prepared, CheckError> {
        let folder = private_folder()?;
        let checkout = DetachedCheckout::new(root, &folder.path().join("tree"), commit)?;
        let inner = checkout.path().join(git::prefix(root)?);
        Ok(Prepared {
            checkout,
            folder,
            root: inner,
        })
    }

    /// A personal `.bunfig.toml` can leave packages out with exit 0. The files of `SIGN_IN` stay in use, `.npmrc` without such lines.
    fn leave_personal_settings(&self, install: &mut Command) -> Result<(), CheckError> {
        let home = self.folder.path().join("home");
        let is_new = !home.is_dir();
        if is_new {
            std::fs::create_dir(&home).map_err(work::io)?;
        }
        if let Some(own) = std::env::var_os("HOME").map(PathBuf::from) {
            install.env("BUN_INSTALL_CACHE_DIR", own.join(".bun/install/cache"));
            if is_new {
                link_sign_in(&own, &home)?;
            }
        }
        install.env("HOME", home);
        Ok(())
    }

    pub(crate) fn checkout(&self) -> &DetachedCheckout {
        &self.checkout
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
}

fn private_folder() -> Result<TempFolder, CheckError> {
    let folder = TempFolder::create("hard-eng-commit")?;
    std::fs::set_permissions(folder.path(), std::fs::Permissions::from_mode(0o700))
        .map_err(work::io)?;
    Ok(folder)
}

fn link_sign_in(own: &Path, home: &Path) -> Result<(), CheckError> {
    for name in SIGN_IN {
        let kept = own.join(name);
        if !kept.is_file() {
            continue;
        }
        if name == NPM {
            let text = std::fs::read_to_string(&kept).unwrap_or_default();
            if let Some(text) = without_choices(&text) {
                std::fs::write(home.join(name), text).map_err(work::io)?;
                continue;
            }
        }
        std::os::unix::fs::symlink(kept, home.join(name)).map_err(work::io)?;
    }
    Ok(())
}

/// The lines of an `.npmrc` that tell where packages come from and who asks for them. `None`: it has no other line.
/// A line such as `omit=dev` leaves packages out with exit 0.
fn without_choices(text: &str) -> Option<String> {
    let is_kept = |line: &&str| {
        let key = line.split('=').next().unwrap_or_default().trim();
        let key = key.trim_matches(['"', '\'']);
        let key = key.strip_suffix("[]").unwrap_or(key);
        let is_comment = key.is_empty() || key.starts_with(['#', ';']);
        is_comment || key.starts_with(['@', '/', '_']) || SOURCE_KEYS.contains(&key)
    };
    let kept: Vec<&str> = text.lines().filter(is_kept).collect();
    (kept.len() < text.lines().count()).then(|| format!("{}\n", kept.join("\n")))
}

const SOURCES: [&str; 11] = [
    "cjs", "cts", "dart", "js", "json", "jsx", "mjs", "mts", "py", "ts", "tsx",
];
/// More than this is a build or a cache, and not the input of a test.
const MOST_COPIES: usize = 2_000;
const MOST_BYTES: u64 = 64 * 1024 * 1024;

/// The source files of the project that Git ignores, in the order of their names. A new checkout has none of them.
pub(crate) fn ignored_sources(root: &Path) -> Result<BTreeSet<String>, CheckError> {
    let mut found = git::ignored_files(root)?;
    // What Flutter builds holds many files of these kinds, and no test reads them.
    let is_built = |file: &String| {
        file.match_indices("build/").any(|(at, _)| {
            file.get(..at).is_some_and(|above| {
                (above.is_empty() || above.ends_with('/'))
                    && root.join(above).join("pubspec.yaml").is_file()
            })
        })
    };
    found.retain(|file| {
        let is_source = file
            .rsplit_once('.')
            .is_some_and(|(_, end)| SOURCES.contains(&end));
        let is_hidden = file.split('/').any(|part| part.starts_with('.'));
        is_source
            && !is_hidden
            && !work::has_modules_folder(file)
            && !is_built(file)
            && !file.split('/').any(|part| part == "site-packages")
            && git::is_project_file(root, file)
    });
    Ok(found.into_iter().collect())
}

/// Whether a commit has something of its own at the place of the file, above it or below it, or holds the source
/// that a compiler made it from.
fn is_held(held: &BTreeSet<String>, file: &str) -> bool {
    let is_above = file
        .match_indices('/')
        .any(|(end, _)| file.get(..end).is_some_and(|folder| held.contains(folder)));
    let below = format!("{file}/");
    let is_below = held
        .range(below.clone()..)
        .next()
        .is_some_and(|next| next.starts_with(&below));
    let has_source = file.rsplit_once('.').is_some_and(|(stem, end)| {
        let from: &[&str] = match end {
            "js" | "jsx" => &["ts", "tsx"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            _ => &[],
        };
        from.iter()
            .any(|end| held.contains(&format!("{stem}.{end}")))
    });
    held.contains(file) || is_above || is_below || has_source
}

/// The bytes of the ignored source files, read one time, so that each checkout gets the same.
#[derive(Default)]
pub(crate) struct Copies {
    files: BTreeMap<String, Vec<u8>>,
    /// Why no file is copied although there are some.
    pub(crate) none_because: Option<String>,
}

impl Copies {
    /// A file that one of the commits holds in any form is no copy. A file that cannot be read is passed over.
    pub(crate) fn read(root: &Path, commits: &BTreeSet<&str>) -> Result<Copies, CheckError> {
        let mut found = ignored_sources(root)?;
        for commit in commits {
            if found.is_empty() {
                return Ok(Copies::default());
            }
            let held = git::files_at(root, commit, ".")?.into_iter().collect();
            found.retain(|file| !is_held(&held, file));
        }
        let size =
            |file: &String| std::fs::metadata(root.join(file)).map_or(0, |facts| facts.len());
        if found.len() > MOST_COPIES || found.iter().map(size).sum::<u64>() > MOST_BYTES {
            return Ok(Copies {
                files: BTreeMap::new(),
                none_because: Some(format!(
                    "{} source files that Git ignores are in the project, and at most {MOST_COPIES} of them, with {} MiB together, are copied, so both runs had none. Next step: when the test needs one of them, remove the others from the project folder, then run the same command again.",
                    found.len(),
                    MOST_BYTES / 1024 / 1024
                )),
            });
        }
        let bytes = found.into_iter().filter_map(|file| {
            let bytes = std::fs::read(root.join(&file)).ok()?;
            Some((file, bytes))
        });
        Ok(Copies {
            files: bytes.collect(),
            none_because: None,
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Writes the files that this checkout ignores too, because another one would change its tree. Gives their number.
    pub(crate) fn lend(&self, checkout: &Path) -> Result<usize, CheckError> {
        self.write(checkout)?;
        let ignored: BTreeSet<String> = git::ignored_files(checkout)?.into_iter().collect();
        let (kept, others): (Vec<&String>, Vec<&String>) =
            self.files.keys().partition(|file| ignored.contains(*file));
        for file in others {
            std::fs::remove_file(checkout.join(file)).map_err(work::io)?;
        }
        Ok(kept.len())
    }

    /// Whether a made Dart file of the folder is a part of another one, which does not compile without it.
    pub(crate) fn has_part_in(&self, folder: &str) -> bool {
        let is_part = |bytes: &[u8]| {
            let mut lines = bytes.split(|byte| *byte == b'\n');
            lines.any(|line| line.starts_with(b"part of "))
        };
        self.files.iter().any(|(file, bytes)| {
            file.ends_with(".dart") && file.starts_with(folder) && is_part(bytes)
        })
    }

    /// Each made Dart file with the file beside it that it was made from: `a.g.dart` and `a.dart`.
    pub(crate) fn made_dart(&self) -> impl Iterator<Item = (&String, &[u8], String)> {
        self.files.iter().filter_map(|(file, bytes)| {
            let (stem, _) = file.strip_suffix(".dart")?.rsplit_once('.')?;
            (!stem.ends_with('/')).then(|| (file, bytes.as_slice(), format!("{stem}.dart")))
        })
    }

    /// Each file with the digest of its bytes.
    pub(crate) fn digests(&self) -> Digests {
        let digest = |(file, bytes): (&String, &Vec<u8>)| (file.clone(), sha256_hex(bytes));
        self.files.iter().map(digest).collect()
    }

    pub(crate) fn write(&self, checkout: &Path) -> Result<(), CheckError> {
        for (file, bytes) in &self.files {
            let place = checkout.join(file);
            if let Some(folder) = place.parent() {
                std::fs::create_dir_all(folder).map_err(work::io)?;
            }
            std::fs::write(place, bytes).map_err(work::io)?;
        }
        Ok(())
    }
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), CheckError> {
    std::fs::create_dir(to).map_err(work::io)?;
    for entry in std::fs::read_dir(from).map_err(work::io)? {
        let entry = entry.map_err(work::io)?;
        let (kind, place) = (
            entry.file_type().map_err(work::io)?,
            to.join(entry.file_name()),
        );
        if kind.is_dir() {
            copy_folder(&entry.path(), &place)?;
        } else if kind.is_symlink() {
            let target = std::fs::read_link(entry.path()).map_err(work::io)?;
            std::os::unix::fs::symlink(target, place).map_err(work::io)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), place).map_err(work::io)?;
        }
    }
    Ok(())
}

/// Gives the checkout of a commit the Python packages that the project has now, and says whether there are some.
pub(crate) fn lend_python(root: &Path, checkout: &Path) -> Result<bool, CheckError> {
    let root = root.canonicalize().map_err(work::io)?;
    let held = git::files_at(checkout, "HEAD", ".")?;
    let folders: BTreeSet<&Path> = held
        .iter()
        .flat_map(|file| Path::new(file).ancestors().skip(1))
        .collect();
    let mut has_one = false;
    for place in folders
        .iter()
        .flat_map(|folder| ENVIRONMENTS.map(|name| folder.join(name)))
    {
        let (from, to) = (root.join(&place), checkout.join(&place));
        if !from.join("pyvenv.cfg").is_file() || to.symlink_metadata().is_ok() {
            continue;
        }
        // The digest refuses a link that leads out of the checkout.
        copy_folder(&from, &to)?;
        // The checkout can lack the line that ignores the folder.
        let ignore = to.join(".gitignore");
        // The copy can hold a link there, and a write would go through it.
        if ignore.symlink_metadata().is_ok() {
            std::fs::remove_file(&ignore).map_err(work::io)?;
        }
        std::fs::write(ignore, "*\n").map_err(work::io)?;
        has_one = true;
    }
    Ok(has_one)
}

pub(crate) type Digests = BTreeMap<String, String>;

/// The copies that a proof rests on, and the commits whose checkouts got them.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Copied {
    pub(crate) files: Digests,
    pub(crate) commits: BTreeSet<String>,
}

impl Copied {
    /// Whether a run would get the same copies now. A file that is new since then can change the result too.
    pub(crate) fn is_current(&self, root: &Path) -> bool {
        let commits = self.commits.iter().map(String::as_str).collect();
        self.files.is_empty()
            || Copies::read(root, &commits).is_ok_and(|now| now.digests() == self.files)
    }
}

#[cfg(test)]
mod tests {
    use super::{link_sign_in, private_folder, without_choices};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_the_person_reads_the_folder_and_the_install_sees_what_signs_in()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = private_folder().map_err(|error| error.0)?;
        let mode = fs::metadata(folder.path())?.permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let (own, home) = (folder.path().join("own"), folder.path().join("home"));
        fs::create_dir(&own)?;
        fs::create_dir(&home)?;
        let names = [".git-credentials", ".gitconfig", ".netrc", ".npmrc"];
        for name in names.iter().chain(&[".bunfig.toml"]) {
            fs::write(own.join(name), format!("//{name}"))?;
        }
        link_sign_in(&own, &home).map_err(|error| error.0)?;
        assert_eq!(fs::read_dir(&home)?.count(), names.len());
        for name in names {
            assert_eq!(fs::read_to_string(home.join(name))?, format!("//{name}"));
        }
        Ok(())
    }

    #[test]
    fn an_npmrc_keeps_where_packages_come_from_and_loses_which_ones() {
        let kept = "; a = b\n\nregistry = https://a.test/\n@t:registry=https://b.test/\n//b.test/:_authToken=${KEY}\n_auth=x\ncafile=/a.pem\nca[]=\"one\"\nhttp-proxy=http://c.test\n\"registry\" = https://a.test/\n";
        assert_eq!(without_choices(kept), None);
        let more = format!(
            "omit=dev\n{kept}omit[]=optional\nproduction=true\n include = peer\nonly=prod\n"
        );
        assert_eq!(without_choices(&more).as_deref(), Some(kept));
        assert_eq!(without_choices(""), None);
    }
}
