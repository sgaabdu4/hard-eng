use crate::git::{self, TreeHasher};
use crate::key::{Disk, Repair, Unnamed};
use crate::record::{Evidence, Writer};
use crate::report::{self, Format, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, Stamp, Summary, io};
use crate::{booking, jobs, tools, unjudged};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

pub(crate) const REPORT: &str = "dart-analyze.report.json";
const CONFIG: &str = ".dart_tool/package_config.json";
const FLAGS: [&str; 4] = [
    "--suppress-analytics",
    "analyze",
    "--format=json",
    "--fatal-infos",
];

pub(crate) fn app(root: &Path) -> bool {
    git::is_project_file(root, "pubspec.yaml") && !root.join("package.json").exists()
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

fn dart_sdk(root: &Path, store: Option<&Store>) -> Result<PathBuf, CheckError> {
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
                .ok_or_else(|| CheckError(format!("no Dart SDK in the {tool} pin")));
        }
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    for tool in ["flutter", "dart"] {
        if let Some(sdk) = std::env::split_paths(&path)
            .find_map(|dir| sdk_root(&dir.join(tool), tool == "flutter"))
        {
            return Ok(sdk);
        }
    }
    Err(CheckError(
        "Dart SDK unavailable. Put flutter or dart on PATH.".into(),
    ))
}

struct Packages {
    roots: BTreeSet<PathBuf>,
    libraries: BTreeMap<String, Url>,
}

fn packages(root: &Path) -> Result<Packages, String> {
    let bytes = git::read_project_file(root, CONFIG).ok_or(CONFIG)?;
    let config: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if config["configVersion"] != 2 {
        return Err("unsupported package config".into());
    }
    let base = Url::from_file_path(root.join(CONFIG)).map_err(|_| CONFIG)?;
    let mut paths = BTreeSet::new();
    let mut libraries = BTreeMap::new();
    for entry in config["packages"].as_array().ok_or("no package list")? {
        let uri = base
            .join(entry["rootUri"].as_str().ok_or("missing package root")?)
            .map_err(|e| e.to_string())?;
        let dir = uri.to_file_path().map_err(|_| "non-file package root")?;
        if !dir.is_dir() || dir.canonicalize().ok().as_ref() != Some(&dir) {
            return Err(format!(
                "missing or linked package root {}",
                git::shown(&dir)
            ));
        }
        let name = entry["name"].as_str().ok_or("missing package name")?;
        let base = Url::from_directory_path(&dir).map_err(|_| CONFIG)?;
        let library = match entry.get("packageUri") {
            Some(value) => base
                .join(value.as_str().ok_or(CONFIG)?)
                .map_err(|e| e.to_string())?,
            None => base,
        };
        let library = library.to_file_path().map_err(|_| CONFIG)?;
        if !library.starts_with(&dir) || library.starts_with(dir.join(".git")) {
            return Err(format!("package library outside {}", git::shown(&dir)));
        }
        let library = Url::from_directory_path(library).map_err(|_| CONFIG)?;
        if libraries.insert(name.to_owned(), library).is_some() {
            return Err(format!("duplicate package {name}"));
        }
        paths.insert(dir);
    }
    if !paths.contains(root) {
        return Err("package config omits the app".into());
    }
    Ok(Packages {
        roots: paths,
        libraries,
    })
}

impl Packages {
    fn resolve(&self, file: &Path, uri: &str) -> Option<PathBuf> {
        let url = if let Some(spec) = uri.strip_prefix("package:") {
            let (name, path) = spec.split_once('/')?;
            self.libraries.get(name)?.join(path).ok()?
        } else {
            Url::from_file_path(file).ok()?.join(uri).ok()?
        };
        let path = url.to_file_path().ok()?;
        (!path
            .components()
            .any(|p| p == std::path::Component::ParentDir)
            && self
                .roots
                .iter()
                .any(|root| path.starts_with(root) && !path.starts_with(root.join(".git"))))
        .then_some(path)
    }

    fn options(&self, path: &Path, chain: &mut BTreeSet<PathBuf>) -> Result<(), Unnamed> {
        let error = || Repair::Read.refuse(format!("unsupported settings in {}", git::shown(path)));
        if !chain.insert(path.to_owned()) {
            return Err(error());
        }
        let bytes = fs::read(path).map_err(|_| error())?;
        let settings: serde_json::Value = yaml_serde::from_slice(&bytes).map_err(|_| error())?;
        if settings.get("plugins").is_some()
            || settings["analyzer"].get("plugins").is_some()
            || settings["analyzer"].get("<<").is_some()
            || settings.get("<<").is_some()
        {
            return Err(error());
        }
        if let Some(include) = settings.get("include") {
            for value in include
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(std::slice::from_ref(include))
            {
                let uri = value.as_str().ok_or_else(error)?;
                let target = self
                    .resolve(path, uri)
                    .filter(|p| p.is_file() && p.canonicalize().as_ref().ok() == Some(p))
                    .ok_or_else(|| {
                        Repair::ProjectFile
                            .refuse(format!("unresolved include {uri} in {}", git::shown(path)))
                    })?;
                self.options(&target, chain)?;
            }
        }
        chain.remove(path);
        Ok(())
    }
}

fn directives(
    entry: &Path,
    app: &Path,
    repository: &Path,
    packages: &Packages,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    let mut pending = vec![entry.to_owned()];
    while let Some(file) = pending.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        for dir in file.ancestors().skip(1) {
            if dir == app
                || packages.roots.contains(dir)
                || (dir.starts_with(repository) && !dir.starts_with(app))
            {
                break;
            }
            for name in [CONFIG, "pubspec.yaml"] {
                let marker = dir.join(name);
                if !matches!(fs::symlink_metadata(&marker),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                {
                    return Err(format!(
                        "{} is under a nested package at {}",
                        git::shown(&file),
                        git::shown(&marker)
                    ));
                }
            }
        }
        let unknown = || format!("cannot read Dart directives in {}", git::shown(&file));
        let source = fs::read_to_string(&file).map_err(|_| unknown())?;
        for uri in crate::graph::dart_uris(&source).ok_or_else(unknown)? {
            if !uri.starts_with("dart:") {
                let target = packages.resolve(&file, uri).ok_or_else(|| {
                    format!("{} uses {uri} outside analyzer inputs", git::shown(&file))
                })?;
                pending.push(target);
            }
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
    fn key(&self, mut inspect: impl FnMut(&Path, &Path, &Packages)) -> Result<String, String> {
        let top = git::repository(self.root).map_err(|e| e.0)?;
        let prefix = self.root.strip_prefix(&top).map_err(|e| e.to_string())?;
        let mut packages = packages(self.root)?;
        let roots = &mut packages.roots;
        for parent in top.ancestors().skip(1) {
            let path = parent.join("analysis_options.yaml");
            if !matches!(fs::symlink_metadata(&path),Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                return Err(format!("{} lies above the repository", git::shown(&path)));
            }
        }
        if roots.iter().any(|dir| dir.starts_with(top.join(".git"))) {
            return Err("package root in Git metadata".into());
        }
        roots.retain(|dir| !dir.starts_with(&top));
        roots.insert(self.sdk.to_owned());
        let mut inputs = vec![
            env!("PROGRAM_BUILD").to_owned(),
            jobs::ANALYZE.into(),
            std::env::consts::OS.into(),
            std::env::consts::ARCH.into(),
            self.base.into(),
            self.tree.into(),
            git::shown(prefix),
            sha256_hex(&fs::read(self.sdk.join("version")).map_err(|e| e.to_string())?),
            format!("{FLAGS:?}"),
        ];
        for name in work::KEPT_ENV {
            inputs.push(format!("{name} {:?}", std::env::var_os(name)));
        }
        roots.insert(top.clone());
        let roots = &packages.roots;
        for dir in std::iter::once(&top).chain(roots.iter().filter(|dir| *dir != &top)) {
            if self.records.starts_with(dir)
                || self.store.is_some_and(|s| s.stats(dir).starts_with(dir))
            {
                return Err("the store or records overlap analyzer inputs".into());
            }
            if dir != &top {
                inputs.push(git::shown(dir));
            }
            inputs.push(
                Disk::directory(dir, self.store, |path| {
                    if dir == &top
                        && path.ends_with("analysis_options.yaml")
                        && (path.starts_with(prefix)
                            || path
                                .parent()
                                .is_some_and(|parent| prefix.starts_with(parent)))
                    {
                        packages.options(&dir.join(path), &mut BTreeSet::new())?;
                    }
                    if dir == &top
                        && path.starts_with(prefix)
                        && path.extension().is_some_and(|ext| ext == "dart")
                    {
                        inspect(&dir.join(path), &top, &packages);
                    }
                    Ok(())
                })
                .map_err(|e| e.0)?,
            );
        }
        Ok(sha256_hex(format!("{inputs:?}").as_bytes()))
    }
}

/// The key of a failed run, or none when a part of its inputs has no name. `is_strict` also follows each directive.
pub(crate) fn failure_key(
    root: &Path,
    base: &str,
    tree: &str,
    store: &Store,
    records: &Path,
    is_strict: bool,
) -> Option<String> {
    let inputs = Inputs {
        root,
        sdk: &dart_sdk(root, Some(store)).ok()?,
        records,
        tree,
        base,
        store: Some(store),
    };
    let mut is_covered = true;
    let mut seen = BTreeSet::new();
    let key = inputs.key(|file, repository, packages| {
        is_covered &= !is_strict || directives(file, root, repository, packages, &mut seen).is_ok();
    });
    key.ok().filter(|_| is_covered)
}

pub(crate) fn run(
    options: &crate::check::Options,
    writer: &Writer,
    store: Option<&Store>,
    ledger: &mut work::RunLedger,
) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    git::refuse_hidden(&root)?;
    let git::Compared { asked, from: base } = git::compared(&root, &options.base)?;
    let changes = git::changes(&root, &base)?;
    if changes.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec![
                "hard-eng check: pass, no file changed".into(),
                crate::owed::end_line(&[]),
            ],
        });
    }
    work::refuse_replaced_package(&root, &base)?;
    ledger.plan(
        &asked,
        vec![jobs::Expected {
            workflow: jobs::WORKFLOW.into(),
            job: jobs::ANALYZE.into(),
        }],
    );
    let sdk = dart_sdk(&root, store)?;
    let hasher = TreeHasher::new(&root);
    let tree = hasher.hash()?;
    let dir = work::absolute(&options.records)?.join(&tree);
    fs::create_dir_all(&dir).map_err(io)?;
    let evidence = dir.join(REPORT);
    let inputs = Inputs {
        root: &root,
        sdk: &sdk,
        records: &dir,
        tree: &tree,
        base: &base,
        store,
    };
    let mut key = inputs.key(|_, _, _| {});
    let hit = if let (Some(store), Ok(key)) = (store, &key)
        && let Lookup::Report(bytes) = store.lookup(key)
    {
        fs::write(&evidence, bytes).map_err(io)?;
        report::read(&Format::DartAnalyzer, Some(0), &evidence) == Outcome::Pass
    } else {
        false
    };
    let outcome = if hit {
        Outcome::Pass
    } else {
        let cache = work::TempFolder::create("analyzer-cache")?;
        let output = booking::run(&root, jobs::ANALYZE, ["."], |lease| {
            let mut cmd = work::tool_command(&sdk.join("bin/dart"), &root);
            cmd.args(FLAGS)
                .arg(format!("--cache={}", git::shown(cache.path())));
            lease.output(cmd).map_err(io)
        })?;
        fs::write(&evidence, &output.stdout).map_err(io)?;
        let outcome = report::read(&Format::DartAnalyzer, output.status.code(), &evidence);
        ledger.note_outcome(jobs::ANALYZE, &outcome);
        let mut refusal = None;
        let mut seen = BTreeSet::new();
        let after = |file: &Path, repository: &Path, packages: &Packages| {
            if store.is_some() && refusal.is_none() {
                refusal = directives(file, &root, repository, packages, &mut seen).err();
            }
        };
        if hasher.hash()? != tree || key.is_ok() && inputs.key(after) != key {
            return Ok(Summary {
                passed: false,
                lines: vec![
                    "hard-eng: an analyzer input changed during the run".into(),
                    ledger.stopped_line(options),
                ],
            });
        }
        if let Some(reason) = refusal {
            key = Err(reason);
        }
        if outcome == Outcome::Pass
            && let (Some(store), Ok(key)) = (store, &key)
        {
            store.save_report(key, &output.stdout)?;
        }
        outcome
    };
    let passed = outcome == Outcome::Pass;
    let unused = match (&key, store) {
        (Err(why), Some(_)) => format!(", result store: not used ({why})"),
        _ => String::new(),
    };
    work::stat(match (store, hit) {
        (None, _) => "result store: off",
        (_, true) => "result store: hit",
        _ if unused.is_empty() && passed => "result store: miss, stored",
        _ => "result store: miss",
    });
    let job = Job {
        name: jobs::ANALYZE,
        inputs: key.unwrap_or_else(|_| work::identity(&root, jobs::ANALYZE, &[], &[])),
        evidence,
        outcome,
        skipped: false,
    };
    let stamp = Stamp {
        writer,
        dir: &dir,
        tree: &tree,
        base: &asked,
        changes: &changes,
    };
    let record = if hit {
        work::write_record_with(
            &stamp,
            &job,
            Evidence::StoreHit {
                path: git::shown(&job.evidence),
                key: job.inputs.clone(),
            },
        )?
    } else {
        work::write_record(&stamp, &job)?
    };
    ledger.ran(&job, record);
    let mut lines = work::describe(&job);
    lines.push(format!(
        "hard-eng check: {} (dart-analyze{unused}). Records: {}",
        if passed { "pass" } else { "fail" },
        git::shown(&dir)
    ));
    lines.extend(unjudged::lines(&changes, &BTreeSet::new(), &[], true));
    lines.push(ledger.finish(options, &tree).1);
    Ok(Summary { passed, lines })
}
