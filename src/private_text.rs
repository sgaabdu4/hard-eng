//! Text that names one machine or one session of an agent. It is no secret, but it tells a reader
//! whose machine it was, and it leads nowhere for everyone else.

const PATH: &str =
    "hard-eng.private-path, a folder of one machine: write the path from the project root";
const SESSION: &str = "hard-eng.session-id, the ID of an agent session: leave it out";

/// Names that stand for anyone, and the accounts of images and build machines.
const ANYONE: [&str; 53] = [
    "admin",
    "administrator",
    "alice",
    "app",
    "appuser",
    "bar",
    "bob",
    "builder",
    "carol",
    "circleci",
    "claude",
    "codespace",
    "coder",
    "default",
    "demo",
    "deploy",
    "dev",
    "developer",
    "doe",
    "ec2-user",
    "example",
    "foo",
    "gitpod",
    "guest",
    "homeuser",
    "jane",
    "janedoe",
    "jdoe",
    "john",
    "johndoe",
    "jovyan",
    "linuxbrew",
    "name",
    "node",
    "nonroot",
    "pi",
    "public",
    "root",
    "runner",
    "runneradmin",
    "sample",
    "shared",
    "somebody",
    "someone",
    "test",
    "tester",
    "travis",
    "ubuntu",
    "user",
    "username",
    "vagrant",
    "vscode",
    "work",
];
/// A path of a web site can start with `/home/` too, so there the folder after the name must be one
/// that people have.
const OWN_FOLDERS: [&str; 16] = [
    "code",
    "desktop",
    "dev",
    "developer",
    "documents",
    "downloads",
    "git",
    "github",
    "go",
    "programming",
    "projects",
    "repos",
    "source",
    "src",
    "work",
    "workspace",
];
/// An ID of this form starts with its version.
const SESSIONS: [&str; 2] = ["session_01", "cse_01"];
const SESSION_LENGTH: usize = 20;

/// The rules that this line breaks.
pub(crate) fn found(line: &str, reads_paths: bool) -> impl Iterator<Item = &'static str> {
    let path = (reads_paths && names_a_machine(line)).then_some(PATH);
    path.into_iter()
        .chain(names_a_session(line).then_some(SESSION))
}

fn names_a_machine(line: &str) -> bool {
    let plain = line.replace("\\\\", "/").replace('\\', "/");
    let after = |start: &'static str| {
        plain
            .match_indices(start)
            .filter_map(|(at, _)| Some((plain.get(..at)?, plain.get(at + start.len()..)?)))
    };
    after("/Users/")
        .any(|(front, rest)| (starts_a_path(front) || is_drive(front)) && home(rest).is_some())
        || after("/home/").any(|(front, rest)| {
            let folder = home(rest).and_then(|rest| rest.split_once('/').map(|(folder, _)| folder));
            starts_a_path(front) && folder.is_some_and(is_own_folder)
        })
        || after("/var/folders/").any(|(front, rest)| {
            let mut parts = rest.split('/').map(word);
            (starts_a_path(front) || front.ends_with("/private"))
                && parts.next().is_some_and(|part| part.len() == 2)
                && parts.next().is_some_and(|part| part.len() > SESSION_LENGTH)
        })
}

/// What follows the folder of a person, when the name stands for one.
fn home(rest: &str) -> Option<&str> {
    let name = rest.split('/').next().filter(|name| word(name) == *name)?;
    let known = name.to_ascii_lowercase();
    let is_someone = name.len() > 2
        && name.starts_with(|one: char| one.is_ascii_alphabetic())
        && !known.starts_with("your")
        && !ANYONE.contains(&known.as_str());
    rest.get(name.len()..)?
        .strip_prefix('/')
        .filter(|_| is_someone)
}

fn word(text: &str) -> &str {
    let is_part = |one: char| one.is_ascii_alphanumeric() || "._-".contains(one);
    text.get(..text.len() - text.trim_start_matches(is_part).len())
        .unwrap_or_default()
}

fn is_own_folder(folder: &str) -> bool {
    let is_hidden = folder.len() > 1 && folder.starts_with('.') && folder != "..";
    is_hidden || OWN_FOLDERS.contains(&folder.to_ascii_lowercase().as_str())
}

/// The path starts at the root of the file system and not inside an address or another path.
fn starts_a_path(front: &str) -> bool {
    front.ends_with("file://")
        || !front.ends_with(|one: char| one.is_alphanumeric() || "/._-~$})>*@%".contains(one))
}

fn is_drive(front: &str) -> bool {
    front
        .strip_suffix(':')
        .and_then(|front| front.strip_suffix(|one: char| one.is_ascii_alphabetic()))
        .is_some_and(|front| !front.ends_with(|one: char| one.is_alphanumeric()))
}

fn names_a_session(line: &str) -> bool {
    SESSIONS.iter().any(|start| {
        line.match_indices(start).any(|(at, _)| {
            let front = line.get(..at).unwrap_or_default();
            let rest = line.get(at + start.len()..).unwrap_or_default();
            let length = rest
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric())
                .count();
            length >= SESSION_LENGTH && !front.ends_with(|one: char| one.is_alphanumeric())
        })
    })
}
