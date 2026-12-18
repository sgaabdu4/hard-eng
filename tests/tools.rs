mod scratch;

use hard_eng::tools::{
    Artifact, Fetch, Hop, Lock, Tool, ToolsError, binary_path, data_dir, embedded_lock, follow,
    install, install_all, parse_lock, sha256_hex,
};
use scratch::scratch;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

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
    binary_sha256: &str,
) -> Result<Case, Box<dyn Error>> {
    let root = scratch(name)?;
    let source = root.join("tool.zip");
    fs::write(&source, archive)?;
    let url = "https://downloads.example/tool-1.0.0.zip".to_owned();
    let artifact = Artifact {
        url: url.clone(),
        sha256: sha256.to_owned(),
        binary: MEMBER.into(),
        binary_sha256: binary_sha256.to_owned(),
    };
    let lock = Lock {
        schema: 1,
        tools: BTreeMap::from([(
            "tool".to_owned(),
            Tool {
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
    case(name, &archive, &sha, &sha256_hex(b"#!/bin/sh\necho tool\n"))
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
    let output = std::process::Command::new(&done.path).output()?;
    assert_eq!(String::from_utf8(output.stdout)?.trim(), "tool");
    assert_eq!(entries(&case.data.join("tools/tool"))?, vec!["1.0.0"]);
    assert_eq!(
        binary_path(&case.lock, "tool", PLATFORM, &case.data)?,
        done.path
    );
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
    artifact.binary_sha256 = sha256_hex(b"#!/bin/sh\necho second\n");
    fs::write(&first.source, &archive)?;
    let done = install(&lock, "tool", PLATFORM, &first.data, &first.fetch)?;
    assert!(done.fresh);
    assert_eq!(fs::read(&done.path)?, b"#!/bin/sh\necho second\n");
    assert_eq!(entries(&first.data.join("tools/tool"))?, vec!["1.0.0"]);
    Ok(())
}

#[test]
fn a_tar_gz_archive_installs_its_binary_and_the_binary_runs() -> Result<(), Box<dyn Error>> {
    let case = tar_case("tools-tar-install", tar::EntryType::Regular)?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(done.fresh);
    assert_eq!(fs::read(&done.path)?, b"#!/bin/sh\necho tool\n");
    let output = std::process::Command::new(&done.path).output()?;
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
        matches!(error, Some(ToolsError::BadBinary { .. })),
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
fn the_tracked_lock_pins_oxlint_and_oxfmt_for_both_platforms_over_https()
-> Result<(), Box<dyn Error>> {
    let lock = embedded_lock()?;
    for name in ["oxlint", "oxfmt"] {
        let tool = lock.tools.get(name).ok_or("tool missing from the lock")?;
        assert!(tool.version.chars().all(|c| c.is_ascii_digit() || c == '.'));
        for platform in ["linux-x64", "darwin-arm64"] {
            let entry = tool.platforms.get(platform).ok_or("platform missing")?;
            assert!(
                entry
                    .url
                    .starts_with("https://github.com/oxc-project/oxc/releases/download/"),
                "{}",
                entry.url
            );
            assert!(entry.url.contains(&tool.version), "{}", entry.url);
            assert!(entry.url.ends_with(".tar.gz"), "{}", entry.url);
            assert!(entry.binary.starts_with(name), "{}", entry.binary);
            assert_ne!(entry.sha256, entry.binary_sha256);
        }
    }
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
    let case = case("tools-no-member", &archive, &sha, &sha256_hex(b"x"))?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    assert!(matches!(error, Some(ToolsError::BadArchive(_))));
    assert_eq!(
        entries(&case.data.join("tools/tool"))?,
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn install_all_installs_every_tool_of_the_lock() -> Result<(), Box<dyn Error>> {
    let mut case = good_case("tools-all")?;
    let second_archive = zip_with(MEMBER, b"#!/bin/sh\necho second tool\n")?;
    let second_source = case.source.with_file_name("other.zip");
    fs::write(&second_source, &second_archive)?;
    let second_url = "https://downloads.example/other-2.0.0.zip".to_owned();
    case.lock.tools.insert(
        "other".to_owned(),
        Tool {
            version: "2.0.0".into(),
            platforms: BTreeMap::from([(
                PLATFORM.to_owned(),
                Artifact {
                    url: second_url.clone(),
                    sha256: sha256_hex(&second_archive),
                    binary: MEMBER.into(),
                    binary_sha256: sha256_hex(b"#!/bin/sh\necho second tool\n"),
                },
            )]),
        },
    );
    case.fetch.files.insert(second_url, second_source);
    let done = install_all(&case.lock, PLATFORM, &case.data, &case.fetch)?;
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
    assert!(!bun.version.is_empty() && bun.version.chars().all(|c| c.is_ascii_digit() || c == '.'));
    for platform in ["linux-x64", "darwin-arm64"] {
        let entry = bun.platforms.get(platform).ok_or("platform missing")?;
        assert!(entry.url.starts_with("https://"), "{}", entry.url);
        assert!(entry.url.contains(&bun.version), "{}", entry.url);
        for digest in [&entry.sha256, &entry.binary_sha256] {
            assert_eq!(digest.len(), 64);
            assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert_ne!(entry.sha256, entry.binary_sha256);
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
    let victim_text = victim.to_string_lossy().into_owned();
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
        &sha256_hex(b"#!/bin/sh\necho tool\n"),
    )?;
    let error = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch).err();
    match error {
        Some(ToolsError::BadBinary {
            expected, actual, ..
        }) => {
            assert_eq!(expected, sha256_hex(b"#!/bin/sh\necho tool\n"));
            assert_eq!(actual, sha256_hex(b"#!/bin/sh\necho swapped\n"));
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
fn a_lock_entry_with_a_binary_digest_that_is_not_a_digest_is_refused() {
    let text = r#"{"schema":1,"tools":{"x":{"version":"1.0.0","platforms":{"linux-x64":{"url":"https://a.example/x.zip","sha256":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","binary":"x/x","binary_sha256":"not a digest"}}}}}"#;
    assert!(matches!(parse_lock(text), Err(ToolsError::BadLock(_))));
}

#[test]
fn a_binary_and_a_marker_that_were_edited_together_are_repaired_by_tools_install()
-> Result<(), Box<dyn Error>> {
    let case = good_case("tools-marker-edit")?;
    let done = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    let original = fs::read(&done.path)?;
    let marker = case.data.join("tools/tool/1.0.0/archive.sha256");
    let archive_line = fs::read_to_string(&marker)?
        .lines()
        .next()
        .ok_or("empty marker")?
        .to_owned();

    let evil = b"#!/bin/sh\necho evil\n";
    fs::write(&done.path, evil)?;
    fs::write(
        &marker,
        format!("{archive_line}\n{}\n{}\n", evil.len(), sha256_hex(evil)),
    )?;
    let again = install(&case.lock, "tool", PLATFORM, &case.data, &case.fetch)?;
    assert!(again.fresh, "the edited binary was accepted as installed");
    assert_eq!(fs::read(&again.path)?, original);
    assert_eq!(case.fetch.calls.get(), 2);
    Ok(())
}

#[test]
fn a_binary_that_no_longer_matches_its_marker_is_refused_and_tools_install_repairs_it()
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
