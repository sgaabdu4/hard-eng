//! Opens the screens of the head also in the engine of Safari, and names what only that engine breaks. A small difference in the drawing is no fault.
use crate::git::shown;
use crate::screen_moved::Shapes;
use crate::screen_run::{NOWHERE, is_given_up, screen_text};
use crate::screen_state::{SignIn, Step};
use crate::work::{CheckError, TempFolder, io, tool_command};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(crate) const TOOL: &str = "webkit";
const START_SCRIPT: &str = include_str!("safari_start.js");
const READ_SCRIPT: &str = include_str!("safari_read.js");
const CLICK_SCRIPT: &str = include_str!("safari_click.js");
/// One small part can take others with it.
const MOST_TOLD: usize = 3;
const HEIGHT: u32 = 844;
/// The width of a phone, where the plan has it.
const PHONE: u32 = 390;
const ANSWER_TIME: Duration = Duration::from_secs(20);
/// A page that shows nothing new for this long stands still.
const STILL_TIME: Duration = Duration::from_millis(600);
/// How long a page has for its load, and a second opening for each part that the first one lacked.
const PAGE_TIME: Duration = Duration::from_secs(12);
const POLL_TIME: Duration = Duration::from_millis(100);
/// After a sign-in the page still writes what it keeps.
const SAVE_TIME: Duration = Duration::from_millis(1500);

/// A page of one app, with what must stand on it.
pub(crate) struct Asked<'a> {
    pub route: &'a str,
    pub origin: &'a str,
    pub path: String,
    pub see: &'a [String],
    pub sign_in: Option<&'a SignIn>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Seen {
    is_ready: bool,
    errors: BTreeSet<String>,
    seen: BTreeSet<String>,
    broken: BTreeSet<String>,
    wide: u32,
    /// The names that Safari on a phone has and this engine lacks, and that the page asked for.
    asked: BTreeSet<String>,
    /// The engine could not read a date that stands in a text.
    has_bad_date: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fault {
    NoPage,
    Script(String),
    /// Most of the page does not appear.
    Empty,
    /// An element that Chrome shows and this engine does not. A page may also show it only to a browser that can do more, so it is told.
    Lost(String),
    /// The page breaks after it asked for a name that only this engine lacks.
    Lacks(String),
    /// A date or a number that this engine cannot read.
    Broken(String),
    Wide,
}

impl Fault {
    fn is_told(&self) -> bool {
        matches!(self, Self::Lost(_) | Self::Lacks(_))
    }

    /// Two builds of one fault have the same kind, although its place and its short names differ.
    fn kind(&self) -> String {
        match self {
            Self::Script(error) => without_short_names(error),
            Self::Lost(_) => "lost".into(),
            Self::Broken(_) => "broken".into(),
            other => other.text(0),
        }
    }

    fn text(&self, wide: u32) -> String {
        match self {
            Self::NoPage => "the page does not open".into(),
            Self::Script(error) => format!("a script of the page breaks: {error}"),
            Self::Empty => "most of what Chrome shows does not appear".into(),
            Self::Lost(way) => {
                format!("a part that Chrome shows does not appear; find it with {way}")
            }
            Self::Lacks(name) => format!(
                "not judged, because the page asks for {name}, which Safari on a phone has and this engine lacks"
            ),
            Self::Broken(way) => format!(
                "a text shows Invalid Date or NaN, so give the date in the form 2026-12-31T10:00:00; find it with {way}"
            ),
            Self::Wide => {
                format!("the page scrolls sideways by {wide} px, and in Chrome it does not")
            }
        }
    }
}

/// A tool that packs a page gives its variables other short names each time.
fn without_short_names(error: &str) -> String {
    let is_letter = |one: char| one.is_alphanumeric() || one == '_' || one == '$';
    let (mut kept, mut word) = (String::new(), String::new());
    for one in error.chars().chain(['\n']) {
        if is_letter(one) {
            word.push(one);
            continue;
        }
        // The name of a property stays the same, however short it is.
        if word.chars().count() > 3 || kept.ends_with('.') {
            kept.push_str(&word);
        }
        word.clear();
        kept.push(one);
    }
    kept
}

/// What this engine breaks on the page, compared with the elements that Chrome shows. With no `shapes` no part counts as lost.
fn faults(seen: Option<&Seen>, shapes: Option<&Shapes>, is_wide: bool) -> BTreeSet<Fault> {
    let Some(seen) = seen else {
        return [Fault::NoPage].into();
    };
    let lacks = seen.asked.first().cloned().map(Fault::Lacks);
    if !seen.errors.is_empty() {
        // A part that is not there comes from the script that broke.
        let is_own = |error: &&String| {
            lacks.is_none() || error.contains("Can't find variable") || error.starts_with("Syntax")
        };
        let own = seen.errors.iter().filter(is_own);
        let own: BTreeSet<Fault> = own.cloned().map(Fault::Script).collect();
        return if own.is_empty() {
            lacks.into_iter().collect()
        } else {
            own
        };
    }
    let has_room = |shape: &str| {
        let numbers = shape.split(' ').next().unwrap_or_default();
        numbers.split(',').skip(2).all(|size| size != "0")
    };
    let ways = shapes.into_iter().flatten();
    let ways: Vec<&String> = ways
        .filter(|(way, shape)| has_room(shape) && *way != "body")
        .map(|(way, _)| way)
        .collect();
    let lost = ways.iter().copied().filter(|way| !seen.seen.contains(*way));
    let lost: BTreeSet<&String> = lost.collect();
    if lost.len() * 4 > ways.len() * 3 {
        return [lacks.unwrap_or(Fault::Empty)].into();
    }
    let is_inner = |way: &str| {
        std::iter::successors(way.rsplit_once(" > "), |(above, _)| {
            above.rsplit_once(" > ")
        })
        .any(|(above, _)| lost.contains(&above.to_owned()))
    };
    let lost = lost.iter().filter(|way| !is_inner(way));
    let mut all: BTreeSet<Fault> = lost.map(|way| Fault::Lost((*way).clone())).collect();
    if seen.has_bad_date {
        all.extend(seen.broken.iter().cloned().map(Fault::Broken));
    }
    if seen.wide > 1 && !is_wide {
        all.insert(Fault::Wide);
    }
    all
}

/// Why this engine cannot be asked.
pub(crate) enum Silent {
    /// The libraries, and the script of the tool that installs their packages.
    Libraries(BTreeSet<String>, PathBuf),
    Start(String),
    Stopped,
    /// The engine or its page ended, or gave no answer in time.
    NoAnswer,
    Step(String),
}

struct Page {
    proxy: String,
    context: String,
    target: Option<String>,
}

/// What the pages may call: this machine, and the hosts that the plan names.
const OWN: &str = "localhost,*.localhost,127.0.0.1,::1";

struct Engine {
    child: Child,
    /// The hosts that a page may call.
    open: String,
    input: ChildStdin,
    told: mpsc::Receiver<Value>,
    last: u64,
    width: u32,
    page: Option<Page>,
    /// The answers of the page itself, which come inside a message of the engine.
    answers: BTreeMap<u64, Value>,
    /// Installs the packages that the engine needs.
    script: PathBuf,
    _folder: TempFolder,
}

/// The loader looks for the short name of a library, and an installed tool holds no link.
fn link_libraries(from: &Path, into: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)?.flatten() {
        let name = entry.file_name();
        let Some((start, end)) = name.to_str().and_then(|name| name.split_once(".so.")) else {
            continue;
        };
        let numbers: Vec<&str> = end.split('.').collect();
        for count in 1..numbers.len() {
            let short = format!("{start}.so.{}", numbers[..count].join("."));
            std::os::unix::fs::symlink(entry.path(), into.join(short))?;
        }
    }
    Ok(())
}

impl Engine {
    /// `program` is `bin/MiniBrowser` of the installed tool.
    fn start(program: &Path, width: u32, open: &str) -> Result<Self, Silent> {
        let failed = |error: CheckError| Silent::Start(error.0);
        let root = program.parent().and_then(Path::parent);
        let root = root.ok_or_else(|| Silent::Start("the tool has no folder".into()))?;
        let folder = TempFolder::create("safari").map_err(failed)?;
        let libraries = [root.join("lib"), root.join("sys/lib")];
        for from in &libraries {
            link_libraries(from, folder.path())
                .map_err(io)
                .map_err(failed)?;
        }
        let mut places: Vec<PathBuf> = vec![folder.path().into()];
        places.extend(libraries);
        let places = std::env::join_paths(places);
        let places = places.map_err(|error| Silent::Start(error.to_string()))?;
        let with_places = |command: &mut std::process::Command| {
            command
                .env("LD_LIBRARY_PATH", &places)
                .env("WEBKIT_EXEC_PATH", root.join("bin"))
                .env("WEBKIT_INJECTED_BUNDLE_PATH", root.join("lib"))
                .env("WEBKIT_INSPECTOR_RESOURCES_PATH", root.join("share"));
        };
        let mut asked = tool_command(Path::new("ldd"), root);
        with_places(&mut asked);
        asked.arg(root.join("bin/WPEWebProcess"));
        let told = asked.output().ok();
        let told = told.and_then(|told| String::from_utf8(told.stdout).ok());
        let told = told.unwrap_or_default();
        let missing = told
            .lines()
            .filter_map(|line| line.trim().strip_suffix("=> not found"));
        let missing: BTreeSet<String> = missing.map(|name| name.trim().to_owned()).collect();
        if !missing.is_empty() {
            return Err(Silent::Libraries(
                missing,
                root.join("install-dependencies.sh"),
            ));
        }
        // The engine reads its orders from the file 3 and writes its answers to the file 4.
        let mut command = tool_command(Path::new("sh"), folder.path());
        with_places(&mut command);
        command
            .args(["-c", "exec \"$0\" --inspector-pipe --headless --no-startup-window 3<&0 4>&1 </dev/null >/dev/null"])
            .arg(program)
            .env("HOME", folder.path())
            .env("XDG_RUNTIME_DIR", folder.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command
            .spawn()
            .map_err(|error| Silent::Start(error.to_string()))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Silent::Start("the engine has no pipe".into()));
        };
        let (send, told) = mpsc::channel();
        std::thread::spawn(move || {
            let messages = BufReader::new(output).split(0).map_while(Result::ok);
            for message in messages {
                let Ok(message) = serde_json::from_slice(&message) else {
                    return;
                };
                if send.send(message).is_err() {
                    return;
                }
            }
        });
        let mut engine = Self {
            child,
            open: format!("{OWN},{open}").trim_end_matches(',').to_owned(),
            input,
            told,
            last: 0,
            width,
            page: None,
            answers: BTreeMap::new(),
            script: root.join("install-dependencies.sh"),
            _folder: folder,
        };
        engine.ask("Playwright.enable", &json!({}), None)?;
        Ok(engine)
    }

    fn send(&mut self, method: &str, given: &Value, proxy: Option<&str>) -> Result<u64, Silent> {
        self.last += 1;
        let mut message = json!({"id": self.last, "method": method, "params": given});
        if let Some(proxy) = proxy {
            message["pageProxyId"] = proxy.into();
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        let sent = self.input.write_all(&bytes);
        sent.and_then(|()| self.input.flush())
            .map_err(|_| Silent::NoAnswer)?;
        Ok(self.last)
    }

    /// Sends an order to the page, which has a line of its own inside the one of the engine.
    fn send_to(&mut self, target: &str, method: &str, given: &Value) -> Result<u64, Silent> {
        self.last += 1;
        let id = self.last;
        let inner = json!({"id": id, "method": method, "params": given}).to_string();
        let Some(proxy) = self.page.as_ref().map(|page| page.proxy.clone()) else {
            return Err(Silent::NoAnswer);
        };
        let outer = json!({"message": inner, "targetId": target});
        self.send("Target.sendMessageToTarget", &outer, Some(&proxy))?;
        Ok(id)
    }

    /// Takes one message of the engine, and gives it back when it is no news of the page.
    fn next(&mut self, until: Instant) -> Result<Option<Value>, Silent> {
        let message = loop {
            if is_given_up() {
                return Err(Silent::Stopped);
            }
            if Instant::now() > until {
                return Err(Silent::NoAnswer);
            }
            match self.told.recv_timeout(POLL_TIME) {
                Ok(message) => break message,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Silent::NoAnswer),
            }
        };
        let is_own = message["pageProxyId"]
            .as_str()
            .is_some_and(|proxy| self.page.as_ref().is_some_and(|page| page.proxy == proxy));
        let given = &message["params"];
        let text = |name: &str| given[name].as_str().map(str::to_owned);
        match message["method"].as_str() {
            None => return Ok(Some(message)),
            Some("Target.targetCreated") if is_own => {
                let info = &given["targetInfo"];
                if let (Some("page"), Some(target)) =
                    (info["type"].as_str(), info["targetId"].as_str())
                {
                    let target = target.to_owned();
                    let is_first = info["isProvisional"] != true;
                    self.prepare(&target, info["isPaused"] == true)?;
                    if let Some(page) = self.page.as_mut().filter(|_| is_first) {
                        page.target = Some(target);
                    }
                }
            }
            // A page of another site or server opens in a new target, which takes the place of the first.
            Some("Target.didCommitProvisionalTarget") if is_own => {
                if let Some(page) = &mut self.page {
                    page.target = text("newTargetId");
                }
            }
            Some("Target.dispatchMessageFromTarget") if is_own => {
                let inner = given["message"].as_str().unwrap_or_default();
                let inner: Value = serde_json::from_str(inner).unwrap_or_default();
                if let Some(id) = inner["id"].as_u64() {
                    self.answers.insert(id, inner);
                }
            }
            Some("Dialog.javascriptDialogOpening") if is_own => {
                let proxy = message["pageProxyId"].as_str().map(str::to_owned);
                let accept = json!({"accept": true});
                self.send("Dialog.handleJavaScriptDialog", &accept, proxy.as_deref())?;
            }
            Some(_) => {}
        }
        Ok(None)
    }

    fn ask(&mut self, method: &str, given: &Value, proxy: Option<&str>) -> Result<Value, Silent> {
        let id = self.send(method, given, proxy)?;
        let until = Instant::now() + ANSWER_TIME;
        loop {
            match self.next(until)? {
                Some(answer) if answer["id"] == id => {
                    return if answer["error"].is_null() {
                        Ok(answer["result"].clone())
                    } else {
                        Err(Silent::NoAnswer)
                    };
                }
                _ => {}
            }
        }
    }

    /// What each target of a page must know before a script of the page runs.
    fn prepare(&mut self, target: &str, is_paused: bool) -> Result<(), Silent> {
        let size = json!({"width": self.width, "height": HEIGHT});
        // Without these words the engine asks for less motion, as no other pass does.
        let wish = |name: &str, value: &str| json!({"name": name, "value": value});
        // Safari on a phone has no notifications in a page of the browser.
        let off = |name: &str| json!({"setting": name, "value": false});
        for (method, given) in [
            ("Page.enable", json!({})),
            ("Runtime.enable", json!({})),
            ("Page.setBootstrapScript", json!({"source": START_SCRIPT})),
            ("Page.setScreenSizeOverride", size),
            (
                "Page.overrideUserPreference",
                wish("PrefersReducedMotion", "NoPreference"),
            ),
            (
                "Page.overrideUserPreference",
                wish("PrefersColorScheme", "Light"),
            ),
            ("Page.overrideSetting", off("NotificationsEnabled")),
            ("Page.overrideSetting", off("PushAPIEnabled")),
            ("Page.overrideSetting", off("PointerLockEnabled")),
            ("Page.overrideSetting", off("FullScreenEnabled")),
        ] {
            self.send_to(target, method, &given)?;
        }
        if is_paused {
            let proxy = self.page.as_ref().map(|page| page.proxy.clone());
            let given = json!({"targetId": target});
            self.send("Target.resume", &given, proxy.as_deref())?;
        }
        Ok(())
    }

    /// An empty page with no memory of an earlier one, or one that shares the memory of `context`.
    fn open_page(&mut self, context: Option<String>) -> Result<(), Silent> {
        let context = match context {
            Some(context) => context,
            None => {
                let given = json!({"proxyServer": NOWHERE, "proxyBypassList": self.open});
                let made = self.ask("Playwright.createContext", &given, None)?;
                let made = made["browserContextId"].as_str();
                made.ok_or(Silent::NoAnswer)?.to_owned()
            }
        };
        let given = json!({"browserContextId": context});
        let id = self.send("Playwright.createPage", &given, None)?;
        // News of the page can come before the answer that names it.
        let until = Instant::now() + ANSWER_TIME;
        self.page = None;
        while self.page.is_none() {
            let message = self.told_first(until)?;
            let proxy = &message["params"]["pageProxyId"];
            if message["method"] == "Playwright.pageProxyCreated" {
                self.page = proxy.as_str().map(|proxy| Page {
                    proxy: proxy.to_owned(),
                    context: context.clone(),
                    target: None,
                });
            } else if message["id"] == id && !message["error"].is_null() {
                return Err(Silent::NoAnswer);
            }
        }
        while self.page.as_ref().is_some_and(|page| page.target.is_none()) {
            self.next(until)?;
        }
        let proxy = self.page.as_ref().map(|page| page.proxy.clone());
        let size = json!({"width": self.width, "height": HEIGHT, "fixedLayout": true, "deviceScaleFactor": 1});
        self.ask(
            "Emulation.setDeviceMetricsOverride",
            &size,
            proxy.as_deref(),
        )?;
        self.ask(
            "Emulation.setActiveAndFocused",
            &json!({"active": true}),
            proxy.as_deref(),
        )?;
        self.ask("Dialog.enable", &json!({}), proxy.as_deref())?;
        Ok(())
    }

    fn told_first(&self, until: Instant) -> Result<Value, Silent> {
        let rest = until.saturating_duration_since(Instant::now());
        self.told.recv_timeout(rest).map_err(|_| Silent::NoAnswer)
    }

    fn go(&mut self, address: &str) -> Result<(), Silent> {
        let proxy = self.page.as_ref().map(|page| page.proxy.clone());
        let given = json!({"url": address, "pageProxyId": proxy});
        self.ask("Playwright.navigate", &given, None).map(drop)
    }

    /// The text that a script gives. A page that changes to another one at that moment is asked again.
    fn eval(&mut self, script: &str) -> Result<String, Silent> {
        let until = Instant::now() + ANSWER_TIME;
        let target_of = |engine: &Self| engine.page.as_ref().and_then(|page| page.target.clone());
        loop {
            let target = target_of(self).ok_or(Silent::NoAnswer)?;
            let given = json!({"expression": script, "returnByValue": true});
            let id = self.send_to(&target, "Runtime.evaluate", &given)?;
            while target_of(self).as_ref() == Some(&target) {
                if let Some(answer) = self.answers.remove(&id) {
                    let text = answer["result"]["result"]["value"].as_str();
                    if let Some(text) = text {
                        return Ok(text.to_owned());
                    }
                    if Instant::now() > until {
                        return Err(Silent::NoAnswer);
                    }
                    std::thread::sleep(POLL_TIME);
                    break;
                }
                self.next(until)?;
            }
        }
    }

    fn read(&mut self, see: &[String]) -> Result<Seen, Silent> {
        let needs = json!(see).to_string();
        let text = self.eval(&READ_SCRIPT.replace("NEEDS", &needs))?;
        serde_json::from_str(&text).map_err(|_| Silent::NoAnswer)
    }

    /// Reads the open page until it stands still and, in a second opening, until it shows each of `ways`.
    fn settled(&mut self, see: &[String], ways: &[&String]) -> Result<Seen, Silent> {
        let start = Instant::now();
        let mut last = (0, start);
        loop {
            let seen = self.read(see)?;
            if seen.seen.len() != last.0 {
                last = (seen.seen.len(), Instant::now());
            }
            let has_all = ways.iter().all(|way| seen.seen.contains(*way));
            let is_still = seen.is_ready && last.1.elapsed() > STILL_TIME;
            if is_still && has_all || start.elapsed() > PAGE_TIME {
                return Ok(seen);
            }
            std::thread::sleep(POLL_TIME);
        }
    }

    fn step(&mut self, step: &Step) -> Result<(), Silent> {
        let failed = || Silent::Step(step.words().join(" "));
        let find = |element: &str, is_click: bool| {
            CLICK_SCRIPT.replace("GIVEN", &json!([element, is_click]).to_string())
        };
        let script = match step {
            Step::Click(element) => find(element, true),
            Step::See(element) => find(element, false),
            Step::Fill(element, text) => Step::fill_script(element, text),
            Step::FillSecret(..) => step.script().unwrap_or_default(),
            Step::Hover(_) | Step::Drag(..) | Step::Press(_) => return Err(failed()),
        };
        let until = Instant::now() + PAGE_TIME;
        loop {
            match self.eval(&script)?.as_str() {
                "clicked" | "filled" | "seen" => return Ok(()),
                "unknown" => return Err(failed()),
                _ if Instant::now() > until => return Err(failed()),
                _ => std::thread::sleep(POLL_TIME),
            }
        }
    }

    /// Signs in on a new page, and gives the memory that the pages of the role share.
    fn sign_in(&mut self, address: &str, steps: &[Step]) -> Result<String, Silent> {
        self.open_page(None)?;
        self.go(address)?;
        for step in steps {
            self.step(step)?;
        }
        std::thread::sleep(SAVE_TIME);
        let page = self.page.as_ref().ok_or(Silent::NoAnswer)?;
        Ok(page.context.clone())
    }

    fn close_page(&mut self, with_memory: bool) -> Result<(), Silent> {
        let Some(page) = self.page.take() else {
            return Ok(());
        };
        let given = json!({"pageProxyId": page.proxy, "runBeforeUnload": false});
        self.ask("Playwright.closePage", &given, None)?;
        if with_memory {
            let given = json!({"browserContextId": page.context});
            self.ask("Playwright.deleteContext", &given, None)?;
        }
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.send("Playwright.close", &json!({}), None);
        let until = Instant::now() + Duration::from_secs(2);
        while matches!(self.child.try_wait(), Ok(None)) {
            if Instant::now() > until {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Live {
    engine: Engine,
    /// The memory of each role that has signed in, by the address of the app and the name of the role.
    roles: BTreeMap<(String, String), String>,
}

/// The pages of one run in this engine, one after the other.
pub(crate) struct Look<'a> {
    program: &'a Path,
    width: u32,
    /// The hosts that the plan names, with a comma between them.
    open: String,
    live: Option<Live>,
    first: BTreeMap<String, Option<Seen>>,
    stopped: Option<Silent>,
}

/// What the pass says: the new faults, and what it did not look at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Told {
    pub new: Vec<String>,
    pub unchecked: BTreeSet<String>,
    /// Why the engine did not look at the rest. That is a fault of the machine and not of the page.
    pub silent: Option<String>,
}

/// What Chrome showed of one page, at the base and at the head.
pub(crate) struct Chrome<'a> {
    pub base: Option<&'a Shapes>,
    pub head: Option<&'a Shapes>,
    /// The page already scrolls sideways in Chrome, which is a fault of its own.
    pub is_wide: bool,
}

impl<'a> Look<'a> {
    pub fn new(program: &'a Path, width: u32, open: String) -> Self {
        Self {
            program,
            width,
            open,
            live: None,
            first: BTreeMap::new(),
            stopped: None,
        }
    }

    fn once(&mut self, asked: &Asked<'_>, ways: &[&String]) -> Result<Seen, Silent> {
        if self.live.is_none() {
            let mut engine = Engine::start(self.program, self.width, &self.open)?;
            // An engine that lacks a part of the machine starts and then ends with its first page.
            let opened = engine
                .open_page(None)
                .and_then(|()| engine.close_page(true));
            opened.map_err(|why| match why {
                Silent::NoAnswer => Silent::Start(format!(
                    "its first page ended. Next step on Ubuntu 24.04: sudo bash {} --autoinstall",
                    shown(&engine.script)
                )),
                other => other,
            })?;
            self.live = Some(Live {
                engine,
                roles: BTreeMap::new(),
            });
        }
        let Some(Live { engine, roles }) = &mut self.live else {
            return Err(Silent::NoAnswer);
        };
        let context = match asked.sign_in {
            None => None,
            Some(sign_in) => {
                let role = (asked.origin.to_owned(), sign_in.name.clone());
                if !roles.contains_key(&role) {
                    let address = format!("{}{}", asked.origin, sign_in.route);
                    let context = engine.sign_in(&address, &sign_in.steps)?;
                    engine.close_page(false)?;
                    roles.insert(role.clone(), context);
                }
                roles.get(&role).cloned()
            }
        };
        let is_alone = context.is_none();
        engine.open_page(context)?;
        engine.go(&format!("{}{}", asked.origin, asked.path))?;
        let seen = engine.settled(asked.see, ways)?;
        engine.close_page(is_alone)?;
        Ok(seen)
    }

    /// Opens the page, and a second time in a new engine when the first one gave no answer. `None` is a page that does not open.
    fn open(&mut self, asked: &Asked<'_>, ways: &[&String]) -> Result<Option<Seen>, Silent> {
        for _ in 0..2 {
            match self.once(asked, ways) {
                Ok(seen) => return Ok(Some(seen)),
                Err(Silent::NoAnswer) => self.live = None,
                Err(other) => {
                    self.live = None;
                    return Err(other);
                }
            }
        }
        Ok(None)
    }

    /// The first opening of each page that needs no sign-in, beside the pass with Chrome.
    pub fn first(&mut self, pages: &[Asked<'_>]) {
        for asked in pages.iter().filter(|asked| asked.sign_in.is_none()) {
            match self.open(asked, &[]) {
                Ok(seen) => {
                    self.first.insert(asked.route.to_owned(), seen);
                }
                Err(why) => {
                    self.stopped = Some(why);
                    return;
                }
            }
        }
    }

    /// Judges each page of the head. A fault counts when a second opening shows it too and the page of the base does not.
    pub fn judge<'b>(
        mut self,
        pages: &[(Asked<'_>, Asked<'_>)],
        chrome: impl Fn(&str) -> Chrome<'b>,
    ) -> Told {
        let mut told = Told::default();
        for (base, head) in pages {
            let found = match self.stopped.take() {
                Some(why) => Err(why),
                None => self.new_faults(base, head, &chrome(head.route)),
            };
            let screen = screen_text(head.route, None, self.width);
            match found {
                Ok((all, wide)) => {
                    let line = |fault: &Fault| {
                        format!("{screen}, in the engine of Safari: {}", fault.text(wide))
                    };
                    let (told_only, new): (Vec<&Fault>, Vec<&Fault>) =
                        all.iter().partition(|fault| fault.is_told());
                    told.new.extend(new.into_iter().map(line));
                    told.unchecked
                        .extend(told_only.into_iter().take(MOST_TOLD).map(line));
                }
                Err(Silent::Stopped) => return told,
                Err(Silent::Step(step)) => {
                    let name = head.sign_in.map_or("", |sign_in| sign_in.name.as_str());
                    told.unchecked.insert(format!(
                        "not checked in the engine of Safari: the pages of the role {name}, because the step {step} of the sign-in did not work there; it takes --click, --fill and --see with a CSS selector"
                    ));
                }
                Err(why) => {
                    told.silent = Some(why.to_string());
                    return told;
                }
            }
        }
        told
    }

    fn new_faults(
        &mut self,
        base: &Asked<'_>,
        head: &Asked<'_>,
        chrome: &Chrome<'_>,
    ) -> Result<(BTreeSet<Fault>, u32), Silent> {
        let of = |seen: &Option<Seen>| faults(seen.as_ref(), chrome.head, chrome.is_wide);
        let first = match self.first.remove(head.route) {
            Some(seen) => seen,
            None => self.open(head, &[])?,
        };
        let mut all = of(&first);
        if all.is_empty() {
            return Ok((all, 0));
        }
        let ways: Vec<&String> = all
            .iter()
            .filter_map(|fault| match fault {
                Fault::Lost(way) => Some(way),
                _ => None,
            })
            .collect();
        let second = self.open(head, &ways)?;
        let again = of(&second);
        let wide = second.map_or(0, |seen| seen.wide);
        all.retain(|fault| again.contains(fault));
        if all.is_empty() || chrome.base.is_none() {
            return Ok((all, wide));
        }
        let old = self.open(base, &[])?;
        let old = faults(old.as_ref(), chrome.base, false);
        let count = |faults: &BTreeSet<Fault>, kind: &str| {
            faults.iter().filter(|fault| fault.kind() == kind).count()
        };
        let shared: BTreeSet<Fault> = all.intersection(&old).cloned().collect();
        let old = &old - &shared;
        all = &all - &shared;
        let now = all.clone();
        all.retain(|fault| count(&now, &fault.kind()) > count(&old, &fault.kind()));
        Ok((all, wide))
    }
}

impl fmt::Display for Silent {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("it is installed and ")?;
        match self {
            Self::Libraries(names, script) => {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                write!(
                    out,
                    "does not start, because this machine lacks {}. Next step on Ubuntu 24.04: sudo bash {} --autoinstall",
                    names.join(", "),
                    shown(script)
                )
            }
            Self::Start(why) => write!(out, "does not start: {why}"),
            Self::Stopped => out.write_str("was stopped"),
            Self::NoAnswer => out.write_str("gives no answer"),
            Self::Step(step) => write!(out, "does not take the step {step}"),
        }
    }
}

/// The one line about an engine that did not look.
pub(crate) fn silent_line(why: &str) -> String {
    format!("screen: not judged: what only the engine of Safari breaks, because {why}")
}

/// The width that the engine takes: the one of a phone, or else the smallest one.
pub(crate) fn width(widths: &BTreeSet<u32>) -> Option<u32> {
    widths.get(&PHONE).or(widths.first()).copied()
}
