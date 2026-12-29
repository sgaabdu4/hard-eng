//! `hard-eng learn`: the record of this branch, an answer on a cause that came again, and a fault that reached the base branch.

use crate::approval::{date, now};
use crate::cli::usage_of;
use crate::hook::repeat;
use crate::learn::{Answer, Escaped};
use crate::learn_store::Book;
use crate::look_back_store;
use crate::{blocked_write, check, git, jobs, raised, rules};
use std::borrow::Cow;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const JOBS: [&str; 10] = [
    jobs::FORMAT,
    jobs::LINT,
    jobs::SWITCH_OFFS,
    jobs::OWN_RULES,
    jobs::TYPES,
    jobs::SECRETS,
    jobs::PACKAGES,
    jobs::ANALYZE,
    jobs::TEST,
    jobs::COVERED,
];
const LONGEST: usize = 300;
/// A shorter reason holds no reason.
const SHORTEST: usize = 10;
const WAIT: Duration = Duration::from_secs(10);
const ANSWER: &str = "hard-eng learn --cause <id> --assumed <text> --seen <text> --result <text>";

struct Args<'a> {
    root: &'a Path,
    words: Words<'a>,
    /// What every repository gains.
    report: Option<raised::Words<'a>>,
}

enum Words<'a> {
    Tell,
    Answer {
        id: &'a str,
        texts: [&'a str; 3],
    },
    Escaped(Fault<'a>),
    Lesson {
        id: &'a str,
        by: Option<&'a str>,
        reason: Option<&'a str>,
    },
    /// An idea that belongs to no lesson.
    Report,
}

struct Fault<'a> {
    rule: &'a str,
    file: &'a str,
    job: &'a str,
    now_by: &'a str,
}

/// Exit 1: a cause that was seen twice has no answer. Exit 2: wrong use, or nothing is known.
pub(crate) fn command(words: &[&str]) -> ExitCode {
    if let ["--fault", file] = words {
        let root = git::repository(Path::new(".")).map_err(|why| why.0);
        return match root.and_then(|root| raised::add_fault(&root, Path::new(file))) {
            Ok(told) => crate::blocked_tell::said(&(told + "\n"), 0),
            Err(why) => {
                eprintln!("hard-eng learn: {why}");
                ExitCode::from(2)
            }
        };
    }
    let Some(Args {
        root,
        words,
        report,
    }) = parse(words)
    else {
        eprintln!("usage: hard-eng {}", usage_of("learn"));
        return ExitCode::from(2);
    };
    let done = match words {
        Words::Tell => tell(root),
        Words::Answer { id, texts } => answer(root, id, texts),
        Words::Escaped(fault) => escaped(root, &fault),
        Words::Lesson { id, by, reason } => lesson(root, id, by, reason),
        Words::Report => Ok((String::new(), 0)),
    };
    match done {
        Ok((text, code)) => {
            let ended = crate::blocked_tell::said(&text, code);
            // The answer is stored in each case, so a fault of the report undoes none.
            let Some(report) = report else { return ended };
            match project_of(root).and_then(|root| raised::add(&root, &report)) {
                Ok(told) => crate::blocked_tell::said(&(told + "\n"), code),
                Err(why) => {
                    eprintln!("hard-eng learn: {why}");
                    ExitCode::from(2)
                }
            }
        }
        Err(why) => {
            eprintln!("hard-eng learn: {why}");
            ExitCode::from(2)
        }
    }
}

fn parse<'a>(words: &[&'a str]) -> Option<Args<'a>> {
    let [mut root, mut id, mut assumed, mut seen, mut result] = [None; 5];
    let [mut rule, mut file, mut job, mut now_by] = [None; 4];
    let [mut lesson, mut by, mut reason] = [None; 3];
    let [mut general, mut serves] = [None; 2];
    let mut is_escaped = false;
    let mut rest = words.iter();
    while let Some(flag) = rest.next() {
        if *flag == "--escaped" && !is_escaped {
            is_escaped = true;
            continue;
        }
        let slot = match *flag {
            "--root" => &mut root,
            "--lesson" => &mut lesson,
            "--by" => &mut by,
            "--reason" => &mut reason,
            "--general" => &mut general,
            "--serves" => &mut serves,
            "--cause" => &mut id,
            "--assumed" => &mut assumed,
            "--seen" => &mut seen,
            "--result" => &mut result,
            "--rule" => &mut rule,
            "--file" => &mut file,
            "--missed-by" => &mut job,
            "--now-by" => &mut now_by,
            _ => return None,
        };
        if slot.replace(*rest.next()?).is_some() {
            return None;
        }
    }
    let fault = match (rule, file, job, now_by) {
        (None, None, None, None) if !is_escaped => None,
        (Some(rule), Some(file), Some(job), Some(now_by)) if is_escaped => Some(Fault {
            rule,
            file,
            job,
            now_by,
        }),
        _ => return None,
    };
    let report = match (general, serves) {
        // The names of the project that the agent works in are refused, so no other project is named.
        (Some(_), _) if root.is_some() => return None,
        (Some(text), Some(serves)) => Some(raised::Words {
            text,
            serves,
            about: lesson,
        }),
        (None, None) => None,
        _ => return None,
    };
    let words = match (id, assumed, seen, result, fault) {
        (None, None, None, None, None) => match lesson {
            None if by.or(reason).is_some() => return None,
            None if report.is_some() => Words::Report,
            None => Words::Tell,
            Some(id) if by.is_some() != reason.is_some() => Words::Lesson { id, by, reason },
            _ => return None,
        },
        _ if lesson.or(by).or(reason).is_some() => return None,
        (None, None, None, None, Some(fault)) => Words::Escaped(fault),
        (Some(id), Some(assumed), Some(seen), Some(result), None) => Words::Answer {
            id,
            texts: [assumed, seen, result],
        },
        _ => return None,
    };
    Some(Args {
        root: Path::new(root.unwrap_or(".")),
        words,
        report,
    })
}

fn book(root: &Path) -> Result<Option<Book>, String> {
    Book::of(root).map_err(|why| {
        if why.contains("Next step: ") {
            why
        } else {
            format!("{why}\nNext step: repair what Git reports.")
        }
    })
}

fn tell(root: &Path) -> Result<(String, u8), String> {
    let (mut text, code) = of_the_branch(root)?;
    let repeated = look_back_store::told(root);
    if !repeated.is_empty() {
        text.push_str("What repeated in this project, in the threads of the last 30 days:\n");
        text.extend(repeated.into_iter().map(|line| line + "\n"));
    }
    text.extend(look_back_store::counted(root).map(|line| line + "\n"));
    text.extend(raised::told(root).map(|lines| lines + "\n"));
    Ok((text, code))
}

fn of_the_branch(root: &Path) -> Result<(String, u8), String> {
    let Some(book) = book(root)? else {
        let text = "Nothing is stored for a detached HEAD, so there is no Learn record.\n";
        return Ok((text.to_owned(), 0));
    };
    let record = book.read()?;
    let branch = &book.branch;
    if record.is_empty() {
        let text = format!("Nothing is recorded for the branch `{branch}`.\n");
        return Ok((text, 0));
    }
    let mut lines = vec![format!("Learn records of the branch `{branch}`:")];
    lines.extend(record.told(date));
    let is_open = record.is_open();
    if is_open {
        lines.push(format!(
            "Next step: for each cause with 2 or more sightings and no answer, and for each whose question is back, run: {ANSWER}"
        ));
    }
    let text = lines.into_iter().map(|line| line + "\n").collect();
    Ok((text, u8::from(is_open)))
}

/// The words of an agent, which are only kept and quoted.
fn one_text<'a>(flag: &str, text: &'a str) -> Result<&'a str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > LONGEST {
        return Err(format!(
            "{flag} has to hold 1 to {LONGEST} characters. Next step: give it such a text."
        ));
    }
    let breaks = |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}');
    if text.contains(breaks) {
        return Err(format!(
            "{flag} has to be one line with no control character. Next step: give the text on one line."
        ));
    }
    Ok(text)
}

fn answer(root: &Path, id: &str, texts: [&str; 3]) -> Result<(String, u8), String> {
    let [assumed, seen, result] = texts;
    let assumed = one_text("--assumed", assumed)?;
    let seen = one_text("--seen", seen)?;
    let result = one_text("--result", result)?;
    if assumed == seen || seen == result || assumed == result {
        return Err("the three texts have to differ: what both fixes assumed, what was observed and what that showed. Next step: write each one.".into());
    }
    let Some(book) = book(root)? else {
        return Err(
            "nothing is stored for a detached HEAD. Next step: switch to the branch of the work."
                .into(),
        );
    };
    let _lock = book.lock(WAIT).ok_or_else(no_lock)?;
    let mut record = book.read()?;
    let answer = Answer {
        at: now(),
        open: 0,
        passed: false,
        assumed: assumed.to_owned(),
        seen: seen.to_owned(),
        result: result.to_owned(),
    };
    let Some(what) = record.answer(id, answer) else {
        return Err(format!(
            "no cause of this branch has the id {id:?}. The known causes: {}. Next step: run `hard-eng learn`.",
            record.known()
        ));
    };
    book.save(record)?;
    Ok((format!("Stored the answer for {what}.\n"), 0))
}

/// Endings of files that people and agents read and no program obeys.
const TEXTS: [&str; 11] = [
    "adoc", "asciidoc", "markdown", "md", "mdc", "mdx", "org", "rst", "rtf", "text", "txt",
];
/// Files without an ending that a tool obeys.
const TOOL_FILES: [&str; 11] = [
    "codeowners",
    "containerfile",
    "dockerfile",
    "gemfile",
    "gnumakefile",
    "jenkinsfile",
    "justfile",
    "makefile",
    "podfile",
    "procfile",
    "rakefile",
];

/// A file without an ending counts as text, unless it can be run or a tool obeys it.
fn is_text(root: &Path, by: &str) -> bool {
    let name = Path::new(by).file_name().and_then(|name| name.to_str());
    let name = name.unwrap_or(by).to_lowercase();
    if let Some((_, ending)) = name.rsplit_once('.').filter(|(start, _)| !start.is_empty()) {
        return TEXTS.contains(&ending);
    }
    let is_setting = name.strip_prefix('.').is_some_and(|name| {
        ["rc", "ignore", "config", "attributes"]
            .iter()
            .any(|end| name.ends_with(end))
    });
    let file = std::fs::metadata(root.join(by))
        .ok()
        .filter(std::fs::Metadata::is_file);
    file.is_some_and(|file| {
        file.permissions().mode() & 0o111 == 0 && !is_setting && !TOOL_FILES.contains(&&*name)
    })
}

/// An empty file stops nothing, and one that Git leaves out reaches no other checkout.
fn stops_something(root: &Path, by: &str) -> Result<(), String> {
    let text = std::fs::read(root.join(by)).map_err(|error| format!("{by}: {error}"))?;
    let why = if text.trim_ascii().is_empty() {
        "is empty"
    } else if git::is_ignored(root, Path::new(by)).map_err(|error| error.0)? {
        "is ignored by Git, so no other checkout gets it"
    } else {
        return Ok(());
    };
    Err(format!(
        "--by {by:?} {why}. Next step: name a file that stops the mistake and is committed."
    ))
}

/// A line for agents ends no repeat, so only a file that a program reads or a known rule counts as a check.
fn lesson(
    root: &Path,
    id: &str,
    by: Option<&str>,
    reason: Option<&str>,
) -> Result<(String, u8), String> {
    let reason = reason.map(|text| one_text("--reason", text)).transpose()?;
    if reason.is_some_and(|text| text.chars().count() < SHORTEST) {
        return Err("--reason says too little for a person to judge it. Next step: say in one sentence why nothing has to change.".into());
    }
    let root = &project_of(root)?;
    let by = by.map(|by| by.strip_prefix("./").unwrap_or(by));
    let (mut check, mut blob) = (by.map(str::to_owned), None);
    if let Some(by) = by {
        if is_text(root, by) {
            return Err(format!(
                "--by {by:?} is text, and text stops no mistake. Next step: name a test, a rule or a script, or say with --reason why no code can decide it."
            ));
        }
        if root.join(by).is_file() {
            inside("--by", by)?;
            stops_something(root, by)?;
            blob = Some(git::file_id(root, by).map_err(|error| error.0)?);
            check = Some(blocked_write::prefix(root)? + by);
        } else if !is_rule(by)? {
            return Err(format!(
                "--by {by:?} is no file of the project and no known rule. Next step: give the file from the project folder, or the id of the rule."
            ));
        }
    }
    look_back_store::answer(root, id, check, blob, reason)?;
    let text = match by {
        Some(by) => format!(
            "Stored: {by} ends it. A later thread that has it and fails the same way is asked to widen it, and in a week also one that does not have it.\n"
        ),
        None => "Stored: nothing has to change. It is not asked again.\n".to_owned(),
    };
    Ok((text, 0))
}

fn is_word(text: &str) -> bool {
    let breaks = |c: char| c.is_control() || c.is_whitespace();
    !text.is_empty() && text.chars().count() <= LONGEST && !text.contains(breaks)
}

/// A path from the project folder that stays in it.
fn inside<'a>(flag: &str, mut path: &'a str) -> Result<&'a str, String> {
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    let is_plain = Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    if !is_plain || path.is_empty() || path.contains(char::is_control) {
        return Err(format!(
            "{flag} has to be a path inside the project, from the project folder. Next step: give such a path."
        ));
    }
    Ok(path)
}

/// The report names a lint rule with its plugin, as `eslint(no-debugger)`, and the settings name it `no-debugger`.
fn pinned(name: &str) -> Cow<'_, str> {
    let shown = name.strip_suffix(')').and_then(|name| name.split_once('('));
    let Some((plugin, rule)) = shown else {
        return Cow::Borrowed(name);
    };
    match plugin {
        "eslint" => Cow::Borrowed(rule),
        "jsx-a11y" => format!("jsx_a11y/{rule}").into(),
        "next" => format!("nextjs/{rule}").into(),
        "react-hooks" => format!("react/{rule}").into(),
        plugin => format!("{plugin}/{rule}").into(),
    }
}

fn is_rule(name: &str) -> Result<bool, String> {
    let settings: serde_json::Value = serde_json::from_str(check::LINT_SETTINGS)
        .map_err(|error| format!("the pinned lint rules are not JSON: {error}"))?;
    if settings["rules"].get(pinned(name).as_ref()).is_some() {
        return Ok(true);
    }
    Ok(rules::Engine::embedded()?.ids().contains(name))
}

/// The test or rule has to be there, and a test has to come with the change that repairs the fault.
fn check_now_by(root: &Path, changes: &[git::Change], now_by: &str) -> Result<bool, String> {
    if !root.join(now_by).is_file() {
        if is_rule(now_by)? {
            return Ok(false);
        }
        return Err(format!(
            "--now-by {now_by:?} is no file of the project and no known rule. Next step: give the new test file, or the id of an own rule or of a pinned lint rule."
        ));
    }
    inside("--now-by", now_by)?;
    let came = changes.iter().any(|one| one.path == now_by && !one.deleted);
    if !came {
        return Err(format!(
            "--now-by {now_by:?} is not in the change against the base, so it did not come with this repair. Next step: add the case that finds the fault to it, or give another file."
        ));
    }
    Ok(true)
}

fn project_of(root: &Path) -> Result<PathBuf, String> {
    repeat::project_folder(root).ok_or_else(|| {
        format!(
            "{} is in no project of Hard Eng. Next step: run the same command with `--root <project folder>`.",
            git::shown(root)
        )
    })
}

fn escaped(root: &Path, fault: &Fault<'_>) -> Result<(String, u8), String> {
    let Fault {
        rule,
        file,
        job,
        now_by,
    } = *fault;
    if !is_word(rule) {
        return Err("--rule has to be one word, the job or the rule of the fault. Next step: give it as the report would name it.".into());
    }
    if !JOBS.contains(&job) {
        return Err(format!(
            "--missed-by {job:?} is no job. Next step: give one of these jobs: {}.",
            JOBS.join(", ")
        ));
    }
    let file = inside("--file", file)?;
    let now_by = now_by.strip_prefix("./").unwrap_or(now_by);
    if Path::new(now_by) == Path::new(file) {
        return Err("--now-by is the file of --file, and the faulty file cannot be what finds its fault. Next step: give the new test file or rule.".into());
    }
    let root = &project_of(root)?;
    let Some(book) = book(root)? else {
        return Err(
            "nothing is stored for a detached HEAD. Next step: switch to the branch of the repair."
                .into(),
        );
    };
    let base = repeat::base(root)?;
    let changes = git::changes(root, &base).map_err(|error| error.0)?;
    let on_base = git::files_at(root, &base, file).map_err(|error| error.0)?;
    if !on_base.iter().any(|one| one == file) {
        return Err(format!(
            "--file {file:?} is no file of the project on the base branch, so no fault of it is there. Next step: give the file of the fault, from the project folder."
        ));
    }
    let is_test = check_now_by(root, &changes, now_by)?;
    let project = blocked_write::prefix(root)?;
    let _lock = book.lock(WAIT).ok_or_else(no_lock)?;
    let mut record = book.read()?;
    let is_new = record.escape(Escaped {
        at: now(),
        project: project.clone(),
        rule: rule.to_owned(),
        file: file.to_owned(),
        job: job.to_owned(),
        now_by: now_by.to_owned(),
    });
    let stored = if is_new {
        book.save(record)?;
        "Stored"
    } else {
        "Already stored"
    };
    let proof = Proof {
        root,
        project: &project,
        base: &base,
        now_by,
        is_test,
    };
    let found_by = if is_test {
        "a file of the change against the base"
    } else {
        "a known rule"
    };
    let text = format!(
        "{stored} for the branch `{}`: as you state, {rule} in {file} reached the base branch, {job} missed it and {now_by} finds it now.\nChecked: {file} is a file of the base branch, {job} is a job and {now_by} is {found_by}. Nothing else was checked: this program did NOT run the test on the faulty tree. Do that now:\n{}",
        book.branch,
        proof.steps(rule, file)?
    );
    Ok((text, 0))
}

/// How a person or an agent sees that the new test or rule fails on the tree with the fault.
struct Proof<'a> {
    root: &'a Path,
    project: &'a str,
    base: &'a str,
    now_by: &'a str,
    is_test: bool,
}

impl Proof<'_> {
    fn steps(&self, rule: &str, file: &str) -> Result<String, String> {
        let short = self.base.get(..12).unwrap_or(self.base);
        let tree = git::temp_dir().join(format!("hard-eng-faulty-{short}"));
        let project = tree.join(self.project);
        let (tree, folder) = (git::shell_word(&tree), git::shell_word(&project));
        let add = format!("git worktree add --detach {tree} {}", self.base);
        let remove = format!("git worktree remove --force {tree}");
        if !self.is_test {
            return Ok(format!(
                "1. {add}\n2. hard-eng whole --root {folder}\n   It has to name {rule} in {file}. No such line means that {} does not find the fault.\n3. {remove}\n",
                self.now_by
            ));
        }
        let root = std::path::absolute(self.root).map_err(|error| error.to_string())?;
        let from = git::shell_word(&root.join(self.now_by));
        let to = git::shell_word(&project.join(self.now_by));
        let test = git::shell_word(Path::new(self.now_by));
        let made = project.join(self.now_by);
        let made = git::shell_word(made.parent().unwrap_or(&project));
        let run = match Path::new(self.now_by)
            .extension()
            .and_then(|end| end.to_str())
        {
            Some("js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts") => format!(
                "cd {folder} && \"$(hard-eng tools path bun)\" install --frozen-lockfile --ignore-scripts && \"$(hard-eng tools path bun)\" test ./{test}"
            ),
            Some("dart") => format!("cd {folder} && dart test {test}"),
            _ => format!("cd {folder}, and run {test} with the test command of the project"),
        };
        Ok(format!(
            "1. {add}\n2. mkdir -p {made} && cp {from} {to}\n3. {run}\n   It has to fail. A pass means that it does not find the fault.\n4. {remove}\n"
        ))
    }
}

fn no_lock() -> String {
    "the Learn record of this branch cannot be locked. Next step: make its folder in the data folder writable, then run the same command again.".to_owned()
}
