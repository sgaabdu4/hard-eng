use crate::git::{self, TreeHasher};
use crate::key::Disk;
use crate::record::{Evidence, Writer};
use crate::report::{self, Format, Outcome};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, Job, Stamp, Summary, io};
use crate::{booking, jobs, tools, unjudged};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

mod generated;
mod packages;
use packages::{Packages, Scope};

pub(crate) const REPORT: &str = "dart-analyze.report.json";
const CONFIG: &str = ".dart_tool/package_config.json";
const OPTIONS: &str = "analysis_options.yaml";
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

fn directives(
    entry: &Path,
    app: &Path,
    packages: &Packages,
    seen: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    let mut pending = vec![entry.to_owned()];
    while let Some(file) = pending.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        packages.nested(&file, app, &[CONFIG, "pubspec.yaml"])?;
        let unknown = || format!("cannot read Dart directives in {}", git::shown(&file));
        let source = fs::read_to_string(&file).map_err(|_| unknown())?;
        let place = packages.source(&file).unwrap_or_else(|| file.clone());
        let mut uris: Vec<String> = crate::graph::dart_uris(&source)
            .ok_or_else(unknown)?
            .into_iter()
            .map(str::to_owned)
            .collect();
        if packages.in_repository(&file) {
            for (_, rest) in source.lines().filter_map(|l| l.split_once("@docImport")) {
                let line = format!("import {rest}");
                let named = crate::graph::dart_uris(&line).filter(|uris| !uris.is_empty());
                uris.extend(named.ok_or_else(unknown)?.into_iter().map(str::to_owned));
            }
        }
        for uri in uris {
            if uri.starts_with("dart:") {
                continue;
            }
            let target = packages.resolve(&place, &uri);
            if let Some(target) = &target
                && seen.contains(target)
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
    fn key(&self, mut inspect: impl FnMut(&Path, &Packages)) -> Result<String, String> {
        let top = git::repository(self.root).map_err(|e| e.0)?;
        let prefix = self.root.strip_prefix(&top).map_err(|e| e.to_string())?;
        let packages = Packages::read(self.root, &top)?;
        let scope = Scope::read(self.root, &packages).map_err(|e| e.0)?;
        if packages
            .roots
            .iter()
            .any(|(dir, real)| [dir, real].iter().any(|p| p.starts_with(top.join(".git"))))
        {
            return Err("package root in Git metadata".into());
        }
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
        for (dir, real) in packages.roots.iter().filter(|(dir, real)| dir != real) {
            inputs.push(format!("{dir:?} is {real:?}"));
        }
        let outside: BTreeSet<&Path> = packages
            .outside()
            .map(PathBuf::as_path)
            .chain([self.sdk])
            .collect();
        for dir in std::iter::once(top.as_path()).chain(outside) {
            if self.records.starts_with(dir)
                || self.store.is_some_and(|s| s.stats(dir).starts_with(dir))
            {
                return Err("the store or records overlap analyzer inputs".into());
            }
            if dir != top {
                inputs.push(git::shown(dir));
            }
            let unread = |link: &Path| dir != self.sdk && packages.tool_link(link, self.root);
            let digest = Disk::directory(dir, self.store, &unread, |path, is_link| {
                if dir == top {
                    let mut found = |file: &Path| inspect(file, &packages);
                    scope.judge(&dir.join(path), is_link, &packages, &mut found)?;
                }
                Ok(())
            });
            inputs.push(digest.map_err(|e| e.0)?);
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
    let key = inputs.key(|file, packages| {
        is_covered &= !is_strict || directives(file, root, packages, &mut seen).is_ok();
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
            cmd.args(FLAGS)
                .arg(format!("--cache={}", git::shown(cache.path())));
            lease.output(cmd).map_err(io)
        })?;
        fs::write(&evidence, &output.stdout).map_err(io)?;
        let outcome = report::read(&Format::DartAnalyzer, output.status.code(), &evidence);
        ledger.note_outcome(jobs::ANALYZE, &outcome);
        let mut refusal = None;
        let mut seen = BTreeSet::new();
        let after = |file: &Path, packages: &Packages| {
            if store.is_some() && refusal.is_none() {
                refusal = directives(file, &root, packages, &mut seen).err();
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
    let mut lines = generated::lines(&root, &job)?;
    lines.push(format!(
        "hard-eng check: {} (dart-analyze{unused}). Records: {}",
        if passed { "pass" } else { "fail" },
        git::shown(&dir)
    ));
    lines.extend(unjudged::lines(&changes, &BTreeSet::new(), &[], true));
    lines.push(ledger.finish(options, &tree).1);
    Ok(Summary { passed, lines })
}
