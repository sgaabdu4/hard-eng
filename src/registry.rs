//! Which registry Bun would ask for a package, learned without a request that leaves the machine.
use crate::packages::tool;
use crate::work;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// The public registry, as Bun names it to a proxy.
pub(crate) const PUBLIC: &str = "registry.npmjs.org:443";
const PUBLIC_HOSTS: [&str; 2] = ["registry.npmjs.org", "registry.yarnpkg.com"];
const PROXY_NAMES: [&str; 4] = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];
const LIMIT: Duration = Duration::from_secs(10);
const STEP: Duration = Duration::from_millis(1);

/// The settings name a registry for a scope or for all packages, never for one package.
pub(crate) fn scope(name: &str) -> &str {
    match name.split_once('/') {
        Some((scope, _)) => scope,
        None => "",
    }
}

/// The host of an address in the lock, when it is not the public registry. An empty address is
/// how Bun writes the public one.
pub(crate) fn elsewhere(address: &str) -> Option<String> {
    if address.is_empty() {
        return None;
    }
    let rest = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"));
    let host = rest.map_or(address, |rest| {
        rest.split(['/', '?', '#', '\\']).next().unwrap_or(rest)
    });
    // A login stands before the last `@`, and it is not for a line or a stored copy.
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    if rest.is_some() && PUBLIC_HOSTS.contains(&host) {
        return None;
    }
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._:[]".contains(&byte);
    let has_port = |(_, port): (&str, &str)| port.bytes().all(|byte| byte.is_ascii_digit());
    let is_read = rest.is_some()
        && host.bytes().all(is_plain)
        && (host.ends_with(']') || host.rsplit_once(':').is_none_or(has_port));
    let shown = if is_read {
        host
    } else {
        "an address that is not read"
    };
    Some(shown.to_owned())
}

pub(crate) fn is_public(registry: &str) -> bool {
    let host = registry.strip_prefix("http://").unwrap_or(registry);
    let host = host.split(':').next().unwrap_or(host);
    // The dot marks a full host name and leads to the same host.
    PUBLIC_HOSTS.contains(&host.strip_suffix('.').unwrap_or(host))
}

/// The registry that Bun asks for the packages of a scope, with every setting that Bun reads.
/// Bun gets a proxy on this machine that notes the host and refuses, and a package name that is
/// made up.
pub(crate) fn asked(bun: &Path, root: &Path, scope: &str) -> Result<String, String> {
    let failed = |error: std::io::Error| format!("the registry is not known: {}", error.kind());
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(failed)?;
    listener.set_nonblocking(true).map_err(failed)?;
    let proxy = format!("http://{}", listener.local_addr().map_err(failed)?);
    let name = if scope.is_empty() {
        "registry".to_owned()
    } else {
        format!("{scope}/registry")
    };
    let mut command = tool(bun, root, &work::os(&["info", &name, "--json"]));
    for name in PROXY_NAMES {
        command.env(name, &proxy);
    }
    // These win over the ones in a `.env` file.
    command.env("NO_PROXY", "").env("no_proxy", "");
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Bun cannot start: {}", error.kind()))?;
    let stream = first(&listener, &mut child);
    let host = stream.and_then(|stream| host(stream).ok().flatten());
    // The answer is there, or none comes: Bun has nothing more to do.
    let _ = child.kill();
    child.wait().map_err(failed)?;
    host.ok_or_else(|| "the registry that Bun would ask is not known".to_owned())
}

fn first(listener: &TcpListener, child: &mut Child) -> Option<TcpStream> {
    let start = Instant::now();
    loop {
        let has_ended = !matches!(child.try_wait(), Ok(None));
        if let Ok((stream, _)) = listener.accept() {
            return Some(stream);
        }
        if has_ended || start.elapsed() > LIMIT {
            return None;
        }
        std::thread::sleep(STEP);
    }
}

fn host(mut stream: TcpStream) -> std::io::Result<Option<String>> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(LIMIT))?;
    let (mut head, mut part) = (Vec::new(), [0; 1024]);
    while !head.contains(&b'\n') && head.len() < 16_384 {
        match stream.read(&mut part)? {
            0 => break,
            count => head.extend(part.iter().take(count)),
        }
    }
    let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n");
    let head = String::from_utf8(head).unwrap_or_default();
    let mut words = head.lines().next().unwrap_or_default().split(' ');
    Ok(match (words.next(), words.next()) {
        (Some("CONNECT"), Some(host)) => Some(host.to_owned()),
        (Some("GET"), Some(address)) => address
            .strip_prefix("http://")
            .and_then(|rest| rest.split('/').next())
            .map(|host| format!("http://{host}")),
        _ => None,
    })
}
