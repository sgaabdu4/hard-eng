//! Text that names one machine or one session of an agent. It is no secret, but it tells a reader
//! whose machine it was, and it leads nowhere for everyone else.

const PATH: &str =
    "hard-eng.private-path, a folder of one machine: write the path from the project root";
const SESSION: &str = "hard-eng.session-id, the ID of an agent session: leave it out";

/// Names that stand for anyone, and the accounts of build machines, in the form of `plain`.
const ANYONE: [&str; 97] = [
    "abc",
    "admin",
    "administrator",
    "airflow",
    "alice",
    "anonymous",
    "anybody",
    "anyone",
    "app",
    "appuser",
    "azureuser",
    "bar",
    "bob",
    "builder",
    "buildkite",
    "bun",
    "carol",
    "circleci",
    "claude",
    "codebuild",
    "coder",
    "codespace",
    "containeradministrator",
    "containeruser",
    "default",
    "demo",
    "deploy",
    "dev",
    "developer",
    "distiller",
    "doe",
    "dummy",
    "ec2user",
    "elixir",
    "example",
    "exampleuser",
    "fake",
    "firstlast",
    "firstname",
    "firstnamelastname",
    "foo",
    "foobar",
    "git",
    "gitpod",
    "gradle",
    "guest",
    "homeuser",
    "jane",
    "janedoe",
    "janesmith",
    "jdoe",
    "jenkins",
    "john",
    "johndoe",
    "johnsmith",
    "jovyan",
    "jsmith",
    "lastname",
    "linuxbrew",
    "me",
    "myname",
    "myuser",
    "name",
    "nginx",
    "nobody",
    "node",
    "nodeuser",
    "nonroot",
    "opc",
    "pi",
    "placeholder",
    "postgres",
    "public",
    "pwuser",
    "root",
    "runner",
    "runneradmin",
    "sample",
    "seluser",
    "shared",
    "somebody",
    "someone",
    "someuser",
    "test",
    "tester",
    "testuser",
    "travis",
    "ubuntu",
    "user",
    "username",
    "vagrant",
    "vscode",
    "vsts",
    "whoever",
    "work",
    "wwwdata",
    "you",
];
/// Accounts of images. An image is a Linux, so they count under `/home/` only: `ruby` is a name too.
const ACCOUNTS: [&str; 44] = [
    "actionsrunner",
    "api",
    "astro",
    "backend",
    "chromium",
    "daemon",
    "deno",
    "directus",
    "django",
    "elasticsearch",
    "expo",
    "flutter",
    "frontend",
    "gitlabrunner",
    "grafana",
    "hasura",
    "jboss",
    "keycloak",
    "laravel",
    "mongodb",
    "mysql",
    "n8n",
    "nestjs",
    "nextjs",
    "nuxt",
    "php",
    "playwright",
    "pptruser",
    "prometheus",
    "puppeteer",
    "python",
    "rabbitmq",
    "rails",
    "redis",
    "remix",
    "ruby",
    "rust",
    "server",
    "service",
    "strapi",
    "tomcat",
    "web",
    "webapp",
    "worker",
];
/// Words behind the folder of the users in an address of an app.
const PAGES: [&str; 11] = [
    "billing", "create", "delete", "edit", "list", "login", "new", "profile", "search", "services",
    "settings",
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
/// An ID of this form starts with its version. A ULID or a TypeID, which a product can give its own
/// sessions, starts with the same digits, but its letters are all large or all small.
const SESSIONS: [&str; 2] = ["session_01", "cse_01"];
const SESSION_LENGTH: usize = 20;
/// What a ULID and a TypeID have behind the `01`.
const PRODUCT_LENGTH: usize = 24;
/// The tags around a text on a page. `<root>` and `<name>` stand for a folder, and are none.
const TEXT_TAGS: [&str; 31] = [
    "a",
    "b",
    "blockquote",
    "br",
    "caption",
    "code",
    "dd",
    "div",
    "dt",
    "em",
    "h1",
    "h2",
    "h3",
    "h4",
    "i",
    "kbd",
    "label",
    "li",
    "option",
    "p",
    "pre",
    "q",
    "samp",
    "small",
    "span",
    "string",
    "strong",
    "summary",
    "td",
    "th",
    "title",
];
/// The flags of a compiler with a folder directly behind.
const FLAGS: [&str; 5] = ["-I", "-L", "-F", "-B", "-isystem"];

/// The paths that count in a file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    All,
    /// The file names folders in a container, and those are under `/home/`.
    NoHome,
    None,
}

/// The rules that this line breaks.
pub(crate) fn found(line: &str, reads: Reads) -> impl Iterator<Item = &'static str> {
    let path = names_a_machine(line, reads).then_some(PATH);
    path.into_iter()
        .chain(names_a_session(line).then_some(SESSION))
}

/// The first line of a text, such as the message of a commit, that names the folder of a person.
pub(crate) fn line_with_a_home(text: &str) -> Option<usize> {
    let mut lines = text.lines();
    let at = lines.position(|line| names_a_machine(line, Reads::All));
    at.map(|at| at + 1)
}

fn names_a_machine(line: &str, reads: Reads) -> bool {
    if reads == Reads::None {
        return false;
    }
    let plain = line.replace("\\\\", "/").replace('\\', "/");
    if names_a_folder(&plain, reads, starts_a_path) {
        return true;
    }
    // JSON can write `/` as `\/`, and the pattern of an address does it too: only a text starts so.
    let is_text = |front: &str| front.ends_with(['"', '\'']) || front.ends_with("file://");
    line.contains("\\/") && names_a_folder(&line.replace("\\/", "/"), reads, is_text)
}

fn names_a_folder(line: &str, reads: Reads, starts: fn(&str) -> bool) -> bool {
    let after = |start: &'static str| {
        line.match_indices(start)
            .filter_map(|(at, _)| Some((line.get(..at)?, line.get(at + start.len()..)?)))
    };
    after("/Users/")
        .any(|(front, rest)| (starts(front) || is_drive(front)) && home(rest, &[]).is_some())
        || reads == Reads::All
            && after("/home/").any(|(front, rest)| {
                let folder = home(rest, &ACCOUNTS)
                    .and_then(|rest| rest.split_once('/').map(|(folder, _)| folder));
                starts(front) && folder.is_some_and(is_own_folder)
            })
        || after("/var/folders/").any(|(front, rest)| {
            let mut parts = rest.split('/').map(word);
            (starts(front) || front.ends_with("/private"))
                && parts.next().is_some_and(|part| part.len() == 2)
                && parts.next().is_some_and(|part| part.len() > SESSION_LENGTH)
        })
}

/// What follows the folder of a person, when the name stands for one.
fn home<'a>(rest: &'a str, accounts: &[&str]) -> Option<&'a str> {
    let name = rest.split('/').next().filter(|name| word(name) == *name)?;
    let known = plain(name);
    let is_someone = name.len() > 2
        && name.starts_with(|one: char| one.is_ascii_alphabetic())
        && !known.starts_with("your")
        && !known.bytes().all(|byte| byte == b'x')
        && !ANYONE.contains(&known.as_str())
        && !accounts.contains(&known.as_str())
        && !PAGES.contains(&known.as_str());
    rest.get(name.len()..)?
        .strip_prefix('/')
        .filter(|_| is_someone)
}

/// `my-name`, `MyName` and `myname2` are one name.
fn plain(name: &str) -> String {
    let letters = name.chars().filter(|one| !"-_.".contains(*one));
    let known = letters.collect::<String>().to_ascii_lowercase();
    known
        .trim_end_matches(|one: char| one.is_ascii_digit())
        .to_owned()
}

/// What stands behind the last dot in the name of a container file for one stage or one part of the project.
const STAGES: [&str; 18] = [
    "api",
    "base",
    "build",
    "ci",
    "debug",
    "dev",
    "development",
    "local",
    "prod",
    "production",
    "release",
    "runtime",
    "stage",
    "staging",
    "test",
    "testing",
    "web",
    "worker",
];

/// A container file or a CI file names the folders of the machine that it makes or gets.
pub(crate) fn makes_a_machine(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let is_yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    let is_text = name.ends_with(".md") || name.ends_with(".txt");
    let is_named = |start: &str| name == start || name.starts_with(&format!("{start}."));
    // `Dockerfile-dev` and `Dockerfile-web.prod`, and no `dockerfile-parser` with the ending of a program.
    let is_kind = |start: &str| {
        let rest = name.strip_prefix(start);
        rest.is_some_and(|rest| {
            let is_stage = |(_, end): (&str, &str)| STAGES.contains(&end);
            rest.starts_with(['-', '_']) && rest.rsplit_once('.').is_none_or(is_stage)
        })
    };
    let is_file = |start: &str| is_named(start) || is_kind(start);
    let is_container = is_file("dockerfile") || is_file("containerfile");
    let folders: Vec<&str> = parts.collect();
    is_container && !is_text
        || name.ends_with(".dockerfile")
        || name == "jenkinsfile"
        || is_yaml && (is_named("compose") || name.starts_with("docker-compose"))
        || is_yaml && name.starts_with(".gitlab-ci")
        || is_yaml && folders.starts_with(&["workflows", ".github"])
        || is_yaml
            && (name.starts_with("azure-pipelines") || name.starts_with("bitbucket-pipelines"))
        || is_yaml && is_named("action")
        || folders.contains(&".circleci")
        || folders.contains(&".devcontainer")
}

/// The start script of a container and a file of Kubernetes name the folders in it. The second can
/// lie anywhere, so its content says it, and one of the kind `Config` describes the machine of a
/// person. The settings of a development container name both.
pub(crate) fn is_of_a_container(path: &str, text: &[u8]) -> bool {
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    let values = |name: &'static str| {
        text.split(|byte| *byte == b'\n')
            .filter_map(move |line| line.strip_prefix(name.as_bytes()))
    };
    let is_config = |kind: &[u8]| {
        let word = kind.split(|byte| *byte == b'#').next().unwrap_or_default();
        let signs = word.iter().filter(|byte| !b" \t\r\"'".contains(byte));
        signs.eq(b"Config")
    };
    let is_yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    name == ".devcontainer.json"
        || name
            .strip_suffix(".sh")
            .unwrap_or(name)
            .ends_with("entrypoint")
        || is_yaml
            && values("apiVersion:").next().is_some()
            && values("kind:").next().is_some()
            && !values("kind:").any(is_config)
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
        || front.strip_suffix('>').is_some_and(ends_a_tag_or_writes)
        || FLAGS.iter().any(|flag| {
            front.strip_suffix(flag).is_some_and(|front| {
                !front.ends_with(|one: char| one.is_alphanumeric() || "}-_)".contains(one))
            })
        })
        || !front.ends_with(|one: char| one.is_alphanumeric() || "/._-~$})>*@%".contains(one))
}

/// `<code>/a`, `<br/>/a` and `make 2>/a`: the sign in front of the path is no part of it.
fn ends_a_tag_or_writes(front: &str) -> bool {
    let command = front.trim_end_matches(['>', '&']);
    let command = command.trim_end_matches(|one: char| one.is_ascii_digit());
    let is_written = command.is_empty() || command.ends_with(char::is_whitespace);
    // Behind a closing tag stands what follows the text, such as the rest of an address.
    let tag = front.rsplit_once('<').map_or("", |(_, tag)| tag);
    let name = tag.split([' ', '/']).next().unwrap_or_default();
    is_written || TEXT_TAGS.contains(&name.to_ascii_lowercase().as_str())
}

fn is_drive(front: &str) -> bool {
    front
        .strip_suffix(':')
        .and_then(|front| front.strip_suffix(|one: char| one.is_ascii_alphabetic()))
        .is_some_and(|front| !front.ends_with(|one: char| one.is_alphanumeric()))
}

pub(crate) fn names_a_session(line: &str) -> bool {
    SESSIONS.iter().any(|start| {
        line.match_indices(start).any(|(at, _)| {
            let front = line.get(..at).unwrap_or_default();
            let rest = line.get(at + start.len()..).unwrap_or_default();
            let length = rest
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric())
                .count();
            let id = rest.get(..length).unwrap_or_default();
            let has = |is: fn(&u8) -> bool| id.as_bytes().iter().any(is);
            let is_of_a_product = length == PRODUCT_LENGTH
                && !(has(u8::is_ascii_lowercase) && has(u8::is_ascii_uppercase));
            length >= SESSION_LENGTH
                && !is_of_a_product
                && !front.ends_with(|one: char| one.is_alphanumeric())
        })
    })
}
