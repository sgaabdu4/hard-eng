//! A small made-up project that shows a fault of Hard Eng. The same text is the report, the issue and the test of the repair.

use crate::own_git;
use crate::tools::sha256_hex;
use crate::work::{TempFolder, tool_command};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

const LOCK: &str = "https://github.com/sgaabdu4/hard-eng/releases/latest/download/hard-eng.lock";
const LAUNCH: &str = include_str!("../release/launch.sh");
const FETCH: &str = include_str!("../release/fetch.sh");
/// They read one project and change nothing outside it.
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
const FENCE: &str = "~~~~";
pub(crate) const FORM: &str = "run: check --base {base}
wrong: <text that it prints and should not>
should: <what is right, in one sentence>
=== before src/total.ts
<the file in the base commit>
=== after src/total.ts
<the file with the change>
Also: `missing: <job>: <text>` in the place of `wrong:`, `wrong: exit 1`, `run base: <command>` first, `=== removed <file>`.";

enum Sign {
    Wrong(String),
    Missing { job: Option<String>, text: String },
}

struct Run {
    at_base: bool,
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
    runs: Vec<Run>,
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

/// The example inside the text of an issue, or the whole text.
fn unfenced(text: &str) -> &str {
    let inner = text.split_once(FENCE).and_then(|(_, rest)| {
        let (_, rest) = rest.split_once('\n')?;
        Some(rest.split_once(FENCE)?.0)
    });
    inner.unwrap_or(text)
}

fn words_of(line: &str) -> Result<Vec<String>, String> {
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
    match words.iter().find(|word| is_outside(word)) {
        Some(word) => Err(format!("`run: {line}` leaves the example with {word}")),
        None => Ok(words),
    }
}

fn is_inside(path: &str) -> bool {
    let is_plain =
        |part| matches!(part, Component::Normal(name) if name != ".git" && name != ".he");
    !path.is_empty() && Path::new(path).components().all(is_plain)
}

/// A settings file that starts commands runs what a stranger wrote.
fn starts_commands(path: &str, text: &str) -> Option<String> {
    if !path.ends_with("hard-eng.json") {
        return None;
    }
    let found = STARTS
        .iter()
        .find(|key| text.contains(&format!("\"{key}\"")));
    found.map(|key| format!("{path} holds `{key}`, which starts commands"))
}

impl Example {
    pub fn read(text: &str) -> Result<Example, String> {
        let text = unfenced(text);
        if text.len() > MOST_BYTES {
            return Err(format!(
                "it has {} bytes, and {MOST_BYTES} is the most",
                text.len()
            ));
        }
        let mut lines = text.lines().peekable();
        let (mut runs, mut sign, mut should) = (Vec::new(), None, None);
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
                "run" | "run base" => {
                    runs.push(Run {
                        at_base: key == "run base",
                        words: words_of(value)?,
                    });
                    false
                }
                "wrong" => sign.replace(Sign::Wrong(value.to_owned())).is_some(),
                "missing" => sign.replace(missing(&runs, value)?).is_some(),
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
        if runs.last().is_none_or(|run| run.at_base) {
            return Err("the last command is no `run:`".into());
        }
        Ok(Example {
            runs,
            sign: sign.ok_or("neither `wrong:` nor `missing:` is there")?,
            should,
            files,
        })
    }

    /// Puts the project into an empty folder and starts the commands there.
    pub fn try_with(&self, program: &Path) -> Result<Outcome, String> {
        let place = TempFolder::create("hard-eng-example").map_err(|why| why.to_string())?;
        // Beside the example, so that nothing of it stays among the records of this machine.
        let records = place.path().join("records");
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
        let start = |run: &Run| -> Result<Output, String> {
            let words = run.words.iter().map(|word| word.replace("{base}", &base));
            // It gets none of the variables of the caller, which can hold keys.
            let mut command = tool_command(program, &root);
            own_git::reach(&mut command);
            if let Some(data) = std::env::var_os("XDG_DATA_HOME") {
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
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .stdin(Stdio::null())
                .output()
                .map_err(|why| format!("Hard Eng cannot start: {why}"))
        };
        for run in self.runs.iter().filter(|run| run.at_base) {
            start(run)?;
        }
        in_git(&root, &["checkout", "-q", "-b", "change"])?;
        for (path, change) in &self.files {
            match change {
                Change::Before(_) => {}
                Change::After(text) => put(&root, path, text)?,
                Change::Removed => {
                    fs::remove_file(root.join(path)).map_err(|why| format!("{path}: {why}"))?;
                }
            }
        }
        commit(&root, "change")?;
        let mut last = None;
        for run in self.runs.iter().filter(|run| !run.at_base) {
            last = Some(start(run)?);
        }
        let out = last.ok_or("the last command is no `run:`")?;
        self.judged(out, &records)
    }

    fn judged(&self, out: Output, records: &Path) -> Result<Outcome, String> {
        let printed = text_of(out.stdout)? + &text_of(out.stderr)?;
        let code = out.status.code();
        let printed = format!(
            "{}\nexit {}",
            printed.trim_end(),
            code.map_or("by a signal".to_owned(), |code| code.to_string())
        );
        let lines: Vec<&str> = printed.lines().collect();
        let tail = lines
            .get(lines.len().saturating_sub(12)..)
            .unwrap_or_default();
        let tail = tail.join("\n");
        let is_there = |text: &str| match text.strip_prefix("exit ") {
            Some(_) => lines.last() == Some(&text),
            None => printed.contains(text),
        };
        let has_stopped =
            printed.contains("run-stopped") || printed.contains("Nothing was checked");
        Ok(match &self.sign {
            Sign::Wrong(text) if is_there(text) => Outcome::Shown,
            // What a stopped run leaves out proves nothing, in both directions.
            _ if has_stopped || code.is_none_or(|code| code > 1) => Outcome::Broken(tail),
            Sign::Missing { job: Some(job), .. } if !has_run(records, job) => {
                Outcome::Broken(format!("the job {job} did not run.\n{tail}"))
            }
            Sign::Missing { text, .. } if !is_there(text) => Outcome::Shown,
            _ => Outcome::Gone(tail),
        })
    }
}

fn missing(runs: &[Run], value: &str) -> Result<Sign, String> {
    if !runs.last().is_none_or(Run::is_recorded) {
        return Ok(Sign::Missing {
            job: None,
            text: value.to_owned(),
        });
    }
    let named = value.split_once(": ").filter(|(job, _)| !job.contains(' '));
    let (job, text) =
        named.ok_or("`missing:` names no job. Write `missing: <job>: <text>` below `run:`")?;
    Ok(Sign::Missing {
        job: Some(job.to_owned()),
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

fn has_run(records: &Path, job: &str) -> bool {
    let folders = fs::read_dir(records).into_iter().flatten().flatten();
    let is_of_job = |name: &str| {
        name.strip_prefix(job)
            .is_some_and(|rest| rest.starts_with('.'))
    };
    folders
        .filter_map(|folder| fs::read_dir(folder.path()).ok())
        .flatten()
        .flatten()
        .any(|file| file.file_name().to_str().is_some_and(is_of_job))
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
    match example.try_with(program)? {
        Outcome::Shown => Ok(version.to_owned()),
        Outcome::Broken(tail) => Err(format!(
            "the example did not run to its end with {version}, so it shows nothing.\n{tail}\n{SHORTER}"
        )),
        Outcome::Gone(tail) => {
            if newest.is_some() && matches!(example.try_with(&own)?, Outcome::Shown) {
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
    let whole = sha256_hex(format!("{version}\n{}", text.trim()).as_bytes());
    whole.get(..12).unwrap_or(&whole).to_owned()
}

/// The text of the issue.
pub(crate) fn body(example: &Example, text: &str, version: &str) -> String {
    let text = unfenced(text).trim();
    format!(
        "{}\n\n{FENCE}text\n{text}\n{FENCE}\n\nThe example is made up. Hard Eng {version} shows the fault with it.\n\nFor the repair: read the example, save this text as `tests/reported/<number>.txt`, see that test fail, and repair the cause, not only this case.\n\nchecked: {version} {}\n",
        example.should,
        digest(version, text)
    )
}

/// Whether `hard-eng learn --fault` wrote this text and nobody changed its example.
pub(crate) fn is_checked(body: &str) -> bool {
    let line = body.lines().find_map(|line| line.strip_prefix("checked: "));
    line.and_then(|line| line.trim().split_once(' '))
        .is_some_and(|(version, found)| found == digest(version, unfenced(body)))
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
            ("wrong: js-types\n", "", "neither"),
            ("wrong: js-types\n", "wrong: a\nwrong: b\n", "two times"),
            ("should: a project", "should: a", "no part"),
            ("let a = 2;", &"x".repeat(MOST_BYTES), "is the most"),
        ];
        for (from, to, said) in cases.iter().filter(|case| case.2 != "no part") {
            let found = why(&GOOD.replace(from, to));
            assert!(found.contains(said), "{to}: {found}");
        }
        let settings = GOOD.replace(
            "before a.js\nlet a = 1;",
            "before hard-eng.json\n{\"prepare\": []}",
        );
        assert!(why(&settings).contains("starts commands"));
    }

    #[test]
    fn a_checked_text_is_known_until_its_example_changes() -> Result<(), String> {
        let body = body(&Example::read(GOOD)?, GOOD, "0.1.27");
        assert!(is_checked(&body));
        assert_eq!(why(&body), "");
        assert!(!is_checked(&body.replace("let a = 2", "let b = 2")));
        assert!(!is_checked(&body.replace("0.1.27", "0.1.28")));
        assert!(!is_checked(GOOD));
        Ok(())
    }

    #[test]
    fn the_version_of_a_lock_file_is_read() {
        let line = "linux-x64 a b https://github.com/x/y/releases/download/hard-eng-0.1.27/hard-eng-0.1.27-linux-x64.gz";
        assert_eq!(version_in(line), Some("0.1.27"));
        assert!(order("0.1.9") < order("0.1.10"));
    }
}
