mod named;
mod own;
mod scratch;

use hard_eng::tools::{Artifact, Https, Lock, Tool, content_hash, install, sha256_hex};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PROXY_VARIABLES: [&str; 6] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

struct Authority {
    pem: String,
    issuer: Issuer<'static, KeyPair>,
}

fn authority(name: &str) -> Result<Authority, Box<dyn Error>> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::new(Vec::new())?;
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.distinguished_name.push(DnType::CommonName, name);
    let pem = params.self_signed(&key)?.pem();
    Ok(Authority {
        pem,
        issuer: Issuer::new(params, key),
    })
}

fn server(authority: &Authority) -> Result<Arc<ServerConfig>, Box<dyn Error>> {
    let key = KeyPair::generate()?;
    let names = ["github.com", "registry.npmjs.org", "downloads.example"].map(str::to_owned);
    let names = names.to_vec();
    let leaf = CertificateParams::new(names)?.signed_by(&key, &authority.issuer)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )?;
    Ok(Arc::new(config))
}

fn head(stream: &mut impl Read) -> io::Result<String> {
    let mut found = Vec::new();
    let mut byte = [0u8; 1];
    while !found.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte)?;
        found.extend_from_slice(&byte);
    }
    String::from_utf8(found).map_err(io::Error::other)
}

#[derive(Clone, Copy)]
enum Answer {
    Refused(&'static str),
    /// The connection ends in the middle of the file.
    Cut,
    Whole,
}

fn serve(
    mut stream: TcpStream,
    config: Arc<ServerConfig>,
    body: &[u8],
    answer: Answer,
    seen: &Mutex<Vec<String>>,
    asked: &Mutex<Vec<String>>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let request = head(&mut stream)?;
    if let Ok(mut seen) = seen.lock() {
        seen.push(request.lines().next().unwrap_or_default().to_owned());
    }
    stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    let connection = ServerConnection::new(config).map_err(io::Error::other)?;
    let mut tls = StreamOwned::new(connection, stream);
    let request = head(&mut tls)?;
    if let Ok(mut asked) = asked.lock() {
        asked.push(request.lines().next().unwrap_or_default().to_owned());
    }
    let length = body.len();
    let (status, body) = match answer {
        Answer::Refused(status) => (status, body),
        Answer::Cut => ("200 OK", body.get(..length / 2).unwrap_or_default()),
        Answer::Whole => ("200 OK", body),
    };
    write!(
        tls,
        "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    )?;
    tls.write_all(body)?;
    tls.conn.send_close_notify();
    tls.flush()
}

struct Proxy {
    address: String,
    seen: Arc<Mutex<Vec<String>>>,
    /// The first line of each request inside its connection.
    asked: Arc<Mutex<Vec<String>>>,
}

impl Proxy {
    fn start(authority: &Authority, body: &[u8]) -> Result<Proxy, Box<dyn Error>> {
        Self::answering(authority, body, &[])
    }

    /// It gives these answers first, then the whole file each time.
    fn answering(
        authority: &Authority,
        body: &[u8],
        first: &[Answer],
    ) -> Result<Proxy, Box<dyn Error>> {
        let first = first.to_vec();
        let config = server(authority)?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = format!("http://{}", listener.local_addr()?);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let inside = Arc::clone(&asked);
        let body = body.to_vec();
        std::thread::spawn(move || {
            let answers = first.into_iter().chain(std::iter::repeat(Answer::Whole));
            for (stream, answer) in listener.incoming().map_while(Result::ok).zip(answers) {
                if let Err(error) =
                    serve(stream, Arc::clone(&config), &body, answer, &record, &inside)
                {
                    eprintln!("the test proxy closed a connection: {error}");
                }
            }
        });
        Ok(Proxy {
            address,
            seen,
            asked,
        })
    }

    fn seen(&self) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(self.seen.lock().map_err(|_| "a poisoned lock")?.clone())
    }

    fn route(&self, command: &mut Command, certificates: Option<&Path>) {
        for name in PROXY_VARIABLES {
            command.env(name, &self.address);
        }
        command.env("NO_PROXY", "").env("no_proxy", "");
        match certificates {
            Some(path) => command.env("SSL_CERT_FILE", path),
            None => command.env_remove("SSL_CERT_FILE"),
        };
    }

    fn tools_install(
        &self,
        data: &Path,
        certificates: Option<&Path>,
    ) -> Result<Output, Box<dyn Error>> {
        let mut command = named::named(env!("CARGO_BIN_EXE_hard-eng"));
        command
            .args(["tools", "install"])
            .env("XDG_DATA_HOME", data);
        self.route(&mut command, certificates);
        Ok(command.output()?)
    }
}

fn refusal(output: Output) -> Result<String, Box<dyn Error>> {
    let text = String::from_utf8(output.stderr)?;
    if output.status.success() {
        return Err(format!("the install passed: {text}").into());
    }
    Ok(text)
}

#[test]
fn a_named_certificate_is_trusted_and_a_wrong_sha_256_is_still_refused()
-> Result<(), Box<dyn Error>> {
    let root = scratch("tls-named")?;
    let signer = authority("test proxy")?;
    let body = b"not the pinned release";
    let proxy = Proxy::start(&signer, body)?;
    let bundle = root.join("bundle.pem");
    let other = authority("another test issuer")?;
    fs::write(&bundle, format!("a comment\n{}\n{}", other.pem, signer.pem))?;
    let data = root.join("data");
    let text = refusal(proxy.tools_install(&data, Some(&bundle))?)?;
    let sent = format!("has SHA-256 {}", sha256_hex(body));
    assert!(text.contains(&sent), "{text}");
    assert!(text.contains("Nothing was installed"), "{text}");
    let asked = [
        "github.com",
        "registry.npmjs.org",
        "github.com",
        "files.pythonhosted.org",
        "files.pythonhosted.org",
        "github.com",
        "github.com",
        "files.pythonhosted.org",
        "registry.npmjs.org",
        "github.com",
        "files.pythonhosted.org",
        "registry.npmjs.org",
        "github.com",
        "github.com",
        "github.com",
        "files.pythonhosted.org",
        "files.pythonhosted.org",
        "files.pythonhosted.org",
        "github.com",
        "files.pythonhosted.org",
        "registry.npmjs.org",
        "files.pythonhosted.org",
        "github.com",
        "github.com",
        "github.com",
        "files.pythonhosted.org",
        "github.com",
    ]
    .map(|host| format!("CONNECT {host}:443 HTTP/1.1"));
    assert_eq!(proxy.seen()?, asked);
    assert!(text.ends_with("Missing: actionlint, agent-browser, bun, click, coverage, dart-decimate, deno, deptry, fallow, flutter_skill_lints, iniconfig, jscpd, kingfisher, opengrep, osv-scanner, packaging, pluggy, pygments, pyrefly, pytest, react-doctor, requirements-parser, ruff, semgrep-rules, shellcheck, vulture, zizmor. Fix each line above, then run hard-eng tools install again.\n"), "{text}");
    assert!(!data.join("hard-eng/tools").exists());
    Ok(())
}

#[test]
fn an_issuer_that_the_machine_does_not_name_is_refused() -> Result<(), Box<dyn Error>> {
    let root = scratch("tls-unknown")?;
    let proxy = Proxy::start(&authority("test proxy")?, b"never sent")?;
    let other = root.join("other.pem");
    fs::write(&other, authority("another test issuer")?.pem)?;
    for certificates in [None, Some(Path::new("")), Some(other.as_path())] {
        let data = root.join("data");
        let text = refusal(proxy.tools_install(&data, certificates)?)?;
        assert!(text.contains("UnknownIssuer"), "{certificates:?}: {text}");
        let names_file = text.contains("only the certificates in") && text.contains("other.pem");
        assert_eq!(
            names_file,
            certificates == Some(other.as_path()),
            "{certificates:?}: {text}"
        );
        assert!(!data.join("hard-eng/tools").exists(), "{certificates:?}");
    }
    assert_eq!(proxy.seen()?.len(), 81);
    Ok(())
}

#[test]
fn a_certificate_file_that_cannot_be_used_in_full_is_refused_by_name_before_any_request()
-> Result<(), Box<dyn Error>> {
    let root = scratch("tls-bad-file")?;
    let signer = authority("test proxy")?;
    let proxy = Proxy::start(&signer, b"never sent")?;
    let block =
        |body: &str| format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----\n");
    let not_a_certificate = block("bm90IGEgY2VydGlmaWNhdGU=");
    let good = &signer.pem;
    let one_line = signer.pem.replace('\n', "\\n");
    let joined = signer.pem.replace('\n', "");
    let unended = good.replace("-----END CERTIFICATE-----\n", "");
    let files = [
        ("escaped.pem", one_line, "not valid PEM"),
        ("joined.pem", joined, "not valid PEM"),
        (
            "unended.pem",
            format!("{unended}-----BEGIN OTHER-----\nbm90\n-----END OTHER-----\n{good}"),
            "a certificate block in it has no end",
        ),
        ("empty.pem", String::new(), "holds no certificate"),
        (
            "text.pem",
            "not a certificate\n".into(),
            "holds no certificate",
        ),
        (
            "cut.pem",
            "-----BEGIN CERTIFICATE-----\nbm90\n".into(),
            "not valid PEM",
        ),
        ("base64.pem", block("!!!!"), "not valid PEM"),
        (
            "der.pem",
            not_a_certificate.clone(),
            "certificate 1 in it cannot be read",
        ),
        (
            "half.pem",
            format!("{good}{not_a_certificate}"),
            "certificate 2 in it cannot be read",
        ),
    ];
    let mut cases = vec![
        ("absent.pem", "(os error 2)"),
        ("folder.pem", "(os error 21)"),
    ];
    fs::create_dir(root.join("folder.pem"))?;
    for (name, content, reason) in files {
        fs::write(root.join(name), content)?;
        cases.push((name, reason));
    }
    for (name, reason) in cases {
        let data = root.join("data");
        let text = refusal(proxy.tools_install(&data, Some(&root.join(name)))?)?;
        for part in [name, "SSL_CERT_FILE", "Nothing was downloaded", reason] {
            assert!(text.contains(part), "{name} lacks {part:?}: {text}");
        }
        // One line for each tool that no name is needed for, and one that names them again.
        let lock = hard_eng::tools::embedded_lock()?;
        let tools = lock.tools.values().filter(|tool| !tool.by_name).count();
        assert_eq!(text.lines().count(), tools + 1, "{name}: {text}");
        let is_short = text.lines().all(|line| line.len() < 420);
        assert!(is_short, "{name} prints file content: {text}");
        for content in ["45, 45, 45", "-----", "67, 69, 82"] {
            assert!(!text.contains(content), "{name} prints {content:?}: {text}");
        }
        assert!(!data.join("hard-eng/tools").exists(), "{name}");
    }
    assert_eq!(proxy.seen()?, Vec::<String>::new());
    Ok(())
}

const CHILD: &str = "TOOLS_TLS_CHILD";
const ADDRESS: &str = "https://downloads.example/tool-1.0.0.zip";

fn pinned_zip(root: &Path) -> Result<(Vec<u8>, String), Box<dyn Error>> {
    let tool = b"#!/bin/sh\necho tool\n";
    let mut writer = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    writer.start_file("pack/tool-bin", zip::write::SimpleFileOptions::default())?;
    writer.write_all(tool)?;
    let unpacked = root.join("unpacked");
    fs::create_dir_all(&unpacked)?;
    fs::write(unpacked.join("tool-bin"), tool)?;
    Ok((writer.finish()?.into_inner(), content_hash(&unpacked)?))
}

fn install_over_https(root: &Path) -> Result<(), Box<dyn Error>> {
    let artifact = Artifact {
        programs: Vec::new(),
        url: ADDRESS.to_owned(),
        sha256: fs::read_to_string(root.join("sha256"))?,
        root: "pack/".into(),
        binary: "tool-bin".into(),
        content_sha256: fs::read_to_string(root.join("content_sha256"))?,
        bare: false,
        into: String::new(),
        more: Vec::new(),
    };
    let lock = Lock {
        schema: 1,
        tools: BTreeMap::from([(
            "tool".to_owned(),
            Tool {
                only: std::collections::BTreeSet::new(),
                by_name: false,
                more: Vec::new(),
                version: "1.0.0".into(),
                platforms: BTreeMap::from([("linux-x64".to_owned(), artifact)]),
            },
        )]),
    };
    let done = install(&lock, "tool", "linux-x64", &root.join("data"), &Https)?;
    assert!(done.fresh);
    Ok(())
}

#[test]
fn a_named_certificate_installs_the_file_that_has_the_pinned_sha_256() -> Result<(), Box<dyn Error>>
{
    if let Some(root) = std::env::var_os(CHILD) {
        return install_over_https(Path::new(&root));
    }
    let test = "a_named_certificate_installs_the_file_that_has_the_pinned_sha_256";
    let seen = installed_through("tls-install", test, &[])?;
    assert_eq!(seen, ["CONNECT downloads.example:443 HTTP/1.1"]);
    Ok(())
}

/// Several jobs of one run ask a server in the same second, and it refuses some of them.
#[test]
fn a_busy_server_and_a_cut_connection_are_tried_again() -> Result<(), Box<dyn Error>> {
    if let Some(root) = std::env::var_os(CHILD) {
        return install_over_https(Path::new(&root));
    }
    let first = [
        Answer::Refused("429 Too Many Requests"),
        Answer::Refused("503 Service Unavailable"),
        Answer::Cut,
    ];
    let test = "a_busy_server_and_a_cut_connection_are_tried_again";
    assert_eq!(
        installed_through("tls-install-busy", test, &first)?.len(),
        4
    );
    Ok(())
}

/// The requests of an install that `test` makes when it runs again as a child.
fn installed_through(
    name: &str,
    test: &str,
    first: &[Answer],
) -> Result<Vec<String>, Box<dyn Error>> {
    let root = scratch(name)?;
    let (archive, content) = pinned_zip(&root)?;
    fs::write(root.join("sha256"), sha256_hex(&archive))?;
    fs::write(root.join("content_sha256"), content)?;
    let signer = authority("test proxy")?;
    let bundle = root.join("bundle.pem");
    fs::write(&bundle, &signer.pem)?;
    let proxy = Proxy::answering(&signer, &archive, first)?;
    let mut child = Command::new(std::env::current_exe()?);
    child
        .args(["--exact", &own::name(module_path!(), test)])
        .env(CHILD, &root);
    proxy.route(&mut child, Some(&bundle));
    let output = child.output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8(output.stdout)?
    );
    assert_eq!(
        fs::read(root.join("data/tools/tool/1.0.0/tool-bin"))?,
        b"#!/bin/sh\necho tool\n"
    );
    proxy.seen()
}

#[test]
fn the_approved_lock_file_is_the_one_of_the_latest_release_of_the_host()
-> Result<(), Box<dyn Error>> {
    let root = scratch("tls-approved")?;
    let digest = "a".repeat(64);
    let of = |version: &str| {
        format!(
            "hard-eng-lock 1\nlinux-x64 {digest} {digest} https://github.com/o/he/releases/download/hard-eng-{version}/hard-eng-{version}-linux-x64.gz\n"
        )
    };
    let signer = authority("test proxy")?;
    let bundle = root.join("bundle.pem");
    fs::write(&bundle, &signer.pem)?;
    let proxy = Proxy::start(&signer, of("1.2.0").as_bytes())?;
    let project = root.join("project");
    fs::create_dir_all(project.join(".he"))?;
    fs::write(project.join(".he/hard-eng.lock"), of("1.1.0"))?;
    let mut command = named::named(env!("CARGO_BIN_EXE_hard-eng"));
    command
        .args(["hook", "ask-approved"])
        .env("XDG_DATA_HOME", root.join("data"))
        .env_remove("HARD_ENG_TEST_APPROVED")
        .current_dir(&project);
    proxy.route(&mut command, Some(&bundle));
    let out = command.output()?;
    assert!(out.status.success(), "{}", String::from_utf8(out.stderr)?);
    let kept = root.join("data/hard-eng/approved/o/he/hard-eng.lock");
    assert_eq!(fs::read_to_string(kept)?, of("1.2.0"));
    let asked = proxy.asked.lock().map_err(|_| "a poisoned lock")?.clone();
    let wanted = "GET /o/he/releases/latest/download/hard-eng.lock HTTP/1.1";
    assert_eq!(asked, [wanted]);
    Ok(())
}
