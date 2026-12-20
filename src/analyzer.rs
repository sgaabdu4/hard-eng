use crate::git::{self, TreeHasher};
use crate::key::{Disk, Unnamed};
use crate::record::{Evidence, Writer};
use crate::report::{self, Format, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, Stamp, Summary, io};
use crate::{booking, jobs};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

pub(crate) const REPORT: &str = "dart-analyze.report.json";
const CONFIG: &str = ".dart_tool/package_config.json";
const FLAGS: [&str; 3] = ["analyze", "--format=json", "--fatal-infos"];

pub(crate) fn app(root: &Path) -> bool {
    git::is_project_file(root, "pubspec.yaml") && !root.join("package.json").exists()
}

fn packages(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let bytes = git::read_project_file(root, CONFIG).ok_or(CONFIG)?;
    let config: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if config["configVersion"] != 2 {
        return Err("unsupported package config".into());
    }
    let base = Url::from_file_path(root.join(CONFIG)).map_err(|_| CONFIG)?;
    let mut paths = BTreeSet::new();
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
        if let Some(value) = entry.get("packageUri") {
            let base = Url::from_directory_path(&dir).map_err(|_| CONFIG)?;
            let library = base
                .join(value.as_str().ok_or(CONFIG)?)
                .map_err(|e| e.to_string())?;
            if !library
                .to_file_path()
                .is_ok_and(|path| path.starts_with(&dir) && !path.starts_with(dir.join(".git")))
            {
                return Err(format!("package library outside {}", git::shown(&dir)));
            }
        }
        paths.insert(dir);
    }
    if !paths.contains(root) {
        return Err("package config omits the app".into());
    }
    Ok(paths)
}

fn options(root: &Path, path: &Path) -> Result<(), Unnamed> {
    if !path.ends_with("analysis_options.yaml") {
        return Ok(());
    }
    let error = || Unnamed(format!("unsupported settings in {}", git::shown(path)));
    let bytes = fs::read(root.join(path)).map_err(|_| error())?;
    let settings: serde_json::Value = yaml_serde::from_slice(&bytes).map_err(|_| error())?;
    if settings.get("include").is_some()
        || settings.get("plugins").is_some()
        || settings["analyzer"].get("plugins").is_some()
        || settings.get("<<").is_some()
    {
        return Err(error());
    }
    Ok(())
}

fn directives(file: &Path, roots: &BTreeSet<PathBuf>) -> Result<(), String> {
    let unknown = || format!("cannot read Dart directives in {}", git::shown(file));
    let source = fs::read_to_string(file).map_err(|_| unknown())?;
    let base = Url::from_file_path(file).map_err(|_| unknown())?;
    for uri in crate::graph::dart_uris(&source).ok_or_else(unknown)? {
        if uri.starts_with("dart:") || uri.starts_with("package:") {
            continue;
        }
        let target = base.join(uri).ok().and_then(|url| url.to_file_path().ok());
        if !target.is_some_and(|path| {
            !path
                .components()
                .any(|part| part == std::path::Component::ParentDir)
                && roots
                    .iter()
                    .any(|root| path.starts_with(root) && !path.starts_with(root.join(".git")))
        }) {
            return Err(format!(
                "{} uses {uri} outside analyzer inputs",
                git::shown(file)
            ));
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
    fn key(&self, mut inspect: impl FnMut(&Path, &BTreeSet<PathBuf>)) -> Result<String, String> {
        let top = git::repository(self.root).map_err(|e| e.0)?;
        let prefix = self.root.strip_prefix(&top).map_err(|e| e.to_string())?;
        let mut roots = packages(self.root)?;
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
            format!("{FLAGS:?}"),
        ];
        for name in work::KEPT_ENV {
            inputs.push(format!("{name} {:?}", std::env::var_os(name)));
        }
        roots.insert(top.clone());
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
                    options(dir, path)?;
                    if dir != self.sdk && path.extension().is_some_and(|ext| ext == "dart") {
                        inspect(&dir.join(path), &roots);
                    }
                    Ok(())
                })
                .map_err(|e| e.0)?,
            );
        }
        Ok(sha256_hex(format!("{inputs:?}").as_bytes()))
    }
}

pub(crate) fn run(
    options: &crate::check::Options,
    writer: &Writer,
    store: Option<&Store>,
) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    git::refuse_hidden(&root)?;
    let base = git::resolve(&root, &options.base)?;
    let changes = git::changes(&root, &base)?;
    if changes.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec!["hard-eng check: pass, no file changed".into()],
        });
    }
    let sdk = std::env::home_dir()
        .ok_or_else(|| CheckError("no home directory".into()))?
        .join("flutter/bin/cache/dart-sdk")
        .canonicalize()
        .map_err(|e| CheckError(format!("Dart SDK unavailable: {e}")))?;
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
    let mut key = inputs.key(|_, _| {});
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
            cmd.env("DART_SUPPRESS_ANALYTICS", "true")
                .args(FLAGS)
                .arg(format!("--cache={}", git::shown(cache.path())));
            lease.output(cmd).map_err(io)
        })?;
        fs::write(&evidence, &output.stdout).map_err(io)?;
        let outcome = report::read(&Format::DartAnalyzer, output.status.code(), &evidence);
        let mut refusal = None;
        let after = |file: &Path, roots: &BTreeSet<PathBuf>| {
            if store.is_some() && refusal.is_none() {
                refusal = directives(file, roots).err();
            }
        };
        if hasher.hash()? != tree || key.is_ok() && inputs.key(after) != key {
            return Err(CheckError(
                "an analyzer input changed during the run".into(),
            ));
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
    let reason = match (&key, store, hit) {
        (_, None, _) => "off".to_owned(),
        (Err(why), _, _) => format!("not used ({why})"),
        (_, _, true) => "hit".into(),
        _ if passed => "miss, stored".into(),
        _ => "miss".into(),
    };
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
        base: &base,
        changes: &changes,
    };
    if hit {
        work::write_record_with(
            &stamp,
            &job,
            Evidence::StoreHit {
                path: git::shown(&job.evidence),
                key: job.inputs.clone(),
            },
        )?;
    } else {
        work::write_record(&stamp, &job)?;
    }
    let mut lines = work::describe(&job);
    lines.push(format!(
        "hard-eng check: {} (dart-analyze, result store: {reason}). Records: {}",
        if passed { "pass" } else { "fail" },
        git::shown(&dir)
    ));
    Ok(Summary { passed, lines })
}
