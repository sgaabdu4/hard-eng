//! What becomes of the branch of a merged request on its host.
use crate::git;
use crate::host_write::{WriteHost, url_path};
use crate::project::Project;
use serde::Deserialize;
use std::path::Path;

const RELEASES: [&str; 2] = ["release", "releases"];
/// Where the usual hosts of builds and sites read which branch they serve.
const PIPELINES: [&str; 14] = [
    ".buildkite",
    ".circleci",
    ".github/workflows",
    ".gitlab-ci.yml",
    ".travis.yml",
    "Jenkinsfile",
    "amplify.yml",
    "azure-pipelines.yml",
    "bitbucket-pipelines.yml",
    "hard-eng.json",
    "netlify.toml",
    "render.yaml",
    "vercel.json",
    "wrangler.toml",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stands {
    Gone,
    Deleted,
    /// It is not for this program to delete, so the local part can go.
    NotOurs(String),
    /// Something needs it now. A later merge asks again.
    Needed(String),
    /// A branch that lives on. The usual ones get no line.
    Lasting(Option<String>),
}

/// The branch and what became of it.
pub(crate) type Judged = (String, Stands);

#[derive(Deserialize)]
struct Pull {
    merged: bool,
    head: Side,
    base: Side,
}

#[derive(Deserialize)]
struct Side {
    #[serde(rename = "ref")]
    git_ref: String,
    sha: String,
    repo: Option<Repo>,
}

#[derive(Deserialize)]
struct Repo {
    full_name: String,
    node_id: Option<String>,
    default_branch: Option<String>,
    #[serde(default)]
    fork: bool,
}

#[derive(Deserialize)]
struct Branch {
    protected: bool,
    commit: Commit,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
}

#[derive(Deserialize)]
struct Listed {
    number: u64,
    state: String,
}

/// Why the branch lives on, as far as its name and the files of the project say. Each doubt says that it does.
pub(crate) fn lasting(root: &Path, (base, branch, head): (&str, &str, &str)) -> Option<Stands> {
    let is_release = branch
        .split(['/', '-', '_'])
        .next()
        .is_some_and(|first| RELEASES.contains(&first));
    let is_usual = branch == base || git::is_shared_name(branch);
    let is_named = || match (Project::base_branch(root), git::origin_default(root)) {
        (Ok(named), Ok(default)) => [named, default].iter().flatten().any(|one| one == branch),
        _ => true,
    };
    if is_usual || is_named() {
        return Some(Stands::Lasting(None));
    }
    let says = |what: &str| Some(Stands::Lasting(Some(what.to_owned())));
    if is_release {
        return says("its name is one of a release");
    }
    let named = git::names_in(root, head, branch, &PIPELINES);
    match named {
        Ok(None) => None,
        Ok(Some(file)) => says(&format!("{file} names it")),
        Err(error) => says(&format!("the pipeline files were not read ({error})")),
    }
}

/// What is known before the answer is whole, for a host that is slow.
pub(crate) enum Step {
    Named(String),
    /// From here on the branch can be gone.
    Deleting,
}

/// Reads the request anew, so that nothing goes on the word of a file, and deletes its branch when nobody needs it.
pub(crate) fn settle(
    host: &WriteHost,
    root: &Path,
    (repo, pull, head): (&str, u64, &str),
    says: &dyn Fn(Step),
) -> Result<Judged, String> {
    let found: Pull = host
        .get(&format!("/repos/{repo}/pulls/{pull}"))
        .map_err(|error| error.0)?;
    let branch = found.head.git_ref.clone();
    says(Step::Named(branch.clone()));
    Ok((branch, judged(host, root, repo, &found, head, says)?))
}

fn judged(
    host: &WriteHost,
    root: &Path,
    repo: &str,
    found: &Pull,
    head: &str,
    says: &dyn Fn(Step),
) -> Result<Stands, String> {
    let branch = &found.head.git_ref;
    if let Some(stands) = lasting(root, (&found.base.git_ref, branch, head)) {
        return Ok(stands);
    }
    if !found.merged || found.head.sha != head {
        return Ok(Stands::Needed(
            "the host does not say that this head is merged".into(),
        ));
    }
    let Some(base) = &found.base.repo else {
        return Ok(Stands::Needed(
            "the host does not name its repository".into(),
        ));
    };
    if base.default_branch.as_ref() == Some(branch) {
        return Ok(Stands::Lasting(None));
    }
    let is_own = |one: &Repo| one.full_name == base.full_name;
    if !found.head.repo.as_ref().is_some_and(is_own) {
        return Ok(Stands::NotOurs(String::new()));
    }
    let owner = repo.split('/').next().unwrap_or_default();
    let name = url_path(branch).replace('&', "%26");
    let at = format!("/repos/{repo}/branches/{name}");
    let onto = format!("/repos/{repo}/pulls?state=all&base={name}&per_page=100");
    let from = format!("/repos/{repo}/pulls?state=open&head={owner}:{name}&per_page=1");
    let (now, onto, from, is_kept) = std::thread::scope(|scope| {
        let onto = scope.spawn(|| host.get::<Vec<Listed>>(&onto));
        let from = scope.spawn(|| host.get::<Vec<Listed>>(&from));
        let is_kept = scope.spawn(|| host.forbids_deletion(repo, &name));
        (
            host.found::<Branch>(&at),
            onto.join(),
            from.join(),
            is_kept.join(),
        )
    });
    let lost = || "a question to the host ended with a fault".to_owned();
    let now = now.map_err(|error| error.0)?;
    let onto = onto.map_err(|_| lost())?.map_err(|error| error.0)?;
    let from = from.map_err(|_| lost())?.map_err(|error| error.0)?;
    let is_kept = is_kept.map_err(|_| lost())?.map_err(|error| error.0)?;
    let open = onto.iter().find(|one| one.state == "open");
    if let Some(open) = open {
        return Ok(Stands::Needed(format!(
            "the open request {} is built on it",
            open.number
        )));
    }
    if let Some(open) = from.first() {
        return Ok(Stands::Needed(format!(
            "the open request {} comes from it too",
            open.number
        )));
    }
    let Some(now) = now else {
        return Ok(Stands::Gone);
    };
    let lasts = |what: &str| Ok(Stands::Lasting(Some(what.to_owned())));
    if now.protected {
        return lasts("it is protected");
    }
    if is_kept {
        return lasts("a rule of the host keeps it");
    }
    if let Some(one) = onto.first() {
        return lasts(&format!("the request {} was made for it", one.number));
    }
    if base.fork {
        return lasts("this repository is a fork, and a request to its parent can need it");
    }
    if now.commit.sha != head {
        return Ok(Stands::Needed(
            "it has commits that came after the merge".into(),
        ));
    }
    let (Some(id), Some(_)) = (&base.node_id, &base.default_branch) else {
        return Ok(Stands::Needed(
            "the host does not name the default branch".into(),
        ));
    };
    says(Step::Deleting);
    let Err(why) = host.delete_branch_at(id, branch, head) else {
        return Ok(Stands::Deleted);
    };
    // The host itself can delete the branch of a merged request, a moment after the merge.
    match host.found::<Branch>(&at) {
        Ok(None) => Ok(Stands::Gone),
        Ok(Some(now)) if now.commit.sha == head => Ok(Stands::NotOurs(why)),
        Ok(Some(_)) => Ok(Stands::Needed(why)),
        // It can be deleted.
        Err(_) => Err(why),
    }
}
