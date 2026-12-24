//! The Appwrite stack of `hard-eng stack`.
use super::stack_project::{APPWRITE_FILES, COMPOSE, PROGRAM, Project, Server, Tested};

fn appwrite(name: &str) -> Result<(Project, Server), Box<dyn std::error::Error>> {
    let project = Project::new(name, &APPWRITE_FILES)?;
    let server = project.server()?;
    Ok((project, server))
}

/// The lines of the log in order, each cut to the words that the test names.
#[test]
fn an_appwrite_stack_is_set_up_and_pushed_and_taken_down_with_nothing_secret_printed() -> Tested {
    let (project, server) = appwrite("stack-appwrite")?;
    let told = project.stack(&PROGRAM)?;
    told.says(7, &[]);
    let requests = server.requests();
    let calls: Vec<&str> = requests
        .iter()
        .filter_map(|request| request.split(" cookie=").next())
        .collect();
    assert_eq!(
        calls,
        [
            "GET /v1/health/version",
            "POST /v1/account",
            "POST /v1/account/sessions/email",
            "POST /v1/teams",
            "POST /v1/projects",
            "POST /v1/projects/demo/keys",
        ],
        "{}",
        told.all()
    );
    assert!(
        requests[3..]
            .iter()
            .all(|request| request.contains("cookie=a_session_console=PLANTEDCOOKIE ")),
        "{requests:?}"
    );
    let password = requests[1]
        .split_once("\"password\":\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .ok_or("no password")?
        .0;
    assert!(password.len() >= 16, "{password}");
    for secret in ["PLANTEDKEY", "PLANTEDCOOKIE", password] {
        assert!(!told.all().contains(secret), "{}", told.all());
    }
    let log = project.log();
    let endpoint = format!("http://localhost:{}/v1", server.port);
    assert!(
        log.contains(&format!(
            "appwrite client --endpoint {endpoint} --project-id demo --key PLANTEDKEY HOME="
        )),
        "{log}"
    );
    let home = std::env::var("HOME")?;
    assert!(!log.contains(&format!("HOME={home}\n")), "{log}");
    assert!(log.contains("appwrite push all --all --force "), "{log}");
    let at = |part: &str| log.find(part).ok_or(format!("no {part} in {log}"));
    assert!(at("up -d [he-")? < at("appwrite push")?, "{log}");
    assert!(at("appwrite push")? < at("program")?, "{log}");
    assert!(at("program")? < at("compose down [he-")?, "{log}");
    assert!(!project.has("up"));
    Ok(())
}

fn project_name(log: &str) -> Option<&str> {
    let line = log.lines().find(|line| line.contains(" up -d ["))?;
    line.split_once('[')?.1.strip_suffix(']')
}

#[test]
fn each_checkout_has_its_own_compose_project_and_keeps_it() -> Tested {
    let mut names = Vec::new();
    for copy in ["stack-name-one", "stack-name-two", "stack-name-one"] {
        let (project, _server) = appwrite(copy)?;
        project.stack(&PROGRAM)?.says(7, &[]);
        let log = project.log();
        let name = project_name(&log).ok_or(log.clone())?.to_owned();
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_".contains(c)),
            "{name}"
        );
        names.push(name);
    }
    assert_ne!(names[0], names[1]);
    assert_eq!(names[0], names[2]);
    Ok(())
}

#[test]
fn a_second_start_on_a_running_stack_that_holds_the_account_passes_and_leaves_it() -> Tested {
    let (project, server) = appwrite("stack-second")?;
    project.mark("up", "")?;
    for call in ["POST /v1/account", "POST /v1/teams", "POST /v1/projects"] {
        server.answers(call, 409, "{\"message\":\"already exists\"}");
    }
    server.answers("POST /v1/account/sessions/email", 201, "{}");
    server.answers(
        "POST /v1/projects/demo/keys",
        201,
        "{\"secret\":\"PLANTEDKEY\"}",
    );
    project.stack(&PROGRAM)?.says(7, &[]);
    let log = project.log();
    assert!(log.contains("appwrite push all"), "{log}");
    assert!(!log.contains("down"), "{log}");
    assert!(project.has("up"));
    Ok(())
}

#[test]
fn a_failed_setup_call_is_one_line_with_the_call_and_the_reason_of_the_server() -> Tested {
    for (at, call) in [
        "POST /v1/account",
        "POST /v1/account/sessions/email",
        "POST /v1/teams",
        "POST /v1/projects",
        "POST /v1/projects/demo/keys",
    ]
    .into_iter()
    .enumerate()
    {
        let (project, server) = appwrite(&format!("stack-call-{at}"))?;
        let reason = "{\"message\":\"Fixture: not ready.\\nPLANTEDCOOKIE\",\"code\":503}";
        server.answers(call, 503, reason);
        if call == "POST /v1/account" {
            server.answers(
                "POST /v1/account/sessions/email",
                401,
                "{\"message\":\"no\"}",
            );
        }
        let told = project.stack(&PROGRAM)?;
        told.says(1, &[]);
        let named: Vec<&str> = told
            .err
            .lines()
            .filter(|line| line.contains("Fixture: not ready."))
            .collect();
        assert_eq!(named.len(), 1, "{call}: {}", told.all());
        assert!(
            named[0].contains(&format!("{call} failed with status 503")),
            "{call}: {}",
            told.all()
        );
        for absent in ["KeyError", "Traceback", "PLANTEDKEY"] {
            assert!(!told.all().contains(absent), "{call}: {}", told.all());
        }
        if at > 1 {
            assert!(!told.all().contains("PLANTEDCOOKIE"), "{}", told.all());
        }
        let log = project.log();
        assert!(!log.contains("program") && log.contains("down"), "{log}");
    }
    Ok(())
}

#[test]
fn a_push_that_fails_names_the_push_and_hides_the_key() -> Tested {
    let (project, _server) = appwrite("stack-push-fails")?;
    project.mark(
        "push-fails",
        "error: PLANTEDKEY has no scope tables.write\n",
    )?;
    let told = project.stack(&PROGRAM)?;
    told.says(1, &["appwrite push all", "no scope tables.write"]);
    assert!(!told.all().contains("PLANTEDKEY"), "{}", told.all());
    assert!(!project.has("up"));
    Ok(())
}

#[test]
fn a_key_made_in_the_console_replaces_the_setup_calls() -> Tested {
    let (project, server) = appwrite("stack-given-key")?;
    let mut run = project.command(&PROGRAM)?;
    run.env("HARD_ENG_APPWRITE_KEY", "PLANTEDGIVEN");
    let told = super::stack_project::told(run)?;
    told.says(7, &[]);
    assert!(!told.all().contains("PLANTEDGIVEN"), "{}", told.all());
    assert_eq!(server.requests().len(), 1);
    assert!(project.log().contains("--key PLANTEDGIVEN "));
    Ok(())
}

#[test]
fn a_server_that_never_gets_healthy_fails_after_the_wait_and_is_taken_down() -> Tested {
    let (project, server) = appwrite("stack-unhealthy")?;
    server.answers("GET /v1/health/version", 504, "Gateway Timeout");
    let mut words = vec!["--wait", "1"];
    words.extend(PROGRAM);
    project
        .stack(&words)?
        .says(1, &["/v1/health/version", "504", "1 second"]);
    let log = project.log();
    assert!(log.contains("down") && !log.contains("program"), "{log}");
    Ok(())
}

#[test]
fn a_compose_file_that_two_checkouts_would_share_is_refused_with_line_and_value() -> Tested {
    let (project, _server) = appwrite("stack-compose")?;
    let bad = COMPOSE
        .replace(
            "  appwrite:\n    image",
            "  appwrite:\n    container_name: appwrite\n    image",
        )
        .replace("${COMPOSE_PROJECT_NAME}_appwrite", "appwrite")
        .replace(
            "  appwrite: {}\n",
            "  appwrite:\n  builds:\n    name: builds\n",
        );
    project.write("appwrite/docker-compose.yml", &bad)?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(
        1,
        &[
            "appwrite/docker-compose.yml:7",
            "appwrite/docker-compose.yml:10",
            "appwrite/docker-compose.yml:15",
            "traefik.docker.network=${COMPOSE_PROJECT_NAME}_appwrite",
            "${COMPOSE_PROJECT_NAME}_builds",
        ],
    );
    assert_eq!(project.log(), "");

    let shared = COMPOSE
        .replace("${COMPOSE_PROJECT_NAME}_appwrite", "proxy")
        .replace(
            "  appwrite: {}\n",
            "  appwrite: {}\n  outside:\n    external: true\n    name: proxy\n",
        );
    project.write("appwrite/docker-compose.yml", &shared)?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(7, &[]);
    Ok(())
}
