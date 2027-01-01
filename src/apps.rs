use crate::apps_deploy::Deploy;
use crate::booking::{self, Hashing, Program};
use crate::git::{self, TreeHasher};
use crate::jobs;
use crate::limits::{self, Meter};
use crate::plain;
use crate::prepared::Prepared;
use crate::record::decimal;
use crate::stack::local_client;
use crate::tools::sha256_hex;
use crate::work::{self, CheckError, TempFolder, Tool, io};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::net::{Ipv4Addr, TcpStream, UdpSocket};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus, Stdio};
use std::time::{Duration, Instant};

pub(crate) const USAGE: &str = "usage: hard-eng apps --base <commit> --start <words> [--build <words>] [--base-start <words> [--base-build <words>]] [--app <dir>] [--setting <NAME>]... [--data <path>]... [--closed] [--wait <seconds>] [--root <dir>] -- <program> [<word>]...";
const NOT_RUN: &str = "hard-eng apps: stopped, so nothing is judged.";
const PORT: &str = "{port}";
const BASE: &str = "base";
const HEAD: &str = "head";
const NO_PAGE_FILE: &str = "no-page.js";
const NO_PAGE: &str = "Bun.serve({ hostname: process.env.HOST, port: Number(process.env.PORT), fetch: () => new Response(\"none\", { status: 404 }) });\n";
const DIGESTS: [&str; 2] = ["{base-digest}", "{head-digest}"];
const DEPLOY: [&str; 2] = ["{live-url}", "{deploy-url}"];
const PROGRAMS: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"];
const LOOPBACK: &str = "127.0.0.1";
const FIXED: [(&str, &str); 5] = [
    ("NEXT_TELEMETRY_DISABLED", "1"),
    ("ASTRO_TELEMETRY_DISABLED", "1"),
    ("CLOUDFLARE_CF_FETCH_ENABLED", "false"),
    // The look for a newer wrangler is a part of its banner.
    ("WRANGLER_HIDE_BANNER", "true"),
    ("BUN_OPTIONS", "--no-install"),
];
const OWN_NAMES: [&str; 3] = ["PORT", "HOST", "HOSTNAME"];
const STEP: Duration = Duration::from_millis(50);
const BUN_SETTINGS: &str = "bunfig.toml";
const READ_ABOVE: [&str; 5] = [
    "node_modules",
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    BUN_SETTINGS,
];
const LFS_MARK: &[u8] = b"version https://git-lfs.github.com/spec/";
const PACKAGE_LISTS: [&str; 5] = [
    "workspaces",
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];
const SHOWN_LINES: usize = 20;
const SHOWN_CHARS: usize = 300;

pub(crate) struct Config {
    pub(crate) root: PathBuf,
    pub(crate) base: String,
    pub(crate) app: String,
    build: Option<Vec<String>>,
    start: Vec<String>,
    /// The words of the base app, when the change alters them: the build and the start.
    base_words: Option<(Option<Vec<String>>, Vec<String>)>,
    /// An app that the base commit does not have is then compared with one that has no page.
    pub(crate) may_be_new: bool,
    settings: BTreeMap<String, String>,
    data: Vec<String>,
    pub(crate) closed: bool,
    wait: Duration,
}

/// The two apps, while both answer.
pub(crate) struct Ready {
    pub(crate) addresses: [String; 2],
    pub(crate) commits: [String; 2],
    ports: [u16; 2],
    pub(crate) digests: Option<[String; 2]>,
}

pub(crate) fn command(words: &[&str], bun: impl FnOnce() -> Result<Tool, String>) -> ExitCode {
    let (config, program) = match parse(words, |name| std::env::var(name).ok()) {
        Ok(parsed) => parsed,
        Err(problem) => {
            eprintln!("hard-eng: {problem}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let _until_cleaned_up = match Hashing::begin() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("hard-eng: signals cannot be read: {error}\n{NOT_RUN}");
            return ExitCode::FAILURE;
        }
    };
    let ended = bun()
        .map_err(CheckError)
        .and_then(|bun| config.run(&bun, |ready| judge(&program, ready)))
        .and_then(|status| {
            status
                .code()
                .and_then(|code| u8::try_from(code).ok())
                .ok_or_else(|| {
                    CheckError(format!(
                        "the program was stopped by the signal {}.",
                        status.signal().unwrap_or_default()
                    ))
                })
        });
    match ended {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("hard-eng: {error}\n{NOT_RUN}");
            ExitCode::FAILURE
        }
    }
}

/// The second value is the words after `--`.
pub(crate) fn parse(
    words: &[&str],
    setting: impl Fn(&str) -> Option<String>,
) -> Result<(Config, Vec<String>), String> {
    let mut one: BTreeMap<&str, &str> = BTreeMap::new();
    let (mut settings, mut data) = (BTreeMap::new(), Vec::new());
    let mut rest = words.iter();
    let mut program = None;
    while let Some(&flag) = rest.next() {
        if flag == "--" {
            program = Some(rest.by_ref().map(|word| (*word).to_owned()).collect());
            break;
        }
        let value = match flag {
            "--closed" => "",
            _ => rest
                .next()
                .ok_or_else(|| format!("{} has no value", shown_flag(flag)))?,
        };
        let twice = match flag {
            "--setting" => {
                refuse_name(value)?;
                let held = setting(value).ok_or_else(|| {
                    format!("the setting {value} is not in the environment, or is not UTF-8 text")
                })?;
                settings.insert(value.to_owned(), held).is_some()
            }
            "--data" => {
                let twice = data.iter().any(|held| held == value);
                data.push(inside(flag, value)?);
                twice
            }
            "--base" | "--start" | "--build" | "--base-start" | "--base-build" | "--app"
            | "--closed" | "--wait" | "--root" => one.insert(flag, value).is_some(),
            other => return Err(format!("{} is not a flag of apps", shown_flag(other))),
        };
        if twice {
            return Err(format!("{flag} {value} is given twice").replace("  ", " "));
        }
    }
    let program: Vec<String> = program
        .filter(|program: &Vec<String>| !program.is_empty())
        .ok_or("the program to run is missing after --")?;
    let closed = one.contains_key("--closed");
    let asks = |mark: &&&str| program.iter().any(|word| word.contains(**mark));
    if let Some(mark) = DIGESTS.iter().find(asks).filter(|_| !closed) {
        return Err(format!(
            "{mark} needs --closed. Give --closed only when the pages of both apps depend on nothing except the commit, each --setting and each --data; otherwise take the digests out of the command"
        ));
    }
    let start = script("--start", one.get("--start").ok_or("--start is required")?)?;
    let optional = |flag: &str| one.get(flag).map(|text| script(flag, text)).transpose();
    let build = optional("--build")?;
    let base_build = optional("--base-build")?;
    if [&build, &base_build]
        .into_iter()
        .flatten()
        .flatten()
        .any(|word| word.contains(PORT))
    {
        return Err(format!("--build may not hold {PORT}"));
    }
    let base_start = optional("--base-start")?;
    if base_build.is_some() && base_start.is_none() {
        return Err("--base-build needs --base-start".into());
    }
    let wait = one.get("--wait").map_or(Ok(120), |text| {
        decimal(text)
            .filter(|seconds| (1..=3600).contains(seconds))
            .ok_or("--wait must be a whole number of seconds from 1 to 3600")
    })?;
    let config = Config {
        root: PathBuf::from(one.get("--root").unwrap_or(&".")),
        base: (*one.get("--base").ok_or("--base is required")?).to_owned(),
        app: one
            .get("--app")
            .map_or(Ok(String::new()), |path| inside("--app", path))?,
        build,
        start,
        base_words: base_start.map(|start| (base_build, start)),
        may_be_new: false,
        settings,
        data,
        closed,
        wait: Duration::from_secs(wait),
    };
    Ok((config, program))
}

/// A word that is no plain flag can hold a secret, so it is not shown.
fn shown_flag(word: &str) -> &str {
    let plain = word.strip_prefix("--").is_some_and(|name| {
        name.bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
    });
    if plain { word } else { "a word before --" }
}

fn refuse_name(name: &str) -> Result<(), String> {
    let plain = name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !name.starts_with(|first: char| first.is_ascii_digit())
        && !name.is_empty();
    if !plain {
        return Err("the word after --setting is not the name of an environment variable; give the name only, and the program reads its value".into());
    }
    if name.starts_with("BUN_") {
        return Err(format!(
            "--setting {name} changes how Bun itself loads packages, so it is not passed on"
        ));
    }
    let own = work::KEPT_ENV
        .into_iter()
        .chain(OWN_NAMES)
        .chain(work::TOOL_ENV.map(|(name, _)| name))
        .chain(FIXED.map(|(name, _)| name));
    if own.into_iter().any(|held| held == name) {
        return Err(format!("the program itself sets {name} for both apps"));
    }
    Ok(())
}

fn inside(flag: &str, text: &str) -> Result<String, String> {
    let whole = !text.is_empty() && text.split('/').all(|part| !matches!(part, "" | "." | ".."));
    if whole && plain::is_inside(Path::new(text)) {
        return Ok(text.to_owned());
    }
    Err(format!(
        "{flag} {text:?} must be a plain path from the project root, with no empty, . or .. part"
    ))
}

fn script(flag: &str, text: &str) -> Result<Vec<String>, String> {
    if text.contains(['\'', '"', '\\', '`', '$', '|', '&', ';', '<', '>', '*', '?']) {
        return Err(format!(
            "{flag} is split at spaces and no shell reads it, so a quote or a shell sign has no meaning. Next step: put that command in a script of package.json and name the script"
        ));
    }
    let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
    match words.first() {
        Some(first) if !first.starts_with('-') => Ok(words),
        _ => Err(format!(
            "{flag} must start with a script of package.json, a file or a tool of the project"
        )),
    }
}

struct Ground {
    side: &'static str,
    commit: String,
    prepared: Prepared,
    dir: PathBuf,
    folder: TempFolder,
    served: String,
    fixed: bool,
    /// The base commit does not have the app.
    is_new: bool,
}

impl Config {
    /// The words that build and start an app.
    fn words(&self, side: &str) -> (Option<&Vec<String>>, &Vec<String>) {
        match &self.base_words {
            Some((build, start)) if side == BASE => (build.as_ref(), start),
            _ => (self.build.as_ref(), &self.start),
        }
    }

    /// All words that build and start the app of the base, and that of HEAD.
    pub(crate) fn starts(&self) -> [Vec<&str>; 2] {
        [BASE, HEAD].map(|side| {
            let (build, start) = self.words(side);
            let words = build.into_iter().flatten().chain(start);
            words.map(String::as_str).collect()
        })
    }

    /// Starts both apps, then asks `begin` for the work to do against them, and calls that work until it gives a result. Both apps must live all that time and answer after it.
    pub(crate) fn run<T, W>(
        &self,
        bun: &Tool,
        begin: impl FnOnce(Ready) -> Result<W, CheckError>,
    ) -> Result<T, CheckError>
    where
        W: FnMut() -> Result<Option<T>, CheckError>,
    {
        let root = self.root.canonicalize().map_err(io)?;
        let base = git::compared(&root, &self.base)?.from;
        git::refuse_hidden(&root)?;
        refuse_files_above(&git::temp_dir())?;
        let head = git::resolve(&root, "HEAD")?;
        refuse_dirty(&root, &head)?;
        let mut grounds = [
            self.ground(&root, BASE, base, bun)?,
            self.ground(&root, HEAD, head, bun)?,
        ];
        let data = self.place_data(&root, &grounds)?;
        for ground in &mut grounds {
            self.build(&root, ground, bun)?;
        }
        let digests = if self.closed {
            Some([
                self.digest(&root, &grounds[0], bun, &data)?,
                self.digest(&root, &grounds[1], bun, &data)?,
            ])
        } else {
            None
        };
        let [base, head] = &grounds;
        let ports = [Port::claim()?, Port::claim()?];
        let mut base = self.start(base, ports[0].number, bun)?;
        self.until_ready(&mut base)?;
        let mut head = self.start(head, ports[1].number, bun)?;
        self.until_ready(&mut head)?;
        let work = begin(Ready {
            addresses: [base.address.clone(), head.address.clone()],
            commits: [grounds[0].commit.clone(), grounds[1].commit.clone()],
            ports: [ports[0].number, ports[1].number],
            digests,
        })?;
        self.during([&mut base, &mut head], work)
    }

    fn ground(
        &self,
        root: &Path,
        side: &'static str,
        commit: String,
        bun: &Tool,
    ) -> Result<Ground, CheckError> {
        let bun = bun.fresh_path()?;
        let folder = TempFolder::create("hard-eng-app")?;
        for name in ["home", "tmp", "bin"] {
            fs::create_dir(folder.path().join(name)).map_err(io)?;
        }
        for name in ["bun", "node"] {
            std::os::unix::fs::symlink(&bun, folder.path().join("bin").join(name)).map_err(io)?;
        }
        let no_unit: [&str; 0] = [];
        let prepared = booking::run(root, jobs::TEST, no_unit, |lease| {
            lease.partial();
            Prepared::with_app(root, &commit, &self.app, &bun, |mut install| {
                install
                    .arg("--backend=copyfile")
                    .env("HOME", folder.path().join("home"))
                    .env("BUN_INSTALL_GLOBAL_STORE", "0")
                    .envs(&self.settings);
                if let Some(home) = std::env::var_os("HOME") {
                    let cache = Path::new(&home).join(".bun/install/cache");
                    install.env("BUN_INSTALL_CACHE_DIR", cache);
                }
                lease.output(install)
            })
        })?;
        let served = served(&prepared, side, &commit)?;
        let is_new = side == BASE
            && self.may_be_new
            && git::files_at(
                root,
                &commit,
                if self.app.is_empty() { "." } else { &self.app },
            )?
            .is_empty();
        let (dir, fixed) = if is_new {
            println!(
                "screen: the base commit {commit} does not have this app, so each fault of it counts as new"
            );
            let file = folder.path().join(NO_PAGE_FILE);
            fs::write(file, NO_PAGE).map_err(io)?;
            (prepared.root().to_owned(), true)
        } else {
            let fixed = has_fixed_packages(prepared.root());
            let dir = plain_folder(prepared.root(), &self.app, false).map_err(|_| {
                CheckError(format!(
                    "the {side} commit {commit} has no folder {} of its own. Next step: give --app a folder that both commits hold.",
                    self.app
                ))
            })?;
            (dir, fixed)
        };
        Ok(Ground {
            side,
            commit,
            prepared,
            dir,
            folder,
            served,
            fixed,
            is_new,
        })
    }

    fn place_data(&self, root: &Path, grounds: &[Ground; 2]) -> Result<Vec<String>, CheckError> {
        let mut told = Vec::new();
        for path in &self.data {
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
            let from = plain_folder(root, parent, false)?.join(name);
            for ground in grounds {
                let to = plain_folder(ground.prepared.root(), parent, true)?.join(name);
                if to.symlink_metadata().is_ok() {
                    return Err(CheckError(format!(
                        "--data {path} is already in the {} commit {}. Next step: name only files that Git ignores.",
                        ground.side, ground.commit
                    )));
                }
            }
            let [base, head] = grounds;
            copy(
                &from,
                [
                    &base.prepared.root().join(path),
                    &head.prepared.root().join(path),
                ],
                path,
                &mut told,
            )?;
        }
        Ok(told)
    }

    fn bun_run(
        &self,
        ground: &Ground,
        bun: &Path,
        words: &[String],
    ) -> Result<Command, CheckError> {
        let own = ground.folder.path().join("bin");
        let programs = [own].into_iter().chain(PROGRAMS.map(PathBuf::from));
        let path = std::env::join_paths(programs)
            .map_err(|error| CheckError(format!("the temporary folder: {error}")))?;
        // For `--bun` Bun keeps one folder with links to itself for all runs of the account, and each run writes them
        // again. So it is there only for a package that would take the place of the program.
        let has_own = ground.dir.ancestors().any(|folder| {
            let bin = folder.join("node_modules/.bin");
            ["bun", "node"].iter().any(|name| bin.join(name).exists())
        });
        let mut command = work::tool_command(bun, &ground.dir);
        command
            .env("PATH", path)
            .env("HOME", ground.folder.path().join("home"))
            .env("TMPDIR", ground.folder.path().join("tmp"))
            .envs(FIXED)
            .envs(&self.settings)
            .arg("run")
            .args(has_own.then_some("--bun"))
            .args(words);
        Ok(command)
    }

    fn build(&self, root: &Path, ground: &Ground, bun: &Tool) -> Result<(), CheckError> {
        let Some(words) = self.words(ground.side).0.filter(|_| !ground.is_new) else {
            return Ok(());
        };
        let command = self.bun_run(ground, &bun.fresh_path()?, words)?;
        let name = format!("the build of the {} app", ground.side);
        let no_unit: [&str; 0] = [];
        let (status, log) = booking::run(root, jobs::TEST, no_unit, |lease| {
            lease.partial();
            let (build, log) = logged(ground, command)?;
            let meter = Meter::new(&name, limits::limits());
            lease.counted(build.id(), || {
                Ok((build.exit_within(&meter).map_err(stopped)?, log))
            })
        })?;
        if status.success() {
            return Ok(());
        }
        Err(CheckError(format!(
            "the build of the {} app failed ({status}).{}",
            ground.side,
            self.last_lines(&log)?
        )))
    }

    fn digest(
        &self,
        root: &Path,
        ground: &Ground,
        bun: &Tool,
        data: &[String],
    ) -> Result<String, CheckError> {
        if !ground.fixed {
            return Err(CheckError(format!(
                "the {} commit {} has no bun.lock, so its packages are not fixed and it has no digest. Next step: commit bun.lock, or run without --closed and without the digests.",
                ground.side, ground.commit
            )));
        }
        let mut parts = vec![
            format!("system {} {}", std::env::consts::OS, std::env::consts::ARCH),
            format!("tree {}", git::tree_of(root, &ground.commit)?),
            format!("served {}", ground.served),
            format!("prefix {}", git::prefix(root)?),
            format!("app {}", self.app),
            format!("bun {}", bun.content_hash()?),
            format!("new {}", ground.is_new),
            format!("build {:?}", self.words(ground.side).0),
            format!("start {:?}", self.words(ground.side).1),
        ];
        parts.extend(
            self.settings
                .iter()
                .map(|(name, value)| format!("setting {name} {value}")),
        );
        parts.extend(data.iter().map(|line| format!("data {line}")));
        let hashed: String = parts
            .iter()
            .map(|part| format!("{}\n", sha256_hex(part.as_bytes())))
            .collect();
        Ok(sha256_hex(format!("hard-eng-app 1\n{hashed}").as_bytes()))
    }

    fn start<'a>(
        &self,
        ground: &'a Ground,
        port: u16,
        bun: &Tool,
    ) -> Result<Running<'a>, CheckError> {
        let words: Vec<String> = if ground.is_new {
            let file = ground.folder.path().join(NO_PAGE_FILE);
            vec![git::path_text(&file)?.to_owned()]
        } else {
            let words = self.words(ground.side).1.iter();
            words
                .map(|word| word.replace(PORT, &port.to_string()))
                .collect()
        };
        let mut command = self.bun_run(ground, &bun.fresh_path()?, &words)?;
        command
            .env("PORT", port.to_string())
            .env("HOST", LOOPBACK)
            .env("HOSTNAME", LOOPBACK);
        let (program, log) = logged(ground, command)?;
        Ok(Running {
            side: ground.side,
            address: format!("http://{LOOPBACK}:{port}"),
            log,
            program,
        })
    }

    fn until_ready(&self, app: &mut Running<'_>) -> Result<(), CheckError> {
        let end = Instant::now() + self.wait;
        let mut patience = Duration::from_secs(5);
        loop {
            self.lives(app)?;
            let left = end.saturating_duration_since(Instant::now());
            let last = match answer(&app.address, patience.min(left)) {
                Ok(status) if status < 500 => return self.lives(app),
                Ok(status) => format!("the status {status}"),
                Err(ureq::Error::Timeout(_)) => {
                    patience = patience.saturating_mul(2);
                    "no answer in time".into()
                }
                Err(error) => plain::one_line(&error.to_string()),
            };
            self.lives(app)?;
            if Instant::now() >= end {
                return Err(CheckError(format!(
                    "the {} app was not ready at {}/ in {} seconds (last: {last}). Next step: make --start listen on {LOOPBACK} and on the port {PORT}, for example with a flag, or give a longer --wait.{}",
                    app.side,
                    app.address,
                    self.wait.as_secs(),
                    self.last_lines(&app.log)?
                )));
            }
            std::thread::sleep(STEP);
        }
    }

    fn lives(&self, app: &mut Running<'_>) -> Result<(), CheckError> {
        let Some(status) = app.program.poll().map_err(stopped)? else {
            return Ok(());
        };
        Err(CheckError(format!(
            "the {} app ended by itself ({status}).{}",
            app.side,
            self.last_lines(&app.log)?
        )))
    }

    fn during<T>(
        &self,
        mut apps: [&mut Running<'_>; 2],
        mut work: impl FnMut() -> Result<Option<T>, CheckError>,
    ) -> Result<T, CheckError> {
        loop {
            let ended = work()?;
            for app in &mut apps {
                self.lives(app)?;
            }
            if let Some(ended) = ended {
                for app in &mut apps {
                    if let Err(error) = answer(&app.address, self.wait) {
                        self.lives(app)?;
                        return Err(CheckError(format!(
                            "the {} app no longer answers after the program ended: {}.{}",
                            app.side,
                            plain::one_line(&error.to_string()),
                            self.last_lines(&app.log)?
                        )));
                    }
                }
                return Ok(ended);
            }
            std::thread::sleep(STEP);
        }
    }

    fn last_lines(&self, log: &Path) -> Result<String, CheckError> {
        let mut output = fs::read(log).map_err(io)?;
        let mut values: Vec<_> = self
            .settings
            .iter()
            .filter(|(_, value)| !value.is_empty())
            .collect();
        values.sort_by_key(|(_, value)| std::cmp::Reverse(value.len()));
        for (name, value) in values {
            output = replaced(&output, value.as_bytes(), format!("[{name}]").as_bytes());
        }
        let text = String::from_utf8(output).unwrap_or_else(|error| {
            error
                .as_bytes()
                .escape_ascii()
                .to_string()
                .replace("\\n", "\n")
        });
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        let shown: String = lines
            .iter()
            .skip(lines.len().saturating_sub(SHOWN_LINES))
            .map(|line| {
                let cut: String = line.chars().take(SHOWN_CHARS).collect();
                format!("\n  | {}", plain::one_line(&cut))
            })
            .collect();
        Ok(if shown.is_empty() {
            " It wrote no output.".into()
        } else {
            format!(" Its last lines:{shown}")
        })
    }
}

/// Starts the program of `apps` with the addresses and digests in its words, and tells how it ended.
fn judge(
    program: &[String],
    ready: Ready,
) -> Result<impl FnMut() -> Result<Option<ExitStatus>, CheckError>, CheckError> {
    let mut marks = vec![
        ("{base-url}", ready.addresses[0].as_str()),
        ("{head-url}", ready.addresses[1].as_str()),
    ];
    let asks = |mark: &&str| program.iter().any(|word| word.contains(*mark));
    let deploy = DEPLOY.iter().any(asks);
    let deploy = deploy.then(|| Deploy::between(ready.ports[0], ready.ports[1]));
    let deploy = deploy.transpose().map_err(io)?;
    if let Some(deploy) = &deploy {
        marks.extend(DEPLOY.into_iter().zip([&*deploy.live, &*deploy.switch]));
    }
    if let Some(digests) = &ready.digests {
        marks.extend(DIGESTS.into_iter().zip(digests.iter().map(String::as_str)));
    }
    let mut words = program.iter().map(|word| {
        marks.iter().fold(word.clone(), |word, (mark, value)| {
            word.replace(mark, value)
        })
    });
    let name = words.next().unwrap_or_default();
    let mut command = Command::new(&name);
    command.args(words).stdin(Stdio::null()).process_group(0);
    let mut judge = Program::spawn(command)
        .map_err(|error| CheckError(format!("{name} cannot start: {error}")))?;
    Ok(move || judge.poll().map_err(stopped))
}

pub(crate) fn refuse_dirty(root: &Path, head: &str) -> Result<(), CheckError> {
    if TreeHasher::new(root).hash()? == git::tree_of(root, head)? {
        return Ok(());
    }
    Err(CheckError(
        "the working tree is not the tree of HEAD, and both apps start from commits. Next step: commit or remove every change, then run the same command again. A file that Git ignores and the app needs goes in with --data.".into(),
    ))
}

struct Running<'a> {
    side: &'a str,
    address: String,
    log: PathBuf,
    program: Program,
}

fn stopped(error: std::io::Error) -> CheckError {
    if error.kind() == std::io::ErrorKind::Interrupted {
        return CheckError("the run was interrupted".into());
    }
    io(error)
}

fn answer(address: &str, time: Duration) -> Result<u16, ureq::Error> {
    let agent = local_client(time.max(STEP));
    Ok(agent.get(format!("{address}/")).call()?.status().as_u16())
}

/// A free port that no other run of the program takes until this is dropped.
struct Port {
    number: u16,
    /// The app needs the port for TCP, so the claim is the same number for UDP. The system ends it with the process.
    _claim: UdpSocket,
}

impl Port {
    /// Below the ports that Linux and macOS give to a program that asks for any.
    const RANGE: std::ops::Range<u16> = 20_000..32_000;

    fn claim() -> Result<Port, CheckError> {
        let count = Self::RANGE.len();
        let start = usize::try_from(work::unique() % 1_000_003).unwrap_or_default();
        for number in Self::RANGE.cycle().skip(start % count).take(count) {
            let at = (Ipv4Addr::LOCALHOST, number);
            // A listener of our own could live on in a program that starts at this moment, so only ask.
            if let Ok(claim) = UdpSocket::bind(at)
                && TcpStream::connect(at).is_err()
            {
                return Ok(Port {
                    number,
                    _claim: claim,
                });
            }
        }
        Err(CheckError("no port is free for the apps".into()))
    }
}

/// Starts `command` in a process group of its own, with its output in a file.
fn logged(ground: &Ground, mut command: Command) -> Result<(Program, PathBuf), CheckError> {
    let log = ground.folder.path().join("output");
    let out = File::create(&log).map_err(io)?;
    command
        .stdin(Stdio::null())
        .stderr(out.try_clone().map_err(io)?)
        .stdout(out)
        .process_group(0);
    Ok((Program::spawn(command).map_err(work::bun_error)?, log))
}

/// One digest of the tracked files as they are on disk, after each filter of Git.
fn served(prepared: &Prepared, side: &str, commit: &str) -> Result<String, CheckError> {
    let top = git::repository(prepared.root())?;
    let mut told = String::new();
    for path in git::files_at(&top, commit, ".")? {
        let at = top.join(&path);
        let found = at.symlink_metadata().map_err(|_| {
            CheckError(format!(
                "the checkout of the {side} commit {commit} lacks {path}. Next step: turn the sparse checkout of this repository off with git sparse-checkout disable."
            ))
        })?;
        if at.file_name().is_some_and(|name| name == BUN_SETTINGS) {
            refuse_open_install(&path, git::read_project_file(&top, &path))?;
        }
        let line = if found.is_symlink() {
            let target = fs::read_link(&at).map_err(io)?;
            format!("link {}", sha256_hex(target.as_os_str().as_encoded_bytes()))
        } else if found.is_file() {
            let bytes = fs::read(&at).map_err(io)?;
            if bytes.starts_with(LFS_MARK) {
                return Err(CheckError(format!(
                    "{path} of the {side} commit {commit} is a pointer of Git LFS and not the file. Next step: run git lfs install --local and git lfs fetch --all in this repository, because the program reads no personal Git setting."
                )));
            }
            file_line(&at, &bytes)?
        } else {
            "folder".into()
        };
        told.push_str(&format!("{line} {}\n", sha256_hex(path.as_bytes())));
    }
    Ok(sha256_hex(told.as_bytes()))
}

/// Two settings of Bun let an app load packages that its lock file does not fix.
fn refuse_open_install(path: &str, bytes: Option<Vec<u8>>) -> Result<(), CheckError> {
    let table = bytes
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| text.parse::<toml::Table>().ok())
        .ok_or_else(|| {
            CheckError(format!(
                "{path} must be a TOML file of its own and no link, because Bun reads it."
            ))
        })?;
    let install = table.get("install");
    let value = |key: &str| install.and_then(|install| install.get(key));
    let open = if value("auto").is_some_and(|auto| auto.as_str() != Some("disable")) {
        "auto"
    } else if value("globalStore").is_some_and(|store| store.as_bool() != Some(false)) {
        "globalStore"
    } else {
        return Ok(());
    };
    Err(CheckError(format!(
        "{path} sets install.{open}, so an app can load packages that its lock file does not fix or that another app shares. Next step: remove that key."
    )))
}

fn refuse_files_above(folder: &Path) -> Result<(), CheckError> {
    fs::create_dir_all(folder).map_err(io)?;
    let top = folder.canonicalize().map_err(io)?;
    match top
        .ancestors()
        .flat_map(|folder| READ_ABOVE.map(|name| folder.join(name)))
        .find(|folder| folder.symlink_metadata().is_ok())
    {
        Some(folder) => Err(CheckError(format!(
            "{} is above the checkouts, and Bun would read it for both apps. Next step: set TMPDIR to a folder with no {} above it.",
            git::shown(&folder),
            READ_ABOVE.join(", ")
        ))),
        None => Ok(()),
    }
}

fn file_line(at: &Path, bytes: &[u8]) -> Result<String, CheckError> {
    let mode = at.symlink_metadata().map_err(io)?.permissions().mode() & 0o777;
    Ok(format!("file {mode:o} {}", sha256_hex(bytes)))
}

/// True when the commit has a lock file, or names no package at all.
fn has_fixed_packages(root: &Path) -> bool {
    if git::is_project_file(root, "bun.lock") || !root.join("package.json").exists() {
        return true;
    }
    git::project_text(root, "package.json")
        .and_then(|text| plain::object(&text).ok())
        .is_some_and(|manifest| {
            !PACKAGE_LISTS
                .iter()
                .any(|list| manifest.contains_key(*list))
        })
}

fn replaced(text: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((first, tail)) = rest.split_first() {
        if let Some(after) = rest.strip_prefix(from) {
            out.extend_from_slice(to);
            rest = after;
        } else {
            out.push(*first);
            rest = tail;
        }
    }
    out
}

/// The folder below `root`, with no link on the way.
fn plain_folder(root: &Path, relative: &str, make: bool) -> Result<PathBuf, CheckError> {
    let mut at = root.to_owned();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        at.push(part);
        match at.symlink_metadata() {
            Ok(found) if found.is_dir() => {}
            Err(error) if make && error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&at).map_err(io)?;
            }
            _ => {
                return Err(CheckError(format!(
                    "{relative} is not a folder without links."
                )));
            }
        }
    }
    Ok(at)
}

fn copy(
    from: &Path,
    [first, second]: [&Path; 2],
    name: &str,
    told: &mut Vec<String>,
) -> Result<(), CheckError> {
    let refuse = |why: &str| CheckError(format!("--data {name} {why}"));
    let found = from
        .symlink_metadata()
        .map_err(|error| refuse(&format!("cannot be read: {error}")))?;
    if found.is_dir() {
        for to in [first, second] {
            fs::create_dir(to).map_err(io)?;
        }
        told.push(format!("folder {name}"));
        let mut names = Vec::new();
        for entry in fs::read_dir(from).map_err(io)? {
            names.push(entry.map_err(io)?.file_name());
        }
        names.sort();
        for part in names {
            let text = part
                .to_str()
                .ok_or_else(|| refuse("holds a name that is not UTF-8 text"))?;
            copy(
                &from.join(text),
                [&first.join(text), &second.join(text)],
                &format!("{name}/{text}"),
                told,
            )?;
        }
        return Ok(());
    }
    if !found.is_file() {
        return Err(refuse("is not a regular file or a folder."));
    }
    fs::copy(from, first).map_err(io)?;
    fs::copy(first, second).map_err(io)?;
    let bytes = fs::read(first).map_err(io)?;
    if name.rsplit('/').next() == Some(BUN_SETTINGS) {
        refuse_open_install(name, Some(bytes.clone()))?;
    }
    told.push(format!("{} {name}", file_line(first, &bytes)?));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn a_claimed_port_goes_to_no_other_run_before_its_app_listens() -> Result<(), CheckError> {
        let is_done = std::sync::atomic::AtomicBool::new(false);
        let order = std::sync::atomic::Ordering::Relaxed;
        std::thread::scope(|scope| {
            // A program that starts at the moment of a claim takes a copy of each open socket.
            for _ in 0..4 {
                scope.spawn(|| {
                    while !is_done.load(order) {
                        Command::new("true").status().ok();
                    }
                });
            }
            let bound = (0..200).try_fold(Vec::new(), |mut claims, _| {
                let port = Port::claim()?;
                assert!(Port::RANGE.contains(&port.number));
                TcpListener::bind((Ipv4Addr::LOCALHOST, port.number)).map_err(io)?;
                claims.push(port);
                Ok(claims)
            });
            is_done.store(true, order);
            let numbers = |ports: &Vec<Port>| {
                let numbers = ports.iter().map(|port| port.number);
                numbers.collect::<std::collections::BTreeSet<u16>>().len()
            };
            bound.map(|ports| assert_eq!(numbers(&ports), 200))
        })
    }
}
