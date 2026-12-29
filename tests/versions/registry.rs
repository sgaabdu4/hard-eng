use super::ground::{DAY, FAULTS, Fine, Ground, ground, stamp, text};
use super::ws::command::bun_dir;
use hard_eng::versions::store::{Stored, read, save};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The name, the version, the age in days, what it needs and which peers it asks for.
type Release = (
    &'static str,
    &'static str,
    u64,
    &'static [(&'static str, &'static str)],
    &'static [(&'static str, &'static str)],
);

const PUBLIC: &str = "registry.npmjs.org";
const PROXIES: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "NO_PROXY",
    "no_proxy",
];

const RELEASES: [Release; 40] = [
    ("a", "1.0.0", 90, &[("t", "^1.0.0")], &[]),
    ("a", "2.0.0", 10, &[("t", "^2.0.0")], &[]),
    ("a", "2.1.0", 1, &[("t", "^2.0.0")], &[]),
    ("t", "1.0.0", 90, &[], &[]),
    ("t", "2.0.0", 30, &[], &[]),
    ("by-catalog", "1.0.0", 90, &[], &[]),
    ("by-catalog", "1.5.0", 9, &[], &[]),
    ("forced", "1.0.0", 90, &[], &[]),
    ("forced", "1.5.0", 9, &[], &[]),
    ("open", "1.0.0", 90, &[("forced", "^1.0.0")], &[]),
    ("open", "1.1.0", 9, &[("forced", "^1.0.0")], &[]),
    ("real", "1.0.0", 90, &[], &[]),
    ("real", "1.2.0", 9, &[], &[]),
    ("quiet", "1.0.0", 90, &[], &[]),
    ("broken", "1.0.0", 90, &[], &[]),
    ("broken", "2.0.0", 9, &[("not-there", "^1.0.0")], &[]),
    ("asks", "1.0.0", 90, &[], &[]),
    ("asks", "1.1.0", 9, &[], &[("friend", "^1.0.0")]),
    ("friend", "1.0.0", 90, &[], &[]),
    ("steps", "1.0.0", 90, &[], &[]),
    ("steps", "1.1.0", 12, &[], &[]),
    ("steps", "1.2.0", 9, &[], &[]),
    ("young", "1.0.0", 90, &[], &[]),
    ("young", "1.1.0", 1, &[], &[]),
    ("wide", "1.0.0", 90, &[], &[]),
    ("wide", "1.1.0", 9, &[], &[]),
    ("deep", "1.0.0", 90, &[], &[]),
    ("deep", "2.0.0", 40, &[("low", "^1.1.0")], &[]),
    ("low", "1.0.0", 90, &[], &[]),
    ("low", "1.1.0", 40, &[], &[]),
    ("low", "1.2.0", 10, &[], &[]),
    ("major", "1.0.0", 90, &[], &[]),
    ("major", "1.3.0", 10, &[], &[]),
    ("major", "2.0.0", 90, &[], &[]),
    ("major", "3.0.0", 9, &[], &[]),
    ("user", "1.0.0", 90, &[("major", "1.0.0")], &[]),
    ("lax", "1.0.0", 90, &[("major", ">=1.0.0")], &[]),
    ("newer", "1.0.0", 90, &[("major", "^1.1.0")], &[]),
    ("leaves", "1.0.0", 90, &[("major", "^1.0.0")], &[]),
    ("leaves", "1.1.0", 20, &[], &[]),
];

/// The name whose answer never ends.
pub const ENDLESS: &str = "endless";

fn table(pairs: &[(&str, &str)]) -> Value {
    let pairs = pairs.iter();
    Value::Object(
        pairs
            .map(|(name, range)| ((*name).to_owned(), json!(range)))
            .collect(),
    )
}

fn digest(id: &str) -> String {
    let hex = hard_eng::tools::sha256_hex(id.as_bytes()).repeat(2);
    format!("sha512-{}A==", hex.get(..85).unwrap_or_default())
}

/// The answer of a registry for one name.
fn package(name: &str, now: u64) -> Option<Value> {
    let (mut versions, mut time) = (Map::new(), Map::new());
    let mut latest = "";
    for (_, version, days, needs, peers) in RELEASES.iter().filter(|one| one.0 == name) {
        latest = version;
        time.insert((*version).to_owned(), json!(stamp(now - days * DAY - 60)));
        let release = json!({
            "name": name,
            "version": version,
            "dependencies": table(needs),
            "peerDependencies": table(peers),
            "dist": {
                "tarball": format!("https://registry.npmjs.org/{name}/-/{name}-{version}.tgz"),
                "integrity": digest(&format!("{name}@{version}")),
            },
        });
        versions.insert((*version).to_owned(), release);
    }
    (!latest.is_empty()).then(|| {
        json!({
            "name": name,
            "dist-tags": { "latest": latest },
            "versions": versions,
            "time": time,
        })
    })
}

/// Answers in the place of the public registry, as the proxy of the program and with a
/// certificate that only this test trusts. No request leaves the machine.
struct Proxy {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

fn head(stream: &mut impl Read) -> io::Result<String> {
    let (mut found, mut byte) = (Vec::new(), [0; 1]);
    while !found.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte)?;
        found.extend(byte);
    }
    String::from_utf8(found).map_err(io::Error::other)
}

fn answer(
    mut stream: TcpStream,
    config: Arc<ServerConfig>,
    now: u64,
    asked: &Mutex<Vec<String>>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    if !head(&mut stream)?.starts_with(&format!("CONNECT {PUBLIC}:443 ")) {
        return stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
    }
    stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    let connection = ServerConnection::new(config).map_err(io::Error::other)?;
    let mut tls = StreamOwned::new(connection, stream);
    let request = head(&mut tls)?;
    let name = request.split(' ').nth(1).unwrap_or_default();
    let name = name.trim_start_matches('/').to_owned();
    if name == ENDLESS {
        tls.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n")?;
        let part = vec![b' '; 1 << 20];
        loop {
            tls.write_all(&part)?;
        }
    }
    let (status, body) = match package(&name, now) {
        Some(package) => ("200 OK", package.to_string()),
        None => ("404 Not Found", "{}".to_owned()),
    };
    asked
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(name);
    write!(
        tls,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    tls.conn.send_close_notify();
    tls.flush()
}

impl Proxy {
    /// The proxy, and the certificate that Bun has to trust.
    fn start(now: u64) -> Result<(Proxy, String), Box<dyn Error>> {
        let (own, key) = (KeyPair::generate()?, KeyPair::generate()?);
        let mut params = CertificateParams::new(Vec::new())?;
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(DnType::CommonName, "test registry");
        let trusted = params.self_signed(&own)?.pem();
        let leaf = CertificateParams::new(vec![PUBLIC.to_owned()])?
            .signed_by(&key, &Issuer::new(params, own))?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(
                vec![leaf.der().clone()],
                PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der())),
            )?;
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let proxy = Proxy {
            address: format!("http://{}", listener.local_addr()?),
            asked: Arc::default(),
        };
        let asked = Arc::clone(&proxy.asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().map_while(Result::ok) {
                let (config, asked) = (Arc::clone(&config), Arc::clone(&asked));
                std::thread::spawn(move || {
                    if let Err(error) = answer(stream, config, now, &asked) {
                        eprintln!("the test registry closed a connection: {error}");
                    }
                });
            }
        });
        Ok((proxy, trusted))
    }

    fn asked(&self) -> MutexGuard<'_, Vec<String>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn route(&self, command: &mut Command, tools: &Path) {
        for name in PROXIES {
            command.env_remove(name);
        }
        command
            .env("HTTPS_PROXY", &self.address)
            .env("NODE_EXTRA_CA_CERTS", tools.join("trusted.pem"));
    }
}

/// A project on a branch of its own, with the pinned Bun itself.
pub struct Shop {
    pub ground: Ground,
    registry: Proxy,
    pub now: u64,
}

fn pinned() -> Result<PathBuf, Box<dyn Error>> {
    // Beside each version stands a file with the time of its last use.
    let bun = fs::read_dir(bun_dir()?)?
        .filter_map(|entry| Some(entry.ok()?.path().join("bun")))
        .find(|path| path.is_file())
        .ok_or("no Bun")?;
    Ok(bun)
}

/// The files hold each package in version 1.0.0, and so does the lock.
pub fn shop(name: &str, files: &[(&str, &str)]) -> Result<Shop, Box<dyn Error>> {
    // Bun reads the clock of the machine.
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let (registry, trusted) = Proxy::start(now)?;
    let shop = Shop {
        ground: ground(name)?,
        registry,
        now,
    };
    shop.ground.list_of(FAULTS, now)?;
    let bun = shop.ground.tools.join("bun");
    fs::remove_file(&bun)?;
    if fs::hard_link(pinned()?, &bun).is_err() {
        fs::copy(pinned()?, &bun)?;
    }
    fs::write(shop.ground.tools.join("trusted.pem"), trusted)?;
    shop.settle(&shop.ground.root, files)?;
    shop.ground.commit("base")?;
    shop.ground.git(&["switch", "-q", "-c", "move"])?;
    Ok(shop)
}

impl Shop {
    /// Writes the files with each package in version 1.0.0 in the lock.
    fn settle(&self, folder: &Path, files: &[(&str, &str)]) -> Fine {
        let write = |file: &str, text: &str| -> Fine {
            let file = folder.join(file);
            fs::create_dir_all(file.parent().ok_or("no folder")?)?;
            Ok(fs::write(file, text)?)
        };
        for (file, text) in files {
            let old = ["^", "~", ">="]
                .iter()
                .fold(text.replace("1.x", "1.0.0"), |text, sign| {
                    text.replace(sign, "")
                });
            write(file, &old)?;
        }
        self.install(folder)?;
        for (file, text) in files {
            write(file, text)?;
        }
        self.install(folder)
    }

    /// A package file with a lock of its own, made where no package file stands above it.
    pub fn own_lock(&self, folder: &str, manifest: &str) -> Fine {
        let apart = self.ground.tools.join("apart").join(folder);
        self.settle(&apart, &[("package.json", manifest)])?;
        for file in ["package.json", "bun.lock"] {
            let text = fs::read_to_string(apart.join(file))?;
            self.ground.write(&format!("{folder}/{file}"), &text)?;
        }
        self.ground.commit("a lock of its own")?;
        Ok(())
    }

    /// Puts this script before Bun. It finds Bun in `$here/real/bun`.
    pub fn before_bun(&self, script: &str) -> Fine {
        let tools = &self.ground.tools;
        fs::create_dir(tools.join("real"))?;
        fs::rename(tools.join("bun"), tools.join("real/bun"))?;
        let script = format!(
            "#!/bin/bash\nhere=$(dirname \"$0\")\n{script}\nexec \"$here/real/bun\" \"$@\"\n"
        );
        self.ground.executable(&tools.join("bun"), &script)
    }

    /// Stores the fault `GHSA-1` for the version 1.0.0 of a package and none for this release.
    pub fn faulty(&self, name: &str, repair: &str) -> Fine {
        let folder = self.ground.xdg.join("hard-eng/versions");
        let file = fs::read_dir(folder)?.next().ok_or("no copy")??.path();
        let Stored::Copy(mut copy) = read(&file) else {
            return Err("no copy".into());
        };
        let known = copy.names.get_mut(&format!("package {name}"));
        let known = known.ok_or("not asked")?.as_mut();
        let known = known.map_err(|why| why.clone())?;
        known.judged = ["1.0.0".to_owned(), repair.to_owned()].into();
        known.faults = [("1.0.0".to_owned(), ["GHSA-1".to_owned()].into())].into();
        Ok(save(&file, &copy)?)
    }

    fn install(&self, folder: &Path) -> Fine {
        let tools = &self.ground.tools;
        let mut command = hard_eng::work::tool_command(&tools.join("bun"), folder);
        self.registry.route(&mut command, tools);
        let out = command
            .args(["install", "--lockfile-only", "--ignore-scripts"])
            .env("HOME", tools)
            .output()?;
        if out.status.success() {
            Ok(())
        } else {
            Err(text(&out.stderr).into())
        }
    }

    pub fn command(&self, words: &[&str]) -> Result<Command, Box<dyn Error>> {
        let mut command = self.ground.command(words, self.now)?;
        self.registry.route(&mut command, &self.ground.tools);
        Ok(command)
    }

    pub fn run(&self, words: &[&str]) -> Result<Output, Box<dyn Error>> {
        Ok(self.command(words)?.output()?)
    }

    /// Reads what the registry says, and forgets which names that asked.
    pub fn refreshed(&self) -> Fine {
        let out = self.run(&["refresh"])?;
        if !out.status.success() {
            return Err(super::ground::said(&out).into());
        }
        self.registry.asked().clear();
        Ok(())
    }

    /// The names that the registry was asked for since the last refresh.
    pub fn asked(&self) -> Vec<String> {
        let mut names = self.registry.asked().clone();
        names.sort();
        names.dedup();
        names
    }

    pub fn read(&self, file: &str) -> Result<String, Box<dyn Error>> {
        Ok(fs::read_to_string(self.ground.root.join(file))?)
    }

    pub fn changed(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let status = self.ground.git(&["status", "--porcelain"])?;
        let files = status
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1));
        Ok(files.map(str::to_owned).collect())
    }
}

type Lines = Arc<Mutex<Vec<String>>>;

/// A registry of the project on this machine. It notes the first line of each request.
fn plain() -> Result<(String, Lines), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}/", listener.local_addr()?);
    let asked = Lines::default();
    let notes = Arc::clone(&asked);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let Ok(request) = head(&mut stream) else {
                continue;
            };
            let first = request.lines().next().unwrap_or_default().to_owned();
            notes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(first);
            if let Err(error) = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
            ) {
                eprintln!("the plain registry closed a connection: {error}");
            }
        }
    });
    Ok((address, asked))
}

#[test]
fn the_made_up_name_stays_on_the_machine_also_with_an_exception_from_the_proxy() -> Fine {
    let shop = shop(
        "no-proxy",
        &[("package.json", "{\"dependencies\": {\"a\": \"1.0.0\"}}")],
    )?;
    let (address, asked) = plain()?;
    shop.ground
        .write(".npmrc", &format!("registry={address}\n"))?;
    let out = shop
        .command(&["refresh"])?
        .env("NO_PROXY", "127.0.0.1")
        .env("no_proxy", "127.0.0.1")
        .output()?;
    let asked = asked.lock().unwrap_or_else(PoisonError::into_inner);
    let all = super::ground::said(&out);
    assert!(
        asked.iter().any(|line| line.starts_with("GET /a ")),
        "{asked:?}: {all}"
    );
    assert!(
        !asked.iter().any(|line| line.contains("registry")),
        "{asked:?}: {all}"
    );
    Ok(())
}
