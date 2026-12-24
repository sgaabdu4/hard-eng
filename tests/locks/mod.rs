use super::ws::{Repo, git};
use serde_json::{Map, Value, json};
use std::error::Error;
use std::fs;

pub fn write_matching_lock(repo: &Repo) -> Result<(), Box<dyn Error>> {
    let mut held = Map::new();
    let packages = hard_eng::graph::packages(&repo.root);
    for dir in packages.into_iter().chain([String::new()]) {
        let file = repo.root.join(&dir).join("package.json");
        if let Ok(manifest) = serde_json::from_slice::<Value>(&fs::read(file)?) {
            held.insert(dir, manifest);
        }
    }
    let file = repo.root.join("bun.lock");
    let text = fs::read_to_string(&file)?;
    let at = text.find("\"packages\": {").ok_or("no packages part")?;
    let rest = text.get(at..).ok_or("no packages part")?;
    let start = json!({"lockfileVersion": 2, "configVersion": 1, "workspaces": held}).to_string();
    let start = start.strip_suffix('}').ok_or("no object")?;
    fs::write(file, format!("{start}, {rest}"))?;
    Ok(())
}

pub fn commit_matching_lock(repo: &mut Repo) -> Result<(), Box<dyn Error>> {
    write_matching_lock(repo)?;
    git(&repo.root, &["add", "--", "bun.lock"])?;
    git(
        &repo.root,
        &["commit", "--allow-empty", "-qm", "lock", "--", "bun.lock"],
    )?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}
