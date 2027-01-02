pub(crate) mod pictures;

use crate::booking::{self, Hashing};
use crate::forms::is_digest;
use crate::safari;
use crate::screen::{
    CaptureFacts, Cause, Check, Facts, Fault, Finding, Judged, New, Print, Refused, RequestKind,
    Screens, Seen, by_fault, is_address, judge, split_address, width_list,
};
use crate::screen_browser::NoBrowser;
use crate::screen_drag;
use crate::screen_flow::{self, HOLD_SCRIPT};
use crate::screen_frame::{self, LEFT_OUT, Lost};
use crate::screen_layout;
use crate::screen_layout::Rule;
use crate::screen_moved::{Shapes, moved};
use crate::screen_page::{
    self, AUDIT_TAGS, Answers, Asked, Audit, AuditParts, BLOCK_SCRIPT, Capture, LAST_TRY_SCRIPT,
    LATE_VIEW, Resized, SAVED_SCRIPT, SETTLE_SCRIPT, Saved, Unread, VIEWS, asks_data, capture,
    done, elements, elements_script, is_filled, is_shown, is_still, look, look_script, place_key,
    resized_script, said, sent, start_script,
};
use crate::screen_paint;
use crate::screen_state::{BadState, Reader, Routes, SignIn, Step};
use crate::screen_store::{Kept, KeptApp, Shown, Sources};
use crate::store::{self, Store};
use crate::tools;
use crate::work::{CheckError, TempFolder, io, tool_command, unique_parts};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use url::{Host, Url};

pub const USAGE: &str = "usage: hard-eng screen --base <address> --head <address> --route <path> [--route <path>]... [--width <pixels>]... [--open <host>]... [--browser <file>] [--base-digest <64 hex> --head-digest <64 hex> [--steps-keep-data]]
  with no --width: 390, 768 and 1280, and the page is also resized to 320, 1920 and 2560
  --open <host>: a host that the pages may call, such as api.example.com or *.example.com; each other call that leaves this machine is blocked
  --views: adds two views to each route, one while its data does not come and one after it failed
  --old: names each old fault too; with --from HEAD and a --route it lists all faults that a page has now
  the digests: keep the captures of each app for the next run; --steps-keep-data: no step changes data of the app, so keep the captures of the states too and run their steps again to judge them in time, which also tells whether a --drag makes the page jump
  after a --route: --state <name> with its steps: --click <element> | --hover <element> | --drag <element> <onto element> | --press <key> | --fill <element> <text>
  --see <element> after a --route: what each screen of it must show; as a step: wait until the page shows it
  --sign-in <name> <path> with its steps: signs in at that page before each page of --as <name>, and ends with a --see that only the signed-in view has; --as before each --route is for all of them, after one for that one, and --as none for no sign-in
  --fill-secret <element> <NAME>: fills the value of the environment variable NAME
  both apps are measured at the same time, so give each its own data when a step changes data
  every user of the machine can read the text of a --fill in the list of processes, so never give a real secret";
const NOT_JUDGED: &str =
    "Nothing was judged, so no screen passed. Fix each line above and run the same command again.";
const ALSO_NEW: &str = "Not each screen was measured, so no screen passed. Fix each line above, also the new faults, and run the same command again.";
/// The start of a line for screens that pass and may not show what they should.
pub(crate) const UNPROVED: &str = "screen: not proved: ";
/// What an entry of an app with a sign-in has more, as text for hard-eng.json.
pub(crate) const SIGN_IN_WORDS: &str = r##"before the first "--route": "--sign-in","member","<path of the sign-in>","--fill","<e-mail field>","<made-up e-mail>","--fill","<password field>","<made-up password>","--click","<sign-in button>","--see","<element that only the signed-in view has>","--as","member" and at the end "--route","<page behind it>","--state","menu","--click","<menu entry>"; a page for people without an account gets "--as","none" behind its "--route""##;
const MOST_NAMED: usize = 3;
pub(crate) const PAGE_HEIGHT: &str = "900";
const CALL_TIME: Duration = Duration::from_secs(60);
/// The time that the tool gets to end after its answer.
const END_TIME: Duration = Duration::from_secs(2);
/// The most browsers of one app at once, also when the memory has room for more.
const MOST_BROWSERS: usize = 4;
/// The name of the browsers of one run in the memory booking.
const BROWSERS: &str = "screen";
/// Ends the browser of a run that was stopped before it could close it.
const IDLE_TIME: &str = "2m";
/// How long a stop signal waits at most before a call of the browser tool ends.
const STOP_TIME: Duration = Duration::from_millis(50);
const ANSWER_TIME: Duration = Duration::from_secs(10);
/// `--see` names an element of the finished page, so a request that the app holds open costs less time.
const NAMED_TIME: Duration = Duration::from_secs(3);
/// A page that changes one time, such as from its loading view to its content, is measured again.
const STEADY_ROUNDS: usize = 3;
const SHOWN_WAYS: usize = 5;
/// The time that a page gets to save a sign-in after its last step.
const SIGN_IN_TIME: Duration = Duration::from_secs(10);
/// A page that saves nothing more for this long has ended its sign-in.
const QUIET_TIME: Duration = Duration::from_millis(500);
/// The same for a page that has set a timer, which can save more.
const TIMER_TIME: Duration = Duration::from_millis(2500);
const POLL_TIME: Duration = Duration::from_millis(100);
/// The whole Chrome gives each site a process of its own. The small one does so only when it is told, and else a frame of another site counts as part of the page.
pub(crate) const SITES_APART: &str = "--site-per-process";
const SETTINGS_FILE: &str = "settings.json";
const START_FILE: &str = "start.js";
const HOLD_FILE: &str = "hold.js";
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
    Secret,
    Open(usize),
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
                "--route number {} must start with /; write a special character as %XX",
                at + 1
            ),
            BadWord::Width(at) => write!(
                out,
                "--width number {} must be a number from {} to {}",
                at + 1,
                WIDTHS.start(),
                WIDTHS.end()
            ),
            BadWord::Open(at) => write!(
                out,
                "--open number {} must be the name of one host with no scheme and no path, such as api.example.com, or *.example.com for each host below it",
                at + 1
            ),
            BadWord::Secret => {
                out.write_str("--fill-secret must name an environment variable that has a value")
            }
            BadWord::State(bad) => match bad {
                BadState::SignIn(at) => write!(
                    out,
                    "--sign-in number {} must have a name other than none and at least one step, and no step with an empty word, a control character, a - at its start or a number as an element",
                    at + 1
                ),
                BadState::NoProof(at) => write!(
                    out,
                    "--sign-in number {} must end with --see and an element that only the signed-in view has, because nothing else proves the sign-in",
                    at + 1
                ),
                BadState::Unused(at) => write!(
                    out,
                    "--sign-in number {} is used by no route; add --as with its name, before each --route for all of them",
                    at + 1
                ),
                BadState::SignInRoute(at) => write!(
                    out,
                    "--sign-in number {} must have a path that starts with / and holds no query",
                    at + 1
                ),
                BadState::SignInTwice(at) => {
                    write!(
                        out,
                        "--sign-in number {} has the name of an earlier one",
                        at + 1
                    )
                }
                BadState::NoSignIn(at) => {
                    write!(out, "--as number {} names no --sign-in", at + 1)
                }
                BadState::AsTwice(at) => {
                    write!(out, "--as number {} is the second one of its route", at + 1)
                }
                BadState::StepWithNoState => out.write_str(
                    "a step comes before the --state that it belongs to, or a --see names no element",
                ),
                BadState::NoRoute(at) => {
                    write!(out, "--state number {} comes before each --route", at + 1)
                }
                BadState::Name(at) => {
                    write!(
                        out,
                        "--state number {} must be one word, and not a view of --views",
                        at + 1
                    )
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
    told: Routes,
    widths: BTreeSet<u32>,
    has_ends: bool,
    browser: Option<PathBuf>,
    digests: Option<[String; 2]>,
    is_data_kept: bool,
    browsers: usize,
    lists_old: bool,
    has_views: bool,
    /// Where the pictures of the changed screens go.
    pictures: Option<PathBuf>,
    /// The old page that the program added by itself, to know the old faults of shared parts.
    beside: Option<String>,
    /// The hosts that a page may call beside this machine.
    open: BTreeSet<String>,
    /// The program of the engine of Safari, where it is installed.
    safari: Option<PathBuf>,
}

impl Plan {
    pub fn read(words: &[&str]) -> Result<Self, Vec<BadWord>> {
        let mut bad = Vec::new();
        let (mut base, mut head, mut browser) = (Vec::new(), Vec::new(), Vec::new());
        let (mut routes, mut widths) = (Vec::new(), Vec::new());
        let (mut base_digest, mut head_digest) = (Vec::new(), Vec::new());
        let mut open = Vec::new();
        let mut states = Reader::default();
        let mut keep_flags = 0;
        let mut lists_old = false;
        let mut has_views = false;
        let mut pictures = None;
        let mut rest = words.iter();
        while let Some(word) = rest.next() {
            let step: Option<(&'static str, MakeStep)> = match *word {
                "--click" => Some(("--click", Step::Click)),
                "--hover" => Some(("--hover", Step::Hover)),
                "--press" => Some(("--press", Step::Press)),
                "--see" => Some(("--see", Step::See)),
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
            if *word == "--drag" {
                match (rest.next(), rest.next()) {
                    (Some(from), Some(to)) => {
                        states.step(Step::Drag((*from).into(), (*to).into()));
                    }
                    _ => bad.push(BadWord::NoValue("--drag")),
                }
                continue;
            }
            if *word == "--fill-secret" {
                match (rest.next(), rest.next()) {
                    (Some(element), Some(name)) => match Step::secret(element, name) {
                        Some(step) => states.step(step),
                        None => bad.push(BadWord::Secret),
                    },
                    _ => bad.push(BadWord::NoValue("--fill-secret")),
                }
                continue;
            }
            if *word == "--sign-in" {
                match (rest.next(), rest.next()) {
                    (Some(name), Some(route)) => states.sign_in(name, route),
                    _ => bad.push(BadWord::NoValue("--sign-in")),
                }
                continue;
            }
            if *word == "--as" {
                match rest.next() {
                    Some(name) => states.role(name),
                    None => bad.push(BadWord::NoValue("--as")),
                }
                continue;
            }
            if *word == "--old" {
                lists_old = true;
                continue;
            }
            if *word == "--pictures" {
                pictures = rest.next().map(PathBuf::from);
                if pictures.is_none() {
                    bad.push(BadWord::NoValue("--pictures"));
                }
                continue;
            }
            if *word == "--views" {
                has_views = true;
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
                "--open" => ("--open", &mut open),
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
            ("--width", &widths, false, false),
            ("--open", &open, false, false),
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
            if !is_address(route) {
                bad.push(BadWord::Route(at));
            }
        }
        for (at, host) in open.iter().enumerate() {
            if !is_open_host(host) {
                bad.push(BadWord::Open(at));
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
            Routes::default()
        });
        match (base, head) {
            (Some((base, _)), Some((head, _))) if bad.is_empty() => Ok(Self {
                base,
                head,
                routes: routes.into_iter().map(String::from).collect(),
                told: states,
                has_ends: read.is_empty(),
                widths: if read.is_empty() {
                    screen_layout::WIDTHS.into()
                } else {
                    read
                },
                browser: browser.first().map(PathBuf::from),
                digests: match (&base_digest[..], &head_digest[..]) {
                    ([base], [head]) => Some([base, head].map(|digest| (*digest).into())),
                    _ => None,
                },
                is_data_kept: keep_flags > 0,
                browsers: 1,
                lists_old,
                has_views,
                pictures,
                beside: None,
                open: open.into_iter().map(String::from).collect(),
                safari: None,
            }),
            _ => {
                bad.sort_unstable();
                Err(bad)
            }
        }
    }
}

impl Plan {
    /// Each app has up to `count` browsers at once.
    pub fn at_once(mut self, count: usize) -> Self {
        self.browsers = count;
        self
    }

    pub fn beside(mut self, route: Option<String>) -> Self {
        self.beside = route;
        self
    }

    /// The hosts that a page may call beside this machine, as a browser takes them.
    fn open_hosts(&self) -> String {
        let hosts: Vec<&str> = self.open.iter().map(String::as_str).collect();
        hosts.join(",")
    }

    /// Each page of the head is also opened in the engine of Safari.
    pub fn with_safari(mut self, program: Option<PathBuf>) -> Self {
        self.safari = program;
        self
    }

    /// The pages of one app for the engine of Safari, without their states.
    fn safari_pages<'a>(&'a self, origin: &'a str) -> Vec<safari::Asked<'a>> {
        let page = |route: &'a String| safari::Asked {
            route,
            origin,
            path: browser_path(origin, route),
            see: self.told.see.get(route).map_or(&[], Vec::as_slice),
            sign_in: self.told.sign_in(route),
        };
        // The added page is there for its old faults alone.
        let asked = self
            .routes
            .iter()
            .filter(|route| self.beside.as_ref() != Some(route));
        asked.map(page).collect()
    }

    /// The new faults of pages that stay white too long at the width of a phone. A page behind a sign-in is not loaded alone.
    fn white_pages(&self, kept: Option<&Kept<'_>>) -> Vec<String> {
        if !self.widths.contains(&screen_paint::PHONE) {
            println!(
                "screen: not judged: how long a page stays white, because no width is 390 px; add --width 390"
            );
            return Vec::new();
        }
        let Some(program) = &self.browser.clone().or_else(machine_browser) else {
            println!(
                "screen: not judged: how long each page stays white, because no browser was named and the machine has no Chrome; add --browser <file> or run hard-eng tools install chrome-headless-shell"
            );
            return Vec::new();
        };
        let routes = self
            .routes
            .iter()
            .filter(|route| self.beside.as_ref() != Some(route));
        let (signed, routes): (Vec<&String>, Vec<&String>) =
            routes.partition(|route| self.told.sign_in(route).is_some());
        if !signed.is_empty() {
            let names: Vec<&str> = signed.iter().map(|route| route.as_str()).collect();
            println!(
                "screen: not judged: how long {} stays white, because it needs a sign-in",
                names.join(", ")
            );
        }
        let mut times = screen_paint::Times::new();
        let mut asked = Vec::new();
        for route in routes {
            if let Some((base, head)) = kept.and_then(|kept| kept.read_white(route)) {
                if let Some(base) = base {
                    times.insert((App::Base, route.clone()), base);
                }
                times.insert((App::Head, route.clone()), head);
                continue;
            }
            for (app, origin) in [(App::Base, &self.base), (App::Head, &self.head)] {
                let address = format!("{origin}{}", browser_path(origin, route));
                asked.push(screen_paint::Asked {
                    app,
                    route,
                    address,
                });
            }
        }
        if !asked.is_empty() {
            match screen_paint::measure(program, &self.open_hosts(), &asked) {
                Ok(measured) => {
                    let time = |app, route: &str| measured.get(&(app, route.to_owned())).copied();
                    for page in asked.iter().filter(|page| page.app == App::Head) {
                        let (base, head) =
                            (time(App::Base, page.route), time(App::Head, page.route));
                        // Only a pass is kept, so a fault is measured again on the next run.
                        if let (Some(kept), Some(head)) = (kept, head)
                            && !screen_paint::is_new(base, head)
                        {
                            kept.save_white(page.route, (base, head));
                        }
                    }
                    let lost: Vec<&str> = asked
                        .iter()
                        .filter(|page| {
                            page.app == App::Head && time(App::Head, page.route).is_none()
                        })
                        .map(|page| page.route)
                        .collect();
                    if !lost.is_empty() {
                        println!(
                            "screen: not judged: how long {} stays white, because it did not load",
                            lost.join(", ")
                        );
                    }
                    times.extend(measured);
                }
                Err(_) if is_given_up() => return Vec::new(),
                Err(why) => {
                    println!("screen: not judged: how long each page stays white, because {why}");
                    return Vec::new();
                }
            }
        }
        let base = |route: &String| times.get(&(App::Base, route.clone())).copied();
        let heads = times.iter().filter(|((app, _), _)| *app == App::Head);
        heads
            .filter_map(|((_, route), head)| screen_paint::judge(route, base(route), *head))
            .collect()
    }
}

/// The Chrome of the machine, which CI uses in place of the pinned one, in the order of the install step there.
fn machine_browser() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let names = [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
    ];
    let mut files = names
        .iter()
        .flat_map(|name| std::env::split_paths(&path).map(move |folder| folder.join(name)));
    files.find(|file| file.is_absolute() && file.is_file())
}

type MakeStep = fn(String) -> Step;

/// The path of a route as a browser writes it, with its query and its hash.
fn browser_path(origin: &str, route: &str) -> String {
    let (path, rest) = split_address(route);
    Url::parse(origin).map_or_else(
        |_| route.to_owned(),
        |mut url| {
            url.set_path(path);
            format!("{}{rest}", url.path())
        },
    )
}

/// No server takes a connection at the address of the app.
fn is_silent(origin: &str) -> bool {
    let addresses = Url::parse(origin)
        .ok()
        .and_then(|url| url.socket_addrs(|| None).ok());
    addresses.is_some_and(|all| {
        all.iter()
            .all(|one| TcpStream::connect_timeout(one, Duration::from_secs(1)).is_err())
    })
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

/// The name of one host, or of all hosts below a name of two parts or more.
fn is_open_host(text: &str) -> bool {
    let name = text.strip_prefix("*.").unwrap_or(text);
    let is_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    name.contains('.') && name.split('.').all(is_part)
}

/// Nothing listens there. The browser asks this proxy for each address outside this machine, so no such call leaves it.
pub(crate) const NOWHERE: &str = "http://127.0.0.1:9";
/// The addresses of this machine, which need no proxy. The first word takes away the list of the browser itself, which also lets the addresses of the nearest network out, and there the settings of a cloud machine can stand.
pub(crate) const OWN: &str = "<-loopback>,localhost,*.localhost,127.0.0.0/8,[::1],";
/// A page can send the packets of a video call, which no proxy carries.
pub(crate) const NO_PACKETS: &str = "--force-webrtc-ip-handling-policy=disable_non_proxied_udp";
const MOST_HOSTS: usize = 10;

/// The one line that names the hosts whose calls were blocked.
fn blocked_line(hosts: &BTreeSet<String>) -> Option<String> {
    if hosts.is_empty() {
        return None;
    }
    let named: Vec<&str> = hosts.iter().take(MOST_HOSTS).map(String::as_str).collect();
    let more = match hosts.len() - named.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    Some(format!(
        "screen: not judged: what the pages show with an answer of {}{more}, because the browser blocks each call that leaves this machine; so a part that is empty or shows an error can come from that. To let the pages call one of them, add --open <host>",
        named.join(", ")
    ))
}

/// Why the browser is not signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoSignIn {
    Page(u16),
    /// The number of the step, from 1.
    Step(usize),
    /// The page of the sign-in leads to another address, which must not get the name and the secret.
    OtherAddress,
    /// The element that proves the sign-in is there before it.
    AlreadyShown,
    /// The element that proves the sign-in did not come.
    NoProof,
    SavedNothing,
    StillSaving,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    NoStart,
    NoAnswer,
    /// Nothing listens at this address.
    NoServer(String),
    /// The words of the call, and the start of an answer that is no text.
    NoText(String, String),
    /// A stop signal came first.
    Interrupted,
    NoBrowser(NoBrowser),
    /// The number of the step, from 1.
    Step(usize),
    /// The page does not show the element that it must show.
    NotShown(String),
    SignIn(NoSignIn),
    SameAsPlain,
    /// A later opening showed another page than the first one.
    OtherPage,
    /// The way to the first elements that differ.
    Unstable(Vec<String>),
    Unread(Unread),
}

impl From<Unread> for Why {
    fn from(unread: Unread) -> Self {
        Why::Unread(unread)
    }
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
        if let Why::NoServer(origin) = &self.why {
            return write!(
                out,
                "{app}: nothing listens at {origin}, so no page is measured; start this app first"
            );
        }
        let screen = screen_text(&self.route, self.state.as_deref(), self.width);
        write!(out, "{app} {screen}: ")?;
        match &self.why {
            Why::NoStart => out.write_str("the browser tool did not start"),
            Why::NoAnswer => write!(
                out,
                "the browser tool gave no answer in {} seconds",
                CALL_TIME.as_secs()
            ),
            Why::NoServer(_) => Ok(()),
            Why::NoText(call, start) => write!(
                out,
                "the browser tool answers {call} with bytes that are no text: {start}"
            ),
            Why::Interrupted => out.write_str("the run was stopped before this screen was measured"),
            Why::NoBrowser(fault) => fault.fmt(out),
            Why::Step(number) => {
                write!(out, "step {number} of the state does not work on this page")
            }
            Why::NotShown(element) => write!(
                out,
                "the page does not show {element}, which --see says that it must show"
            ),
            Why::SignIn(NoSignIn::Page(status)) => {
                write!(out, "the page of the sign-in answers with status {status}")
            }
            Why::SignIn(NoSignIn::Step(number)) => {
                write!(out, "step {number} of the sign-in does not work on its page")
            }
            Why::SignIn(NoSignIn::OtherAddress) => out.write_str(
                "the page of the sign-in leads to another address than that of the app, so nothing was typed there",
            ),
            Why::SignIn(NoSignIn::AlreadyShown) => out.write_str(
                "the page shows the last --see of the sign-in before the sign-in, so it proves nothing; name an element that only the signed-in view has",
            ),
            Why::SignIn(NoSignIn::NoProof) => out.write_str(
                "the last --see of the sign-in did not come. Look if the name and the secret are right for this app, and if the signed-in view has that element",
            ),
            Why::SignIn(NoSignIn::StillSaving) => write!(
                out,
                "the page of the sign-in still has open work in its database after {} seconds",
                SIGN_IN_TIME.as_secs()
            ),
            Why::SignIn(NoSignIn::SavedNothing) => write!(
                out,
                "the page saved nothing in {} seconds after the steps of the sign-in: no cookie, no storage and no entry in its database, and a new opening does not show the last --see of the sign-in",
                SIGN_IN_TIME.as_secs()
            ),
            Why::OtherPage => out.write_str(
                "a later opening shows another page than the first one, such as a sign-in page, so a part of the page is not measured",
            ),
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

pub(crate) fn screen_text(route: &str, state: Option<&str>, width: u32) -> String {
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
    /// The open page holds its requests for data. The tool starts a new browser when its start scripts change.
    holds: Cell<bool>,
    app: App,
    /// No step changes data of the app, so the steps of a state may run again to judge it in time.
    keeps_data: bool,
    /// The last sign-in ended on another origin, so a page behind it cannot be held.
    signed_elsewhere: Cell<bool>,
    /// What the passes in time left out, and if the last capture left out a part that another run could judge.
    unchecked: RefCell<BTreeSet<String>>,
    is_partial: Cell<bool>,
    /// What the first opening of the screen showed, for each later one.
    first: RefCell<Option<Visit>>,
    /// The hosts that a page may call, for the browser.
    open: String,
    /// The hosts whose calls were blocked since the start of this capture, also of a page that was not measured.
    blocked: RefCell<BTreeSet<String>>,
}

/// What a later opening of a page must show again, so that no other page is read in its place.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Visit {
    status: u16,
    at: String,
    headings: Vec<String>,
    password: bool,
}

impl<'a> Browser<'a> {
    /// The browser with the number `at`, from 0, of those that one app has at once.
    fn new(app: App, at: usize, tool: &'a Path, plan: &'a Plan) -> Result<Self, CheckError> {
        let folder = connection_folder()?;
        fs::write(folder.path().join(SETTINGS_FILE), "{}").map_err(io)?;
        fs::write(folder.path().join(START_FILE), start_script(None, "")).map_err(io)?;
        Ok(Self {
            tool,
            program: plan.browser.as_deref(),
            session: format!("he-{}-{at}", app.word()),
            folder,
            holds: Cell::new(false),
            app,
            keeps_data: plan.is_data_kept,
            signed_elsewhere: Cell::new(false),
            unchecked: RefCell::new(BTreeSet::new()),
            is_partial: Cell::new(false),
            first: RefCell::new(None),
            open: plan.open_hosts(),
            blocked: RefCell::new(BTreeSet::new()),
        })
    }

    /// The tool reads settings from the folder where it starts, so it starts beside its own file.
    fn call(&self, words: &[&str], input: &str) -> Result<String, Why> {
        let folder = self.tool.parent().ok_or(Why::NoStart)?;
        let mut command = tool_command(self.tool, folder);
        let mut scripts = self.folder.path().join(START_FILE).into_os_string();
        if self.holds.get() {
            scripts.push(",");
            scripts.push(self.folder.path().join(HOLD_FILE));
        }
        command
            .env("AGENT_BROWSER_SOCKET_DIR", self.folder.path())
            .env("AGENT_BROWSER_NO_WEBMCP", "1")
            // Else the tool itself, past the proxy of the page, reads a list of Chrome versions from Google at each start.
            .env("AGENT_BROWSER_NO_VERSION_CHECK", "1")
            .env("AGENT_BROWSER_PROXY", NOWHERE)
            .env("AGENT_BROWSER_PROXY_BYPASS", format!("{OWN}{}", self.open))
            .env("AGENT_BROWSER_ARGS", format!("{SITES_APART},{NO_PACKETS}"))
            .env(
                "AGENT_BROWSER_CONFIG",
                self.folder.path().join(SETTINGS_FILE),
            )
            .env("AGENT_BROWSER_INIT_SCRIPTS", scripts);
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
            let mut bytes = Vec::new();
            let read = stdout.read_to_end(&mut bytes);
            send.send(read.map(|_| bytes))
        });
        // A stopped run still closes its browser.
        let is_close = words == ["close"];
        let last = Instant::now() + CALL_TIME;
        let answer = loop {
            match receive.recv_timeout(STOP_TIME) {
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < last => {
                    if !is_close && is_given_up() {
                        break Err(Why::Interrupted);
                    }
                }
                answer => break answer.map_err(|_| Why::NoAnswer),
            }
        };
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
            Ok(Ok(bytes)) => String::from_utf8(bytes).map_err(|error| {
                let start: Vec<u8> = error.as_bytes().iter().copied().take(SHOWN_BYTES).collect();
                Why::NoText(words.join(" "), start.escape_ascii().to_string())
            }),
            Ok(Err(_)) => Err(Why::NoAnswer),
            Err(why) => Err(why),
        }
    }

    /// Notes the hosts whose calls were blocked on the open page.
    fn note_blocked(&self) {
        let told = self.call(&["network", "requests"], "");
        let hosts = told.ok().and_then(|told| screen_page::blocked(&told).ok());
        let hosts = hosts.unwrap_or_default().into_values();
        self.blocked.borrow_mut().extend(hosts);
    }

    fn act(&self, words: &[&str]) -> Result<(), Why> {
        done(&self.call(words, "")?).map_err(Why::Unread)
    }

    /// The next page then opens in a new browser, with no cookie and no storage of an earlier page.
    fn close(&self) {
        let file = self.folder.path().join(format!("{}.pid", self.session));
        let daemon = fs::read_to_string(file).ok();
        let _ = self.call(&["close"], "");
        if let Some(daemon) = daemon.and_then(|text| text.trim().parse().ok()) {
            reap(daemon);
        }
    }

    fn eval(&self, script: &str) -> Result<String, Why> {
        self.call(&["eval", "--stdin"], script)
    }

    /// Opens the page, takes the steps and waits until it stands still. The page does not hear the click with the number `dead` and no key after it.
    fn show(
        &self,
        asked: &Asked<'_>,
        steps: &[Step],
        entry: Entry<'_>,
        dead: Option<usize>,
    ) -> Result<(), Why> {
        self.open(asked, steps, entry, dead, false)
    }

    fn open(
        &self,
        asked: &Asked<'_>,
        steps: &[Step],
        entry: Entry<'_>,
        dead: Option<usize>,
        holds: bool,
    ) -> Result<(), Why> {
        let width = asked.width.to_string();
        let address = format!("{}{}", asked.origin, asked.path);
        self.close();
        let start = start_script(asked.state, asked.path);
        fs::write(self.folder.path().join(START_FILE), start).map_err(|_| Why::NoStart)?;
        self.holds.set(holds);
        if holds {
            // The sign-in asks for data too, so a page behind one holds nothing until the sign-in has ended.
            let after = entry.sign_in.map_or("false", |_| "true");
            let script = HOLD_SCRIPT.replace("AFTER_SIGN_IN", after);
            fs::write(self.folder.path().join(HOLD_FILE), script).map_err(|_| Why::NoStart)?;
        }
        let started = self.call(&["open", "about:blank"], "")?;
        done(&started).map_err(|why| match why {
            Unread::ToolFailed => Why::NoBrowser(NoBrowser::read(&started)),
            why => Why::Unread(why),
        })?;
        // The tool tells each command and answer to every account that asks its stream.
        self.act(&["stream", "disable"])?;
        self.act(&["set", "viewport", &width, PAGE_HEIGHT])?;
        if let Some(sign_in) = entry.sign_in {
            self.sign_in(asked.origin, sign_in)?;
            if holds {
                done(&self.eval("sessionStorage.setItem('hard-eng-hold', '')")?)?;
            }
        }
        let opened = self.call(&["open", &address], "")?;
        if let Err(why) = done(&opened) {
            return Err(self
                .refused_page(&address, &opened)
                .unwrap_or(Why::Unread(why)));
        }
        // What the page must show can come with the data that is held.
        if holds {
            self.quiet(ANSWER_TIME)?;
            self.check_visit(false)?;
        } else {
            self.answered(entry)?;
            self.check_visit(true)?;
            self.see_all(entry)?;
        }
        for (at, step) in steps.iter().enumerate() {
            if dead == Some(at) {
                done(&self.eval(BLOCK_SCRIPT)?).map_err(Why::Unread)?;
            }
            self.take_step(step).map_err(|why| match why {
                Why::Unread(Unread::ToolFailed) => Why::Step(at + 1),
                why => why,
            })?;
        }
        if !steps.is_empty() {
            self.answered(entry)?;
            self.see_all(entry)?;
        }
        if asked.state == Some(LATE_VIEW) {
            done(&self.eval(LAST_TRY_SCRIPT)?).map_err(Why::Unread)?;
        }
        if holds {
            // A page that waits for its data may move for as long as it waits.
            return Ok(());
        }
        is_still(&self.eval(SETTLE_SCRIPT)?).map_err(Why::Unread)
    }

    /// A page that the server answers with an error status and no body is no page to the browser.
    fn refused_page(&self, address: &str, opened: &str) -> Option<Why> {
        if !opened.contains("ERR_HTTP_RESPONSE_CODE_FAILURE") {
            return None;
        }
        let requests = self.call(&["network", "requests"], "").ok()?;
        let sent = sent(&requests).ok()?;
        let page = sent
            .iter()
            .rfind(|one| one.resource_type == "Document" && one.url == address)?;
        Some(Why::Unread(match page.status? {
            404 | 410 => Unread::PageMissing,
            status => Unread::PageStatus(status),
        }))
    }

    fn told(&self, script: &str) -> Result<String, Why> {
        Ok(said(&self.eval(script)?)?)
    }

    fn visit(&self) -> Result<Visit, Why> {
        serde_json::from_str(&self.told(VISIT_SCRIPT)?).map_err(|_| Unread::AnswerForm.into())
    }

    /// Compares the loaded page with the first opening of the screen. A full opening also has its headings, which can come with a timer.
    fn check_visit(&self, is_full: bool) -> Result<(), Why> {
        let mut first = self.first.borrow_mut();
        let Some(first) = first.as_ref() else {
            if is_full {
                let mut now = self.visit()?;
                self.told(READY_SCRIPT)?;
                now.headings.extend(self.visit()?.headings);
                *first = Some(now);
            }
            return Ok(());
        };
        let start = Instant::now();
        loop {
            let now = self.visit()?;
            if now.status != first.status {
                return Err(Unread::PageStatus(now.status).into());
            }
            if now.at != first.at {
                return Err(Unread::PageMoved.into());
            }
            let has_both = !now.headings.is_empty() && !first.headings.is_empty();
            let is_other = has_both && !now.headings.iter().any(|one| first.headings.contains(one));
            if !is_full || !is_other && (first.password || !now.password) {
                return Ok(());
            }
            if start.elapsed() > TIMER_TIME {
                return Err(Why::OtherPage);
            }
            std::thread::sleep(POLL_TIME);
        }
    }

    /// The page stops its late timers, so that it is read at one moment. What it is waited for can come with one.
    fn free_timers(&self) -> Result<(), Why> {
        done(&self.eval(FREE_SCRIPT)?).map_err(Why::Unread)
    }

    fn is_there(&self, element: &str) -> Result<bool, Why> {
        is_shown(&self.call(&["is", "visible", element], "")?).map_err(Why::Unread)
    }

    /// Timers run free only for an element that is not there yet, because a counter would then never stop.
    fn see_all(&self, entry: Entry<'_>) -> Result<(), Why> {
        for element in entry.see {
            if self.is_there(element)? {
                continue;
            }
            self.free_timers()?;
            self.act(&["wait", element]).map_err(|why| match why {
                Why::Unread(Unread::ToolFailed) => Why::NotShown(element.clone()),
                why => why,
            })?;
        }
        Ok(())
    }

    /// The tool takes a page for quiet while a request is still without an answer, so the requests are read too.
    fn answered(&self, entry: Entry<'_>) -> Result<(), Why> {
        let limit = match entry.see {
            [] => ANSWER_TIME,
            _ => NAMED_TIME,
        };
        if self.quiet(limit)? || !entry.see.is_empty() {
            return Ok(());
        }
        Err(Why::Unread(Unread::PageIsWaiting))
    }

    /// Ends when no request came or waited for some time. False when one has waited for the whole limit. The tool's own wait for a quiet network never ends on a page that starts a worker.
    fn quiet(&self, limit: Duration) -> Result<bool, Why> {
        self.act(&["wait", "--load", "load"])?;
        let start = Instant::now();
        let mut last = (0, start);
        let mut waits = None;
        // The number of requests at which the page last had no work left.
        let mut idle = None;
        let mut has_left = false;
        let mut workers = Vec::new();
        loop {
            let requests = self.call(&["network", "requests"], "")?;
            let mut now = screen_page::waiting(&requests, &workers).map_err(Why::Unread)?;
            if now.1 {
                workers = screen_page::workers(&self.eval(screen_page::WORKERS_SCRIPT)?)
                    .map_err(Why::Unread)?;
                now = screen_page::waiting(&requests, &workers).map_err(Why::Unread)?;
            }
            if now.1 {
                let from = *waits.get_or_insert_with(Instant::now);
                if from.elapsed() > limit {
                    return Ok(false);
                }
            } else {
                waits = None;
                // A page that asks again and again is never quiet, and stands between two of its requests.
                if start.elapsed() > limit || idle == Some(now.0) {
                    return Ok(true);
                }
                if last.1.elapsed() > QUIET_TIME && now.0 == last.0 {
                    // Scripts that still work can ask for more, so the requests are read once more after them.
                    match self.told(screen_page::IDLE_SCRIPT) {
                        Ok(_) => {
                            idle = Some(now.0);
                            continue;
                        }
                        // A page that goes to another address at this moment has no answer, one time.
                        Err(_) if !has_left => has_left = true,
                        Err(why) => return Err(why),
                    }
                    last = (now.0, Instant::now());
                }
            }
            if now.1 || now.0 != last.0 {
                last = (now.0, Instant::now());
            }
            std::thread::sleep(POLL_TIME);
        }
    }

    /// The look when the last click and each key after it do nothing, or with no step when none is a click. A later step that then fails proves that the click does something.
    fn dead_look(
        &self,
        asked: &Asked<'_>,
        steps: &[Step],
        entry: Entry<'_>,
    ) -> Result<Option<String>, Why> {
        let is_judged = |at: &usize| match (steps.get(*at), steps.get(at + 1)) {
            // The tool goes to a field before it fills it, so the click there adds nothing and cannot be dead.
            (
                Some(Step::Click(clicked)),
                Some(Step::Fill(filled, _) | Step::FillSecret(filled, ..)),
            ) => clicked != filled,
            (Some(step), _) => step.is_click(),
            _ => false,
        };
        let shown = match (0..steps.len()).rev().find(is_judged) {
            Some(last) => self.show(asked, steps, entry, Some(last)),
            None => self.show(asked, &[], entry, None),
        };
        match shown {
            Err(Why::Step(_)) => return Ok(None),
            shown => shown?,
        }
        look(&self.eval(&look_script())?)
            .map(Some)
            .map_err(Why::Unread)
    }

    /// A page that is not the same each time it opens also looks different after a dead click. So the look with the dead click is taken two times: here, or with `is_compared` in the second capture.
    fn measure(
        &self,
        origin: &str,
        shown: &Shown<'_>,
        is_proved: bool,
        is_compared: bool,
    ) -> Result<Capture, Vec<Why>> {
        let path = browser_path(origin, shown.route);
        let (asked, steps) = &asked(origin, &path, shown);
        let entry = Entry::of(shown);
        let one = |why| vec![why];
        self.first.take();
        let dead_look = if is_proved && !steps.is_empty() {
            let first = self.dead_look(asked, steps, entry).map_err(one)?;
            if !is_compared
                && first.is_some()
                && self.dead_look(asked, steps, entry).map_err(one)? != first
            {
                return Err(one(self.unstable(asked, steps, entry)));
            }
            first
        } else {
            None
        };
        self.show(asked, steps, entry, None).map_err(one)?;
        let is_late = self.told(LATE_SCRIPT).map_err(one)? == "true";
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
        let mut capture = capture(asked, audit, &answers)
            .map_err(|all| all.into_iter().map(Why::Unread).collect::<Vec<_>>())?;
        capture.dead_look = dead_look;
        capture.blocked.append(&mut self.blocked.borrow_mut());
        // A view stands for the page while its data is away, so only what it shows is judged.
        if asked.state.is_some_and(screen_page::is_view) {
            return Ok(capture);
        }
        let is_loaded = asks_data(&requests).map_err(|why| one(Why::Unread(why)))?;
        self.add_in_time(asked, shown, is_loaded, &mut capture)
            .map_err(one)?;
        if is_late {
            // A stored capture would not tell of this again.
            self.is_partial.set(true);
            let screen = screen_text(asked.route, asked.state, asked.width);
            self.unchecked.borrow_mut().insert(format!(
                "{screen}: not checked: what the page brings with a timer of more than 1 s, so it is judged without it"
            ));
        }
        Ok(capture)
    }

    /// What only the open page at other widths, other media and other moments shows.
    fn add_in_time(
        &self,
        asked: &Asked<'_>,
        shown: &Shown<'_>,
        is_loaded: bool,
        capture: &mut Capture,
    ) -> Result<(), Why> {
        let (entry, steps) = (
            Entry::of(shown),
            shown.state.map_or(&[][..], |(_, all)| all),
        );
        let page = Flow {
            browser: self,
            asked,
            entry,
        };
        let screen = screen_text(asked.route, asked.state, asked.width);
        let may_step = steps.is_empty() || self.keeps_data;
        let unchecked = |line: String| self.unchecked.borrow_mut().insert(line);
        self.is_partial.set(false);
        let mut found = screen_flow::reduced(&page)?;
        for &width in shown.ends {
            let end = Asked { width, ..*asked };
            if !self.add_end(&end, steps, entry, may_step, capture)? {
                unchecked(format!(
                    "{screen}: not checked after a resize to {width} px: a fault shows there, and to read it on a new page the steps would run again"
                ));
            }
        }
        if !steps.is_empty() {
            if may_step {
                found.extend(screen_flow::stepped(&page, steps, is_loaded)?);
            } else {
                unchecked(format!(
                    "{screen}: not checked: the steps were not judged in time, because they would run again and can change data of the app; --steps-keep-data says that no step does"
                ));
            }
        } else if is_loaded {
            if entry.sign_in.is_some() && self.signed_elsewhere.get() {
                self.is_partial.set(true);
                unchecked(format!(
                    "{} {screen}: not checked: the loading view, because the sign-in ends on another origin, so the data requests of the page cannot be held",
                    self.app.word()
                ));
            } else {
                found.extend(screen_flow::loading(&page)?);
            }
        }
        Ok(capture.note(found)?)
    }

    /// A resize costs far less than a load. A fault that it shows is read again on a fresh page, because a script can set a width at load. False when that would run steps that may not run again.
    fn add_end(
        &self,
        end: &Asked<'_>,
        steps: &[Step],
        entry: Entry<'_>,
        may_step: bool,
        capture: &mut Capture,
    ) -> Result<bool, Why> {
        let width = end.width.to_string();
        self.act(&["set", "viewport", &width, PAGE_HEIGHT])?;
        is_still(&self.eval(SETTLE_SCRIPT)?).map_err(Why::Unread)?;
        let read = || Resized::read(&self.eval(&resized_script())?, end.width).map_err(Why::Unread);
        let mut found = read()?;
        if !found.is_clean() {
            if !may_step {
                return Ok(false);
            }
            self.show(end, steps, entry, None)?;
            found = read()?;
        }
        capture.add(found).map_err(Why::Unread)?;
        Ok(true)
    }
}

/// The browser with one page. The requests for data of a page are held from its start.
pub(crate) struct Flow<'a> {
    browser: &'a Browser<'a>,
    asked: &'a Asked<'a>,
    entry: Entry<'a>,
}

impl Flow<'_> {
    pub(crate) fn open_held(&self) -> Result<(), Why> {
        self.browser.open(self.asked, &[], self.entry, None, true)
    }

    pub(crate) fn call(&self, words: &[&str], input: &str) -> Result<String, Why> {
        self.browser.call(words, input)
    }

    pub(crate) fn take_step(&self, step: &Step) -> Result<(), Why> {
        self.browser.take_step(step)
    }

    pub(crate) fn check_page(&self) -> Result<(), Why> {
        self.browser.check_visit(true)
    }
}

/// What comes before the steps of a state.
#[derive(Clone, Copy)]
struct Entry<'a> {
    sign_in: Option<&'a SignIn>,
    see: &'a [String],
}

impl<'a> Entry<'a> {
    fn of(shown: &Shown<'a>) -> Self {
        Self {
            sign_in: shown.sign_in,
            // An element of the full view is not there without the data.
            see: if is_view(shown) { &[] } else { shown.see },
        }
    }
}

impl Browser<'_> {
    fn take_step(&self, step: &Step) -> Result<(), Why> {
        if let Step::See(element) = step {
            if self.is_there(element)? {
                return Ok(());
            }
            self.free_timers()?;
            return self.perform(step);
        }
        // A chain of timers or frames ends first, so that the step comes at the same moment of each opening.
        self.told(STEP_SCRIPT)?;
        match self.perform(step) {
            // What the step is for can come late, with an answer or with a timer that is held.
            Err(Why::Unread(Unread::ToolFailed)) => {
                self.answered(Entry {
                    sign_in: None,
                    see: &[],
                })?;
                if self.told(READY_SCRIPT)? == "held" {
                    done(&self.eval(FLUSH_SCRIPT)?).map_err(Why::Unread)?;
                }
                self.perform(step)
            }
            taken => taken,
        }
    }

    fn perform(&self, step: &Step) -> Result<(), Why> {
        if let Step::Drag(from, to) = step {
            screen_drag::drag(|words, input| self.call(words, input), from, to)?;
            return Ok(());
        }
        match step.script() {
            Some(script) => is_filled(&self.eval(&script)?).map_err(Why::Unread),
            None => self.act(&step.words()),
        }
    }

    fn saved(&self) -> Result<Saved, Why> {
        let page = self.eval(SAVED_SCRIPT)?;
        Saved::read(&page, &self.call(&["cookies", "get"], "")?).map_err(Why::Unread)
    }

    /// Signs in, waits until the page shows the element that proves it, and then until the page has saved it, also in its own database. The next page then opens in the same browser.
    fn sign_in(&self, origin: &str, sign_in: &SignIn) -> Result<(), Why> {
        let fault = |why| Err(Why::SignIn(why));
        let address = format!("{origin}{}", browser_path(origin, &sign_in.route));
        self.act(&["open", &address])?;
        self.quiet(ANSWER_TIME)?;
        let before = self.saved()?;
        if !(200..300).contains(&before.status) {
            return fault(NoSignIn::Page(before.status));
        }
        if before.origin != origin {
            return fault(NoSignIn::OtherAddress);
        }
        let Some((Step::See(proof), steps)) = sign_in.steps.split_last() else {
            return fault(NoSignIn::NoProof);
        };
        if self.is_there(proof)? {
            return fault(NoSignIn::AlreadyShown);
        }
        self.free_timers()?;
        for (at, step) in steps.iter().enumerate() {
            match self.take_step(step) {
                Err(Why::Unread(Unread::ToolFailed)) => return fault(NoSignIn::Step(at + 1)),
                taken => taken?,
            }
        }
        let see_proof = || match self.act(&["wait", proof]) {
            Err(Why::Unread(Unread::ToolFailed)) => Ok(false),
            seen => seen.map(|()| true),
        };
        // A step can open another page.
        self.free_timers()?;
        if !see_proof()? {
            return fault(NoSignIn::NoProof);
        }
        // What the page asks for after its last step can bring what it saves.
        self.quiet(ANSWER_TIME)?;
        let start = Instant::now();
        let mut last = (before.digest.clone(), start);
        let end = loop {
            let now = self.saved()?;
            if now.digest != last.0 {
                last = (now.digest.clone(), Instant::now());
            }
            let is_saved = now.digest != before.digest;
            let is_late = start.elapsed() > SIGN_IN_TIME;
            let rest = if now.timer.is_zero() {
                QUIET_TIME
            } else {
                // A loaded machine runs a timer late.
                TIMER_TIME.max(now.timer + 2 * QUIET_TIME)
            };
            if is_saved && now.is_quiet && (is_late || last.1.elapsed() > rest) {
                break now.origin;
            }
            if is_late && !now.is_quiet {
                return fault(NoSignIn::StillSaving);
            }
            if is_late {
                // A server can keep the cookie that the page had before. Then a new opening still shows the proof.
                self.act(&["reload"])?;
                if !see_proof()? {
                    return fault(NoSignIn::SavedNothing);
                }
                break now.origin;
            }
            std::thread::sleep(POLL_TIME);
        };
        self.signed_elsewhere.set(end != origin);
        self.quiet(ANSWER_TIME)?;
        self.note_blocked();
        for words in [
            &["console", "--clear"][..],
            &["errors", "--clear"],
            &["network", "requests", "--clear"],
        ] {
            self.act(words)?;
        }
        Ok(())
    }

    /// The audit and the page script read the page one after the other, so both count only when the page looks the same before and after.
    fn audited_page(&self) -> Result<(Audit, String), Vec<Why>> {
        let one = |why| vec![why];
        let unread = |why| vec![Why::Unread(why)];
        for _ in 0..STEADY_ROUNDS {
            let before = look(&self.eval(&look_script()).map_err(one)?).map_err(unread)?;
            let audit = self
                .call(&["a11y", "--tags", AUDIT_TAGS], "")
                .map_err(one)?;
            let mut parts = AuditParts::read(&audit).map_err(unread)?;
            while let Some(selector) = parts.next_part().map_err(unread)? {
                let words = ["a11y", "--tags", AUDIT_TAGS, "--selector", &selector];
                let batch = serde_json::json!([words]).to_string();
                let part = self
                    .call(&["batch", "--omit-command"], &batch)
                    .map_err(one)?;
                parts.add(&part).map_err(unread)?;
            }
            let audit = parts.whole().map_err(unread)?;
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
        self.unstable(&asked, steps, Entry::of(shown))
    }

    fn unstable(&self, asked: &Asked<'_>, steps: &[Step], entry: Entry<'_>) -> Why {
        let take = || -> Result<_, Why> {
            self.show(asked, steps, entry, None)?;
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
    /// Each page of an app that does not run fails for that one reason, so it is told once, with the address.
    fn without_server(self, plan: &Plan) -> Self {
        let Self::NotMeasured(mut missed) = self else {
            return self;
        };
        for (app, origin) in [(App::Base, &plan.base), (App::Head, &plan.head)] {
            if !is_silent(origin) {
                continue;
            }
            let mut is_told = false;
            for one in missed.iter_mut().filter(|one| one.app == app) {
                one.why = Why::NoServer(origin.clone());
            }
            missed.retain(|one| one.app != app || !std::mem::replace(&mut is_told, true));
        }
        Self::NotMeasured(missed)
    }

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
    moved: BTreeMap<Place, Vec<String>>,
    /// Each screen of the head that looks the same while its data waits and after it failed.
    pub no_error_view: Vec<Place>,
    /// Each shared part of the site that a page of the head does not show, although it should.
    pub lost: Vec<Lost>,
    /// The new pages whose shared parts are not judged, for lack of pages beside them.
    pub uncompared: Vec<String>,
    /// What the passes in time did not judge in either app.
    unchecked: BTreeSet<String>,
    /// The hosts whose calls the browser did not let out of this machine.
    pub blocked: BTreeSet<String>,
    /// The new faults that only the engine of Safari shows.
    pub in_safari: Vec<String>,
    /// The pages of the head that stay white too long at the speed of a phone.
    pub white: Vec<String>,
}

impl Outcome {
    /// The first elements that are not the same in both apps.
    pub fn what_moved(&self, place: &Place) -> &[String] {
        self.moved.get(place).map_or(&[], Vec::as_slice)
    }

    fn old_lines(&self) -> Vec<String> {
        let old = self.judged.old_findings().iter();
        old.map(|seen| {
            let screen = screen_text(&seen.route, seen.state.as_deref(), seen.width);
            let finding = &seen.finding;
            format!("{screen}, {}: {}", finding.part, fault_text(&finding.fault))
        })
        .collect()
    }

    /// Each screen whose data fails in both apps, so that it can be the error view of the app.
    fn without_data(&self) -> BTreeSet<Place> {
        let fails = |fault: &Fault| {
            matches!(
                fault,
                Fault::FailedRequest {
                    kind: RequestKind::Data,
                    ..
                }
            )
        };
        let old = self.judged.old_findings().iter();
        old.filter(|seen| fails(&seen.finding.fault))
            .map(|seen| (seen.route.clone(), seen.state.clone(), seen.width))
            .collect()
    }
}

impl Outcome {
    pub fn new_lines(&self) -> Vec<String> {
        let line = |(new, widths): (&New, _)| {
            let line = new_line(new, |key| self.ways.get(key));
            listed(line, &new.seen, &widths)
        };
        let all = by_fault(self.judged.new_findings(), |new| &new.seen);
        all.into_iter().map(line).collect()
    }

    /// What is told and does not block, also what was not checked.
    pub fn told_lines(&self) -> Vec<String> {
        self.told_lines_but(&[])
    }

    /// The pages that ask for a sign-in.
    pub fn sign_in_pages(&self) -> BTreeSet<&str> {
        let told = self.judged.told().iter();
        let asking = told.filter(|seen| seen.finding.is_sign_in_page());
        asking.map(|seen| seen.route.as_str()).collect()
    }

    /// The told lines, with no word of a failed request for the screens of `said`, which have their own line.
    fn told_lines_but(&self, said: &[Place]) -> Vec<String> {
        let is_said = |seen: &Seen| {
            let is_failure = matches!(
                seen.finding.fault,
                Fault::Layout {
                    rule: Rule::AfterFailure,
                    ..
                }
            );
            is_failure && said.contains(&(seen.route.clone(), seen.state.clone(), seen.width))
        };
        let (unchecked, told): (Vec<&Seen>, Vec<&Seen>) = self
            .judged
            .told()
            .iter()
            .filter(|seen| !is_said(seen) && !seen.finding.is_sign_in_page())
            .partition(|seen| seen.finding.is_unchecked());
        let line = |(seen, widths): (&Seen, _)| {
            let screen = screen_text(&seen.route, seen.state.as_deref(), seen.width);
            let fault = fault_text(&seen.finding.fault);
            listed(
                format!("{screen}, {}: {fault}", seen.finding.part),
                seen,
                &widths,
            )
        };
        let all = by_fault(told, |seen| seen);
        let mut lines: Vec<String> = all
            .into_iter()
            .map(|(seen, widths)| line((seen, widths)))
            .collect();
        lines.extend(unchecked_line(&unchecked));
        lines.extend(self.unchecked.iter().cloned());
        lines
    }
}

/// The line with each width that shows its fault in place of the width of one capture.
fn listed(line: String, seen: &Seen, widths: &BTreeSet<u32>) -> String {
    if widths.len() < 2 {
        return line;
    }
    let one = screen_text(&seen.route, seen.state.as_deref(), seen.width);
    let all = one.replace(
        &format!(" at {} px", seen.width),
        &format!(" at {} px", width_list(widths)),
    );
    line.replacen(&one, &all, 1)
}

/// One line for each text of which no one can tell the contrast.
fn unchecked_line(all: &[&Seen]) -> Option<String> {
    let mut screens: BTreeMap<(&str, Option<&str>), BTreeSet<u32>> = BTreeMap::new();
    let mut texts = BTreeSet::new();
    for seen in all {
        let screen = (seen.route.as_str(), seen.state.as_deref());
        screens.entry(screen).or_default().insert(seen.width);
        texts.insert((screen, &seen.finding));
    }
    let named: Vec<String> = screens
        .into_iter()
        .map(|((route, state), widths)| {
            let state = state
                .map(|state| format!(" in state {state}"))
                .unwrap_or_default();
            format!("{route}{state} at {} px", width_list(&widths))
        })
        .collect();
    (!texts.is_empty()).then(|| {
        format!(
            "contrast not checked for {} texts at {}",
            texts.len(),
            named.join("; ")
        )
    })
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
        is_signed: shown.sign_in.is_some(),
    };
    (asked, shown.state.map_or(&[], |(_, steps)| steps))
}

fn is_view(shown: &Shown<'_>) -> bool {
    shown
        .state
        .is_some_and(|(name, _)| screen_page::is_view(name))
}

/// What one app shows.
#[derive(Default)]
struct Taken {
    found: Vec<CaptureFacts>,
    missed: Vec<NotMeasured>,
    alone: Vec<NotMeasured>,
    ways: BTreeMap<String, String>,
    looks: BTreeMap<Place, String>,
    shapes: BTreeMap<Place, Shapes>,
    no_error_view: Vec<Place>,
    shared: screen_frame::Seen,
    unchecked: BTreeSet<String>,
    measured: usize,
    stored: usize,
    blocked: BTreeSet<String>,
}

impl Taken {
    fn keep(&mut self, mut capture: Capture) {
        self.blocked.append(&mut capture.blocked);
        let facts = capture.facts;
        for (place, way) in capture.ways {
            let key = way_key(&facts.route, facts.state.as_deref(), facts.width, &place);
            self.ways.insert(key, way);
        }
        let place = (facts.route.clone(), facts.state.clone(), facts.width);
        self.shapes.insert(place.clone(), capture.shapes);
        self.shared.insert(place.clone(), capture.shared);
        self.looks.insert(place, capture.look);
        self.found.push(facts);
    }

    fn forget(&mut self, route: &str) {
        self.missed.retain(|one| one.route != route);
        self.alone.retain(|one| one.route != route);
        self.found.retain(|one| one.route != route);
        self.no_error_view.retain(|(one, ..)| one != route);
        self.looks.retain(|(one, ..), _| one != route);
        self.shapes.retain(|(one, ..), _| one != route);
        self.shared.retain(|(one, ..), _| one != route);
    }

    /// Whether the page scrolls sideways at this place, which is a fault of its own.
    fn is_wide(&self, (route, state, width): &Place) -> bool {
        let own =
            |one: &&CaptureFacts| (&one.route, &one.state, one.width) == (route, state, *width);
        self.found.iter().filter(own).any(|one| {
            let mut findings = one.findings.iter();
            findings.any(|one| matches!(one.fault, Fault::Overflow { .. }))
        })
    }

    fn miss(&mut self, app: App, shown: &Shown<'_>, all: Vec<Why>, is_new: bool) {
        let list = if is_new {
            &mut self.alone
        } else {
            &mut self.missed
        };
        list.extend(all.into_iter().map(|why| NotMeasured {
            app,
            route: shown.route.into(),
            state: shown.state.map(|(name, _)| name.into()),
            width: shown.width,
            why,
        }));
    }
}

/// Measures each route at each width in both apps, plain and in each state, and judges the head against the base.
pub fn run(plan: &Plan, tool: &Path, kept: Option<&Kept<'_>>) -> Result<Outcome, Stopped> {
    let take = |app: App, origin: &str| take_app(app, origin, plan, tool, kept);
    let phone = safari::width(&plan.widths);
    let look = plan.safari.as_deref().zip(phone);
    let mut look =
        look.map(|(program, width)| safari::Look::new(program, width, plan.open_hosts()));
    let pages = plan.safari_pages(&plan.head);
    let (base, head) = std::thread::scope(|scope| {
        let base = scope.spawn(|| take(App::Base, &plan.base));
        if let Some(look) = &mut look {
            scope.spawn(|| look.first(&pages));
        }
        let head = take(App::Head, &plan.head);
        (base.join(), head)
    });
    let mut base = base.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let mut head = head?;
    // Nobody asked for this page, so one that the base cannot show, such as a page that leads on to another, stops nothing.
    if let Some(route) = &plan.beside
        && let Some(missed) = base.missed.iter().find(|one| one.route == *route)
    {
        println!(
            "screen: left out the added --route {route}, so an old fault of a shared part can count as new: {missed}"
        );
        base.forget(route);
        head.forget(route);
    }
    let blocked = &base.blocked | &head.blocked;
    // It is said now, because a page that was not measured can lack the answer of such a host.
    if let Some(line) = blocked_line(&blocked) {
        println!("{line}");
    }
    let is_old = |one: &NotMeasured| {
        let same = |old: &NotMeasured| {
            (&old.route, &old.state, old.width, &old.why)
                == (&one.route, &one.state, one.width, &one.why)
        };
        one.state.as_deref().is_some_and(screen_page::is_view) && base.alone.iter().any(same)
    };
    head.missed.retain(|one| !is_old(one));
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
    let safari = look.map_or_else(safari::Told::default, |look| {
        let pages = plan.safari_pages(&plan.base).into_iter().zip(pages);
        look.judge(&pages.collect::<Vec<_>>(), |route| {
            let place = (route.to_owned(), None, phone.unwrap_or_default());
            safari::Chrome {
                base: base.shapes.get(&place),
                head: head.shapes.get(&place),
                is_wide: head.is_wide(&place),
            }
        })
    });
    if let Some(why) = &safari.silent {
        println!("{}", safari::silent_line(why));
    }
    let white = plan.white_pages(kept);
    let changed: Vec<Place> = head
        .looks
        .iter()
        .filter(|(place, look)| base.looks.get(*place) != Some(*look))
        .map(|(place, _)| place.clone())
        .collect();
    let what = |place: &Place| {
        let shapes = base.shapes.get(place).zip(head.shapes.get(place));
        let told = shapes.map_or_else(Vec::new, |(base, head)| moved(base, head));
        (place.clone(), told)
    };
    let moved = changed.iter().map(what).collect();
    let facts = Facts {
        head: std::mem::take(&mut head.found),
        base: std::mem::take(&mut base.found),
    };
    let screens = Screens::new(&facts).map_err(Stopped::Refused)?;
    let judged = judge(&screens);
    if let Some(folder) = &plan.pictures
        && judged.new_findings().is_empty()
    {
        pictures::take(plan, tool, folder, &changed, (&base, &head))
            .map_err(|error| Stopped::NoFolder(error.to_string()))?;
    }
    Ok(Outcome {
        judged,
        alone: base.alone,
        measured: base.measured + head.measured,
        stored: base.stored + head.stored,
        ways: head.ways,
        moved,
        no_error_view: head.no_error_view,
        changed,
        lost: screen_frame::lost(&base.shared, &head.shared),
        uncompared: screen_frame::uncompared(&base.shared, &head.shared),
        unchecked: &(&base.unchecked | &head.unchecked) | &safari.unchecked,
        blocked,
        in_safari: safari.new,
        white,
    })
}

/// The new faults that stay new whatever the missing screens show.
fn known_faults(base: &Taken, head: Taken) -> Vec<String> {
    let both = |facts: &&CaptureFacts| {
        let place = (facts.route.clone(), facts.state.clone(), facts.width);
        base.looks.contains_key(&place)
    };
    let facts = Facts {
        head: head.found.iter().filter(both).cloned().collect(),
        base: base.found.clone(),
    };
    // A blank view that stops the run already says that the page shows nothing while its data loads.
    let is_said = |new: &&New| {
        let seen = &new.seen;
        let is_blank = matches!(
            seen.finding.fault,
            Fault::Layout {
                rule: Rule::BlankLoading,
                ..
            }
        );
        is_blank
            && head.missed.iter().any(|one| {
                one.state.as_deref() == Some(VIEWS[0])
                    && one.why == Why::Unread(Unread::PageBlank)
                    && (&one.route, one.width) == (&seen.route, seen.width)
            })
    };
    let Ok(screens) = Screens::new(&facts) else {
        return Vec::new();
    };
    judge(&screens)
        .new_findings()
        .iter()
        .filter(|new| matches!(new.cause, Cause::CleanAtBase | Cause::WorseThanBase))
        .filter(|new| !is_said(new))
        .map(|new| new_line(new, |key| head.ways.get(key)))
        .collect()
}

/// This run takes in each process that a tool leaves running, so that the memory booking counts the browsers. Their entries are removed once they have ended.
#[cfg(target_os = "linux")]
fn hold_daemons() -> Result<(), CheckError> {
    nix::sys::prctl::set_child_subreaper(true)
        .map_err(|error| CheckError(format!("the browsers cannot be counted: {error}")))
}

#[cfg(not(target_os = "linux"))]
fn hold_daemons() -> Result<(), CheckError> {
    Ok(())
}

/// The daemon of a closed browser ends at once. Without this a long run gathers entries until the machine starts no process any more.
#[cfg(target_os = "linux")]
fn reap(daemon: i32) {
    use nix::sys::wait::{WaitPidFlag, WaitStatus, waitpid};
    // A number of 0 or less means other processes than one.
    if daemon <= 0 {
        return;
    }
    let daemon = nix::unistd::Pid::from_raw(daemon);
    let end = Instant::now() + END_TIME;
    while matches!(
        waitpid(daemon, Some(WaitPidFlag::WNOHANG)),
        Ok(WaitStatus::StillAlive)
    ) && Instant::now() < end
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    for pid in ended_strangers() {
        let _ = waitpid(nix::unistd::Pid::from_raw(pid), Some(WaitPidFlag::WNOHANG));
    }
}

/// The ended children that this process took in. One that it started itself is in its session or leads one, and is waited for elsewhere.
#[cfg(target_os = "linux")]
fn ended_strangers() -> Vec<i32> {
    let read = |name: &str| {
        let stat = fs::read_to_string(Path::new("/proc").join(name).join("stat")).ok()?;
        let (_, rest) = stat.rsplit_once(')')?;
        let words: Vec<&str> = rest.split_whitespace().take(4).collect();
        let [state, parent, _, session] = words[..] else {
            return None;
        };
        let [parent, session] = [parent, session].map(|text| text.parse::<i32>().ok());
        Some((state == "Z", parent?, session?))
    };
    let Some((_, _, own)) = read("self") else {
        return Vec::new();
    };
    let me = nix::unistd::getpid().as_raw();
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|entry| {
        let name = entry.file_name();
        let pid = name.to_str()?.parse().ok()?;
        let (is_ended, parent, session) = read(name.to_str()?)?;
        (is_ended && parent == me && session != own && session != pid).then_some(pid)
    })
    .collect()
}

#[cfg(not(target_os = "linux"))]
fn reap(_daemon: i32) {}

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

/// One browser of one app, and what it counts.
struct Taker<'a> {
    app: App,
    origin: &'a str,
    plan: &'a Plan,
    browser: Browser<'a>,
    kept: Option<KeptApp<'a>>,
    measured: usize,
    stored: usize,
}

type Take = Result<Capture, Vec<Why>>;

/// Takes the screens, each browser the next one that no other has, and gives them in the order of the list.
fn in_turns(takers: &mut [Taker<'_>], screens: &[Shown<'_>]) -> Vec<Take> {
    let next = AtomicUsize::new(0);
    let turns = |taker: &mut Taker<'_>| {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(shown) = screens.get(at) else {
                return done;
            };
            done.push((at, taker.take(shown)));
        }
    };
    let mut done: Vec<(usize, Take)> = std::thread::scope(|scope| {
        let threads: Vec<_> = takers
            .iter_mut()
            .map(|taker| scope.spawn(|| turns(taker)))
            .collect();
        let joined = threads.into_iter().flat_map(|thread| {
            // A screen that a broken thread took must not count as measured.
            thread
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        });
        joined.collect()
    });
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, take)| take).collect()
}

/// Two screens with steps at once would act on one app, and a second sign-in can end the first one. So these go one by one, unless the caller says that no step changes data. A step can change data of the app, so each plain page comes before the first state.
fn take_app(
    app: App,
    origin: &str,
    plan: &Plan,
    tool: &Path,
    kept: Option<&Kept<'_>>,
) -> Result<Taken, Stopped> {
    let plains = plan.widths.iter().flat_map(|&width| {
        plan.routes.iter().map(move |route| Shown {
            route,
            state: None,
            width,
            sign_in: plan.told.sign_in(route),
            see: plan.told.see.get(route).map_or(&[], Vec::as_slice),
            ends: if plan.has_ends {
                screen_layout::ends(width)
            } else {
                &[]
            },
        })
    });
    let (open, signed): (Vec<_>, Vec<_>) =
        plains.partition(|shown| shown.sign_in.is_none() || plan.is_data_kept);
    let views = if plan.has_views { VIEWS.len() } else { 0 };
    let most = (open.len() * (1 + views)).clamp(1, MOST_BROWSERS);
    let mut takers = (0..plan.browsers.clamp(1, most))
        .map(|at| {
            Ok(Taker {
                app,
                origin,
                plan,
                browser: Browser::new(app, at, tool, plan)?,
                kept: kept.map(|kept| kept.of(app)),
                measured: 0,
                stored: 0,
            })
        })
        .collect::<Result<Vec<_>, CheckError>>()
        .map_err(|error| Stopped::NoFolder(error.to_string()))?;
    let mut taken = Taken::default();
    let mut plains = Vec::new();
    let takes = in_turns(&mut takers, &open);
    let mut all: Vec<_> = open.into_iter().zip(takes).collect();
    let takes = in_turns(takers.get_mut(..1).unwrap_or_default(), &signed);
    all.extend(signed.into_iter().zip(takes));
    for (shown, take) in all {
        match take {
            Ok(plain) => plains.push((shown, plain)),
            Err(all) => {
                let is_new = app == App::Base && is_only_missing(&all);
                taken.miss(app, &shown, all, is_new);
            }
        }
    }
    let states: Vec<Vec<Shown<'_>>> = plains
        .iter()
        .map(|(shown, _)| {
            let states = plan.told.states.get(shown.route).into_iter().flatten();
            let states = states.map(|(name, steps)| Shown {
                state: Some((name, steps)),
                ..*shown
            });
            states.collect()
        })
        .collect();
    let at_once = if plan.is_data_kept { takers.len() } else { 1 };
    let mut takes = in_turns(
        takers.get_mut(..at_once).unwrap_or_default(),
        &states.concat(),
    )
    .into_iter();
    let mut full = Vec::new();
    for ((plain_shown, plain), states) in plains.into_iter().zip(states) {
        for (shown, take) in states.iter().zip(takes.by_ref()) {
            // A state can go to a view and come back, and then it looks like the plain page. It has no dead look
            // when a later step proves its click.
            let is_dead = |capture: &Capture| capture.dead_look.as_ref() == Some(&capture.look);
            match take {
                Ok(capture) if app == App::Head && is_dead(&capture) => {
                    taken.miss(app, shown, vec![Why::SameAsPlain], false);
                }
                Ok(capture) => taken.keep(capture),
                Err(all) => {
                    let is_new = app == App::Base && is_only_a_step(&all);
                    taken.miss(app, shown, all, is_new);
                }
            }
        }
        full.push((plain_shown, plain));
    }
    if plan.has_views {
        take_views(app, &mut takers, plan, &full, &mut taken);
    }
    for (_, plain) in full {
        taken.keep(plain);
    }
    taken.unchecked = takers
        .iter()
        .flat_map(|taker| taker.browser.unchecked.take())
        .collect();
    let left = takers.iter().flat_map(|taker| taker.browser.blocked.take());
    taken.blocked.extend(left);
    taken.measured = takers.iter().map(|taker| taker.measured).sum();
    taken.stored = takers.iter().map(|taker| taker.stored).sum();
    Ok(taken)
}

/// Takes each page while its data does not come and after it failed. A view that looks like the full page needs no data from the page, so it is no view of its own. That requests fail in it is no fault.
fn take_views(
    app: App,
    takers: &mut [Taker<'_>],
    plan: &Plan,
    full: &[(Shown<'_>, Capture)],
    taken: &mut Taken,
) {
    let views = full.iter().flat_map(|(shown, plain)| {
        let state = |name| Shown {
            state: Some((name, &[])),
            ..*shown
        };
        VIEWS.map(|name| (state(name), plain))
    });
    let (open, signed): (Vec<_>, Vec<_>) =
        views.partition(|(shown, _)| shown.sign_in.is_none() || plan.is_data_kept);
    for (views, count) in [(open, takers.len()), (signed, 1)] {
        let shown: Vec<Shown<'_>> = views.iter().map(|(shown, _)| *shown).collect();
        let takers = takers.get_mut(..count).unwrap_or_default();
        let mut takes = in_turns(takers, &shown);
        // A page that can ask again is also taken after its last try, and one that changes in the time of its tries only then.
        let may_ask_again = |take: &Take| take.as_ref().map_or(true, |view| view.may_ask_again);
        let late: Vec<usize> = (1..takes.len())
            .step_by(VIEWS.len())
            .filter(|at| may_ask_again(&takes[*at]))
            .collect();
        let again: Vec<Shown<'_>> = late
            .iter()
            .map(|at| Shown {
                state: Some((LATE_VIEW, &[])),
                ..shown[*at]
            })
            .collect();
        let mut views = views;
        for (at, take) in late.into_iter().zip(in_turns(takers, &again)) {
            let (shown, plain) = views[at];
            if is_same_view(&takes[at], &take) {
                continue;
            }
            if takes[at].is_err() || is_same_view(&takes[at - 1], &takes[at]) {
                takes[at] = take.map(|mut view| {
                    view.facts.state = shown.state.map(|(name, _)| name.to_owned());
                    view
                });
                continue;
            }
            let late = Shown {
                state: Some((LATE_VIEW, &[])),
                ..shown
            };
            views.push((late, plain));
            takes.push(take);
        }
        for at in (1..shown.len()).step_by(VIEWS.len()) {
            let is_full = matches!(&takes[at], Ok(view) if view.look == views[at].1.look);
            if !is_full && is_same_view(&takes[at - 1], &takes[at]) {
                let Shown { route, width, .. } = shown[at];
                let state = shown[at].state.map(|(name, _)| name.to_owned());
                taken.no_error_view.push((route.to_owned(), state, width));
            }
        }
        for ((shown, plain), take) in views.into_iter().zip(takes) {
            match take {
                Ok(capture) if capture.look == plain.look => {}
                Ok(mut capture) => {
                    let is_own = |fault: &Fault| {
                        !matches!(
                            fault,
                            Fault::ConsoleError { .. } | Fault::FailedRequest { .. }
                        )
                    };
                    capture.facts.findings.retain(|one| is_own(&one.fault));
                    taken.keep(capture);
                }
                // A view that shows nothing in both apps is old, so the base only tells it.
                Err(all) => taken.miss(app, &shown, all, app == App::Base),
            }
        }
    }
}

fn is_same_view(one: &Take, other: &Take) -> bool {
    match (one, other) {
        (Ok(one), Ok(other)) => one.look == other.look,
        (Err(one), Err(other)) => one == other,
        _ => false,
    }
}

impl Taker<'_> {
    /// A screen that is given up still names the hosts that its page called in vain.
    fn with_blocked(&self, take: Take) -> Take {
        if take.is_err() {
            self.browser.note_blocked();
        }
        take
    }

    /// Only a capture that is the same two times is stored, and a state only when its steps change no data.
    fn take(&mut self, shown: &Shown<'_>) -> Take {
        if is_given_up() {
            return Err(vec![Why::Interrupted]);
        }
        // A view has no steps, so it changes no data.
        let is_plain = shown.state.is_none() || is_view(shown);
        let kept = self
            .kept
            .as_ref()
            .filter(|_| is_plain || self.plan.is_data_kept);
        let is_proved = self.app == App::Head;
        if let Some(capture) = kept.and_then(|kept| kept.read(shown, is_proved)) {
            self.stored += 1;
            return Ok(capture);
        }
        let is_compared =
            kept.is_some() || self.plan.digests.is_some() && (is_plain || self.plan.is_data_kept);
        let may_repeat = is_plain || self.plan.is_data_kept;
        let take = || {
            self.browser
                .measure(self.origin, shown, is_proved, is_compared)
        };
        let measure = || {
            let first = take();
            let is_lost =
                matches!(&first, Err(all) if all[..] == [Why::Unread(Unread::AnswerLost)]);
            if !is_lost || !may_repeat {
                return self.with_blocked(first);
            }
            let name = screen_text(shown.route, shown.state.map(|(name, _)| name), shown.width);
            println!(
                "{} {name}: the answer of the browser tool was lost, so this screen is taken again",
                self.app.word()
            );
            self.with_blocked(take())
        };
        let filled = [
            shown.state.map_or(&[][..], |(_, steps)| steps),
            shown.sign_in.map_or(&[][..], |sign_in| &sign_in.steps),
        ];
        let measure = || Ok::<_, Vec<Why>>(without_secrets(measure()?, &filled));
        let mut capture = measure()?;
        if is_compared {
            let second = measure()?;
            capture = match agreed(self.app, &capture, &second) {
                Some(agreed) => agreed,
                None => third(self.app, shown, [&capture, &second], &measure()?)
                    .ok_or_else(|| vec![self.browser.unstable_screen(self.origin, shown)])?,
            };
        }
        // A capture from the store says nothing of a part that was left out, so such a one is not stored.
        if let Some(kept) = kept.filter(|_| !self.browser.is_partial.get()) {
            kept.save(shown, is_proved, &capture);
        }
        self.measured += 1;
        Ok(capture)
    }
}

/// The capture without the values of the secrets that a step fills, which a page can put into an address.
fn without_secrets(mut capture: Capture, steps: &[&[Step]]) -> Capture {
    for step in steps.iter().copied().flatten() {
        for way in capture.ways.values_mut() {
            *way = step.hidden(way);
        }
    }
    capture
}

/// The one of two captures that a third one agrees with. A page can differ one time in a hundred, and that must not end the whole run.
fn third(app: App, shown: &Shown<'_>, two: [&Capture; 2], last: &Capture) -> Option<Capture> {
    let found = two.into_iter().find_map(|one| agreed(app, one, last))?;
    let name = screen_text(shown.route, shown.state.map(|(name, _)| name), shown.width);
    println!("told: {name}: one of three captures differed, so the two that are the same count");
    Some(found)
}

fn is_time(finding: &Finding) -> bool {
    matches!(
        finding.fault,
        Fault::Layout {
            rule: Rule::SlowTap | Rule::LongFrame | Rule::OpenJump,
            ..
        }
    )
}

/// The way to an element, and the first and last place of a part that jumped.
fn split_way(way: &str) -> (&str, Option<[&str; 4]>) {
    let split = way
        .strip_suffix(')')
        .and_then(|way| way.rsplit_once(" ("))
        .and_then(|(way, places)| {
            let places: Vec<&str> = places.split(' ').collect();
            Some((way, <[&str; 4]>::try_from(places).ok()?))
        });
    split.map_or((way, None), |(way, places)| (way, Some(places)))
}

/// The capture with no trace of the times of its steps, at each of the places of `times`.
fn without_times(capture: &Capture, times: &[&Finding]) -> Capture {
    let mut left = capture.clone();
    // A page can end before its last call goes out.
    left.blocked.clear();
    left.facts.findings.retain(|one| !is_time(one));
    for way in left.ways.values_mut() {
        *way = split_way(way).0.to_owned();
    }
    for one in times {
        let element = element_of(one).unwrap_or_default();
        let is_there =
            |other: &Finding| other.part == one.part && element_of(other) == Some(element);
        if left.facts.findings.iter().any(is_there) {
            continue;
        }
        left.ways.remove(&place_key(&one.part, element));
        if let Some(part) = left.facts.measured.get_mut(&one.part) {
            part.elements.remove(element);
            if part.elements.is_empty() && part.print == Print::OwnContent {
                left.facts.measured.remove(&one.part);
            }
        }
    }
    left
}

/// The first capture, when the second one is the same apart from the times of the steps. A slow tap, a long task
/// and a jump come and go with the load of the machine, so each counts only when both captures have it. A jump that
/// the base shows once is old.
fn agreed(app: App, first: &Capture, second: &Capture) -> Option<Capture> {
    let found = first.facts.findings.iter().chain(&second.facts.findings);
    let times: Vec<&Finding> = found.filter(|one| is_time(one)).collect();
    if without_times(first, &times) != without_times(second, &times) {
        return None;
    }
    let is_in = |capture: &Capture, one: &Finding| {
        capture
            .facts
            .findings
            .iter()
            .any(|other| one.is_same(other))
    };
    let is_kept = |one: &Finding| app == App::Base && one.is_jump();
    if times
        .iter()
        .any(|one| !is_kept(one) && (!is_in(first, one) || !is_in(second, one)))
    {
        println!(
            "told: a step was slow, or a part of the page jumped, in one capture and not in the other, so it does not block"
        );
    }
    let mut agreed = first.clone();
    agreed.blocked.extend(second.blocked.iter().cloned());
    agreed
        .facts
        .findings
        .retain(|one| !is_time(one) || is_in(second, one) || is_kept(one));
    let missed = second.facts.findings.iter();
    let missed = missed.filter(|one| is_kept(one) && !is_in(first, one));
    agreed.facts.findings.extend(missed.cloned());
    Some(agreed)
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
        Fault::Layout {
            element,
            rule,
            amount,
            resized,
        } => {
            let text = screen_layout::text(*rule, element, *amount);
            match resized {
                Some(width) => format!("{text} after a resize to {width} px"),
                None => text,
            }
        }
        Fault::Undecided { element, check } => {
            let check = match check {
                Check::Contrast => "contrast",
                Check::Touch => "touch size",
            };
            format!("the audit cannot decide the {check} of {element}")
        }
        Fault::Audit { element, rule } => {
            let step = match rule.as_str() {
                "scrollable-region-focusable" => {
                    ": no key can scroll this box; give it role=\"region\", an aria-label and tabIndex={0}"
                }
                _ => "",
            };
            format!("{element} breaks the accessibility rule {rule}{step}")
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
                RequestKind::SignedOut => "a request for data of a page with no sign-in",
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
        Cause::NotAtBase => {
            "no base page shows this element; when a page that the change leaves alone has this part, name that page with --route too"
        }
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
        | Fault::Undecided { element, .. }
        | Fault::Audit { element, .. }
        | Fault::Layout { element, .. } => Some(element),
        Fault::FailedRequest { digest, .. } => Some(digest),
        Fault::ConsoleError { .. } => None,
    }
}

/// The measured faults whose own text does not say what would be enough.
fn limit_text(fault: &Fault) -> Option<&'static str> {
    match fault {
        Fault::Contrast { .. } => Some("4.5, or 3 for large text"),
        Fault::TouchSize { .. } | Fault::TouchSpace { .. } => Some("24 px"),
        _ => None,
    }
}

fn new_line<'a>(new: &New, way: impl Fn(&str) -> Option<&'a String>) -> String {
    let (seen, part) = (&new.seen, &new.seen.finding.part);
    let state = seen.state.as_deref();
    let limit = limit_text(&seen.finding.fault)
        .map(|limit| format!("; the limit is {limit}"))
        .unwrap_or_default();
    let was = new
        .was
        .as_ref()
        .map(|was| format!(": {}", fault_text(&was.fault)))
        .unwrap_or_default();
    let is_jump = seen.finding.is_jump();
    let way = element_of(&seen.finding)
        .and_then(|element| {
            let place = place_key(part, element);
            way(&way_key(&seen.route, state, seen.width, &place))
        })
        .map(|way| match seen.finding.fault {
            Fault::FailedRequest { .. } => format!("; its address is {way}"),
            Fault::Layout {
                rule: Rule::LongFrame,
                ..
            } => format!("; its script is {way}"),
            _ => match split_way(way) {
                (way, Some([left, top, last_left, last_top])) if is_jump => {
                    format!("; at {} px from {left},{top} to {last_left},{last_top}; find it with {way}",
                    seen.width)
                }
                (way, _) => format!("; find it with {way}"),
            },
        })
        .unwrap_or_default();
    format!(
        "{}, {part}: {}{limit}; {}{was}{way}",
        screen_text(&seen.route, state, seen.width),
        fault_text(&seen.finding.fault),
        cause_text(new.cause)
    )
}

/// Where a system keeps its fonts and the choice between them.
fn font_places() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let own = [
        ".fonts",
        ".fonts.conf",
        ".local/share/fonts",
        ".config/fontconfig",
        "Library/Fonts",
    ];
    let shared = [
        "/etc/fonts",
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/Library/Fonts",
        "/System/Library/Fonts",
    ];
    let own = own.iter().filter_map(|one| Some(home.as_ref()?.join(one)));
    own.chain(shared.map(PathBuf::from)).collect()
}

/// The digest of the name, size and time of each font file. Text is wider in another font, so a capture belongs to its fonts.
fn fonts(places: &[PathBuf]) -> String {
    let mut found = BTreeSet::new();
    let mut folders = BTreeSet::new();
    let mut waiting = places.to_vec();
    while let Some(path) = waiting.pop() {
        let Ok(held) = fs::metadata(&path) else {
            continue;
        };
        if held.is_dir() {
            // A link can lead back to a folder above.
            if fs::canonicalize(&path).is_ok_and(|real| folders.insert(real)) {
                let inside = fs::read_dir(&path).into_iter().flatten().flatten();
                waiting.extend(inside.map(|one| one.path()));
            }
            continue;
        }
        found.insert(format!(
            "{path:?} {} {:?}",
            held.len(),
            held.modified().ok()
        ));
    }
    let lines: Vec<String> = found.into_iter().collect();
    tools::sha256_hex(lines.join("\n").as_bytes())
}

const TOOL: &str = "agent-browser";
const BROWSER: &str = "chrome-headless-shell";
const FREE_SCRIPT: &str = "window[Symbol.for('hard-eng')]?.freeTimers?.()";
/// Ends when no chain of timers or frames of the page still runs.
const READY_SCRIPT: &str = "window[Symbol.for('hard-eng')].ready()";
const STEP_SCRIPT: &str = "window[Symbol.for('hard-eng')].ready(true)";
const FLUSH_SCRIPT: &str = "window[Symbol.for('hard-eng')].flush()";
/// Whether the page holds a timer that can still bring content.
const LATE_SCRIPT: &str = "String(window[Symbol.for('hard-eng')].late())";
/// Numbers in a heading can change between two openings.
const VISIT_SCRIPT: &str = r#"JSON.stringify({status: performance.getEntriesByType("navigation")[0]?.responseStatus ?? 0, at: location.origin + location.pathname, headings: [...document.querySelectorAll("h1, h2, [role=heading]")].map((one) => one.textContent.replace(/[\d\s]+/g, " ").trim()).filter(Boolean), password: document.querySelector("input[type=password]") !== null})"#;
/// So much of an answer that is no text is shown.
const SHOWN_BYTES: usize = 40;

static GIVEN_UP: AtomicBool = AtomicBool::new(false);

/// Ends the measuring soon, because an app has ended.
pub(crate) fn give_up() {
    GIVEN_UP.store(true, Ordering::SeqCst);
}

pub(crate) fn is_given_up() -> bool {
    booking::is_stopping() || GIVEN_UP.load(Ordering::SeqCst)
}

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

    /// The pinned browser, where somebody has installed it by its name.
    fn browser(&self, store: &Store) -> Result<Option<PathBuf>, tools::ToolsError> {
        self.by_name(BROWSER, store)
    }

    /// Whether the tool can be installed on this machine.
    fn has(&self, tool: &str) -> bool {
        let tool = self.lock.tools.get(tool);
        tool.is_some_and(|tool| tool.platforms.contains_key(self.platform))
    }

    fn by_name(&self, tool: &str, store: &Store) -> Result<Option<PathBuf>, tools::ToolsError> {
        match tools::verified(&self.lock, tool, self.platform, &self.data, Some(store)) {
            Ok(program) => Ok(Some(program)),
            Err(tools::ToolsError::NotInstalled { .. } | tools::ToolsError::NoPlatform { .. }) => {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn sources(&self, plan: &Plan, store: &Store) -> Option<Result<Sources, tools::ToolsError>> {
        let [base, head] = plan.digests.clone()?;
        let program = plan.browser.as_deref()?;
        let real = fs::canonicalize(program).ok()?;
        let folder = real.parent()?;
        let name = program.file_name()?.as_encoded_bytes();
        let name = tools::sha256_hex(&[name, fonts(&font_places()).as_bytes()].concat());
        let read = || {
            Ok(Sources {
                base,
                head,
                tool: tools::pin(&self.lock, TOOL, self.platform)?.content_sha256,
                browser: tools::content_hash_with(folder, Some(store))?,
                program: name.clone(),
                open: plan.open.iter().cloned().collect::<Vec<_>>().join(" "),
            })
        };
        Some(read())
    }
}

pub fn command(words: &[&str]) -> ExitCode {
    let plan = match Plan::read(words) {
        Ok(plan) => plan,
        Err(bad) => {
            for one in bad {
                eprintln!("hard-eng: {one}");
            }
            eprintln!("{USAGE}\n{NOT_JUDGED}");
            return ExitCode::from(2);
        }
    };
    let project = screen_frame::Project {
        root: ".".into(),
        app: None,
    };
    measured(plan, None, &project)
}

/// The browser of a run with no `--browser`, where the pinned one is installed.
pub(crate) fn pinned_browser() -> Result<Option<PathBuf>, tools::ToolsError> {
    let installed = Installed::find()?;
    let store = Store::new(store::results(&installed.data));
    installed.browser(&store)
}

/// Says now what would stop the run for lack of the browser tool.
pub(crate) fn tool_ready() -> Result<(), tools::ToolsError> {
    let installed = Installed::find()?;
    let store = Store::new(store::results(&installed.data));
    installed.path(&store).map(drop)
}

/// Runs a plan and prints its report. `heading` is the first line of a report that has one. `project` is the one whose person answers. When its app was started by this program, the memory booking gives as many browsers as there is room for, from what earlier runs used.
pub(crate) fn measured(
    mut plan: Plan,
    heading: Option<&str>,
    project: &screen_frame::Project,
) -> ExitCode {
    // The browser starts from the folder of the tool, so its path must not depend on the present folder.
    plan.browser = plan
        .browser
        .map(|file| std::path::absolute(&file).unwrap_or(file));
    let found = Installed::find().and_then(|installed| {
        let store = Store::new(store::results(&installed.data));
        if plan.browser.is_none() {
            plan.browser = installed.browser(&store)?;
        }
        plan.safari = installed.by_name(safari::TOOL, &store)?;
        if plan.safari.is_none() && installed.has(safari::TOOL) {
            println!(
                "{}",
                safari::silent_line(
                    "it is not installed. Next step: run hard-eng tools install webkit"
                )
            );
        }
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
        Some(Err(_)) => {
            println!(
                "screen store: not used, because the folder of the browser cannot be read as the files of one browser; each page is still measured two times. Next step: run hard-eng tools install chrome-headless-shell one time and leave out --browser"
            );
            None
        }
        None => None,
    };
    // A stop signal waits until each browser is closed.
    let _until_closed = match Hashing::begin() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("hard-eng: signals cannot be read: {error}\n{NOT_JUDGED}");
            return ExitCode::FAILURE;
        }
    };
    let ran = match &project.app {
        None => Ok(run(&plan, &tool, kept.as_ref())),
        Some(_) => hold_daemons().and_then(|()| {
            booking::run(&project.root, BROWSERS, [""; 0], |lease| {
                let count = usize::try_from(lease.workers).unwrap_or(1);
                Ok(run(&plan.clone().at_once(count), &tool, kept.as_ref()))
            })
        }),
    };
    if is_given_up() {
        eprintln!("screen: stopped before each screen was measured.\n{NOT_JUDGED}");
        return ExitCode::FAILURE;
    }
    let ran = match ran {
        Ok(ran) => ran,
        Err(error) => {
            eprintln!("hard-eng: {error}\n{NOT_JUDGED}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(heading) = heading {
        println!("{heading}");
    }
    match ran {
        Ok(outcome) => report(&plan, &outcome, project),
        Err(stopped) => {
            let stopped = stopped.without_server(&plan);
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

/// The first screens in words, with the number of the others, or none for no screen.
fn named(places: &[Place]) -> Option<String> {
    let text = |(route, state, width): &Place| screen_text(route, state.as_deref(), *width);
    let mut named: Vec<String> = places.iter().take(MOST_NAMED).map(text).collect();
    match places.len() - named.len() {
        0 => {}
        1 => named.push("1 more screen".to_owned()),
        more => named.push(format!("{more} more screens")),
    }
    let last = named.pop()?;
    Some(match named.as_slice() {
        [] => last,
        named => format!("{} and {last}", named.join(", ")),
    })
}

fn report(plan: &Plan, outcome: &Outcome, project: &screen_frame::Project) -> ExitCode {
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
    for line in plan.told.role_lines(&plan.routes) {
        println!("{line}");
    }
    for place in &outcome.changed {
        let (route, state, width) = place;
        let what = match outcome.what_moved(place) {
            [] => String::new(),
            all => format!(": {}", all.join("; ")),
        };
        let place = screen_text(route, state.as_deref(), *width);
        println!("looks different from the base: {place}{what}");
    }
    let same = "the page looks as it does while its data waits, so its error view did not come or it has none";
    let without = "a request for data fails in both apps, so this can be the error view. Give the route a --see with an element of the full view";
    let has_no_see = |(route, ..): &Place| !plan.told.see.contains_key(route);
    let without_data: Vec<Place> = outcome
        .without_data()
        .into_iter()
        .filter(has_no_see)
        .collect();
    for (places, why) in [(&outcome.no_error_view, same), (&without_data, without)] {
        if let Some(named) = named(places) {
            println!("{UNPROVED}{named}: {why}");
        }
    }
    let asking: Vec<&str> = outcome.sign_in_pages().into_iter().collect();
    if !asking.is_empty() && !plan.told.has_sign_in() {
        println!(
            "{UNPROVED}the pages behind the sign-in were not measured: {} asks for one, and no --sign-in is given. Next step: start the app with test data and add to words of its entry in hard-eng.json {SIGN_IN_WORDS}",
            asking.join(", ")
        );
    }
    if plan.lists_old {
        for line in outcome.old_lines() {
            println!("old: {line}");
        }
    }
    if outcome.changed.is_empty() {
        println!("each screen looks the same as at the base");
    }
    for line in outcome.told_lines_but(&without_data) {
        println!("told: {line}");
    }
    for route in &outcome.uncompared {
        println!(
            "screen: not judged: whether the new page {route} lacks the shared header, navigation or footer; to judge it, add --route for two pages of its section that the base has"
        );
    }
    let frame = screen_frame::report(project, &outcome.lost);
    for line in &frame.allowed {
        println!("{LEFT_OUT}{line}");
    }
    let old = outcome.judged.old_findings().len();
    let counts = format!(
        "{} screens measured now, {} taken from the store",
        outcome.measured, outcome.stored
    );
    let new = [
        outcome.new_lines(),
        outcome.in_safari.clone(),
        outcome.white.clone(),
        frame.new,
    ]
    .concat();
    if new.is_empty() {
        println!("screen: {counts}, no new fault, {old} old");
        return ExitCode::SUCCESS;
    }
    for line in &new {
        eprintln!("new: {line}");
    }
    eprintln!(
        "screen: {counts}, {} new faults, {old} old. Fix each new fault.",
        new.len()
    );
    if let Some(step) = frame.step {
        eprintln!("{step}");
    }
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
