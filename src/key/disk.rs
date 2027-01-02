use super::{
    MODE_BITS, Repair, Store, Unnamed, above_root, git, installed, join, sha256_hex, text_of,
    unnamed, work,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

mod settings;
pub(crate) use settings::{Packages, Verdicts, refuses_all};

const FILE_BATCH: usize = 256;
const READS: usize = 20;
const FEW: usize = 32;

/// The checkout that `Disk::start` read, and its digest.
static FIRST: std::sync::OnceLock<(PathBuf, String)> = std::sync::OnceLock::new();

/// Says of a link that leaves the folder if its text and target path are all that counts.
type Unread<'a> = &'a (dyn Fn(&Path) -> bool + Sync);

pub(crate) struct Disk {
    pub(super) digest: String,
    pub(super) changed: Option<String>,
    prefix: String,
    verdicts: Verdicts,
    entries: Arc<Vec<Entry>>,
    settings: BTreeSet<String>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
struct Stat {
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
    inode: u64,
    device: u64,
    mode: u32,
}

/// Installs share one file through hard links, and each sets its rights by the umask of its own run. So of an
/// installed file only the right to run it counts, as Git counts it.
fn mode_of(path: &Path, mode: u32) -> u32 {
    const SHARED: u32 = 0o777;
    if !path.iter().any(|part| part == "node_modules") {
        return mode & MODE_BITS;
    }
    let plain = if mode & 0o100 == 0 { 0o644 } else { 0o755 };
    mode & MODE_BITS & !SHARED | plain
}

/// A file that went away after its folder was listed is a change like new bytes.
fn lost(error: &std::io::Error, why: String) -> Unnamed {
    match error.kind() {
        std::io::ErrorKind::NotFound => Repair::Changed.refuse(why),
        _ => unnamed(why),
    }
}

impl Stat {
    fn read(path: &Path) -> Result<Self, Unnamed> {
        Self::from_metadata(path, fs::symlink_metadata(path))
    }

    fn from_metadata(
        path: &Path,
        metadata: std::io::Result<fs::Metadata>,
    ) -> Result<Self, Unnamed> {
        let m = metadata.map_err(|e| lost(&e, format!("{}: {e}", git::shown(path))))?;
        if !m.is_file() {
            return Err(
                Repair::Special.refuse(format!("{} is not a regular file", git::shown(path)))
            );
        }
        Ok(Self {
            size: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
            inode: m.ino(),
            device: m.dev(),
            mode: mode_of(path, m.mode()),
        })
    }

    /// The same file, of which only the ctime moved.
    fn is_linked_copy_of(&self, old: &Self) -> bool {
        self.size == old.size
            && self.mtime == old.mtime
            && self.inode == old.inode
            && self.device == old.device
            && self.mode == old.mode
    }

    fn stable(&self, written: i64) -> bool {
        let cutoff = written.saturating_sub(1);
        self.ctime.0 > 0 && self.ctime.0 < cutoff && self.mtime.0 < cutoff
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct Entry {
    path: String,
    stat: Option<Stat>,
    value: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    written: i64,
    prefix: String,
    digest: String,
    entries: Vec<Entry>,
}

impl Index {
    fn matches(&self, current: &Index) -> bool {
        self.prefix == current.prefix
            && self.entries.len() == current.entries.len()
            && self.entries.iter().zip(&current.entries).all(|(old, now)| {
                old.path == now.path
                    && old.stat == now.stat
                    && match &now.stat {
                        Some(stat) => stat.stable(self.written),
                        None => old.value == now.value,
                    }
            })
    }

    fn start(prefix: String) -> Self {
        let written = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .unwrap_or_default();
        Self {
            written,
            prefix,
            ..Self::default()
        }
    }

    /// Every path, with the metadata of each file when there are workers.
    fn list(
        &mut self,
        place: &Scope<'_>,
        workers: usize,
        mut validate: impl FnMut(&Path, bool) -> Result<(), Unnamed>,
    ) -> Result<(), Unnamed> {
        walk(place, &mut self.entries, workers)?;
        for entry in &self.entries {
            validate(Path::new(&entry.path), entry.value.starts_with("link "))?;
        }
        if workers > 0 && self.entries.iter().any(Entry::needs_stat) {
            in_parallel(&mut self.entries, |entry, _| {
                if entry.needs_stat() {
                    entry.stat = Some(Stat::read(&place.root.join(&entry.path))?);
                }
                Ok(())
            })?;
        }
        self.entries.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }

    fn hash(&mut self, root: &Path, prior: &Index, when: When) -> Result<(), Unnamed> {
        in_parallel(&mut self.entries, |entry, i| {
            let mut read = entry.hash(root, prior, i, when);
            // A log grows on while it is read. Its bytes at one moment are enough when no job runs yet.
            for _ in 0..READS {
                if when == When::BesideJobs || !read.as_ref().is_err_and(Unnamed::is_moved) {
                    break;
                }
                read = entry.hash(root, prior, i, when);
            }
            read.map(|_| ())
        })
    }

    fn seal(&mut self) {
        let mut body = format!("project {:?}\n", self.prefix);
        for entry in &self.entries {
            body.push_str(&entry.line());
        }
        self.digest = sha256_hex(body.as_bytes());
    }

    /// The same files as `last`, of which too few are read again each time to be worth a new index.
    fn is_as(&self, last: &Self) -> bool {
        let is_new = |entry: &&Entry| {
            let stat = entry.stat.as_ref();
            stat.is_some_and(|stat| !stat.stable(last.written))
        };
        self.prefix == last.prefix
            && self.entries == last.entries
            && last.entries.iter().filter(is_new).count() <= FEW
    }

    fn load(path: &Path) -> Option<Self> {
        let data = fs::read(path).ok()?;
        let (sum, body) = data.split_at_checked(64)?;
        if sha256_hex(body).as_bytes() != sum {
            return None;
        }
        serde_json::from_slice(body).ok()
    }
    fn save(&self, path: &Path) {
        let mut data = vec![0; 64];
        if serde_json::to_writer(&mut data, self).is_ok() {
            let (sum, body) = data.split_at_mut(64);
            sum.copy_from_slice(sha256_hex(body).as_bytes());
            let _ = Store::save_stats(path, &data);
        }
    }
    fn changed(&self, old: &Self) -> Option<String> {
        let mut before = old.entries.iter().peekable();
        let mut after = self.entries.iter().peekable();
        loop {
            let (a, b) = (before.peek(), after.peek());
            let path = match (a, b) {
                (None, None) => return None,
                (Some(a), Some(b)) if a.path == b.path => {
                    let different = a.value != b.value || a.mode() != b.mode();
                    let path = &a.path;
                    before.next();
                    after.next();
                    if !different {
                        continue;
                    }
                    path
                }
                (Some(a), Some(b)) if a.path > b.path => &after.next()?.path,
                (Some(_), _) => &before.next()?.path,
                _ => &after.next()?.path,
            };
            if work::has_modules_folder(path) {
                return Some(path.clone());
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum When {
    Alone,
    /// A job may have read a file before its bytes are read here, so no time of the file may move.
    BesideJobs,
}

/// An install elsewhere that links to the same file moves its ctime and nothing else, so equal bytes settle it.
fn settled(path: &str, file: &Path, mut stat: Stat, when: When) -> Result<(String, Stat), Unnamed> {
    let digest = || {
        fs::read(file)
            .map(|bytes| sha256_hex(&bytes))
            .map_err(|e| lost(&e, format!("{path} cannot be read: {e}")))
    };
    let mut value = digest()?;
    for _ in 0..READS {
        let now = Stat::read(file)?;
        if now == stat {
            return Ok((value, stat));
        }
        if when == When::BesideJobs || !now.is_linked_copy_of(&stat) {
            break;
        }
        let again = digest()?;
        if again != value {
            break;
        }
        (value, stat) = (again, now);
    }
    Err(Repair::Changed.refuse(format!("{path} changed while reading")))
}

impl Entry {
    fn needs_stat(&self) -> bool {
        self.stat.is_none() && self.value.is_empty()
    }

    fn mode(&self) -> Option<u32> {
        self.stat.as_ref().map(|s| s.mode)
    }

    fn line(&self) -> String {
        format!("{:?} {:?} {:?}\n", self.path, self.mode(), self.value)
    }

    /// Whether this installed link leads a checkout of another commit into the files of this one. A relative link
    /// that stands directly in one of `linked` is made again with its text, so it leads into that checkout.
    fn reads_sources(&self, linked: &BTreeSet<String>) -> bool {
        let Some((text, target)) = self
            .value
            .strip_prefix("link \"")
            .and_then(|link| link.rsplit_once("\" \""))
        else {
            return false;
        };
        if work::has_modules_folder(target.trim_end_matches('"')) {
            return false;
        }
        let (folder, name) = self.path.rsplit_once('/').unwrap_or(("", &self.path));
        let scope = folder
            .rsplit_once('/')
            .filter(|(_, last)| last.starts_with('@'));
        let holder = scope.map_or(folder, |(holder, _)| holder);
        let ups = text.split('/').take_while(|part| *part == "..").count();
        let is_made_again = name != "node_modules"
            && linked.contains(holder)
            && !text.starts_with('/')
            && ups <= self.path.matches('/').count();
        !is_made_again
    }

    fn hash(
        &mut self,
        root: &Path,
        old: &Index,
        index: usize,
        when: When,
    ) -> Result<bool, Unnamed> {
        if !self.value.is_empty() {
            return Ok(false);
        }
        let file = root.join(&self.path);
        let mut stat = match self.stat.take() {
            Some(stat) => stat,
            None => Stat::read(&file)?,
        };
        let previous = old
            .entries
            .get(index)
            .filter(|e| e.path == self.path)
            .or_else(|| {
                let i = old
                    .entries
                    .binary_search_by(|e| e.path.cmp(&self.path))
                    .ok()?;
                old.entries.get(i)
            });
        let reused =
            stat.stable(old.written) && previous.is_some_and(|p| p.stat.as_ref() == Some(&stat));
        if let Some(entry) = previous.filter(|_| reused) {
            self.value.clone_from(&entry.value);
        } else {
            (self.value, stat) = settled(&self.path, &file, stat, when)?;
        }
        self.stat = Some(stat);
        Ok(!reused)
    }
}

impl Disk {
    pub(crate) fn pin(
        root: &Path,
        store: &Store,
        files: &[(String, std::path::PathBuf)],
        hash: impl FnOnce() -> Result<String, crate::tools::ToolsError>,
    ) -> Result<String, crate::tools::ToolsError> {
        use crate::tools::ToolsError;
        let path = store.stats(root).with_extension("pin");
        let mut current = Index::start(git::shown(root));
        let stat = |file: &Path| Stat::read(file).map_err(|e| ToolsError::Io(e.0));
        for (name, file) in files {
            current.entries.push(Entry {
                path: name.clone(),
                stat: Some(stat(file)?),
                value: String::new(),
            });
        }
        if let Some(old) = Index::load(&path)
            && old.matches(&current)
        {
            return Ok(old.digest);
        }
        current.digest = hash()?;
        let mut is_steady = true;
        for ((_, file), entry) in files.iter().zip(&current.entries) {
            let now = stat(file)?;
            if Some(&now) == entry.stat.as_ref() {
                continue;
            }
            is_steady = false;
            if !entry
                .stat
                .as_ref()
                .is_some_and(|old| now.is_linked_copy_of(old))
            {
                return Err(ToolsError::Io(format!(
                    "{} changed while reading",
                    entry.path
                )));
            }
        }
        if is_steady {
            current.save(&path);
        }
        Ok(current.digest)
    }

    /// `has_package` is false for a project that has nothing to install.
    pub(crate) fn read(
        project: &Path,
        has_package: bool,
        store: Option<&Store>,
        exclude: &[std::path::PathBuf],
    ) -> Result<Self, Unnamed> {
        let place = Place::of(project, has_package, store, exclude)?;
        Self::tree(&place.scope(), store)
    }

    /// True when `start` would read each installed file and no stored result needs that reading.
    pub(crate) fn is_first(root: &Path, store: &Store) -> bool {
        store.is_empty() && !store.stats(root).is_file()
    }

    /// The digest of the first reading of this process.
    pub(crate) fn first_digest(project: &Path) -> Option<&'static str> {
        let root = git::repository(project).ok()?;
        let (first, digest) = FIRST.get()?;
        (*first == root).then_some(digest)
    }

    /// The first reading of a checkout, which can take seconds, beside other work. None when it is
    /// not the first, or when something stops it: `read` then tells what.
    pub(crate) fn start(
        project: &Path,
        has_package: bool,
        store: &Store,
        exclude: &[std::path::PathBuf],
    ) -> Option<std::thread::JoinHandle<Result<Self, Unnamed>>> {
        let place = Place::of(project, has_package, Some(store), exclude).ok()?;
        let path = store.stats(&place.root);
        if !Self::is_first(&place.root, store) {
            return None;
        }
        let started = std::time::Instant::now();
        let mut current = Index::start(text_of(&place.prefix).ok()?.to_owned());
        current
            .list(&place.scope(), parallelism(), |_, _| Ok(()))
            .ok()?;
        // The times of a file prove later that it did not change, except for one that is new just now.
        let (written, none) = (current.written, Index::default());
        let root = place.root.clone();
        in_parallel(&mut current.entries, |entry, i| {
            let is_new = entry
                .stat
                .as_ref()
                .is_some_and(|stat| !stat.stable(written));
            if is_new {
                entry.hash(&root, &none, i, When::Alone)?;
            }
            Ok(())
        })
        .ok()?;
        Some(std::thread::spawn(move || {
            current.hash(&place.root, &none, When::BesideJobs)?;
            current.seal();
            current.save(&path);
            let _ = FIRST.set((place.root.clone(), current.digest.clone()));
            Self::of(current, None, started).with_verdicts(&place.scope())
        }))
    }
}

/// Where a project stands on this machine.
struct Place {
    root: PathBuf,
    prefix: PathBuf,
    checkouts: PathBuf,
    /// A link that a tool of the project makes again by itself.
    unread: Box<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl Place {
    fn scope(&self) -> Scope<'_> {
        Scope {
            root: &self.root,
            prefix: &self.prefix,
            checkouts: Some(self.checkouts.clone()),
            unread: &self.unread,
        }
    }

    fn of(
        project: &Path,
        has_package: bool,
        store: Option<&Store>,
        exclude: &[std::path::PathBuf],
    ) -> Result<Self, Unnamed> {
        let root = git::repository(project).map_err(|e| unnamed(e.0))?;
        if exclude.iter().any(|p| p.starts_with(&root))
            || store.is_some_and(|s| s.stats(&root).starts_with(&root))
        {
            return Err(Repair::Records.refuse("the store or records folder is inside the project"));
        }
        above_root(&root)?;
        let prefix = project
            .strip_prefix(&root)
            .map_err(|_| Repair::Repository.refuse("project is outside the repository"))?
            .to_owned();
        if has_package && !installed(project, &root) {
            return Err(Repair::Install.refuse("nothing is installed"));
        }
        let common = git::common_dir(project).map_err(|e| unnamed(e.0))?;
        let checkouts = common.canonicalize().unwrap_or(common).join("worktrees");
        let links = root.clone();
        Ok(Self {
            root,
            prefix,
            checkouts,
            unread: Box::new(move |link| is_dart_link(&links, link)),
        })
    }
}

impl Disk {
    pub(super) fn tree(place: &Scope<'_>, store: Option<&Store>) -> Result<Self, Unnamed> {
        again_when_moved(|| Self::scan(place, store, |_, _| Ok(()))?.with_verdicts(place))
    }

    fn with_verdicts(mut self, place: &Scope<'_>) -> Result<Self, Unnamed> {
        self.prefix = text_of(place.prefix)?.to_owned();
        (self.verdicts, self.settings) =
            settings::verdicts(place.root, &self.prefix, &self.entries)?;
        Ok(self)
    }

    fn of(index: Index, changed: Option<String>, started: std::time::Instant) -> Self {
        work::stat(&format!("disk walk: {} us", started.elapsed().as_micros()));
        Self {
            digest: index.digest,
            changed,
            prefix: String::new(),
            verdicts: Verdicts::new(),
            entries: Arc::new(index.entries),
            settings: BTreeSet::new(),
        }
    }

    /// The digest of the installed packages, which a checkout of another commit takes from this one.
    /// Of `packages`, whose folders link to them. It is worked out only when it is asked for.
    pub(crate) fn installed(
        &self,
        packages: &BTreeSet<String>,
    ) -> impl Fn() -> String + Send + use<> {
        let (entries, whole) = (Arc::clone(&self.entries), self.digest.clone());
        let packages = packages.iter().map(String::as_str).chain([""]);
        let linked: BTreeSet<String> = packages
            .map(|package| join(&join(&self.prefix, package), "node_modules"))
            .collect();
        move || {
            let mut body = format!("linked {linked:?}\n");
            let installed = entries
                .iter()
                .filter(|entry| work::has_modules_folder(&entry.path));
            for entry in installed {
                if entry.reads_sources(&linked) {
                    return whole.clone();
                }
                body.push_str(&entry.line());
            }
            sha256_hex(body.as_bytes())
        }
    }

    /// The paths that differ, sorted, each with whether it is a folder.
    pub(crate) fn differences(&self, other: &Self) -> Vec<(String, bool)> {
        fn of(disk: &Disk) -> BTreeMap<&str, (Option<u32>, &str)> {
            let entries = disk.entries.iter();
            entries
                .map(|entry| (entry.path.as_str(), (entry.mode(), entry.value.as_str())))
                .collect()
        }
        let (before, after) = (of(self), of(other));
        let paths: BTreeSet<&str> = before.keys().chain(after.keys()).copied().collect();
        paths
            .into_iter()
            .filter(|path| before.get(path) != after.get(path))
            .map(|path| {
                let now = after.get(path).or_else(|| before.get(path));
                (
                    path.to_owned(),
                    now.is_some_and(|entry| entry.1 == "folder"),
                )
            })
            .collect()
    }

    /// The files that were written between the two readings and hold the same bytes again.
    pub(crate) fn rewritten(&self, after: &Self) -> Vec<(String, bool)> {
        let is_written = |old: &Entry, now: &Entry| match (&old.stat, &now.stat) {
            (Some(old), Some(now)) => old != now && !now.is_linked_copy_of(old),
            _ => false,
        };
        let same = |now: &&Entry| {
            let at = self
                .entries
                .binary_search_by(|old| old.path.cmp(&now.path))
                .ok();
            at.and_then(|at| self.entries.get(at)).is_some_and(|old| {
                old.value == now.value && old.mode() == now.mode() && is_written(old, now)
            })
        };
        let found = after.entries.iter().filter(same);
        found.map(|now| (now.path.clone(), false)).collect()
    }

    /// Whether `path` is a link to such a file, or to a folder that holds one.
    pub(crate) fn is_link_to(&self, path: &str, is_one: fn(&str) -> bool) -> bool {
        let at = self
            .entries
            .binary_search_by(|entry| entry.path.as_str().cmp(path));
        let entry = at.ok().and_then(|at| self.entries.get(at));
        let Some((_, target)) = entry
            .filter(|entry| entry.value.starts_with("link "))
            .and_then(|entry| entry.value.rsplit_once(" \""))
        else {
            return false;
        };
        let target = target.trim_end_matches('"');
        let below = format!("{target}/");
        let is_below = |path: &str| target.is_empty() || path == target || path.starts_with(&below);
        target.contains('\\')
            || self
                .entries
                .iter()
                .any(|entry| is_below(&entry.path) && is_one(&entry.path))
    }

    /// Each file that a settings file reads, and each link.
    pub(crate) fn named(&self) -> (&BTreeSet<String>, impl Iterator<Item = &str>) {
        let links = self
            .entries
            .iter()
            .filter(|entry| entry.value.starts_with("link "));
        (&self.settings, links.map(|entry| entry.path.as_str()))
    }

    pub(super) fn fault(&self) -> Option<&Unnamed> {
        self.verdicts.values().flatten().next()
    }

    pub(super) fn type_fault(&self, packages: &Packages<'_>) -> Option<&Unnamed> {
        self.verdicts.iter().find_map(|(path, fault)| {
            fault
                .as_ref()
                .filter(|_| refuses_all(&self.prefix, path, packages))
        })
    }

    /// `validate` gets each path and says if it is a link.
    pub(crate) fn directory(
        root: &Path,
        store: Option<&Store>,
        unread: Unread<'_>,
        validate: impl FnMut(&Path, bool) -> Result<(), Unnamed>,
    ) -> Result<String, Unnamed> {
        let place = Scope {
            unread,
            ..Scope::plain(root)
        };
        Self::scan(&place, store, validate).map(|disk| disk.digest)
    }

    fn scan(
        place: &Scope<'_>,
        store: Option<&Store>,
        validate: impl FnMut(&Path, bool) -> Result<(), Unnamed>,
    ) -> Result<Self, Unnamed> {
        let Scope { root, prefix, .. } = *place;
        let started = std::time::Instant::now();
        let path = store.map(|s| s.stats(root));
        let mut current = Index::start(text_of(prefix)?.to_owned());
        let old = std::thread::scope(|scope| {
            let index = path.as_deref().map(|p| scope.spawn(move || Index::load(p)));
            let workers = if path.as_deref().is_some_and(Path::is_file) {
                parallelism()
            } else {
                0
            };
            current.list(place, workers, validate)?;
            match index {
                Some(task) => task
                    .join()
                    .map_err(|_| Repair::Retry.refuse("index read failed")),
                None => Ok(None),
            }
        })?;
        let mut changed = None;
        if old.as_ref().is_some_and(|last| last.matches(&current)) {
            current = old.unwrap_or_default();
        } else {
            let empty = Index::default();
            let prior = old.as_ref().unwrap_or(&empty);
            current.hash(root, prior, When::Alone)?;
            if let Some(last) = old.as_ref().filter(|last| current.is_as(last)) {
                current.digest.clone_from(&last.digest);
            } else {
                current.seal();
                changed = old.as_ref().and_then(|last| current.changed(last));
                if let Some(path) = path {
                    current.save(&path);
                }
            }
        }
        Ok(Self::of(current, changed, started))
    }
}

/// Other programs make and remove files at any moment, so a reading that met one starts again.
fn again_when_moved<T>(mut read: impl FnMut() -> Result<T, Unnamed>) -> Result<T, Unnamed> {
    const AGAIN: usize = 3;
    let mut found = read();
    for _ in 0..AGAIN {
        if !found.as_ref().is_err_and(Unnamed::is_moved) {
            break;
        }
        found = read();
    }
    found
}

fn parallelism() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
}

fn in_parallel(
    entries: &mut [Entry],
    visit: impl Fn(&mut Entry, usize) -> Result<(), Unnamed> + Sync,
) -> Result<(), Unnamed> {
    let size = entries.len().div_ceil(parallelism()).max(FILE_BATCH);
    std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for (part, chunk) in entries.chunks_mut(size).enumerate() {
            let visit = &visit;
            workers.push(scope.spawn(move || {
                for (i, entry) in chunk.iter_mut().enumerate() {
                    visit(entry, part * size + i)?;
                }
                Ok::<_, Unnamed>(())
            }));
        }
        for task in workers {
            task.join()
                .map_err(|_| Repair::Retry.refuse("a file could not be checked"))??;
        }
        Ok(())
    })
}

pub(super) struct Scope<'a> {
    pub(super) root: &'a Path,
    pub(super) prefix: &'a Path,
    /// Where Git keeps the linked checkouts of the repository. Without it each nested repository is refused.
    pub(super) checkouts: Option<PathBuf>,
    pub(super) unread: Unread<'a>,
}

enum Nested {
    /// Another working tree of the same repository, where no tool looks for files by itself.
    Checkout,
    Repository,
}

/// A link of the Flutter tool to a package, of CocoaPods to a header behind such a link, or of FVM to an SDK.
fn is_dart_link(root: &Path, link: &Path) -> bool {
    const PLACES: [&str; 8] = [
        "windows/flutter/ephemeral/.plugin_symlinks",
        "linux/flutter/ephemeral/.plugin_symlinks",
        "ios/.symlinks/plugins",
        "macos/Flutter/ephemeral/.symlinks/plugins",
        "ios/Flutter/ephemeral/Packages/.packages",
        "macos/Flutter/ephemeral/Packages/.packages",
        ".fvm",
        ".fvm/versions",
    ];
    const PODS: [&str; 2] = ["ios/Pods/Headers", "macos/Pods/Headers"];
    link.parent().is_some_and(|folder| {
        folder
            .ancestors()
            .take_while(|dir| dir.starts_with(root))
            .filter(|dir| dir.join("pubspec.yaml").is_file())
            .filter_map(|dir| folder.strip_prefix(dir).ok())
            .any(|rest| {
                PLACES.iter().any(|place| rest == Path::new(place))
                    || PODS.iter().any(|place| rest.starts_with(place))
            })
    })
}

impl<'a> Scope<'a> {
    fn plain(root: &'a Path) -> Self {
        Self {
            root,
            prefix: Path::new(""),
            checkouts: None,
            unread: &|_| false,
        }
    }

    fn nested(&self, git: &Path) -> Option<Nested> {
        let checkouts = self.checkouts.as_deref()?;
        let kind = fs::symlink_metadata(git).ok()?;
        if kind.is_dir() {
            let head = fs::symlink_metadata(git.join("HEAD")).ok()?;
            return head.is_file().then_some(Nested::Repository);
        }
        if !kind.is_file() {
            return None;
        }
        let text = fs::read_to_string(git).ok()?;
        let place = text
            .strip_prefix("gitdir: ")?
            .trim_end_matches(['\n', '\r']);
        let place = git.parent()?.join(place).canonicalize().ok();
        let is_linked = place.as_deref().and_then(Path::parent) == Some(checkouts)
            && git::is_in_dot_folder(git.parent()?.strip_prefix(self.root).ok()?);
        Some(if is_linked {
            Nested::Checkout
        } else {
            Nested::Repository
        })
    }
}

/// Each Python virtual environment links its interpreter from outside. The size and the times of that file name it.
fn is_interpreter(folder: &Path, name: &str) -> bool {
    name.starts_with("python")
        && folder.ends_with("bin")
        && folder.parent().is_some_and(|environment| {
            fs::symlink_metadata(environment.join("pyvenv.cfg")).is_ok_and(|m| m.is_file())
        })
}

/// The folders that the test tools and the build hooks of Dart write into on each run. No tool reads a source or a setting there.
const DART_OUTPUT: [(&str, &[&str]); 2] = [
    (".dart_tool", &["dartdev", "hooks_runner", "pub", "test"]),
    (
        "build",
        &[
            "isolate_spawning_tester",
            "native_assets",
            "test_cache",
            "unit_test_assets",
        ],
    ),
];

/// The names in `dir` that count for nothing, because it belongs to a Dart package.
fn dart_output(root: &Path, dir: &str) -> &'static [&'static str] {
    let (package, own) = dir.rsplit_once('/').unwrap_or(("", dir));
    let found = DART_OUTPUT.iter().find(|(name, _)| *name == own);
    found
        .filter(|_| root.join(package).join("pubspec.yaml").is_file())
        .map_or(&[], |(_, names)| names)
}

/// The folders that wait, and how many are being read and can still bring more.
type Waiting = (Vec<String>, usize);

/// One folder that is being read. A stop in the middle counts too, else the others wait for ever.
struct Reading<'a>(&'a Mutex<Waiting>, &'a Condvar);

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1 -= 1;
        self.1.notify_all();
    }
}

/// Every worker takes the next folder that waits, because one folder often holds nearly all files.
fn walk(place: &Scope<'_>, entries: &mut Vec<Entry>, workers: usize) -> Result<(), Unnamed> {
    let waiting: Mutex<Waiting> = Mutex::new((vec![String::new()], 0));
    let more = Condvar::new();
    let held = || waiting.lock().unwrap_or_else(PoisonError::into_inner);
    let next = || {
        let mut state = held();
        loop {
            if let Some(dir) = state.0.pop() {
                state.1 += 1;
                return Some(dir);
            }
            if state.1 == 0 {
                return None;
            }
            state = more.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    };
    let work = || {
        let mut found = Vec::new();
        let mut faults = Vec::new();
        while let Some(dir) = next() {
            let _reading = Reading(&waiting, &more);
            match list_folder(place, &dir, &mut found, workers > 0) {
                Ok(folders) => held().0.extend(folders),
                Err(fault) => faults.push((dir, fault)),
            }
        }
        (found, faults)
    };
    let mut faults = std::thread::scope(|scope| {
        let others: Vec<_> = (1..workers).map(|_| scope.spawn(work)).collect();
        let (mut found, mut faults) = work();
        entries.append(&mut found);
        for other in others {
            let (mut found, mut more) = other
                .join()
                .map_err(|_| Repair::Retry.refuse("directory walk failed"))?;
            entries.append(&mut found);
            faults.append(&mut more);
        }
        Ok::<_, Unnamed>(faults)
    })?;
    faults.sort_by(|(one, _), (other, _)| one.cmp(other));
    faults
        .into_iter()
        .next()
        .map_or(Ok(()), |(_, fault)| Err(fault))
}

fn is_left_command(path: &str, file: &Path) -> bool {
    let mut parts = path.rsplit('/').skip(1);
    parts.next() == Some(".bin")
        && parts.next() == Some("node_modules")
        && fs::metadata(file).is_err_and(|error| {
            matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            )
        })
}

/// A build of the project keeps the state of its compiler here. Each compile of a job names a state of its own.
fn is_state_of_a_compiler(path: &str, is_folder: bool) -> bool {
    let mut parts = path.rsplit('/');
    (is_folder
        || parts
            .next()
            .is_some_and(|name| name.ends_with(".tsbuildinfo")))
        && parts.next() == Some(".tmp")
        && parts.next() == Some("node_modules")
}

/// Adds what stands directly in this folder and gives the folders in it.
fn list_folder(
    place: &Scope<'_>,
    dir: &str,
    entries: &mut Vec<Entry>,
    has_stats: bool,
) -> Result<Vec<String>, Unnamed> {
    let Scope { root, prefix, .. } = *place;
    let mut folders = Vec::new();
    let mut remaining = FILE_BATCH;
    let error = |e| {
        let folder = git::shown(&root.join(dir));
        lost(&e, format!("{folder} cannot be read: {e}"))
    };
    let listing: Vec<_> = fs::read_dir(root.join(dir))
        .and_then(Iterator::collect)
        .map_err(error)?;
    let nested = listing
        .iter()
        .find(|entry| !dir.is_empty() && entry.file_name() == ".git")
        .and_then(|entry| place.nested(&entry.path()));
    if let Some(Nested::Checkout) = nested {
        entries.push(Entry {
            path: join(dir, ".git"),
            stat: None,
            value: "checkout".to_owned(),
        });
        return Ok(folders);
    }
    let output = dart_output(root, dir);
    for entry in listing {
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Repair::Name.refuse(format!("a name in {dir} is not UTF-8")))?;
        if dir.is_empty() && name == ".git" {
            continue;
        }
        let path = join(dir, &name);
        let kind = entry.file_type().map_err(error)?;
        if kind.is_dir() && output.contains(&name.as_str()) {
            continue;
        }
        if (kind.is_dir() || kind.is_file()) && is_state_of_a_compiler(&path, kind.is_dir()) {
            folders.extend(kind.is_dir().then_some(path));
            continue;
        }
        if name == ".git" && nested.is_some() {
            entries.push(Entry {
                path,
                stat: None,
                value: "repository".to_owned(),
            });
            continue;
        }
        if crate::plain::is_git(&name) {
            return Err(
                Repair::Nested.refuse(format!("{path} makes a submodule or nested repository"))
            );
        }
        let value = if kind.is_dir() {
            folders.push(path.clone());
            "folder".to_owned()
        } else if kind.is_symlink() {
            let rule = if Path::new(&path).starts_with(prefix) {
                "R2"
            } else {
                "R3"
            };
            let target = entry.path().canonicalize().ok();
            let link = fs::read_link(entry.path()).map_err(error)?;
            let link = text_of(&link)?;
            let inside = target
                .as_ref()
                .and_then(|target| target.strip_prefix(root).ok())
                .filter(|target| crate::plain::is_inside(target));
            match (inside, &target) {
                (Some(inside), _) => format!("link {link:?} {inside:?}"),
                (None, _) if (place.unread)(&entry.path()) => {
                    format!("link {link:?} outside {target:?}")
                }
                (None, Some(target))
                    if is_interpreter(&root.join(dir), &name) && !target.starts_with(root) =>
                {
                    format!("interpreter {link:?} {target:?} {:?}", Stat::read(target)?)
                }
                // An install leaves it behind for a command that the package has no longer, and no program starts it.
                (None, None) if is_left_command(&path, &entry.path()) => {
                    format!("link {link:?} nowhere")
                }
                (None, None) => {
                    return Err(
                        Repair::Link.refuse(format!("{rule}: the link {path} points at nothing"))
                    );
                }
                (None, Some(_)) => {
                    return Err(Repair::Link.refuse(format!(
                        "{rule}: the link {path} points outside the project"
                    )));
                }
            }
        } else if kind.is_file() {
            String::new()
        } else {
            return Err(Repair::Special.refuse(format!("{path} is not a regular file")));
        };
        let stat = if has_stats && kind.is_file() && remaining > 0 {
            remaining -= 1;
            Some(Stat::from_metadata(Path::new(&path), entry.metadata())?)
        } else {
            None
        };
        entries.push(Entry { path, stat, value });
    }
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::{Entry, Index, Stat, fs};

    #[test]
    fn a_settings_file_that_changes_after_the_walk_gives_no_verdict()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("disk-settings")?;
        let root = folder.path().canonicalize()?;
        let part = |file: &str| root.join("part").join(file);
        fs::create_dir_all(part("node_modules/dep"))?;
        let files = [
            "tsconfig.json",
            "jsconfig.json",
            "package.json",
            "base.json",
            "node_modules/dep/tsconfig.json",
        ];
        for file in files {
            fs::write(part(file), "{}")?;
        }
        fs::write(part("tsconfig.json"), r#"{"extends":"./base.json"}"#)?;
        let entries = super::Disk::scan(&super::Scope::plain(&root), None, |_, _| Ok(()))
            .map_err(|error| error.0)?
            .entries;
        let judge = || super::settings::verdicts(&root, "", &entries).err();
        assert_eq!(judge(), None);
        for file in files {
            let before = fs::read_to_string(part(file))?;
            fs::write(part(file), format!("{before}\n"))?;
            let why = judge().ok_or(file)?;
            assert_eq!(why.0, format!("part/{file} changed while reading"));
            fs::write(part(file), before)?;
        }
        assert_eq!(judge(), None);
        Ok(())
    }

    #[test]
    fn the_first_reading_takes_no_file_that_was_written_in_place_with_its_old_time()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("disk-first-old-time")?;
        let top = folder.path().canonicalize()?;
        let root = top.join("project");
        fs::create_dir_all(root.join("node_modules"))?;
        let made = crate::work::tool_command(std::path::Path::new("git"), &root)
            .args(["init", "-q"])
            .status()?;
        assert!(made.success());
        fs::File::create(root.join("node_modules/a.bin"))?.set_len(200 << 20)?;
        let file = root.join("node_modules/b.js");
        fs::write(&file, "one")?;
        let time = fs::metadata(&file)?.modified()?;
        std::thread::sleep(std::time::Duration::from_millis(2_200));
        let store = crate::store::Store::new(top.join("data/store"));
        let first = super::Disk::start(&root, true, &store, &[]).ok_or("no first reading")?;
        fs::write(&file, "two")?;
        fs::File::options()
            .write(true)
            .open(&file)?
            .set_modified(time)?;
        let first = first.join().map_err(|_| "the reading failed")?;
        assert_eq!(
            first.err().map(|error| error.0),
            Some("node_modules/b.js changed while reading".to_owned())
        );
        Ok(())
    }

    #[test]
    fn a_file_that_changes_during_the_first_reading_gets_no_digest_of_its_new_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("disk-first")?;
        let top = folder.path().canonicalize()?;
        let root = top.join("project");
        fs::create_dir_all(root.join("node_modules"))?;
        let made = crate::work::tool_command(std::path::Path::new("git"), &root)
            .args(["init", "-q"])
            .status()?;
        assert!(made.success());
        let file = |at: usize| root.join(format!("node_modules/{at}.js"));
        for at in 0..400 {
            fs::write(file(at), vec![b'a'; 200_000])?;
        }
        let whole = |store: Option<&crate::store::Store>| {
            super::Disk::read(&root, true, store, &[]).map_err(|error| error.0)
        };
        let before = whole(None)?.digest;
        // The first reading takes a file that is older than a second by its times.
        std::thread::sleep(std::time::Duration::from_millis(2_200));
        for turn in 0..8 {
            let store = crate::store::Store::new(top.join(format!("data-{turn}")).join("store"));
            let first = super::Disk::start(&root, true, &store, &[]).ok_or("no first reading")?;
            for at in 0..400 {
                fs::write(file(at), vec![b'b'; 200_000])?;
            }
            if let Ok(first) = first.join().map_err(|_| "the reading failed")? {
                assert_eq!(first.digest, before, "turn {turn}");
            }
            for at in 0..400 {
                fs::write(file(at), vec![b'a'; 200_000])?;
            }
            fs::create_dir_all(top.join(format!("data-{turn}/store/one")))?;
            assert!(super::Disk::start(&root, true, &store, &[]).is_none());
            assert_eq!(whole(Some(&store))?.digest, before);
        }
        Ok(())
    }

    #[test]
    fn a_disk_or_tool_refusal_keeps_failures_and_prints_its_repair_on_one_line()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::{jobs, owed};
        let folder = crate::work::TempFolder::create("disk-refusals")?;
        let root = folder.path().canonicalize()?.join("project");
        fs::create_dir(&root)?;
        assert!(
            crate::work::tool_command(std::path::Path::new("git"), &root)
                .args(["init", "-q"])
                .status()?
                .success()
        );
        let read = |project: &std::path::Path| super::Disk::read(project, true, None, &[]).err();
        let install = read(&root);
        fs::create_dir(root.join("node_modules"))?;
        assert!(read(&root).is_none());
        let alias = root.with_file_name("alias");
        std::os::unix::fs::symlink(&root, &alias)?;
        let file = root.join("a\nb");
        fs::write(&file, "old")?;
        let entry = |stat| Entry {
            path: "a\nb".into(),
            stat,
            value: String::new(),
        };
        let mut moved = entry(Some(Stat::read(&file).map_err(|error| error.0)?));
        fs::write(&file, "longer")?;
        let tool = crate::work::Tool::from(root.join("absent"));
        let expected = [jobs::FORMAT, jobs::TEST].map(|job| jobs::Expected { job: job.into() });
        let failed = std::collections::BTreeSet::from([jobs::FORMAT]);
        for (cause, words, repair) in [
            (
                install,
                "nothing is installed",
                "Install the project packages.",
            ),
            (
                read(&alias),
                "project is outside the repository",
                "Run from a project inside the repository.",
            ),
            (
                super::in_parallel(&mut [entry(None)], |_, _| {
                    std::panic::resume_unwind(Box::new(()))
                })
                .err(),
                "a file could not be checked",
                "Retry with the project files available and unchanged.",
            ),
            (
                moved
                    .hash(&root, &Index::default(), 0, super::When::Alone)
                    .err(),
                "a b changed while reading",
                "Finish editing the file before retrying.",
            ),
            (
                tool.content_hash()
                    .map_err(|error| super::Repair::Tool.refuse(error.0))
                    .err(),
                "a file operation failed",
                "Make the pinned Bun executable readable.",
            ),
        ] {
            let cause = cause.ok_or_else(|| format!("no refusal: {words}"))?;
            let line = owed::refused(&expected, &failed, &cause);
            assert!(
                line.starts_with("0 passed here, 1 failed: js-format, 1 owed: js-test (digest-refused). Digest refused ("),
                "{line}"
            );
            assert!(line.contains(words) && !line.contains('\n'), "{line}");
            assert!(line.ends_with(&format!("). {repair}")), "{line}");
        }
        Ok(())
    }

    #[test]
    fn pin_rereads_a_file_within_the_clock_grain() -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("pin-age")?;
        let sdk = folder.path().join("install");
        fs::create_dir(&sdk)?;
        let root = sdk.as_path();
        let store = super::Store::new(folder.path().join("store"));
        let file = root.join("sdk");
        fs::write(&file, "bytes")?;
        let files = [("sdk".to_owned(), file.clone())];
        let calls = std::cell::Cell::new(0);
        let digest = || {
            super::Disk::pin(root, &store, &files, || {
                calls.set(calls.get() + 1);
                crate::tools::content_hash(root)
            })
        };
        let initial = digest()?;
        let path = store.stats(root).with_extension("pin");
        let mut index = Index::load(&path).ok_or("missing pin index")?;
        let stat = Stat::read(&file).map_err(|e| e.0)?;
        index.written = stat.ctime.0.max(stat.mtime.0) + 1;
        index.save(&path);
        assert_eq!(digest()?, initial);
        assert_eq!(calls.get(), 2, "recent pin reused");
        index.written += 1;
        index.save(&path);
        assert_eq!(digest()?, initial);
        assert_eq!(calls.get(), 2, "stable pin reread");
        Ok(())
    }

    #[test]
    fn an_index_is_written_again_only_when_an_entry_changed_or_many_files_are_new()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("index-kept")?;
        let root = folder.path().canonicalize()?.join("project");
        fs::create_dir(&root)?;
        let store = super::Store::new(folder.path().join("store"));
        let path = store.stats(&root);
        let read = || super::Disk::directory(&root, Some(&store), &|_| false, |_, _| Ok(()));
        fs::write(root.join("one"), "one")?;
        let first = read().map_err(|e| e.0)?;
        let kept = fs::read(&path)?;
        assert_eq!(read().map_err(|e| e.0)?, first);
        assert_eq!(fs::read(&path)?, kept, "the same file wrote a new index");

        fs::write(root.join("one"), "two")?;
        let second = read().map_err(|e| e.0)?;
        assert_ne!(second, first, "new bytes of the same length");
        assert_ne!(fs::read(&path)?, kept);

        for number in 0..=super::FEW {
            fs::write(root.join(number.to_string()), "x")?;
        }
        let third = read().map_err(|e| e.0)?;
        let mut index = Index::load(&path).ok_or("no index")?;
        index.written -= 1;
        index.save(&path);
        let kept = fs::read(&path)?;
        assert_eq!(read().map_err(|e| e.0)?, third);
        assert_ne!(fs::read(&path)?, kept, "many new files are read each time");
        Ok(())
    }

    #[test]
    fn pin_rejects_an_edit_during_hashing() -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("pin-edit")?;
        let sdk = folder.path().join("install");
        fs::create_dir(&sdk)?;
        let root = sdk.as_path();
        let store = super::Store::new(folder.path().join("store"));
        let file = root.join("sdk");
        fs::write(&file, "before")?;
        let files = [("sdk".to_owned(), file.clone())];
        let result = super::Disk::pin(root, &store, &files, || {
            let hash = crate::tools::content_hash(root)?;
            fs::write(&file, "after").map_err(|e| crate::tools::ToolsError::Io(e.to_string()))?;
            Ok(hash)
        });
        assert!(
            result.is_err_and(|e| e.to_string().contains("sdk changed while reading")),
            "edit during pin hashing was accepted"
        );
        assert!(!store.stats(root).with_extension("pin").exists());
        assert_eq!(
            super::Disk::pin(root, &store, &files, || crate::tools::content_hash(root))?,
            crate::tools::content_hash(root)?
        );
        Ok(())
    }

    #[test]
    fn pin_answers_but_keeps_nothing_when_a_file_gets_a_second_name_during_hashing()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("pin-link")?;
        let sdk = folder.path().join("install");
        fs::create_dir(&sdk)?;
        let root = sdk.as_path();
        let store = super::Store::new(folder.path().join("store"));
        let file = root.join("sdk");
        fs::write(&file, "bytes")?;
        let files = [("sdk".to_owned(), file.clone())];
        let digest = super::Disk::pin(root, &store, &files, || {
            let hash = crate::tools::content_hash(root)?;
            std::thread::sleep(std::time::Duration::from_millis(50));
            fs::hard_link(&file, folder.path().join("second"))
                .map_err(|e| crate::tools::ToolsError::Io(e.to_string()))?;
            Ok(hash)
        })?;
        assert_eq!(digest, crate::tools::content_hash(root)?);
        assert!(!store.stats(root).with_extension("pin").exists());
        Ok(())
    }

    fn check_aged_tree_edit(
        prefix: &str,
        edit: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::store::Lookup;
        use std::os::unix::fs::symlink;

        let folder = crate::work::TempFolder::create(prefix)?;
        let root = folder.path().canonicalize()?.join("node_modules");
        fs::create_dir(&root)?;
        for name in ["one", "two", "extra"] {
            let path = root.join(name);
            fs::write(&path, name)?;
            fs::File::open(&path)?.set_modified(std::time::UNIX_EPOCH)?;
        }
        symlink("one", root.join("current"))?;
        let store = super::Store::new(folder.path().join("store"));
        let digest = |cache| {
            super::Disk::directory(&root, cache, &|_| false, |_, _| Ok(())).map_err(|e| e.0)
        };
        let first = digest(Some(&store))?;
        store.save_report(&first, b"pass")?;
        let path = store.stats(&root);
        let mut index = Index::load(&path).ok_or("missing index")?;
        // Setting mtime updates ctime, so move the index clock past both.
        index.written += 2;
        index.save(&path);
        assert_eq!(
            store.lookup(&digest(Some(&store))?),
            Lookup::Report(b"pass".to_vec())
        );
        assert_eq!(
            Index::load(&path).ok_or("missing index")?.written,
            index.written
        );

        edit(&root)?;
        let next = digest(Some(&store))?;
        assert_ne!(next, first);
        assert_eq!(next, digest(None)?);
        assert_eq!(store.lookup(&next), Lookup::Miss);
        Ok(())
    }

    #[test]
    fn aged_tree_misses_after_a_same_size_rewrite_with_restored_mtime()
    -> Result<(), Box<dyn std::error::Error>> {
        check_aged_tree_edit("aged-rewrite", |root| {
            let file = root.join("one");
            fs::write(&file, "new")?;
            fs::File::open(file)?.set_modified(std::time::UNIX_EPOCH)
        })
    }

    #[test]
    fn a_file_whose_ctime_alone_moves_is_read_and_one_with_another_time_or_size_is_refused()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("linked-copy")?;
        let file = folder.path().join("one");
        fs::write(&file, "one")?;
        let before = || Stat::read(&file).map_err(|error| error.0);
        let mut linked = before()?;
        linked.ctime.1 ^= 1;
        let (value, now) =
            super::settled("one", &file, linked, super::When::Alone).map_err(|error| error.0)?;
        assert_eq!((value, now), (super::sha256_hex(b"one"), before()?));
        for change in [
            |stat: &mut Stat| stat.mtime.1 ^= 1,
            |stat: &mut Stat| stat.size += 1,
            |stat: &mut Stat| stat.inode += 1,
            |stat: &mut Stat| stat.mode ^= 1,
        ] {
            let mut other = before()?;
            change(&mut other);
            let why = super::settled("one", &file, other, super::When::Alone)
                .err()
                .ok_or("read")?;
            assert_eq!(why.0, "one changed while reading");
        }
        Ok(())
    }

    #[test]
    fn many_workers_find_the_same_files_and_name_the_same_fault_as_one()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("shared-walk")?;
        let root = folder.path().join("install");
        for i in 0..40 {
            let deep = root.join(format!("node_modules/@group/one{i}/lib/deep"));
            fs::create_dir_all(&deep)?;
            fs::write(deep.join("index.js"), i.to_string())?;
            fs::write(
                root.join(format!("node_modules/@group/one{i}/package.json")),
                "{}",
            )?;
        }
        let found = |workers| {
            let mut entries = Vec::new();
            let done = super::walk(&super::Scope::plain(&root), &mut entries, workers);
            let mut paths: Vec<String> = entries.into_iter().map(|one| one.path).collect();
            paths.sort_unstable();
            done.map(|()| paths).map_err(|why| why.0)
        };
        let alone = found(1)?;
        // Two shared folders, then three folders and two files in each of the forty.
        assert_eq!(alone.len(), 2 + 40 * 5);
        assert_eq!(found(4)?, alone);

        for i in [31, 7] {
            fs::create_dir(root.join(format!("node_modules/@group/one{i}/lib/.git")))?;
        }
        let fault = found(1).err().ok_or("a nested repository was read")?;
        assert!(fault.contains("one31"), "{fault}");
        for _ in 0..20 {
            assert_eq!(found(4), Err(fault.clone()));
        }
        Ok(())
    }

    #[test]
    fn a_late_file_in_a_large_folder_is_checked_before_reusing_the_digest()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("large-folder")?;
        let root = folder.path().join("install");
        fs::create_dir(&root)?;
        for i in 0..300 {
            fs::write(root.join(i.to_string()), "old")?;
        }
        let mut entries = Vec::new();
        super::walk(&super::Scope::plain(&root), &mut entries, 1).map_err(|e| e.0)?;
        assert_eq!(entries.len(), 300);
        let late = entries.last().ok_or("empty install")?;
        assert!(late.needs_stat(), "no deferred file after the first batch");
        let file = root.join(&late.path);
        let time = fs::metadata(&file)?.modified()?;
        let store = super::Store::new(folder.path().join("store"));
        let digest = |cache| {
            super::Disk::directory(&root, cache, &|_| false, |_, _| Ok(())).map_err(|e| e.0)
        };
        let first = digest(Some(&store))?;
        let path = store.stats(&root);
        let mut index = Index::load(&path).ok_or("missing index")?;
        index.written += 2;
        index.save(&path);
        assert_eq!(digest(Some(&store))?, first);
        assert_eq!(
            Index::load(&path).ok_or("missing index")?.written,
            index.written,
            "the unchanged folder was rehashed"
        );
        fs::write(&file, "new")?;
        fs::File::open(&file)?.set_modified(time)?;
        let next = digest(Some(&store))?;
        assert_ne!(next, first, "missed the late rewrite");
        assert_eq!(next, digest(None)?);
        Ok(())
    }

    #[test]
    fn aged_tree_misses_after_file_removal() -> Result<(), Box<dyn std::error::Error>> {
        check_aged_tree_edit("aged-remove", |root| fs::remove_file(root.join("extra")))
    }

    #[test]
    fn aged_tree_misses_after_adding_an_empty_folder() -> Result<(), Box<dyn std::error::Error>> {
        check_aged_tree_edit("aged-add", |root| fs::create_dir(root.join("empty")))
    }

    #[test]
    fn aged_tree_misses_after_retargeting_a_link() -> Result<(), Box<dyn std::error::Error>> {
        check_aged_tree_edit("aged-retarget", |root| {
            let link = root.join("current");
            fs::remove_file(&link)?;
            std::os::unix::fs::symlink("two", link)
        })
    }

    #[test]
    fn the_cached_tree_digest_follows_the_project_prefix_and_every_entry()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("tree-digest")?;
        let root = folder.path().join("root");
        fs::create_dir_all(root.join("one"))?;
        fs::create_dir_all(root.join("two"))?;
        let file = root.join("one/source");
        fs::write(&file, "old")?;
        std::thread::sleep(std::time::Duration::from_millis(2100));
        let store = super::Store::new(folder.path().join("store"));
        let digest = |prefix: &str, cache| {
            super::Disk::scan(
                &super::Scope {
                    prefix: std::path::Path::new(prefix),
                    ..super::Scope::plain(&root)
                },
                cache,
                |_, _| Ok(()),
            )
            .map(|disk| disk.digest)
            .map_err(|e| e.0)
        };
        let first = digest("one", Some(&store))?;
        let saved = fs::read(store.stats(&root))?;
        let index: serde_json::Value = serde_json::from_slice(&saved[64..])?;
        assert_eq!(index["digest"], first);
        assert_eq!(digest("one", Some(&store))?, first);
        let other = digest("two", Some(&store))?;
        assert_ne!(other, first);
        assert_eq!(other, digest("two", None)?);
        fs::write(&file, "new")?;
        let changed = digest("two", Some(&store))?;
        assert_ne!(changed, other);
        assert_eq!(changed, digest("two", None)?);
        Ok(())
    }

    #[test]
    fn an_aged_digest_is_reused_only_with_every_matching_field()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = crate::work::TempFolder::create("digest")?;
        let root = folder.path();
        let path = root.join("file");
        fs::write(&path, b"one")?;
        std::thread::sleep(std::time::Duration::from_millis(2100));
        let written = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs()
            .try_into()?;
        let entry = || Entry {
            path: "file".into(),
            stat: None,
            value: String::new(),
        };
        let mut file = entry();
        file.hash(root, &Index::default(), 0, super::When::Alone)
            .map_err(|e| e.0)?;
        let mut index = Index {
            written,
            entries: vec![file],
            ..Index::default()
        };
        let read = |index: &Index| {
            entry()
                .hash(root, index, 0, super::When::Alone)
                .map_err(|e| e.0)
        };
        assert!(!read(&index)?);
        for field in 0..6 {
            let mut changed = Stat::read(&path).map_err(|e| e.0)?;
            match field {
                0 => changed.size += 1,
                1 => changed.mode ^= 1,
                2 => changed.ctime.1 ^= 1,
                3 => changed.mtime.1 ^= 1,
                4 => changed.inode ^= 1,
                _ => changed.device ^= 1,
            }
            index.entries[0].stat = Some(changed);
            assert!(read(&index)?, "field {field}");
        }
        let stat = Stat::read(&path).map_err(|e| e.0)?;
        index.written = stat.ctime.0 + 1;
        index.entries[0].stat = Some(stat);
        assert!(read(&index)?);
        index.written = written;
        assert!(!read(&index)?);
        let modified = fs::metadata(&path)?.modified()?;
        fs::write(&path, b"two")?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(modified)?;
        assert_eq!(fs::metadata(&path)?.modified()?, modified);
        assert!(
            read(&index)?,
            "a same-size rewrite with the old mtime must be read"
        );
        Ok(())
    }

    #[test]
    fn both_times_must_precede_the_full_clock_grain() {
        let mut file = Stat {
            size: 1,
            mtime: (8, 999_999_999),
            ctime: (8, 999_999_999),
            inode: 1,
            device: 1,
            mode: 0,
        };
        assert!(file.stable(10));
        file.mtime = (9, 0);
        assert!(!file.stable(10));
        file.mtime = (1, 0);
        for time in [0, 9, 10, 11] {
            file.ctime = (time, 0);
            assert!(!file.stable(10));
        }
    }
}
