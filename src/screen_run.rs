use crate::forms::is_digest;
use crate::screen::{
    CaptureFacts, Cause, Check, Facts, Fault, Judged, New, Screens, is_route, judge,
};
use crate::screen_page::{
    AUDIT_TAGS, Answers, Asked, Audit, Capture, SETTLE_SCRIPT, Unread, capture, done,
};
use crate::screen_state::{BadState, Reader, States, Step};
use crate::screen_store::{Kept, KeptApp, Shown, Sources};
use crate::store::{self, Store};
use crate::tools;
use crate::work::tool_command;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use url::{Host, Url};

pub const USAGE: &str = "usage: hard-eng screen --base <address> --head <address> --route <path> [--route <path>]... --width <pixels> [--width <pixels>]... [--browser <file>] [--base-digest <64 hex> --head-digest <64 hex>]
  after a --route: --state <name> with its steps: --click <element> | --hover <element> | --press <key> | --fill <element> <text>";
const NOT_JUDGED: &str =
    "Nothing was judged, so no screen passed. Fix each line above and run the same command again.";
pub(crate) const PAGE_HEIGHT: &str = "900";
const CALL_TIME: Duration = Duration::from_secs(60);
/// Ends the browser of a run that was stopped before it could close it.
const IDLE_TIME: &str = "2m";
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
            BadWord::Twice(flag) => write!(out, "{flag} is there two times with one value"),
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
}

impl Plan {
    pub fn read(words: &[&str]) -> Result<Self, Vec<BadWord>> {
        let mut bad = Vec::new();
        let (mut base, mut head, mut browser) = (Vec::new(), Vec::new(), Vec::new());
        let (mut routes, mut widths) = (Vec::new(), Vec::new());
        let (mut base_digest, mut head_digest) = (Vec::new(), Vec::new());
        let mut states = Reader::default();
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
        let is_kept = !base_digest.is_empty() || !head_digest.is_empty();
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
            }),
            _ => {
                bad.sort_unstable();
                Err(bad)
            }
        }
    }
}

type MakeStep = fn(String) -> Step;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    NoStart,
    NoAnswer,
    /// The number of the step, from 1.
    Step(usize),
    SameAsPlain,
    Unstable,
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
        match self.why {
            Why::NoStart => out.write_str("the browser tool did not start"),
            Why::NoAnswer => write!(
                out,
                "the browser tool gave no answer in {} seconds",
                CALL_TIME.as_secs()
            ),
            Why::Step(number) => {
                write!(out, "step {number} of the state does not work on this page")
            }
            Why::SameAsPlain => out
                .write_str("the steps change nothing that the page shows, so this is not a state"),
            Why::Unstable => out.write_str(
                "two captures of this page are not the same, so neither is stored or judged",
            ),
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
}

impl Browser<'_> {
    fn call(&self, words: &[&str], input: &str) -> Result<String, Why> {
        let mut command = tool_command(self.tool, Path::new("."));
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
        if answer.is_err() {
            let _ = child.kill();
        }
        let _ = child.wait();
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

    fn measure(&self, origin: &str, shown: &Shown<'_>) -> Result<Capture, Vec<Why>> {
        let asked = &Asked {
            origin,
            route: shown.route,
            state: shown.state.map(|(name, _)| name),
            width: shown.width,
        };
        let one = |why| vec![why];
        let width = asked.width.to_string();
        let address = format!("{}{}", asked.origin, asked.route);
        self.close();
        for words in [
            &["open", "about:blank"][..],
            &["set", "viewport", &width, PAGE_HEIGHT],
            &["open", &address],
            &["wait", "--load", "networkidle"],
        ] {
            self.act(words).map_err(one)?;
        }
        let steps = shown.state.map_or(&[][..], |(_, steps)| steps);
        for (at, step) in steps.iter().enumerate() {
            self.act(&step.words()).map_err(|why| match why {
                Why::Unread(Unread::ToolFailed) => one(Why::Step(at + 1)),
                why => one(why),
            })?;
        }
        if !steps.is_empty() {
            self.act(&["wait", "--load", "networkidle"]).map_err(one)?;
        }
        let still = self
            .call(&["eval", "--stdin"], SETTLE_SCRIPT)
            .map_err(one)?;
        done(&still).map_err(|why| one(Why::Unread(why)))?;
        let audit = self
            .call(&["a11y", "--tags", AUDIT_TAGS], "")
            .map_err(one)?;
        let audit = Audit::read(&audit).map_err(|why| one(Why::Unread(why)))?;
        let page = self
            .call(&["eval", "--stdin"], &audit.script())
            .map_err(one)?;
        let console = self.call(&["console"], "").map_err(one)?;
        let errors = self.call(&["errors"], "").map_err(one)?;
        let answers = Answers {
            page: &page,
            console: &console,
            errors: &errors,
        };
        capture(asked, audit, &answers).map_err(|all| all.into_iter().map(Why::Unread).collect())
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
    /// The number of facts that the judge refuses.
    Refused(usize),
}

impl Stopped {
    fn lines(&self) -> Vec<String> {
        match self {
            Stopped::NotMeasured(missed) => missed.iter().map(ToString::to_string).collect(),
            Stopped::Refused(count) => {
                vec![format!(
                    "the judge refuses {count} facts of the page script"
                )]
            }
        }
    }
}

/// Measures each route at each width in both apps, plain and in each state, and judges the head against the base.
pub fn run(plan: &Plan, tool: &Path, kept: Option<&Kept<'_>>) -> Result<Judged, Stopped> {
    let mut missed = Vec::new();
    let mut measure_all = |app: App, origin: &str| {
        let taker = Taker {
            app,
            origin,
            browser: Browser {
                tool,
                program: plan.browser.as_deref(),
                session: format!("hard-eng-{}-{}", std::process::id(), app.word()),
            },
            kept: kept.map(|kept| kept.of(app)),
        };
        let mut found = Vec::new();
        for &width in &plan.widths {
            for route in &plan.routes {
                taker.take_route(
                    route,
                    width,
                    plan.states.get(route),
                    &mut found,
                    &mut missed,
                );
            }
        }
        found
    };
    let base = measure_all(App::Base, &plan.base);
    let head = measure_all(App::Head, &plan.head);
    if !missed.is_empty() {
        missed.sort_unstable();
        return Err(Stopped::NotMeasured(missed));
    }
    let screens =
        Screens::new(&Facts { head, base }).map_err(|refused| Stopped::Refused(refused.len()))?;
    Ok(judge(&screens))
}

struct Taker<'a> {
    app: App,
    origin: &'a str,
    browser: Browser<'a>,
    kept: Option<KeptApp<'a>>,
}

impl Taker<'_> {
    fn take_route(
        &self,
        route: &str,
        width: u32,
        states: Option<&BTreeMap<String, Vec<Step>>>,
        found: &mut Vec<CaptureFacts>,
        missed: &mut Vec<NotMeasured>,
    ) {
        let mut miss = |state: Option<&str>, all: Vec<Why>| {
            missed.extend(all.into_iter().map(|why| NotMeasured {
                app: self.app,
                route: route.into(),
                state: state.map(String::from),
                width,
                why,
            }));
        };
        let plain = match self.take(&Shown {
            route,
            state: None,
            width,
        }) {
            Ok(plain) => plain,
            Err(all) => {
                if self.app == App::Head || !is_only_missing(&all) {
                    miss(None, all);
                }
                return;
            }
        };
        for (name, steps) in states.into_iter().flatten() {
            let state = Some((name.as_str(), steps.as_slice()));
            match self.take(&Shown {
                route,
                state,
                width,
            }) {
                Ok(capture) if self.app == App::Head && capture.look == plain.look => {
                    miss(Some(name), vec![Why::SameAsPlain]);
                }
                Ok(capture) => found.push(capture.facts),
                Err(all) if self.app == App::Base && is_only_a_step(&all) => {}
                Err(all) => miss(Some(name), all),
            }
        }
        found.push(plain.facts);
    }

    /// Only a capture that is the same two times is stored.
    fn take(&self, shown: &Shown<'_>) -> Result<Capture, Vec<Why>> {
        let Some(kept) = &self.kept else {
            return self.browser.measure(self.origin, shown);
        };
        if let Some(capture) = kept.read(shown) {
            return Ok(capture);
        }
        let capture = self.browser.measure(self.origin, shown)?;
        if self.browser.measure(self.origin, shown)? != capture {
            return Err(vec![Why::Unstable]);
        }
        kept.save(shown, &capture);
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

pub fn new_line(new: &New) -> String {
    let seen = &new.seen;
    format!(
        "{}, {}: {}; {}",
        screen_text(&seen.route, seen.state.as_deref(), seen.width),
        seen.finding.part,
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

    fn path(&self) -> Result<PathBuf, tools::ToolsError> {
        tools::binary_path(&self.lock, TOOL, self.platform, &self.data)
    }

    fn sources(&self, plan: &Plan) -> Option<Result<Sources, tools::ToolsError>> {
        let [base, head] = plan.digests.clone()?;
        let folder = plan.browser.as_deref()?.parent()?;
        let read = || {
            Ok(Sources {
                base,
                head,
                tool: tools::pin(&self.lock, TOOL, self.platform)?.content_sha256,
                browser: tools::content_hash(folder)?,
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
    let found = Installed::find().and_then(|installed| Ok((installed.path()?, installed)));
    let (tool, installed) = match found {
        Ok(found) => found,
        Err(error) => {
            eprintln!("hard-eng: {error}\n{NOT_JUDGED}");
            return ExitCode::FAILURE;
        }
    };
    let store = Store::new(store::results(&installed.data));
    let kept = match installed.sources(&plan) {
        Some(Ok(sources)) => Kept::new(&store, sources),
        Some(Err(error)) => {
            println!("screen store: not used ({error})");
            None
        }
        None => None,
    };
    match run(&plan, &tool, kept.as_ref()) {
        Ok(judged) => report(&plan, &judged),
        Err(stopped) => {
            for line in stopped.lines() {
                eprintln!("hard-eng: {line}");
            }
            eprintln!("{NOT_JUDGED}");
            ExitCode::FAILURE
        }
    }
}

fn report(plan: &Plan, judged: &Judged) -> ExitCode {
    let states: usize = plan.states.values().map(BTreeMap::len).sum();
    let screens = (plan.routes.len() + states) * plan.widths.len();
    let old = judged.old_findings().len();
    if !judged.blocks() {
        println!("screen: {screens} screens measured, no new fault, {old} old");
        return ExitCode::SUCCESS;
    }
    for new in judged.new_findings() {
        eprintln!("new: {}", new_line(new));
    }
    let new = judged.new_findings().len();
    eprintln!(
        "screen: {screens} screens measured, {new} new faults, {old} old. Fix each new fault."
    );
    ExitCode::FAILURE
}
