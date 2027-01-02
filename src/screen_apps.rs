use crate::apps::{self, Config, Ready};
use crate::booking::Hashing;
use crate::git;
use crate::screen::is_route;
use crate::screen_frame::Project;
use crate::screen_owed::{self, Owed};
use crate::screen_paint;
use crate::screen_run::{self, Plan, UNPROVED};
use crate::work::{CheckError, Tool, io};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use url::form_urlencoded;

pub(crate) const USAGE: &str = "usage: hard-eng screen --from <commit> --start <words> [--build <words>] [--base-start <words> [--base-build <words>]] [--app <dir>] [--setting <NAME>]... [--data <path>]... [--closed] [--wait <seconds>] [--root <dir>] [--route <path>]... [--width <pixels>]... [--open <host>]... [--browser <file>] [--steps-keep-data] [--views] [--old]
  after a --route: --state <name> with its steps, as in the form with --base and --head";
/// The flags of the form that starts both apps itself.
const OWN: [&str; 11] = [
    "--from",
    "--base-start",
    "--base-build",
    "--start",
    "--build",
    "--app",
    "--setting",
    "--data",
    "--closed",
    "--wait",
    "--root",
];
/// The flags that this form gives by itself.
const GIVEN: [&str; 4] = ["--base", "--head", "--base-digest", "--head-digest"];
const SHARED: [&str; 11] = [
    "--open",
    "--pictures",
    "--as",
    "--see",
    "--route",
    "--width",
    "--browser",
    "--state",
    "--click",
    "--hover",
    "--press",
];
/// The time that the browsers get to close after the apps have failed or a signal has come.
const CLOSING: Duration = Duration::from_secs(10);
const STEP: Duration = Duration::from_millis(50);

/// One flag with its values. A word that is no known flag stands alone.
fn flags<'a>(words: &'a [&'a str]) -> impl Iterator<Item = &'a [&'a str]> {
    let mut rest = words;
    std::iter::from_fn(move || {
        let flag = *rest.first()?;
        let values = match flag {
            "--closed" | "--steps-keep-data" | "--old" | "--views" => 0,
            "--drag" | "--fill" | "--fill-secret" | "--sign-in" => 2,
            _ if [&OWN[..], &GIVEN, &SHARED]
                .iter()
                .any(|all| all.contains(&flag)) =>
            {
                1
            }
            _ => 0,
        };
        let (one, left) = rest.split_at((values + 1).min(rest.len()));
        rest = left;
        Some(one)
    })
}

pub(crate) fn is_asked(words: &[&str]) -> bool {
    flags(words).any(|one| one.first().is_some_and(|flag| OWN.contains(flag)))
}

/// The command line, split by who reads each part.
#[derive(Default)]
struct Words<'a> {
    from: Vec<&'a str>,
    apps: Vec<&'a str>,
    measure: Vec<&'a str>,
    routes: BTreeSet<String>,
    own: BTreeSet<&'a str>,
    given: BTreeSet<&'a str>,
    has_browser: bool,
    keeps_data: bool,
}

impl<'a> Words<'a> {
    fn read(words: &'a [&'a str]) -> Self {
        let mut read = Self::default();
        for one in flags(words) {
            let Some(&flag) = one.first() else {
                continue;
            };
            if flag == "--from" {
                read.from.push(one.get(1).copied().unwrap_or_default());
            } else if OWN.contains(&flag) {
                read.own.insert(flag);
                read.apps.extend(one);
            } else if GIVEN.contains(&flag) {
                read.given.insert(flag);
            } else {
                if flag == "--route" {
                    read.routes.extend(one.get(1).map(|route| (*route).into()));
                }
                read.has_browser |= flag == "--browser";
                read.keeps_data |= flag == "--steps-keep-data";
                read.measure.extend(one);
            }
        }
        read
    }

    fn is_without_phone(&self) -> bool {
        let mut widths = flags(&self.measure).filter(|one| one.first() == Some(&"--width"));
        let phone = screen_paint::PHONE.to_string();
        widths.next().is_some_and(|first| {
            first.get(1) != Some(&phone.as_str())
                && !widths.any(|one| one.get(1) == Some(&phone.as_str()))
        })
    }

    fn take_browser(&mut self, program: &'a str) {
        self.has_browser = true;
        self.measure.extend(["--browser", program]);
    }

    fn mixed(&self) -> Option<String> {
        let listed =
            |flags: &BTreeSet<&str>| flags.iter().copied().collect::<Vec<&str>>().join(" and ");
        match self.from.len() {
            1 if self.from.contains(&"") => {
                Some("--from has no value. Next step: add the commit after --from.".into())
            }
            0 => Some(format!(
                "--from is missing, and {} belongs to the form that starts both apps itself. Next step: add --from <commit> and leave out --base and --head, or leave out {} and give --base and --head.",
                listed(&self.own),
                listed(&self.own)
            )),
            1 if self.given.is_empty() => None,
            1 => Some(format!(
                "--from starts both apps itself and gives their addresses and digests. Next step: run the same command again without {} and the word after it.",
                listed(&self.given)
            )),
            _ => Some("--from is given twice. Next step: give it one time.".into()),
        }
    }

    /// The words of the check, with the addresses and digests of the two apps.
    fn plan(
        &self,
        addresses: &[String; 2],
        digests: Option<&[String; 2]>,
        routes: &[String],
    ) -> Result<Plan, Vec<String>> {
        let [base, head] = addresses;
        let mut words = vec!["--base", base, "--head", head];
        words.extend(&self.measure);
        for route in routes {
            words.extend(["--route", route]);
        }
        if let Some([base, head]) = digests {
            words.extend(["--base-digest", base, "--head-digest", head]);
        }
        Plan::read(&words).map_err(|all| all.iter().map(ToString::to_string).collect())
    }

    /// Each fault of the command line that shows before any page is known.
    fn faults(&self, is_kept: bool) -> Vec<String> {
        if self.keeps_data && !is_kept {
            return vec![
                "--steps-keep-data keeps the captures of states, and only --closed with --browser <file> or the pinned browser keeps any capture. Next step: add --closed, and add --browser <file> or run hard-eng tools install chrome-headless-shell, or leave out --steps-keep-data.".into(),
            ];
        }
        let nowhere = ["http://127.0.0.1:1", "http://127.0.0.1:2"].map(String::from);
        let none = ["0".repeat(64), "0".repeat(64)];
        let route = self.routes.is_empty().then(|| "/".to_owned());
        let routes: Vec<String> = route.into_iter().collect();
        let read = self.plan(&nowhere, is_kept.then_some(&none), &routes);
        read.err().unwrap_or_default()
    }
}

/// The path that a server reads in a route, which is how the pages are named.
fn named(route: &str) -> String {
    // The two letters have a meaning of their own in a form, and none in a path.
    let text = route.replace('+', "%2B").replace('&', "%26");
    let decoded = form_urlencoded::parse(text.as_bytes()).next();
    decoded.map_or_else(
        || route.to_owned(),
        |(name, value)| match text.contains('=') {
            true => format!("{name}={value}"),
            false => name.into_owned(),
        },
    )
}

/// The route of a page as `--route` takes it.
fn written(page: &str) -> Option<String> {
    let mut route = String::new();
    for byte in page.bytes() {
        let stands = byte == b'/'
            || (byte == b' ' || byte.is_ascii_graphic())
                && is_route(&format!("/a{}a", byte as char));
        if stands {
            route.push(byte as char);
        } else {
            route.push_str(&format!("%{byte:02X}"));
        }
    }
    is_route(&route).then_some(route)
}

/// An address of a page such as `/posts/[id]` that no other page takes.
fn address(owed: &Owed, page: &str) -> Option<String> {
    ["1", "2", "x"].into_iter().find_map(|value| {
        let mut route = String::new();
        let mut open = 0_u32;
        for letter in page.chars() {
            match letter {
                '[' => {
                    if open == 0 {
                        route.push_str(value);
                    }
                    open += 1;
                }
                ']' => open = open.saturating_sub(1),
                _ if open == 0 => route.push(letter),
                _ => {}
            }
        }
        let route = written(&route)?;
        let left = owed.missing(&BTreeSet::from([named(&route)]));
        left.iter().all(|one| one.route != page).then_some(route)
    })
}

/// What the change asks for, and all that stops the run before an app starts.
#[derive(Default)]
struct Asked {
    /// Each route that the change adds, with the changed file.
    routes: BTreeMap<String, String>,
    /// The route of an old page, when each other one is new.
    beside: Option<String>,
    problems: Vec<String>,
    add: Vec<String>,
    is_dirty: bool,
    is_stuck: bool,
    not_judged: Vec<String>,
    unnamed: Option<String>,
    /// The widths of `--width` hold no phone.
    is_without_phone: bool,
}

impl Asked {
    fn pages(&mut self, owed: Owed, given: &BTreeSet<String>) {
        let mut all: BTreeSet<String> = given.iter().map(|route| named(route)).collect();
        let uncovered = owed.missing(&all);
        for page in uncovered.into_iter().filter(|one| !one.is_pattern) {
            match written(&page.route) {
                Some(route) => {
                    all.insert(page.route.clone());
                    self.routes.insert(route, page.because.clone());
                }
                None => {
                    self.is_stuck = true;
                    self.problems.push(format!(
                        "the page {} can show the change of {}, and --route cannot hold its name. Next step: rename that page.",
                        page.route, page.because
                    ));
                }
            }
        }
        self.beside = owed.beside(&all).and_then(|page| written(page));
        for page in owed.missing(&all).into_iter().filter(|one| one.is_pattern) {
            let of = format!(
                "the page {} can show the change of {}, and no --route is an address of it.",
                page.route, page.because
            );
            match address(&owed, &page.route) {
                Some(route) => {
                    self.problems.push(format!(
                        "{of} Next step: add --route {route}, or another address of this form when the app has no page there."
                    ));
                    self.add.push(format!("--route {route}"));
                }
                None => {
                    self.is_stuck = true;
                    self.problems.push(format!(
                        "{of} Next step: add a --route that this page takes and no other page does."
                    ));
                }
            }
        }
        if let Some(file) = owed
            .layout
            .as_ref()
            .filter(|_| given.iter().all(|route| named(route) == "/"))
        {
            self.is_stuck = true;
            let also = match self.is_without_phone {
                true => "",
                false => ", at the width of a phone too",
            };
            self.problems.push(format!(
                "{file} wraps other pages, and the program cannot read the router of this app, so it cannot tell which pages those are; only / is measured{also}. Next step: add a --route of a page that {file} wraps."
            ));
        }
        if owed.pages.is_empty()
            && let Some(reason) = &owed.all
        {
            if given.is_empty() {
                self.problems.push(format!(
                    "the pages of this app cannot be named: {reason}. Next step: add --route / and one --route for each further page that the change can alter."
                ));
                self.add.push("--route /".into());
            } else {
                self.unnamed = Some(reason.clone());
            }
        }
        self.not_judged = owed.not_judged;
    }

    fn last_line(&self) -> String {
        let first = if self.is_dirty {
            "commit or remove every change, then "
        } else if self.is_stuck {
            "do each next step above, then "
        } else {
            ""
        };
        let added = if self.add.is_empty() {
            String::new()
        } else {
            format!(" with these words added: {}", self.add.join(" "))
        };
        format!("screen: no app is started. Next step: {first}run the same command again{added}")
    }
}

/// The merge base that the base app starts from, HEAD, and what the change asks for.
fn ask(
    config: &Config,
    given: &BTreeSet<String>,
    is_without_phone: bool,
) -> Result<(PathBuf, String, String, Asked), CheckError> {
    let root = config.root.canonicalize().map_err(io)?;
    let compared = git::compared(&root, &config.base).map_err(|error| {
        CheckError(format!(
            "--from {}: {error}. Next step: give --from a commit that this repository has, after git fetch when it is on a remote, then run the same command again.",
            config.base
        ))
    })?;
    let base = compared.from;
    let head = git::resolve(&root, "HEAD")?;
    let mut asked = Asked {
        is_without_phone,
        ..Asked::default()
    };
    if let Err(error) = apps::refuse_dirty(&root, &head) {
        asked.is_dirty = true;
        asked.problems.push(error.0);
    }
    let [before, now] = config.starts();
    let owed = screen_owed::owed_since(
        &root,
        &base,
        &config.app,
        [&before, &now],
        &screen_owed::Before::new(),
    );
    match owed {
        Ok(owed) => asked.pages(owed, given),
        Err(error) => {
            asked.is_stuck = true;
            let step = if root.join(&config.app).is_dir() {
                "fix what this line names"
            } else {
                "give --app the folder of the app, from the root of the project"
            };
            asked.problems.push(format!("{error}. Next step: {step}."));
        }
    }
    Ok((root, base, head, asked))
}

/// The check of the pages, in a thread of its own, so that the two apps are watched while it runs.
struct Measuring(Option<JoinHandle<ExitCode>>);

impl Measuring {
    fn ended(&mut self) -> Option<ExitCode> {
        let is_done = self.0.as_ref().is_some_and(JoinHandle::is_finished);
        let done = self.0.take_if(|_| is_done)?.join();
        Some(done.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    }
}

impl Drop for Measuring {
    fn drop(&mut self) {
        if self.0.is_some() {
            screen_run::give_up();
        }
        let end = Instant::now() + CLOSING;
        while self.0.as_ref().is_some_and(|run| !run.is_finished()) && Instant::now() < end {
            std::thread::sleep(STEP);
        }
    }
}

fn tell(lines: &[String]) {
    for line in lines {
        eprintln!("hard-eng: {line}");
    }
}

fn stopped(error: &str) -> ExitCode {
    eprintln!("screen: stopped, so nothing is judged.\nhard-eng: {error}");
    if !error.contains("Next step:") {
        eprintln!("Next step: fix what the lines above name, then run the same command again.");
    }
    ExitCode::FAILURE
}

pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let mut words = Words::read(words);
    let wrong = |lines: &[String]| {
        tell(lines);
        eprintln!(
            "{USAGE}\nscreen: no app is started. Next step: fix each line above, then run the same command again."
        );
        ExitCode::from(2)
    };
    if let Some(mixed) = words.mixed() {
        return wrong(&[mixed]);
    }
    let from = words.from.first().copied().unwrap_or_default();
    // The check of the pages is the program of these apps; it runs in this process, so the word after -- is never started.
    let apps_words = [&["--base", from], &words.apps[..], &["--", "screen"]].concat();
    let parsed = apps::parse(&apps_words, |name| std::env::var(name).ok());
    let mut config = match parsed {
        Ok((config, _)) => config,
        Err(problem) => return wrong(&[problem]),
    };
    config.may_be_new = true;
    let pinned = match words.has_browser {
        true => Ok(None),
        false => screen_run::pinned_browser(),
    };
    let pinned = match pinned {
        Ok(found) => found,
        Err(error) => return stopped(&error.to_string()),
    };
    if let Some(program) = pinned.as_deref().and_then(Path::to_str) {
        words.take_browser(program);
    }
    // A digest has a use only for a stored capture, and the store needs the browser file.
    let is_unkept = config.closed && !words.has_browser;
    config.closed &= words.has_browser;
    let faults = words.faults(config.closed);
    if !faults.is_empty() {
        return wrong(&faults);
    }
    let _until_cleaned_up = match Hashing::begin() {
        Ok(guard) => guard,
        Err(error) => return stopped(&format!("signals cannot be read: {error}")),
    };
    let (root, base, head, asked) = match ask(&config, &words.routes, words.is_without_phone()) {
        Ok(asked) => asked,
        Err(error) => return stopped(&error.0),
    };
    for line in &asked.not_judged {
        println!("screen: not judged: {line}");
    }
    let commits = format!("the head commit {head} against the base commit {base}");
    if base == head {
        println!(
            "screen: --from and HEAD share the commit {head}, which is HEAD itself, so there is no change to compare"
        );
    }
    if !asked.problems.is_empty() {
        tell(&asked.problems);
        eprintln!("screen: {commits}");
        eprintln!("{}", asked.last_line());
        return ExitCode::FAILURE;
    }
    if words.routes.is_empty() && asked.routes.is_empty() {
        println!(
            "screen: no page uses a changed file, so no app is started and no screen is measured: {commits}"
        );
        return ExitCode::SUCCESS;
    }
    for (route, because) in &asked.routes {
        println!("screen: added --route {route}, because of the change of {because}");
    }
    if let Some(route) = &asked.beside {
        println!(
            "screen: added --route {route}, because each other page is new, and only an old page shows which faults of a shared part are old"
        );
    }
    if is_unkept {
        println!(
            "screen: --closed keeps a capture only with --browser <file> or the pinned browser, so each capture is taken anew. Next step: run hard-eng tools install chrome-headless-shell one time"
        );
    }
    if let Some(reason) = &asked.unnamed {
        println!(
            "{UNPROVED}the pages of this app cannot be named ({reason}), so a page that no --route names can have changed with no picture"
        );
    }
    if let Err(error) = screen_run::tool_ready() {
        return stopped(&error.to_string());
    }
    let (base_commit, head_commit) = (base.clone(), head.clone());
    let app = config.app.clone();
    let added: Vec<String> = asked
        .routes
        .into_keys()
        .chain(asked.beside.clone())
        .collect();
    let ended = bun().map_err(CheckError).and_then(|bun| {
        config.run(&bun, |ready: Ready| {
            let plan = words
                .plan(&ready.addresses, ready.digests.as_ref(), &added)
                .map_err(|faults| CheckError(faults.join("; ")))?
                .beside(asked.beside);
            let [base, head] = &ready.commits;
            let heading = format!("screen: the head commit {head} against the base commit {base}");
            if ready.commits != [base_commit, head_commit] {
                return Err(CheckError(
                    "the commits changed while the apps were started, so the pages were chosen for others. Next step: run the same command again".into(),
                ));
            }
            let project = Project {
                root,
                app: Some(app),
            };
            let mut measuring = Measuring(Some(std::thread::spawn(move || {
                screen_run::measured(plan, Some(&heading), &project)
            })));
            Ok(move || Ok(measuring.ended()))
        })
    });
    match ended {
        Ok(code) => code,
        Err(error) => stopped(&error.0),
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Words, written};
    use crate::screen_owed::{Owed, OwedPage};
    use std::collections::BTreeSet;

    #[test]
    fn a_route_with_escapes_covers_the_page_that_it_names() {
        let pages = ["/ü", "/ü/[id]"].map(|route| OwedPage {
            route: route.into(),
            is_pattern: route.contains('['),
            because: "a.ts".into(),
        });
        let owed = Owed {
            every: pages.iter().map(|page| page.route.clone()).collect(),
            pages: pages.into(),
            ..Owed::default()
        };
        let asked = |given: &[&str]| {
            let mut asked = Asked::default();
            let given: BTreeSet<String> = given.iter().map(|route| (*route).into()).collect();
            asked.pages(owed.clone(), &given);
            (asked.routes.into_keys().collect::<Vec<_>>(), asked.add)
        };
        let none = Vec::<String>::new();
        for (route, page) in [
            ("/a+b&c", "/a+b&c"),
            ("/a=b=c", "/a=b=c"),
            ("/%2Fa%20b", "//a b"),
        ] {
            assert_eq!(super::named(route), page);
        }
        assert_eq!(
            asked(&["/%C3%BC", "/%C3%BC/7"]),
            (none.clone(), none.clone())
        );
        assert_eq!(
            asked(&[]),
            (
                vec!["/%C3%BC".to_owned()],
                vec!["--route /%C3%BC/1".to_owned()]
            )
        );
    }

    #[test]
    fn a_page_name_becomes_a_route_that_is_read() {
        assert_eq!(written("/a b/[id].html").as_deref(), Some("/a b/[id].html"));
        assert_eq!(written("/ü:?").as_deref(), Some("/%C3%BC%3A%3F"));
        assert_eq!(written("/a//b"), None);
    }

    #[test]
    fn the_pinned_browser_keeps_captures_as_a_named_one_does() {
        let words = ["--from", "HEAD", "--steps-keep-data", "--route", "/"];
        let mut words = Words::read(&words);
        assert!(!words.faults(true).is_empty());
        words.take_browser("/tools/browser");
        assert_eq!(words.faults(true), Vec::<String>::new());
        assert!(words.has_browser);
    }
}
