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

/// The findings of the rule after one check, without the end of the sentence that is the same each time.
fn said(repo: &Repo, result: Outcome) -> Result<Vec<String>, Box<dyn Error>> {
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
const ASKS: &str = "import { ROUNDS } from './rounds';\nconst runs = await api(`actions/workflows/rounds.yml/runs?head_sha=${head}`);\nprocess.exit(ROUNDS.every((round) => runs.some((run) => run.name === round)) ? 0 : 1);\n";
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
    let next = "bun run wait\", \"wait\": \"bash scripts/wait.sh";
    fs::write(&packages, named(next))?;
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
    let mut held = "{".to_owned();
    for (minutes, outcome) in [(24, Outcome::Failure), (25, Outcome::Success)] {
        let wanted = format!("{{\"way_minutes\": {minutes},");
        repo.edit("hard-eng.json", |text| text.replacen(&held, &wanted, 1))?;
        said(&repo, outcome)?;
        held = wanted;
    }
    repo.append(CHECKS, &job("more", &limited(26)))?;
    said(&repo, Outcome::Failure)?;
    Ok(())
}

fn workflow(on: &str, jobs: &[String]) -> String {
    let group = "concurrency: {group: all, cancel-in-progress: false}";
    format!("on: {on}\n{group}\njobs:\n{}", jobs.concat())
}

fn needs(before: &str, minutes: u64) -> String {
    format!("    needs: {before}\n{}", limited(minutes))
}

/// What a change does, its files, and the words of its refusal.
type Row<'a> = (&'a str, &'a [(&'a str, String)], Option<&'a str>);

/// One change of a project for each row, and the words of its refusal.
fn each(name: &str, base: &[(&str, &str)], rows: &[Row<'_>]) -> Fine {
    for (at, (what, files, wanted)) in rows.iter().enumerate() {
        let mut repo = ready(&format!("way-{name}-{at}"))?;
        for (path, body) in base {
            put(&repo, path, body)?;
        }
        commit_empty(&mut repo)?;
        for (path, body) in *files {
            put(&repo, path, body)?;
        }
        let outcome = wanted.map_or(Outcome::Success, |_| Outcome::Failure);
        let said = said(&repo, outcome)
            .map_err(|why| format!("{what}: {why}"))?
            .concat();
        assert_eq!(
            said.contains("way-too-long"),
            wanted.is_some(),
            "{what}: {said}"
        );
        assert!(said.contains(wanted.unwrap_or_default()), "{what}: {said}");
    }
    Ok(())
}

#[test]
fn a_slow_job_that_only_moves_to_another_file_is_no_new_wait() -> Fine {
    let own = ".github/workflows/ci.yml";
    let slow = |minutes| on_request(&[job("browsers", &limited(minutes))]);
    let quick = on_request(&[job("unit", &limited(10))]);
    each(
        "moved",
        &[(own, &slow(60))],
        &[
            (
                "the same job",
                &[(CHECKS, slow(60)), (own, quick.clone())],
                None,
            ),
            (
                "a slower one",
                &[(CHECKS, slow(61)), (own, quick)],
                Some("1 h 1 min"),
            ),
        ],
    )
}

#[test]
fn a_file_with_the_name_of_our_workflow_gets_no_more_time() -> Fine {
    let slow = on_request(&[job("browsers", &limited(80))]);
    let path = ".github/workflows/ci.yml";
    each(
        "named",
        &[],
        &[("its own jobs", &[(path, slow)], Some("1 h 20 min"))],
    )
}

const CALLED: &str = ".github/workflows/called.yml";
const NIGHTLY: &str = "on:\n  schedule: [{cron: '0 3 * * *'}]\n  workflow_dispatch: {}\njobs:\n  all:\n    runs-on: ubuntu-latest\n    timeout-minutes: 300\n    steps: [{run: make all}]\n";

#[test]
fn only_runs_of_this_commit_that_somebody_else_starts_are_a_wait() -> Fine {
    let nightly = ".github/workflows/nightly.yml";
    let list = "gh run list --workflow nightly.yml";
    let script = |text: String| {
        vec![
            (
                CHECKS,
                gate(10).replace(&format!("node {GATE}"), "bash scripts/wait.sh"),
            ),
            ("scripts/wait.sh", text),
        ]
    };
    let last = script(format!(
        "id=$({list} --json headSha,databaseId --jq '.[0].databaseId')\ngh run download \"$id\"\n"
    ));
    let this = script(format!(
        "{list} --commit \"$SHA\" --status success | grep .\n"
    ));
    let by_field = script(
        "gh api \"repos/o/n/actions/workflows/nightly.yml/runs?head_sha=$SHA\" | grep success\n"
            .to_owned(),
    );
    let started = script(format!(
        "gh workflow run nightly.yml\n{list} --commit \"$SHA\"\n"
    ));
    let by_hand = "5 h 10 min before it is through, with a run of .github/workflows/nightly.yml that somebody starts by hand";
    each(
        "nightly",
        &[(nightly, NIGHTLY)],
        &[
            ("the last run of any commit", &last, None),
            ("the run of this commit", &this, Some(by_hand)),
            ("the same by the address", &by_field, Some(by_hand)),
            ("a run that the job starts itself", &started, None),
        ],
    )
}

#[test]
fn a_push_waits_only_up_to_its_deploy() -> Fine {
    let live = "    environment: production\n";
    let staging = "    environment: staging\n";
    let deploy = |more: String| job("deploy", &more).replace("make deploy", "npx wrangler deploy");
    let main = "{push: {branches: [main]}}";
    let path = ".github/workflows/live.yml";
    let after = |minutes| {
        let jobs = [
            deploy(live.to_owned() + &limited(10)),
            job("walk", &needs("deploy", minutes)),
        ];
        workflow(main, &jobs)
    };
    let before = |on: &str, place: &str| {
        let jobs = [
            job("walk", &limited(40)),
            deploy(place.to_owned() + &needs("walk", 5)),
        ];
        workflow(on, &jobs)
    };
    let long = [job("walk", &limited(60))];
    let closed = "{pull_request: {types: [closed]}}";
    let develop = "{push: {branches: [develop]}}";
    let other = "{push: {branches: [experiment, 'renovate/**']}}";
    let two = [
        deploy(staging.to_owned() + &limited(10)).replace("deploy:", "deploy-staging:"),
        job("walk", &needs("deploy-staging", 25)),
        deploy(live.to_owned() + &needs("walk", 5)),
    ];
    each(
        "push",
        &[],
        &[
            ("a job behind the deploy", &[(path, after(60))], None),
            (
                "tests on main with no deploy",
                &[(path, workflow(main, &long))],
                None,
            ),
            ("a clean-up", &[(path, workflow(closed, &long))], None),
            ("another branch", &[(path, before(other, staging))], None),
            (
                "a job before the deploy",
                &[(path, before(main, live))],
                Some("a push can take 45 min before it is live"),
            ),
            (
                "the same on each push",
                &[(path, before("push", live))],
                Some("45 min before it is live"),
            ),
            (
                "before the deploy to staging",
                &[(path, before(develop, staging))],
                Some("45 min before it is live"),
            ),
            (
                "between two deploys",
                &[(path, workflow(main, &two))],
                Some("40 min before it is live"),
            ),
        ],
    )
}

#[test]
fn a_limit_that_a_called_workflow_gets_is_read_and_one_that_no_file_tells_is_named() -> Fine {
    let called = |minutes: u64, with: &str| {
        let on =
            format!("{{workflow_call: {{inputs: {{t: {{type: number, default: {minutes}}}}}}}}}");
        let own = workflow(
            &on,
            &[job("unit", "    timeout-minutes: ${{ inputs.t }}\n")],
        );
        let calls = format!(
            "on: {{pull_request: {{}}}}\njobs:\n  all:\n    uses: ./.github/workflows/unit.yml\n{with}"
        );
        [(".github/workflows/unit.yml", own), (CHECKS, calls)]
    };
    let open = "    timeout-minutes: ${{ vars.T || 20 }}\n";
    let open = on_request(&[job("unit", open)]);
    let unread =
        "6 h, because its `timeout-minutes` cannot be read from the files. Write a plain number";
    let none = on_request(&[job("unit", "")]);
    each(
        "limits",
        &[],
        &[
            ("the stated number", &called(10, ""), None),
            (
                "a stated number that is too long",
                &called(45, ""),
                Some("slowest with 45 min"),
            ),
            (
                "a given number",
                &called(10, "    with: {t: 45}\n"),
                Some("slowest with 45 min"),
            ),
            ("a variable of the host", &[(CHECKS, open)], Some(unread)),
            (
                "no number",
                &[(CHECKS, none)],
                Some("because it has no `timeout-minutes`"),
            ),
        ],
    )
}

#[test]
fn the_slowest_job_is_one_of_those_that_run_one_after_the_other() -> Fine {
    let jobs = [
        job("a", &limited(10)),
        job("b", &needs("a", 11)),
        job("c", &needs("b", 10)),
        job("d", &needs("c", 10)),
        job("wide", &limited(25)),
    ];
    let wanted = "job `b`: a pull request can take 41 min before it is through, and 30 min is the limit. These run one after the other: `a` 10 min, `b` 11 min, `c` 10 min, `d` 10 min. This job is the slowest with 11 min";
    each(
        "row",
        &[],
        &[(
            "four in a row",
            &[(CHECKS, on_request(&jobs))],
            Some(wanted),
        )],
    )
}

#[test]
fn a_wait_is_found_behind_each_way_to_start_a_script() -> Fine {
    let waits = "gh run list --workflow rounds.yml --commit \"$HEAD\"\n".to_owned();
    let run = |text: &str| gate(5).replace(&format!("node {GATE}"), text);
    let inner = ("scripts/b.sh", waits.clone());
    let action = "runs:\n  using: composite\n  steps:\n    - shell: bash\n      run: bash \"${{ github.action_path }}/wait.sh\"\n";
    let uses = gate(5).replace(&format!("run: node {GATE}"), "uses: ./.github/actions/wait");
    let packages = |scripts: &str| {
        (
            "tools/package.json",
            format!("{{\"name\": \"tools\", \"scripts\": {{{scripts}}}}}\n"),
        )
    };
    let in_tools = |text: &str| {
        let step = format!("run: {text}, working-directory: tools");
        gate(5).replace(&format!("run: node {GATE}"), &step)
    };
    let two = "2 h 5 min";
    each(
        "started",
        &[(ROUNDS, FIVE_ROUNDS)],
        &[
            (
                "a shell file in a shell file",
                &[
                    (CHECKS, run("bash scripts/a.sh")),
                    ("scripts/a.sh", "bash scripts/b.sh\n".into()),
                    inner.clone(),
                ],
                Some(two),
            ),
            (
                "a file beside it",
                &[
                    (CHECKS, run("bash scripts/a.sh")),
                    ("scripts/a.sh", "\"$(dirname \"$0\")/b.sh\"\n".into()),
                    inner.clone(),
                ],
                Some(two),
            ),
            (
                "a name in a shell file",
                &[
                    (CHECKS, in_tools("bash go.sh")),
                    ("tools/go.sh", "npm run wait\n".into()),
                    packages("\"wait\": \"bash scripts/b.sh\""),
                    inner.clone(),
                ],
                Some(two),
            ),
            (
                "an action of the project",
                &[
                    (CHECKS, uses),
                    (".github/actions/wait/action.yml", action.into()),
                    (".github/actions/wait/wait.sh", waits),
                ],
                Some(two),
            ),
            (
                "a word that is no name",
                &[
                    (CHECKS, in_tools("bun run lint")),
                    packages("\"lint\": \"biome check .\", \"check\": \"bash scripts/b.sh\""),
                    inner,
                ],
                None,
            ),
        ],
    )
}

/// The first line of the program's own workflow over jobs that it holds.
fn stamped(body: &str) -> Result<String, Box<dyn Error>> {
    let said: serde_json::Value = yaml_serde::from_str(body)?;
    let digest = hard_eng::tools::sha256_hex(said.to_string().as_bytes());
    let digest = digest.get(..16).unwrap_or(&digest);
    Ok(format!(
        "# Written by `hard-eng install`, sha256:{digest}. Keep your own jobs in another file.\n{body}"
    ))
}

#[test]
fn an_edit_of_our_own_workflow_that_makes_it_no_slower_passes() -> Fine {
    let own = ".github/workflows/ci.yml";
    let jobs = |end| on_request(&[job("walk", &limited(50)), job("end", &needs("walk", end))]);
    let ours = stamped(&jobs(50))?;
    let edit = |from: &str, to: &str| {
        assert!(ours.contains(from), "{ours}");
        ours.replace(from, to)
    };
    let more = edit("{run: make walk}", "{run: make walk}, {run: make more}");
    let quicker = edit(&needs("walk", 50), &needs("walk", 40));
    let slower = edit(&needs("walk", 50), &needs("walk", 60));
    let beside = on_request(&[job("unit", &limited(40))]);
    each(
        "ours",
        &[(own, &ours)],
        &[
            ("one more step", &[(own, more)], None),
            ("a shorter limit", &[(own, quicker)], None),
            ("a longer one", &[(own, slower)], Some("1 h 50 min")),
            ("a slow file beside it", &[(CHECKS, beside)], Some("40 min")),
        ],
    )
}

#[test]
fn a_word_with_an_expression_of_the_host_is_read_to_its_end() -> Fine {
    let packages = "{\"name\": \"tools\", \"scripts\": {\"build\": \"true\"}}\n";
    let step = |run: &str| {
        let step = format!("run: '{run}', working-directory: tools");
        gate(5).replace(&format!("run: node {GATE}"), &step)
    };
    let zip = step("zip \"app-${{ matrix.os }}.zip\" dist");
    let api = step("gh api \"repos/${{ github.repository }}/pulls/1/files\"");
    let base = [("tools/package.json", packages)];
    each(
        "words",
        &base,
        &[
            ("the name of a file", &[(CHECKS, zip)], None),
            ("an address", &[(CHECKS, api)], None),
        ],
    )
}

#[test]
fn a_script_counts_only_where_it_runs_and_a_hint_starts_nothing() -> Fine {
    let nightly = ".github/workflows/nightly.yml";
    let waits = "gh run list --workflow rounds.yml --commit \"$HEAD\"\n";
    let step = |run: &str| gate(5).replace(&format!("run: node {GATE}"), &format!("run: '{run}'"));
    let shell = |text: &str| {
        let checks = step("bash scripts/own.sh");
        [(CHECKS, checks), ("scripts/own.sh", text.to_owned())]
    };
    let node = |text: &str| [(CHECKS, gate(5)), (GATE, text.to_owned())];
    let on_push = gate(5)
        .replace("on: {pull_request: {}}", "on: {pull_request: {}, push: {}}")
        .replace(
            &format!("{{run: node {GATE}}}"),
            "{if: github.event_name == 'push', run: bash scripts/wait.sh}",
        );
    let two = Some("2 h 5 min");
    each(
        "runs",
        &[
            (ROUNDS, FIVE_ROUNDS),
            (nightly, NIGHTLY),
            ("scripts/wait.sh", waits),
            ("scripts/wait.mjs", ASKS),
        ],
        &[
            (
                "only linted",
                &[(CHECKS, step("shellcheck scripts/wait.sh"))],
                None,
            ),
            (
                "only parsed",
                &[(CHECKS, step("bash -n scripts/wait.sh"))],
                None,
            ),
            (
                "only named",
                &[(CHECKS, step("echo see scripts/wait.sh"))],
                None,
            ),
            (
                "only tested",
                &[(CHECKS, step("node --test scripts/wait.mjs"))],
                None,
            ),
            ("a step of a push", &[(CHECKS, on_push)], None),
            (
                "run",
                &[(CHECKS, step("bash -euo pipefail scripts/wait.sh"))],
                two,
            ),
            (
                "run by its path",
                &[(CHECKS, step("./scripts/wait.sh"))],
                two,
            ),
            (
                "a hint for a person",
                &shell(
                    "gh run list --workflow rounds.yml --commit \"$HEAD\" | grep success || { echo 'Start gh workflow run rounds.yml first'; exit 1; }\n",
                ),
                two,
            ),
            (
                "a comment",
                &shell(&format!(
                    "# start it with: gh workflow run rounds.yml\n{waits}"
                )),
                two,
            ),
            (
                "a start of another workflow",
                &shell(&format!("gh workflow run other.yml\n{waits}")),
                two,
            ),
            (
                "the title of the workflow",
                &shell("gh run list -w Rounds -c \"$HEAD\"\n"),
                two,
            ),
            (
                "a stop of old runs",
                &shell(&format!(
                    "id=$({}--json databaseId)\ngh run cancel \"$id\"\n",
                    waits.replace('\n', " ")
                )),
                None,
            ),
            (
                "a variable with that name",
                &shell(
                    "headSha=$(gh run list --workflow nightly.yml --limit 1 --json headSha --jq '.[0].headSha')\n",
                ),
                None,
            ),
            (
                "the same from the address",
                &shell(
                    "head_sha=$(gh api 'repos/o/n/actions/workflows/nightly.yml/runs?status=success&per_page=1' --jq '.workflow_runs[0].head_sha')\n",
                ),
                None,
            ),
            (
                "the last run, unpacked",
                &node(
                    "const { workflow_runs } = await api('actions/workflows/nightly.yml/runs?per_page=1');\nconst [{ id, head_sha }] = workflow_runs;\nconsole.log(id, head_sha);\n",
                ),
                None,
            ),
            (
                "a hint in a program",
                &node(
                    "// gh workflow run nightly.yml\nconst runs = await api('actions/workflows/nightly.yml/runs');\nif (!runs.some((run) => run.head_sha === head)) throw new Error('gh workflow run nightly.yml');\n",
                ),
                Some("5 h 5 min"),
            ),
        ],
    )
}

#[test]
fn parts_that_are_left_out_and_limits_of_each_step_are_read() -> Fine {
    let matrix = "    strategy: {max-parallel: 1, matrix: {os: [a, b, c], node: [1, 2, 3], exclude: [{os: b}, {os: c}]}}\n";
    let parts = on_request(&[job("unit", &(matrix.to_owned() + &limited(5)))]);
    let steps = |minutes: u64| {
        let one = format!(
            "steps: [{{run: make unit, timeout-minutes: {minutes}}}, {{run: make b, timeout-minutes: 5}}]"
        );
        on_request(&[job("unit", "").replace("steps: [{run: make unit}]", &one)])
    };
    let endless = on_request(&[job("unit", &limited(0))]);
    let of_part = "    strategy: {matrix: {t: [0, 10]}}\n    timeout-minutes: ${{ matrix.t }}\n";
    let one_endless = on_request(&[job("unit", of_part)]);
    let grouped = |group: &str| {
        let more = "    strategy: {matrix: {part: [a, b, c, d]}}\n";
        let group = format!("    concurrency: {{group: \"{group}\"}}\n");
        on_request(&[job("unit", &[more, &group, &limited(10)].concat())])
    };
    each(
        "parts",
        &[],
        &[
            ("three parts of nine", &[(CHECKS, parts)], None),
            ("short steps", &[(CHECKS, steps(20))], None),
            ("a long step", &[(CHECKS, steps(40))], Some("45 min")),
            ("a step without an end", &[(CHECKS, steps(0))], Some("6 h")),
            (
                "a job without an end",
                &[(CHECKS, endless)],
                Some("because a `timeout-minutes` of 0 is no limit"),
            ),
            (
                "one part without an end",
                &[(CHECKS, one_endless)],
                Some("6 h"),
            ),
            (
                "a group with the word in its name",
                &[(CHECKS, grouped("${{ format('matrix-{0}', github.ref) }}"))],
                Some("40 min"),
            ),
            (
                "a group for each part",
                &[(CHECKS, grouped("x-${{ matrix['part'] }}"))],
                None,
            ),
            (
                "the same by its place",
                &[(CHECKS, grouped("x-${{ strategy.job-index }}"))],
                None,
            ),
            (
                "one group for all parts",
                &[(CHECKS, grouped("matrix-${{ github.ref }}"))],
                Some("40 min"),
            ),
        ],
    )
}

#[test]
fn a_run_that_the_workflow_starts_itself_needs_nobody() -> Fine {
    let start = "gh workflow run rounds.yml --ref \"$HEAD\"";
    let wait = "gh run list --workflow rounds.yml --commit \"$HEAD\"";
    let step = |first: &str| {
        let steps = format!("steps: [{{run: '{first}'}}, {{run: '{wait}'}}]");
        gate(5).replace(&format!("steps: [{{run: node {GATE}}}]"), &steps)
    };
    let starts = format!(
        "  start:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    steps: [{{run: '{start}'}}]\n"
    );
    let before = step("true").replace("  gate:\n", "  gate:\n    needs: start\n") + &starts;
    let behind = step("true") + &starts.replace("  start:\n", "  start:\n    needs: gate\n");
    let caller = format!(
        "on: {{pull_request: {{}}}}\njobs:\n{starts}  gate:\n    needs: start\n    uses: ./{CALLED}\n"
    );
    let called = step("true").replace("on: {pull_request: {}}", "on: {workflow_call: {}}");
    let node = |text: &str| [(CHECKS, gate(5)), (GATE, format!("{text}\n{ASKS}"))];
    let two = Some("2 h 5 min");
    each(
        "itself",
        &[
            (ROUNDS, FIVE_ROUNDS),
            ("scripts/rounds.mjs", LIST),
            ("scripts/start.sh", &format!("{start}\n")),
        ],
        &[
            ("a step before", &[(CHECKS, step(start))], None),
            (
                "a script before",
                &[(CHECKS, step("bash scripts/start.sh"))],
                None,
            ),
            ("a job before", &[(CHECKS, before)], None),
            (
                "a program",
                &node("await $`gh workflow run rounds.yml`;"),
                None,
            ),
            (
                "a helper of a program",
                &node("gh('workflow run rounds.yml');"),
                None,
            ),
            ("nobody", &[(CHECKS, step("true"))], two),
            (
                "a job that waits for it",
                &[(CHECKS, behind)],
                Some("2 h 10 min"),
            ),
            (
                "the workflow that calls it",
                &[(CHECKS, caller), (CALLED, called)],
                None,
            ),
            (
                "another run",
                &[(CHECKS, step("gh workflow run other.yml"))],
                two,
            ),
        ],
    )
}

#[test]
fn each_slow_job_is_named_at_once() -> Fine {
    let mut repo = ready("way-each")?;
    commit_empty(&mut repo)?;
    let jobs = [
        job("walk", &limited(35)),
        job("lint", &limited(5)),
        job("browsers", &limited(45)),
        job("end", &needs("[walk, browsers]", 5)),
    ];
    put(&repo, CHECKS, &on_request(&jobs))?;
    let said = said(&repo, Outcome::Failure)?;
    let found = said.iter().filter(|line| line.contains("way-too-long"));
    assert_eq!(found.count(), 2, "{said:?}");
    let said = said.concat();
    for time in ["40 min", "50 min"] {
        assert!(said.contains(&format!("can take {time} ")), "{said}");
    }
    Ok(())
}

#[test]
fn a_job_that_takes_no_time_keeps_the_way_before_it() -> Fine {
    let skipped = "on: {workflow_call: {}}\njobs:\n  none:\n    if: ${{ false }}\n    runs-on: ubuntu-latest\n    steps: [{run: make none}]\n";
    let away = "acme/tools/.github/workflows/c.yml@3d3c42e5aac5ba805825da76410c181273ba90b1";
    let between = |uses: &str| {
        let middle = format!("  middle:\n    needs: walk\n    uses: {uses}\n");
        let jobs = [
            job("walk", &limited(25)),
            middle,
            job("end", &needs("middle", 25)),
        ];
        on_request(&jobs)
    };
    let deploy = format!("  deploy:\n    needs: walk\n    uses: {away}\n");
    let push = workflow(
        "{push: {branches: [main]}}",
        &[job("walk", &limited(60)), deploy],
    );
    each(
        "no-time",
        &[(CALLED, skipped)],
        &[
            (
                "a workflow of another project",
                &[(CHECKS, between(away))],
                Some("50 min"),
            ),
            (
                "a called one that does nothing",
                &[(CHECKS, between(&format!("./{CALLED}")))],
                Some("50 min"),
            ),
            (
                "a deploy of another project",
                &[(CHECKS, push)],
                Some("a push can take 1 h before it is live"),
            ),
        ],
    )
}
