mod program_file;
mod scratch;

use program_file::program_file;
use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

type Tested = Result<(), Box<dyn Error>>;

const PROGRAM: &str = "#!/bin/sh\necho 'hard-eng 1.2.3'\n";
const ADDRESS: &str = "https://example.invalid/builds";
const ARCHIVE: &str = "hard-eng-1.2.3-linux-x64.gz";

const CURL: &str = r#"#!/bin/sh
echo "$*" >> "$CALLS"
for word in "$@"; do
    [ "$before" = --output ] && cp "$SERVED" "$word"
    before=$word
done
exit "${CURL_EXIT:-0}"
"#;

struct World {
    dir: PathBuf,
}

struct Ran {
    code: Option<i32>,
    err: String,
}

impl World {
    /// A packed build, a stand-in for `uname` that always names Linux on x86_64, and one for `curl`.
    fn new(name: &str) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let bin = dir.join("bin");
        fs::create_dir(&bin)?;
        program_file(&bin.join("curl"), CURL)?;
        program_file(
            &bin.join("uname"),
            "#!/bin/sh\n[ \"$1\" = -s ] && echo \"${SYSTEM:-Linux}\" || echo x86_64\n",
        )?;
        program_file(&dir.join("built"), PROGRAM)?;
        let world = World { dir };
        let packed = world.run("pack.sh", &["built", "linux-x64", ADDRESS, "out"], &[])?;
        assert_eq!((packed.code, packed.err.as_str()), (Some(0), ""));
        Ok(world)
    }

    fn run(
        &self,
        script: &str,
        words: &[&str],
        more: &[(&str, &str)],
    ) -> Result<Ran, Box<dyn Error>> {
        let path = std::env::var_os("PATH").ok_or("missing PATH")?;
        let dirs = std::iter::once(self.dir.join("bin")).chain(std::env::split_paths(&path));
        let release = Path::new(env!("CARGO_MANIFEST_DIR")).join("release");
        let out = Command::new("sh")
            .arg(release.join(script))
            .args(words)
            .current_dir(&self.dir)
            .env("PATH", std::env::join_paths(dirs)?)
            .env("CALLS", self.dir.join("calls"))
            .env("SERVED", self.archive())
            .envs(more.iter().copied())
            .output()?;
        Ok(Ran {
            code: out.status.code(),
            err: String::from_utf8(out.stderr)?,
        })
    }

    fn archive(&self) -> PathBuf {
        self.dir.join("out").join(ARCHIVE)
    }

    fn lock(&self) -> PathBuf {
        self.dir.join("out/hard-eng-linux-x64.lock")
    }

    fn fetch(&self) -> Result<Ran, Box<dyn Error>> {
        self.run(
            "fetch.sh",
            &["out/hard-eng-linux-x64.lock", "tools/hard-eng"],
            &[],
        )
    }

    fn installed(&self) -> PathBuf {
        self.dir.join("tools/hard-eng")
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default()
    }

    /// The refusal names its reason, the program that stood there keeps its bytes, and no work folder stays.
    fn refused(&self, ran: &Ran, reason: &str) -> Tested {
        assert_eq!(ran.code, Some(1), "{}", ran.err);
        assert!(ran.err.contains(reason), "{}", ran.err);
        assert_eq!(fs::read_to_string(self.installed())?, "older");
        assert_eq!(fs::read_dir(self.dir.join("tools"))?.count(), 1);
        Ok(())
    }

    fn older(&self) -> Tested {
        fs::create_dir_all(self.dir.join("tools"))?;
        program_file(&self.installed(), "older")
    }
}

#[test]
fn the_packed_program_is_fetched_once_and_then_answered_from_its_place() -> Tested {
    let world = World::new("release-fetched")?;
    world.older()?;
    let first = world.fetch()?;
    assert_eq!((first.code, first.err.as_str()), (Some(0), ""));
    assert_eq!(fs::read_to_string(world.installed())?, PROGRAM);
    assert_eq!(
        fs::metadata(world.installed())?.permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(fs::read_dir(world.dir.join("tools"))?.count(), 1);
    let calls = world.calls();
    assert_eq!(calls.lines().count(), 1);
    assert!(calls.starts_with("-q --fail "), "{calls}");
    assert!(calls.contains(" --location --proto =https --proto-redir =https"));
    assert!(calls.trim_end().ends_with(&format!("{ADDRESS}/{ARCHIVE}")));
    assert_eq!(world.fetch()?.code, Some(0));
    assert_eq!(world.calls(), calls);
    Ok(())
}

#[test]
fn a_changed_byte_in_the_archive_is_refused() -> Tested {
    let world = World::new("release-changed-byte")?;
    world.older()?;
    let whole = fs::read(world.archive())?;
    for place in [0, whole.len() / 2, whole.len() - 1] {
        let mut changed = whole.clone();
        changed[place] ^= 1;
        fs::write(world.archive(), &changed)?;
        world.refused(&world.fetch()?, "the archive has SHA-256")?;
    }
    fs::write(world.archive(), &whole[..whole.len() - 1])?;
    world.refused(&world.fetch()?, "the archive has SHA-256")
}

#[test]
fn an_archive_with_another_program_than_the_lock_names_is_refused() -> Tested {
    let world = World::new("release-other-program")?;
    world.older()?;
    let lock = fs::read_to_string(world.lock())?;
    let program = lock.split(' ').nth(3).ok_or("no program hash")?;
    fs::write(world.lock(), lock.replace(program, &"0".repeat(64)))?;
    world.refused(&world.fetch()?, "the program in the archive has SHA-256")
}

#[test]
fn a_failed_download_is_refused_even_when_its_bytes_are_right() -> Tested {
    let world = World::new("release-failed-download")?;
    world.older()?;
    let ran = world.run(
        "fetch.sh",
        &["out/hard-eng-linux-x64.lock", "tools/hard-eng"],
        &[("CURL_EXIT", "22")],
    )?;
    world.refused(&ran, "the download of https://example.invalid/")
}

#[test]
fn a_lock_that_is_not_fully_understood_is_refused_before_any_download() -> Tested {
    let world = World::new("release-lock")?;
    world.older()?;
    let good = fs::read_to_string(world.lock())?;
    let line = good.lines().nth(1).ok_or("no line")?;
    let other = line.replace("linux-x64", "darwin-arm64");
    let cases = [
        (String::new(), "the first line"),
        (
            good.replace("hard-eng-lock 1", "hard-eng-lock 2"),
            "the first line",
        ),
        ("hard-eng-lock 1\n".to_owned(), "has no line for linux-x64"),
        (format!("{good}{line}\n"), "has two lines for linux-x64"),
        (format!("{good}{line}"), "has two lines for linux-x64"),
        (
            format!("{good}{other}\n{other}\n"),
            "has two lines for darwin-arm64",
        ),
        (
            format!("{good}{}\n", other.replace("darwin", "Darwin")),
            "names 'Darwin-arm64'",
        ),
        (good.replace("linux-x64 ", "linux-x64\t"), "holds a tab"),
        (good.replace(".gz\n", ".gz\r\n"), "holds a tab"),
        (good.replace("https://", "http://"), "is not https"),
        (good.replace("https://", "file://"), "is not https"),
        (format!("{} more\n", good.trim_end()), "a line of"),
        (format!("{good}\n"), "names ''"),
        (good.replace(" https", "0 https"), "a line of"),
        (good.replace("linux-x64 ", "linux-x64 G"), "a line of"),
    ];
    for (text, reason) in cases {
        fs::write(world.lock(), text)?;
        world.refused(&world.fetch()?, reason)?;
    }
    assert_eq!(world.calls(), "");
    Ok(())
}

#[test]
fn a_system_without_a_build_is_refused_by_name() -> Tested {
    let world = World::new("release-system")?;
    world.older()?;
    let ran = world.run(
        "fetch.sh",
        &["out/hard-eng-linux-x64.lock", "tools/hard-eng"],
        &[("SYSTEM", "FreeBSD")],
    )?;
    world.refused(&ran, "there is no build for FreeBSD x86_64")
}

#[test]
fn a_link_or_a_folder_in_the_place_of_the_program_is_refused() -> Tested {
    let world = World::new("release-place")?;
    fs::create_dir(world.dir.join("tools"))?;
    symlink(world.dir.join("built"), world.installed())?;
    let ran = world.fetch()?;
    assert_eq!(ran.code, Some(1));
    assert!(ran.err.contains("is a link or no file"), "{}", ran.err);
    fs::remove_file(world.installed())?;
    fs::create_dir(world.installed())?;
    assert_eq!(world.fetch()?.code, Some(1));
    assert_eq!(fs::read_dir(world.installed())?.count(), 0);
    Ok(())
}

#[test]
fn a_named_archive_is_checked_the_same_way_and_needs_no_download() -> Tested {
    let world = World::new("release-named-archive")?;
    world.older()?;
    let words = ["out/hard-eng-linux-x64.lock", "tools/hard-eng", "given.gz"];
    let mut bytes = fs::read(world.archive())?;
    fs::write(world.dir.join("given.gz"), &bytes)?;
    bytes[20] ^= 1;
    fs::write(world.dir.join("bad.gz"), &bytes)?;
    let bad = world.run("fetch.sh", &[words[0], words[1], "bad.gz"], &[])?;
    world.refused(&bad, "the archive has SHA-256")?;
    let empty = world.run("fetch.sh", &[words[0], words[1], ""], &[])?;
    assert_eq!(empty.code, Some(1), "{}", empty.err);
    assert_eq!(world.run("fetch.sh", &words, &[])?.code, Some(0));
    assert_eq!(fs::read_to_string(world.installed())?, PROGRAM);
    assert_eq!(world.calls(), "");
    Ok(())
}

#[test]
fn packing_the_same_program_twice_gives_the_same_bytes() -> Tested {
    let world = World::new("release-same-bytes")?;
    let first = (fs::read(world.archive())?, fs::read(world.lock())?);
    program_file(&world.dir.join("again"), PROGRAM)?;
    let ran = world.run("pack.sh", &["again", "linux-x64", ADDRESS, "out"], &[])?;
    assert_eq!(ran.code, Some(0));
    assert_eq!(first, (fs::read(world.archive())?, fs::read(world.lock())?));
    Ok(())
}

#[test]
fn a_program_that_does_not_name_its_version_is_not_packed() -> Tested {
    let world = World::new("release-no-version")?;
    for said in ["hard-eng", "other 1.2.3", "hard-eng 1.2.3/../x"] {
        program_file(
            &world.dir.join("odd"),
            &format!("#!/bin/sh\necho '{said}'\n"),
        )?;
        let ran = world.run("pack.sh", &["odd", "linux-x64", ADDRESS, "odd-out"], &[])?;
        assert_eq!(ran.code, Some(1), "{said}");
        assert!(!world.dir.join("odd-out").exists());
    }
    Ok(())
}

#[test]
fn a_lock_that_fetch_would_refuse_is_never_written() -> Tested {
    let world = World::new("release-bad-pack")?;
    let cases = [
        ("Linux-x64", ADDRESS, "there is no platform"),
        ("linux-x64", "http://example.invalid", "is not https"),
        ("linux-x64", "", "is not https"),
        (
            "linux-x64",
            "https://example.invalid/a b",
            "holds a character",
        ),
    ];
    for (platform, address, reason) in cases {
        let ran = world.run("pack.sh", &["built", platform, address, "bad-out"], &[])?;
        assert_eq!(ran.code, Some(1), "{}", ran.err);
        assert!(ran.err.contains(reason), "{}", ran.err);
    }
    for (tool, reason) in [
        ("gzip", "does not hold the program"),
        ("sha256sum", "the SHA-256 cannot be made"),
    ] {
        let stand_in = world.dir.join("bin").join(tool);
        program_file(&stand_in, "#!/bin/sh\nexit 0\n")?;
        let ran = world.run("pack.sh", &["built", "linux-x64", ADDRESS, "bad-out"], &[])?;
        assert_eq!(ran.code, Some(1), "{tool}");
        assert!(ran.err.contains(reason), "{}", ran.err);
        fs::remove_file(stand_in)?;
    }
    assert!(!world.dir.join("bad-out/hard-eng-linux-x64.lock").exists());
    Ok(())
}

fn both(name: &str) -> Result<World, Box<dyn Error>> {
    let world = World::new(name)?;
    let address = format!("{ADDRESS}/hard-eng-1.2.3");
    for platform in ["linux-x64", "darwin-arm64"] {
        let ran = world.run("pack.sh", &["built", platform, &address, "both"], &[])?;
        assert_eq!((ran.code, ran.err.as_str()), (Some(0), ""));
    }
    Ok(world)
}

#[test]
fn one_lock_for_both_platforms_is_joined_and_fetched_from() -> Tested {
    let world = both("release-join")?;
    let ran = world.run("join.sh", &["hard-eng-1.2.3", "both"], &[])?;
    assert_eq!((ran.code, ran.err.as_str()), (Some(0), ""));
    let lock = fs::read_to_string(world.dir.join("both/hard-eng.lock"))?;
    let starts: Vec<_> = lock.lines().filter_map(|l| l.split(' ').next()).collect();
    assert_eq!(starts, ["hard-eng-lock", "darwin-arm64", "linux-x64"]);
    let words = ["both/hard-eng.lock", "tools/hard-eng"];
    assert_eq!(world.run("fetch.sh", &words, &[])?.code, Some(0));
    assert_eq!(fs::read_to_string(world.installed())?, PROGRAM);
    assert!(world.calls().trim_end().ends_with(&format!(
        "{ADDRESS}/hard-eng-1.2.3/hard-eng-1.2.3-linux-x64.gz"
    )));
    Ok(())
}

#[test]
fn a_release_that_is_not_whole_is_never_joined() -> Tested {
    let world = both("release-not-whole")?;
    let folder = world.dir.join("both");
    let refused = |tag: &str, reason: &str| -> Tested {
        let ran = world.run("join.sh", &[tag, "both"], &[])?;
        assert_eq!(ran.code, Some(1), "{tag}: {}", ran.err);
        assert!(ran.err.contains(reason), "{}", ran.err);
        assert!(!folder.join("hard-eng.lock").exists());
        Ok(())
    };
    refused("hard-eng-1.2.4", "does not name")?;
    refused("hard-eng-0.0.0", "is no version to release")?;
    refused("v1.2.3", "is no version to release")?;
    refused("hard-eng-1.2.3/../x", "is no version to release")?;

    let mac = folder.join("hard-eng-darwin-arm64.lock");
    let line = fs::read_to_string(&mac)?;
    fs::write(&mac, line.replace("darwin-arm64 ", "linux-x64 "))?;
    refused("hard-eng-1.2.3", "does not name")?;
    fs::write(
        &mac,
        format!("{line}{}", line.replace("hard-eng-lock 1\n", "")),
    )?;
    refused("hard-eng-1.2.3", "does not name")?;
    fs::remove_file(&mac)?;
    refused("hard-eng-1.2.3", "there is no")?;
    fs::write(&mac, &line)?;

    let archive = folder.join("hard-eng-1.2.3-darwin-arm64.gz");
    let whole = fs::read(&archive)?;
    let mut changed = whole.clone();
    changed[whole.len() / 2] ^= 1;
    fs::write(&archive, changed)?;
    refused("hard-eng-1.2.3", "has SHA-256")?;
    fs::write(&archive, &whole)?;
    let hashes: Vec<_> = line.split(' ').skip(2).take(2).collect();
    let [of_archive, of_program] = hashes[..] else {
        return Err("no two hashes".into());
    };
    let zeros = "0".repeat(64);
    for (from, to, reason) in [
        (
            of_archive,
            zeros.as_str(),
            "/hard-eng-1.2.3-darwin-arm64.gz has SHA-256",
        ),
        (of_program, zeros.as_str(), "the program in "),
        ("lock 1", "lock 2", "does not name"),
        ("https://", "http://", "does not name"),
        ("/builds/", "/bui lds/", "does not name"),
        ("example.invalid", "other.invalid", "another place"),
    ] {
        assert!(line.contains(from), "{from}");
        fs::write(&mac, line.replacen(from, to, 1))?;
        refused("hard-eng-1.2.3", reason)?;
    }
    fs::write(&mac, &line)?;
    let join = || world.run("join.sh", &["hard-eng-1.2.3", "both"], &[]);
    assert_eq!(join()?.code, Some(0));
    fs::remove_file(&mac)?;
    refused("hard-eng-1.2.3", "there is no")
}

#[test]
fn each_package_of_the_program_brings_its_license_text() -> Tested {
    let dir = scratch::scratch("release-licenses")?;
    let bin = dir.join("bin");
    fs::create_dir(&bin)?;
    program_file(&bin.join("cargo"), "#!/bin/sh\ncat packages.json\n")?;
    program_file(&bin.join("rustc"), "#!/bin/sh\necho rust\n")?;
    let library = dir.join("rust/share/doc/rust");
    fs::create_dir_all(&library)?;
    let library = library.join("COPYRIGHT-library.html");
    for (name, file) in [("one", "LICENSE-MIT"), ("two", "Cargo.toml")] {
        fs::create_dir(dir.join(name))?;
        fs::write(dir.join(name).join(file), format!("text of {name}\n"))?;
    }
    let package = |name: &str, license: &str, source: &str| {
        let manifest = dir.join(name).join("Cargo.toml");
        format!(
            r#"{{"name":"{name}","version":"1.0.0","license":"{license}","repository":null,"authors":["Ann"],"source":{source},"manifest_path":"{}"}}"#,
            manifest.to_str().unwrap_or_default()
        )
    };
    let write = |of_two: &str| -> Result<(Option<i32>, String), Box<dyn Error>> {
        let all = [
            package("one", "Apache-2.0", "\"registry\""),
            package("two", of_two, "\"registry\""),
            package("own", "", "null"),
        ];
        let all = format!("{{\"packages\":[{}]}}", all.join(","));
        fs::write(dir.join("packages.json"), all)?;
        let path = std::env::var_os("PATH").ok_or("missing PATH")?;
        let dirs = std::iter::once(bin.clone()).chain(std::env::split_paths(&path));
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("release/licenses.sh");
        let out = Command::new("sh")
            .arg(script)
            .arg("all.txt")
            .current_dir(&dir)
            .env("PATH", std::env::join_paths(dirs)?)
            .output()?;
        Ok((out.status.code(), String::from_utf8(out.stderr)?))
    };
    let (code, said) = write("ISC")?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("two 1.0.0 holds no license text"), "{said}");
    assert!(!dir.join("all.txt").exists());
    let (code, said) = write("MIT")?;
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("holds no license text at"), "{said}");
    assert!(!dir.join("all.txt").exists());
    fs::write(&library, "<p>Its &lt;people&#62; &amp; you</p>\n")?;
    assert_eq!(write("MIT")?, (Some(0), String::new()));
    let all = fs::read_to_string(dir.join("all.txt"))?;
    for part in [
        "==== one 1.0.0",
        "text of one",
        "==== two 1.0.0",
        "Copyright (c) Ann",
        "\nIts <people> & you\n",
    ] {
        assert!(all.contains(part), "{part}: {all}");
    }
    assert!(!all.contains("own"), "{all}");
    Ok(())
}

/// The shell that a tracked file names in its first line, or `sh` for a `.sh` file that names none. On a Mac `sh` and
/// `/bin/bash` are an old bash, and a newer one may stand first in the path.
fn shell_of(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let first = bytes
        .split(|byte| *byte == b'\n')
        .next()
        .unwrap_or_default();
    let Some(line) = first.strip_prefix(b"#!") else {
        return name.ends_with(".sh").then_some("sh");
    };
    let line = std::str::from_utf8(line).ok()?;
    let mut words = line.split_whitespace();
    let mut program = words.next()?.rsplit('/').next()?;
    if program == "env" {
        program = words.next()?;
    }
    match program {
        "sh" => Some("sh"),
        "bash" if cfg!(target_os = "macos") => Some("/bin/bash"),
        "bash" => Some("bash"),
        _ => None,
    }
}

/// Each shell script of the repository parses with the shell that its first line names. On a Mac that is an old bash,
/// which reads a `case` inside `$(...)` only when each pattern starts with `(`.
#[test]
fn every_shell_script_parses_with_the_shell_of_this_machine() -> Tested {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let listed = hard_eng::work::tool_command(Path::new("git"), root)
        .args(["ls-files", "-z"])
        .output()?;
    assert!(listed.status.success(), "{listed:?}");
    let listed = String::from_utf8(listed.stdout)?;
    let mut read = Vec::new();
    let mut broken = Vec::new();
    for name in listed.split('\0').filter(|name| !name.is_empty()) {
        let path = root.join(name);
        if !path.is_file() {
            continue;
        }
        let Some(shell) = shell_of(name, &fs::read(&path)?) else {
            continue;
        };
        read.push(name);
        let parsed = Command::new(shell)
            .arg("-n")
            .arg(name)
            .current_dir(root)
            .output()?;
        if !parsed.status.success() {
            broken.push(format!("{name}: {parsed:?}"));
        }
    }
    assert!(
        read.contains(&"gate.sh") && read.contains(&"tests/scanners/dart-decimate"),
        "{read:?}"
    );
    assert!(broken.is_empty(), "{broken:#?}");
    Ok(())
}

/// #2101: the draft reads the whole list of ci.yml runs, because the host's filter of success can leave out the passing branch run.
#[test]
fn the_draft_needs_a_passing_push_run_of_ci_on_main_for_its_commit() -> Tested {
    let dir = scratch::scratch("release-green")?;
    let commit = "a".repeat(40);
    let run = |path: &str, sha: &str, event: &str, branch: &str, status: &str, end: &str| {
        format!(
            r#"{{"path":".github/workflows/{path}","head_sha":"{sha}","event":"{event}","head_branch":"{branch}","status":"{status}","conclusion":{end}}}"#
        )
    };
    let build = run(
        "build.yml",
        &commit,
        "push",
        "main",
        "completed",
        r#""success""#,
    );
    let passed = run(
        "ci.yml",
        &commit,
        "push",
        "main",
        "completed",
        r#""success""#,
    );
    let judged = |runs: &[&str]| -> Result<Option<i32>, Box<dyn Error>> {
        let file = dir.join("runs.json");
        fs::write(
            &file,
            format!(r#"{{"workflow_runs":[{}]}}"#, runs.join(",")),
        )?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("release/green.sh");
        let out = Command::new("sh")
            .arg(script)
            .arg(&commit)
            .arg(&file)
            .output()?;
        Ok(out.status.code())
    };
    assert_eq!(judged(&[&build, &passed])?, Some(0));
    let other = "b".repeat(40);
    let blocked = [
        String::new(),
        run(
            "ci.yml",
            &commit,
            "push",
            "main",
            "completed",
            r#""failure""#,
        ),
        run("ci.yml", &commit, "push", "main", "in_progress", "null"),
        run(
            "ci.yml",
            &commit,
            "push",
            "main",
            "completed",
            r#""cancelled""#,
        ),
        run(
            "ci.yml",
            &other,
            "push",
            "main",
            "completed",
            r#""success""#,
        ),
        run(
            "ci.yml",
            &commit,
            "pull_request",
            "main",
            "completed",
            r#""success""#,
        ),
        run(
            "ci.yml",
            &commit,
            "push",
            "task",
            "completed",
            r#""success""#,
        ),
    ];
    for one in &blocked {
        let runs: Vec<&str> = [build.as_str(), one.as_str()]
            .into_iter()
            .filter(|run| !run.is_empty())
            .collect();
        assert_eq!(judged(&runs)?, Some(1), "{one}");
    }
    Ok(())
}
