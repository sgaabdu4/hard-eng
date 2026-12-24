//! The lists of MCP servers that the clients of a project read. Each client has a file of its own.

use crate::git::{self, Change};
use crate::work::CheckError;
use jsonc_parser::ast;
use jsonc_parser::common::Ranged;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use toml::de::{DeTable, DeValue};

const CLAUDE: &str = ".mcp.json";
const CODEX: &str = ".codex/config.toml";
const ANTIGRAVITY: &str = ".agents/mcp_config.json";
/// Its key `disabledMcpjsonServers` names servers of the list that Claude Code leaves out.
const CLAUDE_SETTINGS: &str = ".claude/settings.json";
const LISTS: [&str; 3] = [CLAUDE, CODEX, ANTIGRAVITY];
const BROKEN: &str = "server-list-broken";
const DIFFER: &str = "server-lists-differ";

pub(crate) fn is_list(path: &str) -> bool {
    LISTS.contains(&path)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    pub(crate) file: String,
    server: String,
    why: String,
    pub(crate) rule: &'static str,
    pub(crate) line: u32,
}

#[derive(Default)]
pub(crate) struct Weighed {
    pub(crate) new: Vec<Found>,
    pub(crate) old: usize,
}

impl Weighed {
    pub(crate) fn notes(&self) -> Vec<String> {
        let line = |found: &Found| format!("{}: {}", found.file, found.why);
        self.new.iter().map(line).collect()
    }
}

#[derive(Default)]
struct Server {
    line: u32,
    is_off: bool,
    /// Another client does not know this way to connect.
    is_own: bool,
    url: Option<String>,
    command: Option<String>,
    args: Vec<String>,
}

type List = BTreeMap<String, Server>;

/// What the lists of the change do wrong that those of the base did not.
pub(crate) fn weigh(root: &Path, base: &str, changes: &[Change]) -> Result<Weighed, CheckError> {
    let changed: Vec<&str> = LISTS
        .into_iter()
        .filter(|list| changes.iter().any(|change| change.path == *list))
        .collect();
    let is_settings = |change: &Change| change.path == CLAUDE_SETTINGS;
    if changed.is_empty() && !changes.iter().any(is_settings) {
        return Ok(Weighed::default());
    }
    let text = |bytes: Option<Vec<u8>>| {
        bytes.map(|bytes| String::from_utf8(bytes).unwrap_or_else(|_| "\0".to_owned()))
    };
    let off_now = switched_off(git::read_project_file(root, CLAUDE_SETTINGS));
    let off_before = switched_off(git::file_at(root, base, CLAUDE_SETTINGS)?);
    let mut now = BTreeMap::new();
    let mut before = BTreeMap::new();
    for list in LISTS {
        let present = text(git::read_project_file(root, list));
        let old = if changed.contains(&list) {
            text(git::file_at(root, base, list)?)
        } else {
            present.clone()
        };
        now.extend(present.map(|text| (list, text)));
        before.extend(old.map(|text| (list, text)));
    }
    let old = judged(&before, &off_before);
    let is_old = |found: &Found| {
        let mut all = old.iter();
        all.any(|one| (&one.file, &one.why) == (&found.file, &found.why))
    };
    let (kept, new) = judged(&now, &off_now)
        .into_iter()
        .partition::<Vec<_>, _>(|found| is_old(found));
    Ok(Weighed {
        new,
        old: kept.len(),
    })
}

fn switched_off(settings: Option<Vec<u8>>) -> BTreeSet<String> {
    let settings = settings.and_then(|bytes| String::from_utf8(bytes).ok());
    let settings = settings.and_then(|text| crate::plain::object(&text).ok());
    let names = settings
        .as_ref()
        .and_then(|top| top.get("disabledMcpjsonServers"));
    let names = names
        .and_then(|names| names.as_array())
        .into_iter()
        .flatten();
    names
        .filter_map(|name| Some(name.as_str()?.to_owned()))
        .collect()
}

fn judged(texts: &BTreeMap<&'static str, String>, off: &BTreeSet<String>) -> BTreeSet<Found> {
    let mut found = BTreeSet::new();
    let mut lists: Vec<(&str, List)> = Vec::new();
    for list in LISTS {
        let Some(text) = texts.get(list) else {
            continue;
        };
        let read = if list == CODEX {
            of_toml(text)
        } else {
            of_json(text)
        };
        match read {
            Some(Some(mut servers)) => {
                for (name, server) in &mut servers {
                    server.is_off |= list == CLAUDE && off.contains(name);
                }
                lists.push((list, servers));
            }
            Some(None) => {}
            None => {
                found.insert(Found {
                    file: list.to_owned(),
                    line: 1,
                    rule: BROKEN,
                    server: String::new(),
                    why: "it does not parse".to_owned(),
                });
            }
        }
    }
    let codex = lists.iter().find(|(list, _)| *list == CODEX);
    for (name, server) in codex.iter().flat_map(|(_, servers)| servers) {
        if server.url.is_some() && server.command.is_some() {
            found.insert(Found {
                file: CODEX.to_owned(),
                line: server.line,
                rule: BROKEN,
                server: name.clone(),
                why: format!(
                    "the server `{name}` has both `url` and `command`, and Codex refuses the whole file"
                ),
            });
        }
    }
    let names: BTreeSet<&String> = lists.iter().flat_map(|(_, all)| all.keys()).collect();
    for name in names {
        let is_used = |server: &&Server| !server.is_off && !server.is_own;
        let mut holders = lists
            .iter()
            .filter_map(|(list, all)| Some((*list, all.get(name).filter(is_used)?)));
        let Some((first, model)) = holders.next() else {
            continue;
        };
        for (list, all) in lists.iter().filter(|(list, _)| *list != first) {
            let (file, line, why) = match all.get(name) {
                None => (
                    first,
                    model.line,
                    format!("the server `{name}` is missing in {list}"),
                ),
                Some(server) if server.is_off || server.is_own => continue,
                Some(server) => match difference(server, model, first) {
                    Some(why) => (*list, server.line, format!("the server `{name}` {why}")),
                    None => continue,
                },
            };
            found.insert(Found {
                file: file.to_owned(),
                line,
                rule: DIFFER,
                server: name.clone(),
                why,
            });
        }
    }
    found
}

fn difference(server: &Server, model: &Server, first: &str) -> Option<String> {
    let is_built = |url: &str| url.contains('$');
    if let (Some(url), Some(other)) = (&server.url, &model.url)
        && !is_built(url)
        && !is_built(other)
        && url.trim_end_matches('/') != other.trim_end_matches('/')
    {
        return Some(format!("goes to another address than in {first}"));
    }
    server
        .args
        .iter()
        .filter_map(|arg| pin(arg))
        .find_map(|(package, version)| {
            let mut others = model.args.iter().filter_map(|arg| pin(arg));
            let (_, other) = others.find(|(name, _)| *name == package)?;
            (other != version)
                .then(|| format!("has {package}@{version}, and {first} has {package}@{other}"))
        })
}

/// A package and its version in one word. A tag has no dot, and the last part of an address has.
fn pin(word: &str) -> Option<(&str, &str)> {
    let (package, version) = match word.split_once("==") {
        Some(both) => both,
        None => word.rsplit_once('@')?,
    };
    let number = version.trim_start_matches(['v', '^', '~', '=', '<', '>']);
    let is_name = |c: char| c.is_ascii_alphanumeric() || "@/._-[]".contains(c);
    let is_pin = !package.is_empty()
        && package.chars().all(is_name)
        && !version.is_empty()
        && (number.starts_with(|c: char| c.is_ascii_digit()) || !version.contains('.'))
        && !version.contains(['/', ':', '$']);
    is_pin.then_some((package, version))
}

fn line_at(text: &str, at: usize) -> u32 {
    let before = text.get(..at).unwrap_or_default();
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// `None`: the file does not parse. `Some(None)`: it has no list.
fn of_toml(text: &str) -> Option<Option<List>> {
    let table = DeTable::parse(text).ok()?;
    let Some(DeValue::Table(servers)) = table.get_ref().get("mcp_servers").map(|it| it.get_ref())
    else {
        return Some(None);
    };
    let mut list = List::new();
    for (name, server) in servers {
        let DeValue::Table(fields) = server.get_ref() else {
            continue;
        };
        let word = |key: &str| Some(fields.get(key)?.get_ref().as_str()?.to_owned());
        let args = fields
            .get("args")
            .and_then(|args| args.get_ref().as_array());
        let args = args.into_iter().flatten();
        let args = args.filter_map(|arg| Some(arg.get_ref().as_str()?.to_owned()));
        let is_off = fields.get("enabled").and_then(|it| it.get_ref().as_bool()) == Some(false);
        list.insert(
            name.get_ref().to_string(),
            Server {
                line: line_at(text, name.span().start),
                is_off,
                is_own: false,
                url: word("url"),
                command: word("command"),
                args: args.collect(),
            },
        );
    }
    Some(Some(list))
}

/// `None`: the file does not parse. `Some(None)`: it has no list.
fn of_json(text: &str) -> Option<Option<List>> {
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &Default::default()).ok()?;
    let Some(ast::Value::Object(top)) = parsed.value else {
        return None;
    };
    let Some(servers) = top.get_object("mcpServers") else {
        return Some(None);
    };
    let mut list = List::new();
    for item in &servers.properties {
        let ast::Value::Object(fields) = &item.value else {
            continue;
        };
        let word = |key: &str| Some(fields.get_string(key)?.value.to_string());
        let args = fields.get_array("args");
        let args = args.iter().flat_map(|args| &args.elements);
        let args = args.filter_map(|arg| match arg {
            ast::Value::StringLit(text) => Some(text.value.to_string()),
            _ => None,
        });
        list.insert(
            item.name.as_str().to_owned(),
            Server {
                line: line_at(text, item.range().start),
                is_off: fields.get_boolean("disabled").is_some_and(|it| it.value),
                is_own: word("type").is_some_and(|kind| ["sse", "ws"].contains(&&*kind)),
                url: word("url").or_else(|| word("serverUrl")),
                command: word("command"),
                args: args.collect(),
            },
        );
    }
    Some(Some(list))
}
