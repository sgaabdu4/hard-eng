use crate::screen::{
    CaptureFacts, Cause, Check, Facts, Fault, Judged, New, Screens, is_route, judge,
};
use crate::screen_page::{AUDIT_TAGS, Answers, Asked, Audit, Unread, capture, done};
use crate::tools;
use crate::work::tool_command;
use std::collections::BTreeSet;
use std::fmt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use url::{Host, Url};

pub const USAGE: &str = "usage: hard-eng screen --base <address> --head <address> --route <path> [--route <path>]... --width <pixels> [--width <pixels>]... [--browser <file>]";
const NOT_JUDGED: &str =
    "Nothing was judged, so no screen passed. Fix each line above and run the same command again.";
const PAGE_HEIGHT: &str = "900";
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
    Route(usize),
    Width(usize),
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
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    base: String,
    head: String,
    routes: BTreeSet<String>,
    widths: BTreeSet<u32>,
    browser: Option<PathBuf>,
}

impl Plan {
    pub fn read(words: &[&str]) -> Result<Self, Vec<BadWord>> {
        let mut bad = Vec::new();
        let (mut base, mut head, mut browser) = (Vec::new(), Vec::new(), Vec::new());
        let (mut routes, mut widths) = (Vec::new(), Vec::new());
        let mut rest = words.iter();
        while let Some(word) = rest.next() {
            let (flag, values) = match *word {
                "--base" => ("--base", &mut base),
                "--head" => ("--head", &mut head),
                "--route" => ("--route", &mut routes),
                "--width" => ("--width", &mut widths),
                "--browser" => ("--browser", &mut browser),
                _ => {
                    bad.push(BadWord::Flag);
                    continue;
                }
            };
            match rest.next() {
                Some(value) => values.push(*value),
                None => bad.push(BadWord::NoValue(flag)),
            }
        }
        for (flag, values, is_one) in [
            ("--base", &base, true),
            ("--head", &head, true),
            ("--route", &routes, false),
            ("--width", &widths, false),
            ("--browser", &browser, true),
        ] {
            if values.is_empty() && flag != "--browser" && !bad.contains(&BadWord::NoValue(flag)) {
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
        match (base, head) {
            (Some((base, _)), Some((head, _))) if bad.is_empty() => Ok(Self {
                base,
                head,
                routes: routes.into_iter().map(String::from).collect(),
                widths: read,
                browser: browser.first().map(PathBuf::from),
            }),
            _ => {
                bad.sort_unstable();
                Err(bad)
            }
        }
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    NoStart,
    NoAnswer,
    Unread(Unread),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NotMeasured {
    pub app: App,
    pub route: String,
    pub width: u32,
    pub why: Why,
}

impl fmt::Display for NotMeasured {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let app = self.app.word();
        write!(out, "{app} {} at {} px: ", self.route, self.width)?;
        match self.why {
            Why::NoStart => out.write_str("the browser tool did not start"),
            Why::NoAnswer => write!(
                out,
                "the browser tool gave no answer in {} seconds",
                CALL_TIME.as_secs()
            ),
            Why::Unread(unread) => unread.fmt(out),
        }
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

    fn measure(&self, asked: &Asked<'_>) -> Result<CaptureFacts, Vec<Why>> {
        let one = |why| vec![why];
        let width = asked.width.to_string();
        let address = format!("{}{}", asked.origin, asked.route);
        for words in [
            &["open", "about:blank"][..],
            &["set", "viewport", &width, PAGE_HEIGHT],
            &["console", "--clear"],
            &["errors", "--clear"],
            &["open", &address],
            &["wait", "--load", "networkidle"],
        ] {
            self.act(words).map_err(one)?;
        }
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
        let _ = self.call(&["close"], "");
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

/// Measures each route at each width in both apps, and judges the head against the base.
pub fn run(plan: &Plan, tool: &Path) -> Result<Judged, Stopped> {
    let mut missed = Vec::new();
    let mut measure_all = |app: App, origin: &str| {
        let browser = Browser {
            tool,
            program: plan.browser.as_deref(),
            session: format!("hard-eng-{}-{}", std::process::id(), app.word()),
        };
        let mut found = Vec::new();
        for &width in &plan.widths {
            for route in &plan.routes {
                let asked = Asked {
                    origin,
                    route,
                    width,
                };
                match browser.measure(&asked) {
                    Ok(facts) => found.push(facts),
                    Err(all) if app == App::Base && is_only_missing(&all) => {}
                    Err(all) => missed.extend(all.into_iter().map(|why| NotMeasured {
                        app,
                        route: route.clone(),
                        width,
                        why,
                    })),
                }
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
        "{} at {} px, {}: {}; {}",
        seen.route,
        seen.width,
        seen.finding.part,
        fault_text(&seen.finding.fault),
        cause_text(new.cause)
    )
}

fn browser_tool() -> Result<PathBuf, tools::ToolsError> {
    const NAME: &str = "agent-browser";
    let platform = tools::platform().ok_or_else(|| tools::ToolsError::NoPlatform {
        tool: NAME.into(),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
    })?;
    tools::binary_path(
        &tools::embedded_lock()?,
        NAME,
        platform,
        &tools::data_dir_from_env()?,
    )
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
    let tool = match browser_tool() {
        Ok(tool) => tool,
        Err(error) => {
            eprintln!("hard-eng: {error}\n{NOT_JUDGED}");
            return ExitCode::FAILURE;
        }
    };
    match run(&plan, &tool) {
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
    let screens = plan.routes.len() * plan.widths.len();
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
