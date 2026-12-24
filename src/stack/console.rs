//! The calls that the Appwrite Console makes, for a stack that no person has opened.
//! Appwrite documents the account, session and team calls, and not the project and key calls.
use super::tool;
use serde_json::{Value, json};
use std::time::Duration;

const EMAIL: &str = "hard-eng@example.com";
const NAME: &str = "Hard Eng local";
const TEAM: &str = "hard-eng";
const TAKEN: u16 = 409;
/// The key scopes of each server version, from the first version that knows them.
const SCOPES: [(u32, u32, &str); 5] = [
    (
        0,
        0,
        "sessions.write users.read users.write teams.read teams.write databases.read databases.write indexes.read indexes.write files.read files.write buckets.read buckets.write functions.read functions.write execution.read execution.write locale.read avatars.read health.read rules.read rules.write providers.read providers.write messages.read messages.write topics.read topics.write subscribers.read subscribers.write targets.read targets.write",
    ),
    (
        1,
        7,
        "sites.read sites.write log.read log.write tokens.read tokens.write",
    ),
    (
        1,
        8,
        "tables.read tables.write columns.read columns.write rows.read rows.write",
    ),
    (2, 0, "webhooks.read webhooks.write"),
    // Version 2 has no scopes for collections, so only an older server is asked for them.
    (
        1,
        0,
        "collections.read collections.write attributes.read attributes.write documents.read documents.write",
    ),
];

pub(crate) struct Setup<'a> {
    pub address: &'a str,
    pub version: &'a str,
    pub password: &'a str,
    pub project: &'a str,
    pub project_name: &'a str,
}

struct Answer {
    status: u16,
    body: Value,
    cookies: Vec<String>,
}

fn scopes(version: &str) -> Vec<&'static str> {
    let mut parts = version.split('.').map(|part| part.parse::<u32>().ok());
    let major = parts.next().flatten().unwrap_or(u32::MAX);
    let minor = parts.next().flatten().unwrap_or_default();
    SCOPES
        .iter()
        .filter(|(from_major, from_minor, list)| {
            let is_old_only = list.starts_with("collections.");
            (major, minor) >= (*from_major, *from_minor) && !(is_old_only && major >= 2)
        })
        .flat_map(|(_, _, list)| list.split(' '))
        .collect()
}

impl Setup<'_> {
    fn post(&self, path: &str, cookie: &str, body: &Value) -> Result<Answer, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .build()
            .into();
        let failed = |error: ureq::Error| {
            format!(
                "POST {path} failed: {}",
                tool::hidden(&error.to_string(), &[self.password])
            )
        };
        let mut request = agent
            .post(format!("{}{path}", self.address))
            .header("Content-Type", "application/json")
            .header("X-Appwrite-Project", "console");
        if !cookie.is_empty() {
            request = request.header("Cookie", cookie);
        }
        let mut response = request.send(body.to_string()).map_err(failed)?;
        let cookies = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|held| held.to_str().ok()?.split(';').next())
            .map(str::to_owned)
            .collect();
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().map_err(failed)?;
        let body = serde_json::from_str(&text).unwrap_or(Value::String(text));
        Ok(Answer {
            status,
            body,
            cookies,
        })
    }

    /// The one line of a failed call: the call and what the server said.
    fn refused(&self, path: &str, answer: &Answer, cookie: &str) -> String {
        let said = answer.body.get("message").unwrap_or(&answer.body);
        let said = said
            .as_str()
            .map_or_else(|| said.to_string(), str::to_owned);
        let mut secrets = vec![self.password];
        secrets.extend(
            cookie
                .split("; ")
                .filter_map(|pair| Some(pair.split_once('=')?.1)),
        );
        format!(
            "the Appwrite call POST {path} failed with status {}: {}. Next step: read the log of the appwrite service, or create the project and an API key in the Console at {} and give the key in HARD_ENG_APPWRITE_KEY.",
            answer.status,
            tool::hidden(&said, &secrets).trim_end_matches('.'),
            self.address
        )
    }

    /// A call that creates something; a stack that holds it already answers that it is taken.
    fn create(&self, path: &str, cookie: &str, body: &Value) -> Result<(), String> {
        let answer = self.post(path, cookie, body)?;
        if answer.status < 300 || answer.status == TAKEN {
            return Ok(());
        }
        Err(self.refused(path, &answer, cookie))
    }

    fn session(&self) -> Result<String, String> {
        const ACCOUNT: &str = "/v1/account";
        const SESSION: &str = "/v1/account/sessions/email";
        let login = json!({ "email": EMAIL, "password": self.password });
        let mut account = login.clone();
        account["userId"] = json!("hard-eng-local");
        account["name"] = json!(NAME);
        let account = self.post(ACCOUNT, "", &account)?;
        // A server with an account can refuse a second signup, so only the session tells.
        let session = self.post(SESSION, "", &login)?;
        if session.status < 300 && !session.cookies.is_empty() {
            return Ok(session.cookies.join("; "));
        }
        if account.status >= 300 && account.status != TAKEN {
            return Err(self.refused(ACCOUNT, &account, ""));
        }
        Err(self.refused(SESSION, &session, ""))
    }

    /// A new API key of the project, after the account, team and project are there.
    pub(crate) fn key(&self) -> Result<String, String> {
        let cookie = self.session()?;
        self.create(
            "/v1/teams",
            &cookie,
            &json!({ "teamId": TEAM, "name": NAME }),
        )?;
        let project = json!({
            "projectId": self.project,
            "name": self.project_name,
            "teamId": TEAM,
            "region": "default",
        });
        self.create("/v1/projects", &cookie, &project)?;
        let path = format!("/v1/projects/{}/keys", self.project);
        let wanted = json!({ "keyId": "unique()", "name": NAME, "scopes": scopes(self.version) });
        let answer = self.post(&path, &cookie, &wanted)?;
        let key = answer.body.get("secret").and_then(Value::as_str);
        match key {
            Some(key) if answer.status < 300 => Ok(key.to_owned()),
            _ => Err(self.refused(&path, &answer, &cookie)),
        }
    }
}
