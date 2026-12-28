//! The list of the commands, for `hard-eng help`.
use crate::cli::usages;

/// Each group with its commands, and what each one does.
const GROUPS: [(&str, &[(&str, &str)]); 5] = [
    (
        "Each change",
        &[
            (
                "check",
                "format, lint, types, rules, secrets and packages of the change",
            ),
            (
                "verify",
                "the tests that the change reaches, and the lines they cover",
            ),
            ("format", "formats the changed files"),
            ("plan", "judges a file of acceptance criteria"),
            (
                "faults",
                "plants small faults and names each that no test finds",
            ),
            (
                "scripts",
                "runs the build and the browser tests of the project",
            ),
            (
                "review",
                "a brief for a separate reviewer, and the answer to it",
            ),
            (
                "look",
                "pictures of the changed screens for a separate reader, and the answer",
            ),
            ("read", "the guides for an agent"),
        ],
    ),
    (
        "Set up a project",
        &[
            (
                "new",
                "from an empty folder to a private repository on GitHub, with its rules",
            ),
            (
                "install",
                "writes the hooks, the Git hook and the block in AGENTS.md",
            ),
            (
                "tools",
                "`tools install` gets the pinned tools, `tools path` names one",
            ),
            ("setup", "one commit with the format and the type settings"),
            ("whole", "judges every file of the project"),
            ("old", "counts findings that were there before"),
            (
                "pin",
                "which program the project names, and a move to a newer one",
            ),
            (
                "branch-rules",
                "what the rules of the branch lack on GitHub or GitLab",
            ),
            ("pipeline", "judges the pipeline of GitLab"),
        ],
    ),
    (
        "Bring a change in",
        &[
            ("push", "what the Git hook asks before a push"),
            ("request", "writes or checks the text of a pull request"),
            ("decide", "says what a merge still lacks"),
            ("merge", "merges when `decide` allows it"),
            (
                "delivered",
                "says if the base branch passed after the merge",
            ),
            (
                "tidy",
                "removes finished worktrees with their branches and containers",
            ),
        ],
    ),
    (
        "Look closer",
        &[
            ("jobs", "the jobs that a change needs"),
            ("units", "the deploy units that a change reaches"),
            ("impact", "the files that a change reaches"),
            (
                "parts",
                "the parts of the design library for a job in plain words",
            ),
            (
                "apps",
                "runs a program with the base and the change side by side",
            ),
            ("screen", "measures and compares the screens of both"),
            ("stack", "starts the local backend"),
            (
                "drift",
                "compares the tables of a live Appwrite project with its config file",
            ),
            ("service", "runs one criterion against the real service"),
            ("eval", "judges the record of an AI feature"),
            ("rows", "compares rows of live data before and after"),
            (
                "live",
                "stores the trial and the backup of a script for live data",
            ),
            ("versions", "which versions are behind, and moves them"),
            ("version-only", "says if a change only moves versions"),
            (
                "packages",
                "`packages refresh` gets the newest list of known faults",
            ),
            ("learn", "records why something failed two times"),
            ("ask", "stores a question to the person"),
            ("answers", "what the person decided before"),
            ("blocked", "records a stop that comes from outside"),
        ],
    ),
    (
        "For other programs",
        &[
            ("hook", "answers the hooks of an agent client"),
            ("stage", "the first job of the workflow"),
            ("apple", "builds and tests iPhone and Mac code, on a Mac"),
        ],
    ),
];

fn commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUPS.iter().flat_map(|(_, rows)| rows.iter().copied())
}

pub(crate) fn is_command(word: &str) -> bool {
    commands().any(|(name, _)| name == word)
}

/// The list, with one line for each command.
pub(crate) fn list() -> String {
    let mut lines = vec!["usage: hard-eng <command> [<words>]".to_owned()];
    for (group, rows) in GROUPS {
        lines.push(format!("\n{group}"));
        lines.extend(
            rows.iter()
                .map(|(name, what)| format!("  {name:<13} {what}")),
        );
    }
    lines.push("\nThe words of one command: hard-eng help <command>".to_owned());
    lines.push("The settings of hard-eng.json: hard-eng read settings".to_owned());
    lines.join("\n")
}

/// Each form of one command. `None` for a word that is no command.
pub(crate) fn of(command: &str) -> Option<String> {
    let (_, what) = commands().find(|(name, _)| *name == command)?;
    let forms: Vec<String> = forms(command)
        .into_iter()
        .map(|form| format!("  hard-eng {form}"))
        .collect();
    let shown = if forms.is_empty() {
        format!("  hard-eng {command}")
    } else {
        forms.join("\n")
    };
    Some(format!("{command}: {what}\n{shown}"))
}

pub(crate) fn forms(command: &str) -> Vec<&'static str> {
    usages()
        .into_iter()
        .flat_map(str::lines)
        .flat_map(|line| line.trim().trim_start_matches("usage: ").split(" | "))
        .map(|form| form.trim_start_matches("hard-eng "))
        .filter(|form| {
            let first = form.split(' ').next().unwrap_or_default();
            first.split('|').any(|name| name == command)
        })
        .collect()
}

/// What a word that is no command gets.
pub(crate) fn unknown(word: &str) -> String {
    let near = commands()
        .map(|(name, _)| (distance(word, name), name))
        .min()
        .filter(|(steps, name)| *steps <= 2 && *steps < name.len());
    let near = near.map_or_else(String::new, |(_, name)| {
        format!(" The nearest one is `hard-eng {name}`.")
    });
    format!(
        "hard-eng: there is no command {}.{near} Next step: `hard-eng help` lists the commands.",
        crate::plain::one_line(word)
    )
}

/// How many letters have to be added, removed or changed.
fn distance(left: &str, right: &str) -> usize {
    let mut row: Vec<usize> = (0..=right.chars().count()).collect();
    for (at, one) in left.chars().enumerate() {
        let mut next = vec![at + 1];
        for ((other, above), corner) in right.chars().zip(row.iter().skip(1)).zip(&row) {
            let beside = next.last().copied().unwrap_or_default();
            next.push(
                (corner + usize::from(one != other))
                    .min(above + 1)
                    .min(beside + 1),
            );
        }
        row = next;
    }
    row.last().copied().unwrap_or_default()
}
