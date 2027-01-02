mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const FOUND: &str = "src/site.ts:1 live-by-default: a missing site name means production, so a test or dev run that names no site uses live data. Make it an error or fall back to local (own-rules)";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn own_lines(repo: &Repo) -> Result<(Vec<String>, Option<Outcome>), Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let own = said
        .lines()
        .filter(|line| line.ends_with(" (own-rules)") && line.contains(" live-by-default: "))
        .map(str::to_owned)
        .collect();
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    Ok((own, record.map(|it| it.result)))
}

#[test]
fn a_site_name_that_falls_back_to_production_stops_in_code_and_passes_in_a_test() -> Fine {
    let mut repo = ready("site-fallback")?;
    put(
        &repo,
        "src/site.ts",
        "export const site = (name: string) => name;\n",
    )?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let line = "export const site = (name?: string) => name?.trim() || \"production\";\n";
    put(&repo, "src/site.ts", line)?;
    assert_eq!(
        own_lines(&repo)?,
        (vec![FOUND.to_owned()], Some(Outcome::Failure))
    );
    put(&repo, "src/site.ts", &line.replace("production", "local"))?;
    repo.append(
        "src/site.ts",
        "export const mode = process.env.NODE_ENV || \"production\";\n",
    )?;
    assert_eq!(own_lines(&repo)?, (Vec::new(), Some(Outcome::Success)));
    put(
        &repo,
        "src/site.ts",
        "export const site = (name: string) => name;\n",
    )?;
    put(&repo, "src/site.test.ts", line)?;
    assert_eq!(own_lines(&repo)?.0, Vec::<String>::new());
    Ok(())
}
