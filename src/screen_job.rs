//! The job `screens`: a page that a change can alter does not pass before both apps were compared in a browser.

use crate::booking::Hashing;
use crate::check::escaped_output;
use crate::git::TreeHasher;
use crate::jobs;
use crate::owed::Why;
use crate::project::{FILE, Project, ScreenApp};
use crate::record::Evidence;
use crate::report::{Location, Outcome};
use crate::screen_frame::LEFT_OUT;
use crate::screen_owed::{self, Before};
use crate::screen_run::UNPROVED;
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::unjudged::START;
use crate::work::{CheckError, Job, Loaded, RunLedger, Stamp, describe, io, write_record_with};
use crate::{git, graph};
use serde::{Deserialize, Serialize};
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

const EVIDENCE: &str = "screens.txt";
/// The lines of `screen` that pass and still say what no picture shows.
const OPEN: [&str; 2] = ["screen: not judged: ", UNPROVED];

/// The entries of `hard-eng.json` whose app has a page that the change can alter.
pub(crate) struct Due {
    entries: Vec<Entry>,
    key: String,
}

#[derive(Debug)]
struct Entry {
    now: ScreenApp,
    /// The entry of the base, when it starts the app with other words.
    before: Option<ScreenApp>,
}

impl Entry {
    fn starts(&self) -> [Vec<&str>; 2] {
        [self.before.as_ref().unwrap_or(&self.now), &self.now].map(ScreenApp::starts)
    }
}

/// What the job adds to the answer of `verify`.
#[derive(Default)]
pub(crate) struct Told {
    pub(crate) jobs: usize,
    pub(crate) findings: Vec<String>,
    pub(crate) notes: Vec<String>,
}

/// What a change can alter in one app. It follows from the files, the base and this program, so the store keeps it.
#[derive(Deserialize, Serialize)]
struct Reach {
    is_due: bool,
    pages: usize,
    first: Option<(String, String)>,
}

/// The look of one run of `verify` at the apps of a change.
pub(crate) struct Look<'a> {
    loaded: &'a Loaded,
    tree: &'a str,
    store: Option<Store>,
    /// The answers that the store does not have. A run whose settings are refused stores none.
    fresh: RefCell<Vec<(String, Vec<u8>)>>,
    before: Before,
    around: OnceCell<String>,
}

pub(crate) fn is_due(loaded: &Loaded) -> Result<bool, CheckError> {
    Ok(!Look::new(loaded, "", None).entries()?.is_empty())
}

/// Whether the job is due though no file of the project changed: a page can use a changed file beside its folder.
pub(crate) fn is_due_alone(loaded: &Loaded) -> Result<bool, CheckError> {
    Ok(loaded.changes.is_empty()
        && !configured(&loaded.root)?.is_empty()
        && !git::prefix(&loaded.root)?.is_empty()
        && is_due(loaded)?)
}

fn configured(root: &Path) -> Result<Vec<ScreenApp>, CheckError> {
    Project::screen_apps(root).map_err(|error| CheckError(error.to_string()))
}

impl<'a> Look<'a> {
    pub(crate) fn new(loaded: &'a Loaded, tree: &'a str, store: Option<Store>) -> Self {
        Self {
            loaded,
            tree,
            store,
            fresh: RefCell::default(),
            before: Before::new(),
            around: OnceCell::new(),
        }
    }

    /// The files of the whole repository when the project is a folder in it, because a page can use a file beside that folder.
    fn around(&self) -> Result<&str, CheckError> {
        if let Some(found) = self.around.get() {
            return Ok(found);
        }
        let root = &self.loaded.root;
        let found = if git::prefix(root)?.is_empty() {
            String::new()
        } else {
            TreeHasher::new(&git::repository(root)?).hash()?
        };
        Ok(self.around.get_or_init(|| found))
    }

    fn reach(&self, app: &str, starts: [&[&str]; 2]) -> Result<Reach, CheckError> {
        let loaded = self.loaded;
        let project = git::prefix(&loaded.root)?;
        let started = format!("{starts:?}");
        let parts = [
            "reach",
            env!("PROGRAM_BUILD"),
            self.tree,
            &project,
            self.around()?,
            &loaded.base,
            app,
            &started,
        ];
        let key = sha256_hex(format!("{parts:?}").as_bytes());
        if let Some(store) = &self.store
            && let Lookup::Report(bytes) = store.lookup(&key)
            && let Ok(reach) = serde_json::from_slice(&bytes)
        {
            return Ok(reach);
        }
        let owed = screen_owed::owed_since(&loaded.root, &loaded.base, app, starts, &self.before)?;
        let reach = Reach {
            is_due: !owed.pages.is_empty() || owed.all.is_some(),
            pages: owed.pages.len(),
            first: owed
                .pages
                .into_iter()
                .next()
                .map(|page| (page.route, page.because)),
        };
        if let Ok(bytes) = serde_json::to_vec(&reach) {
            self.fresh.borrow_mut().push((key, bytes));
        }
        Ok(reach)
    }

    fn entries(&self) -> Result<Vec<Entry>, CheckError> {
        let loaded = self.loaded;
        let named = configured(&loaded.root)?;
        let is_changed = loaded.changes.iter().any(|change| change.path == FILE);
        let old = if is_changed && !named.is_empty() {
            Project::screen_apps_at(&loaded.root, &loaded.base)
                .map_err(|error| CheckError(error.to_string()))?
        } else {
            Vec::new()
        };
        let mut due = Vec::new();
        for now in named {
            let other = |old: &&ScreenApp| old.app == now.app && old.commands() != now.commands();
            let before = old.iter().find(other).cloned();
            let entry = Entry { now, before };
            let [before, now] = entry.starts();
            let reach = self.reach(&entry.now.app, [&before, &now]).map_err(|error| {
                CheckError(format!(
                    "{error}. Next step: correct the entry {} of screens.apps in hard-eng.json.",
                    entry.now.app
                ))
            })?;
            if reach.is_due {
                due.push(entry);
            }
        }
        Ok(due)
    }

    pub(crate) fn due(&self) -> Result<Option<Due>, CheckError> {
        let entries = self.entries()?;
        if entries.is_empty() {
            return Ok(None);
        }
        let parts = [
            jobs::SCREENS,
            env!("PROGRAM_BUILD"),
            self.tree,
            &git::prefix(&self.loaded.root)?,
            self.around()?,
            &self.loaded.base,
            &format!("{entries:?}"),
        ];
        let key = sha256_hex(format!("{parts:?}").as_bytes());
        Ok(Some(Due { entries, key }))
    }

    /// Runs the check when it is due, writes its record and tells the ledger. A refused result counts for nothing, so then no browser starts.
    pub(crate) fn settle(
        &self,
        due: Option<Due>,
        stamp: &Stamp<'_>,
        ledger: &mut RunLedger,
        is_refused: bool,
    ) -> Result<Told, CheckError> {
        let loaded = self.loaded;
        let mut told = Told {
            notes: self.unnamed()?,
            ..Told::default()
        };
        if is_refused {
            return Ok(told);
        }
        if let Some(store) = &self.store {
            for (key, bytes) in self.fresh.take() {
                // An answer that cannot be kept is worked out again by the next run.
                let _ = store.save_report(&key, &bytes);
            }
        }
        let Some(due) = due else {
            return Ok(told);
        };
        let Some((job, is_stored)) = due.run(loaded, stamp, self.store.as_ref())? else {
            let base = git::shell_word(Path::new(&loaded.asked_base));
            let step = format!("hard-eng verify --base {base} after a commit of every change");
            ledger.owes(jobs::SCREENS, Why::NotCommitted, step);
            return Ok(told);
        };
        let path = git::shown(&job.evidence);
        let evidence = if is_stored {
            Evidence::StoreHit {
                path,
                key: job.inputs.clone(),
            }
        } else {
            Evidence::ToolReport { path }
        };
        let record = write_record_with(stamp, &job, evidence)?;
        ledger.note_failure(&job);
        ledger.ran(&job, record);
        told.jobs = 1;
        told.findings = describe(&job);
        let text = fs::read(&job.evidence).map_err(io)?;
        told.notes.extend(open_lines(&escaped_output(&text)));
        Ok(told)
    }

    /// One line for each changed web app that no entry names, so that its pages do not pass in silence.
    fn unnamed(&self) -> Result<Vec<String>, CheckError> {
        let loaded = self.loaded;
        let named: BTreeSet<String> = configured(&loaded.root)?
            .into_iter()
            .map(|entry| entry.app)
            .collect();
        let mut folders: BTreeSet<&str> = loaded.pick.packages();
        for change in &loaded.changes {
            // An app can lie outside the workspaces, and a folder of plain pages has no package.
            for file in ["package.json", "index.html"] {
                let above = Path::new(&change.path).ancestors().skip(1);
                let above = above.filter_map(Path::to_str);
                folders.extend(above.into_iter().find(|dir| {
                    let at = if dir.is_empty() {
                        file.into()
                    } else {
                        format!("{dir}/{file}")
                    };
                    loaded.listed.contains(&at)
                }));
            }
        }
        if !loaded.has_package {
            let is_in = |path: &str| {
                let mut above = Path::new(path).ancestors().skip(1);
                above.any(|dir| folders.iter().any(|folder| Path::new(folder) == dir))
                    || named.iter().any(|app| Path::new(path).starts_with(app))
            };
            if !loaded.changes.iter().all(|change| is_in(&change.path)) {
                folders.insert(graph::ONE_PACKAGE);
            }
        }
        let mut lines = Vec::new();
        for folder in folders {
            let app = if folder.is_empty() { "." } else { folder };
            if named.contains(app) {
                continue;
            }
            let Some(unnamed) = screen_owed::web_app(&loaded.root, folder, &loaded.listed) else {
                continue;
            };
            // A line that never blocks cannot stop the run either.
            let what = match (self.reach(app, [&[], &[]]), unnamed) {
                (Err(error), _) => format!("and its pages cannot be read: {error}"),
                (Ok(Reach { is_due: false, .. }), _) => continue,
                (Ok(_), Some(reason)) => format!("and its pages cannot be named: {reason}"),
                (Ok(Reach { first, pages, .. }), None) => {
                    let Some((route, because)) = first else {
                        continue;
                    };
                    let word = if pages == 1 { "page" } else { "pages" };
                    format!(
                        "{pages} {word} can show this change, first {route} because of {because}"
                    )
                }
            };
            lines.push(format!(
                "{START}screens: hard-eng.json has no entry in screens.apps for the app {app}, {what}"
            ));
        }
        Ok(lines)
    }
}

/// The command that starts both states of one app and compares their pages.
fn started(
    program: &Path,
    loaded: &Loaded,
    entry: &ScreenApp,
    before: Option<&ScreenApp>,
) -> Command {
    let mut command = Command::new(program);
    command.arg("screen").arg("--root").arg(&loaded.root);
    command.args(["--from", &loaded.asked_base]);
    if entry.app != "." {
        command.args(["--app", &entry.app]);
    }
    if let Some([build, start]) = before.map(ScreenApp::commands) {
        for (flag, words) in [("--base-start", start), ("--base-build", build)] {
            command.args(words.into_iter().flat_map(|words| [flag, words]));
        }
    }
    command.args(&entry.words);
    command
}

/// Each app with a page that the change can alter, and its command.
pub(crate) fn commands(loaded: &Loaded) -> Result<Vec<(String, Command)>, CheckError> {
    let program = std::env::current_exe().map_err(io)?;
    let due = Look::new(loaded, "", None).entries()?;
    let one = |Entry { now, before }: &Entry| {
        let command = started(&program, loaded, now, before.as_ref());
        (now.app.clone(), command)
    };
    Ok(due.iter().map(one).collect())
}

impl Due {
    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// The values of the settings and the files of `--data` change what the apps show, and a record can go to a host that has other ones. So they are only in this key. A folder of data has none, and neither has an app that is not closed: what it shows can change with no file.
    fn stored_under(&self, root: &Path) -> Option<String> {
        let mut parts = vec![self.key.clone()];
        for Entry { now: entry, .. } in &self.entries {
            if !entry.words.iter().any(|word| word == "--closed") {
                return None;
            }
            let names = entry.after("--setting", 1);
            for name in names.chain(entry.after("--fill-secret", 2)) {
                let value = std::env::var_os(name).unwrap_or_default();
                parts.push(sha256_hex(value.as_encoded_bytes()));
            }
            for path in entry.after("--data", 1) {
                parts.push(sha256_hex(&fs::read(root.join(path)).ok()?));
            }
        }
        Some(sha256_hex(format!("{parts:?}").as_bytes()))
    }

    /// The result, and whether it comes from the store. None: both apps start from commits, so an edited working tree waits for its commit.
    fn run(
        &self,
        loaded: &Loaded,
        stamp: &Stamp<'_>,
        store: Option<&Store>,
    ) -> Result<Option<(Job, bool)>, CheckError> {
        let evidence = stamp.dir.join(EVIDENCE);
        let job = |outcome| Job {
            name: jobs::SCREENS,
            outcome,
            skipped: false,
            evidence: evidence.clone(),
            inputs: self.key.clone(),
        };
        let kept = store.zip(self.stored_under(&loaded.root));
        if let Some((store, under)) = &kept
            && let Lookup::Report(bytes) = store.lookup(under)
        {
            fs::write(&evidence, &bytes).map_err(io)?;
            return Ok(Some((job(Outcome::Pass), true)));
        }
        let head = git::resolve(&loaded.root, "HEAD")?;
        if git::tree_of(&loaded.root, &head)? != stamp.tree {
            return Ok(None);
        }
        let of_head = format!("the head commit {head} ");
        // A stop signal waits until both apps and the browsers of `screen` have ended.
        let _until_ended = Hashing::begin().map_err(io)?;
        let program = std::env::current_exe().map_err(io)?;
        let (mut text, mut places, mut stops) = (String::new(), Vec::new(), Vec::new());
        for Entry { now: entry, before } in &self.entries {
            let command = started(&program, loaded, entry, before.as_ref());
            let out = Hashing::output(command).map_err(io)?;
            let said = [&out.stdout, &out.stderr].map(|part| escaped_output(part));
            let [told, wrong] = &said;
            text.push_str(&format!("app {}\n{told}{wrong}", entry.app));
            if !told.contains(&of_head) && (out.status.success() || !wrong.contains("hard-eng: ")) {
                stops.push(format!(
                    "{}: HEAD moved while the job ran, so another commit was compared. Next step: run hard-eng verify again",
                    entry.app
                ));
                continue;
            }
            if out.status.success() {
                continue;
            }
            let before = places.len();
            places.extend(
                wrong
                    .lines()
                    .filter_map(|line| line.strip_prefix("new: "))
                    .map(|line| Location {
                        file: entry.app.clone(),
                        line: None,
                        rule: None,
                        message: Some(line.to_owned()),
                    }),
            );
            if places.len() == before || wrong.contains("hard-eng: ") {
                let lines: Vec<&str> = wrong
                    .lines()
                    .filter(|line| !line.starts_with("new: ") && !line.starts_with("usage: "))
                    .collect();
                stops.push(format!("{}: {}", entry.app, lines.join(" ")));
            }
        }
        fs::write(&evidence, &text).map_err(io)?;
        let outcome = if !stops.is_empty() {
            Outcome::Invalid(stops.join("; "))
        } else if places.is_empty() {
            Outcome::Pass
        } else {
            Outcome::Findings {
                count: places.len(),
                locations: places,
            }
        };
        // A yes counts on its branch and until a later no, and neither is in the key.
        let has_yes = text.lines().any(|line| line.starts_with(LEFT_OUT));
        if let (Some((store, under)), Outcome::Pass, false) = (&kept, &outcome, has_yes) {
            store.save_report(under, text.as_bytes())?;
        }
        Ok(Some((job(outcome), false)))
    }
}

fn open_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| OPEN.iter().find_map(|open| line.strip_prefix(open)))
        .map(|line| format!("{START}screens: {line}"))
        .collect()
}
