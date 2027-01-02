//! A project with stand-in `docker`, `supabase`, `mise` and `appwrite` programs, and a stand-in server.
use super::command;
use super::scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

pub type Tested = Result<(), Box<dyn Error>>;

pub const PROGRAM: [&str; 4] = ["--", "sh", "-c", "echo program >>\"$STATE/log\"; exit 7"];

const DOCKER: &str = r#"#!/bin/sh
echo "docker $* [${COMPOSE_PROJECT_NAME-}]" >>"$STATE/log"
case "$*" in
  "ps "*) cat "$STATE/containers" 2>/dev/null ;;
  compose*" ps -q") if [ -f "$STATE/ps-fails" ]; then cat "$STATE/ps-fails" >&2; exit 1; fi; if [ -f "$STATE/up" ]; then echo abc; fi ;;
  compose*" up -d") if [ -f "$STATE/up-fails" ]; then cat "$STATE/up-fails" >&2; exit 1; fi; touch "$STATE/up" ;;
  compose*" config --format json") if [ -f "$STATE/config-fails" ]; then cat "$STATE/config-fails" >&2; exit 1; fi; cat "$STATE/config.json" ;;
  compose*" down") if [ -f "$STATE/down-fails" ]; then cat "$STATE/down-fails" >&2; exit 1; fi; rm -f "$STATE/up" ;;
  *) echo "unknown: $*" >&2; exit 9 ;;
esac
exit 0
"#;
const SUPABASE: &str = r#"#!/bin/sh
echo "supabase $*" >>"$STATE/log"
case "$1" in
  status)
    if [ ! -f "$STATE/running" ]; then echo "No such container: supabase_db_demo" >&2; exit 1; fi
    printf 'API_URL="http://127.0.0.1:54321"\nSECRET_KEY="sb_secret_PLANTED"\n' ;;
  start)
    if [ -f "$STATE/start-hangs" ]; then echo starting >>"$STATE/log"; exec sleep 60; fi
    if [ -f "$STATE/start-fails" ]; then cat "$STATE/start-fails" >&2; exit 1; fi
    pwd >"$STATE/containers"; touch "$STATE/running"; echo "Secret key: sb_secret_PLANTED"
    if [ -f "$STATE/old-cli" ]; then printf '\tc1\trunning\tsupabase_db_demo\n\tc2\trunning\tsupabase_kong_demo\n' >"$STATE/containers"; fi ;;
  stop) rm -f "$STATE/running" "$STATE/containers" ;;
esac
"#;
const MISE: &str = r#"#!/bin/sh
echo "mise $*" >>"$STATE/log"
echo "mise-data ${MISE_DATA_DIR-}" >>"$STATE/log"
while [ "$1" != "--" ]; do shift; done
shift
exec "$@"
"#;
const APPWRITE: &str = r#"#!/bin/sh
echo "appwrite $* HOME=$HOME" >>"$STATE/log"
if [ "$1" = push ] && [ -f "$STATE/push-fails" ]; then cat "$STATE/push-fails" >&2; exit 1; fi
exit 0
"#;

pub const COMPOSE: &str = r#"services:
  traefik:
    image: traefik:3
    ports:
      - ${_APP_HTTP_PORT:-80}:80
  appwrite:
    image: appwrite/appwrite:2.8.2
    labels:
      - traefik.docker.network=${COMPOSE_PROJECT_NAME}_appwrite
    networks: [appwrite]
networks:
  appwrite: {}
"#;

pub const SUPABASE_FILES: [(&str, &str); 3] = [
    (".gitignore", "node_modules\n"),
    (
        "package.json",
        "{\"private\":true,\"devDependencies\":{\"supabase\":\"3.8.0\"}}\n",
    ),
    ("supabase/config.toml", "project_id = \"demo\"\n"),
];

pub const APPWRITE_FILES: [(&str, &str); 4] = [
    (".gitignore", "node_modules\n"),
    (
        "package.json",
        "{\"private\":true,\"devDependencies\":{\"appwrite-cli\":\"10.0.0\"}}\n",
    ),
    (
        "appwrite.config.json",
        "{\"projectId\":\"demo\",\"projectName\":\"Demo\"}\n",
    ),
    ("appwrite/docker-compose.yml", COMPOSE),
];

pub struct Told {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

impl Told {
    pub fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }

    #[track_caller]
    pub fn says(&self, code: i32, texts: &[&str]) {
        assert_eq!(self.code, Some(code), "{}", self.all());
        for text in texts {
            assert!(self.all().contains(text), "no {text:?} in:\n{}", self.all());
        }
    }
}

pub struct Project {
    pub root: PathBuf,
    pub state: PathBuf,
    bin: PathBuf,
}

pub fn program(path: &Path, text: &str) -> Tested {
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    fs::write(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

impl Project {
    pub fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let project = Project {
            root: top.join("repo"),
            state: top.join("state"),
            bin: top.join("bin"),
        };
        fs::create_dir_all(&project.root)?;
        fs::create_dir_all(&project.state)?;
        program(&project.bin.join("docker"), DOCKER)?;
        program(&project.bin.join("mise"), MISE)?;
        program(&project.bin.join("supabase"), SUPABASE)?;
        program(&project.bin.join("appwrite"), APPWRITE)?;
        project.git(&["init", "-q"])?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.commit()?;
        project.installed("supabase", "supabase", "3.8.0", SUPABASE)?;
        project.installed("appwrite-cli", "appwrite", "10.0.0", APPWRITE)?;
        Ok(project)
    }

    pub fn installed(&self, package: &str, name: &str, version: &str, text: &str) -> Tested {
        self.write(
            &format!("node_modules/{package}/package.json"),
            &format!("{{\"version\":\"{version}\"}}\n"),
        )?;
        program(&self.root.join("node_modules/.bin").join(name), text)
    }

    fn git(&self, args: &[&str]) -> Tested {
        let out = hard_eng::work::tool_command(Path::new("git"), &self.root)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
        }
        Ok(())
    }

    pub fn commit(&self) -> Tested {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", "base"])
    }

    pub fn write(&self, path: &str, text: &str) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, text)?;
        Ok(())
    }

    pub fn mark(&self, name: &str, text: &str) -> Tested {
        fs::write(self.state.join(name), text)?;
        Ok(())
    }

    pub fn has(&self, name: &str) -> bool {
        self.state.join(name).exists()
    }

    /// The calls of the stand-ins so far. A stand-in can still run and write.
    pub fn calls(&self) -> String {
        fs::read_to_string(self.state.join("log")).unwrap_or_default()
    }

    /// The calls of the stand-ins in order, then forgotten. Only when none runs: a line that comes in between is lost.
    pub fn log(&self) -> String {
        let text = self.calls();
        let _ = fs::remove_file(self.state.join("log"));
        text
    }

    pub fn command(&self, words: &[&str]) -> Result<Command, Box<dyn Error>> {
        let path = std::env::var("PATH")?;
        let mut command = command::program()?;
        command
            .arg("stack")
            .args(words)
            .current_dir(&self.root)
            .env("PATH", format!("{}:{path}", utf8(&self.bin)?))
            .env("STATE", &self.state)
            .env_remove("HARD_ENG_APPWRITE_KEY")
            .stdin(Stdio::null());
        Ok(command)
    }

    pub fn stack(&self, words: &[&str]) -> Result<Told, Box<dyn Error>> {
        told(self.command(words)?)
    }

    /// The stand-in server, named in the answer of `docker compose config`.
    pub fn server(&self) -> Result<Server, Box<dyn Error>> {
        let server = Server::start()?;
        self.mark(
            "config.json",
            &format!(
                "{{\"services\":{{\"traefik\":{{\"image\":\"traefik:3\",\"ports\":[{{\"target\":80,\"published\":\"{}\"}}]}},\"appwrite\":{{\"image\":\"appwrite/appwrite:2.8.2\"}}}}}}",
                server.port
            ),
        )?;
        Ok(server)
    }
}

pub fn utf8(path: &Path) -> Result<&str, Box<dyn Error>> {
    Ok(path.to_str().ok_or("a test path is not UTF-8")?)
}

pub fn told(mut command: Command) -> Result<Told, Box<dyn Error>> {
    let out = command.output()?;
    Ok(Told {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    })
}

#[derive(Default)]
struct Seen {
    requests: Vec<String>,
    answers: Vec<(String, u16, String)>,
}

pub struct Server {
    pub port: u16,
    seen: Arc<Mutex<Seen>>,
}

impl Server {
    fn start() -> Result<Server, Box<dyn Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = answer(stream, &shared);
            }
        });
        Ok(Server { port, seen })
    }

    /// Answers a request of `METHOD /path`, or of it with one query, with this status and body.
    pub fn answers(&self, start: &str, status: u16, body: &str) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.answers
            .insert(0, (format!("{start} "), status, body.to_owned()));
    }

    /// Each request as `METHOD /path cookie={cookie} body`, then forgotten.
    pub fn requests(&self) -> Vec<String> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut seen.requests)
    }
}

fn answer(mut stream: TcpStream, seen: &Mutex<Seen>) -> Tested {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let (mut length, mut cookie) = (0, String::new());
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let Some((name, value)) = line.trim().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.trim().parse()?,
            "cookie" => cookie = value.trim().to_owned(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let mut words = first.split(' ');
    let call = format!(
        "{} {}",
        words.next().unwrap_or_default(),
        words.next().unwrap_or_default()
    );
    let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.requests.push(format!(
        "{call} cookie={cookie} {}",
        str::from_utf8(&body).unwrap_or("a body that is not UTF-8")
    ));
    let asked = format!("{call} ");
    let plain = format!("{} ", call.split('?').next().unwrap_or_default());
    let held = seen
        .answers
        .iter()
        .find(|(start, ..)| asked.starts_with(start) || plain.starts_with(start))
        .map(|(_, status, body)| (*status, body.clone()));
    let (status, text) = held.unwrap_or_else(|| usual(&call));
    let set = if call.ends_with("/sessions/email") && status == 201 {
        "Set-Cookie: a_session_console=PLANTEDCOOKIE; path=/; httponly\r\n"
    } else {
        ""
    };
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{set}Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )?;
    Ok(())
}

fn usual(call: &str) -> (u16, String) {
    match call {
        "GET /v1/health/version" => (200, "{\"version\":\"2.8.2\"}".into()),
        _ if call.ends_with("/keys") => (201, "{\"secret\":\"PLANTEDKEY\"}".into()),
        _ => (201, "{}".into()),
    }
}
