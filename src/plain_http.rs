//! Rule `plain-http-address`: a settings file of an environment names a hosted address with TLS.

use crate::git::Change;
use crate::recordings::{Finding, Found};
use crate::work::has_modules_folder;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;

pub(crate) const RULE: &str = "plain-http-address";
const SCHEME: &str = "http://";
const ENDINGS: [&str; 9] = [
    "json",
    "yaml",
    "yml",
    "env",
    "toml",
    "properties",
    "ts",
    "js",
    "xml",
];
/// Ends of names that no public server has, and the names that are kept for examples.
const PRIVATE: [&str; 10] = [
    "local",
    "svc",
    "test",
    "localhost",
    "internal",
    "example",
    "invalid",
    "example.com",
    "example.net",
    "example.org",
];
/// Hosts whose addresses name a document format and are never asked.
const NAMESPACES: [&str; 14] = [
    "www.w3.org",
    "schemas.xmlsoap.org",
    "schemas.android.com",
    "schemas.microsoft.com",
    "schemas.openxmlformats.org",
    "xmlns.com",
    "purl.org",
    "www.sitemaps.org",
    "java.sun.com",
    "maven.apache.org",
    "www.apple.com",
    "json-schema.org",
    "hl7.org",
    "home.arpa",
];

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A file that holds the settings of one environment, or the example of one.
fn is_settings(path: &str) -> bool {
    let file = name(path);
    if has_modules_folder(path) {
        return false;
    }
    let is_dotenv = file == ".env" || file.starts_with(".env.") || file.ends_with(".env");
    let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
    let is_in = folders.split('/').any(|part| part == "environments");
    let ending = file.rsplit_once('.').map(|(_, ending)| ending);
    is_dotenv || is_in && ending.is_some_and(|ending| ENDINGS.contains(&ending))
}

/// The environment `local` is the machine of the person who works.
fn is_local_environment(path: &str) -> bool {
    let file = name(path);
    let words: Vec<&str> = file.split('.').collect();
    let is_named = match words.as_slice() {
        ["local", ..] => true,
        ["", "env", rest @ ..] => rest.contains(&"local"),
        [_, rest @ .., _] => rest.contains(&"local"),
        _ => false,
    };
    is_named || path.contains("environments/local/")
}

pub(crate) fn reads(changes: &[Change]) -> bool {
    let mut left = changes.iter().filter(|change| !change.deleted);
    left.any(|change| is_settings(&change.path))
}

pub(crate) fn judge(
    root: &Path,
    changes: &[Change],
    is_fresh: impl Fn(&str, u32) -> bool,
) -> Found {
    let mut found = Found::default();
    let files = changes
        .iter()
        .filter(|change| !change.deleted)
        .map(|change| change.path.as_str())
        .filter(|path| is_settings(path) && !is_local_environment(path));
    for path in files {
        let bytes = crate::git::read_project_file(root, path);
        let Some(text) = bytes.and_then(|bytes| String::from_utf8(bytes).ok()) else {
            found.notes.push(format!(
                "{path} is no regular file of UTF-8 text, so its addresses are not judged"
            ));
            continue;
        };
        for (at, line) in text.lines().enumerate() {
            let number = u32::try_from(at + 1).unwrap_or(u32::MAX);
            let hosts = hosts(path, line);
            if let Some(Host::Hosted(host)) =
                hosts.iter().find(|host| matches!(host, Host::Hosted(_)))
            {
                if is_fresh(path, number) {
                    found.findings.push(Finding {
                        file: path.to_owned(),
                        line: number,
                        rule: RULE,
                        message: format!(
                            "{SCHEME}{host} is a hosted address with no TLS. Use https://{host}"
                        ),
                    });
                } else {
                    found.old += 1;
                }
            }
            if hosts.contains(&Host::Unknown) && is_fresh(path, number) {
                found.notes.push(format!(
                    "{path}:{number} has an http address whose host is not known before a run, so it is not judged"
                ));
            }
        }
    }
    found
}

#[derive(PartialEq)]
enum Host {
    Hosted(String),
    /// A part of the host is a variable of the run.
    Unknown,
}

fn is_comment(path: &str, before: &str) -> bool {
    let start = before.trim_start();
    let ending = name(path).rsplit_once('.').map_or("", |(_, ending)| ending);
    match ending {
        "ts" | "js" | "json" => {
            start.starts_with("//") || start.starts_with('*') || before.contains(" //")
        }
        "xml" => start.starts_with("<!--"),
        _ => start.starts_with('#') || before.contains(" #"),
    }
}

/// The hosts of the plain addresses of a line that reach a server elsewhere, or can.
fn hosts(path: &str, line: &str) -> Vec<Host> {
    let line = line.replace("\\/", "/");
    let lower = line.to_ascii_lowercase();
    let mut found = Vec::new();
    for (at, _) in lower.match_indices(SCHEME) {
        let (Some(before), Some(after)) = (line.get(..at), line.get(at + SCHEME.len()..)) else {
            continue;
        };
        if is_comment(path, before) {
            continue;
        }
        let host = host_of(after);
        if let Some(host) = judged(&host) {
            found.push(host);
        }
    }
    found
}

/// The host of the text after the scheme, without a user and a port.
fn host_of(text: &str) -> String {
    let mut open = 0_u32;
    let end = text.find(|c: char| {
        match c {
            '{' => open += 1,
            '}' if open > 0 => {
                open -= 1;
                return false;
            }
            _ => {}
        }
        open == 0 && (c.is_whitespace() || "/?#\"'`\\<>,;)|&}".contains(c))
    });
    let authority = text.get(..end.unwrap_or(text.len())).unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    if let Some(inside) = host.strip_prefix('[') {
        return inside.split(']').next().unwrap_or_default().to_owned();
    }
    let port = host
        .rsplit_once(':')
        .filter(|(_, port)| !port.contains('}'));
    let host = match port {
        Some((name, _)) if !name.contains(':') => name,
        _ => host,
    };
    host.trim_end_matches('.').to_owned()
}

fn is_under(host: &str, name: &str) -> bool {
    host.strip_suffix(name)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn judged(written: &str) -> Option<Host> {
    if written.is_empty() {
        return None;
    }
    let host = written.to_ascii_lowercase();
    let host = host.as_str();
    let is_variable = |c: char| "${}<>%".contains(c);
    if host.contains(is_variable) {
        // What follows the last variable can still name a public domain.
        let tail = host.rsplit(is_variable).next().unwrap_or_default();
        let domain = tail.split_once('.').map_or("", |(_, domain)| domain);
        return match domain.contains('.') {
            true => judged(domain).map(|_| Host::Hosted(written.to_owned())),
            false if PRIVATE.iter().any(|name| is_under(domain, name)) => None,
            false => Some(Host::Unknown),
        };
    }
    let hosted = || Some(Host::Hosted(written.to_owned()));
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        let [first, second, ..] = address.octets();
        let is_near = address.is_private()
            || address.is_loopback()
            || address.is_link_local()
            || address.is_unspecified()
            || address.is_documentation()
            || first == 100 && (64..128).contains(&second);
        return if is_near { None } else { hosted() };
    }
    if let Ok(address) = host.parse::<Ipv6Addr>() {
        let is_near = address.is_loopback()
            || address.is_unspecified()
            || address.is_unicast_link_local()
            || address.is_unique_local();
        return if is_near { None } else { hosted() };
    }
    let is_private = !host.contains('.')
        || PRIVATE.iter().any(|name| is_under(host, name))
        || NAMESPACES.contains(&host);
    if is_private { None } else { hosted() }
}
