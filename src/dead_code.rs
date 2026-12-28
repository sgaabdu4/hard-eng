//! The job `dead-code` of `check`: unused code, copies and complexity that the base does not have.

use crate::booking;
use crate::dart_decimate;
use crate::dart_layers;
use crate::dart_lints;
use crate::design_first::{self, Before, Waiting};
use crate::fallow::aged::Ages;
use crate::fallow::started::started;
use crate::fallow::{self, Marked, Place, Places, UNUSED_FILE, Unbuilt};
use crate::git::{self, Change, DetachedCheckout};
use crate::graph;
use crate::jobs;
use crate::layers;
use crate::owed::Why;
use crate::own_format::Split;
use crate::react_doctor;
use crate::report::{self, JsonType, Outcome};
use crate::store::{Lookup, Store};
use crate::supply::{self, Answer};
use crate::tools::{Proof, sha256_hex};
use crate::tsc;
use crate::work::{self, CheckError, Job, Joined, TempFolder, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// The languages, each with its own tool and its own job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    Script,
    React,
    Dart,
    DartRules,
}

impl Language {
    pub(crate) fn job(self) -> &'static str {
        match self {
            Self::Script => jobs::DEAD_CODE,
            Self::React => jobs::REACT,
            Self::Dart => jobs::DART_DEAD_CODE,
            Self::DartRules => jobs::DART_LINT,
        }
    }

    fn tool(self) -> &'static str {
        match self {
            Self::Script => "fallow",
            Self::React => react_doctor::TOOL,
            Self::Dart => "dart-decimate",
            Self::DartRules => dart_lints::TOOL,
        }
    }
}

/// The settings files whose layers the change also changes.
const LAYERS: &str = "changed_layers";
const TOO_LARGE: &str = "too_large";
/// The settings files whose layers are not read.
const UNREAD_LAYERS: &str = "unread_layers";
/// The settings files of React Doctor that the change also changes.
const SETTINGS: &str = "changed_settings";
/// The changed files that a tool wrote.
const WRITTEN: &str = "changed_files_of_a_tool";
/// The changed files of a package whose manifest names a built file that no source gives.
const UNBUILT: &str = "changed_files_of_an_unbuilt_package";
/// The unused files that a text starts, each with that text.
const STARTED: &str = "files_that_a_text_starts";
/// How many files the tool was asked for, when the change cannot touch the other ones.
const ASKED: &str = "asked_files";
const MODULES: &str = "node_modules";
/// Files that Fallow does not read.
const UNREAD: [&str; 7] = [".dart", ".go", ".md", ".py", ".rs", ".sql", ".txt"];

pub(crate) struct Run {
    pub(crate) language: Language,
    pub(crate) root: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) base: String,
    pub(crate) tree: String,
    pub(crate) changes: Vec<Change>,
    pub(crate) packages: BTreeSet<String>,
    pub(crate) lints: dart_lints::Judged,
    /// The folder of the Dart SDK, for the rules alone.
    pub(crate) sdk: Option<PathBuf>,
    pub(crate) listed: BTreeSet<String>,
    pub(crate) base_files: Vec<String>,
    pub(crate) store: Option<Store>,
    pub(crate) proof: Proof,
    /// The key of the record, when it can be named.
    pub(crate) key: Option<String>,
    /// The digest of what is installed, for Dart only what stands outside the repository.
    pub(crate) installed: Option<String>,
    /// A turn end has no time for this tool, so only a stored result answers.
    pub(crate) is_stored_only: bool,
}

pub(crate) fn beside(due: Run) -> Joined<Option<Answer>> {
    Joined::start(move || stored_or_run(&due))
}

/// A new export has a finding far from the change, so each file that Fallow can read counts.
pub(crate) fn reads(changes: &[Change]) -> bool {
    changes.iter().any(|change| {
        !has_modules_folder(&change.path) && !UNREAD.iter().any(|end| change.path.ends_with(end))
    })
}

pub(crate) fn reads_dart(changes: &[Change], packages: &BTreeSet<String>) -> bool {
    !packages.is_empty()
        && changes.iter().any(|change| {
            let path = change.path.as_str();
            path.ends_with(".dart")
                || path.rsplit('/').next() == Some("pubspec.yaml")
                || dart_layers::is_settings(path)
        })
}

fn stored_or_run(due: &Run) -> Result<Option<Answer>, CheckError> {
    match stored(due)? {
        None if !due.is_stored_only => run(due).map(Some),
        answer => Ok(answer),
    }
}

fn stored(run: &Run) -> Result<Option<Answer>, CheckError> {
    let (Some(store), Some(key)) = (&run.store, &run.key) else {
        return Ok(None);
    };
    let Lookup::Report(report) = store.lookup(key) else {
        return Ok(None);
    };
    let job = placed(run, &report)?;
    if matches!(job.outcome, Outcome::Invalid(_)) {
        return Ok(None);
    }
    let note = note_of(run.language.job(), &report);
    Ok(Some(Answer::Done {
        job,
        hit: true,
        note,
    }))
}

fn run(run: &Run) -> Result<Answer, CheckError> {
    let (name, tool) = (run.language.job(), run.language.tool());
    let lacks = |said: String, tool: &str| {
        Ok(Answer::Owed {
            name,
            why: Why::NoTool,
            said,
            command: format!("hard-eng tools install {tool}"),
        })
    };
    let program = match supply::program_by(tool, run.proof) {
        Ok(program) => program,
        Err(said) => return lacks(said, tool),
    };
    // React Doctor is a script, so the pinned Bun starts it.
    let bun = match run.language {
        Language::React => match supply::installed_by("bun", run.proof) {
            Ok(bun) => bun,
            Err(said) => return lacks(said, "bun"),
        },
        _ => PathBuf::new(),
    };
    let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
    let unlisted = match run.language {
        Language::Dart => {
            let packages = crate::dart_jobs::folders(run.listed.iter()).0;
            dart_decimate::Unlisted::of(&run.root, &packages)?
        }
        Language::Script | Language::React | Language::DartRules => {
            dart_decimate::Unlisted::default()
        }
    };
    // The base is judged by the present layers too, so a new rule stops no old import.
    let none = BTreeSet::new();
    let of = |language| {
        if run.language == language {
            &run.listed
        } else {
            &none
        }
    };
    let layers = layers::Layers::read(&run.root, of(Language::Script));
    let dart_layers = dart_layers::Layers::read(&run.root, of(Language::Dart));
    let near = match run.language {
        Language::React => react_doctor::near(&run.root, &run.listed, &run.changes),
        _ => BTreeSet::new(),
    };
    let too_large = RefCell::new(Vec::new());
    let read_too = (!near.is_empty()).then(|| json!(near));
    let stated = [layers.setting(), dart_layers.setting(), read_too];
    let stated: String = stated
        .iter()
        .flatten()
        .map(|layers| format!(" {layers}"))
        .collect();
    let unbuilt = RefCell::new(Unbuilt::new());
    let asked = match run.language {
        // The first counts of old findings need all files.
        Language::DartRules if !run.base_files.is_empty() => {
            let files = crate::dart_jobs::Files {
                root: &run.root,
                listed: &run.listed,
                base: &run.base_files,
                changes: &run.changes,
                commit: &run.base,
            };
            crate::dart_jobs::touched(&files, &run.packages)?
        }
        _ => None,
    };
    let judged = booking::run(&run.root, name, BTreeSet::<&str>::new(), |lease| {
        let start = |root: &Path, files: &BTreeSet<String>, starts: &BTreeSet<String>| {
            let is_source = |file: &str| match run.language {
                Language::Script => tsc::is_source(file) && !has_modules_folder(file),
                Language::React => {
                    tsc::is_source(file) && (changed.contains(file) || near.contains(file))
                }
                Language::Dart | Language::DartRules => file.ends_with(".dart"),
            };
            let sources: BTreeSet<String> = files
                .iter()
                .filter(|file| is_source(file))
                .filter(|file| git::is_project_file(root, file))
                .cloned()
                .collect();
            let all: Vec<String> = sources.iter().cloned().collect();
            let generated = Split::of(root, &run.base, &all)?.left.into_iter().collect();
            let output = |command| lease.output(command);
            match run.language {
                Language::Script => {
                    let judged = fallow::marked(
                        &program,
                        root,
                        (&sources, &generated),
                        (&layers, starts),
                        output,
                    )?;
                    Ok(judged.map(|(marked, found)| {
                        // The base is judged in another folder, and only the present one is told.
                        if root == run.root {
                            unbuilt.replace(found);
                        }
                        marked
                    }))
                }
                Language::React => {
                    let mut left = Vec::new();
                    let store = run.store.as_ref();
                    let compiled = store.map(|store| store.compiled(tool, react_doctor::VERSION));
                    let marked = react_doctor::marked(
                        (&bun, &program, compiled.as_deref()),
                        root,
                        (&run.changes, &near),
                        files,
                        (&generated, &mut left),
                        output,
                    );
                    if root == run.root {
                        too_large.replace(left);
                    }
                    marked
                }
                Language::Dart => {
                    let (packages, data) = crate::dart_jobs::folders(files.iter());
                    let is_link = |file: &&String| {
                        file.ends_with(".dart")
                            && !sources.contains(*file)
                            && root.join(file).is_file()
                    };
                    let links = files.iter().filter(is_link).cloned().collect();
                    let sources = dart_decimate::Sources {
                        packages: &packages,
                        data: &data,
                        files: &sources,
                        generated: &generated,
                        links: &links,
                        unlisted: &unlisted,
                        starts,
                        layers: &dart_layers,
                    };
                    dart_decimate::marked(&program, root, &sources, output)
                }
                Language::DartRules => {
                    let sdk = run.sdk.as_deref().unwrap_or(Path::new(""));
                    let sources = dart_lints::Sources {
                        files: &sources,
                        generated: &generated,
                        asked: asked.as_ref(),
                    };
                    dart_lints::marked(&program, root, sdk, &run.lints, &sources, output)
                }
            }
        };
        let now = match start(&run.root, &run.listed, &none)? {
            Ok(now) => now,
            Err(why) => return Ok(Err(why)),
        };
        let waiting = waiting(run, &now)?;
        // What the waiting parts import waits with them. An old part keeps its finding, for it can have lost its last use.
        let is_old = |file: &String| waiting.starts.contains(file) && !waiting.new.contains(file);
        let old_parts = now
            .iter()
            .filter(|(place, _)| is_unused(&place.2) && is_old(&place.0));
        let old_parts: Marked = old_parts
            .map(|(place, mark)| (place.clone(), mark.clone()))
            .collect();
        let judged_again = |mut now: Marked| {
            now.extend(
                old_parts
                    .iter()
                    .map(|(place, mark)| (place.clone(), mark.clone())),
            );
            without(&waiting.new, now)
        };
        let is_more = |place: &Place| is_unused(&place.2) && !waiting.new.contains(&place.0);
        let now = if waiting.starts.is_empty() || !now.keys().any(is_more) {
            without(&waiting.new, now)
        } else {
            match start(&run.root, &run.listed, &waiting.starts)? {
                Ok(now) => judged_again(now),
                Err(why) => return Ok(Err(why)),
            }
        };
        // With no finding there is nothing to compare, so the base needs no checkout.
        let before = if now.is_empty() || run.base_files.is_empty() {
            Some(Marked::new())
        } else {
            at_base(run, &stated, asked.as_ref(), |root, files| {
                start(root, files, &none)
            })?
            .ok()
        };
        let fresh = fresh(run, &now, before.as_ref())?;
        // An old unused file can be one that a text starts, and it can use what the change adds.
        let unused = now.keys().filter(|place| place.2 == UNUSED_FILE);
        let unused: BTreeSet<String> = unused.map(|place| place.0.clone()).collect();
        let by = if unused.is_empty() || fresh.is_empty() {
            BTreeMap::new()
        } else {
            started(&run.root, &run.listed, &unused)
        };
        if by.is_empty() {
            return Ok(Ok((now, fresh, before.is_some(), Vec::new())));
        }
        let starts = by.keys().chain(&waiting.starts).cloned().collect();
        let is_fresh = |file: &str| {
            let mut places = fresh.iter();
            places.any(|place| place.0 == file && place.2 == UNUSED_FILE)
        };
        let told = by.iter().filter(|(file, _)| is_fresh(file));
        let told: Vec<String> = told.map(|(file, by)| format!("{file} (by {by})")).collect();
        // What these files import is used too, so Fallow judges once more with them as a start.
        let now = match start(&run.root, &run.listed, &starts)? {
            Ok(now) => judged_again(now),
            Err(why) => return Ok(Err(why)),
        };
        let fresh = self::fresh(run, &now, before.as_ref())?;
        Ok(Ok((now, fresh, before.is_some(), told)))
    })?;
    let (now, fresh, is_base_read, started) = match judged {
        Ok(judged) => judged,
        Err(why) => return refused(run, why),
    };
    let findings: Vec<Value> = fresh.iter().map(|place| shown(&now, place)).collect();
    let old: Vec<Value> = now
        .keys()
        .filter(|place| !fresh.contains(*place))
        .map(|place| shown(&now, place))
        .collect();
    let layers_changed = match run.language {
        Language::Script => layers::changed(
            &run.root,
            &run.base,
            &run.changes,
            layers::is_settings,
            layers::stated,
        )?,
        Language::Dart => layers::changed(
            &run.root,
            &run.base,
            &run.changes,
            dart_layers::is_settings,
            dart_layers::stated_in,
        )?,
        Language::React | Language::DartRules => Vec::new(),
    };
    let settings = match run.language {
        Language::React => react_doctor::changed_settings(&run.root, &run.base, &run.changes)?,
        _ => Vec::new(),
    };
    let unread = [layers.unread, dart_layers.unread].concat();
    let is_script = |file: &str| {
        run.language == Language::Script && tsc::is_source(file) && !has_modules_folder(file)
    };
    let changed: Vec<String> = run
        .changes
        .iter()
        .filter(|change| is_script(&change.path))
        .filter(|change| run.listed.contains(&change.path))
        .map(|change| change.path.clone())
        .collect();
    let written = Split::of(&run.root, &run.base, &changed)?.left;
    let unbuilt = unbuilt.into_inner();
    let paths = run.changes.iter().map(|change| &change.path);
    let paths = paths.filter(|file| is_script(file) || file.ends_with("package.json"));
    let told: Vec<String> = fallow::of_unbuilt(&run.root, &run.listed, &unbuilt, paths)
        .into_iter()
        .map(|(file, folder)| {
            let entry = unbuilt.get(&folder).map_or("", String::as_str);
            format!("{file} ({}: {entry})", graph::join(&folder, "package.json"))
        })
        .collect();
    let is_present = |file: &&String| run.listed.contains(*file);
    let count = asked.map(|asked| asked.iter().filter(is_present).count());
    let body = json!({ UNBUILT: told, WRITTEN: written, STARTED: started, "old": old.len(), "old_findings": old, "findings": findings, "is_base_read": is_base_read, ASKED: count, LAYERS: layers_changed, UNREAD_LAYERS: unread, SETTINGS: settings, TOO_LARGE: too_large.into_inner() });
    let report = body.to_string();
    Ok(Answer::Done {
        job: placed(run, report.as_bytes())?,
        hit: false,
        note: note_of(name, report.as_bytes()),
    })
}

fn is_unused(rule: &str) -> bool {
    rule == dart_decimate::DEAD_FILE || rule.contains("/unused-") || rule.contains("/unrendered-")
}

/// A design system comes before the pages, so its parts wait for the first page and are not dead.
fn waiting(run: &Run, now: &Marked) -> Result<Waiting, CheckError> {
    let whole = [
        UNUSED_FILE,
        dart_decimate::DEAD_FILE,
        dart_decimate::UNSHOWN,
    ];
    let unused = now.keys().filter(|place| whole.contains(&&*place.2));
    let unused: BTreeSet<String> = unused.map(|place| place.0.clone()).collect();
    if unused.is_empty() {
        return Ok(Waiting::default());
    }
    let before = Before {
        root: &run.root,
        base: &run.base,
        changes: &run.changes,
    };
    design_first::waiting(&before, &unused)
}

fn without(waiting: &BTreeSet<String>, mut now: Marked) -> Marked {
    now.retain(|(file, _, rule), _| !(is_unused(rule) && waiting.contains(file)));
    now
}

/// The findings that the base does not have. `before`: none when the base could not be read.
fn fresh(run: &Run, now: &Marked, before: Option<&Marked>) -> Result<Places, CheckError> {
    let Some(before) = before else {
        // A repair of a base that Fallow cannot read must be able to pass.
        let changed: BTreeSet<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
        let places = now.keys().filter(|place| changed.contains(&*place.0));
        return Ok(places.cloned().collect());
    };
    if run.base_files.is_empty() {
        return Ok(now.keys().cloned().collect());
    }
    Ages::new(&run.root, &run.base, &run.tree, &run.changes)?.fresh(now, before)
}

fn shown(all: &Marked, place: &Place) -> Value {
    let (file, line, rule) = place;
    let words = all.get(place).map(|told| {
        let words: Vec<&str> = told.words.iter().map(String::as_str).collect();
        words.join("; ")
    });
    json!({
        "file": file,
        "line": line.unwrap_or(1),
        "rule": rule,
        "message": words.unwrap_or_default(),
    })
}

fn note_of(name: &str, report: &[u8]) -> Option<String> {
    let body: Value = serde_json::from_slice(report).ok()?;
    let of_files = |key: &str, words: &str| {
        report::listed(&body, key, words).map(|said| format!("{name}: {said}"))
    };
    let changed = of_files(
        LAYERS,
        "this change also changes the layers of the project, so read that part",
    );
    let settings = of_files(
        SETTINGS,
        "this change also changes the settings of React Doctor, so read that part",
    );
    let unread = of_files(
        UNREAD_LAYERS,
        "the layers of this file cannot be read, so no import is judged by them",
    );
    let too_large = of_files(
        TOO_LARGE,
        "React Doctor did not compare all files for copied markup, because one is too large",
    );
    let written = of_files(
        WRITTEN,
        "a tool wrote these changed files, so only their use is judged",
    );
    let started = of_files(
        STARTED,
        "no code uses these files, and they count as used because a text starts them",
    );
    let unbuilt = of_files(
        UNBUILT,
        "a manifest names a built file that no source gives, so it is not known what uses the files of its package, and an unused file or export there can pass",
    );
    let notes: Vec<String> = old_note(name, &body)
        .into_iter()
        .chain(unbuilt)
        .chain(started)
        .chain(written)
        .chain(changed)
        .chain(settings)
        .chain(unread)
        .chain(too_large)
        .collect();
    (!notes.is_empty()).then(|| notes.join("\n"))
}

fn old_note(name: &str, body: &Value) -> Option<String> {
    let old = body.get("old")?.as_u64()?;
    if old > 0 && body.get("is_base_read") == Some(&Value::Bool(false)) {
        return Some(format!(
            "{name}: the base could not be read, so it is not known if findings in files that did not change are old: {old}"
        ));
    }
    let among = match body.get(ASKED).and_then(Value::as_u64) {
        None => String::new(),
        Some(1) => " in the 1 file that this change can touch".to_owned(),
        Some(files) => format!(" in the {files} files that this change can touch"),
    };
    match old {
        0 => None,
        1 => Some(format!("{name}: 1 old finding{among}, the base has it too")),
        old => Some(format!(
            "{name}: {old} old findings{among}, the base has them too"
        )),
    }
}

/// The package lists and the Dart files that Git does not hold. An edit of a listed file changes none of them, so the answer for the base stays.
fn dart_unlisted(run: &Run) -> Result<String, CheckError> {
    let mut found = Vec::new();
    for package in run.packages.iter().map(String::as_str).chain([""]) {
        let list = run.root.join(package).join(dart_decimate::PACKAGE_LIST);
        found.push((package.to_owned(), std::fs::read(list).unwrap_or_default()));
    }
    for file in git::ignored_paths(&run.root, "*.dart")? {
        let bytes = std::fs::read(run.root.join(&file)).unwrap_or_default();
        found.push((file, bytes));
    }
    let named = found.iter().map(|(file, bytes)| (file, sha256_hex(bytes)));
    let named: Vec<_> = named.collect();
    Ok(sha256_hex(format!("{named:?}").as_bytes()))
}

/// React Doctor judges the base only in the changed files, and by the present settings.
fn react_state(run: &Run) -> String {
    let packages = react_doctor::packages(&run.root, run.listed.iter());
    let settings = react_doctor::settings(&run.root, &packages);
    let changed: Vec<&str> = run.changes.iter().map(|one| one.path.as_str()).collect();
    sha256_hex(format!("{changed:?} {settings:?}").as_bytes())
}

/// The findings of the base, from the store when they were asked for before. `asked`: the files of a smaller question.
fn at_base(
    run: &Run,
    layers: &str,
    asked: Option<&BTreeSet<String>>,
    start: impl Fn(&Path, &BTreeSet<String>) -> Result<Result<Marked, String>, CheckError>,
) -> Result<Result<Marked, String>, CheckError> {
    let unlisted = match run.language {
        Language::Script => String::new(),
        Language::React => react_state(run),
        Language::Dart | Language::DartRules => dart_unlisted(run)?,
    };
    let key = run.installed.as_ref().map(|installed| {
        let build = env!("PROGRAM_BUILD");
        let name = run.language.job();
        let lints = &run.lints;
        sha256_hex(
            format!(
                "{name} of a base 2 {build} {} {installed} {unlisted} {lints:?}{layers}",
                run.base
            )
            .as_bytes(),
        )
    });
    let known = |key: &Option<String>| {
        let Lookup::Report(report) = run.store.as_ref()?.lookup(key.as_ref()?) else {
            return None;
        };
        let before = serde_json::from_slice::<Vec<_>>(&report).ok()?;
        Some(before.into_iter().collect::<Marked>())
    };
    if let Some(mut before) = known(&key) {
        let is_asked =
            |file: &str| !file.ends_with(".dart") || asked.is_none_or(|asked| asked.contains(file));
        before.retain(|place, _| is_asked(&place.0));
        return Ok(Ok(before));
    }
    let key = match asked {
        Some(asked) => key.map(|key| sha256_hex(format!("{key} {asked:?}").as_bytes())),
        None => key,
    };
    if asked.is_some()
        && let Some(before) = known(&key)
    {
        return Ok(Ok(before));
    }
    let folder = TempFolder::create("hard-eng-base")?;
    let checkout = DetachedCheckout::new(&run.root, &folder.path().join("tree"), &run.base)?;
    let root = checkout.path().join(git::prefix(&run.root)?);
    for package in run.packages.iter().map(String::as_str).chain([""]) {
        let (from, to) = (run.root.join(package), root.join(package));
        if to.is_dir() {
            match run.language {
                Language::Script | Language::React => {
                    link_modules(&from.join(MODULES), &to.join(MODULES))?;
                }
                Language::Dart | Language::DartRules => {
                    dart_decimate::link_packages(&run.root, &root, package)?;
                }
            }
        }
    }
    if run.language == Language::React {
        let packages = react_doctor::packages(&run.root, run.listed.iter());
        react_doctor::copy_settings(&run.root, &root, &packages)?;
    }
    if run.language == Language::DartRules {
        dart_lints::copy_unlisted(&run.root, &root, &run.lints)?;
    }
    let files = run.base_files.iter().cloned().collect();
    let before = match start(&root, &files)? {
        Ok(before) => before,
        Err(why) => return Ok(Err(why)),
    };
    if let (Some(store), Some(key)) = (&run.store, &key) {
        let all: Vec<_> = before.iter().collect();
        if let Ok(report) = serde_json::to_vec(&all) {
            let _ = store.save_report(key, &report);
        }
    }
    Ok(Ok(before))
}

/// The installed packages of the project, in the checkout of the base or in a copy. A link between two packages of
/// the project keeps its text, so there it leads to the package of the base.
pub(crate) fn link_modules(from: &Path, to: &Path) -> Result<(), CheckError> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io(error)),
    };
    if fs::symlink_metadata(to).is_ok() {
        return Ok(());
    }
    fs::create_dir(to).map_err(io)?;
    for entry in entries {
        let entry = entry.map_err(io)?;
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().map_err(io)?.is_symlink() {
            symlink(fs::read_link(&path).map_err(io)?, &target).map_err(io)?;
        } else if entry.file_name().as_encoded_bytes().starts_with(b"@") {
            link_modules(&path, &target)?;
        } else {
            symlink(&path, &target).map_err(io)?;
        }
    }
    Ok(())
}

fn placed(run: &Run, report: &[u8]) -> Result<Job, CheckError> {
    let name = run.language.job();
    work::placed_job(
        run.dir.join(format!("{name}.evidence.json")),
        name,
        &[("old", JsonType::Number), ("old_findings", JsonType::Array)],
        report,
        identity(&run.root, name, &[sha256_hex(report)], &[]),
    )
}

/// A job with no answer that can be trusted.
fn refused(run: &Run, why: String) -> Result<Answer, CheckError> {
    let name = run.language.job();
    let evidence = run.dir.join(format!("{name}.evidence.json"));
    Ok(Answer::Done {
        job: work::refused_job(&run.root, name, evidence, why)?,
        hit: false,
        note: None,
    })
}
