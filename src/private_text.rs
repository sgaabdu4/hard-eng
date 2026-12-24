//! Text that names one machine or one session of an agent. It is no secret, but it tells a reader
//! whose machine it was, and it leads nowhere for everyone else.

const PATH: &str =
    "hard-eng.private-path, a folder of one machine: write the path from the project root";
const SESSION: &str = "hard-eng.session-id, the ID of an agent session: leave it out";

/// Names that stand for anyone, and the accounts of images and build machines, in the form of `plain`.
const ANYONE: [&str; 141] = [
    "abc",
    "actionsrunner",
    "admin",
    "administrator",
    "airflow",
    "alice",
    "anonymous",
    "anybody",
    "anyone",
    "api",
    "app",
    "appuser",
    "astro",
    "azureuser",
    "backend",
    "bar",
    "bob",
    "builder",
    "buildkite",
    "bun",
    "carol",
    "chromium",
    "circleci",
    "claude",
    "codebuild",
    "coder",
    "codespace",
    "containeradministrator",
    "containeruser",
    "daemon",
    "default",
    "demo",
    "deno",
    "deploy",
    "dev",
    "developer",
    "directus",
    "distiller",
    "django",
    "doe",
    "dummy",
    "ec2user",
    "elasticsearch",
    "elixir",
    "example",
    "exampleuser",
    "expo",
    "fake",
    "firstlast",
    "firstname",
    "firstnamelastname",
    "flutter",
    "foo",
    "foobar",
    "frontend",
    "git",
    "gitlabrunner",
    "gitpod",
    "gradle",
    "grafana",
    "guest",
    "hasura",
    "homeuser",
    "jane",
    "janedoe",
    "janesmith",
    "jboss",
    "jdoe",
    "jenkins",
    "john",
    "johndoe",
    "johnsmith",
    "jovyan",
    "jsmith",
    "keycloak",
    "laravel",
    "lastname",
    "linuxbrew",
    "me",
    "mongodb",
    "myname",
    "mysql",
    "myuser",
    "n8n",
    "name",
    "nestjs",
    "nextjs",
    "nginx",
    "nobody",
    "node",
    "nodeuser",
    "nonroot",
    "nuxt",
    "opc",
    "php",
    "pi",
    "placeholder",
    "playwright",
    "postgres",
    "pptruser",
    "prometheus",
    "public",
    "puppeteer",
    "pwuser",
    "python",
    "rabbitmq",
    "rails",
    "redis",
    "remix",
    "root",
    "ruby",
    "runner",
    "runneradmin",
    "rust",
    "sample",
    "seluser",
    "server",
    "service",
    "shared",
    "somebody",
    "someone",
    "someuser",
    "strapi",
    "test",
    "tester",
    "testuser",
    "tomcat",
    "travis",
    "ubuntu",
    "user",
    "username",
    "vagrant",
    "vscode",
    "vsts",
    "web",
    "webapp",
    "whoever",
    "work",
    "worker",
    "wwwdata",
    "you",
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
const TEXT_TAGS: [&str; 24] = [
    "a", "b", "br", "code", "dd", "div", "dt", "em", "h1", "h2", "h3", "h4", "i", "kbd", "li", "p",
    "pre", "q", "samp", "small", "span", "strong", "td", "th",
];
/// The flags of a compiler with a folder directly behind.
const FLAGS: [&str; 5] = ["-I", "-L", "-F", "-B", "-isystem"];

/// The rules that this line breaks.
pub(crate) fn found(line: &str, reads_paths: bool) -> impl Iterator<Item = &'static str> {
    let path = (reads_paths && names_a_machine(line)).then_some(PATH);
    path.into_iter()
        .chain(names_a_session(line).then_some(SESSION))
}

fn names_a_machine(line: &str) -> bool {
    let plain = line.replace("\\/", "/").replace("\\\\", "/");
    let plain = plain.replace('\\', "/");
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
    let known = plain(name);
    let is_someone = name.len() > 2
        && name.starts_with(|one: char| one.is_ascii_alphabetic())
        && !known.starts_with("your")
        && !known.bytes().all(|byte| byte == b'x')
        && !ANYONE.contains(&known.as_str())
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

/// A container file or a CI file names the folders of the machine that it makes or gets.
pub(crate) fn makes_a_machine(path: &str) -> bool {
    let path = path.to_lowercase();
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or_default();
    let is_yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    let is_text = name.ends_with(".md") || name.ends_with(".txt");
    let is_named = |start: &str| name == start || name.starts_with(&format!("{start}."));
    let is_kind = |start: &str| {
        name.strip_prefix(start)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-', '_']))
    };
    let is_container = is_kind("dockerfile") || is_kind("containerfile");
    let is_start = name.rsplit_once('.').map_or(
        name,
        |(stem, ending)| {
            if ending == "sh" { stem } else { "" }
        },
    );
    let folders: Vec<&str> = parts.collect();
    is_container && !is_text
        || name.ends_with(".dockerfile")
        || name == "jenkinsfile"
        || is_yaml && (is_named("compose") || name.starts_with("docker-compose"))
        || is_yaml && name.starts_with(".gitlab-ci")
        || is_yaml && folders.starts_with(&["workflows", ".github"])
        || is_yaml && (is_kind("azure-pipelines") || name.starts_with("bitbucket-pipelines"))
        || is_yaml && is_named("action")
        || is_start.ends_with("entrypoint")
        || name == ".devcontainer.json"
        || folders.contains(&".circleci")
        || folders.contains(&".devcontainer")
}

/// A file of Kubernetes names the folders in its containers. It can lie anywhere, so its content says it.
pub(crate) fn is_kubernetes(path: &str, text: &[u8]) -> bool {
    let has = |start: &str| {
        text.split(|byte| *byte == b'\n')
            .any(|line| line.starts_with(start.as_bytes()))
    };
    (path.ends_with(".yml") || path.ends_with(".yaml")) && has("apiVersion:") && has("kind:")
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
    let tag = front.rsplit_once('<').map_or("", |(_, tag)| tag);
    let tag = tag.trim_start_matches('/');
    let name = tag.split(|one: char| !one.is_ascii_alphanumeric()).next();
    let behind = name
        .and_then(|name| tag.get(name.len()..))
        .unwrap_or_default();
    let is_tag = behind.is_empty() || behind.starts_with([' ', '/']);
    is_written || is_tag && name.is_some_and(|name| TEXT_TAGS.contains(&name))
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
