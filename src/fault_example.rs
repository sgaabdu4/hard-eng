//! A small made-up project that shows a fault of Hard Eng. The same text is the report, the issue and the test of the repair.

use crate::booking;
use crate::own_git;
use crate::tools::sha256_hex;
use crate::work::{TempFolder, tool_command};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

const LOCK: &str = "https://github.com/sgaabdu4/hard-eng/releases/latest/download/hard-eng.lock";
const LAUNCH: &str = include_str!("../release/launch.sh");
const FETCH: &str = include_str!("../release/fetch.sh");
/// They change nothing outside of one project by themselves. `verify` and `plan --moment verify` run the tests of the example, and those can.
const COMMANDS: [&str; 7] = [
    "check",
    "format",
    "old",
    "plan",
    "verify",
    "version-only",
    "whole",
];
/// The ones that leave a record for each job that ran.
const RECORDED: [&str; 3] = ["check", "verify", "whole"];
/// Settings that start commands of the project.
const STARTS: [&str; 3] = ["prepare", "screens", "delivery"];
const MOST_BYTES: usize = 4 * 1024;
const MOST_FILES: usize = 10;
/// Without it a text holds no thought.
const SHORTEST: usize = 20;
const LONGEST: usize = 120;
/// A small project needs seconds, and a test that never ends holds the gate.
const LIMIT: Duration = Duration::from_secs(180);
const STOPPED: [&str; 4] = [
    "run-stopped",
    "Nothing was checked",
    "stopped, so nothing",
    "The check is not complete",
];
/// Shorter, and it stands in the answer of nearly each run.
const SHORTEST_SIGN: usize = 4;
const FENCE: &str = "~~~~";
pub(crate) const FORM: &str = "run: check --base {base}
wrong: <text that it prints and should not>
should: <what is right, in one sentence>
=== before src/total.ts
<the file in the base commit>
=== after src/total.ts
<the file with the change>
Also: `missing: <job>: <text>` in the place of `wrong:` with check, verify or whole, `run base: <command>` for a run at the base commit first, `=== removed <file>`.";

enum Sign {
    Wrong(String),
    Missing { job: String, text: String },
}

struct Run {
    words: Vec<String>,
}

impl Run {
    fn is_recorded(&self) -> bool {
        self.words
            .first()
            .is_some_and(|first| RECORDED.contains(&&**first))
    }
}

enum Change {
    Before(String),
    After(String),
    Removed,
}

pub struct Example {
    at_base: Option<Run>,
    run: Run,
    sign: Sign,
    pub(crate) should: String,
    files: Vec<(String, Change)>,
}

pub enum Outcome {
    Shown,
    /// The command ran, and the fault is not there. With the last lines that it printed.
    Gone(String),
    /// The command never judged the example, so nothing is known.
    Broken(String),
}

/// The example inside the text of an issue that `body` wrote, or the whole text.
fn unfenced(text: &str) -> &str {
    let start = format!("\n{FENCE}text\n");
    let inner = text.split_once(&start).and_then(|(_, rest)| {
        let (inner, _) = rest.rsplit_once(&format!("\n{FENCE}\n"))?;
        rest.get(..=inner.len())
    });
    inner.unwrap_or(text)
}

/// One form of a text, whatever ends its lines.
fn plain(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// The example of a file, which can be the text of an issue too.
pub(crate) fn example_in(text: &str) -> String {
    unfenced(&plain(text)).to_owned()
}

fn words_of(line: &str) -> Result<Run, String> {
    let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    let first = words.first().map(String::as_str).unwrap_or_default();
    if !COMMANDS.contains(&first) {
        return Err(format!(
            "`run: {line}` starts none of these commands: {}",
            COMMANDS.join(", ")
        ));
    }
    let is_outside = |word: &String| {
        word.starts_with(['/', '~'])
            || word.contains("..")
            || ["--root", "--records"].contains(&&**word)
    };
    // Another commit is none of the example, so the command would only complain.
    let bases = words
        .windows(2)
        .filter(|pair| pair.first().is_some_and(|word| word == "--base"));
    if bases
        .into_iter()
        .any(|pair| pair.get(1).is_none_or(|word| word != "{base}"))
    {
        return Err(format!(
            "`run: {line}` has to name its base as --base {{base}}"
        ));
    }
    match words.iter().find(|word| is_outside(word)) {
        Some(word) => Err(format!("`run: {line}` leaves the example with {word}")),
        None => Ok(Run { words }),
    }
}

fn is_inside(path: &str) -> bool {
    // A Mac takes both spellings for one folder.
    let is_own = |name: &OsStr| {
        [".git", ".he"]
            .iter()
            .any(|own| name.eq_ignore_ascii_case(own))
    };
    let is_plain = |part| matches!(part, Component::Normal(name) if !is_own(name));
    !path.is_empty() && Path::new(path).components().all(is_plain)
}

/// A settings file that starts commands runs what a stranger wrote.
fn starts_commands(path: &str, text: &str) -> Option<String> {
    if !path.to_ascii_lowercase().ends_with("hard-eng.json") {
        return None;
    }
    // Read as the program reads it, because JSON has more than one spelling for a key.
    let Ok(settings) = serde_json::from_str::<serde_json::Value>(text) else {
        return Some(format!(
            "{path} is no JSON, so nobody knows if it starts commands"
        ));
    };
    let found = STARTS.iter().find(|key| settings.get(key).is_some());
    found.map(|key| format!("{path} holds `{key}`, which starts commands"))
}

impl Example {
    pub fn read(text: &str) -> Result<Example, String> {
        let text = &example_in(text);
        if text.len() > MOST_BYTES {
            return Err(format!(
                "it has {} bytes, and {MOST_BYTES} is the most",
                text.len()
            ));
        }
        if text.lines().any(|line| line.starts_with(FENCE)) {
            return Err(format!(
                "a line begins with {FENCE}, which ends the example in an issue"
            ));
        }
        let mut lines = text.lines().peekable();
        let (mut at_base, mut run) = (None, None);
        let (mut sign, mut lacks, mut should) = (None, None, None);
        while let Some(line) = lines.next_if(|line| !line.starts_with("=== ")) {
            if line.trim().is_empty() {
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .map(|(key, value)| (key.trim(), value.trim()))
                .filter(|(_, value)| !value.is_empty())
                .ok_or_else(|| format!("this line is no part of the form: {line}"))?;
            let is_second = match key {
                "run" => run.replace(words_of(value)?).is_some(),
                "run base" => at_base.replace(words_of(value)?).is_some(),
                "wrong" if value.starts_with("exit ") => {
                    return Err(
                        "an exit code says nothing of the fault. Name a text that is printed"
                            .into(),
                    );
                }
                "wrong" if value.chars().count() < SHORTEST_SIGN => {
                    return Err(format!("`wrong: {value}` is too short to name one text"));
                }
                "wrong" => sign.replace(Sign::Wrong(value.to_owned())).is_some(),
                "missing" => lacks.replace(value).is_some(),
                "should" => should.replace(value.to_owned()).is_some(),
                _ => return Err(format!("this line is no part of the form: {line}")),
            };
            if is_second {
                return Err(format!("this line stands there two times: {line}"));
            }
        }
        let files = files(lines)?;
        let should = should.ok_or("the line `should:` is not there")?;
        if !(SHORTEST..=LONGEST).contains(&should.chars().count()) {
            return Err(format!(
                "`should:` has {} characters, and {SHORTEST} to {LONGEST} are right",
                should.chars().count()
            ));
        }
        // On GitHub it would call the person of that name.
        if should.contains('@') {
            return Err("`should:` holds an @".into());
        }
        let run = run.ok_or("the line `run:` is not there")?;
        let sign = match (sign, lacks) {
            (Some(sign), None) => sign,
            (None, Some(value)) => missing(&run, value)?,
            _ => return Err("one line `wrong:` or `missing:` has to be there".into()),
        };
        Ok(Example {
            at_base,
            run,
            sign,
            should,
            files,
        })
    }

    /// Puts the project into an empty folder and starts the commands there, with the tools of `data_home`.
    pub fn try_with(&self, program: &Path, data_home: Option<&OsStr>) -> Result<Outcome, String> {
        let place = TempFolder::create("hard-eng-example").map_err(|why| why.to_string())?;
        // Beside the example, so that they end with it. Stored results are cleaned like those of each run.
        let records = place.path().join("records");
        let of_base = place.path().join("records-of-base");
        let root = place.path().join("example");
        fs::create_dir(&root).map_err(|why| why.to_string())?;
        in_git(&root, &["init", "-q", "-b", "main"])?;
        for (path, change) in &self.files {
            if let Change::Before(text) = change {
                put(&root, path, text)?;
            }
        }
        commit(&root, "base")?;
        let base = text_of(in_git(&root, &["rev-parse", "HEAD"])?.stdout)?
            .trim()
            .to_owned();
        let start = |run: &Run, records: &Path| -> Result<Output, String> {
            let words = run.words.iter().map(|word| word.replace("{base}", &base));
            // Of the variables of the caller it gets the few of `tool_command` and the way out, and none that is made for a key.
            let mut command = tool_command(program, &root);
            own_git::reach(&mut command);
            if let Some(data) = data_home {
                command.env("XDG_DATA_HOME", data);
            }
            command
                .args(words)
                .args(
                    run.is_recorded()
                        .then_some(["--records".as_ref(), records.as_os_str()])
                        .into_iter()
                        .flatten(),
                )
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1");
            booking::hurried(LIMIT, || booking::output(&mut command, Stdio::null())).map_err(
                |why| {
                    let limit = booking::stopped_by_limit(&why);
                    format!(
                        "the example cannot run: {}",
                        limit.unwrap_or_else(|| why.to_string())
                    )
                },
            )
        };
        if let Some(run) = &self.at_base {
            let printed = printed(start(run, &of_base)?)?;
            if is_unjudged(&printed) || !has_ended(&printed) {
                return Ok(Outcome::Broken(tail(&printed)));
            }
        }
        in_git(&root, &["checkout", "-q", "-b", "change"])?;
        for (path, change) in &self.files {
            match change {
                Change::Before(_) => {}
                Change::After(text) => put(&root, path, text)?,
                Change::Removed => fs::remove_file(root.join(path)).map_err(|_| {
                    format!("`=== removed {path}` names a file that is not there before")
                })?,
            }
        }
        commit(&root, "change")?;
        self.judged(start(&self.run, &records)?, &records)
    }

    fn judged(&self, out: Output, records: &Path) -> Result<Outcome, String> {
        let printed = printed(out)?;
        let tail = tail(&printed);
        if is_unjudged(&printed) {
            return Ok(Outcome::Broken(tail));
        }
        let has_stopped =
            STOPPED.iter().any(|said| printed.contains(said)) || printed.lines().any(lacks_tool);
        Ok(match &self.sign {
            // A run that stopped can be the fault, when its words say so.
            Sign::Wrong(text) if is_said(&printed, text) => Outcome::Shown,
            // What a stopped or a broken run leaves out proves nothing.
            Sign::Wrong(_) if has_stopped || !has_ended(&printed) => Outcome::Broken(tail),
            Sign::Missing { job, .. } if !has_run(records, job) => {
                Outcome::Broken(format!("the job {job} did not run.\n{tail}"))
            }
            Sign::Missing { text, .. } if !printed.contains(text) => Outcome::Shown,
            _ => Outcome::Gone(tail),
        })
    }
}

/// What a command printed, with its exit code as the last line.
fn printed(out: Output) -> Result<String, String> {
    let code = out.status.code();
    let printed = text_of(out.stdout)? + &text_of(out.stderr)?;
    let code = code.map_or("by a signal".to_owned(), |code| code.to_string());
    Ok(format!("{}\nexit {code}", printed.trim_end()))
}

fn tail(printed: &str) -> String {
    let lines: Vec<&str> = printed.lines().collect();
    let last = lines.get(lines.len().saturating_sub(12)..);
    last.unwrap_or_default().join("\n")
}

/// The command was typed wrongly.
fn is_unjudged(printed: &str) -> bool {
    printed.contains("usage: ") && printed.ends_with("\nexit 2")
}

/// The machine is not ready, which is no fault of the version and no repair.
fn lacks_tool(line: &str) -> bool {
    let is_absent = line
        .split_once(" is not installed")
        .is_some_and(|(before, _)| {
            // `bun 1.5.0`, and a package of the project stands there with no version.
            let last = before.rsplit(' ').next().unwrap_or_default();
            last.contains('.') && last.starts_with(|c: char| c.is_ascii_digit())
                || line.contains("tools install")
        });
    is_absent || line.contains("do not match") && line.contains("tools.lock.json")
}

/// Whether the run says this text about the project. The list of jobs that are still owed and the way to the records name jobs that judged nothing.
fn is_said(printed: &str, text: &str) -> bool {
    let said = printed
        .rsplit_once("\nexit ")
        .map_or(printed, |(said, _)| said);
    // Without its tool a job is owed on any project.
    let is_owed = text.contains("owed") && !said.lines().any(lacks_tool);
    said.lines().any(|line| {
        let is_count = line.contains(" passed here, ");
        let judged = line.split(" owed: ").next().unwrap_or_default();
        let is_way = line.starts_with("Next step: ") && line.contains("Evidence is in ");
        match is_count && !is_owed {
            true => judged.contains(text),
            false => !is_way && !lacks_tool(line) && line.contains(text),
        }
    })
}

fn has_ended(printed: &str) -> bool {
    let code = printed.lines().last().unwrap_or_default();
    ["exit 0", "exit 1"].contains(&code)
}

/// Only the record of a job tells that it looked and found nothing.
fn missing(run: &Run, value: &str) -> Result<Sign, String> {
    let named = value.split_once(": ").filter(|(job, _)| !job.contains(' '));
    let (job, text) = named.ok_or("`missing:` names no job. Write `missing: <job>: <text>`")?;
    if !run.is_recorded() {
        return Err(format!(
            "`missing:` needs one of these commands: {}",
            RECORDED.join(", ")
        ));
    }
    Ok(Sign::Missing {
        job: job.to_owned(),
        text: text.trim().to_owned(),
    })
}

fn files<'t>(lines: impl Iterator<Item = &'t str>) -> Result<Vec<(String, Change)>, String> {
    let mut files: Vec<(String, Change)> = Vec::new();
    for line in lines {
        let Some(head) = line.strip_prefix("=== ") else {
            if let Some((_, Change::Before(text) | Change::After(text))) = files.last_mut() {
                text.push_str(line);
                text.push('\n');
            }
            continue;
        };
        let (kind, path) = head.split_once(' ').unwrap_or((head, ""));
        let path = path.trim();
        if !is_inside(path) {
            return Err(format!("no file of an example can lie there: {line}"));
        }
        let change = match kind {
            "before" => Change::Before(String::new()),
            "after" => Change::After(String::new()),
            "removed" => Change::Removed,
            _ => return Err(format!("this line is no part of the form: {line}")),
        };
        files.push((path.to_owned(), change));
    }
    if files.is_empty() || files.len() > MOST_FILES {
        return Err(format!(
            "it has {} files, and 1 to {MOST_FILES} are right",
            files.len()
        ));
    }
    let started = files.iter().find_map(|(path, change)| match change {
        Change::Before(text) | Change::After(text) => starts_commands(path, text),
        Change::Removed => None,
    });
    match started {
        Some(why) => Err(why),
        None => Ok(files),
    }
}

/// A job that had nothing to judge leaves a record too, and that one says so.
fn has_run(records: &Path, job: &str) -> bool {
    let entries = fs::read_dir(records).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).any(|path| {
        if path.is_dir() {
            return has_run(&path, job);
        }
        let is_of_job = path
            .file_name()
            .is_some_and(|name| name == &*format!("{job}.json"));
        let record = is_of_job.then(|| fs::read(&path).ok()).flatten();
        let record =
            record.and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
        record.is_some_and(|record| {
            ["success", "failure"]
                .iter()
                .any(|result| record["result"] == **result)
        })
    })
}

fn put(root: &Path, path: &str, text: &str) -> Result<(), String> {
    let file = root.join(path);
    let folder = file.parent().unwrap_or(root);
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&file, text))
        .map_err(|why| format!("{path}: {why}"))
}

fn commit(root: &Path, name: &str) -> Result<(), String> {
    in_git(root, &["add", "-A", "-f"])?;
    let who = ["-c", "user.name=example", "-c", "user.email=a@example.com"];
    let rest = ["commit", "-q", "--allow-empty", "-m", name];
    in_git(root, &[&who[..], &rest[..]].concat()).map(|_| ())
}

fn text_of(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "a program printed what is no text".into())
}

fn in_git(root: &Path, words: &[&str]) -> Result<Output, String> {
    let mut command = tool_command(Path::new("git"), root);
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(words);
    let out = command.output().map_err(|why| format!("git: {why}"))?;
    if out.status.success() {
        return Ok(out);
    }
    Err(format!("git: {}", text_of(out.stderr)?.trim()))
}

/// `0.1.27` in the address of a release.
fn version_in(text: &str) -> Option<&str> {
    let (_, rest) = text.split_once("/hard-eng-")?;
    let end = rest.find(|c: char| c != '.' && !c.is_ascii_digit());
    Some(rest.get(..end.unwrap_or(rest.len()))?.trim_end_matches('.'))
}

fn order(version: &str) -> Vec<u64> {
    version
        .split('.')
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// The newest public version, ready to start.
struct Newest {
    _place: TempFolder,
    program: PathBuf,
    version: String,
}

/// `None` when this program is no older than the newest public one.
fn newest() -> Result<Option<Newest>, String> {
    let out = Command::new("curl")
        .args(["-q", "--fail", "--silent", "--location"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        .args(["--connect-timeout", "10", "--max-time", "20", LOCK])
        .stdin(Stdio::null())
        .output()
        .map_err(|why| format!("curl cannot start ({})", why.kind()))?;
    let lock = String::from_utf8(out.stdout).unwrap_or_default();
    let version = version_in(&lock)
        .filter(|_| out.status.success())
        .ok_or("GitHub did not say which version is the newest")?
        .to_owned();
    if order(&version) <= order(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let place = TempFolder::create("hard-eng-newest").map_err(|why| why.to_string())?;
    let program = place.path().join("hard-eng");
    let files = [
        ("hard-eng", LAUNCH),
        ("fetch.sh", FETCH),
        ("hard-eng.lock", &lock),
    ];
    for (name, text) in files {
        put(place.path(), name, text)?;
    }
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
        .map_err(|why| why.to_string())?;
    // The first start fetches the program. One that never ran would show no fault either.
    let said = Command::new(&program)
        .arg("--version")
        .stdin(Stdio::null())
        .output();
    if !said.is_ok_and(|said| said.status.success()) {
        return Err(format!(
            "Hard Eng {version} does not start here, so nobody knows if it still has the fault. Next step: run the same command again when the network is there"
        ));
    }
    // A project on an older version has not the tools of this one.
    let tools = Command::new(&program)
        .args(["tools", "install"])
        .stdin(Stdio::null())
        .output();
    if !tools.is_ok_and(|tools| tools.status.success()) {
        return Err(format!(
            "the tools of Hard Eng {version} cannot be installed here, so nobody knows if it still has the fault. Next step: run the same command again when the network is there"
        ));
    }
    Ok(Some(Newest {
        _place: place,
        program,
        version,
    }))
}

/// The version that shows the fault: the newest public one, or this one when it is newer.
pub(crate) fn shown_by(example: &Example) -> Result<String, String> {
    const SHORTER: &str = "Next step: change the example until it shows the fault, with the output above, or leave the report out.";
    let own = std::env::current_exe().map_err(|why| why.to_string())?;
    let newest = newest()?;
    let (program, version) = match &newest {
        Some(newest) => (newest.program.as_path(), newest.version.as_str()),
        None => (own.as_path(), env!("CARGO_PKG_VERSION")),
    };
    let data_home = std::env::var_os("XDG_DATA_HOME");
    let tried = |program| example.try_with(program, data_home.as_deref());
    match tried(program)? {
        Outcome::Shown => Ok(version.to_owned()),
        Outcome::Broken(tail) => Err(format!(
            "the example did not run to its end with {version}, so it shows nothing.\n{tail}\n{SHORTER}"
        )),
        Outcome::Gone(tail) => {
            if newest.is_some() && matches!(tried(&own)?, Outcome::Shown) {
                return Err(format!(
                    "the fault is repaired in {version}, and this project has {}. Next step: move the project to {version}.",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            Err(format!(
                "the example does not show the fault with {version}.\n{tail}\n{SHORTER}"
            ))
        }
    }
}

fn digest(version: &str, text: &str) -> String {
    let whole = sha256_hex(format!("{version}\n{text}").as_bytes());
    whole.get(..12).unwrap_or(&whole).to_owned()
}

/// The text of the issue. What was tried goes into it with no change, so that it shows the same there.
pub(crate) fn body(example: &Example, text: &str, version: &str) -> String {
    format!(
        "{}\n\n{FENCE}text\n{text}{FENCE}\n\nThe example is made up. Hard Eng {version} shows the fault with it.\n\nFor the repair: read the example, save this text as `tests/reported/<number>.txt`, see that test fail, and repair the cause, not only this case.\n\nchecked: {version} {}\n",
        example.should,
        digest(version, text)
    )
}

/// The title of the issue, as a command of a shell can hold it.
pub(crate) fn title(example: &Example) -> String {
    example.should.replace(['"', '`', '$', '\\'], "'")
}

/// Whether `hard-eng learn --fault` wrote this title and this body, and nobody added a word.
pub(crate) fn is_checked(title_and_body: &str) -> bool {
    let whole = &plain(title_and_body);
    let text = unfenced(whole);
    let line = whole
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("checked: "));
    let version = line
        .and_then(|line| line.trim().split_once(' '))
        .map(|(version, _)| version);
    let (Some(version), Ok(example)) = (version, Example::read(text)) else {
        return false;
    };
    let written = format!("{}\n{}", title(&example), body(&example, text, version));
    whole.trim() == written.trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "run: check --base {base}\nwrong: js-types\nshould: a project with no types is no fault\n=== before a.js\nlet a = 1;\n=== after a.js\nlet a = 2;\n";

    fn why(text: &str) -> String {
        Example::read(text).err().unwrap_or_default()
    }

    #[test]
    fn an_example_is_read_and_one_that_reaches_outside_is_refused() {
        assert_eq!(why(GOOD), "");
        let cases = [
            (
                "check --base {base}",
                "merge --pr 5",
                "starts none of these",
            ),
            (
                "check --base {base}",
                "check --root /tmp",
                "leaves the example",
            ),
            ("before a.js", "before ../a.js", "no file of an example"),
            (
                "before a.js",
                "before .he/hard-eng.lock",
                "no file of an example",
            ),
            ("before a.js", "before .git/config", "no file of an example"),
            ("wrong: js-types", "missing: some text", "names no job"),
            ("wrong: js-types\n", "", "has to be there"),
            (
                "wrong: js-types\n",
                "wrong: apple\nwrong: bread\n",
                "two times",
            ),
            ("let a = 2;", &"x".repeat(MOST_BYTES), "is the most"),
        ];
        for (from, to, said) in cases {
            let found = why(&GOOD.replace(from, to));
            assert!(found.contains(said), "{to}: {found}");
        }
        let settings = GOOD.replace(
            "before a.js\nlet a = 1;",
            "before hard-eng.json\n{\"prepare\": []}",
        );
        assert!(why(&settings).contains("starts commands"));
        let spelled = settings.replace("prepare", "prep\\u0061re");
        assert!(why(&spelled).contains("starts commands"));
        assert!(why(&settings.replace("[]}", "[]")).contains("is no JSON"));
        assert!(why(&GOOD.replace("should: a", "should: @a")).contains("holds an @"));
        assert!(why(&GOOD.replace("js-types", "1")).contains("too short"));
    }

    #[test]
    fn a_job_that_judged_nothing_is_no_sign() {
        let stopped = "hard-eng: bun 1.5.0 is not installed. Run x tools install.\n0 passed here, 0 failed, 1 owed: js-lint (run-stopped)\nexit 1";
        for name in ["js-lint", "bun 1.5.0", "not installed"] {
            assert!(!is_said(stopped, name), "{name}");
        }
        assert!(!is_said(stopped, "1 owed: js-lint"));
        for line in [
            "stopped: kingfisher 2.25.0 is not installed",
            "the installed files of bun 1.5.0 do not match their content hash in tools.lock.json. Run x",
            "the installed files of bun 1.5.0 do not match tools.lock.json",
        ] {
            assert!(lacks_tool(line), "{line}");
        }
        assert!(!lacks_tool("the package react is not installed"));
        let ran = "a.js:1 no test loads this file (js-types)\nNext step: fix it. Evidence is in /x.\n6 passed here, 1 failed: js-types, 1 owed: secrets (no-key) run /x/hard-eng verify\nexit 1";
        for said in ["(js-types)", "1 failed: js-types", "1 owed: secrets"] {
            assert!(is_said(ran, said), "{said}");
        }
        for name in ["secrets", "exit", "exit 1", "Evidence", "verify"] {
            assert!(!is_said(ran, name), "{name}");
        }
    }

    #[test]
    fn a_checked_text_is_known_until_its_example_changes() -> Result<(), String> {
        let example = Example::read(GOOD)?;
        let body = format!("{}\n{}", title(&example), body(&example, GOOD, "0.1.27"));
        assert!(is_checked(&body));
        assert_eq!(why(&body), "");
        assert!(!is_checked(&body.replace("let a = 2", "let b = 2")));
        assert!(!is_checked(&body.replace("0.1.27", "0.1.28")));
        assert!(!is_checked(GOOD));
        assert!(!is_checked(&format!("{body}It is about Mrs Apple.\n")));
        assert!(!is_checked(&format!("Apple waits: {body}")));
        assert!(!is_checked(&body.replace("The example is", "Mrs Apple is")));
        Ok(())
    }

    #[test]
    fn the_version_of_a_lock_file_is_read() {
        let line = "linux-x64 a b https://github.com/x/y/releases/download/hard-eng-0.1.27/hard-eng-0.1.27-linux-x64.gz";
        assert_eq!(version_in(line), Some("0.1.27"));
        assert!(order("0.1.9") < order("0.1.10"));
    }
}
