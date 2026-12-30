//! `hard-eng new`: from an empty folder to a private repository whose first commit was judged here and on the host.
//! Each step looks first if it is done, so a second start goes on where the first one stopped.
use crate::cli;
use crate::git::{self, DetachedCheckout, own_git, shell_word, shown};
use crate::install::{self, gitlab, pin};
use crate::jobs;
use crate::project;
use crate::work::{CheckError, TempFolder, io};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};

const BASE: &str = "main";
const MESSAGE: &str = "chore: set up the project (hard-eng new)";
const IGNORE: &str = ".gitignore";
const IGNORED: &str =
    ".env\n.env.*\n!.env.example\nnode_modules/\n.venv/\n__pycache__/\n.DS_Store\n";
const HOST: &str = "github.com";
const ORIGIN: &str = "origin";
const PLAN: &str = "upgrade to github pro or make this repository public";
const SHOWN: usize = 5;

struct Asked {
    root: PathBuf,
    name: Option<String>,
    owner: Option<String>,
    /// Nothing leaves this machine.
    is_local: bool,
}

fn parse(words: &[&str]) -> Option<Asked> {
    let is_local = words.contains(&"--local");
    let rest: Vec<&str> = words.iter().copied().filter(|w| *w != "--local").collect();
    let names = ["--root", "--name", "--owner"];
    let [root, name, owner] = cli::flag_values(&rest, "new", names, |_| false).ok()?;
    let is_name = |name: &&str| {
        let is_cut = name.starts_with('-') || name.ends_with(".git");
        !name.is_empty() && name.chars().all(is_plain) && !is_cut
    };
    if [name, owner].iter().flatten().any(|name| !is_name(name)) {
        return None;
    }
    Some(Asked {
        root: root.unwrap_or(".").into(),
        name: name.map(str::to_owned),
        owner: owner.map(str::to_owned),
        is_local,
    })
}

fn is_plain(sign: char) -> bool {
    sign.is_ascii_alphanumeric() || "._-".contains(sign)
}

/// The name of the folder in the signs that GitHub takes. GitHub cuts `.git` off itself.
fn name_of(text: &str) -> String {
    let text = text.strip_suffix(".git").unwrap_or(text).chars();
    let name: String = text
        .map(|sign| if is_plain(sign) { sign } else { '-' })
        .collect();
    name.trim_matches(['-', '.']).to_owned()
}

pub(crate) fn command(words: &[&str]) -> ExitCode {
    let Some(asked) = parse(words) else {
        eprintln!("usage: hard-eng {}", cli::usage_of("new"));
        return ExitCode::from(2);
    };
    let mut lines = Vec::new();
    let done = run(&asked, &mut lines);
    for line in lines {
        println!("hard-eng new: {line}");
    }
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hard-eng new: {error}");
            ExitCode::FAILURE
        }
    }
}

fn stop<T>(why: impl Into<String>) -> Result<T, CheckError> {
    Err(CheckError(why.into()))
}

fn run(asked: &Asked, lines: &mut Vec<String>) -> Result<(), CheckError> {
    let root = asked.root.canonicalize().map_err(io)?;
    let made = local(&root, lines)?;
    if asked.is_local {
        lines.push("nothing left this machine. `hard-eng new` without --local makes the private repository and pushes".into());
    } else {
        let repo = hosted(&root, asked, &made, lines)?;
        rules(&repo, lines)?;
        lines.push(format!(
            "GitHub judges this commit now: `gh run list --repo {repo} --branch {BASE}`. It must be green before the first merge"
        ));
    }
    lines.push(NEXT.into());
    Ok(())
}

const NEXT: &str = "next: ask the person in ONE message what is still open: what it is for and who uses it, the data and services it needs with the access to each (key, account, MCP), where it runs, and by which example a good result is seen. After the answer propose the stack with its reason. How things are done stands in the guides of `hard-eng read`; never look for it in other projects of the person. Then, on a branch, `hard-eng read plan`, and write a plan that another agent could build from";

/// The first commit, judged in a checkout of its own. Files of the person stay as they are and are only named.
/// It gets its branch only after it passed, so a start that stopped before leaves nothing to undo.
fn local(root: &Path, lines: &mut Vec<String>) -> Result<String, CheckError> {
    let has_git = may_start(root)?;
    if !root.join(pin::LOCK).is_file() {
        return stop(format!(
            "{} is not there. Next step: run the commands of \"Start\" in https://github.com/sgaabdu4/hard-eng, which bring it.",
            pin::LOCK
        ));
    }
    if !has_git {
        start_git(root)?;
    } else if done(root, &["rev-parse", "--show-object-format"])?.trim() != "sha1" {
        return stop(
            "GitHub does not take the kind of commit names of this repository. Next step: `git init --object-format=sha1` in a new folder, and start there.",
        );
    }
    for person in ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"] {
        // Else Git makes a name and a mail of the login and the machine.
        let words = ["-c", "user.useConfigOnly=true", "var", person];
        if !git_out(root, &words)?.status.success() {
            return stop(
                "Git does not know who makes the commit. Next step: `git config --global user.name <name>` and `git config --global user.email <mail>`, then start again.",
            );
        }
    }
    let first = match own_commit(root)? {
        Some(first) => {
            judged(root, &first)?;
            lines.push("the first commit was there already".into());
            first
        }
        None => first_commit(root, lines)?,
    };
    // A start that was killed left the commit without its files in the index.
    if done(root, &["ls-files"])?.is_empty() {
        done(root, &["reset", "--quiet"])?;
    }
    let left = others(root)?;
    if !left.is_empty() {
        lines.push(format!(
            "not in the commit and not pushed, because they are yours: {}. Bring in what belongs to the project on a branch, and write the rest, such as data of customers, into {IGNORE}",
            crate::plain::first_of(&left, SHOWN)
        ));
    }
    Ok(first)
}

fn start_git(root: &Path) -> Result<(), CheckError> {
    let first = format!("--initial-branch={BASE}");
    // GitHub takes no other kind of commit names.
    let words = ["init", "--quiet", "--object-format=sha1", &first];
    done(root, &words).map(drop)
}

/// Whether the folder is a repository of its own already. Refuses each folder that belongs to something else.
fn may_start(root: &Path) -> Result<bool, CheckError> {
    let git = fs::symlink_metadata(root.join(".git"));
    let is_bare = root.join("HEAD").is_file() && root.join("objects").is_dir();
    if let Some(outer) = outer_repository(root) {
        return stop(format!(
            "{} is inside another repository, {}. Next step: make a folder of its own for the project outside of it, and start there.",
            shown(root),
            shown(outer)
        ));
    }
    if is_home(root) || is_bare {
        return stop(format!(
            "{} is a repository without files, or is your home folder. Next step: make a folder of its own for the project, and start there.",
            shown(root)
        ));
    }
    if git.as_ref().is_ok_and(|git| !git.is_dir()) {
        return stop(format!(
            "{} is a second working folder of another repository. Next step: make a folder of its own for the project, and start there.",
            shown(root)
        ));
    }
    if fs::symlink_metadata(root.join(gitlab::TOP)).is_ok() {
        return stop(
            "this project is for GitLab, and `new` is for GitHub. Next step: `hard-eng read start`.",
        );
    }
    Ok(git.is_ok())
}

fn first_commit(root: &Path, lines: &mut Vec<String>) -> Result<String, CheckError> {
    if git::branch(root)?.as_deref() != Some(BASE) {
        return stop(format!(
            "this new repository is not on {BASE}. Next step: `git switch --orphan {BASE}`, then start again."
        ));
    }
    let staged = git::staged(root)?;
    if !staged.is_empty() {
        return stop(format!(
            "the index holds {}. The first commit holds only files of Hard Eng. Next step: `git read-tree --empty`, which leaves the files in the folder as they are, then start again.",
            crate::plain::first_of(&staged, SHOWN)
        ));
    }
    let strange = install::strange_in_new(root);
    if !strange.is_empty() {
        return stop(format!(
            "{} held text before, and it would be pushed with the first commit. Next step: move that text away, start again, and bring it back in a pull request.",
            crate::plain::first_of(&strange, SHOWN)
        ));
    }
    let outcome = with_settings(root)?;
    // Install wrote it for the packages of the person. The commit does not hold them, and the branch that brings them
    // brings their steps.
    let workflow = root.join(jobs::WORKFLOW);
    let is_link = |place: &&Path| fs::symlink_metadata(place).is_ok_and(|held| held.is_symlink());
    let mut inside = workflow.ancestors().take_while(|place| *place != root);
    if let Some(link) = inside.find(is_link) {
        return stop(format!(
            "{} is a symbolic link, and nothing is written through one. Next step: move it away, then start again.",
            shown(link)
        ));
    }
    fs::create_dir_all(workflow.with_file_name("")).map_err(io)?;
    fs::write(&workflow, pin::first_workflow(BASE)).map_err(io)?;
    lines.push(
        "Hard Eng is in the project: its program, hooks, rules for agents and checks for GitHub"
            .into(),
    );
    if let Some(open) = outcome.open
        && git::reads_modes(root)?
    {
        lines.push(format!("still open here: {open}"));
    }
    let first = written(root)?;
    judged(root, &first)?;
    // Refused when another start was faster, so no commit is ever replaced.
    let branch = format!("refs/heads/{BASE}");
    done(root, &["update-ref", &branch, &first, &"0".repeat(40)])?;
    done(root, &["reset", "--quiet"])?;
    lines.push("the first commit passed check and verify here".into());
    Ok(first)
}

/// Installs, with the settings and the ignored names of a new project where it has none.
fn with_settings(root: &Path) -> Result<install::Outcome, CheckError> {
    for (name, text) in [(IGNORE, IGNORED), (project::FILE, &pin::settings(BASE))] {
        let path = root.join(name);
        if fs::symlink_metadata(&path).is_err() {
            let mut file = fs::File::create_new(&path).map_err(io)?;
            file.write_all(text.as_bytes()).map_err(io)?;
        }
    }
    install::install(root, "hard-eng install", false).map_err(|error| CheckError(error.to_string()))
}

/// The names that the first commit may hold.
fn own_files() -> impl Iterator<Item = &'static str> {
    let own = install::FILES.into_iter().chain(pin::FILES);
    own.chain([project::FILE, IGNORE])
}

/// A commit of the files of Hard Eng that no branch names yet. It is made in an index of its own, with no hook and no
/// filter, so nothing that the person or a setting brings comes along.
fn written(root: &Path) -> Result<String, CheckError> {
    let folder = TempFolder::create("hard-eng-new-index")?;
    let run = |words: &[&str]| -> Result<String, CheckError> {
        let mut run = plain_git(root)?;
        run.env("GIT_INDEX_FILE", folder.path().join("index"));
        text_of(words, &run.args(words).output().map_err(io)?)
    };
    for name in own_files() {
        let path = root.join(name);
        let is_file = fs::symlink_metadata(&path).is_ok_and(|file| file.is_file());
        if !is_file || name == IGNORE && !is_ignored_by_us(&path) {
            continue;
        }
        let id = run(&["hash-object", "-w", "--no-filters", "--", name])?;
        let mode = if name == pin::PROGRAM {
            "100755"
        } else {
            "100644"
        };
        let entry = format!("{mode},{},{name}", id.trim());
        run(&["update-index", "--add", "--cacheinfo", &entry])?;
    }
    let tree = run(&["write-tree"])?;
    let commit = run(&["commit-tree", "-m", MESSAGE, tree.trim()])?;
    Ok(commit.trim().to_owned())
}

fn is_ignored_by_us(path: &Path) -> bool {
    fs::read(path).is_ok_and(|text| text == IGNORED.as_bytes())
}

fn outer_repository(root: &Path) -> Option<&Path> {
    root.ancestors()
        .skip(1)
        .find(|folder| folder.join(".git").exists())
}

fn is_home(root: &Path) -> bool {
    let home = std::env::var_os("HOME").and_then(|home| Path::new(&home).canonicalize().ok());
    root.parent().is_none() || home.as_deref() == Some(root)
}

/// The one commit of this repository, on its first branch. What it holds is asked by `judged`. The checkout of a start
/// that was killed is no branch, so its commit does not count.
fn own_commit(root: &Path) -> Result<Option<String>, CheckError> {
    let all = done(root, &["rev-list", "--branches", "--tags", "--remotes"])?;
    let on_base = git::branch(root)?.as_deref() == Some(BASE);
    match all.lines().collect::<Vec<_>>().as_slice() {
        [] if on_base || !git::has_commit(root)? => Ok(None),
        [one] if on_base && git::has_commit(root)? => {
            // Another message is the one of a person, and it would be pushed.
            let said = done(root, &["show", "--no-patch", "--format=%B", one])?;
            if said.trim() == MESSAGE {
                Ok(Some((*one).to_owned()))
            } else {
                stop(OLD)
            }
        }
        _ => stop(OLD),
    }
}

const OLD: &str = "this project has commits already, so it is no new one. Next step: `hard-eng read start`, which puts Hard Eng into it.";

/// The files that Git does not know and does not ignore, a folder as one name.
fn others(root: &Path) -> Result<Vec<String>, CheckError> {
    let words = [
        "ls-files",
        "--others",
        "--exclude-standard",
        "--directory",
        "-z",
    ];
    let out = git_out(root, &words)?;
    if !out.status.success() {
        text_of(&words, &out)?;
    }
    // The person knows the names as they are, and only a sign that a terminal reads is written in another way.
    let plain = |sign: char| {
        if sign.is_control() {
            sign.escape_default().to_string()
        } else {
            sign.to_string()
        }
    };
    let names = out.stdout.split(|byte| *byte == 0);
    let names = names.filter(|name| !name.is_empty());
    Ok(names
        .map(|name| git::escaped(name).chars().map(plain).collect())
        .collect())
}

/// Refuses a commit that holds other than what Hard Eng wrote, or not all of it.
fn holds_ours(root: &Path, commit: &str, checkout: &Path) -> Result<(), CheckError> {
    let listed = done(root, &["ls-tree", "-r", "--name-only", "-z", commit])?;
    let names: Vec<&str> = listed.split_terminator('\0').collect();
    // What is judged is the checkout, and a filter of Git can hide there what the commit holds.
    let mut filtered = Vec::new();
    for name in names
        .iter()
        .filter(|name| own_files().any(|own| own == **name))
    {
        let held = git_out(root, &["cat-file", "blob", &format!("{commit}:{name}")])?;
        if held.stdout != fs::read(checkout.join(name)).map_err(io)? {
            filtered.push((*name).to_owned());
        }
    }
    if !filtered.is_empty() {
        return stop(format!(
            "a setting of Git changes {} on its way, so what is judged is not what is pushed. Next step: find it with `git config --show-origin --get-regexp '^(filter|core.(attributesfile|autocrlf|eol))'`, take it out for this project, then start again.",
            crate::plain::first_of(&filtered, SHOWN)
        ));
    }
    let may_miss = |name: &str| {
        let of_other_host = [gitlab::PIPELINE, gitlab::SCRIPT].contains(&name);
        of_other_host || [IGNORE, "AGENTS.override.md"].contains(&name)
    };
    let strangers = names
        .iter()
        .copied()
        .filter(|name| !own_files().any(|own| own == *name));
    let missing = own_files().filter(|name| !names.contains(name) && !may_miss(name));
    let mut other: Vec<String> = strangers.map(str::to_owned).collect();
    other.extend(missing.map(str::to_owned));
    other.extend(install::strange_in_new(checkout));
    if names.contains(&IGNORE) && !is_ignored_by_us(&checkout.join(IGNORE)) {
        other.push(IGNORE.to_owned());
    }
    if !other.is_empty() {
        return stop(format!(
            "in the first commit {} is not as Hard Eng writes it, so nothing is pushed. Next step: `git update-ref -d HEAD && git read-tree --empty`, which leaves the files in the folder as they are, then start again.",
            crate::plain::first_of(&other, SHOWN)
        ));
    }
    Ok(())
}

/// Runs what a push asks for. The checkout of its own holds only the commit.
fn judged(root: &Path, commit: &str) -> Result<(), CheckError> {
    let (_folder, checkout) = checkout(root, commit)?;
    holds_ours(root, commit, checkout.path())?;
    let started = |words: &[&str]| {
        let mut run = Command::new(std::env::current_exe()?);
        run.args(words).current_dir(checkout.path());
        run.stdin(Stdio::null()).output()
    };
    // `check` names a tool that it needs and that did not come.
    started(&["tools", "install"]).map_err(io)?;
    for words in [
        &["packages", "refresh", "--base", git::EMPTY_TREE][..],
        &["check", "--base", git::EMPTY_TREE],
        &["verify", "--base", git::EMPTY_TREE],
    ] {
        let out = started(words).map_err(io)?;
        if !out.status.success() {
            return stop(format!(
                "`hard-eng {}` did not pass, and nothing was pushed. Next step: repair what it says here, then start again.\n{}",
                words.join(" "),
                last(&out)
            ));
        }
    }
    Ok(())
}

fn checkout(root: &Path, commit: &str) -> Result<(TempFolder, DetachedCheckout), CheckError> {
    let folder = TempFolder::create("hard-eng-new")?;
    let place = folder.path().join("first");
    Ok((folder, DetachedCheckout::new(root, &place, commit)?))
}

fn last(out: &Output) -> String {
    let all = [&*out.stdout, &*out.stderr].concat();
    let all = git::escaped(&all);
    let lines: Vec<&str> = all.lines().collect();
    let from = lines.len().saturating_sub(15);
    lines.get(from..).unwrap_or_default().join("\n")
}

/// Git as the person starts it, but only in this folder: a variable of the caller can name another place.
fn plain_git(root: &Path) -> Result<Command, CheckError> {
    let mut run = own_git(root)?;
    for name in [
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
    ] {
        run.env_remove(name);
    }
    // A push sends the commit itself, and not the one that `git replace` shows in its place.
    run.env("GIT_NO_REPLACE_OBJECTS", "1");
    run.stdin(Stdio::null());
    Ok(run)
}

fn git_out(root: &Path, words: &[&str]) -> Result<Output, CheckError> {
    plain_git(root)?.args(words).output().map_err(io)
}

fn done(root: &Path, words: &[&str]) -> Result<String, CheckError> {
    text_of(words, &git_out(root, words)?)
}

fn text_of(words: &[&str], out: &Output) -> Result<String, CheckError> {
    if !out.status.success() {
        return stop(format!(
            "`git {}` failed. Next step: repair what Git says here, then start again.\n{}",
            words.first().copied().unwrap_or_default(),
            last(out)
        ));
    }
    String::from_utf8(out.stdout.clone()).map_err(|_| CheckError("Git gave no UTF-8 text".into()))
}

/// Git that talks to GitHub. The step after a fault is the one that repairs it.
fn over_net(root: &Path, words: &[&str]) -> Result<String, CheckError> {
    let out = git_out(root, words)?;
    if out.status.success() {
        return text_of(words, &out);
    }
    let said = last(&out);
    let holds = |words: &[&str]| words.iter().any(|word| said.contains(word));
    let step = if holds(&["workflow"]) && holds(&["scope"]) {
        "`gh auth refresh --hostname github.com --scopes workflow`, which the person confirms in the browser"
    } else if holds(&[
        "could not read Username",
        "Authentication failed",
        "terminal prompts disabled",
    ]) {
        "`gh auth setup-git`, so that Git uses the sign-in of `gh`"
    } else if holds(&["GH007", "private email"]) {
        "`git config user.email <the noreply address of https://github.com/settings/emails>`, then `git update-ref -d HEAD && git read-tree --empty`, which leaves the files as they are"
    } else if holds(&["remote rejected"]) || !holds(&["hard-eng push:"]) {
        "repair what Git and GitHub say here"
    } else {
        "repair what the check says here"
    };
    stop(format!(
        "`git {}` did not reach its end on GitHub. Next step: {step}, then start again; it goes on from here.\n{said}",
        words.first().copied().unwrap_or_default()
    ))
}

enum Refused {
    /// `gh` is not there, not signed in, or got no answer of GitHub: what is so, and the step.
    NoAnswer(&'static str, String),
    /// What GitHub said, with its number.
    Said(String, String),
}

impl Refused {
    fn is(&self, number: &str) -> bool {
        matches!(self, Refused::Said(own, _) if own == number)
    }
}

/// Asks github.com with the sign-in of the person's own `gh`, whatever host `gh` uses else.
fn api(words: &[&str]) -> Result<Value, Refused> {
    let run = Command::new("gh")
        .args(["api", "--hostname", HOST])
        .args(words)
        .stdin(Stdio::null())
        .output()
        .map_err(|why| {
            let why = format!("`gh` cannot start ({})", why.kind());
            Refused::NoAnswer("install the GitHub program `gh`", why)
        })?;
    let answer = serde_json::from_slice::<Value>(&run.stdout);
    let sign_in = || {
        let step = "ask the person to run `gh auth login --hostname github.com`";
        Refused::NoAnswer(step, "`gh` is not signed in".into())
    };
    match (run.status.success(), answer) {
        (true, Ok(answer)) => Ok(answer),
        (false, Ok(answer)) if answer["message"].is_string() => {
            let number = &answer["status"];
            let number = number
                .as_str()
                .map_or_else(|| number.to_string(), str::to_owned);
            if number == "401" {
                return Err(sign_in());
            }
            let more = answer["errors"].as_array().into_iter().flatten();
            let more = more.filter_map(|error| error["message"].as_str());
            let said: Vec<&str> = answer["message"].as_str().into_iter().chain(more).collect();
            Err(Refused::Said(number, said.join(": ")))
        }
        // The number that `gh` gives when nobody is signed in.
        _ if run.status.code() == Some(4) => Err(sign_in()),
        _ => Err(Refused::NoAnswer(
            "look at the network and https://www.githubstatus.com",
            format!("GitHub gave no answer that is understood\n{}", last(&run)),
        )),
    }
}

fn told(why: Refused) -> CheckError {
    let (step, why) = match why {
        Refused::NoAnswer(step, why) => (step, why),
        Refused::Said(_, why) => ("repair what GitHub says here", why),
    };
    let (why, more) = why.split_once('\n').unwrap_or((&why, ""));
    let text = format!(
        "the project is ready here and was not pushed to GitHub: {why}. Next step: {step}, then start again; it goes on from here. Without GitHub: --local.\n{more}"
    );
    CheckError(text.trim_end().to_owned())
}

/// The name of the repository after the push. Only a private one of exactly the asked name that holds nothing, or only
/// this commit, is ever written to, and GitHub is asked right before the push.
fn hosted(
    root: &Path,
    asked: &Asked,
    commit: &str,
    lines: &mut Vec<String>,
) -> Result<String, CheckError> {
    let (repo, is_own) = wanted(root, asked)?;
    let has_origin = git::has_remote(root, ORIGIN)?;
    if has_origin {
        only_names(root, &repo)?;
    }
    let held = private(&repo, is_own, lines)?;
    if !has_origin {
        let address = address(&held)?;
        done(root, &["remote", "add", ORIGIN, &address])?;
        // A setting of the person can turn an address into another one.
        if let Err(why) = only_names(root, &repo) {
            done(root, &["remote", "remove", ORIGIN])?;
            return Err(CheckError(format!(
                "{}\nThe program took {ORIGIN} out again, so the cause is a setting: `git config --show-origin --get-regexp '^url'`.",
                why.0
            )));
        }
    }
    // The push starts in this checkout, and Git can read other settings there than in the folder of the person.
    let (_folder, checkout) = checkout(root, commit)?;
    let place = checkout.path();
    only_names(place, &repo)?;
    let refs = over_net(
        place,
        &["ls-remote", "--upload-pack=git-upload-pack", ORIGIN],
    )?;
    let own = format!("{commit}\trefs/heads/{BASE}");
    if refs.is_empty() {
        only_names(place, &repo)?;
        is_private(&repo, &api(&[&format!("repos/{repo}")]).map_err(told)?)?;
        let to = format!("{commit}:refs/heads/{BASE}");
        let how = ["--no-follow-tags", "--receive-pack=git-receive-pack"];
        over_net(place, &[&["push"], &how[..], &[ORIGIN, &to]].concat())?;
    } else if !refs.lines().any(|line| line == own) {
        return stop(format!(
            "{repo} holds other work already, so nothing was pushed. Next step: `git remote remove {ORIGIN}`, then start again with --name <another name>; or `hard-eng read start` for the project that is there."
        ));
    }
    over_net(
        root,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--upload-pack=git-upload-pack",
            ORIGIN,
            BASE,
        ],
    )?;
    done(root, &["remote", "set-head", ORIGIN, BASE])?;
    let up = format!("--set-upstream-to={ORIGIN}/{BASE}");
    done(root, &["branch", "--quiet", &up, BASE])?;
    lines.push(format!(
        "the first commit is on {repo}, a private repository, branch {BASE}"
    ));
    Ok(repo)
}

/// `<owner>/<name>` that is asked for, and whether the owner is the person who is signed in.
fn wanted(root: &Path, asked: &Asked) -> Result<(String, bool), CheckError> {
    let folder = root.file_name().and_then(|name| name.to_str());
    let name = asked.name.clone().or(folder.map(name_of));
    let user = api(&["user"]).map_err(told)?;
    let login = user["login"].as_str().unwrap_or_default();
    let owner = asked.owner.as_deref().unwrap_or(login);
    let repo = format!("{owner}/{}", name.unwrap_or_default());
    if login.is_empty() || !crate::host::is_repo_name(&repo) {
        return stop(
            "the folder has no name that GitHub takes. Next step: start again with --name <name>.",
        );
    }
    Ok((repo, owner.eq_ignore_ascii_case(login)))
}

/// Refuses an `origin` that reads from or writes to another place than this repository.
fn only_names(root: &Path, repo: &str) -> Result<(), CheckError> {
    let mut all = done(root, &["remote", "get-url", "--all", ORIGIN])?;
    all.push_str(&done(
        root,
        &["remote", "get-url", "--push", "--all", ORIGIN],
    )?);
    let is_other =
        |address: &&str| !repo_of(address).is_some_and(|own| own.eq_ignore_ascii_case(repo));
    match all.lines().find(is_other) {
        None => Ok(()),
        Some(address) => {
            let step = match repo_of(address)
                .as_deref()
                .and_then(|own| own.split_once('/'))
            {
                Some((owner, name)) => format!(
                    "start again with --owner {owner} --name {name} when that is the right one, else `git remote remove {ORIGIN}`, then start again"
                ),
                None => format!(
                    "`git remote remove {ORIGIN}`, and look for `url.*.insteadOf` in `git config --list`, then start again; without GitHub: --local"
                ),
            };
            stop(format!(
                "{ORIGIN} goes to {}, not to {repo} on GitHub, so nothing was pushed. Next step: {step}.",
                git::escaped(without_key(address).as_bytes())
            ))
        }
    }
}

/// An address can hold a password before its `@`.
fn without_key(address: &str) -> &str {
    address.rsplit_once('@').map_or(address, |(_, rest)| rest)
}

/// `<owner>/<name>` of an address on GitHub. A name or a key before the `@` changes nothing of the place.
fn repo_of(address: &str) -> Option<String> {
    let path = match address.strip_prefix("https://") {
        Some(rest) => {
            let (host, path) = rest.split_once('/')?;
            let (user, host) = host.split_once('@').unwrap_or(("", host));
            // The host of an address also ends at signs such as `?`, and then the rest is no host.
            let is_key = user
                .chars()
                .all(|sign| is_plain(sign) || ":%~".contains(sign));
            (host == HOST && is_key).then_some(path)?
        }
        None => ["git@github.com:", "ssh://git@github.com/"]
            .iter()
            .find_map(|start| address.strip_prefix(start))?,
    };
    let path = path.strip_suffix(".git").unwrap_or(path);
    crate::host::is_repo_name(path).then(|| path.to_owned())
}

/// What GitHub says of the repository of this name, which is made when it is not there. Refuses each that is not
/// private, also one that each member of a company can read.
fn private(repo: &str, is_own: bool, lines: &mut Vec<String>) -> Result<Value, CheckError> {
    let held = match api(&[&format!("repos/{repo}")]) {
        Err(why) if why.is("404") => {
            let (owner, name) = repo.split_once('/').unwrap_or_default();
            let path = if is_own {
                "user/repos".to_owned()
            } else {
                format!("orgs/{owner}/repos")
            };
            let name = format!("name={name}");
            let words = ["--method", "POST", &path, "-f", &name];
            let kind = ["-F", "private=true", "-F", "delete_branch_on_merge=true"];
            let made = api(&[&words[..], &kind].concat());
            // The person may stop after a later fault, and then this line alone names the repository.
            match &made {
                Ok(_) => lines.push(format!("made the repository {repo} on GitHub")),
                Err(Refused::NoAnswer(..)) => lines.push(format!(
                    "GitHub was asked to make {repo} and gave no clear answer: {repo} may be there now, and the next start looks"
                )),
                Err(Refused::Said(..)) => {}
            }
            made
        }
        held => held,
    }
    .map_err(told)?;
    is_private(repo, &held)?;
    Ok(held)
}

fn is_private(repo: &str, held: &Value) -> Result<(), CheckError> {
    let is_same = held["full_name"]
        .as_str()
        .is_some_and(|name| name.eq_ignore_ascii_case(repo));
    if !is_same || held["visibility"] != "private" {
        return stop(format!(
            "GitHub does not say that {repo} is a private repository of this name, so nothing was pushed. Next step: start again with --name <another name>, or the person makes it private."
        ));
    }
    Ok(())
}

fn address(held: &Value) -> Result<String, CheckError> {
    let wants_ssh = Command::new("gh")
        .args(["config", "get", "git_protocol", "--host", HOST])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|out| out.stdout.starts_with(b"ssh"));
    match held[if wants_ssh { "ssh_url" } else { "clone_url" }].as_str() {
        Some(address) => Ok(address.to_owned()),
        None => stop("GitHub gave no address of the repository. Next step: start again."),
    }
}

/// Sets the rules of the branch that this command pushed, only where GitHub says that it has none.
fn rules(repo: &str, lines: &mut Vec<String>) -> Result<(), CheckError> {
    let path = format!("repos/{repo}/branches/{BASE}/protection");
    let set = match api(&[&path]) {
        Ok(_) => {
            lines.push(format!("{BASE} has its branch rules already"));
            return Ok(());
        }
        Err(why) if why.is("404") => {
            let words = crate::branch_rules::for_new_branch(repo, BASE);
            let words: Vec<&str> = words.iter().map(String::as_str).skip(2).collect();
            api(&words)
        }
        Err(why) => Err(why),
    };
    match set {
        Ok(_) => lines.push(format!(
            "{BASE} takes only a pull request with green check and verify"
        )),
        Err(Refused::Said(_, why)) if why.to_lowercase().contains(PLAN) => lines.push(format!(
            "{BASE} has no branch rules: GitHub gives them to a private repository only with a paid plan. The checks run all the same, and the hooks here refuse a push to {BASE}"
        )),
        Err(Refused::Said(_, why) | Refused::NoAnswer(_, why)) => {
            return stop(format!(
                "everything is on GitHub, but {BASE} has no branch rules: {why}. Next step: start again before the next commit; later `hard-eng branch-rules --repo {}` shows them.",
                shell_word(Path::new(repo))
            ));
        }
    }
    Ok(())
}
