use crate::forms::is_digest;
use crate::screen::{
    CaptureFacts, Cause, Check, Facts, Fault, Finding, Judged, New, Refused, RequestKind, Screens,
    is_route, judge,
};
use crate::screen_browser::NoBrowser;
use crate::screen_page::{
    AUDIT_TAGS, Answers, Asked, Audit, BLOCK_SCRIPT, Capture, SETTLE_SCRIPT, START_SCRIPT, Unread,
    capture, done, elements, elements_script, is_still, look, look_script, place_key,
};
use crate::screen_state::{BadState, Reader, States, Step};
use crate::screen_store::{Kept, KeptApp, Shown, Sources};
use crate::store::{self, Store};
use crate::tools;
use crate::work::{CheckError, TempFolder, io, tool_command, unique_parts};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use url::{Host, Url};

pub const USAGE: &str = "usage: hard-eng screen --base <address> --head <address> --route <path> [--route <path>]... --width <pixels> [--width <pixels>]... [--browser <file>] [--base-digest <64 hex> --head-digest <64 hex> [--steps-keep-data]]
  the digests: keep the captures of each app for the next run; --steps-keep-data: keep those of the states too, because no step changes data of the app
  after a --route: --state <name> with its steps: --click <element> | --hover <element> | --press <key> | --fill <element> <text>
  every user of the machine can read the text of a --fill in the list of processes, so never give a real secret";
const NOT_JUDGED: &str =
    "Nothing was judged, so no screen passed. Fix each line above and run the same command again.";
const ALSO_NEW: &str = "Not each screen was measured, so no screen passed. Fix each line above, also the new faults, and run the same command again.";
pub(crate) const PAGE_HEIGHT: &str = "900";
const CALL_TIME: Duration = Duration::from_secs(60);
/// The time that the tool gets to end after its answer.
const END_TIME: Duration = Duration::from_secs(2);
/// Ends the browser of a run that was stopped before it could close it.
const IDLE_TIME: &str = "2m";
/// A page that changes one time, such as from its loading view to its content, is measured again.
const STEADY_ROUNDS: usize = 3;
const SHOWN_WAYS: usize = 5;
const SETTINGS_FILE: &str = "settings.json";
const START_FILE: &str = "start.js";
const WIDTHS: std::ops::RangeInclusive<u32> = 200..=4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum App {
    Base,
    Head,
}

impl App {
    fn word(self) -> &'static str {
        match self {
            App::Base => "base",
            App::Head => "head",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BadWord {
    Flag,
    NoValue(&'static str),
    Missing(&'static str),
    Twice(&'static str),
    Address(App),
    SamePort,
    Digest(App),
    Route(usize),
    Width(usize),
    State(BadState),
}

impl fmt::Display for BadWord {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadWord::Flag => out.write_str("a word is not one of the flags"),
            BadWord::NoValue(flag) => write!(out, "{flag} has no value"),
            BadWord::Missing(flag) => write!(out, "{flag} is missing"),
            BadWord::Twice(flag) => write!(out, "{flag} is there more often than it may be"),
            BadWord::Address(app) => write!(
                out,
                "--{} must be an address of this machine with a port and no path, such as http://127.0.0.1:3000",
                app.word()
            ),
            BadWord::SamePort => out.write_str(
                "--base and --head have the same port, so the head would be compared with itself",
            ),
            BadWord::Digest(app) => write!(
                out,
                "--{}-digest must be 64 characters from 0 to 9 and a to f",
                app.word()
            ),
            BadWord::Route(at) => write!(
                out,
                "--route number {} must start with / and hold no query; write a special character as %XX",
                at + 1
            ),
            BadWord::Width(at) => write!(
                out,
                "--width number {} must be a number from {} to {}",
                at + 1,
                WIDTHS.start(),
                WIDTHS.end()
            ),
            BadWord::State(bad) => match bad {
                BadState::StepWithNoState => {
                    out.write_str("a step comes before the --state that it belongs to")
                }
                BadState::NoRoute(at) => {
                    write!(out, "--state number {} comes before each --route", at + 1)
                }
                BadState::Name(at) => {
                    write!(out, "--state number {} must be one word", at + 1)
                }
                BadState::Twice(at) => write!(
                    out,
                    "--state number {} is there two times for its route",
                    at + 1
                ),
                BadState::NoStep(at) => write!(out, "--state number {} has no step", at + 1),
                BadState::Step(at) => write!(
                    out,
                    "--state number {} has a step with an empty word, a control character or a - at its start",
                    at + 1
                ),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    base: String,
    head: String,
    routes: BTreeSet<String>,
    states: States,
    widths: BTreeSet<u32>,
    browser: Option<PathBuf>,
    digests: Option<[String; 2]>,
    is_data_kept: bool,
}

impl Plan {
    pub fn read(words: &[&str]) -> Result<Self, Vec<BadWord>> {
        let mut bad = Vec::new();
        let (mut base, mut head, mut browser) = (Vec::new(), Vec::new(), Vec::new());
        let (mut routes, mut widths) = (Vec::new(), Vec::new());
        let (mut base_digest, mut head_digest) = (Vec::new(), Vec::new());
        let mut states = Reader::default();
        let mut keep_flags = 0;
        let mut rest = words.iter();
        while let Some(word) = rest.next() {
            let step: Option<(&'static str, MakeStep)> = match *word {
                "--click" => Some(("--click", Step::Click)),
                "--hover" => Some(("--hover", Step::Hover)),
                "--press" => Some(("--press", Step::Press)),
                _ => None,
            };
            if let Some((flag, step)) = step {
                match rest.next() {
                    Some(value) => states.step(step((*value).into())),
                    None => bad.push(BadWord::NoValue(flag)),
                }
                continue;
            }
            if *word == "--fill" {
                match (rest.next(), rest.next()) {
                    (Some(element), Some(text)) => {
                        states.step(Step::Fill((*element).into(), (*text).into()));
                    }
                    _ => bad.push(BadWord::NoValue("--fill")),
                }
                continue;
            }
            if *word == "--steps-keep-data" {
                keep_flags += 1;
                continue;
            }
            if *word == "--state" {
                match rest.next() {
                    Some(name) => states.state(name),
                    None => bad.push(BadWord::NoValue("--state")),
                }
                continue;
            }
            let (flag, values) = match *word {
                "--base" => ("--base", &mut base),
                "--head" => ("--head", &mut head),
                "--route" => ("--route", &mut routes),
                "--width" => ("--width", &mut widths),
                "--browser" => ("--browser", &mut browser),
                "--base-digest" => ("--base-digest", &mut base_digest),
                "--head-digest" => ("--head-digest", &mut head_digest),
                _ => {
                    bad.push(BadWord::Flag);
                    continue;
                }
            };
            match rest.next() {
                Some(value) => {
                    if flag == "--route" {
                        states.route(value);
                    }
                    values.push(*value);
                }
                None => bad.push(BadWord::NoValue(flag)),
            }
        }
        let is_kept = keep_flags > 0 || !base_digest.is_empty() || !head_digest.is_empty();
        if keep_flags > 1 {
            bad.push(BadWord::Twice("--steps-keep-data"));
        }
        for (flag, values, is_one, is_needed) in [
            ("--base", &base, true, true),
            ("--head", &head, true, true),
            ("--route", &routes, false, true),
            ("--width", &widths, false, true),
            ("--browser", &browser, true, is_kept),
            ("--base-digest", &base_digest, true, is_kept),
            ("--head-digest", &head_digest, true, is_kept),
        ] {
            if values.is_empty() && is_needed && !bad.contains(&BadWord::NoValue(flag)) {
                bad.push(BadWord::Missing(flag));
            }
            let different: BTreeSet<&&str> = values.iter().collect();
            if different.len() < values.len() || (is_one && values.len() > 1) {
                bad.push(BadWord::Twice(flag));
            }
        }
        let mut address = |app, values: &[&str]| {
            let text = values.first()?;
            let found = local_address(text);
            if found.is_none() {
                bad.push(BadWord::Address(app));
            }
            found
        };
        let base = address(App::Base, &base);
        let head = address(App::Head, &head);
        if let (Some((_, base)), Some((_, head))) = (&base, &head)
            && base == head
        {
            bad.push(BadWord::SamePort);
        }
        for (app, digests) in [(App::Base, &base_digest), (App::Head, &head_digest)] {
            if !digests.iter().all(|digest| is_digest(digest)) {
                bad.push(BadWord::Digest(app));
            }
        }
        for (at, route) in routes.iter().enumerate() {
            if !is_route(route) {
                bad.push(BadWord::Route(at));
            }
        }
        let mut read = BTreeSet::new();
        for (at, width) in widths.iter().enumerate() {
            match width.parse() {
                Ok(width) if WIDTHS.contains(&width) => {
                    read.insert(width);
                }
                _ => bad.push(BadWord::Width(at)),
            }
        }
        let states = states.finish().unwrap_or_else(|all| {
            bad.extend(all.into_iter().map(BadWord::State));
            States::new()
        });
        match (base, head) {
            (Some((base, _)), Some((head, _))) if bad.is_empty() => Ok(Self {
                base,
                head,
                routes: routes.into_iter().map(String::from).collect(),
                states,
                widths: read,
                browser: browser.first().map(PathBuf::from),
                digests: match (&base_digest[..], &head_digest[..]) {
                    ([base], [head]) => Some([base, head].map(|digest| (*digest).into())),
                    _ => None,
                },
                is_data_kept: keep_flags > 0,
            }),
            _ => {
                bad.sort_unstable();
                Err(bad)
            }
        }
    }
}

type MakeStep = fn(String) -> Step;

/// The path of a route as a browser writes it.
fn browser_path(origin: &str, route: &str) -> String {
    Url::parse(origin).map_or_else(
        |_| route.to_owned(),
        |mut url| {
            url.set_path(route);
            url.path().to_owned()
        },
    )
}

/// The address with no slash at its end, and its port.
fn local_address(text: &str) -> Option<(String, u16)> {
    let url = Url::parse(text).ok()?;
    let is_local = match url.host()? {
        Host::Domain(name) => name == "localhost",
        Host::Ipv4(address) => address.is_loopback(),
        Host::Ipv6(address) => address.is_loopback(),
    };
    let is_plain = matches!(url.scheme(), "http" | "https")
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    if !is_local || !is_plain {
        return None;
    }
    Some((
        url.origin().ascii_serialization(),
        url.port_or_known_default()?,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    NoStart,
    NoAnswer,
    NoBrowser(NoBrowser),
    /// The number of the step, from 1.
    Step(usize),
    SameAsPlain,
    /// The way to the first elements that differ.
    Unstable(Vec<String>),
    Unread(Unread),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotMeasured {
    pub app: App,
    pub route: String,
    pub state: Option<String>,
    pub width: u32,
    pub why: Why,
}

impl fmt::Display for NotMeasured {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let app = self.app.word();
        let screen = screen_text(&self.route, self.state.as_deref(), self.width);
        write!(out, "{app} {screen}: ")?;
        match &self.why {
            Why::NoStart => out.write_str("the browser tool did not start"),
            Why::NoAnswer => write!(
                out,
                "the browser tool gave no answer in {} seconds",
                CALL_TIME.as_secs()
            ),
            Why::NoBrowser(fault) => fault.fmt(out),
            Why::Step(number) => {
                write!(out, "step {number} of the state does not work on this page")
            }
            Why::SameAsPlain => out.write_str(
                "the last click, or each step, changes nothing more than a pointer on the element does, so this is not a state; for a look under a pointer use --hover",
            ),
            Why::Unstable(ways) => {
                out.write_str(
                    "two captures of this page are not the same, so neither is stored or judged; give the app fixed data and a fixed time",
                )?;
                if ways.is_empty() {
                    return Ok(());
                }
                write!(out, "; what differs: {}", ways.join(", "))
            }
            Why::Unread(unread) => unread.fmt(out),
        }
    }
}

fn screen_text(route: &str, state: Option<&str>, width: u32) -> String {
    match state {
        Some(state) => format!("{route} in state {state} at {width} px"),
        None => format!("{route} at {width} px"),
    }
}

struct Browser<'a> {
    tool: &'a Path,
    program: Option<&'a Path>,
    session: String,
    /// The tool keeps its connection here, so that two runs share no browser and leave no file. It also holds the start script and empty settings, so that no settings of the user count.
    folder: TempFolder,
}

impl<'a> Browser<'a> {
    fn new(app: App, tool: &'a Path, program: Option<&'a Path>) -> Result<Self, CheckError> {
        let folder = connection_folder()?;
        fs::write(folder.path().join(SETTINGS_FILE), "{}").map_err(io)?;
        fs::write(folder.path().join(START_FILE), START_SCRIPT).map_err(io)?;
        Ok(Self {
            tool,
            program,
            session: format!("hard-eng-{}", app.word()),
            folder,
        })
    }

    /// The tool reads settings from the folder where it starts, so it starts beside its own file.
    fn call(&self, words: &[&str], input: &str) -> Result<String, Why> {
        let folder = self.tool.parent().ok_or(Why::NoStart)?;
        let mut command = tool_command(self.tool, folder);
        command
            .env("AGENT_BROWSER_SOCKET_DIR", self.folder.path())
            .env("AGENT_BROWSER_NO_WEBMCP", "1")
            .env(
                "AGENT_BROWSER_CONFIG",
                self.folder.path().join(SETTINGS_FILE),
            )
            .env(
                "AGENT_BROWSER_INIT_SCRIPTS",
                self.folder.path().join(START_FILE),
            );
        if let Some(program) = self.program {
            command.arg("--executable-path").arg(program);
        }
        let mut child = command
            .args(["--session", &self.session, "--json"])
            .args(["--idle-timeout", IDLE_TIME])
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Why::NoStart)?;
        let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Why::NoStart);
        };
        let input = input.to_owned();
        std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let read = stdout.read_to_string(&mut text);
            send.send(read.map(|_| text))
        });
        let answer = receive.recv_timeout(CALL_TIME);
        let end = Instant::now() + END_TIME;
        while matches!(child.try_wait(), Ok(None)) {
            if answer.is_err() || Instant::now() > end {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        match answer {
            Ok(Ok(text)) => Ok(text),
            Ok(Err(_)) => Err(Why::Unread(Unread::AnswerForm)),
            Err(_) => Err(Why::NoAnswer),
        }
    }

    fn act(&self, words: &[&str]) -> Result<(), Why> {
        done(&self.call(words, "")?).map_err(Why::Unread)
    }

    /// The next page then opens in a new browser, with no cookie and no storage of an earlier page.
    fn close(&self) {
        let _ = self.call(&["close"], "");
    }

    fn eval(&self, script: &str) -> Result<String, Why> {
        self.call(&["eval", "--stdin"], script)
    }

    /// Opens the page, takes the steps and waits until it stands still. The page does not hear the click with the number `dead` and no key after it.
    fn show(&self, asked: &Asked<'_>, steps: &[Step], dead: Option<usize>) -> Result<(), Why> {
        let width = asked.width.to_string();
        let address = format!("{}{}", asked.origin, asked.path);
        self.close();
        let started = self.call(&["open", "about:blank"], "")?;
        done(&started).map_err(|why| match why {
            Unread::ToolFailed => Why::NoBrowser(NoBrowser::read(&started)),
            why => Why::Unread(why),
        })?;
        for words in [
            &["set", "viewport", &width, PAGE_HEIGHT][..],
            &["open", &address],
            &["wait", "--load", "networkidle"],
        ] {
            self.act(words)?;
        }
        for (at, step) in steps.iter().enumerate() {
            if dead == Some(at) {
                done(&self.eval(BLOCK_SCRIPT)?).map_err(Why::Unread)?;
            }
            self.act(&step.words()).map_err(|why| match why {
                Why::Unread(Unread::ToolFailed) => Why::Step(at + 1),
                why => why,
            })?;
        }
        if !steps.is_empty() {
            self.act(&["wait", "--load", "networkidle"])?;
        }
        is_still(&self.eval(SETTLE_SCRIPT)?).map_err(Why::Unread)
    }

    /// The look when the last click and each key after it do nothing, or with no step when none is a click. A later step that then fails proves that the click does something.
    fn dead_look(&self, asked: &Asked<'_>, steps: &[Step]) -> Result<Option<String>, Why> {
        let is_judged = |at: &usize| match (steps.get(*at), steps.get(at + 1)) {
            // The tool goes to a field before it fills it, so the click there adds nothing and cannot be dead.
            (Some(Step::Click(clicked)), Some(Step::Fill(filled, _))) => clicked != filled,
            (Some(step), _) => step.is_click(),
            _ => false,
        };
        let shown = match (0..steps.len()).rev().find(is_judged) {
            Some(last) => self.show(asked, steps, Some(last)),
            None => self.show(asked, &[], None),
        };
        match shown {
            Err(Why::Step(_)) => return Ok(None),
            shown => shown?,
        }
        look(&self.eval(&look_script())?)
            .map(Some)
            .map_err(Why::Unread)
    }

    /// A page that is not the same each time it opens also looks different after a dead click. So `is_proved` takes the look with the dead click two times.
    fn measure(
        &self,
        origin: &str,
        shown: &Shown<'_>,
        is_proved: bool,
    ) -> Result<Capture, Vec<Why>> {
        let path = browser_path(origin, shown.route);
        let (asked, steps) = &asked(origin, &path, shown);
        let one = |why| vec![why];
        let dead_look = if is_proved && !steps.is_empty() {
            let first = self.dead_look(asked, steps).map_err(one)?;
            if first.is_some() && self.dead_look(asked, steps).map_err(one)? != first {
                return Err(one(self.unstable(asked, steps)));
            }
            first
        } else {
            None
        };
        self.show(asked, steps, None).map_err(one)?;
        let (audit, page) = self.audited_page()?;
        let console = self.call(&["console"], "").map_err(one)?;
        let errors = self.call(&["errors"], "").map_err(one)?;
        let requests = self.call(&["network", "requests"], "").map_err(one)?;
        let answers = Answers {
            page: &page,
            console: &console,
            errors: &errors,
            requests: &requests,
        };
        capture(asked, audit, &answers)
            .map(|capture| Capture {
                dead_look,
                ..capture
            })
            .map_err(|all| all.into_iter().map(Why::Unread).collect())
    }
}

impl Browser<'_> {
    /// The audit and the page script read the page one after the other, so both count only when the page looks the same before and after.
    fn audited_page(&self) -> Result<(Audit, String), Vec<Why>> {
        let one = |why| vec![why];
        let unread = |why| vec![Why::Unread(why)];
        for _ in 0..STEADY_ROUNDS {
            let before = look(&self.eval(&look_script()).map_err(one)?).map_err(unread)?;
            let audit = self
                .call(&["a11y", "--tags", AUDIT_TAGS], "")
                .map_err(one)?;
            let audit = Audit::read(&audit).map_err(unread)?;
            let page = self.eval(&audit.script()).map_err(one)?;
            // A page that cannot be read gets each of its reasons later.
            if look(&page).is_ok_and(|after| after != before) {
                is_still(&self.eval(SETTLE_SCRIPT).map_err(one)?).map_err(unread)?;
                continue;
            }
            return Ok((audit, page));
        }
        Err(unread(Unread::PageChanges))
    }

    fn unstable_screen(&self, origin: &str, shown: &Shown<'_>) -> Why {
        let path = browser_path(origin, shown.route);
        let (asked, steps) = asked(origin, &path, shown);
        self.unstable(&asked, steps)
    }

    fn unstable(&self, asked: &Asked<'_>, steps: &[Step]) -> Why {
        let take = || -> Result<_, Why> {
            self.show(asked, steps, None)?;
            elements(&self.eval(&elements_script())?).map_err(Why::Unread)
        };
        let (Ok(first), Ok(second)) = (take(), take()) else {
            return Why::Unstable(Vec::new());
        };
        let ways: BTreeSet<&String> = first.keys().chain(second.keys()).collect();
        let ways: Vec<&String> = ways
            .into_iter()
            .filter(|way| first.get(*way) != second.get(*way))
            .collect();
        let is_outer = |way: &str| {
            let inner = format!("{way} >");
            ways.iter().any(|other| other.starts_with(&inner))
        };
        let inner = ways.iter().filter(|way| !is_outer(way));
        Why::Unstable(inner.take(SHOWN_WAYS).map(ToString::to_string).collect())
    }
}

impl Drop for Browser<'_> {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    NotMeasured(Vec<NotMeasured>),
    /// Some screens are not measured, and the others have new faults already.
    AlsoNew(Vec<NotMeasured>, Vec<String>),
    Refused(Vec<Refused>),
    NoFolder(String),
}

impl Stopped {
    fn lines(&self) -> Vec<String> {
        match self {
            Stopped::NotMeasured(missed) => missed.iter().map(ToString::to_string).collect(),
            Stopped::AlsoNew(missed, known) => missed
                .iter()
                .map(ToString::to_string)
                .chain(known.iter().map(|line| format!("new: {line}")))
                .collect(),
            Stopped::NoFolder(error) => vec![error.clone()],
            Stopped::Refused(all) => all
                .iter()
                .map(|one| format!("the judge refuses a fact of the page script: {one:?}"))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub judged: Judged,
    /// Each screen that the base does not show, so the head has no screen of its own to be compared with.
    pub alone: Vec<NotMeasured>,
    pub measured: usize,
    pub stored: usize,
    ways: BTreeMap<String, String>,
    /// Each screen of the head that does not look the same as at the base, also when it has no fault.
    pub changed: Vec<Place>,
}

impl Outcome {
    pub fn new_lines(&self) -> Vec<String> {
        let line = |new| new_line(new, |key| self.ways.get(key));
        self.judged.new_findings().iter().map(line).collect()
    }
}

/// A screen by its route, its state and its width.
pub type Place = (String, Option<String>, u32);

fn way_key(route: &str, state: Option<&str>, width: u32, place: &str) -> String {
    format!("{} {place}", screen_text(route, state, width))
}

fn asked<'a>(origin: &'a str, path: &'a str, shown: &Shown<'a>) -> (Asked<'a>, &'a [Step]) {
    let asked = Asked {
        origin,
        route: shown.route,
        path,
        state: shown.state.map(|(name, _)| name),
        width: shown.width,
    };
    (asked, shown.state.map_or(&[], |(_, steps)| steps))
}

/// What one app shows.
#[derive(Default)]
struct Taken {
    found: Vec<CaptureFacts>,
    missed: Vec<NotMeasured>,
    alone: Vec<NotMeasured>,
    ways: BTreeMap<String, String>,
    looks: BTreeMap<Place, String>,
    measured: usize,
    stored: usize,
}

impl Taken {
    fn keep(&mut self, capture: Capture) {
        let facts = capture.facts;
        for (place, way) in capture.ways {
            let key = way_key(&facts.route, facts.state.as_deref(), facts.width, &place);
            self.ways.insert(key, way);
        }
        let place = (facts.route.clone(), facts.state.clone(), facts.width);
        self.looks.insert(place, capture.look);
        self.found.push(facts);
    }
}

/// Measures each route at each width in both apps, plain and in each state, and judges the head against the base.
pub fn run(plan: &Plan, tool: &Path, kept: Option<&Kept<'_>>) -> Result<Outcome, Stopped> {
    let take = |app: App, origin: &str| -> Result<Taken, Stopped> {
        let taker = Taker {
            app,
            origin,
            plan,
            browser: Browser::new(app, tool, plan.browser.as_deref())
                .map_err(|error| Stopped::NoFolder(error.to_string()))?,
            kept: kept.map(|kept| kept.of(app)),
            taken: Taken::default(),
        };
        Ok(taker.take_all())
    };
    let (base, head) = std::thread::scope(|scope| {
        let base = scope.spawn(|| take(App::Base, &plan.base));
        let head = take(App::Head, &plan.head);
        (base.join(), head)
    });
    let base = base.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let head = head?;
    let mut missed = [base.missed.clone(), head.missed.clone()].concat();
    if !missed.is_empty() {
        missed.sort_unstable();
        let known = known_faults(&base, head);
        return Err(if known.is_empty() {
            Stopped::NotMeasured(missed)
        } else {
            Stopped::AlsoNew(missed, known)
        });
    }
    let changed = head
        .looks
        .iter()
        .filter(|(place, look)| base.looks.get(*place) != Some(*look))
        .map(|(place, _)| place.clone())
        .collect();
    let facts = Facts {
        head: head.found,
        base: base.found,
    };
    let screens = Screens::new(&facts).map_err(Stopped::Refused)?;
    Ok(Outcome {
        judged: judge(&screens),
        alone: base.alone,
        measured: base.measured + head.measured,
        stored: base.stored + head.stored,
        ways: head.ways,
        changed,
    })
}

/// The new faults that no missing screen can explain: the base shows the same screen without them.
fn known_faults(base: &Taken, head: Taken) -> Vec<String> {
    let both = |facts: &&CaptureFacts| {
        let place = (facts.route.clone(), facts.state.clone(), facts.width);
        base.looks.contains_key(&place)
    };
    let facts = Facts {
        head: head.found.iter().filter(both).cloned().collect(),
        base: base.found.clone(),
    };
    let Ok(screens) = Screens::new(&facts) else {
        return Vec::new();
    };
    judge(&screens)
        .new_findings()
        .iter()
        .filter(|new| matches!(new.cause, Cause::CleanAtBase | Cause::WorseThanBase))
        .filter(|new| is_shown_at(&facts.base, new))
        .map(|new| new_line(new, |key| head.ways.get(key)))
        .collect()
}

/// The base shows the element on the same screen, so the cause does not come from another page.
fn is_shown_at(base: &[CaptureFacts], new: &New) -> bool {
    let seen = &new.seen;
    base.iter().any(|facts| {
        (&facts.route, &facts.state, facts.width) == (&seen.route, &seen.state, seen.width)
            && facts.measured.get(&seen.finding.part).is_some_and(|part| {
                element_of(&seen.finding).is_none_or(|element| part.elements.contains(element))
            })
    })
}

const FOLDER_START: &str = "hs-";
/// No run is this long, so an older folder is of a run that was killed.
const FOLDER_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// A socket has room for about 100 characters, so the name is short.
fn connection_folder() -> Result<TempFolder, CheckError> {
    let parent = crate::git::temp_dir();
    remove_old_folders(&parent);
    let (nanos, counter) = unique_parts();
    let name = format!(
        "{FOLDER_START}{}-{:x}-{counter}",
        std::process::id(),
        nanos % (1 << 32)
    );
    TempFolder::create_at(parent.join(name))
}

fn remove_old_folders(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let is_own = entry.file_name().to_str().is_some_and(is_folder_name);
        let is_old = entry.metadata().is_ok_and(|told| {
            told.is_dir()
                && told
                    .modified()
                    .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > FOLDER_AGE))
        });
        if is_own && is_old && entry.path().join(START_FILE).is_file() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn is_folder_name(name: &str) -> bool {
    name.strip_prefix(FOLDER_START).is_some_and(|rest| {
        let parts: Vec<&str> = rest.split('-').collect();
        parts.len() == 3
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_hexdigit()))
    })
}

struct Taker<'a> {
    app: App,
    origin: &'a str,
    plan: &'a Plan,
    browser: Browser<'a>,
    kept: Option<KeptApp<'a>>,
    taken: Taken,
}

impl Taker<'_> {
    /// A step can change data of the app, so each plain page comes before the first step.
    fn take_all(mut self) -> Taken {
        let plan = self.plan;
        let mut plains = Vec::new();
        for &width in &plan.widths {
            for route in &plan.routes {
                let shown = Shown {
                    route,
                    state: None,
                    width,
                };
                match self.take(&shown) {
                    Ok(plain) => plains.push((shown, plain)),
                    Err(all) => {
                        let is_new = self.app == App::Base && is_only_missing(&all);
                        self.miss(&shown, all, is_new);
                    }
                }
            }
        }
        for (shown, plain) in plains {
            for (name, steps) in plan.states.get(shown.route).into_iter().flatten() {
                let shown = Shown {
                    state: Some((name, steps)),
                    ..shown
                };
                let is_dead = |capture: &Capture| {
                    capture.look == plain.look || capture.dead_look.as_ref() == Some(&capture.look)
                };
                match self.take(&shown) {
                    Ok(capture) if self.app == App::Head && is_dead(&capture) => {
                        self.miss(&shown, vec![Why::SameAsPlain], false);
                    }
                    Ok(capture) => self.taken.keep(capture),
                    Err(all) => {
                        let is_new = self.app == App::Base && is_only_a_step(&all);
                        self.miss(&shown, all, is_new);
                    }
                }
            }
            self.taken.keep(plain);
        }
        self.taken
    }

    fn miss(&mut self, shown: &Shown<'_>, all: Vec<Why>, is_new: bool) {
        let list = if is_new {
            &mut self.taken.alone
        } else {
            &mut self.taken.missed
        };
        list.extend(all.into_iter().map(|why| NotMeasured {
            app: self.app,
            route: shown.route.into(),
            state: shown.state.map(|(name, _)| name.into()),
            width: shown.width,
            why,
        }));
    }

    /// Only a capture that is the same two times is stored, and a state only when its steps change no data.
    fn take(&mut self, shown: &Shown<'_>) -> Result<Capture, Vec<Why>> {
        let is_plain = shown.state.is_none();
        let kept = self
            .kept
            .as_ref()
            .filter(|_| is_plain || self.plan.is_data_kept);
        let is_proved = self.app == App::Head;
        if let Some(capture) = kept.and_then(|kept| kept.read(shown, is_proved)) {
            self.taken.stored += 1;
            return Ok(capture);
        }
        let is_compared =
            kept.is_some() || self.plan.digests.is_some() && (is_plain || self.plan.is_data_kept);
        let may_repeat = is_plain || self.plan.is_data_kept;
        let measure = || {
            let first = self.browser.measure(self.origin, shown, is_proved);
            let is_lost =
                matches!(&first, Err(all) if all[..] == [Why::Unread(Unread::AnswerLost)]);
            if !is_lost || !may_repeat {
                return first;
            }
            let name = screen_text(shown.route, shown.state.map(|(name, _)| name), shown.width);
            println!(
                "{} {name}: the answer of the browser tool was lost, so this screen is taken again",
                self.app.word()
            );
            self.browser.measure(self.origin, shown, is_proved)
        };
        let capture = measure()?;
        if is_compared && measure()? != capture {
            return Err(vec![self.browser.unstable_screen(self.origin, shown)]);
        }
        if let Some(kept) = kept {
            kept.save(shown, is_proved, &capture);
        }
        self.taken.measured += 1;
        Ok(capture)
    }
}

/// A state that the base cannot reach is a new state. The judge compares it with the plain page of the base.
fn is_only_a_step(all: &[Why]) -> bool {
    matches!(all, [Why::Step(_)])
}

/// A page that the base does not have is a new page. It has no base capture, so nothing on it is old.
fn is_only_missing(all: &[Why]) -> bool {
    all == [Why::Unread(Unread::PageMissing)]
}

fn fault_text(fault: &Fault) -> String {
    match fault {
        Fault::Overflow { element, pixels } => format!("{element} is {pixels} px too wide"),
        Fault::Contrast { element, ratio } => {
            format!(
                "{element} has a contrast of {}.{:02}",
                ratio / 100,
                ratio % 100
            )
        }
        Fault::TouchSize { element, pixels } => {
            format!("{element} is a touch target of {pixels} px")
        }
        Fault::TouchSpace { element, pixels } => {
            format!("{element} has {pixels} px of free space for a touch")
        }
        Fault::Undecided { element, check } => {
            let check = match check {
                Check::Contrast => "contrast",
                Check::Touch => "touch size",
            };
            format!("the audit cannot decide the {check} of {element}")
        }
        Fault::ConsoleError { digest } => format!("a console error with the digest {digest}"),
        Fault::FailedRequest {
            digest,
            kind,
            status,
        } => {
            let kind = match kind {
                RequestKind::Script => "a script",
                RequestKind::Stylesheet => "a stylesheet",
                RequestKind::Image => "an image",
                RequestKind::Font => "a font",
                RequestKind::Page => "a page in a frame",
                RequestKind::Data => "a request for data",
            };
            let result = match status {
                0 => "is blocked, cannot be used or gets no answer".to_owned(),
                200..=299 => "gets a page in place of the file".to_owned(),
                status => format!("gets status {status}"),
            };
            format!("{kind} {result}, with the digest {digest}")
        }
    }
}

fn cause_text(cause: Cause) -> &'static str {
    match cause {
        Cause::CleanAtBase => "the base does not have this fault",
        Cause::WorseThanBase => "it is worse than at the base",
        Cause::NotAtBase => "no base page shows this element",
        Cause::PagesDisagree => "the other pages of the base do not agree",
        Cause::EditedPart => {
            "other pages have it at the base, but this part is not the same in both apps, so the change can have made it"
        }
        Cause::NoCommonPage => {
            "other pages have it at the base, but no measured page of both apps shows this part; add a --route that shows it in both"
        }
        Cause::PageLook => {
            "other pages have it at the base, but this part looks different on this page, so no proof covers it"
        }
        Cause::HiddenContent => {
            "other pages have it at the base, but this part holds a frame or a canvas, so no proof tells that the change leaves it alone"
        }
        Cause::OwnContent => "it is in the content of this page, which no other page can prove old",
    }
}

fn element_of(finding: &Finding) -> Option<&str> {
    match &finding.fault {
        Fault::Overflow { element, .. }
        | Fault::Contrast { element, .. }
        | Fault::TouchSize { element, .. }
        | Fault::TouchSpace { element, .. }
        | Fault::Undecided { element, .. } => Some(element),
        Fault::ConsoleError { .. } | Fault::FailedRequest { .. } => None,
    }
}

fn new_line<'a>(new: &New, way: impl Fn(&str) -> Option<&'a String>) -> String {
    let (seen, part) = (&new.seen, &new.seen.finding.part);
    let state = seen.state.as_deref();
    let way = element_of(&seen.finding)
        .and_then(|element| {
            let place = place_key(part, element);
            way(&way_key(&seen.route, state, seen.width, &place))
        })
        .map(|way| format!("; find it with {way}"))
        .unwrap_or_default();
    format!(
        "{}, {part}: {}; {}{way}",
        screen_text(&seen.route, state, seen.width),
        fault_text(&seen.finding.fault),
        cause_text(new.cause)
    )
}

const TOOL: &str = "agent-browser";

struct Installed {
    lock: tools::Lock,
    platform: &'static str,
    data: PathBuf,
}

impl Installed {
    fn find() -> Result<Self, tools::ToolsError> {
        let platform = tools::platform().ok_or_else(|| tools::ToolsError::NoPlatform {
            tool: TOOL.into(),
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        })?;
        Ok(Self {
            lock: tools::embedded_lock()?,
            platform,
            data: tools::data_dir_from_env()?,
        })
    }

    fn path(&self, store: &Store) -> Result<PathBuf, tools::ToolsError> {
        tools::verified(&self.lock, TOOL, self.platform, &self.data, Some(store))
    }

    fn sources(&self, plan: &Plan, store: &Store) -> Option<Result<Sources, tools::ToolsError>> {
        let [base, head] = plan.digests.clone()?;
        let program = plan.browser.as_deref()?;
        let real = fs::canonicalize(program).ok()?;
        let folder = real.parent()?;
        let name = tools::sha256_hex(program.file_name()?.as_encoded_bytes());
        let read = || {
            Ok(Sources {
                base,
                head,
                tool: tools::pin(&self.lock, TOOL, self.platform)?.content_sha256,
                browser: tools::content_hash_with(folder, Some(store))?,
                program: name.clone(),
            })
        };
        Some(read())
    }
}

pub fn command(words: &[&str]) -> ExitCode {
    let mut plan = match Plan::read(words) {
        Ok(plan) => plan,
        Err(bad) => {
            for one in bad {
                eprintln!("hard-eng: {one}");
            }
            eprintln!("{USAGE}\n{NOT_JUDGED}");
            return ExitCode::from(2);
        }
    };
    // The browser starts from the folder of the tool, so its path must not depend on the present folder.
    plan.browser = plan
        .browser
        .map(|file| std::path::absolute(&file).unwrap_or(file));
    let found = Installed::find().and_then(|installed| {
        let store = Store::new(store::results(&installed.data));
        Ok((installed.path(&store)?, installed, store))
    });
    let (tool, installed, store) = match found {
        Ok(found) => found,
        Err(error) => {
            eprintln!("hard-eng: {error}\n{NOT_JUDGED}");
            return ExitCode::FAILURE;
        }
    };
    let kept = match installed.sources(&plan, &store) {
        Some(Ok(sources)) => Kept::new(&store, sources),
        Some(Err(error)) => {
            println!("screen store: not used ({error}); each page is still measured two times");
            None
        }
        None => None,
    };
    match run(&plan, &tool, kept.as_ref()) {
        Ok(outcome) => report(&plan, &outcome),
        Err(stopped) => {
            for line in stopped.lines() {
                eprintln!("hard-eng: {line}");
            }
            let end = match stopped {
                Stopped::AlsoNew(..) => ALSO_NEW,
                _ => NOT_JUDGED,
            };
            eprintln!("{end}");
            ExitCode::FAILURE
        }
    }
}

fn report(plan: &Plan, outcome: &Outcome) -> ExitCode {
    for one in &outcome.alone {
        println!("not compared with its own screen: {one}");
    }
    if plan
        .digests
        .as_ref()
        .is_some_and(|[base, head]| base == head)
    {
        println!("screen: both digests are the same, so the app was compared with itself");
    }
    for (route, state, width) in &outcome.changed {
        let place = screen_text(route, state.as_deref(), *width);
        println!("looks different from the base: {place}");
    }
    if outcome.changed.is_empty() {
        println!("each screen looks the same as at the base");
    }
    let old = outcome.judged.old_findings().len();
    let counts = format!(
        "{} screens measured now, {} taken from the store",
        outcome.measured, outcome.stored
    );
    if !outcome.judged.blocks() {
        println!("screen: {counts}, no new fault, {old} old");
        return ExitCode::SUCCESS;
    }
    let new = outcome.new_lines();
    for line in &new {
        eprintln!("new: {line}");
    }
    eprintln!(
        "screen: {counts}, {} new faults, {old} old. Fix each new fault.",
        new.len()
    );
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::{FOLDER_AGE, START_FILE, remove_old_folders};
    use crate::work::{CheckError, TempFolder, io};
    use std::fs;
    use std::time::SystemTime;

    #[test]
    fn only_an_old_folder_of_a_killed_run_is_removed() -> Result<(), CheckError> {
        let parent = TempFolder::create("screen-old")?;
        let old = SystemTime::now() - 2 * FOLDER_AGE;
        for (name, has_script, at) in [
            ("hs-12-ab-0", true, old),
            ("hs-13-ab-0", true, SystemTime::now()),
            ("hs-14-ab-0", false, old),
            ("hs-of-someone", true, old),
            ("other", true, old),
        ] {
            let folder = parent.path().join(name);
            fs::create_dir(&folder).map_err(io)?;
            if has_script {
                fs::write(folder.join(START_FILE), "").map_err(io)?;
            }
            let held = fs::File::open(&folder).map_err(io)?;
            held.set_modified(at).map_err(io)?;
        }
        remove_old_folders(parent.path());
        let left = fs::read_dir(parent.path()).map_err(io)?;
        let mut left: Vec<_> = left.flatten().map(|entry| entry.file_name()).collect();
        left.sort_unstable();
        assert_eq!(left, ["hs-13-ab-0", "hs-14-ab-0", "hs-of-someone", "other"]);
        Ok(())
    }
}
