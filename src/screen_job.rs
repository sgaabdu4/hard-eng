//! The job `screens`: a page that a change can alter does not pass before both apps were compared in a browser.

use crate::booking::Beside;
use crate::git::TreeHasher;
use crate::git::escaped;
use crate::jobs;
use crate::owed::Why;
use crate::project::{FILE, Project, ScreenApp};
use crate::report::{Location, Outcome};
use crate::screen_frame::LEFT_OUT;
use crate::screen_owed::{self, Before};
use crate::screen_run::{SIGN_IN_WORDS, UNPROVED};
use crate::store::{Lookup, Store};
use crate::tools::sha256_hex;
use crate::unjudged::START;
use crate::work::{CheckError, Job, Loaded, RunLedger, Stamp, describe, io, write_record};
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
    /// One changed file of each app that needs an entry first, and what to do.
    unnamed: Vec<(String, String)>,
    key: String,
}

#[derive(Debug)]
struct Entry {
    now: ScreenApp,
    /// The entry of the base, when it starts the app with other words.
    before: Option<ScreenApp>,
}

/// What is told of the changed screens that no browser shows.
pub(crate) fn unseen(native: &[&str]) -> Option<String> {
    let first = native.first()?;
    let count = native.len();
    let word = if count == 1 {
        "screen file"
    } else {
        "screen files"
    };
    Some(format!(
        "{count} changed {word} of a phone app, first {first}: no check looks at them there. Next step: run the changed flow in the real app on a simulator with test data. Try the smallest phone with the largest text, a hard stop, and two quick taps. Read the screen as text first, and use a picture only to judge the look. Make a test of each fault, and say what was not checked. agent-device can drive it, `agent-device doctor` shows what is missing, and a real phone needs the yes of the person"
    ))
}

impl Entry {
    fn starts(&self) -> [Vec<&str>; 2] {
        [self.before.as_ref().unwrap_or(&self.now), &self.now].map(ScreenApp::starts)
    }
}

/// What is known before the tests, and the `screen` runs that work beside them.
pub(crate) enum Begun {
    /// Nothing starts, because an app has no entry.
    Unnamed,
    Stored(Vec<u8>),
    /// Both apps start from commits, so an edited working tree waits for its commit.
    NotCommitted,
    Running {
        head: String,
        /// Where the store keeps a pass.
        under: Option<String>,
        runs: Beside,
    },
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
    drawn: Option<String>,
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
    unnamed: OnceCell<Unnamed>,
}

/// The changed web apps that no entry names.
#[derive(Default)]
struct Unnamed {
    lines: Vec<String>,
    stops: Vec<(String, String)>,
}

pub(crate) fn is_due(loaded: &Loaded) -> Result<bool, CheckError> {
    let look = Look::new(loaded, "", None);
    Ok(!look.entries()?.is_empty() || !look.unnamed()?.stops.is_empty())
}

pub(crate) fn names_an_app(root: &Path) -> Result<bool, CheckError> {
    Ok(!configured(root)?.is_empty())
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
            unnamed: OnceCell::new(),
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
            drawn: owed.drawn,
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
        for now in named.into_iter().filter(|entry| entry.none.is_none()) {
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
        let unnamed = self.unnamed()?.stops.clone();
        if entries.is_empty() && unnamed.is_empty() {
            return Ok(None);
        }
        let parts = [
            jobs::SCREENS,
            env!("PROGRAM_BUILD"),
            self.tree,
            &git::prefix(&self.loaded.root)?,
            self.around()?,
            &self.loaded.base,
            &format!("{entries:?} {unnamed:?}"),
        ];
        let key = sha256_hex(format!("{parts:?}").as_bytes());
        Ok(Some(Due {
            entries,
            unnamed,
            key,
        }))
    }

    /// Starts the apps and their browsers.
    pub(crate) fn begin(&self, due: &Due) -> Result<Begun, CheckError> {
        due.begin(self.loaded, self.tree, self.store.as_ref())
    }

    /// The check that is due and has begun.
    pub(crate) fn begun(&self) -> Result<Option<(Due, Begun)>, CheckError> {
        let Some(due) = self.due()? else {
            return Ok(None);
        };
        let begun = self.begin(&due)?;
        Ok(Some((due, begun)))
    }

    /// Waits for the check when it is due, writes its record and tells the ledger. A refused result counts for nothing, so then the runs stop.
    pub(crate) fn settle(
        &self,
        due: Option<(Due, Begun)>,
        stamp: &Stamp<'_>,
        ledger: &mut RunLedger,
        is_refused: bool,
    ) -> Result<Told, CheckError> {
        let loaded = self.loaded;
        let mut told = Told {
            notes: self.unnamed()?.lines.clone(),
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
        let Some((due, begun)) = due else {
            return Ok(told);
        };
        let Some((job, is_stored)) = due.end(begun, stamp, self.store.as_ref())? else {
            let base = git::shell_word(Path::new(&loaded.asked_base));
            let step = format!("hard-eng verify --base {base} after a commit of every change");
            ledger.owes(jobs::SCREENS, Why::NotCommitted, step);
            return Ok(told);
        };
        let record = write_record(stamp, &job, is_stored)?;
        ledger.note_failure(&job);
        ledger.ran(&job, record);
        told.jobs = 1;
        told.findings = describe(&job);
        let text = fs::read(&job.evidence).map_err(io)?;
        let mut lines = open_lines(&escaped(&text));
        lines.retain(|line| !line.ends_with(screen_owed::NATIVE));
        told.notes.extend(lines);
        Ok(told)
    }

    fn unnamed(&self) -> Result<&Unnamed, CheckError> {
        if let Some(found) = self.unnamed.get() {
            return Ok(found);
        }
        let found = self.look_for_unnamed()?;
        Ok(self.unnamed.get_or_init(|| found))
    }

    /// One line for each changed screen that nothing looks at, so that it does not pass in silence. A changed screen of a web app stops when the entry that it needs can be written down.
    fn look_for_unnamed(&self) -> Result<Unnamed, CheckError> {
        let loaded = self.loaded;
        let mut found = Unnamed::default();
        let entries = configured(&loaded.root)?;
        let kept = loaded.changes.iter().filter(|change| !change.deleted);
        let paths = kept.map(|change| change.path.as_str());
        let mut native = screen_owed::native_screens(&loaded.root, paths);
        native.extend(in_a_phone_app(loaded));
        let unseen = unseen(&native).map(|unseen| format!("{START}screens: {unseen}"));
        found.lines.extend(unseen);
        let named: BTreeSet<String> = entries.iter().map(|entry| entry.app.clone()).collect();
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
            let mut paths = loaded.changes.iter().map(|change| change.path.as_str());
            if !paths.all(|path| path == FILE || is_in(path)) {
                folders.insert(graph::ONE_PACKAGE);
            }
        }
        for folder in folders {
            let app = if folder.is_empty() { "." } else { folder };
            let reason = entries.iter().find(|entry| entry.app == app);
            let reason = reason.and_then(|entry| entry.none.as_ref());
            if named.contains(app) && reason.is_none() {
                continue;
            }
            let Some(unnamed) = screen_owed::web_app(&loaded.root, folder, &loaded.listed) else {
                continue;
            };
            // A line that never blocks cannot stop the run either.
            let reach = self.reach(app, [&[], &[]]);
            if let Some(reason) = reason {
                if !matches!(reach, Ok(Reach { is_due: false, .. })) {
                    found.lines.push(format!(
                        "{START}screens: the entry of the app {app} in screens.apps turns the check off: {reason}"
                    ));
                }
                continue;
            }
            if let Ok(Reach {
                is_due: true,
                drawn: Some(drawn),
                ..
            }) = &reach
                && let Some(words) =
                    screen_owed::entry_words(&loaded.root, folder, unnamed.is_none())
            {
                let entry = serde_json::json!({"app": app, "words": words});
                found.stops.push((
                    drawn.clone(),
                    format!(
                        "changes a screen of the app {app}, and no entry of hard-eng.json starts this app, so no check looked at it. Next step: add the entry that a line below gives"
                    ),
                ));
                found.lines.push(format!(
                    "{START}screens: the app {app}. Add this to the list apps of screens in hard-eng.json, commit and run hard-eng verify again: {entry} An app that cannot start alone gets {{\"app\":\"{app}\",\"none\":\"<why>\"}} in its place. One with a sign-in starts with test data and gets more words, {SIGN_IN_WORDS}"
                ));
                continue;
            }
            let what = match (reach, unnamed) {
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
            found.lines.push(format!(
                "{START}screens: hard-eng.json has no entry in screens.apps for the app {app}, {what}"
            ));
        }
        Ok(found)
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
    /// Whether every app reads nothing but its own commit, its settings and its data files. An app that is not closed can read a database that the tests empty and fill, so it starts after them.
    pub(crate) fn is_closed(&self) -> bool {
        let is_closed = |entry: &Entry| entry.now.words.iter().any(|word| word == "--closed");
        self.entries.iter().all(is_closed)
    }

    pub(crate) fn key(&self) -> &str {
        &self.key
    }

    /// The values of the settings and the files of `--data` change what the apps show, and a record can go to a host that has other ones. So they are only in this key. A folder of data has none, and neither has an app that is not closed: what it shows can change with no file.
    fn stored_under(&self, root: &Path) -> Option<String> {
        if !self.is_closed() {
            return None;
        }
        let mut parts = vec![self.key.clone()];
        for Entry { now: entry, .. } in &self.entries {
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

    fn begin(
        &self,
        loaded: &Loaded,
        tree: &str,
        store: Option<&Store>,
    ) -> Result<Begun, CheckError> {
        // The run after the entry is there starts all apps, so none starts now.
        if !self.unnamed.is_empty() {
            return Ok(Begun::Unnamed);
        }
        let under = self.stored_under(&loaded.root);
        if let Some((store, under)) = store.zip(under.as_ref())
            && let Lookup::Report(bytes) = store.lookup(under)
        {
            return Ok(Begun::Stored(bytes));
        }
        let head = git::resolve(&loaded.root, "HEAD")?;
        if git::tree_of(&loaded.root, &head)? != tree {
            return Ok(Begun::NotCommitted);
        }
        let program = std::env::current_exe().map_err(io)?;
        let commands = self
            .entries
            .iter()
            .map(|Entry { now, before }| started(&program, loaded, now, before.as_ref()))
            .collect();
        let runs = Beside::start(commands).map_err(io)?;
        Ok(Begun::Running { head, under, runs })
    }

    /// The result, and whether it comes from the store. None: the change waits for its commit.
    fn end(
        &self,
        begun: Begun,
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
        let (head, under, runs) = match begun {
            Begun::Unnamed => {
                let places: Vec<Location> = self
                    .unnamed
                    .iter()
                    .map(|(path, what)| Location {
                        file: path.clone(),
                        line: None,
                        rule: None,
                        message: Some(what.clone()),
                    })
                    .collect();
                let lines = self.unnamed.iter();
                let lines: String = lines
                    .map(|(path, what)| format!("{path} {what}\n"))
                    .collect();
                fs::write(&evidence, lines).map_err(io)?;
                return Ok(Some((job(Outcome::of(places)), false)));
            }
            Begun::Stored(bytes) => {
                fs::write(&evidence, &bytes).map_err(io)?;
                return Ok(Some((job(Outcome::Pass), true)));
            }
            Begun::NotCommitted => return Ok(None),
            Begun::Running { head, under, runs } => (head, under, runs),
        };
        let of_head = format!("the head commit {head} ");
        let outputs = runs.wait().map_err(io)?;
        let (mut text, mut places, mut stops) = (String::new(), Vec::new(), Vec::new());
        for (Entry { now: entry, .. }, out) in self.entries.iter().zip(&outputs) {
            let said = [&out.stdout, &out.stderr].map(|part| escaped(part));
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
                // The line of a finding is cut at its end, so the cause comes first.
                let beside = ["new: ", "usage: ", "memory booking: "];
                let mut lines: Vec<&str> = wrong
                    .lines()
                    .filter(|line| !beside.iter().any(|start| line.starts_with(start)))
                    .collect();
                let cause = lines.iter().position(|line| line.starts_with("hard-eng: "));
                lines.rotate_left(cause.unwrap_or_default());
                stops.push(format!("{}: {}", entry.app, lines.join(" ")));
            }
        }
        fs::write(&evidence, &text).map_err(io)?;
        let outcome = if !stops.is_empty() {
            Outcome::Invalid(stops.join("; "))
        } else {
            Outcome::of(places)
        };
        // A yes counts on its branch and until a later no, and neither is in the key.
        let has_yes = text.lines().any(|line| line.starts_with(LEFT_OUT));
        if let (Some((store, under)), Outcome::Pass, false) =
            (store.zip(under.as_ref()), &outcome, has_yes)
        {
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

/// The package whose build Capacitor puts into the phone app: the one that holds `webDir`, or else the folder of the settings.
fn web_folder(loaded: &Loaded, settings: &str, folder: &str) -> String {
    let text = loaded.text(settings).unwrap_or_default();
    let built = text.split_once("webDir").and_then(|(_, rest)| {
        let value = rest
            .trim_start_matches(['"', '\''])
            .trim_start()
            .strip_prefix(':')?;
        let value = value.trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|sign| ['"', '\''].contains(sign))?;
        value.get(1..)?.split_once(quote).map(|(built, _)| built)
    });
    let built = built.and_then(|built| crate::covered::project_path(folder, built));
    let mut above = built.as_deref();
    while let Some(place) = above {
        let manifest = if place.is_empty() {
            "package.json".to_owned()
        } else {
            format!("{place}/package.json")
        };
        if loaded.listed.contains(&manifest) {
            return place.to_owned();
        }
        above = (!place.is_empty()).then(|| graph::folder_of(place));
    }
    folder.to_owned()
}

/// The changed web screens that Capacitor puts into a phone app.
fn in_a_phone_app(loaded: &Loaded) -> Vec<&str> {
    let mut apps = loaded.listed.iter().filter_map(|file| {
        let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
        name.starts_with("capacitor.config.")
            .then(|| web_folder(loaded, file, folder))
    });
    let Some(first) = apps.next() else {
        return Vec::new();
    };
    let apps: Vec<String> = apps.chain([first]).collect();
    let kept = loaded.changes.iter().filter(|change| !change.deleted);
    let mut inside: Vec<&str> = kept
        .map(|change| change.path.as_str())
        .filter(|path| apps.iter().any(|app| graph::within(app, path).is_some()))
        .collect();
    let drawing = screen_owed::drawing(&loaded.root, &loaded.base, inside.iter().copied());
    inside.retain(|path| drawing.contains(*path));
    inside
}
