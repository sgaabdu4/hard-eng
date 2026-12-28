//! The checks of a project beside those of Hard Eng.
use super::*;

/// A run of another workflow of the project on the same head.
fn other_run(head: &str, id: u64, event: &str, conclusion: Option<&str>) -> Value {
    let mut run = run_json(head, 1, "completed");
    run["id"] = json!(id);
    run["path"] = json!(".github/workflows/app.yml");
    run["event"] = json!(event);
    run["conclusion"] = json!(conclusion);
    if conclusion.is_none() {
        run["status"] = json!("in_progress");
    }
    run
}

#[test]
fn a_red_or_running_workflow_of_the_project_refuses_and_its_newest_run_counts()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-project-red")?;
    let red = "project-check-red: the workflow .github/workflows/app.yml (run";
    let open = "project-check-open: the workflow .github/workflows/app.yml (run";
    type Others = &'static [(u64, &'static str, Option<&'static str>)];
    let rows: [(Others, &str); 18] = [
        (&[(201, "pull_request", Some("failure"))], red),
        (&[(201, "push", Some("timed_out"))], red),
        (&[(201, "pull_request", Some("cancelled"))], red),
        (&[(201, "pull_request", None)], open),
        (
            &[
                (201, "pull_request", Some("failure")),
                (202, "pull_request", Some("success")),
            ],
            "",
        ),
        (
            &[
                (202, "pull_request", Some("cancelled")),
                (201, "push", Some("success")),
            ],
            "",
        ),
        (
            &[
                (202, "pull_request", Some("failure")),
                (201, "push", Some("success")),
            ],
            red,
        ),
        (
            &[
                (201, "push", Some("cancelled")),
                (202, "pull_request", None),
            ],
            open,
        ),
        (&[(201, "pull_request", Some("skipped"))], ""),
        // A run that tested nothing hides no red one, and none that still runs.
        (
            &[
                (201, "pull_request", Some("failure")),
                (202, "pull_request", Some("skipped")),
            ],
            red,
        ),
        (
            &[
                (200, "push", Some("success")),
                (201, "pull_request", Some("failure")),
                (202, "pull_request", Some("cancelled")),
            ],
            red,
        ),
        (
            &[
                (200, "workflow_dispatch", Some("success")),
                (201, "pull_request", Some("failure")),
                (202, "pull_request", Some("cancelled")),
            ],
            red,
        ),
        (
            &[
                (201, "pull_request", None),
                (202, "pull_request", Some("skipped")),
            ],
            open,
        ),
        (&[(201, "deployment_status", Some("failure"))], red),
        (&[(201, "pull_request_review", Some("failure"))], red),
        // A run by hand, by a clock or by another program is a trial.
        (&[(201, "workflow_dispatch", Some("failure"))], ""),
        (&[(201, "schedule", Some("failure"))], ""),
        (&[(201, "repository_dispatch", Some("failure"))], ""),
    ];
    for (others, wanted) in rows {
        let mut world = standard(&case)?;
        for (id, event, conclusion) in others {
            let run = other_run(&case.head, *id, event, *conclusion);
            world.runs.push(run);
        }
        let answer = ask(&case, &start(world)?, &[])?;
        if wanted.is_empty() {
            assert_eq!(answer.code, Some(0), "{others:?} {}", answer.err);
        } else {
            assert_eq!(answer.code, Some(1), "{others:?} {}", answer.out);
            assert!(answer.err.contains(wanted), "{others:?} {}", answer.err);
            let is_red = answer.err.contains("project-check-red");
            assert_eq!(is_red, wanted == red, "{others:?} {}", answer.err);
        }
    }
    Ok(())
}

#[test]
fn an_earlier_run_of_the_workflow_that_asks_stops_nothing() -> Result<(), Box<dyn Error>> {
    let case = case("decide-project-own")?;
    let mut world = standard(&case)?;
    let red = other_run(&case.head, 201, "pull_request", Some("failure"));
    world.runs.push(red);
    let running = other_run(&case.head, 202, "pull_request_review", None);
    world.runs.push(running);
    let fake = start(world)?;
    let own = |file: &str| format!("{REPO}/.github/workflows/{file}@refs/heads/main");
    for (file, code) in [("app.yml", 0), ("other.yml", 1)] {
        let own = own(file);
        let env = [
            ("GITHUB_WORKFLOW_REF", own.as_str()),
            ("GITHUB_RUN_ID", "202"),
        ];
        let answer = ask_env(&case, &fake, &[], &env)?;
        assert_eq!(answer.code, Some(code), "{file}: {}", answer.err);
    }
    Ok(())
}

#[test]
fn a_wait_also_covers_a_running_check_of_another_app() -> Result<(), Box<dyn Error>> {
    let case = case("decide-app-wait")?;
    let mut world = standard(&case)?;
    let suite = |status: &str, ended: Option<&str>| json!([{"id": 3, "app": {"slug": "builder"}, "status": status, "conclusion": ended, "latest_check_runs_count": 1}]);
    world.pulls[0]["mergeable_state"] = json!("blocked");
    world.outside = (suite("in_progress", None), json!([]));
    world.suites_later = Some(suite("completed", Some("success")));
    let answer = ask(&case, &start(world)?, &["--wait", "20"])?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);
    Ok(())
}

#[test]
fn a_wait_ends_when_the_answer_is_no_already() -> Result<(), Box<dyn Error>> {
    let case = case("decide-wait-no")?;
    for row in ["red run", "run of no request", "red state"] {
        let mut world = standard(&case)?;
        world.runs.push(other_run(&case.head, 201, "push", None));
        match row {
            "red run" => world.runs[0]["conclusion"] = json!("failure"),
            "run of no request" => world.runs[0]["pull_requests"] = json!([]),
            _ => {
                world.pulls[0]["mergeable_state"] = json!("blocked");
                let red = json!([{"context": "preview", "state": "failure"}]);
                world.outside = (json!([]), red);
            }
        }
        let since = std::time::Instant::now();
        let answer = ask(&case, &start(world)?, &["--wait", "40"])?;
        assert_eq!(answer.code, Some(1), "{row}: {}", answer.out);
        assert!(since.elapsed().as_secs() < 20, "{row}");
    }
    Ok(())
}

#[test]
fn a_wait_also_covers_a_running_workflow_of_the_project() -> Result<(), Box<dyn Error>> {
    let case = case("decide-project-wait")?;
    let mut world = standard(&case)?;
    let mut later = world.runs.clone();
    later.push(other_run(&case.head, 201, "push", Some("success")));
    world.runs.push(other_run(&case.head, 201, "push", None));
    world.runs_later = Some(later);
    let fake = start(world)?;
    let answer = ask(&case, &fake, &["--wait", "20"])?;
    assert_eq!(answer.code, Some(0), "{}", answer.err);
    Ok(())
}

#[test]
fn a_red_job_that_the_project_added_to_the_trusted_workflow_refuses() -> Result<(), Box<dyn Error>>
{
    let case = case("decide-project-job")?;
    let mut world = standard(&case)?;
    world.runs[0]["conclusion"] = json!("failure");
    world
        .jobs
        .push(job_json("windows", &case.head, 1, "failure"));
    let answer = ask(&case, &start(world)?, &[])?;
    let line = answer.line("project-check-red")?;
    assert!(line.contains("own part of the run (windows)"), "{line}");
    Ok(())
}

#[test]
fn a_red_check_of_another_service_refuses_and_a_clean_request_asks_for_none()
-> Result<(), Box<dyn Error>> {
    let case = case("decide-outside")?;
    let suite = |id: u64, app: &str, count: u64, status: &str, conclusion: Option<&str>| json!({"id": id, "app": {"slug": app}, "status": status, "conclusion": conclusion, "latest_check_runs_count": count});
    let quiet = json!([
        suite(1, "github-actions", 3, "completed", Some("failure")),
        suite(2, "sleeper", 0, "queued", None),
        suite(3, "builder", 1, "completed", Some("failure")),
        suite(4, "builder", 1, "completed", Some("neutral")),
    ]);
    let red = json!([suite(3, "builder", 1, "completed", Some("failure"))]);
    let running = json!([suite(3, "builder", 1, "in_progress", None)]);
    let state = |state: &str| json!([{"context": "preview", "state": state}]);
    let rows = [
        ("unstable", quiet.clone(), state("success"), ""),
        (
            "unstable",
            red.clone(),
            json!([]),
            "project-check-red: the check of the app builder",
        ),
        (
            "blocked",
            running,
            json!([]),
            "project-check-open: the check of the app builder",
        ),
        (
            "unstable",
            quiet.clone(),
            state("error"),
            "project-check-red: the check preview",
        ),
        (
            "unstable",
            quiet,
            state("pending"),
            "project-check-open: the check preview",
        ),
        ("clean", red, state("failure"), ""),
    ];
    for (given, suites, states, wanted) in rows {
        let mut world = standard(&case)?;
        world.pulls[0]["mergeable_state"] = json!(given);
        world.outside = (suites, states);
        let fake = start(world)?;
        let answer = ask(&case, &fake, &[])?;
        assert_eq!(
            answer.code,
            Some(i32::from(!wanted.is_empty())),
            "{}",
            answer.err
        );
        assert!(answer.err.contains(wanted), "{wanted} {}", answer.err);
        let asked = fake
            .targets()
            .iter()
            .any(|call| call.target.contains("/commits/"));
        assert_eq!(asked, given != "clean");
    }
    Ok(())
}
