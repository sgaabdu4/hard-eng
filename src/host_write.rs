use crate::forms::is_object_id;
use crate::host::{self, HostError, PAGE, READ_AGAIN};
use serde::Deserialize;
use serde::de::DeserializeOwned;

const MAX_BODY: u64 = 16 * 1024 * 1024;

pub struct WriteHost {
    api: String,
    token: String,
    agent: ureq::Agent,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MergePull {
    pub draft: bool,
    pub merged: bool,
    pub merge_commit_sha: Option<String>,
    pub base: BaseRef,
    pub mergeable_state: Option<String>,
    pub user: Option<Login>,
    pub stack: Option<Stack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Stack {
    pub number: Option<u64>,
    pub base: BaseRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Login {
    pub login: String,
}

#[derive(Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
    parameters: Option<Parameters>,
}

#[derive(Deserialize)]
struct Parameters {
    required_approving_review_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BaseRef {
    #[serde(rename = "ref")]
    pub git_ref: String,
}

#[derive(Deserialize)]
struct Tip {
    #[serde(rename = "ref")]
    git_ref: String,
    object: Object,
}

#[derive(Deserialize)]
struct Object {
    sha: String,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
    tree: Object,
}

#[derive(Deserialize)]
struct Landed {
    merged: bool,
    sha: String,
}

#[derive(Deserialize)]
struct Told {
    message: String,
}

#[derive(Default, Deserialize)]
struct Changed {
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<Told>,
}

#[derive(Deserialize)]
struct Data {
    #[serde(rename = "updateRefs")]
    refs: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Put {
    Merged(String),
    /// The host says that it did not take the request.
    Refused {
        status: u16,
        message: String,
    },
    /// The merge can have happened, and the text says what was read.
    Unclear(String),
}

enum Unread {
    NoAnswer,
    Cut,
}

impl WriteHost {
    pub fn new(api: String, loopback: bool, token: String) -> WriteHost {
        let agent = host::client(loopback).build().into();
        WriteHost { api, token, agent }
    }

    fn headers<B>(&self, request: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        request
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", &format!("Bearer {}", self.token))
    }

    /// The status and the body, read once more when the host had a fault.
    fn asked(&self, path: &str) -> Result<(u16, Vec<u8>), HostError> {
        let ask = || {
            let request = self.headers(self.agent.get(format!("{}{path}", self.api)));
            read(request.call())
        };
        let mut answer = ask();
        if matches!(answer, Ok((500..=599, _))) {
            std::thread::sleep(READ_AGAIN);
            answer = ask();
        }
        answer.map_err(|_| HostError(format!("GET {path}: no whole answer was read.")))
    }

    pub(crate) fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, HostError> {
        self.found(path)?
            .ok_or_else(|| HostError(format!("GET {path}: the host answered 404. Next step: check the token's rights (contents: write, pull-requests: read) and the repository name.")))
    }

    /// None when the host says that there is no such thing.
    pub(crate) fn found<T: DeserializeOwned>(&self, path: &str) -> Result<Option<T>, HostError> {
        let (status, body) = self.asked(path)?;
        if status == 404 {
            return Ok(None);
        }
        if status != 200 {
            return Err(HostError(format!(
                "GET {path}: the host answered {status}. Next step: check the token's rights (contents: write, pull-requests: read) and the repository name."
            )));
        }
        serde_json::from_slice(&body).map(Some).map_err(|error| {
            HostError(format!(
                "GET {path}: the answer is not in a shape the program knows: {error}"
            ))
        })
    }

    /// Whether a rule forbids to delete the branch. A plan or a host without rules answers 403 or 404.
    pub(crate) fn forbids_deletion(&self, repo: &str, name: &str) -> Result<bool, HostError> {
        let path = format!("/repos/{repo}/rules/branches/{name}?per_page={PAGE}");
        let (status, body) = self.asked(&path)?;
        if matches!(status, 403 | 404) {
            return Ok(false);
        }
        let rules: Option<Vec<Rule>> = serde_json::from_slice(&body).ok().filter(|_| status == 200);
        let rules =
            rules.ok_or_else(|| HostError(format!("GET {path}: the host answered {status}")))?;
        Ok(rules.iter().any(|rule| rule.kind == "deletion"))
    }

    /// Deletes a branch while it is at `head`. The host looks and deletes in one step, which its other API cannot do.
    pub(crate) fn delete_branch_at(
        &self,
        id: &str,
        branch: &str,
        head: &str,
    ) -> Result<(), String> {
        const ASKED: &str = "mutation($id:ID!,$refs:[RefUpdate!]!){updateRefs(input:{repositoryId:$id,refUpdates:$refs}){clientMutationId}}";
        let gone = "0".repeat(head.len());
        let name = format!("refs/heads/{branch}");
        let refs = serde_json::json!([{ "name": name, "beforeOid": head, "afterOid": gone }]);
        let body = serde_json::json!({ "query": ASKED, "variables": { "id": id, "refs": refs } });
        let request = self
            .headers(self.agent.post(format!("{}/graphql", self.api)))
            .header("Content-Type", "application/json");
        let (status, body) = read(request.send(body.to_string()))
            .map_err(|_| "the host gave no whole answer".to_owned())?;
        let answer: Changed = serde_json::from_slice(&body).unwrap_or_default();
        match answer.errors.first() {
            Some(error) => Err(format!("the host says {:?}", error.message)),
            None if status == 200 && answer.data.is_some_and(|data| !data.refs.is_null()) => Ok(()),
            None => Err(format!("the host answered {status}")),
        }
    }

    pub fn pull(&self, repo: &str, number: u64) -> Result<MergePull, HostError> {
        self.get(&format!("/repos/{repo}/pulls/{number}"))
    }

    pub fn tip(&self, repo: &str, branch: &str) -> Result<String, HostError> {
        let path = format!("/repos/{repo}/git/ref/heads/{}", url_path(branch));
        let tip: Tip = self.get(&path)?;
        if tip.git_ref != format!("refs/heads/{branch}") {
            return Err(HostError(format!(
                "GET {path}: the host answered for another branch."
            )));
        }
        Ok(tip.object.sha)
    }

    pub fn tree(&self, repo: &str, commit: &str) -> Result<String, HostError> {
        let path = format!("/repos/{repo}/git/commits/{commit}");
        let found: Commit = self.get(&path)?;
        if found.sha != commit {
            return Err(HostError(format!(
                "GET {path}: the host answered for another commit."
            )));
        }
        Ok(found.tree.sha)
    }

    /// Whether a rule of `branch` asks for a review, and `author` is the only one who can write.
    pub fn only_the_author_could_review(
        &self,
        repo: &str,
        branch: &str,
        author: &str,
    ) -> Result<bool, HostError> {
        let rules: Vec<Rule> = self.get(&format!(
            "/repos/{repo}/rules/branches/{}?per_page={PAGE}",
            url_path(branch)
        ))?;
        let asks = rules.iter().any(|rule| {
            rule.kind == "pull_request"
                && rule.parameters.as_ref().is_some_and(|set| {
                    set.required_approving_review_count
                        .is_some_and(|count| count > 0)
                })
        });
        if !asks {
            return Ok(false);
        }
        let writers: Vec<Login> = self.get(&format!(
            "/repos/{repo}/collaborators?permission=push&per_page={PAGE}"
        ))?;
        Ok(matches!(writers.as_slice(), [one] if one.login.eq_ignore_ascii_case(author)))
    }

    pub fn merge(&self, repo: &str, number: u64, head: &str, method: &str) -> Put {
        let url = format!("{}/repos/{repo}/pulls/{number}/merge", self.api);
        let body = serde_json::json!({ "sha": head, "merge_method": method }).to_string();
        let request = self
            .headers(self.agent.put(url))
            .header("Content-Type", "application/json");
        let (status, body) = match read(request.send(body)) {
            Ok(answer) => answer,
            Err(Unread::NoAnswer) => {
                return Put::Unclear("the host gave no answer to the merge request".into());
            }
            Err(Unread::Cut) => {
                return Put::Unclear("the answer to the merge request was not read whole".into());
            }
        };
        let message = serde_json::from_slice(&body).map_or_else(
            |_| "no message that the program can read".to_owned(),
            |Told { message }| format!("the message {message:?}"),
        );
        match status {
            200 => serde_json::from_slice::<Landed>(&body)
                .ok()
                .filter(|landed| landed.merged && is_object_id(&landed.sha))
                .map_or_else(
                    || Put::Unclear("the host answered 200 and named no merged commit".into()),
                    |landed| Put::Merged(landed.sha),
                ),
            400..=407 | 409..=499 => Put::Refused { status, message },
            _ => Put::Unclear(format!("the host answered {status} with {message}")),
        }
    }
}

fn read(
    answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(u16, Vec<u8>), Unread> {
    let mut response = answer.map_err(|_| Unread::NoAnswer)?;
    let status = response.status().as_u16();
    let body = response.body_mut().with_config().limit(MAX_BODY);
    Ok((status, body.read_to_vec().map_err(|_| Unread::Cut)?))
}

pub(crate) fn url_path(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

#[cfg(test)]
#[test]
fn a_branch_name_is_one_path_of_the_address() {
    let rows = [
        ("release/next-1.0_a~b", "release/next-1.0_a~b"),
        ("a?b#c%d e", "a%3Fb%23c%25d%20e"),
        ("é", "%C3%A9"),
    ];
    for (name, wanted) in rows {
        assert_eq!(url_path(name), wanted);
    }
}
