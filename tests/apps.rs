mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

type Tested = Result<(), Box<dyn Error>>;

const LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "t",
    },
    "packages/web": {
      "name": "web",
      "version": "1.0.0",
    },
  },
  "packages": {
    "web": ["web@workspace:packages/web"],
  }
}
"#;
const SERVER: &str = r#"
const read = async (path: string) => (await Bun.file(path).exists()) ? (await Bun.file(path).text()).trim() : "none";
const page = JSON.stringify({
  text: "BASE",
  shade: process.env.SHADE ?? "none",
  other: process.env.OTHER ?? "none",
  home: process.env.HOME,
  shared: process.env.PATH?.includes("bun-node"),
  place: process.env.CLOUDFLARE_CF_FETCH_ENABLED ?? "asked",
  banner: process.env.WRANGLER_HIDE_BANNER ?? "shown",
  data: await read("local/data.txt"),
  built: await read("built.txt"),
  text_file: await read("text.txt"),
  left: await read("node_modules/left/i.js"),
});
if (process.env.SHADE === "goes-on" || process.env.SHADE === "mute") process.on("SIGTERM", () => {});
if (process.env.SHADE?.startsWith("crash")) {
  process.stderr.write(new Uint8Array([255, 10]));
  console.error("bad\u001b[31m shade " + process.env.SHADE);
  process.exit(3);
}
const port = process.env.SHADE === "deaf" ? 0 : Number(process.argv[2]);
Bun.serve({
  hostname: "127.0.0.1",
  port,
  idleTimeout: 0,
  fetch(request) {
    if (process.env.SHADE === "mute") return new Promise(() => {});
    if (new URL(request.url).pathname === "/end") process.exit(4);
    return new Response(page, { status: process.env.SHADE === "broken" ? 503 : 404, headers: { folder: import.meta.dir } });
  },
});
"#;
const JUDGE: &str = r#"
const [mode, base, head, ...digests] = process.argv.slice(2);
if (mode === "goes-on") process.on("SIGTERM", () => {});
if (mode === "cleans-up") {
  process.on("SIGTERM", async () => {
    await Bun.sleep(2_000);
    await Bun.write(process.env.MARK, "cleaned");
    process.exit(0);
  });
}
if (mode.startsWith("end")) {
  await fetch((mode === "end" ? head : base) + "/end").catch(() => {});
  process.exit(0);
}
for (const url of [base, head]) console.log(await (await fetch(url)).text());
console.log(["at", base, head].join(" "));
console.log(["digests", ...digests].join(" "));
if (mode === "goes-on" || mode === "cleans-up") console.log("at-judge " + process.pid);
if (["wait", "goes-on", "cleans-up"].includes(mode)) await Bun.sleep(60_000);
process.exit(mode === "seven" ? 7 : 0);
"#;

struct Project {
    root: PathBuf,
    top: PathBuf,
    base: String,
}

struct Told {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Told {
    fn says(&self, code: i32, texts: &[&str]) {
        assert_eq!(self.code, Some(code), "{}\n{}", self.out, self.err);
        for text in texts {
            assert!(self.err.contains(text), "no {text:?} in:\n{}", self.err);
        }
    }

    fn page(&self, at: usize) -> Result<serde_json::Value, Box<dyn Error>> {
        assert_eq!(self.code, Some(0), "{}\n{}", self.out, self.err);
        Ok(serde_json::from_str(
            self.out.lines().nth(at).ok_or("no page")?,
        )?)
    }

    fn after<'a>(&'a self, word: &str) -> Vec<&'a str> {
        self.out
            .lines()
            .filter_map(|line| line.strip_prefix(word))
            .flat_map(str::split_whitespace)
            .collect()
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn bun() -> Result<PathBuf, Box<dyn Error>> {
    let version = fs::read_dir(command::bun_dir()?)?
        .filter_map(Result::ok)
        .find(|entry| entry.path().is_dir())
        .ok_or("the pinned Bun is not installed")?;
    Ok(version.path().join("bun"))
}

/// What the server at this address says, or nothing when there is none.
fn answer(host: &str) -> String {
    let mut said = Vec::new();
    if let Ok(mut stream) = TcpStream::connect(host) {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
        let _ = stream.write_all(b"GET / HTTP/1.0\r\n\r\n");
        let _ = stream.read_to_end(&mut said);
    }
    said.escape_ascii().to_string()
}

impl Project {
    fn new(name: &str) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let mut project = Project {
            root: top.join("repo"),
            top,
            base: String::new(),
        };
        fs::create_dir_all(project.root.join("local"))?;
        fs::create_dir_all(project.root.join("packages/web"))?;
        fs::write(project.top.join("judge.ts"), JUDGE)?;
        fs::write(project.root.join("local/data.txt"), "one")?;
        git(&project.root, &["init", "-q", "-b", "main"])?;
        project.base = project.commit(&[
            (".gitignore", "node_modules\nlocal\nbuilt.txt\n"),
            ("package.json", "{\"name\":\"t\",\"private\":true,\"workspaces\":[\"packages/*\"],\"scripts\":{\"start\":\"bun server.ts\",\"build\":\"bun build.ts\",\"behind\":\"bun server.ts $PORT & sleep 30\"}}\n"),
            ("bun.lock", LOCK),
            ("packages/web/package.json", "{\"name\":\"web\",\"version\":\"1.0.0\",\"scripts\":{\"start\":\"bun page.ts\"}}\n"),
            ("packages/web/page.ts", "Bun.serve({ hostname: \"127.0.0.1\", port: Number(process.env.PORT), fetch: () => new Response(\"{\\\"text\\\":\\\"WEB\\\"}\", { headers: { folder: import.meta.dir } }) });\n"),
            ("server.ts", SERVER),
            ("text.txt", "a\nb\n"),
            ("build.ts", "await Bun.write(\"built.txt\", \"built \" + process.env.SHADE);\nif (process.env.SHADE === \"stop\") { console.log(\"no build\"); process.exit(1); }\n"),
        ])?;
        project.commit(&[("server.ts", &SERVER.replace("BASE", "HEAD"))])?;
        Ok(project)
    }

    fn commit(&self, files: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
        for (path, text) in files {
            fs::write(self.root.join(path), text)?;
        }
        git(&self.root, &["add", "-A"])?;
        git(
            &self.root,
            &["commit", "-q", "--allow-empty", "-m", "change"],
        )?;
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn command(&self, words: &[&str], shade: &str) -> Result<Command, Box<dyn Error>> {
        let mut command = command::program()?;
        command
            .args(["apps", "--base", &self.base])
            .args(words)
            .current_dir(&self.root)
            .env("TMPDIR", self.temp()?)
            .env("SHADE", shade)
            .env("OTHER", "from outside");
        Ok(command)
    }

    fn temp(&self) -> Result<PathBuf, Box<dyn Error>> {
        let temp = self.top.join("temp");
        fs::create_dir_all(&temp)?;
        Ok(temp)
    }

    fn judged(&self, words: &[&str], mode: &str, shade: &str) -> Result<Command, Box<dyn Error>> {
        let start: &[&str] = if words.contains(&"--start") {
            &[]
        } else {
            &["--start", "start {port}"]
        };
        let mut command = self.command(&[start, words].concat(), shade)?;
        command
            .arg("--")
            .arg(bun()?)
            .arg(self.top.join("judge.ts"))
            .args([mode, "{base-url}", "{head-url}"]);
        if words.contains(&"--closed") {
            command.args(["{base-digest}", "{head-digest}"]);
        }
        Ok(command)
    }

    fn run(&self, words: &[&str], mode: &str, shade: &str) -> Result<Told, Box<dyn Error>> {
        let told = told(&mut self.judged(words, mode, shade)?)?;
        self.nothing_is_left(&told)?;
        Ok(told)
    }

    fn copies(&self) -> Result<bool, Box<dyn Error>> {
        for entry in fs::read_dir(self.temp()?)? {
            if entry?.path().join("tree/local/9").exists() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn nothing_is_left(&self, told: &Told) -> Tested {
        let trees = git(&self.root, &["worktree", "list"])?;
        assert_eq!(trees.lines().count(), 1, "{trees}");
        let left: Vec<_> = fs::read_dir(self.temp()?)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<_, _>>()?;
        let ours = |name: &std::ffi::OsString| name.as_encoded_bytes().starts_with(b"hard-eng-");
        assert!(!left.iter().any(ours), "{left:?}");
        // Another test may hold the port by now, so only an answer from this project's folder counts.
        let name = self.top.file_name().and_then(|name| name.to_str());
        let own = format!("/{}/", name.ok_or("no name")?);
        for address in told.after("at ") {
            let host = address.strip_prefix("http://").ok_or("no address")?;
            let answer = answer(host);
            assert!(!answer.contains(&own), "{host} still answers from {answer}");
        }
        Ok(())
    }

    fn digests(&self, words: &[&str], shade: &str) -> Result<[String; 2], Box<dyn Error>> {
        let told = self.run(&[&["--closed"], words].concat(), "zero", shade)?;
        told.says(0, &[]);
        match told.after("digests ").as_slice() {
            [base, head] if base.len() == 64 && head.len() == 64 => {
                Ok([(*base).to_owned(), (*head).to_owned()])
            }
            other => Err(format!("no two digests: {other:?}").into()),
        }
    }
}

fn told(command: &mut Command) -> Result<Told, Box<dyn Error>> {
    let out = command.output()?;
    Ok(Told {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    })
}

/// Starts a process with a group of its own, tells its number, and never ends.
const ENDLESS: &str = r#"
import { spawn } from "node:child_process";
const own = spawn("sleep", ["60"], { detached: true, stdio: "ignore" });
await Bun.write(process.env.MARK, String(own.pid));
if (process.env.SHADE === "loop") for (;;) {}
await Bun.sleep(60_000);
"#;

fn is_running(pid: &str) -> Result<bool, Box<dyn Error>> {
    let state = Command::new("ps")
        .args(["-o", "state=", "-p", pid])
        .output()?;
    let state = String::from_utf8(state.stdout)?;
    Ok(!state.trim().is_empty() && !state.trim().starts_with('Z'))
}

/// Runs apps with `endless.ts` as the words of `flag`, and tells that nothing of it runs on.
fn endless(name: &str, words: &[&str], shade: &str, limits: &str) -> Result<Told, Box<dyn Error>> {
    let mut project = Project::new(name)?;
    project.base = project.commit(&[("endless.ts", ENDLESS)])?;
    let mark = project.top.join("mark");
    let named = ["--setting", "SHADE", "--setting", "MARK"];
    let mut judged = project.judged(&[words, &named].concat(), "zero", shade)?;
    judged.env("MARK", &mark);
    judged.env("HARD_ENG_TEST_LIMITS", limits);
    let told = told(&mut judged)?;
    project.nothing_is_left(&told)?;
    let pid = fs::read_to_string(mark).map_err(|_| told.err.clone())?;
    assert!(!is_running(&pid)?, "{pid} runs on\n{}", told.err);
    assert!(!told.out.contains("at "), "it was judged: {}", told.out);
    Ok(told)
}

#[test]
fn a_build_that_never_ends_is_stopped_by_a_named_limit_with_all_it_started() -> Tested {
    for (shade, limits, said) in [
        ("sleep", "60,3,60", "a tool that hangs"),
        ("loop", "4,60,60", "4 s of processor time"),
    ] {
        let name = format!("apps-endless-build-{shade}");
        let told = endless(&name, &["--build", "endless.ts"], shade, limits)?;
        told.says(
            1,
            &[
                "the build of the base app was stopped by the limit",
                said,
                "Next step: look for",
                "nothing is judged",
            ],
        );
    }
    Ok(())
}

#[test]
fn an_app_that_never_gets_ready_is_stopped_with_all_it_started() -> Tested {
    let words = ["--start", "endless.ts {port}", "--wait", "2"];
    let told = endless("apps-endless-start", &words, "sleep", "60,60,60")?;
    told.says(
        1,
        &[
            "the base app was not ready",
            "in 2 seconds",
            "Next step:",
            "nothing is judged",
        ],
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn the_memory_of_a_build_is_counted_in_its_booking() -> Tested {
    let project = Project::new("apps-build-memory")?;
    project.commit(&[(
        "build.ts",
        "const held = new Uint8Array(700 * 1024 * 1024).fill(1);\nawait Bun.sleep(300);\nconsole.log(held.length);\n",
    )])?;
    let mut judged = project.judged(&["--build", "build"], "zero", "red")?;
    let told = told(judged.env("HARD_ENG_STATS", "1"))?;
    assert!(
        told.err.contains("memory booking: overrun, js-test"),
        "{}",
        told.err
    );
    Ok(())
}

#[test]
fn each_app_serves_its_own_commit_and_sees_only_what_was_named() -> Tested {
    let project = Project::new("apps-both")?;
    let bare = project.run(&[], "zero", "red")?;
    for (at, text) in ["BASE", "HEAD"].into_iter().enumerate() {
        let page = bare.page(at)?;
        assert_eq!(page["text"], text);
        for name in ["shade", "other", "data", "built"] {
            assert_eq!(page[name], "none", "{name}");
        }
        assert_ne!(page["home"].as_str(), std::env::var("HOME").ok().as_deref());
        // Without this word a local Cloudflare worker asks workers.cloudflare.com at its start where this machine stands.
        assert_eq!(page["place"], "false");
        // Without this word `wrangler dev` asks the npm registry at each start for a newer version of itself.
        assert_eq!(page["banner"], "true");
        // One folder for all runs of Bun: another run that ends takes the program away from an app that goes on.
        assert_eq!(page["shared"], false);
    }
    let words = ["--setting", "SHADE", "--data", "local", "--build", "build"];
    let named = project.run(&words, "zero", "red")?;
    for at in [0, 1] {
        let page = named.page(at)?;
        assert_eq!(page["shade"], "red");
        assert_eq!(page["other"], "none");
        assert_eq!(page["data"], "one");
        assert_eq!(page["built"], "built red");
    }
    // A package with the name of the program does not take its place.
    let own = "import { chmodSync } from \"node:fs\";\nawait Bun.write(\"node_modules/.bin/bun\", \"#!/bin/sh\\nexit 9\\n\");\nchmodSync(\"node_modules/.bin/bun\", 0o755);\n";
    project.commit(&[("build.ts", own)])?;
    let beside = project.run(&["--build", "build"], "zero", "red")?;
    assert_eq!(beside.page(1)?["text"], "HEAD");
    let inner = project.run(&["--app", "packages/web"], "zero", "red")?;
    assert_eq!(inner.page(1)?["text"], "WEB");
    project.run(&[], "seven", "red")?.says(7, &[]);
    Ok(())
}

#[test]
fn the_base_app_of_a_branch_that_is_behind_does_not_show_what_only_the_base_changed() -> Tested {
    let mut project = Project::new("apps-behind")?;
    git(
        &project.root,
        &["switch", "-q", "-c", "other", &project.base],
    )?;
    project.base = project.commit(&[("server.ts", &SERVER.replace("BASE", "LATER"))])?;
    git(&project.root, &["switch", "-q", "main"])?;
    let told = project.run(&[], "zero", "red")?;
    assert_eq!(told.page(0)?["text"], "BASE");
    assert_eq!(told.page(1)?["text"], "HEAD");
    Ok(())
}

#[test]
fn a_digest_follows_the_commit_the_words_the_settings_and_the_data() -> Tested {
    let project = Project::new("apps-digest")?;
    let file = project.root.join("local/data.txt");
    // The mode of a new file depends on the umask of the account.
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
    let words = ["--setting", "SHADE", "--data", "local"];
    let first = project.digests(&words, "red")?;
    assert_ne!(first[0], first[1], "two commits have one digest");
    assert_eq!(first, project.digests(&words, "red")?);
    let mut seen = vec![first.clone()];
    let mut differs = |name: &str, now: [String; 2]| {
        for old in &seen {
            assert!(old[0] != now[0] && old[1] != now[1], "{name}: {now:?}");
        }
        seen.push(now);
    };
    differs("setting value", project.digests(&words, "blue")?);
    differs("no setting", project.digests(&["--data", "local"], "red")?);
    differs("no data", project.digests(&["--setting", "SHADE"], "red")?);
    let build = [&words[..], &["--build", "build"]].concat();
    differs("build", project.digests(&build, "red")?);
    let start = [&words[..], &["--start", "server.ts {port}"]].concat();
    differs("start", project.digests(&start, "red")?);
    let in_folder = |folder| [&words[..], &["--start", "start {port}", "--app", folder]].concat();
    differs("app", project.digests(&in_folder("packages/web"), "red")?);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    differs("mode of a data file", project.digests(&words, "red")?);
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
    git(&project.root, &["config", "core.autocrlf", "true"])?;
    differs("line ends that Git writes", project.digests(&words, "red")?);
    git(&project.root, &["config", "core.autocrlf", "false"])?;
    fs::write(project.root.join("local/data.txt"), "two")?;
    differs("data", project.digests(&words, "red")?);
    fs::write(project.root.join("local/data.txt"), "one")?;
    fs::write(project.root.join("local/more.txt"), "")?;
    differs("one more data file", project.digests(&words, "red")?);
    fs::remove_file(project.root.join("local/more.txt"))?;
    project.commit(&[("other.txt", "new")])?;
    let next = project.digests(&words, "red")?;
    assert_eq!(next[0], first[0], "the base did not change");
    assert_ne!(next[1], first[1], "the head changed");
    Ok(())
}

#[test]
fn an_app_that_does_not_serve_stops_the_run_and_is_told() -> Tested {
    let project = Project::new("apps-faults")?;
    let shaded = ["--setting", "SHADE", "--wait", "1"];
    let crash = project.run(&shaded, "zero", "crash é\"'")?;
    crash.says(
        1,
        &[
            "the base app ended by itself (exit status: 3)",
            "| bad\\x1b[31m shade [SHADE]\n",
            "nothing is judged",
        ],
    );
    assert!(!crash.err.contains("shade crash"), "{}", crash.err);
    project
        .run(&shaded, "zero", "deaf")?
        .says(1, &["the base app was not ready", "in 1 seconds", "{port}"]);
    project
        .run(&shaded, "zero", "broken")?
        .says(1, &["last: the status 503"]);
    project.run(&[], "end", "red")?.says(1, &["the head app "]);
    let behind = ["--start", "behind"];
    for (mode, text) in [
        ("end", "the head app no longer answers"),
        ("end-base", "the base app no longer answers"),
    ] {
        project.run(&behind, mode, "red")?.says(1, &[text]);
    }
    let both = [&shaded[..], &["--setting", "OTHER"]].concat();
    told(
        project
            .judged(&both, "zero", "crash longer")?
            .env("OTHER", "crash"),
    )?
    .says(1, &["shade [SHADE]\n"]);
    project
        .run(&["--setting", "SHADE", "--build", "build"], "zero", "stop")?
        .says(1, &["the build of the base app failed", "| no build"]);
    Ok(())
}

/// The processes that work below a folder.
fn working_in(folder: &Path) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let at = entry?.path();
        if fs::read_link(at.join("cwd")).is_ok_and(|cwd| cwd.starts_with(folder)) {
            let line = fs::read(at.join("cmdline")).unwrap_or_default();
            if let Some(id) = at.file_name().and_then(std::ffi::OsStr::to_str)
                && !line.is_empty()
            {
                found.push((id.to_owned(), line.escape_ascii().to_string()));
            }
        }
    }
    Ok(found)
}

/// Runs `apps` with its own limits, and ends what is left when it does not end.
fn limited(project: &Project, mut command: Command, limits: &str) -> Result<Told, Box<dyn Error>> {
    let mut child = command
        .env("HARD_ENG_TEST_LIMITS", limits)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(40);
    while child.try_wait()?.is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let ended = child.try_wait()?.is_some();
    child.kill()?;
    let left = working_in(&project.top)?;
    for (id, _) in &left {
        Command::new("kill").args(["-KILL", id]).status()?;
    }
    let out = child.wait_with_output()?;
    let told = Told {
        code: out.status.code(),
        out: String::from_utf8(out.stdout)?,
        err: String::from_utf8(out.stderr)?,
    };
    assert!(ended, "the program did not end: {}", told.err);
    assert_eq!(left, Vec::<(String, String)>::new());
    Ok(told)
}

#[test]
fn a_git_start_that_hangs_is_stopped_with_the_limit_and_the_next_step() -> Tested {
    let project = Project::new("apps-hung-git")?;
    let (settings, pipe) = (project.top.join("settings"), project.top.join("pipe"));
    fs::write(&settings, "")?;
    assert!(Command::new("mkfifo").arg(&pipe).status()?.success());
    let config = project.root.join(".git/config");
    let own = fs::read_to_string(&config)?;
    let include = |file: &Path| -> Tested {
        let path = hard_eng::git::path_text(file)?;
        Ok(fs::write(
            &config,
            format!("{own}[include]\n\tpath = {path}\n"),
        )?)
    };
    include(&settings)?;
    project.run(&[], "zero", "red")?.says(0, &[]);
    for (limits, limit) in [
        ("3600,4,7200", "the limit against a tool that hangs"),
        ("3600,7200,4", "the limit of 4 s for the whole job"),
    ] {
        let command = project.judged(&[], "zero", "red")?;
        include(&pipe)?;
        let told = limited(&project, command, limits)?;
        include(&settings)?;
        told.says(
            1,
            &[
                "git rev-parse was stopped by",
                limit,
                "Next step:",
                "nothing is judged",
            ],
        );
    }
    Ok(())
}

#[test]
fn a_git_start_with_an_index_of_its_own_has_the_limit_too() -> Tested {
    let project = Project::new("apps-hung-filter")?;
    fs::write(
        project.root.join(".git/info/attributes"),
        "text.txt filter=slow\n",
    )?;
    git(
        &project.root,
        &["config", "filter.slow.clean", "sleep 1; cat"],
    )?;
    fs::write(project.root.join("text.txt"), "a\nb\n")?;
    let command = project.judged(&[], "zero", "red")?;
    limited(&project, command, "3600,4,7200")?.says(0, &[]);
    git(
        &project.root,
        &["config", "filter.slow.clean", "exec sleep 60"],
    )?;
    fs::write(project.root.join("text.txt"), "a\nb\n")?;
    let command = project.judged(&[], "zero", "red")?;
    limited(&project, command, "3600,4,7200")?.says(
        1,
        &[
            "git add was stopped by the limit against a tool that hangs",
            "Next step:",
        ],
    );
    Ok(())
}

#[test]
fn a_build_that_hangs_is_stopped_and_a_quiet_short_one_is_not() -> Tested {
    let project = Project::new("apps-hung-build")?;
    let build = "await Bun.sleep(Number(process.env.SHADE) * 1000);\n";
    project.commit(&[("build.ts", build)])?;
    let words = ["--setting", "SHADE", "--build", "build"];
    let command = project.judged(&words, "zero", "2")?;
    limited(&project, command, "3600,6,7200")?.says(0, &[]);
    let command = project.judged(&words, "zero", "60")?;
    let told = limited(&project, command, "3600,6,7200")?;
    told.says(
        1,
        &[
            "the build of the head app was stopped by the limit against a tool that hangs",
            "Next step:",
            "nothing is judged",
        ],
    );
    project.nothing_is_left(&told)
}

#[test]
fn an_unclear_ground_is_refused_before_an_app_starts() -> Tested {
    let project = Project::new("apps-ground")?;
    project
        .run(&["--data", "server.ts"], "zero", "red")?
        .says(1, &["already in the base commit"]);
    project
        .run(&["--data", "local/none"], "zero", "red")?
        .says(1, &["--data local/none cannot be read"]);
    std::os::unix::fs::symlink("data.txt", project.root.join("local/link"))?;
    project
        .run(&["--data", "local"], "zero", "red")?
        .says(1, &["--data local/link is not a regular file"]);
    project
        .run(&["--app", "web"], "zero", "red")?
        .says(1, &["the base commit", "has no folder web"]);
    fs::write(project.root.join("new.txt"), "")?;
    project
        .run(&[], "zero", "red")?
        .says(1, &["the working tree is not the tree of HEAD"]);
    fs::remove_file(project.root.join("new.txt"))?;
    Ok(())
}

#[test]
fn a_wrong_command_line_is_told_by_name() -> Tested {
    let project = Project::new("apps-words")?;
    let start = ["--start", "start {port}"];
    for (words, text) in [
        (vec!["--start", "start"], "the program to run is missing"),
        (vec!["--", "true"], "--start is required"),
        (
            vec!["--start", "start", "--", "x", "{head-digest}"],
            "{head-digest} needs --closed",
        ),
        (vec!["--start", "a && b", "--", "x"], "no shell reads it"),
        (
            vec!["--start", "--hot a", "--", "x"],
            "--start must start with",
        ),
        (vec!["--start", "a", "--build", "b {port}"], "is missing"),
        (
            vec!["--start", "a", "--build", "b {port}", "--", "x"],
            "--build may not hold {port}",
        ),
        (
            vec!["--data", "../x"],
            "--data \"../x\" must be a plain path",
        ),
        (
            vec!["--start", "a", "--app", ".git/x", "--", "x"],
            "--app \".git/x\" must be a plain path",
        ),
        (
            vec!["--setting", "A=1"],
            "the word after --setting is not the name",
        ),
        (vec!["--setting", "PORT"], "the program itself sets PORT"),
        (
            vec!["--setting", "BUN_OPTIONS"],
            "changes how Bun itself loads",
        ),
        (
            vec!["--setting", "NOT_THERE"],
            "NOT_THERE is not in the environment",
        ),
        (
            vec!["--data", "a", "--data", "a"],
            "--data a is given twice",
        ),
        (
            vec!["--wait", "0", "--start", "a", "--", "x"],
            "--wait must be",
        ),
        (vec!["--what", "0"], "--what is not a flag"),
        (vec!["--start"], "--start has no value"),
        (
            vec!["--setting=A=secret", "x"],
            "a word before -- is not a flag",
        ),
        (vec!["A=secret"], "a word before -- has no value"),
    ] {
        told(&mut project.command(&words, "red")?)?.says(2, &[text, "usage: hard-eng apps"]);
    }
    let missing = [&start[..], &["--", "no-such-program"]].concat();
    told(&mut project.command(&missing, "red")?)?.says(1, &["no-such-program cannot start"]);
    Ok(())
}

fn first_line(child: &mut Child) -> Result<String, Box<dyn Error>> {
    next_line(child, "at ")
}

fn next_line(child: &mut Child, start: &str) -> Result<String, Box<dyn Error>> {
    use std::io::Read;
    let pipe = child.stdout.as_mut().ok_or("no output")?;
    loop {
        let (mut line, mut byte) = (Vec::new(), [0]);
        while pipe.read(&mut byte)? == 1 && byte != *b"\n" {
            line.push(byte[0]);
        }
        let line = String::from_utf8(line)?;
        if line.starts_with(start) {
            return Ok(line);
        }
        if byte != *b"\n" {
            return Err("the program ended before the judge".into());
        }
    }
}

#[test]
fn an_interrupt_stops_both_apps_and_removes_their_folders() -> Tested {
    let project = Project::new("apps-interrupt")?;
    for (signal, number) in [("INT", 2), ("TERM", 15)] {
        let mut child = project
            .judged(&[], "wait", "red")?
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = first_line(&mut child)?;
        Command::new("kill")
            .args([&format!("-{signal}"), &child.id().to_string()])
            .status()?;
        let end = Instant::now() + Duration::from_secs(20);
        while child.try_wait()?.is_none() {
            if Instant::now() > end {
                child.kill()?;
                return Err("the program did not stop".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let left = child.wait_with_output()?;
        assert_eq!(left.status.signal(), Some(number), "{}", left.status);
        let told = Told {
            code: left.status.code(),
            out,
            err: String::from_utf8(left.stderr)?,
        };
        assert!(told.err.contains("the run was interrupted"), "{}", told.err);
        project.nothing_is_left(&told)?;
    }
    Ok(())
}

#[test]
fn each_group_of_an_interrupted_run_has_its_grace_time_and_is_then_ended() -> Tested {
    let project = Project::new("apps-grace")?;
    let mark = project.top.join("mark");
    for (mode, shade) in [("cleans-up", "red"), ("goes-on", "goes-on")] {
        let mut child = project
            .judged(&["--setting", "SHADE"], mode, shade)?
            .env("MARK", &mark)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = first_line(&mut child)?;
        let judge = next_line(&mut child, "at-judge ")?;
        let judge = judge.strip_prefix("at-judge ").ok_or("no judge")?;
        let begun = Instant::now();
        Command::new("kill").arg(child.id().to_string()).status()?;
        while child.try_wait()?.is_none() {
            if begun.elapsed() > Duration::from_secs(25) {
                child.kill()?;
                return Err("the program did not stop".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let took = begun.elapsed();
        let left = child.wait_with_output()?;
        assert_eq!(left.status.signal(), Some(15), "{}", left.status);
        let told = Told {
            code: None,
            out,
            err: String::from_utf8(left.stderr)?,
        };
        assert!(told.err.contains("the run was interrupted"), "{}", told.err);
        project.nothing_is_left(&told)?;
        assert!(!Path::new("/proc").join(judge).exists(), "the judge runs");
        if mode == "cleans-up" {
            assert_eq!(fs::read_to_string(&mark).ok().as_deref(), Some("cleaned"));
            assert!(took < Duration::from_secs(9), "{took:?}");
        } else {
            assert!(
                took >= Duration::from_secs(9) && took < Duration::from_secs(18),
                "{took:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn an_app_that_ignores_the_signal_is_ended_while_the_program_waits_for_its_answer() -> Tested {
    let project = Project::new("apps-mute")?;
    let mut child = project
        .judged(&["--setting", "SHADE"], "zero", "mute")?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // The third wait for an answer begins after 15 seconds and takes 20.
    std::thread::sleep(Duration::from_secs(17));
    let begun = Instant::now();
    Command::new("kill").arg(child.id().to_string()).status()?;
    while child.try_wait()?.is_none() && begun.elapsed() < Duration::from_secs(40) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let took = begun.elapsed();
    child.kill()?;
    let left = child.wait_with_output()?;
    assert_eq!(left.status.signal(), Some(15), "{}", left.status);
    assert!(took < Duration::from_secs(15), "{took:?}");
    let told = Told {
        code: None,
        out: String::new(),
        err: String::from_utf8(left.stderr)?,
    };
    assert!(told.err.contains("the run was interrupted"), "{}", told.err);
    project.nothing_is_left(&told)
}

#[test]
fn a_signal_between_two_tools_leaves_no_checkout() -> Tested {
    let project = Project::new("apps-copying")?;
    for number in 0..6000 {
        fs::write(project.root.join(format!("local/{number}")), "")?;
    }
    let mut child = project
        .judged(&["--data", "local"], "wait", "red")?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(20);
    while !project.copies()? {
        assert!(Instant::now() < end && child.try_wait()?.is_none());
        std::thread::sleep(Duration::from_millis(1));
    }
    Command::new("kill").arg(child.id().to_string()).status()?;
    let left = child.wait_with_output()?;
    assert_eq!(left.status.signal(), Some(15), "{}", left.status);
    let told = Told {
        code: None,
        out: String::from_utf8(left.stdout)?,
        err: String::from_utf8(left.stderr)?,
    };
    assert!(told.after("at ").is_empty(), "{}", told.out);
    project.nothing_is_left(&told)
}

#[test]
fn the_packages_of_an_app_are_its_own_and_follow_no_personal_setting() -> Tested {
    let project = Project::new("apps-packages")?;
    let home = project.top.join("home");
    let package = project.top.join("package");
    fs::create_dir_all(&home)?;
    fs::create_dir_all(&package)?;
    fs::write(
        package.join("package.json"),
        "{\"name\":\"left\",\"version\":\"1.0.0\"}",
    )?;
    fs::write(package.join("i.js"), "original")?;
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(project.root.join("left.tgz"))
        .arg("package")
        .current_dir(&project.top)
        .status()?;
    assert!(packed.success());
    fs::remove_file(project.root.join("bun.lock"))?;
    let manifest = "{\"name\":\"t\",\"private\":true,\"scripts\":{\"start\":\"bun server.ts\",\"build\":\"bun build.ts\"},\"devDependencies\":{\"left\":\"file:./left.tgz\"}}\n";
    fs::write(project.root.join("package.json"), manifest)?;
    let installed = hard_eng::work::tool_command(&bun()?, &project.root)
        .arg("install")
        .env("HOME", &home)
        .output()?;
    assert!(
        installed.status.success(),
        "{}",
        installed.stderr.escape_ascii()
    );
    let append = "require(\"node:fs\").appendFileSync(\"node_modules/left/i.js\", \" patched\");\n";
    let changed = Project {
        root: project.root.clone(),
        top: project.top.clone(),
        base: project.commit(&[("build.ts", append)])?,
    };
    changed.commit(&[("build.ts", "")])?;
    fs::write(home.join(".bunfig.toml"), "[install]\ndev = false\n")?;
    let told = told(
        changed
            .judged(&["--build", "build"], "zero", "red")?
            .env("HOME", &home),
    )?;
    assert_eq!(told.page(0)?["left"], "original patched");
    assert_eq!(told.page(1)?["left"], "original");
    let own = fs::read_to_string(project.root.join("node_modules/left/i.js"))?;
    assert_eq!(own, "original", "the packages of the project were changed");
    Ok(())
}

#[test]
fn a_commit_that_does_not_fix_what_is_served_gets_no_digest() -> Tested {
    let project = Project::new("apps-unfixed")?;
    fs::write(
        project.root.join("packages/web/package.json"),
        "{\"name\":\"web\",\"version\":\"1.0.0\",\"dependencies\":{}}",
    )?;
    fs::remove_file(project.root.join("bun.lock"))?;
    project.commit(&[(".gitignore", "node_modules\nlocal\nbun.lock\n")])?;
    let refused = ["the head commit", "has no bun.lock"];
    project.run(&["--closed"], "zero", "red")?.says(1, &refused);
    fs::write(project.root.join("bun.lock"), LOCK)?;
    project
        .run(&["--closed", "--data", "bun.lock"], "zero", "red")?
        .says(1, &["--data bun.lock is already in the base commit"]);
    let later = Project {
        base: git(&project.root, &["rev-parse", "HEAD"])?,
        root: project.root.clone(),
        top: project.top.clone(),
    };
    later
        .run(&["--closed", "--data", "bun.lock"], "zero", "red")?
        .says(1, &["the base commit", "has no bun.lock"]);
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 3\n";
    later.commit(&[("text.txt", pointer)])?;
    later.run(&[], "zero", "red")?.says(
        1,
        &["text.txt of the head commit", "is a pointer of Git LFS"],
    );
    Ok(())
}

#[test]
fn an_app_cannot_load_a_package_that_its_commit_does_not_fix() -> Tested {
    let project = Project::new("apps-open")?;
    for (key, value) in [("auto", "\"force\""), ("globalStore", "true")] {
        project.commit(&[(
            "packages/web/bunfig.toml",
            &format!("[install]\n{key} = {value}\n"),
        )])?;
        let text = format!("packages/web/bunfig.toml sets install.{key}");
        project.run(&[], "zero", "red")?.says(1, &[&text]);
    }
    project.commit(&[
        ("packages/web/bunfig.toml", "[install]\nauto = \"disable\"\n"),
        ("server.ts", &SERVER.replace("const port", "console.error(process.env.BUN_OPTIONS);\nawait import(\"left-pad\").catch((error) => { console.error(error.message); process.exit(5); });\nconst port")),
    ])?;
    project
        .run(&[], "zero", "red")?
        .says(1, &["the head app ended", "| --no-install", "Cannot find"]);
    for name in ["node_modules", "tsconfig.json", "package.json"] {
        let above = project.temp()?.join(name);
        fs::create_dir(&above)?;
        let text = format!("{name} is above the checkouts");
        project.run(&[], "zero", "red")?.says(1, &[&text]);
        fs::remove_dir(&above)?;
    }
    let open = "[install]\nauto = \"force\"\n";
    fs::write(project.root.join("local/bunfig.toml"), open)?;
    project
        .run(&["--data", "local"], "zero", "red")?
        .says(1, &["local/bunfig.toml sets install.auto"]);
    project.commit(&[("settings.toml", open)])?;
    std::os::unix::fs::symlink("settings.toml", project.root.join("bunfig.toml"))?;
    project.commit(&[])?;
    project.run(&[], "zero", "red")?.says(
        1,
        &["bunfig.toml must be a TOML file of its own and no link"],
    );
    Ok(())
}

const APP_LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "web",
      "dependencies": {
        "ms": "file:../vendor/ms",
      },
    },
  },
  "packages": {
    "ms": ["ms@file:../vendor/ms", {}],
  }
}
"#;
const ONE_LOCK: &str = r#"{
  "lockfileVersion": 2,
  "configVersion": 1,
  "workspaces": {
    "": {
      "name": "root",
    },
    "web": {
      "name": "web",
      "dependencies": {
        "ms": "file:../vendor/ms",
      },
    },
  },
  "packages": {
    "web": ["web@workspace:web"],

    "web/ms": ["ms@file:vendor/ms", {}],
  }
}
"#;

fn moved_to_one_lock(name: &str, base_lock: &str) -> Result<Project, Box<dyn Error>> {
    let top = scratch(name)?;
    let mut project = Project {
        root: top.join("repo"),
        top,
        base: String::new(),
    };
    fs::create_dir_all(project.root.join("web"))?;
    fs::create_dir_all(project.root.join("vendor/ms"))?;
    fs::write(project.top.join("judge.ts"), JUDGE)?;
    git(&project.root, &["init", "-q", "-b", "main"])?;
    project.base = project.commit(&[
        (".gitignore", "node_modules\n"),
        ("vendor/ms/package.json", "{\"name\":\"ms\",\"version\":\"2.1.3\",\"main\":\"index.js\"}\n"),
        ("vendor/ms/index.js", "module.exports = (n) => n + \"ms\";\n"),
        ("web/package.json", "{\"name\":\"web\",\"private\":true,\"scripts\":{\"start\":\"bun server.ts\"},\"dependencies\":{\"ms\":\"file:../vendor/ms\"}}\n"),
        ("web/server.ts", "import ms from \"ms\";\nBun.serve({ hostname: \"127.0.0.1\", port: Number(process.argv[2]), fetch: () => new Response(JSON.stringify({ text: ms(60) }), { headers: { folder: import.meta.dir } }) });\n"),
        ("web/bun.lock", base_lock),
    ])?;
    fs::remove_file(project.root.join("web/bun.lock"))?;
    project.commit(&[
        (
            "package.json",
            "{\"name\":\"root\",\"private\":true,\"workspaces\":[\"web\"]}\n",
        ),
        ("bun.lock", ONE_LOCK),
    ])?;
    Ok(project)
}

#[test]
fn a_base_app_with_its_own_lock_gets_its_packages_after_a_move_to_one_lock() -> Tested {
    let project = moved_to_one_lock("apps-own-lock", APP_LOCK)?;
    let told = project.run(&["--app", "web"], "zero", "red")?;
    for at in [0, 1] {
        assert_eq!(told.page(at)?["text"], "60ms");
    }
    let stale = APP_LOCK.replace("\"ms\": [\"ms@file:../vendor/ms\", {}],", "");
    let stale = stale.replace(
        "\"dependencies\": {\n        \"ms\": \"file:../vendor/ms\",\n      },\n",
        "",
    );
    let stale = moved_to_one_lock("apps-own-lock-stale", &stale)?;
    let told = stale.run(&["--app", "web"], "zero", "red")?;
    told.says(
        1,
        &[
            "cannot be installed from its lock file",
            "run bun install --frozen-lockfile --ignore-scripts in its folder web",
        ],
    );
    Ok(())
}
