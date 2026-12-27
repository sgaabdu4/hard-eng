mod deployed;
mod scratch;
mod ws;

use deployed::ready_to_deploy as ready;
use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, text};

type Fine = Result<(), Box<dyn Error>>;

const CHECKS: &str = ".github/workflows/checks.yml";
const ROUNDS: &str = ".github/workflows/rounds.yml";
const GATE: &str = "scripts/gate.mjs";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    Ok(fs::write(file, body)?)
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

/// Lists each job, so that a test judges only the time.
fn list_all(repo: &Repo) -> Fine {
    let mut all = Vec::new();
    for entry in fs::read_dir(repo.root.join(".github/workflows"))? {
        let file = entry?.path();
        let name = file.file_name().and_then(|name| name.to_str());
        let name = name.unwrap_or_default().to_owned();
        let body = fs::read_to_string(&file)?;
        let (_, jobs) = body.split_once("\njobs:\n").unwrap_or_default();
        let is_name = |line: &&str| line.starts_with("  ") && !line.starts_with("   ");
        for job in jobs.lines().filter(is_name).filter(|_| name != "ci.yml") {
            let job = job.trim().trim_end_matches(':');
            all.push(serde_json::json!({
                "check": format!(".github/workflows/{name}#{job}"),
                "why": "no other check does this",
                "caught": "one fault in May",
                "minutes": 360,
            }));
        }
    }
    let settings = fs::read_to_string(repo.root.join("hard-eng.json"));
    let plain = r#"{"schema_version": 1, "deploy_units": []}"#.to_owned();
    let mut settings: serde_json::Value = serde_json::from_str(&settings.unwrap_or(plain))?;
    let fields = settings.as_object_mut().ok_or("no settings")?;
    fields.insert("own_checks".to_owned(), all.into());
    put(repo, "hard-eng.json", &format!("{settings}\n"))
}

/// The findings of the rule after one check, without the end of the sentence that is the same each time.
fn said(repo: &Repo, result: Outcome) -> Result<Vec<String>, Box<dyn Error>> {
    list_all(repo)?;
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    let said = text(&out.stdout) + &text(&out.stderr);
    let record = repo.records(&["own-rules"])?.remove("own-rules");
    assert_eq!(record.map(|it| it.result), Some(result), "{said}");
    let own = said
        .lines()
        .filter(|line| line.contains("way-too-long") || line.starts_with("own-rules: "));
    let own = own.map(|line| line.split(": a change waits").next().unwrap_or(line));
    Ok(own.map(str::to_owned).collect())
}

fn job(name: &str, more: &str) -> String {
    format!("  {name}:\n    runs-on: ubuntu-latest\n{more}    steps: [{{run: make {name}}}]\n")
}

fn on_request(jobs: &[String]) -> String {
    format!("on: {{pull_request: {{}}}}\njobs:\n{}", jobs.concat())
}

fn limited(minutes: u64) -> String {
    format!("    timeout-minutes: {minutes}\n")
}

#[test]
fn a_new_gate_of_six_hours_is_refused_with_its_hours() -> Fine {
    let mut repo = ready("way-new-gate")?;
    put(&repo, CHECKS, &on_request(&[job("unit", &limited(10))]))?;
    commit(&mut repo)?;
    let slow = [job("unit", &limited(10)), job("browsers", &limited(360))];
    put(&repo, CHECKS, &on_request(&slow))?;
    assert_eq!(
        said(&repo, Outcome::Failure)?,
        [
            ".github/workflows/checks.yml:7 way-too-long",
            "own-rules: .github/workflows/checks.yml: job `browsers`: a pull request can take 6 h before it is through, and 30 min is the limit. This job is the slowest with 6 h"
        ]
    );
    let quick = [job("unit", &limited(10)), job("browsers", &limited(20))];
    put(&repo, CHECKS, &on_request(&quick))?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn jobs_in_a_row_count_together_and_jobs_side_by_side_do_not() -> Fine {
    let mut repo = ready("way-in-a-row")?;
    commit_empty(&mut repo)?;
    let after = format!("    needs: unit\n{}", limited(20));
    let rows = [
        (
            vec![job("unit", &limited(20)), job("browsers", &limited(20))],
            None,
        ),
        (
            vec![job("unit", &limited(20)), job("browsers", &after)],
            Some("40 min"),
        ),
        (
            vec![job(
                "browsers",
                &format!(
                    "    strategy: {{max-parallel: 1, matrix: {{part: [a, b, c]}}}}\n{}",
                    limited(20)
                ),
            )],
            Some("1 h"),
        ),
        (
            vec![job(
                "browsers",
                &format!(
                    "    strategy: {{matrix: {{part: [a, b, c]}}}}\n{}",
                    limited(20)
                ),
            )],
            None,
        ),
        (vec![job("browsers", "")], Some("6 h")),
    ];
    for (jobs, wanted) in rows {
        let text = on_request(&jobs);
        put(&repo, CHECKS, &text)?;
        let outcome = wanted.map_or(Outcome::Success, |_| Outcome::Failure);
        let said = said(&repo, outcome)?.concat();
        match wanted {
            Some(time) => assert!(
                said.contains(&format!("can take {time} ")),
                "{said}\n{text}"
            ),
            None => assert_eq!(said, "", "{text}"),
        }
    }
    Ok(())
}

fn commit_empty(repo: &mut Repo) -> Fine {
    put(repo, "notes.txt", "one\n")?;
    commit(repo)
}

const FIVE_ROUNDS: &str = "name: Rounds\non:\n  workflow_dispatch:\n    inputs:\n      round:\n        type: choice\n        options: [desktop, phone, tablet, second, third]\nconcurrency: {group: rounds}\njobs:\n  walk:\n    name: walk ${{ inputs.round }}\n    if: github.ref == 'refs/heads/develop' || startsWith(github.ref, 'refs/heads/hotfix/')\n    runs-on: ubuntu-latest\n    timeout-minutes: 120\n    steps: [{run: make walk}]\n";
const ASKS: &str = "import { ROUNDS } from './rounds.mjs';\nconst runs = await api(`actions/workflows/rounds.yml/runs?head_sha=${head}`);\nprocess.exit(ROUNDS.every((round) => runs.some((run) => run.name === round)) ? 0 : 1);\n";
const LIST: &str = "export const ROUNDS = ['desktop', 'phone', 'tablet', 'second', 'third'];\n";

fn gate(minutes: u64) -> String {
    format!(
        "on: {{pull_request: {{}}}}\njobs:\n  gate:\n    runs-on: ubuntu-latest\n    timeout-minutes: {minutes}\n    steps: [{{run: node {GATE}}}]\n"
    )
}

#[test]
fn rounds_that_a_person_starts_count_when_a_check_of_the_request_waits_for_them() -> Fine {
    let mut repo = ready("way-by-hand")?;
    put(&repo, ROUNDS, FIVE_ROUNDS)?;
    put(&repo, CHECKS, &gate(5))?;
    put(&repo, GATE, "process.exit(0);\n")?;
    commit_empty(&mut repo)?;
    put(&repo, "scripts/rounds.mjs", LIST)?;
    put(&repo, GATE, ASKS)?;
    let refused = said(&repo, Outcome::Failure)?.concat();
    let wanted = "a pull request can take 10 h 5 min before it is through, with 5 runs of .github/workflows/rounds.yml that somebody starts by hand, and 30 min is the limit";
    assert!(refused.contains(wanted), "{refused}");

    commit(&mut repo)?;
    put(&repo, CHECKS, &gate(4))?;
    assert_eq!(
        said(&repo, Outcome::Success)?,
        ["own-rules: 1 old finding on lines that this change does not touch"]
    );
    put(&repo, CHECKS, &gate(6))?;
    let longer = said(&repo, Outcome::Failure)?.concat();
    assert!(longer.contains("10 h 6 min"), "{longer}");
    Ok(())
}

#[test]
fn a_wait_that_comes_in_through_a_named_script_or_a_shell_file_is_found() -> Fine {
    let mut repo = ready("way-through-names")?;
    put(&repo, ROUNDS, FIVE_ROUNDS)?;
    let packages = repo.root.join("package.json");
    let plain = fs::read_to_string(&packages)?;
    let named =
        |run: &str| plain.replacen('{', &format!("{{\"scripts\": {{\"gate\": \"{run}\"}}, "), 1);
    assert!(!plain.contains("\"scripts\""), "{plain}");
    fs::write(&packages, named("true"))?;
    put(
        &repo,
        CHECKS,
        &gate(5).replace(&format!("node {GATE}"), "bun run gate"),
    )?;
    put(&repo, "scripts/wait.sh", "true\n")?;
    commit_empty(&mut repo)?;
    let waits = "gh run list --workflow rounds.yml --commit \"$HEAD\"\n";
    fs::write(&packages, named("bash scripts/wait.sh"))?;
    put(&repo, "scripts/wait.sh", waits)?;
    let both = said(&repo, Outcome::Failure)?.concat();
    assert!(both.contains("2 h 5 min"), "{both}");
    commit(&mut repo)?;
    fs::write(&packages, named("true"))?;
    commit(&mut repo)?;
    fs::write(&packages, named("bash scripts/wait.sh"))?;
    let by_name = said(&repo, Outcome::Failure)?.concat();
    assert!(by_name.contains("2 h 5 min"), "{by_name}");
    Ok(())
}

#[test]
fn rounds_that_nothing_waits_for_and_a_run_by_the_clock_are_nobodys_wait() -> Fine {
    let mut repo = ready("way-by-clock")?;
    commit_empty(&mut repo)?;
    put(&repo, ROUNDS, FIVE_ROUNDS)?;
    let weekly = "on: {schedule: [{cron: '0 3 * * 0'}]}\njobs:\n  all:\n    runs-on: ubuntu-latest\n    timeout-minutes: 300\n    steps: [{run: make all}]\n";
    put(&repo, ".github/workflows/weekly.yml", weekly)?;
    assert_eq!(said(&repo, Outcome::Success)?, [""; 0]);
    Ok(())
}

#[test]
fn a_person_can_give_a_project_more_time_or_less() -> Fine {
    let mut repo = ready("way-minutes")?;
    commit_empty(&mut repo)?;
    put(&repo, CHECKS, &on_request(&[job("unit", &limited(25))]))?;
    for (minutes, outcome) in [(24, Outcome::Failure), (25, Outcome::Success)] {
        let settings = format!(
            "{{\"schema_version\": 1, \"deploy_units\": [], \"way_minutes\": {minutes}}}\n"
        );
        put(&repo, "hard-eng.json", &settings)?;
        said(&repo, outcome)?;
    }
    repo.append(CHECKS, &job("more", &limited(26)))?;
    said(&repo, Outcome::Failure)?;
    Ok(())
}
