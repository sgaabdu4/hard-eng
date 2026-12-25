use super::ws::{Repo, git, ready};
use std::error::Error;
use std::fs;

/// With the settings and the error tracker that a project which deploys needs, so that a test judges only its own rule.
pub fn ready_to_deploy(name: &str) -> Result<Repo, Box<dyn Error>> {
    let mut repo = ready(name)?;
    let folder = repo.root.join("environments");
    fs::create_dir_all(&folder)?;
    for (at, name) in ["staging", "production"].into_iter().enumerate() {
        let text = format!(
            "{{\"sentry\": {{\"dsn\": \"https://abc@o1.ingest.sentry.io/{at}\", \"environment\": \"{name}\"}}}}\n"
        );
        fs::write(folder.join(format!("{name}.json")), text)?;
    }
    let local = "{\"sentry\": {\"dsn\": null, \"environment\": \"local\"}}\n";
    fs::write(folder.join("local.json"), local)?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "settings"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(repo)
}
