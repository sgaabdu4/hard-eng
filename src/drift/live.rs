//! What a server of Appwrite holds, by calls that only read.

use super::compare::{Held, Stated};
use crate::host::client;
use crate::plain::{Object, one_line};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};

pub(super) const SCOPES: &str =
    "databases.read, tables.read, columns.read, indexes.read and buckets.read";
/// The most entries that one answer gives. Without a number the server gives 25.
const PAGE: usize = 100;
/// More than this is no project of tables that a file states.
const PAGES: usize = 100;

pub(super) struct Server {
    agent: ureq::Agent,
    address: String,
    project: String,
    key: String,
}

impl Server {
    pub(super) fn new(address: &str, is_local: bool, project: &str, key: &str) -> Server {
        Server {
            agent: client(is_local).build().into(),
            address: address.to_owned(),
            project: project.to_owned(),
            key: key.to_owned(),
        }
    }

    fn page(&self, path: &str, from: usize) -> Result<Object, String> {
        let query = |place: usize, method: &str, value: usize| {
            let text = json!({ "method": method, "values": [value] }).to_string();
            let text = utf8_percent_encode(&text, NON_ALPHANUMERIC).to_string();
            format!("queries%5B{place}%5D={text}")
        };
        let asked = format!(
            "{}{path}?{}&{}",
            self.address,
            query(0, "limit", PAGE),
            query(1, "offset", from)
        );
        let failed = |error: ureq::Error| {
            let said = error.to_string().replace(&self.key, "[hidden]");
            format!("GET {path} failed: {said}")
        };
        let answer = self
            .agent
            .get(asked)
            .header("X-Appwrite-Project", &self.project)
            .header("X-Appwrite-Key", &self.key)
            .call();
        let mut answer = answer.map_err(failed)?;
        let status = answer.status().as_u16();
        let text = answer.body_mut().read_to_string().map_err(failed)?;
        let body: Option<Value> = serde_json::from_str(&text).ok();
        match body {
            Some(Value::Object(body)) if status == 200 => Ok(body),
            Some(body) if status != 200 => {
                let said = body.get("message").and_then(Value::as_str);
                let said = said.unwrap_or("no reason").replace(&self.key, "[hidden]");
                let said = one_line(&said);
                let next = match status {
                    401 | 403 => format!(". Next step: give the key the scopes {SCOPES}"),
                    404 if said.to_lowercase().contains("route") => {
                        ". A server before Appwrite 1.8 has no such call".to_owned()
                    }
                    _ => String::new(),
                };
                Err(format!("GET {path} ended with {status}: {said}{next}"))
            }
            _ => Err(format!("GET {path} ended with {status} and no JSON object")),
        }
    }

    /// Each entry of a list. The total of the server says when it is whole.
    fn list(&self, path: &str, name: &str) -> Result<Vec<Object>, String> {
        let mut all = Vec::new();
        for _ in 0..PAGES {
            let mut page = self.page(path, all.len())?;
            let total = page.get("total").and_then(Value::as_u64);
            let (Some(total), Some(Value::Array(entries))) = (total, page.remove(name)) else {
                return Err(format!("GET {path} gave no list of {name} with its total"));
            };
            let is_last = entries.is_empty();
            for entry in entries {
                let Value::Object(entry) = entry else {
                    return Err(format!("GET {path} gave an entry that is no object"));
                };
                all.push(entry);
            }
            if u64::try_from(all.len()).is_ok_and(|count| count >= total) {
                return Ok(all);
            }
            if is_last {
                break;
            }
        }
        Err(format!("GET {path} did not give its whole list"))
    }

    pub(super) fn held(&self, stated: &Stated) -> Result<Held, String> {
        let mut held = Held::default();
        if stated.has_databases {
            for database in self.list("/tablesdb", "databases")? {
                let id = id(&database)?;
                let tables = if stated.has_tables && stated.databases.contains_key(&id) {
                    self.list(&format!("/tablesdb/{}/tables", part(&id)), "tables")?
                } else {
                    Vec::new()
                };
                for table in tables {
                    held.tables.insert((id.clone(), self::id(&table)?), table);
                }
                held.databases.insert(id, database);
            }
        }
        if stated.has_buckets {
            for bucket in self.list("/storage/buckets", "buckets")? {
                held.buckets.insert(id(&bucket)?, bucket);
            }
        }
        Ok(held)
    }
}

fn part(id: &str) -> String {
    utf8_percent_encode(id, NON_ALPHANUMERIC).to_string()
}

fn id(entry: &Object) -> Result<String, String> {
    let id = entry.get("$id").and_then(Value::as_str);
    id.map(str::to_owned)
        .ok_or_else(|| "the server gave an entry with no $id".to_owned())
}
