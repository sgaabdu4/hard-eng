//! The job `dead-code` of `check`: unused code, copies and complexity that the base does not have.

use crate::booking;
use crate::dart_decimate;
use crate::dart_layers;
use crate::dart_lints;
use crate::fallow::{self, Marked, Place};
use crate::git::{self, Change, DetachedCheckout};
use crate::jobs;
use crate::layers;
use crate::owed::Why;
use crate::own_format::Split;
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Outcome};
use crate::store::{Lookup, Store};
use crate::supply::{self, Answer};
use crate::tools::{Proof, sha256_hex};
use crate::tsc;
use crate::work::{CheckError, Job, TempFolder, has_modules_folder, identity, io};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

/// The languages, each with its own tool and its own job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Language {
    Script,
    Dart,
    DartRules,
}

impl Language {
    pub(crate) fn job(self) -> &'static str {
        match self {
            Self::Script => jobs::DEAD_CODE,
            Self::Dart => jobs::DART_DEAD_CODE,
            Self::DartRules => jobs::DART_LINT,
        }
    }

    fn tool(self) -> &'static str {
        match self {
            Self::Script => "fallow",
            Self::Dart => "dart-decimate",
            Self::DartRules => dart_lints::TOOL,
        }
    }
}

/// The settings files whose layers the change also changes.
const LAYERS: &str = "changed_layers";
/// The settings files whose layers are not read.
const UNREAD_LAYERS: &str = "unread_layers";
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

/// The job beside the other ones. It is never left behind: the end of the value waits for it.
pub(crate) struct Beside(Option<JoinHandle<Result<Option<Answer>, CheckError>>>);

impl Beside {
    pub(crate) fn start(due: Run) -> Beside {
        Beside(Some(std::thread::spawn(move || stored_or_run(&due))))
    }

    pub(crate) fn answer(mut self) -> Result<Option<Answer>, CheckError> {
        let failed = |_| CheckError("the job for dead code stopped".to_owned());
        let job = self.0.take();
        job.map_or(Ok(None), |job| job.join().map_err(failed)?)
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            let _ = job.join();
        }
    }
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
    let program = match supply::program_by(tool, run.proof) {
        Ok(program) => program,
        Err(said) => {
            return Ok(Answer::Owed {
                name,
                why: Why::NoTool,
                said,
                command: format!("hard-eng tools install {tool}"),
            });
        }
    };
    let unlisted = match run.language {
        Language::Dart => {
            let packages = crate::dart_jobs::folders(run.listed.iter()).0;
            dart_decimate::Unlisted::of(&run.root, &packages)?
        }
        Language::Script | Language::DartRules => dart_decimate::Unlisted::default(),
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
    let stated = [layers.setting(), dart_layers.setting()];
    let stated: String = stated
        .iter()
        .flatten()
        .map(|layers| format!(" {layers}"))
        .collect();
    let judged = booking::run(&run.root, name, BTreeSet::<&str>::new(), |lease| {
        let start = |root: &Path, files: &BTreeSet<String>| {
            let is_source = |file: &str| match run.language {
                Language::Script => tsc::is_source(file) && !has_modules_folder(file),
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
                    fallow::marked(&program, root, (&sources, &generated), &layers, output)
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
                        layers: &dart_layers,
                    };
                    dart_decimate::marked(&program, root, &sources, output)
                }
                Language::DartRules => {
                    let sdk = run.sdk.as_deref().unwrap_or(Path::new(""));
                    dart_lints::marked(
                        &program, root, sdk, &run.lints, &sources, &generated, output,
                    )
                }
            }
        };
        let now = match start(&run.root, &run.listed)? {
            Ok(now) => now,
            Err(why) => return Ok(Err(why)),
        };
        // With no finding there is nothing to compare, so the base needs no checkout.
        if now.is_empty() || run.base_files.is_empty() {
            let fresh = now.keys().cloned().collect();
            return Ok(Ok((now, fresh, true)));
        }
        let Ok(before) = at_base(run, &stated, start)? else {
            // A repair of a base that Fallow cannot read must be able to pass.
            let changed: BTreeSet<&str> = run
                .changes
                .iter()
                .map(|change| change.path.as_str())
                .collect();
            let fresh = now.keys().filter(|place| changed.contains(&*place.0));
            let fresh = fresh.cloned().collect();
            return Ok(Ok((now, fresh, false)));
        };
        let files: BTreeSet<&str> = now.keys().map(|place| place.0.as_str()).collect();
        let moved = if run.changes.iter().any(|change| change.deleted) {
            git::renamed(&run.root, &run.base, &run.tree, &files)?
        } else {
            BTreeMap::new()
        };
        let from = |file: &str| moved.get(file).map_or(file, |(from, _)| from).to_owned();
        let mut texts: BTreeMap<String, [String; 2]> = BTreeMap::new();
        let more = |file: &str, copy: &str| {
            if !texts.contains_key(file) {
                let old = git::file_at(&run.root, &run.base, &from(file))?;
                let both = [old, git::read_project_file(&run.root, file)];
                texts.insert(file.to_owned(), both.map(plain));
            }
            let [old, new] = &texts[file];
            let count = |text: &str| text.matches(copy).count();
            Ok(match count(new) {
                // The tool shows it in another form, so nothing proves that it is old.
                0 => usize::MAX,
                now => now.saturating_sub(count(old)),
            })
        };
        let fresh = fallow::fresh(&now, &before, from, more)?;
        Ok(Ok((now, fresh, true)))
    })?;
    let (now, fresh, is_base_read) = match judged {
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
        Language::Script => layers::changed(&run.root, &run.base, &run.changes)?,
        Language::Dart => dart_layers::changed(&run.root, &run.base, &run.changes)?,
        Language::DartRules => Vec::new(),
    };
    let unread = [layers.unread, dart_layers.unread].concat();
    let body = json!({ "old": old.len(), "old_findings": old, "findings": findings, "is_base_read": is_base_read, LAYERS: layers_changed, UNREAD_LAYERS: unread });
    let report = body.to_string();
    Ok(Answer::Done {
        job: placed(run, report.as_bytes())?,
        hit: false,
        note: note_of(name, report.as_bytes()),
    })
}

fn plain(bytes: Option<Vec<u8>>) -> String {
    let text = bytes.and_then(|bytes| String::from_utf8(bytes).ok());
    text.map_or(String::new(), |text| fallow::plain(&text))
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
        let files = body.get(key).and_then(Value::as_array);
        let files: Vec<&str> = files
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        (!files.is_empty()).then(|| format!("{name}: {words}: {}", files.join(", ")))
    };
    let changed = of_files(
        LAYERS,
        "this change also changes the layers of the project, so read that part",
    );
    let unread = of_files(
        UNREAD_LAYERS,
        "the layers of this file cannot be read, so no import is judged by them",
    );
    let notes: Vec<String> = old_note(name, &body)
        .into_iter()
        .chain(changed)
        .chain(unread)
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
    match old {
        0 => None,
        1 => Some(format!("{name}: 1 old finding, the base has it too")),
        old => Some(format!("{name}: {old} old findings, the base has them too")),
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

/// The findings of the base, from the store when they were asked for before.
fn at_base(
    run: &Run,
    layers: &str,
    start: impl Fn(&Path, &BTreeSet<String>) -> Result<Result<Marked, String>, CheckError>,
) -> Result<Result<Marked, String>, CheckError> {
    let unlisted = match run.language {
        Language::Script => String::new(),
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
    if let (Some(store), Some(key)) = (&run.store, &key)
        && let Lookup::Report(report) = store.lookup(key)
        && let Ok(before) = serde_json::from_slice::<Vec<_>>(&report)
    {
        return Ok(Ok(before.into_iter().collect()));
    }
    let folder = TempFolder::create("hard-eng-base")?;
    let checkout = DetachedCheckout::new(&run.root, &folder.path().join("tree"), &run.base)?;
    let root = checkout.path().join(git::prefix(&run.root)?);
    for package in run.packages.iter().map(String::as_str).chain([""]) {
        let (from, to) = (run.root.join(package), root.join(package));
        if to.is_dir() {
            match run.language {
                Language::Script => link_modules(&from.join(MODULES), &to.join(MODULES))?,
                Language::Dart | Language::DartRules => {
                    dart_decimate::link_packages(&run.root, &root, package)?;
                }
            }
        }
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

/// The installed packages of the project, in the checkout of the base. A link between two packages of
/// the project keeps its text, so there it leads to the package of the base.
fn link_modules(from: &Path, to: &Path) -> Result<(), CheckError> {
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
    let evidence = run.dir.join(format!("{name}.evidence.json"));
    fs::write(&evidence, report).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![
            ("old".into(), JsonType::Number),
            ("old_findings".into(), JsonType::Array),
        ],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    Ok(Job {
        name,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(&run.root, name, &[sha256_hex(report)], &[]),
        evidence,
    })
}

/// A job with no answer that can be trusted.
fn refused(run: &Run, why: String) -> Result<Answer, CheckError> {
    let name = run.language.job();
    let evidence = run.dir.join(format!("{name}.evidence.json"));
    fs::write(&evidence, json!({ "refused": why }).to_string()).map_err(io)?;
    let job = Job {
        name,
        inputs: identity(&run.root, name, std::slice::from_ref(&why), &[]),
        outcome: Outcome::Invalid(why),
        skipped: false,
        evidence,
    };
    Ok(Answer::Done {
        job,
        hit: false,
        note: None,
    })
}
