mod scratch;

use hard_eng::tools::{
    Artifact, Fetch, Hop, Lock, Part, Refused, Tool, ToolsError, binary_path, content_hash,
    data_dir, embedded_lock, follow, install, install_all, parse_lock, sha256_hex, tried,
};
use scratch::scratch;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

const PLATFORM: &str = "linux-x64";
const MEMBER: &str = "pack/tool-bin";

struct FileSource {
    files: BTreeMap<String, PathBuf>,
    calls: Cell<usize>,
}

impl Fetch for FileSource {
    fn get(&self, url: &str) -> Result<Vec<u8>, ToolsError> {
        self.calls.set(self.calls.get() + 1);
        let path = self.files.get(url).ok_or_else(|| ToolsError::Fetch {
            url: url.to_owned(),
            reason: "no such source".into(),
        })?;
        fs::read(path).map_err(|error| ToolsError::Fetch {
            url: url.to_owned(),
            reason: error.to_string(),
        })
    }
}

fn zip_with(member: &str, content: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    writer.start_file(member, options)?;
    writer.write_all(content)?;
    Ok(writer.finish()?.into_inner())
}

fn content_of(files: &[(&str, &[u8])]) -> Result<String, Box<dyn Error>> {
    let dir = scratch(&format!("tools-content-{:?}", std::thread::current().id()))?;
    for (name, bytes) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, bytes)?;
    }
    Ok(content_hash(&dir)?)
}

fn single(content: &[u8]) -> Result<String, Box<dyn Error>> {
    content_of(&[("tool-bin", content)])
}

fn zip_with_files(files: &[(&str, &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in files {
        writer.start_file(*name, options)?;
        writer.write_all(content)?;
    }
    Ok(writer.finish()?.into_inner())
}

struct Case {
    data: PathBuf,
    source: PathBuf,
    lock: Lock,
    fetch: FileSource,
}

fn case(
    name: &str,
    archive: &[u8],
    sha256: &str,
    content_sha256: &str,
) -> Result<Case, Box<dyn Error>> {
    let root = scratch(name)?;
    let source = root.join("tool.zip");
    fs::write(&source, archive)?;
    let url = "https://downloads.example/tool-1.0.0.zip".to_owned();
    let artifact = Artifact {
        url: url.clone(),
        sha256: sha256.to_owned(),
        root: "pack/".into(),
        binary: "tool-bin".into(),
        content_sha256: content_sha256.to_owned(),
        bare: false,
        into: String::new(),
        more: Vec::new(),
        programs: Vec::new(),
    };
    let lock = Lock {
        schema: 1,
        tools: BTreeMap::from([(
            "tool".to_owned(),
            Tool {
                only: BTreeSet::new(),
                by_name: false,
                more: Vec::new(),
                version: "1.0.0".into(),
                platforms: BTreeMap::from([(PLATFORM.to_owned(), artifact)]),
            },
        )]),
    };
    let fetch = FileSource {
        files: BTreeMap::from([(url, source.clone())]),
        calls: Cell::new(0),
    };
    Ok(Case {
        data: root.join("data"),
        source,
        lock,
        fetch,
    })
}

fn good_case(name: &str) -> Result<Case, Box<dyn Error>> {
    let archive = zip_with(MEMBER, b"#!/bin/sh\necho tool\n")?;
    let sha = sha256_hex(&archive);
    case(name, &archive, &sha, &single(b"#!/bin/sh\necho tool\n")?)
}

fn tar_gz_with(
    member: &str,
    content: &[u8],
    kind: tar::EntryType,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_mode(0o755);
    if kind.is_symlink() {
        header.set_size(0);
        builder.append_link(&mut header, member, "/bin/sh")?;
    } else {
        header.set_size(content.len() as u64);
        builder.append_data(&mut header, member, content)?;
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&builder.into_inner()?)?;
    Ok(gz.finish()?)
}

fn retarget(mut case: Case, archive: &[u8], url: &str) -> Result<Case, Box<dyn Error>> {
    let source = case.source.with_file_name("tool.tar.gz");
    fs::write(&source, archive)?;
    let artifact = case
        .lock
        .tools
        .get_mut("tool")
        .and_then(|tool| tool.platforms.get_mut(PLATFORM))
        .ok_or("no entry")?;
    artifact.url = url.to_owned();
    artifact.sha256 = sha256_hex(archive);
    case.fetch.files = BTreeMap::from([(url.to_owned(), source.clone())]);
    case.source = source;
    Ok(case)
}

const TAR_URL: &str = "https://downloads.example/tool-1.0.0-linux.tar.gz";

fn tar_case(name: &str, kind: tar::EntryType) -> Result<Case, Box<dyn Error>> {
    let case = good_case(name)?;
    let archive = tar_gz_with(MEMBER, b"#!/bin/sh\necho tool\n", kind)?;
    retarget(case, &archive, TAR_URL)
}

fn entries(dir: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut names: Vec<String> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    Ok(names)
}

/// This process has just written the program. A start in a parallel test can hold the file open for a moment,
/// and until then the system does not start it: "Text file busy".
fn output_of(program: &Path) -> std::io::Result<std::process::Output> {
    let mut tries = 0;
    loop {
        match std::process::Command::new(program).output() {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 200 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            done => return done,
        }
    }
}

#[test]
fn a_right_file_installs_and_the_binary_runs() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-install")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(done.fresh);
    assert_eq!(
        done.path,
        case.data.join("tools/tool/1.0.0/tool-bin"),
        "the path follows the data folder layout"
    );
    assert_eq!(fs::read(&done.path)?, b"#!/bin/sh\necho tool\n");
    let output = output_of(&done.path)?;
    assert_eq!(String::from_utf8(output.stdout)?.trim(), "tool");
    assert_eq!(entries(&case.data.join("tools/tool"))?, vec!["1.0.0"]);
    assert_eq!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data)?,
        done.path
    );
    Ok(())
}

#[test]
fn bun_gets_a_bunx_beside_its_folder_and_a_changed_one_is_written_again()
-> Result<(), Box<dyn Error>> {
    let program: &[u8] = b"#!/bin/sh\necho \"$@\"\n";
    let archive = zip_with_files(&[("pack/bun", program)])?;
    let content = content_of(&[("bun", program)])?;
    let mut case = case("tools-bunx", &archive, &sha256_hex(&archive), &content)?;
    let mut tool = case.lock.tools.remove("tool").ok_or("no tool")?;
    for artifact in tool.platforms.values_mut() {
        artifact.binary = "bun".into();
    }
    case.lock.tools.insert("bun".into(), tool);
    let done = install(&case.lock, "bun", PLATFORM, &case.data, &case.fetch)?;
    let folder = done.path.parent().ok_or("no folder")?;
    let bunx = folder
        .with_file_name(format!("bin-{}", done.version))
        .join("bunx");
    // An earlier release hashes every file of the version folder.
    assert_eq!(content_hash(folder)?, content);
    let script = format!(
        "#!/bin/sh\nexec \"$(dirname \"$0\")/../{}/bun\" x \"$@\"\n",
        done.version
    );
    assert_eq!(fs::read_to_string(&bunx)?, script);
    let mut tries = 0;
    let output = loop {
        match std::process::Command::new(&bunx).arg("cowsay").output() {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 200 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            done => break done?,
        }
    };
    assert_eq!(String::from_utf8(output.stdout)?, "x cowsay\n");
    assert_eq!(
        binary_path(&case.lock, "bun", PLATFORM, &case.data)?,
        done.path
    );

    fs::remove_file(&bunx)?;
    let again = install(&case.lock, "bun", PLATFORM, &case.data, &case.fetch)?;
    assert!(
        !again.fresh && bunx.is_file(),
        "an earlier install gets it too"
    );
    fs::write(&bunx, "#!/bin/sh\necho other\n")?;
    install(&case.lock, "bun", PLATFORM, &case.data, &case.fetch)?;
    assert_eq!(fs::read_to_string(&bunx)?, script);

    // The folder goes on PATH, and a restored cache can have filled it.
    let folder = bunx.parent().ok_or("no folder")?;
    let names = |folder: &Path| -> Result<Vec<String>, Box<dyn Error>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(folder)? {
            let name = entry?.file_name().into_string();
            names.push(name.map_err(|_| "a name is not text")?);
        }
        names.sort();
        Ok(names)
    };
    for planted in ["git", "deeper/node"] {
        let planted = folder.join(planted);
        fs::create_dir_all(planted.parent().ok_or("no folder")?)?;
        fs::write(&planted, "#!/bin/sh\n")?;
    }
    fs::set_permissions(&bunx, fs::Permissions::from_mode(0o644))?;
    install(&case.lock, "bun", PLATFORM, &case.data, &case.fetch)?;
    assert_eq!(names(folder)?, ["bunx"], "a restored file goes");
    assert_eq!(fs::metadata(&bunx)?.permissions().mode() & 0o777, 0o755);

    let outside = case.data.join("outside");
    fs::rename(folder, &outside)?;
    fs::write(outside.join("git"), "#!/bin/sh\n")?;
    symlink(&outside, folder)?;
    install(&case.lock, "bun", PLATFORM, &case.data, &case.fetch)?;
    assert!(!fs::symlink_metadata(folder)?.is_symlink());
    assert_eq!(names(folder)?, ["bunx"]);
    assert_eq!(names(&outside)?, ["bunx", "git"], "the link goes alone");
    Ok(())
}

#[test]
fn a_file_with_a_wrong_checksum_is_refused_and_nothing_is_left_behind() -> Result<(), Box<dyn Error>>
{
    let archive = zip_with(MEMBER, b"changed content")?;
    let case = case(
        "tools-bad-sum",
        &archive,
        &"0".repeat(64),
        &sha256_hex(b"changed content"),
    )?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    match error {
        Some(ToolsError::BadChecksum {
            expected, actual, ..
        }) => {
            assert_eq!(expected, "0".repeat(64));
            assert_eq!(actual, sha256_hex(&archive));
        }
        other => return Err(format!("expected a checksum refusal, got {other:?}").into()),
    }
    assert!(entries(&case.data)?.is_empty());
    assert!(matches!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data),
        Err(ToolsError::NotInstalled { .. })
    ));
    Ok(())
}

#[test]
fn a_checksum_refusal_names_the_next_step() {
    let text = ToolsError::BadChecksum {
        url: "https://downloads.example/x.zip".into(),
        expected: "a".into(),
        actual: "b".into(),
    }
    .to_string();
    assert!(text.contains("hard-eng tools install"), "{text}");
    assert!(text.contains("tools.lock.json"), "{text}");
}

#[test]
fn a_second_install_starts_no_download() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-twice")?;
    let first = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(first.fresh);
    assert_eq!(case.fetch.calls.get(), 1);
    fs::remove_file(&case.source)?;
    let second = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(!second.fresh);
    assert_eq!(second.path, first.path);
    assert_eq!(case.fetch.calls.get(), 1);
    Ok(())
}

/// While this job downloads, another job on the machine installs the same tool.
struct Slower<'a>(&'a Case);

impl Fetch for Slower<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, ToolsError> {
        let other = self.0;
        install(&other.lock, "tool", PLATFORM, &other.data, &other.fetch)?;
        fs::File::open(other.data.join("tools/tool/1.0.0/tool-bin"))
            .and_then(|file| file.set_modified(std::time::UNIX_EPOCH))
            .map_err(|error| ToolsError::Io(error.to_string()))?;
        other.fetch.get(url)
    }
}

#[test]
fn a_slower_job_leaves_the_program_that_a_faster_job_already_runs() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-two-jobs")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &Slower(&case))?;
    let kept = fs::metadata(&done.path)?.modified()?;
    assert_eq!(kept, std::time::UNIX_EPOCH, "the program was replaced");
    let names = entries(&case.data.join("tools/tool"))?;
    assert_eq!(names, ["1.0.0"]);
    Ok(())
}

#[test]
fn a_changed_checksum_in_the_lock_replaces_the_old_install() -> Result<(), Box<dyn Error>> {
    let first = good_case("tools-replace")?;
    install(&first.lock, "tool", PLATFORM, &first.data, &first.fetch)?;

    let archive = zip_with(MEMBER, b"#!/bin/sh\necho second\n")?;
    let mut lock = first.lock.clone();
    let artifact = lock
        .tools
        .get_mut("tool")
        .and_then(|tool| tool.platforms.get_mut(PLATFORM))
        .ok_or("no entry")?;
    artifact.sha256 = sha256_hex(&archive);
    artifact.content_sha256 = single(b"#!/bin/sh\necho second\n")?;
    fs::write(&first.source, &archive)?;
    let done = install(&lock, "tool", PLATFORM, &first.data, &first.fetch)?;
    assert!(done.fresh);
    assert_eq!(fs::read(&done.path)?, b"#!/bin/sh\necho second\n");
    assert_eq!(entries(&first.data.join("tools/tool"))?, vec!["1.0.0"]);
    Ok(())
}

#[test]
fn a_new_install_does_not_keep_the_stamp_of_an_earlier_one() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-old-stamp")?;
    let stamp = case.data.join("tools/tool/.used-1.0.0");
    fs::create_dir_all(case.data.join("tools/tool"))?;
    fs::write(&stamp, "")?;
    install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(!stamp.exists());
    binary_path(&case.lock, "tool", PLATFORM, &case.data)?;
    assert!(stamp.is_file(), "a use is not stamped");
    Ok(())
}

#[test]
fn a_tar_gz_archive_installs_its_binary_and_the_binary_runs() -> Result<(), Box<dyn Error>> {
    let case = tar_case("tools-tar-install", tar::EntryType::Regular)?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(done.fresh);
    assert_eq!(fs::read(&done.path)?, b"#!/bin/sh\necho tool\n");
    let output = output_of(&done.path)?;
    assert_eq!(String::from_utf8(output.stdout)?.trim(), "tool");
    assert_eq!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data)?,
        done.path
    );
    Ok(())
}

#[test]
fn a_tar_gz_member_that_is_a_link_is_refused_and_nothing_is_left_behind()
-> Result<(), Box<dyn Error>> {
    let case = tar_case("tools-tar-link", tar::EntryType::Symlink)?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(
        matches!(&error, Some(ToolsError::BadArchive(why)) if why.contains("not a regular file")),
        "{error:?}"
    );
    assert_eq!(
        entries(&case.data.join("tools/tool"))?,
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn a_tar_gz_with_a_changed_binary_is_refused_by_the_binary_hash() -> Result<(), Box<dyn Error>> {
    let mut case = tar_case("tools-tar-swapped", tar::EntryType::Regular)?;
    let archive = tar_gz_with(
        MEMBER,
        b"#!/bin/sh\necho swapped\n",
        tar::EntryType::Regular,
    )?;
    case = retarget(case, &archive, TAR_URL)?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(
        matches!(error, Some(ToolsError::BadContent { .. })),
        "{error:?}"
    );
    Ok(())
}

#[test]
fn an_address_with_an_unknown_archive_kind_is_refused_before_any_download()
-> Result<(), Box<dyn Error>> {
    let case = good_case("tools-kind")?;
    let case = retarget(case, b"x", "https://downloads.example/tool-1.0.0.rar")?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::BadLock(_))), "{error:?}");
    assert_eq!(case.fetch.calls.get(), 0);
    Ok(())
}

#[test]
fn the_only_program_tools_are_the_pinned_releases() -> Result<(), Box<dyn Error>> {
    let lock = embedded_lock()?;
    assert_eq!(
        lock.tools.keys().collect::<Vec<_>>(),
        [
            "actionlint",
            "agent-browser",
            "bun",
            "chrome-headless-shell",
            "click",
            "coverage",
            "dart-decimate",
            "deno",
            "deptry",
            "fallow",
            "flutter_skill_lints",
            "iniconfig",
            "jscpd",
            "kingfisher",
            "opengrep",
            "osv-scanner",
            "packaging",
            "pluggy",
            "pygments",
            "pyrefly",
            "pytest",
            "react-doctor",
            "requirements-parser",
            "ruff",
            "semgrep-rules",
            "shellcheck",
            "uv",
            "vulture",
            "webkit",
            "zizmor"
        ]
    );
    for (name, scope, platform, package, binary) in [
        (
            "agent-browser",
            "agent-browser",
            "linux-x64",
            "cli-linux-x64-gnu",
            "bin/agent-browser",
        ),
        (
            "agent-browser",
            "agent-browser",
            "darwin-arm64",
            "cli-darwin-arm64",
            "bin/agent-browser",
        ),
        (
            "fallow",
            "fallow-cli",
            "linux-x64",
            "linux-x64-gnu",
            "fallow",
        ),
        (
            "fallow",
            "fallow-cli",
            "darwin-arm64",
            "darwin-arm64",
            "fallow",
        ),
    ] {
        let tool = &lock.tools[name];
        let entry = tool.platforms.get(platform).ok_or("platform missing")?;
        assert_eq!(
            entry.url,
            format!(
                "https://registry.npmjs.org/@{scope}/{package}/-/{package}-{}.tgz",
                tool.version
            )
        );
        assert_eq!(entry.binary, binary);
    }
    let tool = &lock.tools["bun"];
    for (platform, archive) in [
        ("linux-x64", "bun-linux-x64"),
        ("darwin-arm64", "bun-darwin-aarch64"),
    ] {
        let entry = tool.platforms.get(platform).ok_or("platform missing")?;
        assert_eq!(
            entry.url,
            format!(
                "https://github.com/oven-sh/bun/releases/download/bun-v{}/{archive}.zip",
                tool.version
            )
        );
        assert_eq!(entry.root, format!("{archive}/"));
        assert_eq!(entry.binary, "bun");
    }
    Ok(())
}

/// The publishers' own records are `multiple.intoto.jsonl` and `osv-scanner_SHA256SUMS` of the releases.
#[test]
fn the_three_tools_of_github_releases_are_pinned_to_the_files_of_the_publishers_records()
-> Result<(), Box<dyn Error>> {
    let lock = embedded_lock()?;
    for (name, version, platform, address, sha256) in [
        (
            "dart-decimate",
            "0.0.86",
            "linux-x64",
            "https://github.com/sgaabdu4/dart-decimate/releases/download/v0.0.86/dart-decimate-linux-x64.tar.gz",
            "4b2907277238dddc3f4154276fa93294f084654416e422fd339e577f6bbd6d82",
        ),
        (
            "dart-decimate",
            "0.0.86",
            "darwin-arm64",
            "https://github.com/sgaabdu4/dart-decimate/releases/download/v0.0.86/dart-decimate-darwin-arm64.tar.gz",
            "c87bb78dfcdc08d498075452c28061f3b90ad6590d50abea571bb4d9095fa240",
        ),
        (
            "flutter_skill_lints",
            "0.18.0",
            "linux-x64",
            "https://github.com/sgaabdu4/flutter_skill_lints/releases/download/v0.18.0/flutter_skill_lints-linux-x64.tar.gz",
            "de4d6ef64e3ab53cf6a0ee1168d2726446e261c3b7fd749be7c10c7f7320cfa0",
        ),
        (
            "flutter_skill_lints",
            "0.18.0",
            "darwin-arm64",
            "https://github.com/sgaabdu4/flutter_skill_lints/releases/download/v0.18.0/flutter_skill_lints-macos-arm64.tar.gz",
            "683197c0ff3bb09815066f357f3a2caa6372854a76ab234a7388bc4378c09001",
        ),
        (
            "kingfisher",
            "2.25.0",
            "linux-x64",
            "https://github.com/mongodb/kingfisher/releases/download/v2.25.0/kingfisher-linux-x64.tgz",
            "b228b9c0a16a0e41ea8fb55fc9fe07fe45424508fa350a2833226a971988c9aa",
        ),
        (
            "kingfisher",
            "2.25.0",
            "darwin-arm64",
            "https://github.com/mongodb/kingfisher/releases/download/v2.25.0/kingfisher-darwin-arm64.tgz",
            "b6e5ce61daa081c79b5c323a368170c4dc66cb3988a15916b3d29b96a1228150",
        ),
        (
            "osv-scanner",
            "2.8.1",
            "linux-x64",
            "https://github.com/google/osv-scanner/releases/download/v2.8.1/osv-scanner_linux_amd64",
            "57f5f728d1d2e5fe74c38e9e900d3ce707316b206360cfc3a798eb997d183b1f",
        ),
        (
            "osv-scanner",
            "2.8.1",
            "darwin-arm64",
            "https://github.com/google/osv-scanner/releases/download/v2.8.1/osv-scanner_darwin_arm64",
            "93c32a5854767fe0d99a5065ee082d9d9f62a20499b3dae2d0d7d21e62d84fe5",
        ),
        (
            "pyrefly",
            "1.5.3",
            "linux-x64",
            "https://github.com/pyrefly-org/pyrefly/releases/download/1.5.3/pyrefly-linux-x86_64.tar.gz",
            "249cd42414923d4bf3df7db7f2f1d6bb7b2fd4d101389a1bf50844b10bd21f4f",
        ),
        (
            "pyrefly",
            "1.5.3",
            "darwin-arm64",
            "https://github.com/pyrefly-org/pyrefly/releases/download/1.5.3/pyrefly-macos-arm64.tar.gz",
            "2b56872d1041d012c9cb996559035c2a33a7a08b9667e8ac456c552b385b490f",
        ),
        (
            "uv",
            "0.14.0",
            "linux-x64",
            "https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-unknown-linux-gnu.tar.gz",
            "5ef099434875a9c9178db4c6d058b829f9b0619aaf9258ee38dec848acc216b9",
        ),
        (
            "uv",
            "0.14.0",
            "darwin-arm64",
            "https://github.com/astral-sh/uv/releases/download/0.14.0/uv-aarch64-apple-darwin.tar.gz",
            "9f29a3f22aff771cb5695eb5e3f77e359177e6d09ea0278b0aa3928ec6b63fb1",
        ),
    ] {
        let tool = lock.tools.get(name).ok_or(name)?;
        let entry = tool.platforms.get(platform).ok_or(platform)?;
        assert_eq!(
            (
                tool.version.as_str(),
                entry.url.as_str(),
                entry.sha256.as_str(),
                entry.binary.as_str()
            ),
            (version, address, sha256, name)
        );
    }
    Ok(())
}

const PROGRAM: &[u8] = b"#!/bin/sh\necho bare\n";

fn bare_lock(url: &str, change: &str) -> Result<String, Box<dyn Error>> {
    let entry = format!(
        r#"{{"url": "{url}", "sha256": "{}", "root": "", "binary": "tool-bin", "content_sha256": "{}"{change}}}"#,
        sha256_hex(PROGRAM),
        single(PROGRAM)?
    );
    Ok(format!(
        r#"{{"schema": 1, "tools": {{"tool": {{"version": "1.0.0", "platforms": {{"{PLATFORM}": {entry}}}}}}}}}"#
    ))
}

#[test]
fn a_bare_program_file_installs_only_when_the_lock_says_that_it_is_one()
-> Result<(), Box<dyn Error>> {
    let url = "https://downloads.example/tool_linux";
    let root = scratch("tools-bare")?;
    let source = root.join("tool_linux");
    fs::write(&source, PROGRAM)?;
    let fetch = FileSource {
        files: BTreeMap::from([(url.to_owned(), source)]),
        calls: Cell::new(0),
    };
    let lock = parse_lock(&bare_lock(url, r#", "bare": true"#)?)?;
    let done = install(&lock, "tool", PLATFORM, &root.join("data"), &fetch)?;
    assert_eq!(entries(&root.join("data/tools/tool/1.0.0"))?, ["tool-bin"]);
    let said = output_of(&done.path)?;
    assert_eq!(said.stdout, b"bare\n");

    let unsaid = parse_lock(&bare_lock(url, "")?)?;
    let refused = install(&unsaid, "tool", PLATFORM, &root.join("other"), &fetch);
    assert!(
        matches!(refused, Err(ToolsError::BadLock(_))),
        "{refused:?}"
    );
    assert_eq!(fetch.calls.get(), 1);
    for (url, from, to) in [
        ("https://downloads.example/tool.zip", "", ""),
        ("https://downloads.example/tool.tgz", "", ""),
        (url, r#""root": """#, r#""root": "pack/""#),
        (url, "tool-bin", "bin/tool-bin"),
    ] {
        let text = bare_lock(url, r#", "bare": true"#)?.replace(from, to);
        assert!(
            matches!(parse_lock(&text), Err(ToolsError::BadLock(_))),
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn an_entry_for_any_platform_and_its_shared_packages_serve_each_platform()
-> Result<(), Box<dyn Error>> {
    let mut case = good_case("tools-any")?;
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    let artifact = tool.platforms.remove(PLATFORM).ok_or("no platform")?;
    tool.platforms.insert("any".into(), artifact);
    install(&case.lock, "tool", "darwin-arm64", &case.data, &case.fetch)?;
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    let (url, sha256) = ("http://downloads.example/a.tgz".into(), String::new());
    let (root, into) = (String::new(), String::new());
    tool.more.push(Part {
        url,
        sha256,
        root,
        into,
    });
    let error = install(&case.lock, "tool", "darwin-arm64", &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::NotHttps(_))));
    Ok(())
}

#[test]
fn a_missing_platform_entry_is_refused_before_any_download() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-platform")?;
    let error = install(&case.lock, "tool", "darwin-arm64", &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::NoPlatform { .. })));
    assert_eq!(case.fetch.calls.get(), 0);
    assert!(
        error
            .map(|found| found.to_string())
            .is_some_and(|text| text.contains("tools.lock.json"))
    );
    Ok(())
}

#[test]
fn an_unknown_tool_is_refused() -> Result<(), Box<dyn Error>> {
    let case = good_case("tools-unknown")?;
    let error = install(&case.lock, "other", PLATFORM, &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::UnknownTool(_))));
    Ok(())
}

#[test]
fn an_address_that_is_not_https_is_refused_before_any_download() -> Result<(), Box<dyn Error>> {
    let mut case = good_case("tools-http")?;
    let artifact = case
        .lock
        .tools
        .get_mut("tool")
        .and_then(|tool| tool.platforms.get_mut(PLATFORM))
        .ok_or("no entry")?;
    artifact.url = "http://downloads.example/tool-1.0.0.zip".into();
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::NotHttps(_))));
    assert_eq!(case.fetch.calls.get(), 0);
    Ok(())
}

#[test]
fn an_archive_without_the_named_binary_is_refused_and_nothing_is_left_behind()
-> Result<(), Box<dyn Error>> {
    let archive = zip_with("pack/other", b"x")?;
    let sha = sha256_hex(&archive);
    let case = case("tools-no-member", &archive, &sha, &single(b"x")?)?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::BadArchive(_))));
    assert_eq!(
        entries(&case.data.join("tools/tool"))?,
        Vec::<String>::new()
    );
    Ok(())
}

/// The tool "other" comes before the tool "tool".
fn two_tools(name: &str) -> Result<Case, Box<dyn Error>> {
    let mut case = good_case(name)?;
    let second_archive = zip_with(MEMBER, b"#!/bin/sh\necho second tool\n")?;
    let second_source = case.source.with_file_name("other.zip");
    fs::write(&second_source, &second_archive)?;
    let second_url = "https://downloads.example/other-2.0.0.zip".to_owned();
    case.lock.tools.insert(
        "other".to_owned(),
        Tool {
            only: BTreeSet::new(),
            by_name: false,
            more: Vec::new(),
            version: "2.0.0".into(),
            platforms: BTreeMap::from([(
                PLATFORM.to_owned(),
                Artifact {
                    url: second_url.clone(),
                    sha256: sha256_hex(&second_archive),
                    root: "pack/".into(),
                    binary: "tool-bin".into(),
                    content_sha256: single(b"#!/bin/sh\necho second tool\n")?,
                    bare: false,
                    into: String::new(),
                    more: Vec::new(),
                    programs: Vec::new(),
                },
            )]),
        },
    );
    case.fetch.files.insert(second_url, second_source);
    Ok(case)
}

#[test]
fn install_all_installs_every_tool_of_the_lock() -> Result<(), Box<dyn Error>> {
    let case = two_tools("tools-all")?;
    let done = install_all(&case.lock, PLATFORM, &case.data, &case.fetch);
    assert!(done.iter().all(|(_, found)| found.is_ok()), "{done:?}");
    let names: Vec<&str> = done.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["other", "tool"]);
    assert_eq!(case.fetch.calls.get(), 2);
    assert_eq!(
        fs::read(case.data.join("tools/other/2.0.0/tool-bin"))?,
        b"#!/bin/sh\necho second tool\n"
    );
    assert_eq!(
        fs::read(case.data.join("tools/tool/1.0.0/tool-bin"))?,
        b"#!/bin/sh\necho tool\n"
    );
    Ok(())
}

#[test]
fn a_tool_that_is_installed_by_name_only_is_no_part_of_every_tool() -> Result<(), Box<dyn Error>> {
    let mut case = two_tools("tools-by-name")?;
    case.lock.tools.get_mut("other").ok_or("no tool")?.by_name = true;
    let done = install_all(&case.lock, PLATFORM, &case.data, &case.fetch);
    let names: Vec<&str> = done.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["tool"]);
    assert_eq!(case.fetch.calls.get(), 1);
    let asked = install(&case.lock, "other", PLATFORM, &case.data, &case.fetch)?;
    assert!(asked.fresh && asked.path.is_file());
    let lock = embedded_lock()?;
    let by_name = lock.tools.iter().filter(|(_, tool)| tool.by_name);
    let by_name: Vec<&str> = by_name.map(|(name, _)| name.as_str()).collect();
    assert_eq!(by_name, ["chrome-headless-shell", "uv", "webkit"]);
    Ok(())
}

#[test]
fn another_program_of_an_archive_runs_only_when_the_lock_names_it_as_uvx_of_the_pinned_uv()
-> Result<(), Box<dyn Error>> {
    use std::os::unix::fs::PermissionsExt;
    let tool: &[u8] = b"#!/bin/sh\necho tool\n";
    let other: &[u8] = b"#!/bin/sh\necho other\n";
    let archive = zip_with_files(&[(MEMBER, tool), ("pack/tool-other", other)])?;
    let content = content_of(&[("tool-bin", tool), ("tool-other", other)])?;
    for (named, runs) in [(Vec::new(), false), (vec!["tool-other".to_owned()], true)] {
        let name = format!("tools-programs-{runs}");
        let mut case = case(&name, &archive, &sha256_hex(&archive), &content)?;
        let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
        tool.platforms
            .get_mut(PLATFORM)
            .ok_or("no platform")?
            .programs = named;
        let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
        let mode = fs::metadata(done.path.with_file_name("tool-other"))?
            .permissions()
            .mode();
        assert_eq!(mode & 0o111 != 0, runs, "{mode:o}");
    }
    let lock = embedded_lock()?;
    let uv = lock.tools.get("uv").ok_or("no uv")?;
    for (platform, entry) in &uv.platforms {
        assert_eq!(entry.programs, ["uvx"], "{platform}");
    }
    Ok(())
}

#[test]
fn a_tool_that_cannot_be_fetched_stops_no_other_tool() -> Result<(), Box<dyn Error>> {
    for (lost, kept) in [("other", "tool/1.0.0"), ("tool", "other/2.0.0")] {
        let mut case = two_tools(&format!("tools-lost-{lost}"))?;
        let url = case.lock.tools[lost].platforms[PLATFORM].url.clone();
        case.fetch.files.remove(&url);
        let found = install_all(&case.lock, PLATFORM, &case.data, &case.fetch);
        let missing: Vec<&str> = found
            .iter()
            .filter(|(_, done)| done.is_err())
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(missing, [lost]);
        assert!(
            case.data
                .join("tools")
                .join(kept)
                .join("tool-bin")
                .is_file()
        );
    }
    Ok(())
}

#[test]
fn a_tool_that_cannot_be_installed_does_not_stop_the_next_one() -> Result<(), Box<dyn Error>> {
    let mut case = good_case("tools-one-fails")?;
    let mut broken = case.lock.tools["tool"].clone();
    for entry in broken.platforms.values_mut() {
        entry.sha256 = "0".repeat(64);
    }
    case.lock.tools.insert("broken".to_owned(), broken);
    let done = install_all(&case.lock, PLATFORM, &case.data, &case.fetch);
    let states: Vec<(&str, bool)> = done
        .iter()
        .map(|(name, done)| (name.as_str(), done.is_ok()))
        .collect();
    assert_eq!(states, [("broken", false), ("tool", true)]);
    assert!(binary_path(&case.lock, "tool", PLATFORM, &case.data).is_ok());
    Ok(())
}

fn scripted(steps: Vec<(&'static str, Hop)>) -> impl FnMut(&str) -> Result<Hop, ToolsError> {
    let mut steps = steps.into_iter();
    move |url: &str| match steps.next() {
        Some((expected, hop)) if expected == url => Ok(hop),
        other => Err(ToolsError::Fetch {
            url: url.to_owned(),
            reason: format!("unexpected request, script has {:?}", other.map(|s| s.0)),
        }),
    }
}

#[test]
fn a_redirect_to_http_is_refused() {
    let mut hop = scripted(vec![(
        "https://a.example/file",
        Hop::Redirect("http://b.example/file".into()),
    )]);
    let result = follow("https://a.example/file", &mut hop);
    assert_eq!(
        result,
        Err(ToolsError::BadRedirect {
            from: "https://a.example/file".into(),
            to: "http://b.example/file".into()
        })
    );
}

#[test]
fn a_start_address_that_is_not_https_makes_no_request() {
    let mut hop = scripted(Vec::new());
    assert_eq!(
        follow("http://a.example/file", &mut hop),
        Err(ToolsError::NotHttps("http://a.example/file".into()))
    );
    let mut again = scripted(Vec::new());
    assert!(matches!(
        follow("file:///etc/passwd", &mut again),
        Err(ToolsError::NotHttps(_))
    ));
}

#[test]
fn https_redirects_are_followed_with_absolute_and_relative_locations() {
    let mut hop = scripted(vec![
        (
            "https://a.example/start",
            Hop::Redirect("/moved/file".into()),
        ),
        (
            "https://a.example/moved/file",
            Hop::Redirect("https://cdn.example/blob".into()),
        ),
        ("https://cdn.example/blob", Hop::Body(b"data".to_vec())),
    ]);
    assert_eq!(
        follow("https://a.example/start", &mut hop),
        Ok(b"data".to_vec())
    );
}

#[test]
fn a_redirect_loop_stops() {
    let mut hop = |_: &str| Ok(Hop::Redirect("https://a.example/again".into()));
    assert!(matches!(
        follow("https://a.example/again", &mut hop),
        Err(ToolsError::TooManyRedirects(_))
    ));
}

#[test]
fn a_scheme_relative_redirect_is_refused() {
    let mut hop = scripted(vec![(
        "https://a.example/file",
        Hop::Redirect("//evil.example/file".into()),
    )]);
    assert!(matches!(
        follow("https://a.example/file", &mut hop),
        Err(ToolsError::BadRedirect { .. })
    ));
}

#[test]
fn the_data_folder_follows_xdg_then_home() {
    assert_eq!(
        data_dir(Some("/x/share"), Some("/home/u")),
        Ok(PathBuf::from("/x/share/hard-eng"))
    );
    assert_eq!(
        data_dir(None, Some("/home/u")),
        Ok(PathBuf::from("/home/u/.local/share/hard-eng"))
    );
    assert_eq!(
        data_dir(Some(""), Some("/home/u")),
        Ok(PathBuf::from("/home/u/.local/share/hard-eng"))
    );
    assert_eq!(data_dir(None, None), Err(ToolsError::NoDataFolder));
}

#[test]
fn the_tracked_lock_pins_bun_for_both_platforms_over_https() -> Result<(), Box<dyn Error>> {
    let lock = embedded_lock()?;
    let bun = lock.tools.get("bun").ok_or("bun is not in the lock")?;
    assert!(bun.version.starts_with("1.5."), "{}", bun.version);
    assert!(!bun.version.is_empty() && bun.version.chars().all(|c| c.is_ascii_digit() || c == '.'));
    for platform in ["linux-x64", "darwin-arm64"] {
        let entry = bun.platforms.get(platform).ok_or("platform missing")?;
        assert!(entry.url.starts_with("https://"), "{}", entry.url);
        assert!(entry.url.contains(&bun.version), "{}", entry.url);
        for digest in [&entry.sha256, &entry.content_sha256] {
            assert_eq!(digest.len(), 64);
            assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert_ne!(entry.sha256, entry.content_sha256);
    }
    Ok(())
}

#[test]
fn a_lock_with_an_unknown_field_or_schema_is_refused() {
    assert!(matches!(
        parse_lock(r#"{"schema":1,"tools":{},"extra":1}"#),
        Err(ToolsError::BadLock(_))
    ));
    assert!(matches!(
        parse_lock(r#"{"schema":2,"tools":{}}"#),
        Err(ToolsError::BadLock(_))
    ));
}

#[test]
fn a_tool_name_or_version_that_could_leave_the_data_folder_is_refused_before_any_path_is_built()
-> Result<(), Box<dyn Error>> {
    let root = scratch("tools-escape")?;
    let victim = root.join("victim");
    fs::create_dir_all(&victim)?;
    fs::write(victim.join("keep.txt"), "keep")?;
    let victim_text = hard_eng::git::path_text(&victim)?.to_owned();
    for version in [
        victim_text.as_str(),
        "/abs",
        "..",
        ".",
        "1/../2",
        "1.0.0/x",
        "",
        "1.0 0",
        "1..0",
    ] {
        let mut case = good_case("tools-escape-version")?;
        case.lock.tools.get_mut("tool").ok_or("no tool")?.version = version.to_owned();
        let data = case.data.clone();
        let error = install(&case.lock, "tool", PLATFORM, &data, &case.fetch).err();
        assert!(
            matches!(error, Some(ToolsError::BadLock(_))),
            "version {version:?}: {error:?}"
        );
        assert_eq!(case.fetch.calls.get(), 0, "version {version:?}");
        assert!(binary_path(&case.lock, "tool", PLATFORM, &data).is_err());
    }
    assert_eq!(fs::read_to_string(victim.join("keep.txt"))?, "keep");

    for name in ["../tool", "/tool", "a/b", "..", ""] {
        let mut case = good_case("tools-escape-name")?;
        let tool = case.lock.tools.remove("tool").ok_or("no tool")?;
        case.lock.tools.insert(name.to_owned(), tool);
        let data = case.data.clone();
        let error = install(&case.lock, name, PLATFORM, &data, &case.fetch).err();
        assert!(
            matches!(error, Some(ToolsError::BadLock(_))),
            "name {name:?}: {error:?}"
        );
        assert_eq!(case.fetch.calls.get(), 0, "name {name:?}");
    }
    let text = r#"{"schema":1,"tools":{"x":{"version":"/abs","platforms":{}}}}"#;
    assert!(matches!(parse_lock(text), Err(ToolsError::BadLock(_))));
    Ok(())
}

#[test]
fn an_archive_whose_binary_does_not_match_the_lock_is_refused_and_nothing_is_left_behind()
-> Result<(), Box<dyn Error>> {
    let archive = zip_with(MEMBER, b"#!/bin/sh\necho swapped\n")?;
    let sha = sha256_hex(&archive);
    let case = case(
        "tools-bad-binary",
        &archive,
        &sha,
        &single(b"#!/bin/sh\necho tool\n")?,
    )?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    match error {
        Some(ToolsError::BadContent {
            expected, actual, ..
        }) => {
            assert_eq!(expected, single(b"#!/bin/sh\necho tool\n")?);
            assert_eq!(actual, single(b"#!/bin/sh\necho swapped\n")?);
        }
        other => return Err(format!("expected a binary refusal, got {other:?}").into()),
    }
    assert_eq!(
        entries(&case.data.join("tools/tool"))?,
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn a_lock_entry_with_a_content_digest_that_is_not_a_digest_is_refused() {
    let text = r#"{"schema":1,"tools":{"x":{"version":"1.0.0","platforms":{"linux-x64":{"url":"https://a.example/x.zip","sha256":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","root":"","binary":"x","content_sha256":"not a digest"}}}}}"#;
    assert!(matches!(parse_lock(text), Err(ToolsError::BadLock(_))));
}

#[test]
fn a_binary_that_no_longer_matches_the_lock_is_refused_and_tools_install_repairs_it()
-> Result<(), Box<dyn Error>> {
    let case = good_case("tools-damaged")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let original = fs::read(&done.path)?;

    fs::write(&done.path, &original[..4])?;
    let refused = binary_path(&case.lock, "tool", PLATFORM, &case.data);
    assert!(refused.is_err(), "{refused:?}");
    let message = refused
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("hard-eng tools install"), "{message}");
    let repaired = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(repaired.fresh);
    assert_eq!(fs::read(&repaired.path)?, original);
    assert_eq!(case.fetch.calls.get(), 2);
    assert_eq!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data)?,
        repaired.path
    );

    let mut same_size = original.clone();
    same_size[2] ^= 1;
    fs::write(&repaired.path, &same_size)?;
    let again = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(again.fresh);
    assert_eq!(fs::read(&again.path)?, original);
    assert_eq!(case.fetch.calls.get(), 3);
    Ok(())
}

type Mutation = fn(&Path) -> std::io::Result<()>;

const TOOL_BIN: &[u8] = b"#!/bin/sh\necho tool\n";

fn multi_case(name: &str) -> Result<Case, Box<dyn Error>> {
    let archive = zip_with_files(&[
        ("pack/tool-bin", TOOL_BIN),
        ("pack/lib/one.txt", b"one"),
        ("pack/lib/two.txt", b"two"),
        ("other/ignored.txt", b"outside the root"),
    ])?;
    let content = content_of(&[
        ("tool-bin", TOOL_BIN),
        ("lib/one.txt", b"one"),
        ("lib/two.txt", b"two"),
    ])?;
    case(name, &archive, &sha256_hex(&archive), &content)
}

#[test]
fn a_many_file_archive_installs_every_file_under_its_root_and_nothing_outside_it()
-> Result<(), Box<dyn Error>> {
    let case = multi_case("tools-many")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let dir = case.data.join("tools/tool/1.0.0");
    assert_eq!(done.path, dir.join("tool-bin"));
    assert_eq!(fs::read(dir.join("lib/two.txt"))?, b"two");
    assert!(!dir.join("ignored.txt").exists());
    assert!(!dir.join("other").exists());
    assert_eq!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data)?,
        done.path
    );
    Ok(())
}

#[test]
fn an_archive_that_is_packed_anew_installs_only_the_listed_files_and_only_with_their_content()
-> Result<(), Box<dyn Error>> {
    let mut case = multi_case("tools-only")?;
    let kept = [("tool-bin", TOOL_BIN), ("lib/two.txt", b"two".as_slice())];
    let content = content_of(&kept)?;
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    tool.only = kept.iter().map(|(name, _)| (*name).to_owned()).collect();
    let artifact = tool.platforms.get_mut(PLATFORM).ok_or("no platform")?;
    artifact.sha256 = sha256_hex(b"another packing of the same files");
    let refused = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(
        matches!(refused, Some(ToolsError::BadContent { .. })),
        "{refused:?}"
    );
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    let artifact = tool.platforms.get_mut(PLATFORM).ok_or("no platform")?;
    artifact.content_sha256 = content;
    install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let dir = case.data.join("tools/tool/1.0.0");
    assert_eq!(fs::read(dir.join("lib/two.txt"))?, b"two");
    assert!(!dir.join("lib/one.txt").exists());
    Ok(())
}

#[test]
fn a_changed_added_or_removed_file_makes_the_tool_refused_until_tools_install_repairs_it()
-> Result<(), Box<dyn Error>> {
    let case = multi_case("tools-many-damage")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let dir = case.data.join("tools/tool/1.0.0");
    let mutations: [(&str, Mutation); 4] = [
        ("changed", |dir| fs::write(dir.join("lib/one.txt"), b"ONE")),
        ("added", |dir| fs::write(dir.join("lib/new.txt"), b"new")),
        ("removed", |dir| fs::remove_file(dir.join("lib/two.txt"))),
        ("binary", |dir| {
            let path = dir.join("tool-bin");
            let mut bytes = fs::read(&path)?;
            bytes[2] ^= 1;
            fs::write(path, bytes)
        }),
    ];
    for (name, mutate) in mutations {
        mutate(&dir)?;
        let refused = binary_path(&case.lock, "tool", PLATFORM, &case.data).err();
        assert!(
            matches!(refused, Some(ToolsError::Damaged { .. })),
            "{name}: {refused:?}"
        );
        let again = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
        assert!(again.fresh, "{name}");
        assert_eq!(fs::read(&done.path)?, TOOL_BIN, "{name}");
    }
    Ok(())
}

#[test]
fn a_tool_folder_or_a_parent_of_it_that_is_a_link_is_refused_by_name() -> Result<(), Box<dyn Error>>
{
    for (case_name, link) in [("tool", "tools/tool"), ("version", "tools/tool/1.0.0")] {
        let case = multi_case(&format!("tools-link-{case_name}"))?;
        install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
        let calls = case.fetch.calls.get();
        let real = case.data.join(link);
        let moved = case.data.join("moved");
        fs::rename(&real, &moved)?;
        std::os::unix::fs::symlink(&moved, &real)?;
        let used = binary_path(&case.lock, "tool", PLATFORM, &case.data).err();
        assert!(
            matches!(&used, Some(ToolsError::Linked(path)) if path.ends_with(link)),
            "{case_name}: {used:?}"
        );
        let installed = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
        assert!(
            matches!(installed, Some(ToolsError::Linked(_))),
            "{case_name}: {installed:?}"
        );
        assert_eq!(case.fetch.calls.get(), calls, "{case_name}");
    }
    Ok(())
}

#[test]
fn a_link_inside_the_installed_folder_is_refused() -> Result<(), Box<dyn Error>> {
    let case = multi_case("tools-link-inside")?;
    install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let dir = case.data.join("tools/tool/1.0.0");
    fs::remove_file(dir.join("lib/one.txt"))?;
    std::os::unix::fs::symlink("/etc/hostname", dir.join("lib/one.txt"))?;
    let refused = binary_path(&case.lock, "tool", PLATFORM, &case.data).err();
    assert!(
        matches!(refused, Some(ToolsError::Linked(_))),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn an_archive_member_with_a_parent_path_is_refused_and_nothing_is_left_behind()
-> Result<(), Box<dyn Error>> {
    let archive = zip_with_files(&[("pack/tool-bin", TOOL_BIN), ("pack/../escape", b"x")])?;
    let case = case(
        "tools-parent-member",
        &archive,
        &sha256_hex(&archive),
        &single(TOOL_BIN)?,
    )?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(
        matches!(error, Some(ToolsError::BadArchive(_))),
        "{error:?}"
    );
    assert_eq!(
        entries(&case.data.join("tools/tool"))?,
        Vec::<String>::new()
    );
    assert!(!case.data.join("tools/tool/escape").exists());
    Ok(())
}

/// A tool of two archives, as a tool of the package registry with one package that it needs.
fn two_part_case(name: &str) -> Result<Case, Box<dyn Error>> {
    let mut case = case(name, b"", "", "")?;
    let own = tar_gz_with("pack/cli.js", b"own\n", tar::EntryType::Regular)?;
    let other = tar_gz_with("package/index.js", b"other\n", tar::EntryType::Regular)?;
    let addresses = ["own-1.0.0.tgz", "other-2.0.0.tgz"].map(|file| {
        let address = format!("https://downloads.example/{file}");
        (address, case.source.with_file_name(file))
    });
    for ((address, file), bytes) in addresses.iter().zip([&own, &other]) {
        fs::write(file, bytes)?;
        case.fetch.files.insert(address.clone(), file.clone());
    }
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    let artifact = Artifact {
        url: addresses[0].0.clone(),
        sha256: sha256_hex(&own),
        root: "pack/".into(),
        binary: "node_modules/own/cli.js".into(),
        content_sha256: content_of(&[
            ("node_modules/own/cli.js", b"own\n"),
            ("node_modules/own/node_modules/other/index.js", b"other\n"),
        ])?,
        bare: false,
        into: "node_modules/own/".into(),
        programs: Vec::new(),
        more: vec![Part {
            url: addresses[1].0.clone(),
            sha256: sha256_hex(&other),
            root: "package/".into(),
            into: "node_modules/own/node_modules/other/".into(),
        }],
    };
    tool.platforms = BTreeMap::from([(PLATFORM.to_owned(), artifact)]);
    Ok(case)
}

#[test]
fn a_tool_of_two_archives_gets_each_in_its_own_folder() -> Result<(), Box<dyn Error>> {
    let case = two_part_case("tools-two-parts")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert_eq!(fs::read(&done.path)?, b"own\n");
    let other = done.path.with_file_name("node_modules/other/index.js");
    assert_eq!(fs::read(&other)?, b"other\n");
    assert_eq!(case.fetch.calls.get(), 2);
    install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert_eq!(case.fetch.calls.get(), 2);
    fs::write(&other, "changed\n")?;
    let found = binary_path(&case.lock, "tool", PLATFORM, &case.data);
    assert!(
        matches!(found, Err(ToolsError::Damaged { .. })),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn a_wrong_second_archive_is_refused_and_nothing_is_left_behind() -> Result<(), Box<dyn Error>> {
    let case = two_part_case("tools-two-parts-wrong")?;
    let changed = tar_gz_with("package/index.js", b"bad\n", tar::EntryType::Regular)?;
    fs::write(case.source.with_file_name("other-2.0.0.tgz"), changed)?;
    let found = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch);
    let is_other = |url: &str| url.ends_with("other-2.0.0.tgz");
    assert!(
        matches!(&found, Err(ToolsError::BadChecksum { url, .. }) if is_other(url)),
        "{found:?}"
    );
    assert!(!case.data.join("tools/tool").exists());
    Ok(())
}

#[test]
fn a_part_of_a_tool_that_could_leave_its_folder_is_refused() -> Result<(), Box<dyn Error>> {
    let sum = "a".repeat(64);
    let lock = |part: &str| {
        parse_lock(&format!(
            r#"{{"schema":1,"tools":{{"tool":{{"version":"1.0.0","platforms":{{"linux-x64":{{"url":"https://a.example/a.tgz","sha256":"{sum}","root":"package/","into":"node_modules/tool/","binary":"node_modules/tool/cli.js","content_sha256":"{sum}","more":[{part}]}}}}}}}}}}"#
        ))
    };
    let part = |url: &str, sum: &str, root: &str, into: &str| {
        format!(r#"{{"url":"{url}","sha256":"{sum}","root":"{root}","into":"{into}"}}"#)
    };
    let url = "https://a.example/b.tgz";
    lock(&part(url, &sum, "package/", "node_modules/b/"))?;
    for bad in [
        part(url, &sum, "package/", "../b/"),
        part(url, &sum, "package/", "/b/"),
        part(url, &sum, "package/", "node_modules/b"),
        part(url, &sum, "package", "node_modules/b/"),
        part(url, "abc", "package/", "node_modules/b/"),
        part("https://a.example/b", &sum, "package/", "node_modules/b/"),
    ] {
        let found = lock(&bad);
        assert!(
            matches!(found, Err(ToolsError::BadLock(_))),
            "{bad}: {found:?}"
        );
    }
    let mut case = two_part_case("tools-two-parts-http")?;
    let tool = case.lock.tools.get_mut("tool").ok_or("no tool")?;
    let artifact = tool.platforms.get_mut(PLATFORM).ok_or("no platform")?;
    artifact.more[0].url = "http://downloads.example/other-2.0.0.tgz".into();
    let found = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch);
    assert!(matches!(found, Err(ToolsError::NotHttps(_))), "{found:?}");
    assert_eq!(case.fetch.calls.get(), 0);
    Ok(())
}

#[test]
fn file_boundaries_cannot_shift_in_the_content_hash() -> Result<(), Box<dyn Error>> {
    let one = content_of(&[("a", b"bc")])?;
    let two = content_of(&[("ab", b"c")])?;
    let three = content_of(&[("a", b"b"), ("c", b"")])?;
    assert_ne!(one, two);
    assert_ne!(one, three);
    assert_eq!(
        content_of(&[("x", b"1"), ("y", b"2")])?,
        content_of(&[("y", b"2"), ("x", b"1")])?
    );
    Ok(())
}

fn refused(status: u16, is_passing: bool, wait: Option<u64>) -> Result<Vec<u8>, Refused> {
    Err(Refused {
        error: ToolsError::Fetch {
            url: "https://a.example/file".into(),
            reason: format!("the server answered {status}"),
        },
        is_passing,
        wait: wait.map(Duration::from_secs),
    })
}

fn waits_of(
    answers: Vec<Result<Vec<u8>, Refused>>,
) -> (Result<Vec<u8>, ToolsError>, Vec<u64>, usize) {
    let mut answers = answers.into_iter();
    let (mut waits, mut tries) = (Vec::new(), 0);
    let result = tried(
        &mut |wait| waits.push(wait.as_millis().try_into().unwrap_or(u64::MAX)),
        &mut || {
            tries += 1;
            answers.next().unwrap_or_else(|| refused(429, true, None))
        },
    );
    (result, waits, tries)
}

#[test]
fn a_refusal_that_can_pass_is_tried_again_and_the_last_one_is_the_answer() {
    let (result, waits, tries) = waits_of(vec![
        refused(429, true, None),
        refused(503, true, Some(7)),
        Ok(b"data".to_vec()),
    ]);
    assert_eq!(result, Ok(b"data".to_vec()));
    assert_eq!((waits, tries), (vec![500, 7000], 3));
    // A server cannot hold the install for an hour.
    let (_, waits, _) = waits_of(vec![refused(429, true, Some(3600)), Ok(Vec::new())]);
    assert_eq!(waits, [60_000]);
    let (result, waits, tries) = waits_of(Vec::new());
    assert!(
        matches!(&result, Err(ToolsError::Fetch { reason, .. }) if reason.ends_with("429")),
        "{result:?}"
    );
    assert_eq!(waits, [500, 1000, 2000, 4000, 8000]);
    assert_eq!(tries, 6);
}

#[test]
fn a_refusal_for_good_is_not_tried_again() {
    let (result, waits, tries) = waits_of(vec![refused(404, false, None)]);
    assert!(result.is_err());
    assert_eq!((waits, tries), (Vec::new(), 1));
}

/// The program asks for the pinned Dart Decimate by its version, so a store without it names the one to install.
#[test]
fn the_program_asks_for_dart_decimate_0_0_86() -> Result<(), Box<dyn Error>> {
    let data = scratch("tools-dart-decimate-pin")?;
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_hard-eng"))
        .args(["tools", "path", "dart-decimate"])
        .env("XDG_DATA_HOME", &data)
        .output()?;
    let said = String::from_utf8(out.stderr)?;
    assert!(
        said.contains("dart-decimate 0.0.86 is not installed"),
        "{said}"
    );
    Ok(())
}
