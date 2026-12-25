use super::scratch::scratch;
use super::ws::command;
use hard_eng::versions::store::{Copy, Stored, read};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub type Fine = Result<(), Box<dyn Error>>;

pub const DAY: u64 = 86_400;
/// 24 December 2026, 15:30 UTC, and the start of that day.
pub const READ: u64 = 1_798_126_200;
pub const MIDNIGHT: u64 = READ - READ % DAY;

/// The known fault of `a` in each project.
pub const FAULTS: &str = "a@1.0.0 X CWE-1\n";

/// Stands in for the pinned Bun. It answers from the files in `answers`, notes each name in
/// `asked`, and how many run at once in `at-once`. A question about a made-up name `registry`
/// goes to the proxy, as from Bun, with the host in the file `host`.
const BUN: &str = r#"#!/bin/bash
here=$(dirname "$0")
case "$2" in registry | @*/registry)
    at=${HTTPS_PROXY#http://}
    exec 3<> "/dev/tcp/${at%:*}/${at#*:}"
    printf 'CONNECT %s HTTP/1.1\r\n\r\n' "$(cat "$here/host")" >&3
    exit 1
    ;;
esac
echo "$*" >> "$here/asked"
mkdir -p "$here/running/$$"
ls "$here/running" | wc -l >> "$here/at-once"
sleep 0.02
rmdir "$here/running/$$"
answer="$here/answers/${2//\//+}"
[ -f "$answer.runs" ] && . "$answer.runs"
[ -f "$answer.fails" ] && { cat "$answer.fails" >&2; exit 1; }
cat "$answer"
"#;

pub struct Ground {
    pub root: PathBuf,
    pub tools: PathBuf,
    pub xdg: PathBuf,
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.escape_ascii().to_string())
}

/// All that a run said.
pub fn said(out: &Output) -> String {
    text(&out.stdout) + &text(&out.stderr)
}

fn write(path: &Path, text: &str) -> Fine {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(fs::write(path, text)?)
}

/// The time as a registry writes it, by the calendar of the years 1970 and later.
pub fn stamp(at: u64) -> String {
    let days = at / DAY + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let part = (5 * rest + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let day = rest - (153 * part + 2) / 5 + 1;
    let (hour, minute, second) = (at / 3600 % 24, at / 60 % 60, at % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.000Z")
}

/// A `bun.lock` with one workspace at the root and these entries: key, id and address.
pub fn lock(manifest: &Value, entries: &[(&str, &str, &str)]) -> String {
    let mut root = json!({ "name": "root" });
    for section in ["dependencies", "devDependencies"] {
        if let Some(table) = manifest.get(section) {
            root[section] = table.clone();
        }
    }
    lock_of(json!({ "": root }), json!({}), entries)
}

/// As `lock`, with these workspaces and these further tables.
pub fn lock_of(spaces: Value, further: Value, entries: &[(&str, &str, &str)]) -> String {
    let mut lock = json!({ "lockfileVersion": 1, "workspaces": spaces });
    for (name, table) in further.as_object().into_iter().flatten() {
        lock[name] = table.clone();
    }
    let entry = |(key, id, address): &(&str, &str, &str)| {
        let value = if id.contains("@workspace:") || id.contains("@github:") {
            json!([id])
        } else {
            json!([id, address, {}, format!("sha512-{id}")])
        };
        ((*key).to_owned(), value)
    };
    lock["packages"] = Value::Object(entries.iter().map(entry).collect());
    format!("{lock:#}\n")
}

pub fn ground(name: &str) -> Result<Ground, Box<dyn Error>> {
    let top = scratch(&format!("versions-{name}"))?;
    let ground = Ground {
        root: top.join("project"),
        tools: top.join("tools"),
        xdg: top.join("data"),
    };
    ground.executable(&ground.tools.join("bun"), BUN)?;
    fs::create_dir_all(ground.tools.join("answers"))?;
    fs::write(ground.tools.join("host"), "registry.npmjs.org:443")?;
    symlink(
        Path::new(command::SCANNERS.1).join("osv-scanner"),
        ground.tools.join("osv-scanner"),
    )?;
    fs::create_dir_all(&ground.root)?;
    ground.git(&["init", "-q", "-b", "main"])?;
    ground.list(FAULTS, 0)?;
    Ok(ground)
}

/// A project of one package file with these dependencies, and their versions in the lock.
pub fn project(name: &str, held: &[(&str, &str)]) -> Result<Ground, Box<dyn Error>> {
    let ground = ground(name)?;
    ground.holds(held)?;
    ground.commit("base")?;
    Ok(ground)
}

impl Ground {
    pub fn executable(&self, file: &Path, text: &str) -> Fine {
        write(file, text)?;
        Ok(fs::set_permissions(
            file,
            fs::Permissions::from_mode(0o755),
        )?)
    }

    pub fn write(&self, file: &str, text: &str) -> Fine {
        write(&self.root.join(file), text)
    }

    pub fn holds(&self, held: &[(&str, &str)]) -> Fine {
        let table: serde_json::Map<String, Value> = held
            .iter()
            .map(|(name, version)| ((*name).to_owned(), json!(format!("^{version}"))))
            .collect();
        let manifest = json!({ "name": "root", "dependencies": table });
        let ids: Vec<(String, String)> = held
            .iter()
            .map(|(name, version)| ((*name).to_owned(), format!("{name}@{version}")))
            .collect();
        let entries: Vec<(&str, &str, &str)> = ids
            .iter()
            .map(|(key, id)| (key.as_str(), id.as_str(), ""))
            .collect();
        self.write("package.json", &format!("{manifest:#}\n"))?;
        self.write("bun.lock", &lock(&manifest, &entries))
    }

    pub fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = hard_eng::work::tool_command(Path::new("git"), &self.root)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(format!("git {args:?}: {}", text(&out.stderr)).into());
        }
        Ok(text(&out.stdout).trim().to_owned())
    }

    pub fn commit(&self, message: &str) -> Result<String, Box<dyn Error>> {
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--allow-empty", "-m", message])?;
        self.git(&["rev-parse", "HEAD"])
    }

    /// What the registry says about a package: the latest version and each release with its time.
    pub fn answers(&self, name: &str, latest: &str, releases: &[(&str, u64)]) -> Fine {
        let versions: Vec<&str> = releases.iter().map(|(version, _)| *version).collect();
        let time: serde_json::Map<String, Value> = releases
            .iter()
            .map(|(version, at)| ((*version).to_owned(), json!(stamp(*at))))
            .collect();
        let answer = json!({
            "name": name,
            "version": latest,
            "versions": versions,
            "dist-tags": { "latest": latest },
            "time": time,
        });
        self.answer(name, &answer.to_string())
    }

    pub fn answer(&self, name: &str, text: &str) -> Fine {
        write(
            &self.tools.join("answers").join(name.replace('/', "+")),
            text,
        )
    }

    pub fn fails(&self, name: &str, words: &str) -> Fine {
        self.answer(&format!("{name}.fails"), words)
    }

    /// Stores a list of known faults of that age in seconds at the time `READ`.
    pub fn list(&self, faults: &str, age: u64) -> Fine {
        self.list_of(faults, READ - age)
    }

    pub fn list_of(&self, faults: &str, confirmed: u64) -> Fine {
        let list = self.xdg.join("hard-eng/advisories");
        let record = json!({
            "sha256": hard_eng::tools::sha256_hex(faults.as_bytes()),
            "confirmed": confirmed,
        });
        write(&list.join("osv-scalibr/npm/all.zip"), faults)?;
        write(&list.join("npm.json"), &record.to_string())
    }

    pub fn command(&self, words: &[&str], now: u64) -> Result<Command, Box<dyn Error>> {
        let mut program = command::program()?;
        program
            .arg("versions")
            .args(words)
            .env("XDG_DATA_HOME", &self.xdg)
            .env("HOME", &self.tools)
            .env(command::SCANNERS.0, &self.tools)
            .env("HARD_ENG_TEST_NOW", now.to_string())
            .current_dir(&self.root);
        Ok(program)
    }

    pub fn run(&self, words: &[&str], now: u64) -> Result<Output, Box<dyn Error>> {
        Ok(self.command(words, now)?.output()?)
    }

    pub fn refresh(&self) -> Result<Output, Box<dyn Error>> {
        self.run(&["refresh"], READ)
    }

    pub fn stored(&self) -> Result<Copy, Box<dyn Error>> {
        let folder = self.xdg.join("hard-eng/versions");
        let mut files = fs::read_dir(&folder)?;
        let file = files.next().ok_or("no copy is stored")??;
        match read(&file.path()) {
            Stored::Copy(copy) => Ok(copy),
            other => Err(format!("{other:?}").into()),
        }
    }

    /// The names that Bun was asked for, in order.
    pub fn asked(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let Ok(lines) = fs::read_to_string(self.tools.join("asked")) else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for line in lines.lines() {
            let name = line
                .strip_prefix("info ")
                .and_then(|rest| rest.strip_suffix(" --json --no-cache"));
            names.push(name.ok_or_else(|| line.to_owned())?.to_owned());
        }
        names.sort();
        Ok(names)
    }
}
