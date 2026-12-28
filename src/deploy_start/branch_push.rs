//! Commands of a job that write a branch which only a pull request may change.

use super::github::{self, Workflow};
use super::scripts;
use super::way::Read;
use super::{Project, WORKFLOWS, is_pipeline, yaml};
use std::collections::BTreeSet;
use yaml_serde::Value as Yaml;

/// The branches that Hard Eng protects in each project, beside the one that work goes to.
const PROTECTED: [&str; 2] = ["main", "master"];
/// Actions that push a commit, each with its input for the branch.
const ACTIONS: [(&str, &str); 4] = [
    ("stefanzweifel/git-auto-commit-action", "branch"),
    ("ad-m/github-push-action", "branch"),
    ("EndBug/add-and-commit", "new_branch"),
    ("devops-infra/action-commit-push", "target_branch"),
];
/// Ways to call a program from a script.
const RUNS: [&str; 12] = [
    "exec",
    "execSync",
    "execa",
    "run",
    "system",
    "spawn",
    "sh",
    "shell",
    "popen",
    "call",
    "check_call",
    "check_output",
];
/// Words that can stand before a command.
const BEFORE: [&str; 11] = [
    "&", "!", "if", "then", "else", "do", "{", "sudo", "run:", "until", "while",
];
/// The names of the own repository in a URL.
const OWN_PLACE: [&str; 2] = ["GITHUB_REPOSITORY", "github.repository"];
const DEFAULT: &str = "github.event.repository.default_branch";
const OWN: [&str; 6] = [
    "$GITHUB_REF_NAME",
    "${GITHUB_REF_NAME}",
    "$env:GITHUB_REF_NAME",
    "${{github.ref_name}}",
    "$GITHUB_REF",
    "${{github.ref}}",
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Push {
    pub(crate) file: String,
    pub(crate) job: String,
    pub(crate) branch: String,
    /// The command or the action.
    pub(crate) by: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Target {
    /// The empty name is the default branch.
    Named(String),
    /// The branch that the job got from the host.
    Own,
}

/// The word that ends a text for another program, which starts behind `<<`.
fn end_of_text(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("<<")?;
    let word = rest
        .trim_start_matches(['-', ' '])
        .split_whitespace()
        .next()?;
    let word = word.trim_matches(['\'', '"']);
    let is_word = !word.is_empty() && word.chars().all(|c| c.is_ascii_uppercase() || c == '_');
    is_word.then(|| word.to_owned())
}

/// Each line as one command, also when it goes on in the next line of the file.
fn commands(text: &str) -> Vec<String> {
    const SPOKEN: [&str; 6] = ["#", "//", "*", "echo ", "printf ", "Write-Host "];
    let whole = text
        .replace("\r\n", "\n")
        .replace("\\\n", " ")
        .replace("`\n", " ")
        .replace("`:", ":");
    let mut end: Option<String> = None;
    let mut found = Vec::new();
    for line in whole.lines() {
        if let Some(word) = &end {
            if line.trim() == word {
                end = None;
            }
            continue;
        }
        end = end_of_text(line);
        for part in line.split([';', '|']).flat_map(|part| part.split("&&")) {
            let part = part.split_whitespace().collect::<Vec<_>>().join(" ");
            if !SPOKEN.iter().any(|start| part.starts_with(start)) {
                found.push(part.replace("${{ ", "${{").replace(" }}", "}}"));
            }
        }
    }
    found
}

/// Whether a script calls Git here, with a text or a list, and does not only speak of it.
fn is_called(command: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let is_run = |form: &str| {
        let before = command.split_once(form).map(|(before, _)| before);
        let caller = before.and_then(|before| before.rsplit(|c| !is_name(c)).next());
        caller.is_some_and(|caller| RUNS.contains(&caller))
    };
    let is_list = ["\"git\",", "'git',", "$`git "]
        .iter()
        .any(|form| command.contains(form));
    is_list || ["(\"git ", "('git ", "(`git "].into_iter().any(is_run)
}

/// What stands behind `git push` in the command, as a shell or as a list of words has it.
fn pushed_words(is_shell: bool, command: &str) -> Option<Vec<String>> {
    let plain: String = command
        .chars()
        .map(|c| if "'\",[]()".contains(c) { ' ' } else { c })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let at = words
        .iter()
        .position(|word| *word == "git" || word.ends_with("/git"))?;
    let before = at.checked_sub(1).and_then(|at| words.get(at));
    let is_text = command.starts_with(['"', '\'', '`']);
    // In another language than that of a shell such a line is a part of a text.
    let is_started = is_shell
        && before.map_or(!is_text, |word| BEFORE.contains(word) || word.contains('='))
        && !command.contains("=\"git ")
        && !command.contains("='git ")
        || is_called(command);
    if !is_started {
        return None;
    }
    let rest = words.get(at + 1..)?;
    let push = rest.iter().position(|word| *word == "push")?;
    // Only options of Git itself, with their values, stand between the two.
    let mut is_value = false;
    for word in rest.get(..push)? {
        if !is_value && !word.starts_with('-') {
            return None;
        }
        is_value = !is_value && ["-C", "-c", "--git-dir", "--work-tree"].contains(word);
    }
    let goes_on =
        |word: &&&str| !(word.contains('>') || ["&", "}"].contains(*word) || word.starts_with('#'));
    let words = rest.get(push + 1..)?.iter().take_while(goes_on);
    Some(words.map(|word| (*word).to_owned()).collect())
}

fn target(named: &str) -> Option<Target> {
    let named = named.trim_start_matches('+');
    let to = match named.rsplit_once(':') {
        Some((from, _)) if from.ends_with("$env") => named,
        Some((_, to)) => to,
        None => named,
    };
    let name = to.strip_prefix("refs/heads/").unwrap_or(to);
    if ["HEAD", "@"].contains(&to) || OWN.contains(&name) {
        return Some(Target::Own);
    }
    if name.contains(DEFAULT) {
        return Some(Target::Named(String::new()));
    }
    let is_plain =
        !name.is_empty() && !name.contains(['$', '{', '*']) && !name.starts_with("refs/");
    is_plain.then(|| Target::Named(name.to_owned()))
}

/// The branches that a `git push` with these words writes.
fn targets(words: &[String]) -> Vec<Target> {
    const WITH_VALUE: [&str; 5] = ["-o", "--push-option", "--repo", "--receive-pack", "--exec"];
    let has = |option: &str| words.iter().any(|word| word == option);
    if has("--dry-run") || has("-n") {
        return Vec::new();
    }
    let mut names = Vec::new();
    let mut is_value = false;
    for word in words {
        if is_value || word.starts_with('-') {
            is_value = !is_value && WITH_VALUE.contains(&word.as_str());
        } else {
            names.push(word.as_str());
        }
    }
    let (remote, refs) = names
        .split_first()
        .map_or(("origin", &[][..]), |(one, rest)| (*one, rest));
    // Another repository has rules of its own.
    let is_own = remote == "origin" || OWN_PLACE.iter().any(|it| remote.contains(it));
    if !is_own || refs.first() == Some(&"tag") {
        return Vec::new();
    }
    if refs.is_empty() {
        return if has("--tags") {
            Vec::new()
        } else {
            vec![Target::Own]
        };
    }
    refs.iter().filter_map(|one| target(one)).collect()
}

/// If the branch that a run of this workflow gets can be this one.
fn can_run_on(text: &Yaml, branch: &str) -> bool {
    github::events(text).iter().any(|(event, filter)| {
        if event.starts_with("pull_request") || event == "merge_group" {
            return false;
        }
        if event != "push" {
            return true;
        }
        let has = |name: &str| filter.is_some_and(|filter| filter.get(name).is_some());
        let is_for_tags = has("tags") && !has("branches");
        !is_for_tags && github::admits(*filter, branch)
    })
}

/// If a condition keeps the job or step away from each run on a protected branch.
fn is_elsewhere(holder: &Yaml, protected: &BTreeSet<&str>) -> bool {
    let condition = holder.get("if").and_then(Yaml::as_str).unwrap_or_default();
    let condition = condition.replace([' ', '"'], "");
    if condition.contains("||") {
        return false;
    }
    let is_out = |name: &&str| {
        let forms = [format!("!='refs/heads/{name}'"), format!("!='{name}'")];
        forms.iter().any(|form| condition.contains(form))
    };
    let is_named = condition.contains("ref_name=='");
    let is_in = |name: &&str| {
        condition.contains(&format!("'refs/heads/{name}'"))
            || condition.contains(&format!("ref_name=='{name}'"))
    };
    condition.contains("=='pull_request")
        || protected.iter().any(is_out)
        || (is_named || condition.contains("=='refs/heads/")) && !protected.iter().any(is_in)
}

/// The steps of a job with those of its own actions, and what they run.
fn parts(job: &Yaml, read: &Read<'_>, protected: &BTreeSet<&str>) -> (Vec<String>, Vec<Yaml>) {
    let (mut commands, mut all) = (Vec::new(), Vec::new());
    let mut waiting = vec![job.clone()];
    let mut seen = BTreeSet::new();
    while let Some(mut holder) = waiting.pop() {
        let steps = holder.get("steps").and_then(Yaml::as_sequence);
        let kept = steps.into_iter().flatten();
        let kept: Vec<Yaml> = kept
            .filter(|step| !is_elsewhere(step, protected))
            .cloned()
            .collect();
        for step in &kept {
            let own = step.get("uses").and_then(Yaml::as_str);
            let own =
                own.and_then(|uses| uses.strip_prefix("./").or_else(|| uses.strip_prefix("$/")));
            let Some(folder) = own.filter(|folder| seen.insert((*folder).to_owned())) else {
                continue;
            };
            let folder = folder.trim_end_matches('/');
            let mut files = ["action.yml", "action.yaml"].iter();
            let text = files.find_map(|name| read(&format!("{folder}/{name}")));
            let action = text.and_then(|text| yaml(&text).ok());
            waiting.extend(action.and_then(|action| action.get("runs").cloned()));
        }
        if let Some(fields) = holder.as_mapping_mut() {
            fields.insert("steps".into(), Yaml::Sequence(kept.clone()));
        }
        commands.extend(scripts::of_job(&holder));
        all.extend(kept);
    }
    (commands, all)
}

/// What the commands of a job do to the place that a push without a name goes to.
#[derive(Default)]
struct Moves {
    to_another_repository: bool,
    to_another_branch: bool,
}

impl Moves {
    fn of(commands: &[(bool, String)], protected: &BTreeSet<&str>) -> Moves {
        let mut moves = Moves::default();
        for (_, command) in commands {
            let has = |form: &str| command.contains(form);
            let is_own = OWN_PLACE.iter().any(|it| command.contains(it));
            moves.to_another_repository |=
                has("git init") || !is_own && (has("git clone") || has("remote set-url"));
            let mut forms = ["git checkout ", "git switch "].iter();
            let word = forms.find_map(|form| command.split_once(form));
            let word = word.and_then(|(_, rest)| rest.split_whitespace().next());
            let is_other = word.is_some_and(|word| {
                let word = word.trim_matches(['"', '\'']);
                let is_new = ["-b", "-B", "-c", "-C", "--orphan", "--create"].contains(&word);
                let is_none = word.starts_with('-') || [".", "HEAD"].contains(&word);
                is_new || !is_none && !protected.contains(word) && !OWN.contains(&word)
            });
            moves.to_another_branch |= is_other || has("worktree add");
        }
        moves
    }
}

/// If the step starts the action, in any version.
fn uses(step: &Yaml, action: &str) -> bool {
    let used = step.get("uses").and_then(Yaml::as_str);
    let used = used.and_then(|used| used.split('@').next());
    used.is_some_and(|used| used.eq_ignore_ascii_case(action))
}

fn input(step: &Yaml, name: &str) -> Option<String> {
    match step.get("with")?.get(name)? {
        Yaml::String(text) => Some(text.replace(' ', "")),
        Yaml::Bool(is_true) => Some(is_true.to_string()),
        _ => None,
    }
}

fn is_of_another(step: &Yaml) -> bool {
    input(step, "repository").is_some_and(|it| it != "${{github.repository}}")
}

/// The branch that work goes to, and all that are protected.
struct Branches<'a> {
    default: &'a str,
    protected: BTreeSet<&'a str>,
}

pub(crate) fn pushes(project: &Project<'_>, read: &Read<'_>) -> BTreeSet<Push> {
    let branches = Branches {
        default: project.base_branch.unwrap_or("main"),
        protected: PROTECTED.into_iter().chain(project.base_branch).collect(),
    };
    let mut found = BTreeSet::new();
    for (path, text) in project.texts {
        if !is_pipeline(path) || !path.starts_with(WORKFLOWS) {
            continue;
        }
        let Ok(text) = yaml(text) else { continue };
        for (job, body) in Workflow::of(path, &text).jobs {
            for (branch, by) in written(&text, body, read, &branches) {
                found.insert(Push {
                    file: path.clone(),
                    job: job.clone(),
                    branch,
                    by,
                });
            }
        }
    }
    found
}

/// The protected branches that a job writes, each with the command or the action.
fn written(
    text: &Yaml,
    job: &Yaml,
    read: &Read<'_>,
    Branches { default, protected }: &Branches<'_>,
) -> Vec<(String, String)> {
    if is_elsewhere(job, protected) {
        return Vec::new();
    }
    let (runs, steps) = parts(job, read, protected);
    let all = runs.iter().map(|run| scripts::texts(run, read));
    let all: Vec<(bool, String)> = all
        .flatten()
        .flat_map(|(is_shell, text)| {
            let commands = commands(&text).into_iter();
            commands.map(move |command| (is_shell, command))
        })
        .collect();
    let checkouts = steps.iter().filter(|step| uses(step, "actions/checkout"));
    let checkouts: Vec<&Yaml> = checkouts.collect();
    let moves = Moves::of(&all, protected);
    if moves.to_another_repository || checkouts.iter().any(|step| is_of_another(step)) {
        return Vec::new();
    }
    let given = checkouts.iter().find_map(|step| input(step, "ref"));
    let given = given.map_or(Some(Target::Own), |named| target(&named));
    let own = protected.iter().copied().find(|branch| match &given {
        Some(Target::Own) => can_run_on(text, branch),
        Some(Target::Named(name)) if name.is_empty() => branch == default,
        Some(Target::Named(name)) => name == branch,
        None => false,
    });
    let own = own.filter(|_| !moves.to_another_branch);
    let branch_of = |target: Target| match target {
        Target::Own => own,
        Target::Named(name) if name.is_empty() => Some(*default),
        Target::Named(name) => protected.iter().copied().find(|one| *one == name),
    };
    let mut found = Vec::new();
    for (is_shell, command) in &all {
        for one in pushed_words(*is_shell, command)
            .iter()
            .flat_map(|words| targets(words))
        {
            found.extend(branch_of(one).map(|branch| (branch.to_owned(), command.clone())));
        }
    }
    for step in &steps {
        let action = ACTIONS.iter().find(|(action, _)| uses(step, action));
        let Some((action, name)) = action else {
            continue;
        };
        if input(step, "push").as_deref() == Some("false") || is_of_another(step) {
            continue;
        }
        let named = input(step, name).map_or(Some(Target::Own), |name| target(&name));
        let branch = named.and_then(branch_of);
        found.extend(branch.map(|branch| (branch.to_owned(), (*action).to_owned())));
    }
    found
}
