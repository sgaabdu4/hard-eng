use crate::booking::{self, Booking};
use crate::by_tool::{self, ByTool};
use crate::conflict_markers;
use crate::covered;
use crate::dart_decimate;
use crate::dead_code::{self, Language};
use crate::design;
use crate::design_parts;
use crate::foreign;
use crate::git::{self, AddedLine, Change, TreeHasher};
use crate::graph::{self, Pick};
use crate::install::gitlab;
use crate::jobs;
use crate::key;
use crate::languages;
use crate::lint_wrong;
use crate::origin;
use crate::own_format::Split;
use crate::own_rules;
use crate::react_doctor;
use crate::record::Writer;
use crate::reformatted::{self, Reformatted};
use crate::report::{self, Format, JsonType, Location, Outcome};
use crate::signed;
use crate::store::{Lookup, Store};
use crate::supply::Answer;
use crate::switch_off;
use crate::test_retries;
use crate::tools;
use crate::tsc;
use crate::verify::owns;
use crate::whole::some;
use crate::work::{
    self, INSTALL_STEPS, Job, Stamp, TempFolder, describe, identity, io, os, unique, write_record,
};
pub use crate::work::{CheckError, Summary};
use crate::written::{self, Look};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

pub const LINT_SETTINGS: &str = include_str!("lint-settings.json");
const NO_KEY: &str = "no-key";
pub use crate::verify::Tools;

pub type Options = work::Options<Tools>;

type FirstReading = std::thread::JoinHandle<Result<key::Disk, key::Unnamed>>;

struct Context<'a> {
    /// The first reading of this checkout, which began before the first job.
    first: std::cell::Cell<Option<FirstReading>>,
    disk: std::cell::OnceCell<Result<key::Disk, key::Unnamed>>,
    judged: std::cell::OnceCell<Result<(), key::Unnamed>>,
    store: Option<&'a Store>,
    writer: Writer,
    root: PathBuf,
    asked_base: String,
    base: String,
    tree: String,
    dir: PathBuf,
    bun: &'a work::Tool,
    reformatted: Reformatted<'a>,
    changes: Vec<Change>,
    listed: BTreeSet<String>,
    base_files: Vec<String>,
    lintable: Vec<String>,
    format: Split,
    pick: Pick,
    head_packages: BTreeSet<String>,
    separate: BTreeSet<String>,
    is_emptied: bool,
    untyped: BTreeSet<String>,
    has_package: bool,
}

struct Exec {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

struct Said {
    first: Option<String>,
    full: String,
}

fn said(run: &Exec) -> Said {
    let full = format!("{}{}", git::escaped(&run.stdout), git::escaped(&run.stderr));
    let first = full
        .lines()
        .map(str::trim)
        .find(|line| line.contains("error TS"))
        .or_else(|| full.lines().map(str::trim).find(|line| !line.is_empty()))
        .map(str::to_owned);
    Said { first, full }
}

fn with_said(words: &str, said: &Said) -> String {
    match &said.first {
        Some(line) => format!("{words}: {line}"),
        None => words.to_owned(),
    }
}

/// What a run adds to the loaded project.
struct Asked<'a> {
    options: &'a Options,
    writer: Writer,
    store: Option<&'a Store>,
    tree: String,
    lintable: Vec<String>,
    format: Split,
}

fn context<'a>(loaded: work::Loaded, asked: Asked<'a>) -> Result<Context<'a>, CheckError> {
    let is_emptied = loaded.is_emptied();
    let dir = work::record_folder(&asked.options.records, &asked.tree)?;
    let bun = &asked.options.tools.bun;
    Ok(Context {
        reformatted: Reformatted::new(&loaded.root, &loaded.base, bun),
        first: std::cell::Cell::new(None),
        disk: std::cell::OnceCell::new(),
        judged: std::cell::OnceCell::new(),
        store: asked.store,
        writer: asked.writer,
        root: loaded.root,
        asked_base: loaded.asked_base,
        base: loaded.base,
        tree: asked.tree,
        dir,
        bun,
        changes: loaded.changes,
        listed: loaded.listed,
        base_files: loaded.base_files,
        lintable: asked.lintable,
        format: asked.format,
        pick: loaded.pick,
        head_packages: loaded.head_packages,
        separate: loaded.separate,
        is_emptied,
        untyped: loaded.untyped.into_iter().map(|one| one.package).collect(),
        has_package: loaded.has_package,
    })
}

/// The project as the type job of `check` alone reads it. `None`: the job does not apply.
fn alone(options: &Options) -> Result<Option<(TreeHasher, Context<'_>)>, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    if loaded.changes.is_empty() || !loaded.has_types() {
        return Ok(None);
    }
    let root = lacks_packages(&loaded)?.then(|| {
        format!(
            "no packages are installed in {}, so the types cannot be judged. Next step: {INSTALL_STEPS}.",
            git::shown(&loaded.root)
        )
    });
    work::refuse_uninstalled(&loaded, root)?;
    let hasher = TreeHasher::new(&loaded.root);
    let asked = Asked {
        options,
        writer: origin::current()?,
        store: None,
        tree: hasher.hash()?,
        lintable: Vec::new(),
        format: Split::default(),
    };
    Ok(Some((hasher, context(loaded, asked)?)))
}

/// The types job of `check` alone, with no stored answer. `None`: the job does not apply.
pub(crate) fn types_alone(options: &Options) -> Result<Option<Outcome>, CheckError> {
    let Some((hasher, context)) = alone(options)? else {
        return Ok(None);
    };
    let job = booking::run(
        &context.root,
        jobs::TYPES,
        context.pick.packages(),
        |lease| types_job(&context, (&mut BTreeSet::new(), &mut Vec::new()), lease),
    )?;
    if hasher.hash()? != context.tree {
        return Err(CheckError(
            "a file changed during the run, so the types are not judged. Next step: finish the edit, then run the command again.".into(),
        ));
    }
    Ok(Some(job.outcome))
}

/// A package as the type job sees it, with the source files that no compile of it reads.
pub(crate) struct Package {
    pub name: String,
    pub has_settings: bool,
    /// Its settings file names other settings files.
    pub is_referenced: bool,
    /// The settings files that compile something.
    pub settings: Vec<String>,
    pub sources: Vec<String>,
    pub left: Vec<String>,
}

/// Lists the files that a compile reads, with the compiler of the type job.
pub(crate) struct Compiler<'a> {
    context: &'a Context<'a>,
    lease: &'a Booking<'a>,
}

impl Compiler<'_> {
    pub(crate) fn root(&self) -> &std::path::Path {
        &self.context.root
    }

    /// The files of the project that a compile with these settings reads. `None`: the compiler cannot tell.
    pub(crate) fn reads(
        &self,
        settings: &std::path::Path,
        more: &[&str],
    ) -> Result<Option<BTreeSet<String>>, CheckError> {
        let mut args = os(TYPE_ARGS);
        args.push(self.context.root.join(settings).into_os_string());
        args.extend(
            tsc::JOB_FLAGS
                .into_iter()
                .chain(more.iter().copied())
                .map(OsString::from),
        );
        args.push(LIST_ONLY.into());
        let listing = exec(self.context, self.lease, &args)?;
        let output = git::strict_text(&listing.stdout, "the compiler's file list")?;
        let (files, rest) = tsc::split_listing(output);
        let heard = rest + git::strict_text(&listing.stderr, "the compiler's summary")?;
        let is_empty = heard.lines().any(|line| line.starts_with("error TS18003:"));
        if listing.code != Some(0) && !is_empty {
            return Ok(None);
        }
        let inside = |file: &str| {
            let path = std::path::Path::new(file).strip_prefix(&self.context.root);
            path.ok()
                .and_then(std::path::Path::to_str)
                .map(str::to_owned)
        };
        Ok(Some(files.lines().filter_map(inside).collect()))
    }
}

/// Runs `with` on each typed package of the project. `None`: no type job applies.
pub(crate) fn with_compiler<T>(
    options: &Options,
    with: impl FnOnce(&Compiler<'_>, &[Package]) -> Result<T, CheckError>,
) -> Result<Option<T>, CheckError> {
    let Some((_, context)) = alone(options)? else {
        return Ok(None);
    };
    let run = |lease: &mut Booking<'_>| {
        let compiler = Compiler {
            context: &context,
            lease,
        };
        let mut packages = Vec::new();
        for name in context.pick.packages() {
            if !context.untyped.contains(name) {
                packages.extend(package_of(&compiler, name)?);
            }
        }
        with(&compiler, &packages)
    };
    booking::run(&context.root, jobs::TYPES, context.pick.packages(), run).map(Some)
}

/// `None`: the settings of the package are refused, so the type job says what to do first.
fn package_of(compiler: &Compiler<'_>, name: &str) -> Result<Option<Package>, CheckError> {
    let context = compiler.context;
    let own = graph::join(name, "tsconfig.json");
    let has_settings = git::is_project_file(&context.root, &own);
    let mut settings = Vec::new();
    let mut is_referenced = false;
    let mut read = BTreeSet::new();
    if has_settings {
        let projects = package_projects(context, name, &mut Vec::new(), &mut Vec::new())?;
        if projects.refused {
            return Ok(None);
        }
        is_referenced =
            settings_of(context, &own).is_ok_and(|shown| !tsc::references(&shown).is_empty());
        for (file, _) in projects.found {
            let Some(files) = compiler.reads(file.as_ref(), &["--allowJs", "true"])? else {
                return Ok(None);
            };
            read.extend(files);
            settings.push(file);
        }
    }
    let sources = package_sources(context, name)?;
    let left = sources.iter().filter(|file| !read.contains(*file));
    Ok(Some(Package {
        name: name.to_owned(),
        has_settings,
        is_referenced,
        settings,
        left: left.cloned().collect(),
        sources,
    }))
}

fn package_sources(context: &Context<'_>, package: &str) -> Result<Vec<String>, CheckError> {
    Ok(git::tree_files(&context.root, package)?
        .into_iter()
        .filter(|file| {
            work::is_own_source(&context.root, file)
                && !crate::languages::is_of_deno(&context.root, file)
                && !covered::is_tool_config(package, file)
                && owns(&context.head_packages, package, file)
        })
        .collect())
}

/// A manifest names a package to install, and no folder of installed packages is there.
fn lacks_packages(loaded: &work::Loaded) -> Result<bool, CheckError> {
    const TABLES: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];
    if key::installed(&loaded.root, &git::repository(&loaded.root)?) {
        return Ok(false);
    }
    let names_one = |package: &String| {
        let manifest = loaded.text(&graph::join(package, "package.json"));
        let manifest: Option<serde_json::Value> =
            manifest.and_then(|text| serde_json::from_str(&text).ok());
        TABLES.iter().any(|table| {
            let held = manifest.as_ref().and_then(|manifest| manifest.get(table));
            held.and_then(serde_json::Value::as_object)
                .is_some_and(|entries| !entries.is_empty())
        })
    };
    let root = String::new();
    Ok(std::iter::once(&root)
        .chain(&loaded.head_packages)
        .any(names_one))
}

pub fn run(options: &Options) -> Result<Summary, CheckError> {
    run_as(options, origin::current()?, std::env::var_os("CI"))
}

pub fn run_as(
    options: &Options,
    writer: Writer,
    ci: Option<OsString>,
) -> Result<Summary, CheckError> {
    let mut ledger = work::RunLedger::default();
    run_checks(options, writer, ci, &mut ledger).or_else(|error| ledger.stopped(options, error))
}

pub(crate) fn run_checks(
    options: &Options,
    writer: Writer,
    ci: Option<OsString>,
    ledger: &mut work::RunLedger,
) -> Result<Summary, CheckError> {
    let in_ci = origin::in_ci(&writer, ci);
    let store = work::open_store(options.tools.store.as_deref(), in_ci)?;
    let mut summary = attempt(options, &(writer, in_ci), store.as_ref(), ledger, true)?;
    // A turn end asks for itself, because its stored answer does not know the words of a commit.
    if !options.tools.is_turn_end
        && let Some(line) = signed::line(&options.root, &options.base)?
    {
        summary.passed = false;
        const PASS: &str = "hard-eng check: pass";
        if let Some(line) = summary.lines.first_mut()
            && let Some(rest) = line.strip_prefix(PASS)
        {
            *line = format!("hard-eng check: ran{rest}");
        }
        summary.lines.insert(0, line);
    }
    Ok(summary)
}

/// `by` is the writer, and whether it runs in CI. `may_start_early` lets the jobs of a first run start before the installed files are read.
fn attempt(
    options: &Options,
    by: &(Writer, bool),
    store: Option<&Store>,
    ledger: &mut work::RunLedger,
    may_start_early: bool,
) -> Result<Summary, CheckError> {
    let (writer, in_ci) = by;
    let loaded = work::load(&options.root, &options.base)?;
    if loaded.is_unchanged() {
        return Ok(Summary {
            passed: true,
            lines: vec![
                "hard-eng check: pass, no file changed".into(),
                crate::owed::end_line(&[]),
            ],
        });
    }
    // The root is named with the listed folders; alone it stops nothing here, as before.
    let root = (!work::uninstalled(&loaded).is_empty()
        && !key::installed(&loaded.root, &git::repository(&loaded.root)?))
    .then(|| {
        format!(
            "no packages are installed in {}. Next step: {INSTALL_STEPS}.",
            git::shown(&loaded.root)
        )
    });
    work::refuse_uninstalled(&loaded, root)?;
    ledger.asks_old = crate::old::is_asked(&loaded);
    let lintable = work::lintable(&loaded.root, &loaded.changes);
    let format = Split::of(&loaded.root, &loaded.base, &lintable)?;
    let hasher = TreeHasher::new(&loaded.root);
    let tree = hasher
        .hash()
        .inspect_err(|_| ledger.plan_if_missing(&loaded))?;
    let (added, mut texts) = git::added_lines_keeping(
        &loaded.root,
        &loaded.base,
        &loaded.changes,
        |_| true,
        |path| own_rules::keeps(&loaded.root, path),
    )?;
    let added = std::sync::Arc::new(added);
    let scope = crate::verify::scope(&loaded)?;
    let mut expected = jobs::planned(
        !lintable.is_empty(),
        scope.runs(),
        covered::has_added_source(&loaded, &added)?,
        loaded.dart.has_source(&added),
        &loaded,
    );
    let has_own_rules = expected.iter().any(|item| item.job == jobs::OWN_RULES);
    // A newer list only counts old faults, so a turn end does not wait for it.
    if !options.tools.is_turn_end
        && !expected.iter().any(|item| item.job == jobs::PACKAGES)
        && crate::supply::is_due(&loaded.root, store)
    {
        expected.push(jobs::Expected {
            job: jobs::PACKAGES.to_owned(),
        });
    }
    let screens = design::config(&loaded.root, &loaded.base, &loaded.changes)?;
    expected.extend(design::expected(screens.as_ref()));
    ledger.plan(&loaded.asked_base, expected.clone());
    let mut refusal = crate::verify::test_settings(&loaded, &scope).err();
    let mut unjudged = loaded.unjudged();
    unjudged.extend(scope.unjudged(&loaded.changes));
    let has_types = loaded.has_types();
    let diff_identity = loaded.diff_identity.clone();
    let commits = loaded.passed.clone();
    let dart = loaded.dart.clone();
    let base_files = loaded.base_files.clone();
    let asked = Asked {
        options,
        writer: writer.clone(),
        store,
        tree,
        lintable,
        format,
    };
    let mut context = context(loaded, asked)?;

    let (top, start) = (context.root.clone(), context.tree.clone());
    let moved_since = |now: &str| git::first_change(&top, &start, now);
    let proof = tools::Proof::of(options.tools.is_turn_end);
    let others = languages::started(languages::Own {
        root: context.root.clone(),
        dir: context.dir.clone(),
        base: context.base.clone(),
        tree: context.tree.clone(),
        changes: context.changes.clone(),
        added: added.clone(),
        listed: context.listed.clone(),
        store: store.cloned(),
        proof,
    });

    let mut unkept = None;
    let mut lines = Vec::new();
    let mut passed = true;
    let mut ran = 0;
    let mut format_findings = false;
    let mut finished = Vec::new();
    // A stored result, the search for switch-offs and the own rules start no program that writes, so one tree after the last of them covers all.
    let mut is_tree_checked = true;
    let mut compiled = BTreeSet::new();
    let mut states = Vec::new();
    let changed = |name: &str, file: Option<String>, ledger: &work::RunLedger| Summary {
        passed: false,
        lines: vec![
            crate::written::stopped(name, file.as_deref()),
            "Next step: finish the edit, then run hard-eng check again.".to_owned(),
            ledger.stopped_line(options),
        ],
    };
    let mut other_input = None;
    let mut notes = Vec::new();
    let own_key = |context: &Context<'_>, name: &str| {
        let disk = store.and(context.disk().as_ref().ok())?;
        let (tree, base) = (&context.tree, &context.base);
        let diff = (diff_identity.as_str(), commits.as_slice());
        Some(diff_key(name, &context.root, tree, base, diff, disk))
    };
    // On a machine with no stored result no lookup is worth the wait for all installed files.
    let is_first = may_start_early && context.start();
    let own_rules_key = |context: &Context<'_>| {
        has_own_rules
            .then(|| own_key(context, jobs::OWN_RULES))
            .flatten()
    };
    let mut first_rules_key = None;
    if !is_first {
        first_rules_key = own_rules_key(&context);
        refusal = refusal.or_else(|| context.fault());
    }
    let mut secrets_key = (!is_first)
        .then(|| own_key(&context, jobs::SECRETS))
        .flatten();
    let supply = crate::supply::Started::new(crate::supply::Own {
        root: context.root.clone(),
        dir: context.dir.clone(),
        base: context.base.clone(),
        tree: context.tree.clone(),
        added: added.clone(),
        separate: context.separate.clone(),
        store: store.cloned(),
        key: secrets_key
            .as_deref()
            .map(|key| secrets_report(key, &commits)),
        changes: context.changes.clone(),
        passed: commits.clone(),
        expected: expected.clone(),
        named_root: options.root.clone(),
        is_turn_end: options.tools.is_turn_end,
    });
    let dead_key = |context: &Context<'_>, language: Language| {
        let key = own_key(context, language.job())?;
        match language {
            Language::Script | Language::React => Some(key),
            Language::Dart | Language::DartRules => dart_outside(context, &dart, &key),
        }
    };
    let is_due = |language: &Language| expected.iter().any(|item| item.job == language.job());
    let mut dead_keys: Vec<(Language, Option<String>)> = [
        Language::Script,
        Language::React,
        Language::Dart,
        Language::DartRules,
    ]
    .into_iter()
    .filter(is_due)
    .map(|language| (language, None))
    .collect();
    if !is_first {
        for (language, key) in &mut dead_keys {
            *key = dead_key(&context, *language);
        }
    }
    let mut bases: Vec<(Language, dead_code::Judged)> = Vec::new();
    let mut besides = |(language, key): &(Language, Option<String>)| {
        let disk = (!is_first).then(|| context.disk().as_ref().ok()).flatten();
        let (packages, digest): (_, Option<Box<dyn Fn() -> String + Send>>) = match language {
            Language::Script | Language::React => {
                let digest = disk.map(|disk| Box::new(disk.installed(&context.head_packages)) as _);
                (&context.head_packages, digest)
            }
            Language::Dart | Language::DartRules => {
                let outside = disk.and_then(|_| dart_outside(&context, &dart, ""));
                let digest = outside.map(|one| Box::new(move || one.clone()) as _);
                (&dart.packages, digest)
            }
        };
        let installed = digest.map(|digest| {
            let judged = dead_code::Judged::default();
            bases.push((*language, Arc::clone(&judged)));
            dead_code::Installed { digest, judged }
        });
        dead_code::beside(dead_code::Run {
            language: *language,
            root: context.root.clone(),
            dir: context.dir.clone(),
            base: context.base.clone(),
            tree: context.tree.clone(),
            changes: context.changes.clone(),
            packages: packages.clone(),
            separate: context.separate.clone(),
            lints: dart.lints.clone(),
            sdk: (*language == Language::DartRules)
                .then(|| crate::analyzer::dart_sdk(&context.root, context.store).ok())
                .flatten()
                .map(|sdk| sdk.folder().to_owned()),
            listed: context.listed.clone(),
            base_files: base_files.clone(),
            store: store.cloned(),
            proof,
            key: key.clone(),
            installed,
            is_stored_only: options.tools.is_turn_end && *language != Language::Script,
        })
    };
    let beside: Vec<_> = dead_keys.iter().map(&mut besides).collect();
    for name in [
        jobs::FORMAT,
        jobs::LINT,
        jobs::SWITCH_OFFS,
        jobs::OWN_RULES,
        jobs::TYPES,
    ] {
        if name == jobs::OWN_RULES && !has_own_rules || name == jobs::TYPES && !has_types {
            continue;
        }
        let saved = if is_first {
            None
        } else {
            context.nameable(name, &mut refusal)
        };
        let restored = match (store, &saved, &first_rules_key) {
            (Some(store), Some(entry), _) => entry.restore(store, name)?,
            (Some(store), None, Some(key)) if name == jobs::OWN_RULES => {
                let found = match store.lookup(key) {
                    Lookup::Report(report) => own_rules::restored(&context.dir, &report, key)?,
                    _ => None,
                };
                found.map(|(job, said)| {
                    notes.extend(said);
                    job
                })
            }
            _ => None,
        };
        let hit = restored.is_some();
        let mut job = match restored {
            Some(job) => job,
            None if name == jobs::SWITCH_OFFS => switch_off_job(&context, &added)?,
            None if name == jobs::OWN_RULES => {
                let (job, said) = own_rules::job(own_rules::Run {
                    texts: std::mem::take(&mut texts),
                    root: &context.root,
                    dir: &context.dir,
                    base: &context.base,
                    tree: &context.tree,
                    changes: &context.changes,
                    listed: &context.listed,
                    base_files: &context.base_files,
                    added: &added,
                    reformatted: &context.reformatted,
                })?;
                notes.extend(said);
                job
            }
            None if name != jobs::TYPES && context.lintable.is_empty() => {
                skipped(&context, name, "no changed JavaScript or TypeScript file")?
            }
            None => booking::run(
                &context.root,
                name,
                if name == jobs::TYPES {
                    context.pick.packages()
                } else {
                    BTreeSet::new()
                },
                |lease| match name {
                    jobs::FORMAT => format_job(&context, lease),
                    jobs::LINT => lint_job(&context, lease),
                    _ => types_job(&context, (&mut compiled, &mut states), lease),
                },
            )
            .inspect_err(|_| {
                if is_first {
                    context.name(&mut finished, &mut refusal);
                }
                if refusal.is_none() {
                    context.save_finished(&finished);
                }
            })?,
        };
        ledger.note_failure(&job);
        is_tree_checked = !hit && !matches!(name, jobs::SWITCH_OFFS | jobs::OWN_RULES);
        if is_tree_checked && let Some(file) = moved_since(&hasher.hash()?) {
            let mut stopped = changed(job.name, Some(file), ledger);
            stopped.lines.splice(0..0, lines);
            return Ok(stopped);
        }
        if let Some(entry) = &saved {
            job.inputs.clone_from(&entry.named.key);
        }
        if name == jobs::LINT {
            notes.extend(format_only_note(&job.evidence));
        }
        if name == jobs::SWITCH_OFFS {
            notes.extend(let_go_note(&job.evidence));
        }
        ran += 1;
        if !job.skipped && job.outcome != Outcome::Pass {
            passed = false;
            format_findings |=
                job.name == jobs::FORMAT && matches!(job.outcome, Outcome::Findings { .. });
            lines.extend(describe(&job));
        }
        finished.push((job, hit, saved));
    }
    let missing = dart
        .needs_sdk_for_check()
        .then(|| crate::analyzer::dart_sdk(&context.root, context.store).err())
        .flatten();
    if let Some(why) = missing {
        passed = false;
        lines.extend(no_sdk(
            &why,
            &expected,
            jobs::CHECK_HOST,
            (options, &context.asked_base),
            ledger,
        ));
    } else {
        for (job, is_hit, said) in dart_checks(&context, &dart, &mut notes)? {
            let Some(said) = said else {
                let file = moved_since(&hasher.hash()?);
                let mut stopped = changed(job.name, file, ledger);
                stopped.lines.splice(0..0, lines);
                return Ok(stopped);
            };
            ledger.note_failure(&job);
            is_tree_checked &= is_hit;
            ran += 1;
            passed &= job.outcome == Outcome::Pass;
            format_findings |=
                job.name == jobs::DART_FORMAT && matches!(job.outcome, Outcome::Findings { .. });
            lines.extend(said);
            finished.push((job, is_hit, None));
        }
    }
    if let Some(config) = &screens {
        let (job, said) = design::job(&design::Run {
            root: &context.root,
            dir: &context.dir,
            base: &context.base,
            tree: Some(&context.tree),
            changes: &context.changes,
            config,
            in_ci: *in_ci,
        })?;
        notes.extend(said);
        is_tree_checked = false;
        ledger.note_failure(&job);
        ran += 1;
        passed &= job.outcome == Outcome::Pass;
        lines.extend(describe(&job));
        finished.push((job, false, None));
    }
    // On the first run the key of the secrets waits for the reading that runs beside the jobs.
    let keep = |supply: &crate::supply::Started, report: &[u8]| {
        // With no other job left, the end of this run reads the files anyway and stores the report.
        if !supply.has_packages() && others.is_over() && beside.iter().all(work::Joined::is_over) {
            return;
        }
        let key = if is_first && context.fault().is_none() {
            own_key(&context, jobs::SECRETS)
        } else {
            secrets_key.clone()
        };
        let is_same = |key: &str| {
            refusal.is_none() && hasher.hash().is_ok_and(|now| now == context.tree) && {
                let own = std::slice::from_ref(&context.dir);
                key::Disk::read(&context.root, context.has_package, context.store, own).is_ok_and(
                    |disk| {
                        let (tree, base) = (&context.tree, &context.base);
                        let diff = (diff_identity.as_str(), commits.as_slice());
                        key == diff_key(jobs::SECRETS, &context.root, tree, base, diff, &disk)
                    },
                )
            }
        };
        if let (Some(store), Some(key)) = (store, key)
            && is_same(&key)
        {
            let _ = store.save_report(&secrets_report(&key, &commits), report);
        }
    };
    let answers = supply.ended(&context.reformatted, &keep);
    let others = others.ended("the jobs for other languages");
    if is_first {
        // A file moved while the jobs ran, so nobody knows which bytes they saw.
        if answers.is_ok() && context.disk().as_ref().is_err_and(key::Unnamed::is_moved) {
            ledger.begin_again();
            return attempt(options, by, store, ledger, false);
        }
        context.name(&mut finished, &mut refusal);
        first_rules_key = own_rules_key(&context);
        secrets_key = own_key(&context, jobs::SECRETS);
        for (language, key) in &mut dead_keys {
            *key = dead_key(&context, *language);
        }
    }
    if (answers.is_err() || others.is_err()) && refusal.is_none() {
        context.save_finished(&finished);
    }
    let dead_code: Result<Vec<Option<Answer>>, CheckError> = beside
        .into_iter()
        .map(|job| job.ended("the job for dead code"))
        .collect();
    if dead_code.is_err() && refusal.is_none() {
        context.save_finished(&finished);
    }
    let (mut others, kept) = others?;
    languages::without_format_only(&mut others, &context.reformatted)?;
    let dead_code = dead_code?.into_iter().flatten();
    for answer in answers?.into_iter().chain(others).chain(dead_code) {
        is_tree_checked = false;
        match answer {
            Answer::Done { job, hit, note } => {
                ledger.note_failure(&job);
                passed &= job.outcome == Outcome::Pass;
                format_findings |= languages::is_format(&job);
                ran += 1;
                lines.extend(describe(&job));
                notes.extend(note);
                finished.push((job, hit, None));
            }
            Answer::Owed {
                name,
                why,
                said,
                command,
            } => {
                passed = false;
                lines.push(format!("{name}: not run, {said}. Next step: run {command}"));
                ledger.owes(name, why, command);
            }
        }
    }
    let has_entry = finished
        .iter()
        .any(|(_, hit, entry)| !hit && entry.is_some());
    let types = finished.iter().find(|(job, ..)| job.name == jobs::TYPES);
    let read = match types {
        Some((_, false, _)) => context.read_by(&compiled),
        // A stored result and a change with no types read no file now.
        _ => Some(BTreeSet::new()),
    };
    // Both read the state after the last job, so neither waits for the other.
    let judged = bases.iter().any(|(_, base)| base.get().is_some());
    let packages = judged.then(|| context.head_packages.clone());
    // Whether the files that the key of a judged base was made of stand as they were, for each kind of base.
    let mut stands = None;
    let compare = |before: &key::Disk, after: &key::Disk| {
        stands = packages
            .as_ref()
            .map(|packages| standing(before, after, packages));
    };
    let (tree, look) = std::thread::scope(|scope| {
        let is_due = !is_tree_checked && !finished.is_empty();
        let tree = is_due.then(|| scope.spawn(|| hasher.hash()));
        let look = has_entry.then(|| context.look_again(read.as_ref(), compare));
        (tree.map(git::joined), look)
    });
    if let Some((job, ..)) = finished.last()
        && let Some(tree) = tree
        && let Some(file) = moved_since(&tree?)
    {
        let mut stopped = changed(job.name, Some(file), ledger);
        stopped.lines.splice(0..0, lines);
        return Ok(stopped);
    }
    if let Some(look) = look {
        match look? {
            // No job counts beside a refusal, so another run would only say less.
            Look::Back(_) if refusal.is_some() => {}
            Look::Back(_) if may_start_early => {
                ledger.begin_again();
                return attempt(options, by, store, ledger, false);
            }
            Look::Back(file) => {
                let last = finished.last().map_or(jobs::FORMAT, |(job, ..)| job.name);
                return Ok(changed(last, Some(file), ledger));
            }
            Look::Beside(why) => unkept = Some(why),
            Look::Same => {}
            Look::Changed(file) => other_input = file,
        }
    }
    // A result that is not stored is still a result for the files at the start of the run.
    let keeping = store.filter(|_| unkept.is_none());
    for (job, _, entry) in &finished {
        if entry.is_some()
            && context
                .reusable(job.name)
                .is_none_or(|new| !new.is_ok_and(|new| new.named.key == job.inputs))
        {
            return Ok(changed(job.name, other_input, ledger));
        }
    }
    let rules_key =
        first_rules_key.filter(|key| own_key(&context, jobs::OWN_RULES).as_ref() == Some(key));
    let secrets_key =
        secrets_key.filter(|key| own_key(&context, jobs::SECRETS).as_ref() == Some(key));
    let dead_keys: Vec<(Language, Option<String>)> = dead_keys
        .into_iter()
        .map(|(language, key)| {
            (
                language,
                key.filter(|key| dead_key(&context, language).as_ref() == Some(key)),
            )
        })
        .collect();
    let dead_languages = dead_keys.iter().filter(|(_, key)| key.is_none());
    let unkeyed = (rules_key.is_none().then_some(jobs::OWN_RULES).into_iter())
        .chain(secrets_key.is_none().then_some(jobs::SECRETS))
        .chain(dead_languages.map(|(language, _)| language.job()));
    for name in unkeyed {
        if finished
            .iter()
            .any(|(job, hit, _)| *hit && job.name == name)
        {
            return Ok(changed(name, other_input, ledger));
        }
    }
    let refusal = context.disk().as_ref().err().or(refusal.as_ref());
    let mut reason = store.and(refusal).map(key::Unnamed::store_note);
    if store.is_some()
        && let Some(why) = &unkept
    {
        reason.get_or_insert(format!("result store: not stored ({why})"));
    }
    if let (Some(store), None) = (keeping, refusal) {
        for (key, report) in &kept {
            let _ = store.save_report(key, report);
        }
        for state in &states {
            state.keep(store);
        }
    }
    if let (Some(store), None, Some((script, dart))) = (store, refusal, stands) {
        for (language, base) in &bases {
            let is_same = match language {
                Language::Script | Language::React => script,
                Language::Dart | Language::DartRules => dart,
            };
            let Some(base) = base.get().filter(|_| is_same) else {
                continue;
            };
            let listed = &context.listed;
            let outside = dead_code::outside(*language, &context.root, listed, &context.changes);
            if outside.is_ok_and(|outside| outside == base.outside) {
                let _ = store.save_report(&base.key, &base.report);
            }
        }
    }
    let branch = ledger.branch.clone();
    for (mut job, hit, entry) in finished {
        if !KEYED.contains(&job.name)
            && let Ok(disk) = context.disk()
        {
            job.inputs = diff_key(
                job.name,
                &context.root,
                &context.tree,
                &context.base,
                (&diff_identity, &commits),
                disk,
            );
            if jobs::needs_sdk(job.name) {
                job.inputs = dart_key(&job.inputs, &context.root, &dart, context.store)?;
            }
            if job.name == jobs::PACKAGES {
                job.inputs = crate::supply::packages_key(&job.inputs);
            }
        }
        if !hit {
            if let (Some(entry), None, None) = (&entry, refusal, &unkept) {
                context.save(&job, &entry.format, &compiled);
            }
            let stored_secrets = secrets_key
                .as_deref()
                .map(|key| secrets_report(key, &commits));
            let own = match job.name {
                jobs::OWN_RULES => &rules_key,
                jobs::SECRETS => &stored_secrets,
                name => dead_keys
                    .iter()
                    .find(|(language, _)| language.job() == name)
                    .map_or(&None, |(_, key)| key),
            };
            if let (Some(store), Some(key), None) = (keeping, own, refusal)
                && !matches!(job.outcome, Outcome::Invalid(_))
                && let Ok(report) = fs::read(&job.evidence)
            {
                let _ = store.save_report(key, &report);
            }
        }
        let record = write_record(
            &context.stamp(refusal.is_none(), branch.as_ref()),
            &job,
            hit,
        )?;
        ledger.ran(&job, record);
        if let (Some(store), Some(entry)) = (store, entry)
            && let Some(change) = entry.named.change(hit, store, &context.root, job.name)
        {
            reason.get_or_insert(change);
        }
    }
    notes.extend(context.format.notes());
    notes.extend(crate::old_format::note(&context.dir.join(FORMAT_REPORT)));
    notes.extend(crate::old_lint::note(&context.dir.join(LINT_REPORT)));
    notes.extend(crate::old_types::note(&context.dir.join(TYPE_REPORT)));
    let (label, end) = match refusal {
        Some(cause) => ledger.refused(cause),
        None => ledger.finish(options, &context.tree),
    };
    if passed {
        lines = vec![format!(
            "hard-eng check: {label} ({ran} jobs, {} changed files, {} packages). Records: {}",
            context.changes.len(),
            context.pick.packages().len(),
            crate::git::shown(&context.dir)
        )];
        lines.extend(notes);
        lines.extend(unjudged);
        if let Some(cause) = refusal {
            lines.insert(0, cause.unsettled("check"));
            passed = false;
        }
        // The end of a turn judges only what it ran, because the tests run later.
        passed &= label != work::FAILED || options.tools.is_turn_end;
    } else {
        lines.extend(notes);
        lines.extend(unjudged);
        // The hook starts the check again by itself.
        let retry = if refusal.is_none() && !options.tools.is_turn_end {
            ", then run hard-eng check again"
        } else {
            ""
        };
        let hint = if format_findings {
            let root = crate::git::root_flag(&options.root);
            format!(
                " The format findings are fixed by: hard-eng format --base {}{root}.",
                crate::git::shell_word(Path::new(&options.base))
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "Next step: fix the findings above{retry}. Evidence is in {}.{hint}",
            crate::git::shown(&context.dir)
        ));
    }
    work::store_reason(&context.dir, reason.as_deref())?;
    if let Some(note) = reason {
        if refusal.is_some() {
            lines.push(note);
        } else {
            work::stat(&note);
        }
    }
    lines.push(end);
    Ok(Summary { passed, lines })
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TypeReport {
    files: BTreeSet<String>,
    report: String,
}

struct Reusable {
    named: key::Named,
    evidence: PathBuf,
    format: Format,
}

impl Reusable {
    fn restore(&self, store: &Store, name: &'static str) -> Result<Option<Job>, CheckError> {
        let Lookup::Report(bytes) = store.lookup(&self.named.key) else {
            return Ok(None);
        };
        let bytes = if name == jobs::TYPES {
            let Ok(report) = serde_json::from_slice::<TypeReport>(&bytes) else {
                return Ok(None);
            };
            if report.files.is_empty() {
                return Ok(None);
            }
            report.report.into_bytes()
        } else {
            bytes
        };
        if name == jobs::LINT {
            fs::write(self.evidence.with_file_name(LINT_FILE), LINT_SETTINGS).map_err(io)?;
        }
        fs::write(&self.evidence, bytes).map_err(io)?;
        let outcome = report::read(&self.format, Some(0), &self.evidence);
        Ok((!matches!(outcome, Outcome::Invalid(_))).then(|| Job {
            name,
            outcome,
            skipped: false,
            evidence: self.evidence.clone(),
            inputs: self.named.key.clone(),
        }))
    }
}

struct Recipe {
    file: &'static str,
    format: Format,
    flags: Vec<&'static str>,
    rules: String,
}

impl Context<'_> {
    /// Findings of these jobs depend on the keyed inputs alone, as a pass does. A report that does not
    /// say again what the job found, such as the text of a refusal, is not kept.
    fn save(&self, job: &Job, format: &Format, compiled: &BTreeSet<String>) {
        let root = self.root.as_os_str().as_encoded_bytes();
        if let Some(store) = self.store
            && !job.skipped
            && !matches!(job.outcome, Outcome::Invalid(_))
            && report::read(format, Some(0), &job.evidence) == job.outcome
            && !misses_a_file(&job.outcome)
            && let Some(bytes) = self.saved_report(job, compiled)
            && !bytes.windows(root.len()).any(|part| part == root)
        {
            let _ = store.save_report(&job.inputs, &bytes);
        }
    }

    /// Keeps the passed jobs of a run that is stopped. Starts no program, because the stop ends each one.
    fn save_finished(&mut self, finished: &[(Job, bool, Option<Reusable>)]) {
        self.disk.take();
        self.judged.take();
        for (job, hit, entry) in finished {
            if !hit
                && entry.is_some()
                && let Some(Ok(new)) = self.reusable(job.name)
                && new.named.key == job.inputs
            {
                self.save(job, &new.format, &BTreeSet::new());
            }
        }
    }

    /// The files that the type job read, from the top of the repository, or none when it named none.
    fn read_by(&self, compiled: &BTreeSet<String>) -> Option<BTreeSet<String>> {
        let mut files = BTreeSet::new();
        let top = git::repository(&self.root).ok()?;
        for file in compiled {
            if file.starts_with(LIBRARIES) {
                files.insert(file.clone());
                continue;
            }
            files.insert(key::input(&top, Path::new(file))?);
        }
        (!files.is_empty()).then_some(files)
    }

    fn saved_report(&self, job: &Job, compiled: &BTreeSet<String>) -> Option<Vec<u8>> {
        if job.name != jobs::TYPES {
            return fs::read(&job.evidence).ok();
        }
        let files = self.read_by(compiled)?;
        serde_json::to_vec(&TypeReport {
            files,
            report: fs::read_to_string(&job.evidence).ok()?,
        })
        .ok()
    }

    /// True when the first reading of this checkout now runs beside the jobs.
    fn start(&self) -> bool {
        let own = std::slice::from_ref(&self.dir);
        let first = self
            .store
            .and_then(|store| key::Disk::start(&self.root, self.has_package, store, own));
        let is_first = first.is_some();
        self.first.set(first);
        is_first
    }

    fn fault(&self) -> Option<key::Unnamed> {
        let disk = self.disk().as_ref().ok()?;
        self.judged(disk).clone().err()
    }

    /// Gives the finished jobs their keys, by the first reading.
    fn name(
        &self,
        finished: &mut [(Job, bool, Option<Reusable>)],
        refusal: &mut Option<key::Unnamed>,
    ) {
        if refusal.is_none() {
            *refusal = self.fault();
        }
        for (job, _, saved) in finished {
            *saved = self.nameable(job.name, refusal);
            if let Some(entry) = saved {
                job.inputs.clone_from(&entry.named.key);
            }
        }
    }

    /// The key of a job whose result can be reused, or the first reason against it.
    fn nameable(&self, name: &str, refusal: &mut Option<key::Unnamed>) -> Option<Reusable> {
        match self.reusable(name).transpose() {
            Ok(saved) => saved,
            Err(cause) => {
                refusal.get_or_insert(cause);
                None
            }
        }
    }

    fn disk(&self) -> &Result<key::Disk, key::Unnamed> {
        self.disk.get_or_init(|| {
            if let Some(first) = self.first.take() {
                let lost =
                    |_| Err(key::Repair::Retry.refuse("the first reading of the files failed"));
                return first.join().unwrap_or_else(lost);
            }
            key::Disk::read(
                &self.root,
                self.has_package,
                self.store,
                std::slice::from_ref(&self.dir),
            )
        })
    }

    /// Reads the files again. When only files moved that no job reads, the first reading stays.
    fn look_again(
        &mut self,
        read: Option<&BTreeSet<String>>,
        compare: impl FnOnce(&key::Disk, &key::Disk),
    ) -> Result<Look, CheckError> {
        let Some(Ok(before)) = self.disk.take() else {
            return Ok(Look::Changed(None));
        };
        let look = match self.disk() {
            Ok(after) => {
                let look = written::look(&git::repository(&self.root)?, &before, after, read);
                if matches!(look, Look::Same | Look::Beside(_)) {
                    compare(&before, after);
                }
                look
            }
            Err(_) => Look::Changed(None),
        };
        if matches!(look, Look::Beside(_)) {
            self.disk = std::cell::OnceCell::from(Ok(before));
        }
        Ok(look)
    }

    fn judged(&self, disk: &key::Disk) -> &Result<(), key::Unnamed> {
        self.judged
            .get_or_init(|| key::judge(&self.root, &self.separate, &self.pick, disk))
    }

    fn reusable(&self, name: &str) -> Option<Result<Reusable, key::Unnamed>> {
        let files = files_of(name, &self.lintable, &self.format)?;
        let recipe = recipe(
            name,
            files.len(),
            &self.pick,
            self.dir.starts_with(&self.root),
        )?;
        let hash = match self.bun.content_hash() {
            Ok(hash) => hash,
            Err(error) => return Some(Err(key::Repair::Tool.refuse(error.0))),
        };
        let disk = match self.disk() {
            Ok(disk) => disk,
            Err(error) => return Some(Err(error.clone())),
        };
        let inputs = key::Check {
            root: &self.root,
            tree: &self.tree,
            base: &self.base,
            bun: &hash,
            disk,
            judged: self.judged(disk),
            files,
        };
        Some(
            key::check(&inputs, name, &recipe.flags, &recipe.rules).map(|named| Reusable {
                named,
                evidence: self.dir.join(recipe.file),
                format: recipe.format,
            }),
        )
    }

    fn stamp<'a>(&'a self, counts: bool, branch: Option<&'a work::Branch>) -> Stamp<'a> {
        Stamp {
            counts,
            branch,
            writer: &self.writer,
            dir: &self.dir,
            tree: &self.tree,
            base: &self.asked_base,
            changes: &self.changes,
        }
    }
}

/// The key does not name a file outside the project, so a report that misses one can go out of date.
fn misses_a_file(outcome: &Outcome) -> bool {
    const CODES: [&str; 11] = [
        "TS2307", "TS2664", "TS2688", "TS2732", "TS2792", "TS2834", "TS2835", "TS2882", "TS5083",
        "TS6053", "TS7016",
    ];
    const WORDS: [&str; 5] = [
        "find module",
        "find file",
        "find a declaration file",
        "find type definition file",
        "not found",
    ];
    let Outcome::Findings { locations, count } = outcome else {
        return false;
    };
    let missing = |place: &Location| {
        let rule = place.rule.as_deref().unwrap_or_default();
        let is_code = CODES.contains(&rule);
        let said = place.message.as_deref().unwrap_or_default();
        is_code || rule.starts_with("TS") && WORDS.iter().any(|words| said.contains(words))
    };
    locations.len() != *count || locations.iter().any(missing)
}

fn exec(context: &Context<'_>, lease: &Booking<'_>, args: &[OsString]) -> Result<Exec, CheckError> {
    let mut command = work::tool_command(&context.bun.path()?, &context.root);
    let (head, files) = args.split_at(
        args.iter()
            .position(|arg| arg == "--")
            .unwrap_or(args.len()),
    );
    command
        .args(head)
        .arg(format!("--threads={}", lease.workers))
        .args(files);
    let output = lease.output(command).map_err(work::bun_error)?;
    if !output.stderr.is_empty() {
        let name = format!("bun-{}.stderr.txt", unique());
        fs::write(context.dir.join(name), &output.stderr).map_err(io)?;
    }
    Ok(Exec {
        code: output.status.code(),
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn skipped(context: &Context<'_>, name: &'static str, why: &str) -> Result<Job, CheckError> {
    let evidence = context.dir.join(format!("{name}.txt"));
    fs::write(&evidence, format!("{why}\n")).map_err(io)?;
    Ok(Job {
        name,
        outcome: Outcome::Pass,
        skipped: true,
        evidence,
        inputs: NO_KEY.to_owned(),
    })
}

const CONFIG: &str = "--config=/dev/null";
const FORMAT_REPORT: &str = "js-format.txt";
const FORMAT_MODE: &str = "--check";
const FORMAT_ARGS: &[&str] = &[
    CONFIG,
    "fmt",
    "--no-script",
    "--no-config",
    "--no-editorconfig",
    "--ignore-path",
    "/dev/null",
    "--print-width",
    "100",
    "--end-of-line",
    "lf",
];
const LINT_FILE: &str = "js-lint.settings.json";
const LINT_REPORT: &str = "js-lint.evidence.json";
const LINT_OUTPUT: &[&str] = &["--format", "json"];
pub const LINT_ARGS: &[&str] = &[
    CONFIG,
    "lint",
    "--no-script",
    "--no-config-lookup",
    "--no-inline-config",
    "--no-ignore",
    "-c",
];

pub(crate) fn format_args(mode: &str, files: &[String]) -> Vec<OsString> {
    let mut args = os(FORMAT_ARGS);
    args.push(mode.into());
    args.extend(work::path_args(files));
    args
}

/// Without an SDK the jobs of the Dart tools are owed, and the others still run.
pub(crate) fn no_sdk(
    why: &CheckError,
    expected: &[jobs::Expected],
    host: &str,
    (options, base): (&Options, &str),
    ledger: &mut work::RunLedger,
) -> Vec<String> {
    let mut names = Vec::new();
    for name in jobs::DART {
        let is_due = expected.iter().any(|item| item.job == name);
        if !is_due || jobs::host_job(name) != Some(host) {
            continue;
        }
        names.push(name);
        if let Some(command) = work::RunLedger::command(options, name, base) {
            ledger.owes(name, crate::owed::Why::NoTool, command);
        }
    }
    let is_due = !names.is_empty();
    is_due
        .then(|| format!("{}: not run, {why}", names.join(", ")))
        .into_iter()
        .collect()
}

/// For the script bases and then the Dart ones: whether the later reading holds what their keys took from the first.
fn standing(before: &key::Disk, after: &key::Disk, packages: &BTreeSet<String>) -> (bool, bool) {
    if before.digest() == after.digest() {
        return (true, true);
    }
    let script = before.installed(packages)() == after.installed(packages)();
    let dart = before
        .differences(after)
        .iter()
        .all(|(path, _)| !path.ends_with(".dart") && !path.ends_with(dart_decimate::PACKAGE_LIST));
    (script, dart)
}

/// A key that also covers the Dart packages and the SDK outside the project, or none when they cannot be named.
fn dart_outside(
    context: &Context<'_>,
    dart: &crate::dart_jobs::Scope,
    key: &str,
) -> Option<String> {
    let store = context.store?;
    let sdk = crate::analyzer::dart_sdk(&context.root, Some(store)).ok()?;
    let mut parts = vec![key.to_owned()];
    for folder in &dart.packages {
        let package = context.root.join(folder);
        parts.extend(
            crate::analyzer::outside(&package, &sdk, Some(store), &context.dir, false).ok()?,
        );
    }
    Some(tools::sha256_hex(format!("{parts:?}").as_bytes()))
}

/// A job of the Dart tools, whether it is answered from the store, and its lines, or none when a file changed while it ran.
type DartJob = (Job, bool, Option<Vec<String>>);

fn dart_checks(
    context: &Context<'_>,
    dart: &crate::dart_jobs::Scope,
    notes: &mut Vec<String>,
) -> Result<Vec<DartJob>, CheckError> {
    let mut done = Vec::new();
    if !dart.needs_sdk_for_check() {
        return Ok(done);
    }
    notes.extend(crate::analyzer::lost_lints(
        &context.root,
        &context.base,
        &context.changes,
    )?);
    let sdk = crate::analyzer::dart_sdk(&context.root, context.store)?;
    dart.outside(&context.root, context.store);
    if let Some(why) = dart.stale(&context.root, &sdk, context.store)? {
        let names = [
            (!dart.format.is_empty()).then_some(jobs::DART_FORMAT),
            (!dart.roots.is_empty()).then_some(jobs::ANALYZE),
        ];
        for name in names.into_iter().flatten() {
            let evidence = context.dir.join(format!("{name}.txt"));
            fs::write(&evidence, format!("{why}\n")).map_err(io)?;
            let job = Job {
                name,
                outcome: Outcome::Invalid(why.clone()),
                skipped: false,
                evidence,
                inputs: String::new(),
            };
            let lines = describe(&job);
            done.push((job, false, Some(lines)));
        }
        return Ok(done);
    }
    let (root, dir) = (&context.root, &context.dir);
    let (format, analyzed) = std::thread::scope(|scope| {
        let format = (!dart.format.is_empty())
            .then(|| scope.spawn(|| dart_format_job(root, dir, &sdk, &dart.format)));
        let analyzed = (!dart.roots.is_empty()).then(|| {
            crate::analyzer::Run {
                project: &context.root,
                roots: &dart.roots,
                dir: &context.dir,
                tree: &context.tree,
                base: &context.base,
                store: context.store,
                lints: &dart.lints,
            }
            .job()
        });
        let ended = |_| CheckError("the job for the format of Dart stopped".to_owned());
        let format = format.map(|job| job.join().map_err(ended).and_then(|done| done));
        (format, analyzed)
    });
    if let Some(format) = format {
        let (job, line) = format?;
        notes.extend(line);
        let lines = describe(&job);
        done.push((job, false, Some(lines)));
    }
    if let Some(found) = analyzed {
        let found = found?;
        notes.extend(found.notes);
        done.push((
            found.job,
            found.is_hit,
            (!found.is_moved).then_some(found.lines),
        ));
    }
    Ok(done)
}

fn dart_format_job(
    root: &Path,
    dir: &Path,
    sdk: &crate::analyzer::Sdk,
    files: &[String],
) -> Result<(Job, Option<String>), CheckError> {
    let is_unresolved = |file: &&String| {
        let place = root.join(file.as_str());
        !place.parent().is_some_and(crate::dart_format::resolved)
    };
    let unresolved = files.iter().find(is_unresolved);
    let format = || {
        booking::run(
            root,
            jobs::DART_FORMAT,
            std::iter::empty::<&str>(),
            |lease| {
                crate::dart_format::run(&sdk.dart(), root, files, |command| lease.output(command))
            },
        )
    };
    let (outcome, line) = match unresolved {
        Some(file) => {
            let why = format!("{file} {}", crate::dart_test::UNRESOLVED);
            (Outcome::Invalid(why), None)
        }
        None => format()?,
    };
    let evidence = dir.join("dart-format.txt");
    let job = Job {
        name: jobs::DART_FORMAT,
        outcome,
        skipped: false,
        evidence,
        inputs: String::new(),
    };
    let text = format!(
        "{} files judged\n{}\n",
        files.len(),
        describe(&job).join("\n")
    );
    fs::write(&job.evidence, text).map_err(io)?;
    Ok((job, line))
}

/// The version of the Dart SDK and the packages outside the repository belong to the key of a record of its jobs.
pub(crate) fn dart_key(
    key: &str,
    root: &Path,
    dart: &crate::dart_jobs::Scope,
    store: Option<&Store>,
) -> Result<String, CheckError> {
    let version = crate::analyzer::dart_sdk(root, store)?.version()?;
    let outside = dart.outside(root, store);
    Ok(tools::sha256_hex(
        format!("{key} {version} {outside}").as_bytes(),
    ))
}

/// Each language has its own formatter, and one that fails stops no other.
pub fn format(options: &Options) -> Result<Summary, CheckError> {
    let loaded = work::load(&options.root, &options.base)?;
    let dart = format_dart(&loaded)?;
    let is_only_dart = work::lintable(&loaded.root, &loaded.changes).is_empty();
    let mut summary = match &dart {
        Some(_) if is_only_dart => Summary {
            passed: true,
            lines: Vec::new(),
        },
        _ => format_scripts(options, &loaded)?,
    };
    if let Some(dart) = dart {
        summary.passed &= dart.passed;
        summary.lines.extend(dart.lines);
    }
    if let Some(told) = languages::format(&loaded)? {
        summary.passed &= told.is_ok();
        summary.lines.push(told.unwrap_or_else(|said| said));
    }
    Ok(summary)
}

fn format_dart(loaded: &work::Loaded) -> Result<Option<Summary>, CheckError> {
    let files = &loaded.dart.format;
    if files.is_empty() {
        return Ok(None);
    }
    let read = |file: &String| git::read_project_file(&loaded.root, file);
    let before: Vec<_> = files.iter().map(read).collect();
    let dart = crate::analyzer::dart_sdk(&loaded.root, None)?.dart();
    let mut command = work::tool_command(&dart, &loaded.root);
    command.args(["--suppress-analytics", "format"]);
    command.args(work::path_args(files));
    let output = booking::output(&mut command, Stdio::null()).map_err(io)?;
    let changed = files
        .iter()
        .zip(&before)
        .filter(|(file, before)| read(file) != **before)
        .count();
    let passed = output.status.success();
    let lines = if passed {
        vec![format!(
            "hard-eng format: {changed} Dart files changed ({} files judged)",
            files.len()
        )]
    } else {
        vec![git::escaped(&output.stderr).trim_end().to_owned()]
    };
    Ok(Some(Summary { passed, lines }))
}

fn format_scripts(options: &Options, loaded: &work::Loaded) -> Result<Summary, CheckError> {
    let split = Split::of(
        &loaded.root,
        &loaded.base,
        &work::lintable(&loaded.root, &loaded.changes),
    )?;
    let files = &split.judged;
    if files.is_empty() {
        let mut lines =
            vec!["hard-eng format: no changed JavaScript or TypeScript file to format".to_owned()];
        lines.extend(split.note());
        return Ok(Summary {
            passed: true,
            lines,
        });
    }
    let before: Vec<Option<Vec<u8>>> = files
        .iter()
        .map(|file| git::read_project_file(&loaded.root, file))
        .collect();
    let mut command = work::tool_command(&options.tools.bun.path()?, &loaded.root);
    command.args(format_args("--write", files));
    let output = booking::output(&mut command, Stdio::null()).map_err(work::bun_error)?;
    let changed = files
        .iter()
        .zip(&before)
        .filter(|(file, before)| git::read_project_file(&loaded.root, file) != **before)
        .count();
    if output.status.success() {
        let mut lines = vec![format!(
            "hard-eng format: {changed} files changed ({} files judged)",
            files.len()
        )];
        lines.extend(split.note());
        return Ok(Summary {
            passed: true,
            lines,
        });
    }
    let lines: Vec<String> = [&output.stdout, &output.stderr]
        .into_iter()
        .map(|bytes| git::escaped(bytes))
        .filter(|text| !text.is_empty())
        .map(|text| text.strip_suffix('\n').unwrap_or(&text).to_owned())
        .collect();
    Ok(Summary {
        passed: false,
        lines,
    })
}

fn format_job(context: &Context<'_>, lease: &Booking<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::FORMAT;
    let files = &context.format.judged;
    let evidence = context.dir.join(FORMAT_REPORT);
    if files.is_empty() {
        let why = context.format.note().unwrap_or_default();
        fs::write(&evidence, format!("{why}\n")).map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Pass,
            skipped: false,
            inputs: NO_KEY.to_owned(),
            evidence,
        });
    }
    let run = exec(context, lease, &format_args(FORMAT_MODE, files))?;
    let said = [run.stdout, run.stderr].concat();
    fs::write(&evidence, &said).map_err(io)?;
    let format = Format::BunFmt(files.len());
    let mut outcome = report::read(&format, run.code, &evidence);
    if let Outcome::Findings { locations, .. } = &outcome
        && context.base != git::EMPTY_TREE
        && let Ok(said) = str::from_utf8(&said)
    {
        let tidy = |texts: &reformatted::Texts| Ok(reformatted::formatted(context.bun, texts)?.0);
        let (root, base, changes) = (&context.root, &context.base, &context.changes);
        let old = crate::old_format::old_files(root, base, changes, locations, tidy)?;
        if !old.is_empty() {
            let is_left = old.len() < locations.len();
            let left = crate::old_format::without(said, &old, files.len());
            fs::write(&evidence, left).map_err(io)?;
            outcome = report::read(&format, Some(i32::from(is_left)), &evidence);
        }
    }
    Ok(Job {
        name: NAME,
        outcome,
        skipped: false,
        inputs: NO_KEY.to_owned(),
        evidence,
    })
}

fn lint_job(context: &Context<'_>, lease: &Booking<'_>) -> Result<Job, CheckError> {
    const NAME: &str = jobs::LINT;
    let files = &context.format.linted;
    if files.is_empty() {
        let why = context.format.lint_note().unwrap_or_default();
        return Ok(Job {
            skipped: false,
            ..skipped(context, NAME, &why)?
        });
    }
    let settings = context.dir.join(LINT_FILE);
    fs::write(&settings, LINT_SETTINGS).map_err(io)?;
    let mut args = os(LINT_ARGS);
    args.push(settings.into_os_string());
    args.extend(os(LINT_OUTPUT));
    args.extend(work::path_args(files));
    let run = exec(context, lease, &args)?;
    if fs::read(context.dir.join(LINT_FILE)).map_err(io)? != LINT_SETTINGS.as_bytes() {
        return Err(CheckError("lint settings changed during the run".into()));
    }
    let evidence = context.dir.join(LINT_REPORT);
    let format = Format::BunLint(files.len());
    let mut kept = lint_wrong::without_wrong(
        &|file| git::read_project_file(&context.root, file),
        &run.stdout,
    );
    if let Some(own) = without_format_only(context, kept.as_ref().unwrap_or(&run.stdout))? {
        kept = Some(own);
    }
    fs::write(&evidence, kept.as_ref().unwrap_or(&run.stdout)).map_err(io)?;
    let mut outcome = report::read(&format, run.code, &evidence);
    if kept.is_some() && run.code == Some(1) && !matches!(outcome, Outcome::Findings { .. }) {
        outcome = report::read(&format, Some(0), &evidence);
    }
    if let Outcome::Findings { locations, .. } = &outcome
        && context.base != git::EMPTY_TREE
        && let Some(left) = crate::old_lint::without_old(
            &context.root,
            &context.base,
            &context.changes,
            (&fs::read(&evidence).map_err(io)?, locations),
            &context
                .reformatted
                .tidied(&locations.iter().map(|at| at.file.as_str()).collect())?,
            |folder, files| base_lint(context, lease, folder, files),
        )?
    {
        fs::write(&evidence, left).map_err(io)?;
        outcome = match report::read(&format, Some(1), &evidence) {
            found @ Outcome::Findings { .. } => found,
            _ => report::read(&format, Some(0), &evidence),
        };
    }
    Ok(Job {
        name: NAME,
        outcome,
        skipped: false,
        inputs: NO_KEY.to_owned(),
        evidence,
    })
}

const FORMAT_ONLY: &str = "format_only";

/// The lint judges whole files; the report counts what is left out, so a stored answer says it too.
fn without_format_only(
    context: &Context<'_>,
    report: &[u8],
) -> Result<Option<Vec<u8>>, CheckError> {
    let Ok(mut report) = serde_json::from_slice::<serde_json::Value>(report) else {
        return Ok(None);
    };
    let Some(findings) = report["diagnostics"].as_array_mut() else {
        return Ok(None);
    };
    let named: BTreeSet<&str> = findings
        .iter()
        .filter_map(|finding| finding["filename"].as_str())
        .collect();
    let mut left = context.reformatted.sides(&named)?;
    left.retain(|_, sides| sides.is_format_only());
    if left.is_empty() {
        return Ok(None);
    }
    let before = findings.len();
    findings.retain(|finding| {
        let file = finding["filename"].as_str();
        !file.is_some_and(|file| left.contains_key(file))
    });
    let dropped = before - findings.len();
    report[FORMAT_ONLY] = serde_json::json!({ "files": left.len(), "findings": dropped });
    Ok(serde_json::to_vec(&report).ok())
}

/// The removed tests that no finding names, so that a reader can judge them.
fn let_go_note(evidence: &Path) -> Option<String> {
    let report: serde_json::Value = serde_json::from_slice(&fs::read(evidence).ok()?).ok()?;
    let tests: Vec<&str> = report
        .get("let_go")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    (!tests.is_empty()).then(|| {
        format!(
            "{}: {} gone together with the tested part: {}",
            jobs::SWITCH_OFFS,
            some(tests.len() as u64, "removed test"),
            tests.join("; ")
        )
    })
}

fn format_only_note(evidence: &Path) -> Option<String> {
    let report: serde_json::Value = serde_json::from_slice(&fs::read(evidence).ok()?).ok()?;
    let count = |name: &str| report.get(FORMAT_ONLY)?.get(name)?.as_u64();
    Some(format!(
        "{}: {} with no change but the format, {} left out",
        jobs::LINT,
        some(count("files")?, "file"),
        some(count("findings")?, "finding")
    ))
}

fn base_lint(
    context: &Context<'_>,
    lease: &Booking<'_>,
    folder: &Path,
    files: &[String],
) -> Result<Outcome, CheckError> {
    let mut command = work::tool_command(&context.bun.path()?, folder);
    command
        .args(LINT_ARGS)
        .arg(context.dir.join(LINT_FILE))
        .args(LINT_OUTPUT)
        .arg(format!("--threads={}", lease.workers))
        .args(work::path_args(files));
    let output = lease.output(command).map_err(work::bun_error)?;
    let report = context.dir.join("js-lint.base.json");
    // A finding that this job leaves out on the base commit is none there.
    let read = |file: &str| {
        let of_base = || {
            git::file_at(&context.root, &context.base, file)
                .ok()
                .flatten()
        };
        git::read_project_file(folder, file).or_else(of_base)
    };
    let kept = lint_wrong::without_wrong(&read, &output.stdout);
    fs::write(&report, kept.as_ref().unwrap_or(&output.stdout)).map_err(io)?;
    Ok(report::read(
        &Format::BunLint(files.len()),
        output.status.code(),
        &report,
    ))
}

fn recipe(name: &str, count: usize, pick: &Pick, inside: bool) -> Option<Recipe> {
    match name {
        jobs::TYPES if !pick.packages().is_empty() && !inside => Some(Recipe {
            file: TYPE_REPORT,
            format: Format::BunCheck,
            flags: [TYPE_ARGS, &[LIST, LIST_ONLY]].concat(),
            rules: serde_json::to_string(&(pick.packages(), tsc::JOB_FLAGS, tsc::DECLARATION))
                .ok()?,
        }),
        // With a count of 0 each file is one that a tool wrote.
        jobs::FORMAT => Some(Recipe {
            file: FORMAT_REPORT,
            format: Format::BunFmt(count),
            flags: [FORMAT_ARGS, &[FORMAT_MODE, "--"]].concat(),
            rules: String::new(),
        }),
        jobs::LINT if count > 0 => Some(Recipe {
            file: LINT_REPORT,
            format: Format::BunLint(count),
            flags: [LINT_ARGS, &[LINT_FILE], LINT_OUTPUT, &["--"]].concat(),
            rules: LINT_SETTINGS.to_owned(),
        }),
        _ => None,
    }
}

const KEYED: [&str; 3] = [jobs::FORMAT, jobs::LINT, jobs::TYPES];

/// `None`: the job has no file to judge.
fn files_of<'a>(name: &str, lintable: &'a [String], format: &'a Split) -> Option<&'a [String]> {
    match name {
        jobs::FORMAT | jobs::LINT if lintable.is_empty() => None,
        jobs::FORMAT => Some(&format.judged),
        jobs::LINT => Some(&format.linted),
        _ => Some(lintable),
    }
}

struct Owner<'a> {
    loaded: &'a work::Loaded,
    tree: &'a str,
    base: &'a str,
    inside: bool,
    disk: &'a key::Disk,
    judged: &'a Result<(), key::Unnamed>,
    files: &'a [String],
    format: &'a Split,
}

impl Owner<'_> {
    fn diff_job(&self, name: &str) -> String {
        let diff = (
            self.loaded.diff_identity.as_str(),
            self.loaded.passed.as_slice(),
        );
        let key = diff_key(
            name,
            &self.loaded.root,
            self.tree,
            self.base,
            diff,
            self.disk,
        );
        if name == jobs::PACKAGES {
            return crate::supply::packages_key(&key);
        }
        key
    }

    fn diff_jobs(&self, screens: bool) -> impl Iterator<Item = &'static str> {
        let ruled = own_rules::reads(&self.loaded.project());
        let ruled = ruled.then_some(jobs::OWN_RULES);
        let screens = screens.then_some(jobs::DESIGN);
        let first = [jobs::SWITCH_OFFS].into_iter().chain(ruled).chain(screens);
        first.chain(self.supply_jobs())
    }

    fn dart_jobs(&self) -> impl Iterator<Item = &'static str> {
        let dart = &self.loaded.dart;
        let format = (!dart.format.is_empty()).then_some(jobs::DART_FORMAT);
        let analyze = (!dart.roots.is_empty()).then_some(jobs::ANALYZE);
        format.into_iter().chain(analyze)
    }

    fn supply_jobs(&self) -> impl Iterator<Item = &'static str> {
        let changes = &self.loaded.changes;
        let secrets =
            crate::supply::has_new_text(changes, &self.loaded.passed).then_some(jobs::SECRETS);
        let packages = crate::supply::has_package_file(changes).then_some(jobs::PACKAGES);
        let others = languages::wanted(&self.loaded.root, changes);
        let has_dead_code = self.loaded.has_package && dead_code::reads(changes);
        let dead_code = has_dead_code.then_some(jobs::DEAD_CODE);
        let has_react = react_doctor::reads(changes, &self.loaded.react);
        let react = has_react.then_some(jobs::REACT);
        let has_dart = dead_code::reads_dart(changes, &self.loaded.dart.packages);
        let dart_dead_code = has_dart.then_some(jobs::DART_DEAD_CODE);
        let has_rules = crate::dart_lints::reads(changes, &self.loaded.dart.lints);
        let dart_rules = has_rules.then_some(jobs::DART_LINT);
        secrets
            .into_iter()
            .chain(packages)
            .chain(others)
            .chain(dead_code)
            .chain(react)
            .chain(dart_dead_code)
            .chain(dart_rules)
    }

    fn job_key(
        &self,
        hash: &Result<String, key::Unnamed>,
        name: &str,
    ) -> Option<Result<String, key::Unnamed>> {
        if name == jobs::TYPES && !self.loaded.has_types() {
            return None;
        }
        let files = files_of(name, self.files, self.format)?;
        let recipe = recipe(name, files.len(), &self.loaded.pick, self.inside)?;
        Some(hash.clone().and_then(|hash| {
            let inputs = key::Check {
                root: &self.loaded.root,
                tree: self.tree,
                base: self.base,
                bun: &hash,
                disk: self.disk,
                judged: self.judged,
                files,
            };
            key::check(&inputs, name, &recipe.flags, &recipe.rules).map(|named| named.key)
        }))
    }
}

fn bun_hash(bun: &work::Tool) -> Result<String, key::Unnamed> {
    bun.content_hash()
        .map_err(|error| key::Repair::Tool.refuse(error.0))
}

pub(crate) fn prior(
    ledger: &mut work::RunLedger,
    loaded: &work::Loaded,
    stamp: &Stamp<'_>,
    (disk, judged): &(key::Disk, Result<(), key::Unnamed>),
    bun: &work::Tool,
    lintable: &[String],
) -> Result<(), key::Unnamed> {
    let format = Split::of(&loaded.root, &loaded.base, lintable)
        .map_err(|error| key::Repair::Retry.refuse(error.0))?;
    let owner = Owner {
        loaded,
        tree: stamp.tree,
        base: &loaded.base,
        inside: stamp.dir.starts_with(&loaded.root),
        disk,
        judged,
        files: lintable,
        format: &format,
    };
    let screens = design::config(&loaded.root, &loaded.base, &loaded.changes)
        .is_ok_and(|config| config.is_some());
    for name in owner.diff_jobs(screens) {
        ledger.prior(stamp.dir, name, owner.diff_job(name));
    }
    for name in owner.dart_jobs() {
        if let Ok(key) = dart_key(&owner.diff_job(name), &loaded.root, &loaded.dart, None) {
            ledger.prior(stamp.dir, name, key);
        }
    }
    let hash = Ok(bun_hash(bun)?);
    for name in KEYED {
        if let Some(key) = owner.job_key(&hash, name) {
            ledger.prior(stamp.dir, name, key?);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    pub tree: String,
    pub jobs: BTreeMap<String, Result<String, String>>,
    pub refused: Option<String>,
}

pub fn keys(root: &Path, base: &str, bun: &work::Tool) -> Result<Keys, CheckError> {
    let refused = |tree: String, cause: String| Keys {
        tree,
        jobs: BTreeMap::new(),
        refused: Some(cause),
    };
    let loaded = work::load(root, base)?;
    let tree = TreeHasher::new(&loaded.root).hash()?;
    if loaded.is_unchanged() {
        return Ok(refused(
            tree,
            "no file changed, so check writes no record".to_owned(),
        ));
    }
    let disk = match key::Disk::read(&loaded.root, loaded.has_package, None, &[]) {
        Ok(disk) => disk,
        Err(cause) => return Ok(refused(tree, cause.0)),
    };
    let judged = key::judge(&loaded.root, &loaded.separate, &loaded.pick, &disk);
    let files = work::lintable(&loaded.root, &loaded.changes);
    let format = Split::of(&loaded.root, &loaded.base, &files)?;
    let owner = Owner {
        loaded: &loaded,
        tree: &tree,
        base: &loaded.base,
        inside: false,
        disk: &disk,
        judged: &judged,
        files: &files,
        format: &format,
    };
    let hash = bun_hash(bun);
    let mut jobs = BTreeMap::new();
    let screens = design::config(&loaded.root, &loaded.base, &loaded.changes)?;
    for name in owner.diff_jobs(screens.is_some()) {
        jobs.insert(name.to_owned(), Ok(owner.diff_job(name)));
    }
    for name in owner.dart_jobs() {
        let key = dart_key(&owner.diff_job(name), &loaded.root, &loaded.dart, None);
        jobs.insert(name.to_owned(), key.map_err(|error| error.0));
    }
    for name in KEYED {
        if let Some(key) = owner.job_key(&hash, name) {
            jobs.insert(name.to_owned(), key.map_err(|cause| cause.0));
        }
    }
    Ok(Keys {
        tree,
        jobs,
        refused: None,
    })
}

pub(crate) fn diff_key(
    job: &str,
    root: &Path,
    tree: &str,
    base: &str,
    (diff, passed): (&str, &[git::Passed]),
    disk: &key::Disk,
) -> String {
    // The rules for documents ask Git what it ignores, and this file of the clone is one answer.
    // They also ask which files older commits removed, and a cut history knows less of them.
    // The files of the pin fit one host, and the address of the remote can be what names it.
    let local = (job == jobs::OWN_RULES).then(|| {
        let mut local = git::local_ignores(root);
        if gitlab::is_by_address(root) {
            local += " gitlab";
        }
        if git::is_shallow(root) {
            local += " cut";
        }
        local
    });
    let key = tools::sha256_hex(
        format!(
            "{job} {} {tree} {base} {diff} {} {}",
            env!("PROGRAM_BUILD"),
            disk.digest(),
            local.unwrap_or_default()
        )
        .as_bytes(),
    );
    if job == jobs::SECRETS {
        return secrets_key(&key, passed);
    }
    key
}

/// Where the part of the key begins that names the texts which a later commit replaced.
const REPLACED: usize = 40;

/// Two branches can end in one tree, and only this job reads how they came there.
fn secrets_key(key: &str, passed: &[git::Passed]) -> String {
    let mut texts: Vec<String> = passed.iter().map(git::Passed::text).collect();
    texts.sort();
    let texts = tools::sha256_hex(texts.join("\n").as_bytes());
    key.chars()
        .take(REPLACED)
        .chain(texts.chars().skip(REPLACED))
        .collect()
}

/// The place of the report of the secret scan in the store. A finding names its commit, so the same
/// texts in other commits have a report of their own.
fn secrets_report(key: &str, passed: &[git::Passed]) -> String {
    tools::sha256_hex(format!("{key} {passed:?}").as_bytes())
}

/// Whether a pass with the key `held` proves the key `wanted`. A scan that also read replaced texts
/// holds for the same tree with none, as after a squash.
pub(crate) fn proves(job: &str, held: &str, wanted: &str) -> bool {
    held == wanted
        || job == jobs::SECRETS
            && wanted == secrets_key(wanted, &[])
            && held
                .get(..REPLACED)
                .is_some_and(|whole| wanted.starts_with(whole))
}

fn switch_off_job(context: &Context<'_>, all: &git::Added) -> Result<Job, CheckError> {
    const NAME: &str = jobs::SWITCH_OFFS;
    let is_shared = |path: &str| {
        let is_yaml = Path::new(path)
            .extension()
            .is_some_and(|end| end == "yaml" || end == "yml");
        let text = is_yaml.then(|| git::read_project_file(&context.root, path));
        text.flatten().is_some_and(|text| {
            text.split(|byte| *byte == b'\n')
                .any(|line| line.starts_with(b"analyzer:"))
        })
    };
    let is_rules =
        |path: &str| path.rsplit('/').next() == Some(switch_off::RULES) || is_shared(path);
    let is_dart = |path: &str| path.ends_with(".dart");
    let is_judged = |path: &str| {
        let is_other = (is_dart(path) || is_rules(path) || switch_off::is_of_swift(path))
            && !work::has_modules_folder(path);
        work::is_own_source(&context.root, path)
            || is_other && !foreign::is_foreign(&context.root, path)
    };
    let is_test = |path: &str| {
        crate::verify::is_test_file(path) || is_dart(path) && path.ends_with("_test.dart")
    };
    let own: Vec<&AddedLine> = all
        .lines
        .iter()
        .filter(|line| work::is_own_source(&context.root, &line.path))
        .collect();
    let switched: BTreeSet<&str> = switch_off::switch_offs(&context.root, &own)
        .into_iter()
        .map(|line| line.path.as_str())
        .collect();
    // No reformat makes a marker, so all added lines are read.
    let mut markers = conflict_markers::in_bytes(&context.root, &context.base, &all.unknown)?;
    let added_markers = conflict_markers::left_over(&context.root, &all.lines);
    markers.extend(added_markers.into_iter().cloned());
    let narrowed = context.reformatted.narrowed(all, &switched)?;
    let all = narrowed.as_ref().map_or(all, |narrowed| &narrowed.added);
    // The format split reads only scripts, so the other judged files are read here.
    let is_marked = |path: &&str| {
        let text = git::project_text(&context.root, path);
        text.is_some_and(|text| crate::tool_output::is_generated(path, &text))
    };
    let others = all
        .lines
        .iter()
        .map(|line| line.path.as_str())
        .filter(|path| is_judged(path) && !work::is_own_source(&context.root, path))
        .collect::<BTreeSet<&str>>()
        .into_iter()
        .filter(is_marked)
        .map(str::to_owned)
        .collect();
    let others = ByTool::of(&context.root, &context.base, others)?.written;
    let written = context.format.by_tool.written.iter().chain(&others);
    let generated: BTreeSet<&str> = written
        .map(String::as_str)
        .filter(|path| !is_test(path))
        .collect();
    let added: Vec<&AddedLine> = all
        .lines
        .iter()
        .filter(|line| is_judged(&line.path) && !generated.contains(line.path.as_str()))
        .collect();
    let unknown = all
        .unknown
        .iter()
        .filter(|path| is_judged(path))
        .map(|path| {
            serde_json::json!({
                "file": path,
                "line": 1,
                "rule": "unknown-changes",
                "text": "git cannot show the changed lines of this file",
            })
        });
    let files: BTreeSet<&str> = added.iter().map(|line| line.path.as_str()).collect();
    let mut ignored = Vec::new();
    for file in files.into_iter().filter(|file| is_rules(file)) {
        let (root, base) = (&context.root, &context.base);
        ignored.extend(switch_off::newly_ignored(root, base, file, &added)?);
    }
    let found = |rule: &'static str| {
        move |line: &AddedLine| {
            serde_json::json!({
                "file": line.path,
                "line": line.line,
                "rule": rule,
                "text": line.text.trim(),
            })
        }
    };
    let retries = test_retries::added(&context.root, &all.lines);
    let scripts: Vec<&AddedLine> = added
        .iter()
        .copied()
        .filter(|line| !is_rules(&line.path))
        .collect();
    let (root, base) = (&context.root, &context.base);
    let lost = crate::lost_checks::findings(root, base, &context.changes, &context.listed)?;
    let findings: Vec<serde_json::Value> = switch_off::switch_offs(&context.root, &scripts)
        .into_iter()
        .chain(ignored)
        .map(found("switch-off"))
        .chain(retries.iter().copied().map(found("test-retry")))
        .chain(markers.iter().map(found("left-over-conflict-marker")))
        .chain(unknown)
        .chain(lost.findings.iter().cloned())
        .collect();
    let evidence = context.dir.join("switch-offs-added.evidence.json");
    let body = serde_json::json!({ "scanned": added.len(), "generated": generated, "findings": findings, "let_go": lost.let_go });
    work::placed_job(
        evidence,
        NAME,
        &[("scanned", JsonType::Number)],
        body.to_string().as_bytes(),
        NO_KEY.to_owned(),
    )
}

pub(crate) const UNLISTED: &str = "this source file is not in the compiled set";
pub(crate) const NO_SETTINGS: &str =
    "this package has no tsconfig.json, so it cannot be type checked";
const TYPE_REPORT: &str = "js-types.txt";
const TYPE_ARGS: &[&str] = &[CONFIG, "check", "--no-script", "--no-pretty", "--all", "-p"];
const LIST: &str = "--listFiles";
const LIBRARIES: &str = "bundled:///libs/";
const OUTSIDE: &str =
    "is outside the project or in .git, but the type job reads it. Move the file into the project.";
const LIST_ONLY: &str = "--listFilesOnly";
const NOT_JUDGED: &str = "the types of this package are not judged yet";
const DECLARES: &str =
    "it can declare types for other files, so the types of this package are not judged yet";
const BROKEN_INSTALL: &str = "the types of these files are not judged yet, because an installed package has a type error of its own";
const NO_BASE: &str = "it has type errors in files that did not change, and the base commit cannot tell which are old";

fn project_args(root: &Path, file: &str, own_report: &str) -> Vec<OsString> {
    let mut args = os(TYPE_ARGS);
    args.push(root.join(file).into_os_string());
    args.extend(tsc::job_flags(own_report).into_iter().map(OsString::from));
    args
}

/// The flags that end the problems of the settings, so that the compiler already says what it will say
/// after their repair. None: one of them has no such flag.
fn as_repaired(problems: &[String]) -> Option<Vec<OsString>> {
    let flags = problems.iter().map(|problem| {
        let (name, value) = tsc::repair(problem)?;
        Some([format!("--{name}").into(), value.to_string().into()])
    });
    let flags: Option<Vec<[OsString; 2]>> = flags.collect();
    flags.map(|flags| flags.into_iter().flatten().collect())
}

/// Whether the types of other files can hang on this one. A module that only names what it takes and
/// gives declares nothing for them.
fn declares_for_others(root: &Path, file: &str) -> bool {
    let is_declaration = [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|ending| file.ends_with(ending));
    let text = git::project_text(root, file).unwrap_or_default();
    let words = ["declare global", "declare module", "/// <reference"];
    if is_declaration || words.iter().any(|word| text.contains(word)) {
        return true;
    }
    let grammar = design_parts::script(file);
    let Some(tree) = grammar.and_then(|grammar| design_parts::parse(&text, &grammar)) else {
        return true;
    };
    let top = tree.root_node();
    let mut cursor = top.walk();
    let mut is_module = false;
    for node in top.named_children(&mut cursor) {
        let is_import = node.kind() == "import_statement";
        // An import of a file as a whole brings what that file declares for all.
        if is_import && node.named_child(0).is_some_and(|it| it.kind() == "string") {
            return true;
        }
        is_module |= is_import || node.kind() == "export_statement";
    }
    !is_module
}

fn verdict_of(context: &Context<'_>, code: Option<i32>, text: &str) -> Result<Outcome, CheckError> {
    let alone = context.dir.join(format!("js-types.{}.txt", unique()));
    fs::write(&alone, text).map_err(io)?;
    Ok(report::read(&Format::BunCheck, code, &alone))
}

/// What the compiler keeps between two runs, so that a run reads again only what a change reaches. The compiler compares the content of each file. No store, as on the build machine, means that each run starts from nothing.
struct KeptTypes {
    key: String,
    folder: TempFolder,
}

impl KeptTypes {
    /// The compiler adds this ending to the name that it gets.
    const ENDING: &'static str = "bun-check.tsbuildinfo";

    /// Another version of the compiler, another setting, manifest or lock file means another state.
    fn of(context: &Context<'_>, file: &str, shown: &str) -> Result<Option<Self>, CheckError> {
        let Some(store) = context.store else {
            return Ok(None);
        };
        let place = git::shown(&context.root.join(file));
        let flags = tsc::job_flags(shown).join(" ");
        let texts = [place, context.bun.content_hash()?, flags, shown.to_owned()];
        let is_setting = |file: &&String| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.contains("lock") && !tsc::is_source(name)
                || name == "package.json"
                || name.contains("tsconfig")
        };
        let settings: Vec<String> = context.listed.iter().filter(is_setting).cloned().collect();
        let kept = Self {
            key: identity(&context.root, "kept-types", &texts, &settings),
            folder: TempFolder::create("hard-eng-types")?,
        };
        if let Lookup::Report(state) = store.lookup(&kept.key) {
            fs::write(kept.state(), state).map_err(io)?;
        }
        Ok(Some(kept))
    }

    fn name(&self) -> PathBuf {
        self.folder.path().join("types")
    }

    fn state(&self) -> PathBuf {
        self.name().with_extension(Self::ENDING)
    }

    fn flags(&self) -> [OsString; 3] {
        let place = self.name().into_os_string();
        ["--incremental".into(), "--tsBuildInfoFile".into(), place]
    }

    /// The state goes into the store as a whole, so a run that is cut off leaves the one from before.
    fn keep(&self, store: &Store) {
        if let Ok(state) = fs::read(self.state()) {
            let _ = store.replace_report(&self.key, &state);
        }
    }
}

fn settings_of(context: &Context<'_>, file: &str) -> Result<String, Said> {
    tsc::settings(&context.root, file).map_err(|why| Said {
        first: Some(why.clone()),
        full: why,
    })
}

struct Compiled {
    file: String,
    code: Option<i32>,
    text: String,
    verdict: Outcome,
}

struct Projects {
    found: Vec<(String, String)>,
    refused: bool,
}

fn package_projects(
    context: &Context<'_>,
    package: &str,
    refusals: &mut Vec<Location>,
    outputs: &mut Vec<String>,
) -> Result<Projects, CheckError> {
    let root_file = graph::join(package, "tsconfig.json");
    let mut found = Vec::new();
    let before = refusals.len();
    let shown = match settings_of(context, &root_file) {
        Ok(shown) => shown,
        Err(heard) => {
            refusals.push(refusal(
                root_file,
                with_said("the compiler cannot read the effective settings", &heard),
            ));
            outputs.push(heard.full);
            return Ok(Projects {
                found,
                refused: true,
            });
        }
    };
    let references = tsc::references(&shown);
    if tsc::has_inputs(&shown) {
        found.push((root_file.clone(), shown));
    } else if references.is_empty() {
        refusals.push(refusal(
            root_file.clone(),
            "lists no file and has no reference, so it compiles nothing".into(),
        ));
    }
    let mut seen: Vec<String> = Vec::new();
    for raw in references {
        if raw.starts_with('/') {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} is an absolute path, which is not supported; use a path relative to the settings file"),
            ));
            continue;
        }
        let inside = covered::project_path(package, &raw).filter(|joined| {
            joined == package
                || ((package.is_empty() || joined.starts_with(&format!("{package}/")))
                    && owns(&context.head_packages, package, joined))
        });
        let Some(joined) = inside else {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} leaves the package, so it is not supported"),
            ));
            continue;
        };
        let target = if context.root.join(&joined).is_dir() {
            graph::join(&joined, "tsconfig.json")
        } else {
            joined
        };
        if target == root_file {
            refusals.push(refusal(
                root_file.clone(),
                format!("the reference {raw} refers to the settings file itself"),
            ));
            continue;
        }
        if seen.contains(&target) {
            continue;
        }
        seen.push(target.clone());
        if !git::is_project_file(&context.root, &target) {
            refusals.push(refusal(
                target,
                "cannot be read, or it is a link, or it is not a regular file".into(),
            ));
            continue;
        }
        let shown = match settings_of(context, &target) {
            Ok(shown) => shown,
            Err(heard) => {
                refusals.push(refusal(
                    target,
                    with_said("the compiler cannot read the effective settings", &heard),
                ));
                outputs.push(heard.full);
                continue;
            }
        };
        if !tsc::references(&shown).is_empty() {
            refusals.push(refusal(
                target,
                "has references of its own, and this program supports no chain of references"
                    .into(),
            ));
            continue;
        }
        found.push((target, shown));
    }
    Ok(Projects {
        found,
        refused: refusals.len() > before,
    })
}

fn refusal(file: String, why: String) -> Location {
    Location {
        file,
        line: None,
        rule: Some(why),
        message: None,
    }
}

/// Takes the findings out that the base commit has on the same lines, and gives back what names them.
/// None: the base commit cannot be judged, so an old finding still stands beside the new ones.
fn without_old_types(
    context: &Context<'_>,
    lease: &Booking<'_>,
    top: &Path,
    compiled: &mut [Compiled],
) -> Result<Option<String>, CheckError> {
    let nothing = Ok(Some(String::new()));
    if context.base == git::EMPTY_TREE {
        return nothing;
    }
    let mut found: Vec<&mut Compiled> = compiled
        .iter_mut()
        .filter(|run| matches!(run.verdict, Outcome::Findings { .. }))
        .collect();
    if found.is_empty() {
        return nothing;
    }
    let settings: Vec<String> = found.iter().map(|run| run.file.clone()).collect();
    let settings: Vec<&str> = settings.iter().map(String::as_str).collect();
    // Before the first reading of the installed files has ended, no lookup is worth the wait.
    let disk = context.disk.get().and_then(|disk| disk.as_ref().ok());
    let run = crate::old_types::Run {
        root: &context.root,
        base: &context.base,
        changes: &context.changes,
        bun: &context.bun.path()?,
        settings: &settings,
        packages: &context.head_packages,
        tidied: &|files| context.reformatted.tidied(files),
        store: context.store.zip(disk.map(key::Disk::digest)),
    };
    let mut reports: Vec<&mut String> = found.iter_mut().map(|run| &mut run.text).collect();
    let old = crate::old_types::leave_old(
        &run,
        &mut reports,
        |install| lease.output(install),
        |root, file| base_types(context, lease, (root, top), file),
    )?;
    for run in found {
        if old.is_some()
            && report::type_errors(&run.text).is_empty()
            && verdict_of(context, Some(0), &run.text)? == Outcome::Pass
        {
            run.code = Some(0);
        }
    }
    Ok(old)
}

/// The report of one settings file of the base commit in its checkout `root`. None when it is not known
/// or when a link leads the compiler to a source of now.
fn base_types(
    context: &Context<'_>,
    lease: &Booking<'_>,
    (root, top): (&Path, &Path),
    file: &str,
) -> Result<Option<String>, CheckError> {
    let Ok(shown) = tsc::settings(root, file) else {
        return Ok(None);
    };
    let start = |more: Option<&str>| {
        let mut command = work::tool_command(&context.bun.path()?, root);
        command
            .args(project_args(root, file, &shown))
            .args(more)
            .arg(format!("--threads={}", lease.workers));
        lease.output(command).map_err(work::bun_error)
    };
    let listing = start(Some(LIST_ONLY))?;
    let files = git::strict_text(&listing.stdout, "the compiler's file list")?;
    let is_of_now = |file: &str| {
        let inside = Path::new(file).strip_prefix(top);
        inside.is_ok_and(|inside| !inside.iter().any(|part| part == "node_modules"))
    };
    if listing.status.code() != Some(0) || files.lines().any(is_of_now) {
        return Ok(None);
    }
    let output = start(None)?;
    let mut text = git::strict_text(&output.stdout, "the compiler's output")?.to_owned();
    text.push_str(git::strict_text(&output.stderr, "the compiler's summary")?);
    let verdict = verdict_of(context, output.status.code(), &text)?;
    Ok((!matches!(verdict, Outcome::Invalid(_))).then_some(text))
}

fn types_job(
    context: &Context<'_>,
    (inputs, states): (&mut BTreeSet<String>, &mut Vec<KeptTypes>),
    lease: &Booking<'_>,
) -> Result<Job, CheckError> {
    const NAME: &str = jobs::TYPES;
    let top = git::repository(&context.root)?;
    let packages: Vec<String> = context
        .pick
        .packages()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let evidence = context.dir.join(TYPE_REPORT);
    if context.is_emptied || packages.is_empty() && !context.pick.removed().is_empty() {
        let removed = context.pick.removed().iter().map(String::as_str);
        let gone: Vec<&str> = match context.is_emptied {
            true => vec![graph::shown(graph::ONE_PACKAGE)],
            false => removed.collect(),
        };
        fs::write(
            &evidence,
            format!(
                "only removed packages and packages with no source left are picked, so nothing is compiled: {}\n",
                gone.join(", ")
            ),
        )
        .map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Pass,
            skipped: false,
            inputs: NO_KEY.to_owned(),
            evidence,
        });
    }
    let mut refusals: Vec<Location> = Vec::new();
    let mut outputs: Vec<String> = Vec::new();
    let mut compiled: Vec<Compiled> = Vec::new();

    if packages.is_empty() {
        refusals.push(refusal(
            "package.json".into(),
            "no package was found, so the program cannot choose what to type check".into(),
        ));
    }
    for package in &packages {
        lease.begin_part(graph::shown(package));
        if context.untyped.contains(package) {
            continue;
        }
        let project = graph::join(package, "tsconfig.json");
        if !git::is_project_file(&context.root, &project) {
            refusals.push(refusal(project, NO_SETTINGS.into()));
            continue;
        }
        let (before, first) = (refusals.len(), compiled.len());
        let projects = package_projects(context, package, &mut refusals, &mut outputs)?;
        let mut repaired = Vec::new();
        for (file, shown) in &projects.found {
            let problems = tsc::judge(shown, true);
            repaired.push(as_repaired(&problems));
            refusals.extend(problems.into_iter().map(|why| refusal(file.clone(), why)));
        }
        let repaired: Option<Vec<Vec<OsString>>> = repaired.into_iter().collect();
        let Some(repaired) = repaired.filter(|_| !projects.refused) else {
            for place in refusals.iter_mut().skip(before) {
                place.message = Some(NOT_JUDGED.to_owned());
            }
            continue;
        };
        let mut listed = String::new();
        let mut cannot_list = false;
        for ((file, shown), flags) in projects.found.iter().zip(&repaired) {
            let project_args = || {
                let mut args = project_args(&context.root, file, shown);
                args.extend(flags.iter().cloned());
                args
            };
            let mut args = project_args();
            args.push(LIST.into());
            let kept = KeptTypes::of(context, file, shown)?;
            args.extend(kept.iter().flat_map(KeptTypes::flags));
            let run = exec(context, lease, &args)?;
            let output = git::strict_text(&run.stdout, "the compiler's output")?.to_owned();
            let (files, mut rest) = tsc::split_listing(&output);
            rest.push_str(git::strict_text(&run.stderr, "the compiler's summary")?);
            let verdict = verdict_of(context, run.code, &rest)?;
            // A run without a full report leaves no state behind.
            states.extend(kept.filter(|_| !matches!(verdict, Outcome::Invalid(_))));
            let mut files = files;
            if run.code != Some(0) || matches!(verdict, Outcome::Invalid(_)) {
                let mut args = project_args();
                args.push(OsString::from(LIST_ONLY));
                let listing = exec(context, lease, &args)?;
                if listing.code != Some(0) {
                    let heard = said(&listing);
                    refusals.push(refusal(
                        file.clone(),
                        with_said("the compiler cannot list the compiled files", &heard),
                    ));
                    outputs.push(heard.full);
                    cannot_list = true;
                    files = String::new();
                } else {
                    files =
                        git::strict_text(&listing.stdout, "the compiler's file list")?.to_owned();
                }
            }
            for read in files.lines().filter(|read| !read.starts_with(LIBRARIES)) {
                if key::input(&top, Path::new(read)).is_none() {
                    refusals.push(refusal(read.to_owned(), OUTSIDE.into()));
                }
            }
            inputs.extend(files.lines().map(str::to_owned));
            listed.push_str(&files);
            listed.push('\n');
            compiled.push(Compiled {
                file: file.clone(),
                code: run.code,
                text: rest,
                verdict,
            });
        }
        if cannot_list {
            continue;
        }
        let sources = package_sources(context, package)?;
        let left = tsc::left_out(&context.root, &listed, &sources);
        // Which program takes the types of a tool is up to the project.
        let made = left
            .iter()
            .filter(|file| by_tool::is_made_types(&context.root, file));
        let made = ByTool::of(&context.root, &context.base, made.cloned().collect())?.written;
        for file in left.into_iter().filter(|file| !made.contains(file)) {
            let mut place = refusal(file, UNLISTED.into());
            // An error of now can end when the compiler reads this file.
            if declares_for_others(&context.root, &place.file) {
                place.message = Some(DECLARES.to_owned());
                compiled.truncate(first);
            }
            refusals.push(place);
        }
    }

    let old = without_old_types(context, lease, &top, &mut compiled)?;
    if !refusals.is_empty() {
        let mut more = 0;
        let is_changed = |file: &str| context.changes.iter().any(|change| change.path == file);
        for run in &compiled {
            match verdict_of(context, run.code, &run.text)? {
                Outcome::Pass => {}
                Outcome::Invalid(why) => refusals.push(refusal(
                    run.file.clone(),
                    format!("the result cannot be trusted: {why}"),
                )),
                Outcome::Findings { count, locations } => {
                    let is_whole = context.base == git::EMPTY_TREE;
                    let is_installed = |place: &Location| work::has_modules_folder(&place.file);
                    if !is_whole && locations.iter().any(is_installed) {
                        refusals.push(refusal(run.file.clone(), BROKEN_INSTALL.into()));
                        continue;
                    }
                    more += count.saturating_sub(locations.len());
                    let (told, unsure): (Vec<Location>, Vec<Location>) = locations
                        .into_iter()
                        .partition(|place| old.is_some() || is_changed(&place.file));
                    if !unsure.is_empty() {
                        refusals.push(refusal(run.file.clone(), NO_BASE.into()));
                    }
                    for place in told {
                        if !refusals.contains(&place) {
                            refusals.push(place);
                        }
                    }
                    outputs.push(run.text.clone());
                }
            }
        }
        let text: String = refusals
            .iter()
            .map(|place| format!("{} {}\n", place.file, place.rule.as_deref().unwrap_or("")))
            .chain(outputs.iter().map(|full| format!("\n{full}")))
            .chain(old)
            .collect();
        fs::write(&evidence, text).map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Findings {
                count: refusals.len() + more,
                locations: refusals,
            },
            skipped: false,
            inputs: NO_KEY.to_owned(),
            evidence,
        });
    }

    let mut combined = Vec::new();
    let mut code = Some(0);
    for run in &compiled {
        if let Outcome::Invalid(why) = &run.verdict {
            fs::write(&evidence, &run.text).map_err(io)?;
            return Ok(Job {
                name: NAME,
                outcome: Outcome::Invalid(format!("{}: {why}", run.file)),
                skipped: false,
                inputs: NO_KEY.to_owned(),
                evidence,
            });
        }
        combined.extend_from_slice(run.text.as_bytes());
        if code == Some(0) {
            code = run.code;
        }
    }
    combined.extend_from_slice(old.unwrap_or_default().as_bytes());
    fs::write(&evidence, &combined).map_err(io)?;
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::BunCheck, code, &evidence),
        skipped: false,
        inputs: NO_KEY.to_owned(),
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::{proves, secrets_key};
    use crate::git::Passed;
    use crate::jobs;

    fn passed(path: &str, before: &str, after: &str, commit: &str) -> Passed {
        Passed {
            path: path.to_owned(),
            commit: commit.to_owned(),
            before: vec![before.to_owned()],
            after: after.to_owned(),
        }
    }

    #[test]
    fn a_pass_of_the_secrets_holds_for_the_same_replaced_texts_and_for_none() {
        let tree = "a".repeat(64);
        let key = |all: &[Passed]| secrets_key(&tree, all);
        let one = || passed("a.txt", "1", "2", "first");
        let two = || passed("b.txt", "3", "4", "first");
        let held = key(&[one(), two()]);
        let is_proved = |all: &[Passed]| proves(jobs::SECRETS, &held, &key(all));
        assert!(is_proved(&[one(), two()]));
        assert!(is_proved(&[two(), passed("a.txt", "1", "2", "other")]));
        assert!(is_proved(&[]));
        for other in [
            passed("c.txt", "1", "2", "first"),
            passed("a.txt", "0", "2", "first"),
            passed("a.txt", "1", "0", "first"),
        ] {
            assert!(!is_proved(&[other, two()]));
        }
        assert!(!is_proved(&[one()]));
        assert!(!proves(jobs::SECRETS, &key(&[]), &held));
        assert!(!proves(jobs::PACKAGES, &held, &key(&[])));
        let elsewhere = secrets_key(&"b".repeat(64), &[]);
        assert!(!proves(jobs::SECRETS, &held, &elsewhere));
    }
}
