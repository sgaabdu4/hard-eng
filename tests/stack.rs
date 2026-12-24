mod command;
mod scratch;
mod stack_project;

use stack_project::{
    APPWRITE_FILES, COMPOSE, PROGRAM, Project, SUPABASE_FILES, Server, Tested, utf8,
};
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::time::{Duration, Instant};

fn supabase(name: &str) -> Result<Project, Box<dyn std::error::Error>> {
    Project::new(name, &SUPABASE_FILES)
}

fn appwrite(name: &str) -> Result<(Project, Server), Box<dyn std::error::Error>> {
    let project = Project::new(name, &APPWRITE_FILES)?;
    let server = project.server()?;
    Ok((project, server))
}

/// The lines of the log in order, each cut to the words that the test names.
fn order(log: &str, names: &[&str]) -> Vec<String> {
    log.lines()
        .filter_map(|line| names.iter().find(|name| line.starts_with(*name)))
        .map(|name| (*name).to_owned())
        .collect()
}

const SUPABASE_STEPS: [&str; 4] = [
    "supabase status",
    "supabase start",
    "program",
    "supabase stop",
];

#[test]
fn a_supabase_stack_starts_runs_the_program_and_stops_with_its_exit_code() -> Tested {
    let project = supabase("stack-supabase")?;
    let told = project.stack(&PROGRAM)?;
    told.says(7, &[]);
    assert_eq!(
        order(&project.log(), &SUPABASE_STEPS),
        [
            "supabase status",
            "supabase start",
            "supabase status",
            "program",
            "supabase stop"
        ],
        "{}",
        told.all()
    );
    assert!(!told.all().contains("sb_secret"), "{}", told.all());
    assert!(!project.has("running"));
    Ok(())
}

#[test]
fn a_stack_that_runs_for_this_checkout_is_used_and_left_running() -> Tested {
    let project = supabase("stack-running")?;
    project.mark("running", "")?;
    project.mark(
        "containers",
        &format!("{}\n\n", utf8(&project.root.canonicalize()?)?),
    )?;
    project.stack(&PROGRAM)?.says(7, &[]);
    let log = project.log();
    assert_eq!(
        order(&log, &SUPABASE_STEPS),
        ["supabase status", "program"],
        "{log}"
    );
    assert!(project.has("running"));
    Ok(())
}

#[test]
fn the_stack_of_another_folder_is_neither_used_nor_stopped() -> Tested {
    let project = supabase("stack-foreign")?;
    project.mark("running", "")?;
    project.mark("containers", "/elsewhere/other-checkout\n")?;
    for words in [&PROGRAM[..], &["--stop"]] {
        project
            .stack(words)?
            .says(1, &["/elsewhere/other-checkout", "project_id"]);
        let log = project.log();
        assert_eq!(order(&log, &SUPABASE_STEPS), [""; 0], "{log}");
    }
    Ok(())
}

#[test]
fn without_a_program_the_stack_stays_until_stop() -> Tested {
    let project = supabase("stack-keep")?;
    project
        .stack(&[])?
        .says(0, &["http://127.0.0.1:54321", "hard-eng stack --stop"]);
    assert!(project.has("running"));
    project.log();
    project.stack(&["--stop"])?.says(0, &["stopped"]);
    assert!(project.log().contains("supabase stop\n"));
    project.stack(&["--stop"])?.says(0, &["no local stack"]);
    assert!(!project.log().contains("supabase stop"));
    Ok(())
}

#[test]
fn a_project_with_no_pin_of_the_cli_is_refused_with_the_line_to_add() -> Tested {
    let project = supabase("stack-no-pin")?;
    project.write("package.json", "{\"private\":true}\n")?;
    project.commit()?;
    project
        .stack(&PROGRAM)?
        .says(1, &["\"supabase\": \"<version>\"", "aqua:supabase/cli"]);
    assert_eq!(project.log(), "");

    project.write("mise.toml", "[tools]\n\"aqua:supabase/cli\" = \"latest\"\n")?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(1, &["latest", "one version"]);
    Ok(())
}

#[test]
fn the_pin_of_mise_names_the_version_and_wins_over_the_package_pin() -> Tested {
    let project = supabase("stack-mise")?;
    project.write("mise.toml", "[tools]\n\"aqua:supabase/cli\" = \"2.1.0\"\n")?;
    project.commit()?;
    project
        .stack(&PROGRAM)?
        .says(7, &["mise.toml", "package.json"]);
    let log = project.log();
    assert!(
        log.contains("mise exec aqua:supabase/cli@2.1.0 -- supabase start\n"),
        "{log}"
    );

    project.write("package.json", "{\"private\":true}\n")?;
    project.write("mise.toml", "[tools]\nsupabase = { version = \"2.2.0\" }\n")?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(7, &[]);
    let log = project.log();
    assert!(
        log.contains("mise exec supabase@2.2.0 -- supabase stop\n"),
        "{log}"
    );
    Ok(())
}

#[test]
fn a_package_range_needs_a_lock_and_the_installed_version_must_be_the_pinned_one() -> Tested {
    let project = supabase("stack-range")?;
    let manifest = |pin: &str| {
        format!("{{\"private\":true,\"devDependencies\":{{\"supabase\":\"{pin}\"}}}}\n")
    };
    project.write("package.json", &manifest("^3.0.0"))?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(1, &["^3.0.0", "lock file"]);

    project.write(
        "bun.lock",
        "{\"lockfileVersion\":1,\"packages\":{\"supabase\":[\"supabase@3.8.0\",\"\",{}]}}\n",
    )?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(7, &[]);

    project.installed("supabase", "supabase", "3.5.0", "#!/bin/sh\nexit 3\n")?;
    project.stack(&PROGRAM)?.says(1, &["3.5.0", "3.8.0"]);

    fs::remove_dir_all(project.root.join("node_modules"))?;
    project
        .stack(&PROGRAM)?
        .says(1, &["not installed", "install"]);
    Ok(())
}

#[test]
fn a_start_that_fails_shows_the_reason_without_a_key_and_runs_nothing() -> Tested {
    let project = supabase("stack-start-fails")?;
    project.mark(
        "start-fails",
        "port is already allocated\nSecret key: sb_secret_PLANTED\n",
    )?;
    let told = project.stack(&PROGRAM)?;
    told.says(1, &["supabase start", "port is already allocated"]);
    assert!(!told.all().contains("PLANTED"), "{}", told.all());
    let log = project.log();
    assert!(!log.contains("program"), "{log}");
    Ok(())
}

#[test]
fn an_interrupt_stops_the_program_and_the_stack() -> Tested {
    let project = supabase("stack-interrupt")?;
    let mut run = project
        .command(&[
            "--",
            "sh",
            "-c",
            "echo program >>\"$STATE/log\"; exec sleep 60",
        ])?
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(30);
    while !fs::read_to_string(project.state.join("log"))
        .unwrap_or_default()
        .contains("program")
    {
        assert!(Instant::now() < end, "the program never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    let interrupt = std::process::Command::new("kill")
        .args(["-INT", &run.id().to_string()])
        .status()?;
    assert!(interrupt.success());
    let status = run.wait()?;
    assert_eq!(status.signal(), Some(2), "{status:?}");
    assert!(project.log().contains("supabase stop\n"));
    assert!(!project.has("running"));
    Ok(())
}

#[test]
fn a_runtime_that_answers_in_another_way_is_refused_by_name() -> Tested {
    let project = supabase("stack-experimental")?;
    project.write(
        "supabase/config.toml",
        "project_id = \"demo\"\n[experimental]\nstack = true\n",
    )?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(1, &["experimental"]);
    assert_eq!(project.log(), "");
    Ok(())
}

#[test]
fn two_backends_ask_for_the_app_folder_and_the_app_folder_picks_one() -> Tested {
    let project = supabase("stack-two")?;
    project.write("other/supabase/config.toml", "project_id = \"other\"\n")?;
    project.commit()?;
    project.stack(&PROGRAM)?.says(
        1,
        &[
            "supabase/config.toml",
            "other/supabase/config.toml",
            "--app",
        ],
    );
    project
        .stack(&["--app", "other", "--", "true"])?
        .says(0, &[]);
    Ok(())
}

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
    let told = stack_project::told(run)?;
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

#[test]
fn a_wrong_command_line_is_refused_with_the_usage() -> Tested {
    let project = supabase("stack-usage")?;
    for words in [
        &["--stop", "--", "true"][..],
        &["--wait", "0"],
        &["--"],
        &["--root"],
        &["start"],
        &["--app", "../x"],
    ] {
        project.stack(words)?.says(2, &["usage: hard-eng stack"]);
    }
    assert_eq!(project.log(), "");
    Ok(())
}
