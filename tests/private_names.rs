mod faults;
mod scratch;
mod ws;

use faults::NONE_KNOWN;
use hard_eng::record::Outcome;
use scratch::scratch;
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use ws::{Repo, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const PRIVATE: &str = "@acme/tool";
const AT_ACME: &str = "https://npm.acme.test/@acme/tool/-/tool-1.0.0.tgz";

/// A registry, or the proxy of a person. It keeps the first line of each request.
struct Listener {
    address: String,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Listener {
    /// Answers for each package of version 1.0.0 that it was published at this time.
    fn start(published: &'static str) -> Result<Listener, Box<dyn Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}", listener.local_addr()?);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&heard);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                // Kept before the answer, because the program can end as soon as it has one.
                let keep = |first: &str| {
                    if let Ok(mut heard) = kept.lock() {
                        heard.push(first.to_owned());
                    }
                };
                if answer(stream, published, &keep).is_err() {
                    keep("");
                }
            }
        });
        Ok(Listener { address, heard })
    }

    fn heard(&self) -> Vec<String> {
        self.heard
            .lock()
            .map_or_else(|_| vec!["broken".to_owned()], |heard| heard.clone())
    }
}

fn answer(mut stream: TcpStream, published: &str, keep: &dyn Fn(&str)) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let (mut head, mut part) = (Vec::new(), [0; 1024]);
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        match stream.read(&mut part)? {
            0 => break,
            count => head.extend(&part[..count]),
        }
    }
    let head = String::from_utf8(head).unwrap_or_default();
    let first = head.lines().next().unwrap_or_default();
    keep(first);
    let Some(name) = first
        .strip_prefix("GET /")
        .and_then(|rest| rest.split(' ').next())
    else {
        stream.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(());
    };
    let name = name.replace("%2f", "/");
    let body = format!(
        r#"{{"name":"{name}","dist-tags":{{"latest":"1.0.0"}},"versions":{{"1.0.0":{{"name":"{name}","version":"1.0.0","dist":{{"tarball":"http://t.test/t.tgz","integrity":"sha512-{name}"}}}}}},"time":{{"1.0.0":"{published}"}}}}"#
    );
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(())
}

/// The pinned Bun itself, beside the stand-ins of the scanners.
fn tools(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let tools = scratch(name)?;
    let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scanners");
    for scanner in ["kingfisher", "osv-scanner"] {
        symlink(known.join(scanner), tools.join(scanner))?;
    }
    let lock = hard_eng::tools::embedded_lock()?;
    let platform = hard_eng::tools::platform().ok_or("no platform")?;
    let data = match std::env::var_os("HARD_ENG_TEST_DATA_HOME") {
        Some(home) => PathBuf::from(home).join("hard-eng"),
        None => hard_eng::tools::data_dir_from_env()?,
    };
    symlink(
        hard_eng::tools::binary_path(&lock, "bun", platform, &data)?,
        tools.join("bun"),
    )?;
    Ok(tools)
}

/// A project whose change adds one package from this address.
fn adds(name: &str, package: &str, address: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = ready(name)?;
    let entry = format!(
        "    \"{package}\": [\"{package}@1.0.0\", \"{address}\", {{}}, \"sha512-{package}\"],\n"
    );
    repo.edit("bun.lock", |text| {
        text.replacen(
            "  \"packages\": {\n",
            &format!("  \"packages\": {{\n{entry}"),
            1,
        )
    })?;
    faults::store_list(&repo.xdg, NONE_KNOWN, 0)?;
    Ok(repo)
}

fn refresh(repo: &Repo, tools: &Path, proxy: Option<&str>) -> Result<Output, Box<dyn Error>> {
    let mut program = ws::program()?;
    for name in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        program.env_remove(name);
    }
    if let Some(proxy) = proxy {
        program.env("HTTPS_PROXY", proxy).env("HTTP_PROXY", proxy);
    }
    Ok(program
        .args(["packages", "refresh", "--base", &repo.base])
        .env("XDG_DATA_HOME", &repo.xdg)
        .env("HOME", tools)
        .env("HARD_ENG_TEST_SCANNERS", tools)
        .current_dir(&repo.root)
        .output()?)
}

const OLD: &str = "2018-04-09T01:10:45.796Z";

#[test]
fn a_package_of_another_registry_is_never_named_to_the_public_one() -> Fine {
    let tools = tools("private-names-tools")?;
    for (case, package, address) in [
        ("scope", PRIVATE, AT_ACME),
        (
            "plain",
            "acme-tool",
            "https://npm.acme.test/acme-tool/-/acme-tool-1.0.0.tgz",
        ),
        (
            "like-npm",
            "acme-tool",
            "https://registry.npmjs.org.acme.test/acme-tool.tgz",
        ),
        (
            "user",
            "acme-tool",
            "https://registry.npmjs.org@npm.acme.test/acme-tool.tgz",
        ),
        ("no-address", "acme-tool", "acme"),
        ("no-scheme", "acme-tool", "registry.npmjs.org"),
    ] {
        let proxy = Listener::start(OLD)?;
        let repo = adds(&format!("private-names-{case}"), package, address)?;
        let out = refresh(&repo, &tools, Some(&proxy.address))?;
        let said = text(&out.stderr);
        assert_eq!(proxy.heard(), Vec::<String>::new(), "{case}: {said}");
        assert!(!out.status.success(), "{case}");
        for needle in [
            &format!("{package}@1.0.0"),
            "registry.npmjs.org",
            "Next step",
        ] {
            assert!(said.contains(needle), "{case}: no {needle} in {said}");
        }
    }
    Ok(())
}

#[test]
fn the_public_registry_with_a_dot_at_its_end_is_still_the_public_one() -> Fine {
    let tools = tools("private-names-dot-tools")?;
    let proxy = Listener::start(OLD)?;
    let repo = adds("private-names-dot", PRIVATE, AT_ACME)?;
    fs::write(
        repo.root.join(".npmrc"),
        "@acme:registry=https://registry.npmjs.org./\n",
    )?;
    let out = refresh(&repo, &tools, Some(&proxy.address))?;
    assert_eq!(proxy.heard(), Vec::<String>::new());
    assert!(!out.status.success());
    Ok(())
}

#[test]
fn a_package_of_the_public_registry_is_asked_there() -> Fine {
    let tools = tools("private-names-public-tools")?;
    for (case, address) in [
        ("none", ""),
        (
            "npm",
            "https://registry.npmjs.org/left-pad/-/left-pad-1.0.0.tgz",
        ),
        (
            "yarn",
            "https://registry.yarnpkg.com/left-pad/-/left-pad-1.0.0.tgz#a1",
        ),
    ] {
        let proxy = Listener::start(OLD)?;
        let repo = adds(&format!("private-names-public-{case}"), "left-pad", address)?;
        let out = refresh(&repo, &tools, Some(&proxy.address))?;
        assert!(!out.status.success());
        let heard = proxy.heard();
        assert!(
            heard
                .iter()
                .any(|line| line.contains("registry.npmjs.org:443")),
            "{case}: {heard:?} {}",
            text(&out.stderr)
        );
    }
    Ok(())
}

#[test]
fn a_private_package_is_asked_at_the_registry_that_the_settings_name() -> Fine {
    let tools = tools("private-names-set-tools")?;
    let registry = Listener::start(OLD)?;
    let at = &registry.address;
    for (case, file, setting) in [
        ("scope", ".npmrc", format!("@acme:registry={at}/\n")),
        ("all", ".npmrc", format!("registry={at}/\n")),
        (
            "bunfig",
            "bunfig.toml",
            format!("[install.scopes]\nacme = \"{at}/\"\n"),
        ),
        (
            "env",
            ".env",
            format!("NPM_CONFIG_REGISTRY={at}/\nNO_PROXY=*\nno_proxy=*\n"),
        ),
    ] {
        let repo = adds(&format!("private-names-set-{case}"), PRIVATE, AT_ACME)?;
        if !repo.root.join(file).exists() {
            fs::write(repo.root.join(file), "")?;
        }
        repo.append(file, &setting)?;
        let out = refresh(&repo, &tools, None)?;
        assert!(out.status.success(), "{case}: {}", text(&out.stderr));
        assert!(
            text(&out.stdout).contains("1 release time stored"),
            "{case}"
        );
        repo.run("check")?;
        let records = repo.records(&["packages"])?;
        let result = records.get("packages").map(|record| record.result);
        assert_eq!(result, Some(Outcome::Success), "{case}");
    }
    assert!(
        registry
            .heard()
            .iter()
            .all(|line| line.starts_with("GET /@acme%2ftool "))
    );
    Ok(())
}

#[test]
fn a_time_from_the_registry_of_one_project_counts_for_no_other() -> Fine {
    let tools = tools("private-names-other-tools")?;
    let registry = Listener::start(OLD)?;
    let first = adds("private-names-first", "left-pad", "")?;
    fs::write(
        first.root.join(".env"),
        format!("NPM_CONFIG_REGISTRY={}/\n", registry.address),
    )?;
    let out = refresh(&first, &tools, None)?;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let own = first.run("check")?;
    assert!(
        !text(&own.stderr).contains("no-release-time"),
        "{}",
        text(&own.stderr)
    );

    let mut second = adds("private-names-second", "left-pad", "")?;
    second.xdg.clone_from(&first.xdg);
    let other = second.run("check")?;
    let said = format!("{}{}", text(&other.stdout), text(&other.stderr));
    assert!(said.contains("packages (no-release-time)"), "{said}");
    Ok(())
}

#[test]
fn a_package_is_named_to_nobody_when_its_registry_is_not_known() -> Fine {
    let tools = scratch("private-names-silent-tools")?;
    let bun = tools.join("bun");
    fs::write(&bun, "#!/bin/sh\necho \"$2\" >> \"$HOME/asked\"\n")?;
    fs::set_permissions(&bun, fs::Permissions::from_mode(0o755))?;
    let repo = adds("private-names-silent", PRIVATE, AT_ACME)?;
    let out = refresh(&repo, &tools, None)?;
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("is not known"),
        "{}",
        text(&out.stderr)
    );
    let asked = fs::read_to_string(tools.join("asked"))?;
    assert!(!asked.contains("@acme/tool"), "{asked}");
    Ok(())
}
