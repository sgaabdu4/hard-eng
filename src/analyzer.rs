use crate::git;
use crate::graph;
use crate::key::Disk;
use crate::project::Project;
use crate::report::{self, Format, Location, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, io};
use crate::{booking, jobs, tools, unjudged};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicUsize, Ordering};

mod excluded;
mod formatter;
pub(crate) mod generated;
pub(crate) mod kept;
mod lints;
mod locked;
mod packages;
mod translations;
pub(crate) use excluded::Excluded;
pub(crate) use formatter::lost_settings;
pub(crate) use lints::{loose_packages, lost_lints};
pub(crate) use locked::{outside_packages, unlike_lock};
pub(crate) use packages::included;
use packages::{Packages, Scope};
use translations::{Answer, Translations};

pub(crate) const REPORT: &str = "dart-analyze.report.json";
pub(crate) const CONFIG: &str = ".dart_tool/package_config.json";
const OPTIONS: &str = "analysis_options.yaml";
/// A plugin starts apart from the analyzer, and the same files gave another count of its findings from run to run.
const NO_PLUGINS: &str = "--no-plugins";
const FLAGS: [&str; 5] = [
    "--suppress-analytics",
    "analyze",
    "--format=json",
    "--fatal-infos",
    NO_PLUGINS,
];

/// The folder of a Dart SDK, which can lie inside Flutter.
#[derive(Clone)]
pub(crate) struct Sdk(PathBuf);

/// The parts of Flutter beside its Dart SDK that a test runs with.
const FLUTTER_FOLDERS: [&str; 3] = [
    "artifacts/engine/common",
    "artifacts/engine/HOST",
    "artifacts/material_fonts",
];
const FLUTTER_FILES: [&str; 2] = ["flutter_tools.snapshot", "engine.stamp"];

impl Sdk {
    pub(crate) fn folder(&self) -> &Path {
        &self.0
    }

    pub(crate) fn dart(&self) -> PathBuf {
        self.0.join("bin/dart")
    }

    fn cache(&self) -> Option<&Path> {
        let cache = self.0.parent()?;
        cache.ends_with("bin/cache").then_some(cache)
    }

    pub(crate) fn flutter(&self) -> Option<PathBuf> {
        let flutter = self.cache()?.with_file_name("flutter");
        flutter.is_file().then_some(flutter)
    }

    /// What names the SDK in the key of a record.
    pub(crate) fn version(&self) -> Result<String, CheckError> {
        fs::read(self.0.join("version"))
            .map(|bytes| sha256_hex(&bytes))
            .map_err(io)
    }
}

/// Dart 3.12.0 is the first version that takes the option. An older one ends with a usage error.
fn can_leave_plugins_out(version: &str) -> bool {
    let mut parts = version.trim().split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor)), Some(patch)) => {
            (major, minor) > (3, 12) || (major, minor) == (3, 12) && patch.is_ok()
        }
        _ => false,
    }
}

/// The options for this SDK, and whether they leave the plugins out.
fn flags(sdk: &Path) -> Result<(&'static [&'static str], bool), CheckError> {
    let version = fs::read_to_string(sdk.join("version")).map_err(io)?;
    let is_left_out = can_leave_plugins_out(&version);
    let end = FLAGS.len() - usize::from(!is_left_out);
    Ok((FLAGS.get(..end).unwrap_or_default(), is_left_out))
}

fn sdk_root(binary: &Path, flutter: bool) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if !executable(binary) {
        return None;
    }
    let binary = binary.canonicalize().ok()?;
    let bin = binary.parent()?;
    let root = if flutter {
        bin.join("cache/dart-sdk").canonicalize().ok()?
    } else {
        bin.parent()?.to_owned()
    };
    (root.join("version").is_file()
        && executable(&root.join("bin/dart"))
        && (flutter || binary == root.join("bin/dart")))
    .then_some(root)
}

/// The one version that `dart` of hard-eng.json names. A Flutter holds its own Dart, so a project with a package that
/// needs Flutter takes none beside it.
fn named_dart(root: &Path) -> Option<(String, bool)> {
    let version = Project::optional(root).ok()??.dart?;
    let files = git::tree_files(root, ".").ok()?;
    let mut packages = files
        .iter()
        .filter_map(|file| file.strip_suffix("pubspec.yaml"))
        .filter(|folder| folder.is_empty() || folder.ends_with('/'));
    let has_flutter =
        packages.any(|folder| crate::dart_test::uses_flutter(&root.join(folder)).unwrap_or(true));
    Some((version, has_flutter))
}

fn dart_on_path(version: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let mut all = std::env::split_paths(&path).flat_map(|dir| {
        [("dart", false), ("flutter", true)]
            .into_iter()
            .filter_map(move |(tool, is_flutter)| sdk_root(&dir.join(tool), is_flutter))
    });
    all.find(|sdk| fs::read_to_string(sdk.join("version")).is_ok_and(|it| it.trim() == version))
}

/// Which Dart judged when the one that hard-eng.json names is not here, because two versions can give two answers.
pub(crate) fn other_dart(root: &Path) -> Option<String> {
    let (named, has_flutter) = named_dart(root)?;
    let used = dart_sdk(root, None).ok()?.0;
    let version = fs::read_to_string(used.join("version")).ok()?;
    let version = version.trim();
    let (why, step) = if has_flutter {
        (
            "a package needs Flutter, which has a Dart of its own",
            format!("Name {version} there, or the Flutter version alone"),
        )
    } else {
        (
            "it is not on PATH",
            format!("Put Dart {named} on PATH, or name the version that the project uses"),
        )
    };
    (version != named).then(|| {
        format!(
            "{}Dart {named}: hard-eng.json names it, but {why}, so Dart {version} of {} judged and can give other findings. {step}",
            unjudged::START,
            git::shown(&used)
        )
    })
}

pub(crate) fn dart_sdk(root: &Path, store: Option<&Store>) -> Result<Sdk, CheckError> {
    let bad = |error: tools::ToolsError| CheckError(error.to_string());
    let lock = match fs::read_to_string(root.join("tools.lock.json")) {
        Ok(text) => tools::parse_lock(&text).map_err(bad)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            tools::embedded_lock().map_err(bad)?
        }
        Err(e) => return Err(io(e)),
    };
    for tool in ["dart", "flutter"] {
        if lock.tools.contains_key(tool) {
            let platform =
                tools::platform().ok_or_else(|| CheckError("unsupported SDK platform".into()))?;
            let binary = tools::verified(
                &lock,
                tool,
                platform,
                &tools::data_dir_from_env().map_err(bad)?,
                store,
            )
            .map_err(bad)?;
            return sdk_root(&binary, tool == "flutter")
                .map(Sdk)
                .ok_or_else(|| CheckError(format!("no Dart SDK in the {tool} pin")));
        }
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let named = named_dart(root).filter(|(_, has_flutter)| !has_flutter);
    if let Some(sdk) = named.and_then(|(version, _)| dart_on_path(&version)) {
        return Ok(Sdk(sdk));
    }
    let on_path = |tool: &str, is_flutter: bool| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(tool))
            .find(|binary| sdk_root(binary, is_flutter).is_some())
    };
    let flutter = crate::flutter_version::choose(root, on_path("flutter", true))?;
    if let Some(binary) = &flutter
        && sdk_root(binary, true).is_none()
    {
        return Err(CheckError(format!(
            "the Flutter of {} has no Dart SDK yet. Next step: run flutter --version with it one time.",
            git::shown(binary)
        )));
    }
    let found = flutter
        .and_then(|binary| sdk_root(&binary, true))
        .or_else(|| sdk_root(&on_path("dart", false)?, false));
    if let Some(sdk) = found {
        return Ok(Sdk(sdk));
    }
    Err(CheckError(
        "Dart SDK unavailable. Put flutter or dart on PATH.".into(),
    ))
}

/// Reads the imports of the Dart files of the app on all processors, so that `directives` finds them known.
fn read_ahead(app: &Path) {
    let files = git::tree_files(app, ".").unwrap_or_default();
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
            if file.ends_with(".dart")
                && let Ok(source) = fs::read_to_string(app.join(file))
            {
                let _ = crate::graph::dart_uris(&source);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            scope.spawn(work);
        }
    });
}

/// Each file that was followed, with the folder of the list that gave its names their meaning.
type Seen = BTreeSet<(PathBuf, PathBuf)>;

fn directives(
    entry: &Path,
    app: &Path,
    packages: &Packages,
    seen: &mut Seen,
) -> Result<(), String> {
    let list = packages.of(entry);
    let mark = |file: &Path| (list.dir.clone(), file.to_owned());
    let mut pending = vec![entry.to_owned()];
    while let Some(file) = pending.pop() {
        if !seen.insert(mark(&file)) {
            continue;
        }
        packages.nested(&file, app, &[CONFIG, "pubspec.yaml"])?;
        let unknown = || format!("cannot read Dart directives in {}", git::shown(&file));
        let source = fs::read_to_string(&file).map_err(|_| unknown())?;
        let place = packages.source(&file).unwrap_or_else(|| file.clone());
        let is_own = packages.in_repository(&file);
        let quick = if is_own {
            None
        } else {
            crate::graph::dart_head(&source)
        };
        let mut uris = match quick {
            Some(uris) => uris,
            None => crate::graph::dart_uris(&source).ok_or_else(unknown)?,
        };
        if is_own {
            for (_, rest) in source.lines().filter_map(|l| l.split_once("@docImport")) {
                let line = format!("import {rest}");
                let named = crate::graph::dart_uris(&line).filter(|uris| !uris.is_empty());
                uris.extend(named.ok_or_else(unknown)?);
            }
        }
        for uri in uris {
            if uri.starts_with("dart:") {
                continue;
            }
            let target = list.resolve(&place, &uri);
            if let Some(target) = &target
                && seen.contains(&mark(target))
            {
                continue;
            }
            pending.push(match target {
                Some(path) if packages.covered(&path) => path,
                Some(path) if !packages::there(&path) => {
                    return Err(format!(
                        "{} uses {uri}, which is missing",
                        git::shown(&file)
                    ));
                }
                _ => {
                    return Err(format!(
                        "{} uses {uri} outside analyzer inputs",
                        git::shown(&file)
                    ));
                }
            });
        }
    }
    Ok(())
}

struct Inputs<'a> {
    root: &'a Path,
    sdk: &'a Path,
    records: &'a Path,
    tree: &'a str,
    base: &'a str,
    store: Option<&'a Store>,
}

impl Inputs<'_> {
    /// The names and the content of all that lies outside the repository.
    fn outer(&self, top: &Path, packages: &Packages) -> Result<Vec<String>, String> {
        if packages
            .roots
            .iter()
            .any(|(dir, real)| [dir, real].iter().any(|p| p.starts_with(top.join(".git"))))
        {
            return Err("package root in Git metadata".into());
        }
        let mut inputs = Vec::new();
        for (dir, real) in packages.roots.iter().filter(|(dir, real)| dir != real) {
            inputs.push(format!("{dir:?} is {real:?}"));
        }
        let outside: BTreeSet<&Path> = packages
            .outside()
            .map(PathBuf::as_path)
            .chain([self.sdk])
            .collect();
        for dir in outside {
            self.refuse_overlap(dir)?;
            inputs.push(git::shown(dir));
            let unread = |link: &Path| dir != self.sdk && packages.tool_link(link, self.root);
            let digest = Disk::directory(dir, self.store, &unread, |_, _| Ok(()));
            inputs.push(digest.map_err(|e| e.0)?);
        }
        Ok(inputs)
    }

    fn refuse_overlap(&self, dir: &Path) -> Result<(), String> {
        let is_store = self.store.is_some_and(|s| s.stats(dir).starts_with(dir));
        if self.records.starts_with(dir) || is_store {
            return Err("the store or records overlap analyzer inputs".into());
        }
        Ok(())
    }

    fn key(&self, mut inspect: impl FnMut(&Path, &Packages)) -> Result<String, String> {
        let top = git::repository(self.root).map_err(|e| e.0)?;
        let (flags, is_left_out) = flags(self.sdk).map_err(|e| e.0)?;
        if !is_left_out && let Some(name) = Packages::plugins(self.root, &top).first() {
            return Err(format!(
                "the analyzer plugin {name} runs, because Dart before 3.12 has no option that leaves it out"
            ));
        }
        let prefix = self.root.strip_prefix(&top).map_err(|e| e.to_string())?;
        let packages = Packages::read(self.root, &top)?;
        let scope = Scope::read(self.root, &packages).map_err(|e| e.0)?;
        let mut inputs = vec![
            env!("PROGRAM_BUILD").to_owned(),
            jobs::ANALYZE.into(),
            std::env::consts::OS.into(),
            std::env::consts::ARCH.into(),
            self.base.into(),
            self.tree.into(),
            git::shown(prefix),
            sha256_hex(&fs::read(self.sdk.join("version")).map_err(|e| e.to_string())?),
            format!("{flags:?}"),
        ];
        for name in work::KEPT_ENV {
            inputs.push(format!("{name} {:?}", std::env::var_os(name)));
        }
        self.refuse_overlap(&top)?;
        let unread = |link: &Path| packages.tool_link(link, self.root);
        let digest = Disk::directory(&top, self.store, &unread, |path, is_link| {
            let mut found = |file: &Path| inspect(file, &packages);
            scope.judge(&top.join(path), is_link, &packages, &mut found)
        });
        inputs.push(digest.map_err(|e| e.0)?);
        inputs.extend(self.outer(&top, &packages)?);
        Ok(sha256_hex(format!("{inputs:?}").as_bytes()))
    }
}

/// The folders outside the repository that the packages use, each with a digest of its content or the reason that it has none.
pub(crate) fn outside_state(packages: &[PathBuf], store: Option<&Store>) -> Vec<String> {
    let mut found = BTreeMap::new();
    let mut unread = Vec::new();
    for package in packages {
        let top = git::repository(package).map_err(|why| why.0);
        match top.and_then(|top| Packages::read(package, &top)) {
            Err(why) => unread.push(why),
            Ok(list) => {
                for dir in list.outside() {
                    found.entry(dir.clone()).or_insert_with(|| {
                        let is_store = store.is_some_and(|store| store.stats(dir).starts_with(dir));
                        if is_store {
                            return "it holds the result store".to_owned();
                        }
                        let unread = |link: &Path| list.tool_link(link, package);
                        let digest = Disk::directory(dir, store, &unread, |_, _| Ok(()));
                        digest.unwrap_or_else(|why| why.0)
                    });
                }
            }
        }
    }
    let found = found.iter();
    let found = found.map(|(dir, state)| format!("{} {state}", git::shown(dir)));
    found.chain(unread).collect()
}

/// What the tests of `package` read outside the repository.
pub(crate) fn outside(
    package: &Path,
    sdk: &Sdk,
    store: Option<&Store>,
    records: &Path,
    is_flutter: bool,
) -> Result<Vec<String>, String> {
    let inputs = Inputs {
        root: package,
        sdk: &sdk.0,
        records,
        tree: "",
        base: "",
        store,
    };
    let top = git::repository(package).map_err(|e| e.0)?;
    let mut found = inputs.outer(&top, &Packages::read(package, &top)?)?;
    if let Some(cache) = sdk.cache().filter(|_| is_flutter) {
        let host = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("macos", _) => "darwin-x64",
            (_, "aarch64") => "linux-arm64",
            _ => "linux-x64",
        };
        for name in FLUTTER_FOLDERS {
            let dir = cache.join(name.replace("HOST", host));
            if packages::there(&dir) {
                let digest = Disk::directory(&dir, store, &|_| false, |_, _| Ok(()));
                found.push(digest.map_err(|e| e.0)?);
            }
        }
        for name in FLUTTER_FILES {
            let bytes = fs::read(cache.join(name)).map_err(|e| format!("{name}: {e}"))?;
            found.push(sha256_hex(&bytes));
        }
    }
    Ok(found)
}

/// The key of a failed run, or none when a part of its inputs has no name. `is_strict` also follows each directive.
pub(crate) fn failure_key(
    project: &Path,
    root: &Path,
    base: &str,
    tree: &str,
    store: &Store,
    records: &Path,
    is_strict: bool,
) -> Option<String> {
    let inputs = Inputs {
        root,
        sdk: &dart_sdk(project, Some(store)).ok()?.0,
        records,
        tree,
        base,
        store: Some(store),
    };
    let mut is_covered = true;
    let mut seen = BTreeSet::new();
    let key = inputs.key(|file, packages| {
        is_covered &= !is_strict || directives(file, root, packages, &mut seen).is_ok();
    });
    key.ok().filter(|_| is_covered)
}

/// The report of a failure names its files by their full path, so it answers only for the same folder.
fn failed(key: &str, root: &Path) -> String {
    sha256_hex(format!("failed {key} {root:?}").as_bytes())
}

fn answered(
    store: &Store,
    key: &str,
    root: &Path,
    evidence: &Path,
    read: &dyn Fn(Option<i32>) -> Outcome,
) -> Result<Option<Outcome>, CheckError> {
    for (key, is_pass) in [(key.to_owned(), true), (failed(key, root), false)] {
        if let Lookup::Report(bytes) = store.lookup(&key) {
            fs::write(evidence, bytes).map_err(io)?;
            let outcome = read(Some(0));
            if !matches!(outcome, Outcome::Invalid(_)) && (outcome == Outcome::Pass) == is_pass {
                return Ok(Some(outcome));
            }
        }
    }
    Ok(None)
}

/// Dart names each file by its full path. The other jobs name it from the project.
fn placed(outcome: Outcome, root: &Path) -> Outcome {
    let Outcome::Findings {
        count,
        mut locations,
    } = outcome
    else {
        return outcome;
    };
    for place in &mut locations {
        if let Some(inside) = Path::new(&place.file)
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
        {
            place.file = inside.to_owned();
        }
    }
    Outcome::Findings { count, locations }
}

/// The job `dart-lint` runs the rules of the plugins in `ruled` for each settings file there.
fn plugins(
    roots: &[PathBuf],
    ruled: &BTreeMap<PathBuf, BTreeSet<&str>>,
) -> Result<Option<String>, CheckError> {
    let mut names = BTreeSet::new();
    for root in roots {
        for (file, mut found) in Packages::plugins_by_file(root, &git::repository(root)?) {
            let own = file.canonicalize().ok().and_then(|file| ruled.get(&file));
            if let Some(own) = own {
                found.retain(|name| !own.contains(name.as_str()));
            }
            names.extend(found);
        }
    }
    let word = if names.len() == 1 {
        "plugin"
    } else {
        "plugins"
    };
    let names: Vec<String> = names.into_iter().collect();
    Ok((!names.is_empty()).then(|| {
        format!(
            "{}{}: the analyzer {word} {}, because the analyzer runs without plugins",
            unjudged::START,
            jobs::ANALYZE,
            names.join(", ")
        )
    }))
}

pub(crate) struct Run<'a> {
    pub(crate) project: &'a Path,
    /// The folders from the project that the analyzer starts in.
    pub(crate) roots: &'a [String],
    pub(crate) dir: &'a Path,
    pub(crate) tree: &'a str,
    pub(crate) base: &'a str,
    pub(crate) store: Option<&'a Store>,
    pub(crate) lints: &'a crate::dart_lints::Judged,
}

pub(crate) struct Analyzed {
    pub(crate) job: Job,
    pub(crate) is_hit: bool,
    pub(crate) lines: Vec<String>,
    pub(crate) notes: Vec<String>,
    /// An input outside the tree of Git changed while the analyzer ran.
    pub(crate) is_moved: bool,
}

/// What the analyzer names for an import with no file behind it.
const MISSING: &str = "uri_does_not_exist";

struct Part {
    job: Job,
    is_hit: bool,
    is_moved: bool,
    unused: Option<String>,
}

/// The package with no resolved packages from which an import cannot be found. Its hundreds of findings have this one cause.
fn unresolved(project: &Path, outcome: &Outcome) -> Result<Option<String>, CheckError> {
    let Outcome::Findings { locations, .. } = outcome else {
        return Ok(None);
    };
    let is_import = |place: &&Location| place.rule.as_deref() == Some(MISSING);
    let mut lost = locations.iter().filter(is_import).peekable();
    if lost.peek().is_none() {
        return Ok(None);
    }
    let packages = crate::dart_jobs::packages(project)?;
    let owners = lost.filter_map(|place| graph::owner(packages.iter(), &place.file));
    let owners: BTreeSet<&String> = owners.collect();
    for dir in owners {
        let has_list = crate::dart_format::has_list(&project.join(dir));
        if !has_list && !crate::dart_jobs::is_member(project, dir)? {
            return Ok(Some(graph::shown(dir).to_owned()));
        }
    }
    Ok(None)
}

fn analyze(project: &Path, root: &Path, sdk: &Sdk, cache: &Path) -> Result<Output, CheckError> {
    let unit = git::shown(root.strip_prefix(project).unwrap_or(root));
    booking::run(project, jobs::ANALYZE, [unit], |lease| {
        let mut cmd = work::tool_command(&sdk.dart(), root);
        cmd.args(flags(&sdk.0)?.0)
            .arg(format!("--cache={}", git::shown(cache)));
        lease.output(cmd).map_err(io)
    })
}

/// Lets the analyzer work out each package that the kept folder does not know yet, and judges nothing. The first turn end of a session then has time enough.
pub(crate) fn fill(project: &Path) -> Result<(), CheckError> {
    let project = &fs::canonicalize(project).map_err(io)?;
    let packages = crate::dart_jobs::packages(project)?;
    let sdk = dart_sdk(project, None)?;
    let Some(kept) = kept::Folder::of(&sdk) else {
        return Ok(());
    };
    let Some(_lock) = kept.lock() else {
        return Ok(());
    };
    for dir in crate::dart_jobs::outermost(&packages) {
        let root = project.join(dir);
        if kept.knows(&root) || !crate::dart_format::resolved(&root) {
            continue;
        }
        let output = analyze(project, &root, &sdk, &kept.path)?;
        if matches!(output.status.code(), Some(0..=3)) {
            kept.learnt(&root);
        }
    }
    Ok(())
}

impl Run<'_> {
    fn part(&self, sdk: &Sdk, root: &Path, evidence: PathBuf) -> Result<Part, CheckError> {
        let store = self.store;
        let inputs = Inputs {
            root,
            sdk: &sdk.0,
            records: self.dir,
            tree: self.tree,
            base: self.base,
            store,
        };
        // With no store it still tells if an input changed while the analyzer ran.
        let mut key = inputs.key(|_, _| {});
        let read = |code| {
            placed(
                report::read(&Format::DartAnalyzer, code, &evidence),
                self.project,
            )
        };
        let part = |outcome, is_hit, is_moved, unused| Part {
            job: Job {
                name: jobs::ANALYZE,
                inputs: String::new(),
                evidence: evidence.clone(),
                outcome,
                skipped: false,
            },
            is_hit,
            is_moved,
            unused,
        };
        if let (Some(store), Ok(key)) = (store, &key)
            && let Some(outcome) = answered(store, key, root, &evidence, &read)?
        {
            work::stat("result store: hit");
            return Ok(part(outcome, true, false, None));
        }
        if !crate::dart_format::resolved(root) {
            let place = git::shown(root.strip_prefix(self.project).unwrap_or(root));
            let place = graph::shown(&place);
            let why = format!("{place} {}", crate::dart_test::UNRESOLVED);
            fs::write(&evidence, format!("{why}\n")).map_err(io)?;
            return Ok(part(Outcome::Invalid(why), false, false, None));
        }
        let start = |cache: &Path| {
            let output = analyze(self.project, root, sdk, cache)?;
            fs::write(&evidence, &output.stdout).map_err(io)?;
            let outcome = read(output.status.code());
            Ok::<_, CheckError>((output, outcome))
        };
        let kept = kept::Folder::of(sdk);
        let (mut output, mut outcome) = match &kept {
            Some(kept) => start(&kept.path)?,
            None => start(work::TempFolder::create("analyzer-cache")?.path())?,
        };
        if let Some(kept) = kept {
            if !matches!(outcome, Outcome::Invalid(_)) {
                kept.learnt(root);
            } else if kept.is_filled && output.status.code().is_some() {
                (output, outcome) = start(work::TempFolder::create("analyzer-cache")?.path())?;
                if !matches!(outcome, Outcome::Invalid(_)) {
                    kept.remove();
                }
            }
        }
        let said = str::from_utf8(&output.stderr).unwrap_or_default();
        if let Outcome::Invalid(why) = &mut outcome
            && output.stdout.is_empty()
            && let Some(line) = said.lines().map(str::trim).find(|line| !line.is_empty())
        {
            why.push_str(&format!(": {line}"));
        }
        if let Some(place) = unresolved(self.project, &outcome)? {
            let why = format!("{place} {}", crate::dart_test::UNRESOLVED);
            return Ok(part(Outcome::Invalid(why), false, false, None));
        }
        let mut refusal = None;
        let mut seen = BTreeSet::new();
        if store.is_some() && key.is_ok() {
            read_ahead(root);
        }
        let after = |file: &Path, packages: &Packages| {
            if store.is_some() && refusal.is_none() {
                refusal = directives(file, root, packages, &mut seen).err();
            }
        };
        if key.is_ok() && inputs.key(after) != key {
            return Ok(part(outcome, false, true, None));
        }
        if let Some(reason) = refusal {
            key = Err(reason);
        }
        let place = |key: &String| match outcome {
            Outcome::Pass => Some(key.clone()),
            Outcome::Findings { .. } => Some(failed(key, root)),
            Outcome::Invalid(_) => None,
        };
        let (note, unused) = match (store, key) {
            (None, _) => ("off", None),
            (Some(_), Err(why)) => ("miss", Some(why)),
            (Some(store), Ok(key)) => match place(&key) {
                Some(place) => {
                    store.save_report(&place, &output.stdout)?;
                    ("miss, stored", None)
                }
                None => ("miss", None),
            },
        };
        work::stat(&format!("result store: {note}"));
        Ok(part(outcome, false, false, unused))
    }

    /// A generated file that is older than its translations is a finding, in the form of the analyzer.
    fn translated(&self, sdk: &Sdk, folder: &str, evidence: PathBuf) -> Result<Part, CheckError> {
        let translations = Translations {
            project: self.project,
            folder,
            sdk,
            store: self.store,
        };
        let shown = crate::graph::shown(folder);
        let answer = translations.answer()?;
        let found = match &answer {
            Answer::Fits { .. } | Answer::Moved | Answer::Random => None,
            Answer::Old { first, count } => {
                let files = match count {
                    1 => "this file does".to_owned(),
                    count => format!("this file and {} more do", count - 1),
                };
                let why = format!(
                    "{files} not fit the translation files. Run `dart run slang` in {shown}"
                );
                Some((first.clone(), "old-translations", why))
            }
            Answer::Unread(why) => Some((
                crate::graph::join(folder, "pubspec.yaml"),
                "unread-translations",
                format!("`dart run slang` cannot write the translations of {shown}: {why}"),
            )),
        };
        let items: Vec<serde_json::Value> = found
            .into_iter()
            .map(|(file, code, why)| {
                serde_json::json!({
                    "code": code,
                    "problemMessage": why,
                    "location": { "file": file, "range": { "start": { "line": 1 } } },
                })
            })
            .collect();
        let report = serde_json::json!({ "version": 1, "diagnostics": items });
        fs::write(&evidence, report.to_string()).map_err(io)?;
        let code = i32::from(!items.is_empty());
        Ok(Part {
            is_hit: matches!(answer, Answer::Fits { is_hit: true }),
            is_moved: matches!(answer, Answer::Moved),
            unused: matches!(answer, Answer::Random).then(|| {
                format!(
                    "{}{}: the translations of {shown}, because `obfuscation` in the settings of slang has no `secret`, so each run writes other names",
                    crate::unjudged::START,
                    jobs::ANALYZE
                )
            }),
            job: Job {
                name: jobs::ANALYZE,
                inputs: String::new(),
                outcome: report::read(&Format::DartAnalyzer, Some(code), &evidence),
                evidence,
                skipped: false,
            },
        })
    }

    pub(crate) fn job(&self) -> Result<Analyzed, CheckError> {
        let sdk = dart_sdk(self.project, self.store)?;
        let roots: Vec<PathBuf> = self
            .roots
            .iter()
            .map(|dir| match dir.as_str() {
                "" => self.project.to_owned(),
                _ => self.project.join(dir),
            })
            .collect();
        let mut parts = Vec::new();
        for (number, root) in roots.iter().enumerate() {
            let name = match roots.len() {
                1 => REPORT.to_owned(),
                _ => format!("{}.{number}.report.json", jobs::ANALYZE),
            };
            parts.push(self.part(&sdk, root, self.dir.join(name))?);
        }
        let translated = translations::packages(self.project)?;
        for (number, folder) in translated.iter().enumerate() {
            let evidence = self
                .dir
                .join(format!("dart-translations.{number}.report.json"));
            parts.push(self.translated(&sdk, folder, evidence)?);
        }
        let evidence = self.dir.join(REPORT);
        if parts.len() != 1 {
            let reports: Vec<&Path> = parts
                .iter()
                .map(|part| part.job.evidence.as_path())
                .collect();
            join_reports(&reports, &evidence)?;
        }
        let mut lines = Vec::new();
        let mut notes = Vec::new();
        for (part, root) in parts.iter().zip(&roots) {
            lines.extend(generated::lines(self.project, root, &part.job)?);
            notes.extend(part.unused.as_ref().map(|why| {
                let place = git::shown(root.strip_prefix(self.project).unwrap_or(root));
                let place = if place.is_empty() {
                    String::new()
                } else {
                    format!(" in {place}")
                };
                format!("{}{place}: result store: not used ({why})", jobs::ANALYZE)
            }));
        }
        for part in parts.iter().skip(roots.len()) {
            lines.extend(work::describe(&part.job));
            notes.extend(part.unused.clone());
        }
        if flags(&sdk.0)?.1 {
            notes.extend(plugins(
                &roots,
                &crate::dart_lints::settings(self.project, self.lints),
            )?);
        }
        Ok(Analyzed {
            is_hit: parts.iter().all(|part| part.is_hit),
            is_moved: parts.iter().any(|part| part.is_moved),
            job: Job {
                name: jobs::ANALYZE,
                inputs: String::new(),
                evidence,
                outcome: crate::dart_jobs::merged(parts.into_iter().map(|part| part.job.outcome)),
                skipped: false,
            },
            lines,
            notes,
        })
    }
}

/// One report for all roots. A report that cannot be read stays as it is, so that nothing hides it.
fn join_reports(parts: &[&Path], place: &Path) -> Result<(), CheckError> {
    let mut all = Vec::new();
    for part in parts {
        let bytes = fs::read(part).map_err(io)?;
        let report: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let (Some(found), true) = (report["diagnostics"].as_array(), report["version"] == 1) else {
            return fs::write(place, bytes).map_err(io);
        };
        all.extend(found.iter().cloned());
    }
    let report = serde_json::json!({ "version": 1, "diagnostics": all });
    fs::write(place, report.to_string()).map_err(io)
}

#[test]
fn only_a_released_dart_from_3_12_on_leaves_the_plugins_out() {
    for (version, can) in [
        ("3.12.0\n", true),
        ("3.14.5", true),
        ("4.0.0", true),
        ("3.13.0-12.0.dev", true),
        ("3.12.0-1.0.beta", false),
        ("3.11.4", false),
        ("2.19.6", false),
        ("main", false),
    ] {
        assert_eq!(can_leave_plugins_out(version), can, "{version}");
    }
}
