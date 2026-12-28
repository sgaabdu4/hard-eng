mod command;
mod scratch;
mod stack_appwrite;
mod stack_drift;
mod stack_project;

use stack_project::{PROGRAM, Project, SUPABASE_FILES, Tested, utf8};
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::time::{Duration, Instant};

fn supabase(name: &str) -> Result<Project, Box<dyn std::error::Error>> {
    Project::new(name, &SUPABASE_FILES)
}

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
        &format!("{}\n", utf8(&project.root.canonicalize()?)?),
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

/// Every Supabase CLI of the 2.x line before 2.110 sets no workdir label.
#[test]
fn a_stack_with_no_folder_label_is_not_stopped_or_used_as_one_of_this_checkout() -> Tested {
    let project = supabase("stack-unlabelled")?;
    project.mark("running", "")?;
    project.mark("containers", "\n\n\n")?;
    for words in [&["--stop"][..], &PROGRAM] {
        project
            .stack(words)?
            .says(1, &["no folder label", "supabase stop", "2.110"]);
        let log = project.log();
        assert_eq!(order(&log, &SUPABASE_STEPS), [""; 0], "{log}");
    }
    let own = utf8(&project.root.canonicalize()?)?.to_owned();
    project.mark(
        "containers",
        &format!("{own}\tc1\trunning\tsupabase_db_demo\n\tc2\trunning\tsupabase_kong_demo\n"),
    )?;
    project.stack(&["--stop"])?.says(1, &["supabase_kong_demo"]);
    assert!(!project.log().contains("supabase stop"));
    Ok(())
}

#[test]
fn a_stack_that_this_command_started_is_known_with_no_folder_label() -> Tested {
    let project = supabase("stack-noted")?;
    project.mark("old-cli", "")?;
    project.stack(&[])?.says(0, &[]);
    project.log();
    project.stack(&PROGRAM)?.says(7, &[]);
    let log = project.log();
    assert_eq!(
        order(&log, &SUPABASE_STEPS),
        ["supabase status", "program"],
        "{log}"
    );
    // A reset of the database makes one container anew.
    project.mark(
        "containers",
        "\tc7\trunning\tsupabase_db_demo\n\tc2\trunning\tsupabase_kong_demo\n",
    )?;
    project.stack(&["--stop"])?.says(0, &["stopped"]);
    assert!(project.log().contains("supabase stop\n"));

    // Containers that were started later by hand are not the ones of the note.
    project.mark("running", "")?;
    project.mark("containers", "\tc1\trunning\tsupabase_db_demo\n")?;
    project.stack(&["--stop"])?.says(1, &["no folder label"]);
    assert!(!project.log().contains("supabase stop"));
    Ok(())
}

#[test]
fn a_stopped_container_of_another_folder_is_seen() -> Tested {
    let project = supabase("stack-stopped")?;
    project.mark(
        "containers",
        "/elsewhere/other-checkout\tc3\texited\tsupabase_db_demo\n",
    )?;
    project
        .stack(&PROGRAM)?
        .says(1, &["/elsewhere/other-checkout", "project_id"]);
    let log = project.log();
    assert_eq!(order(&log, &SUPABASE_STEPS), [""; 0], "{log}");
    assert!(log.contains("docker ps -a "), "{log}");

    let own = utf8(&project.root.canonicalize()?)?.to_owned();
    project.mark(
        "containers",
        &format!("{own}\tc3\texited\tsupabase_db_demo\n"),
    )?;
    project.stack(&PROGRAM)?.says(7, &[]);
    let log = project.log();
    assert!(log.contains("supabase start\n"), "{log}");
    assert!(log.contains("supabase stop\n"), "{log}");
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

/// Sends the signal when the log shows the line, and gives the signal that ended the run.
fn interrupted(
    project: &Project,
    words: &[&str],
    line: &str,
    signal: &str,
) -> Result<Option<i32>, Box<dyn std::error::Error>> {
    let mut run = project
        .command(words)?
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(30);
    while !project.calls().lines().any(|held| held == line) {
        assert!(Instant::now() < end, "{line} never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    let sent = std::process::Command::new("kill")
        .args([signal, &run.id().to_string()])
        .status()?;
    assert!(sent.success());
    Ok(run.wait()?.signal())
}

#[test]
fn an_interrupt_stops_the_program_and_the_stack() -> Tested {
    let project = supabase("stack-interrupt")?;
    let program = [
        "--",
        "sh",
        "-c",
        "echo program >>\"$STATE/log\"; exec sleep 60",
    ];
    let ended = interrupted(&project, &program, "program", "-INT")?;
    assert_eq!(ended, Some(2), "{}", project.log());
    assert!(project.log().contains("supabase stop\n"));
    assert!(!project.has("running"));
    Ok(())
}

#[test]
fn a_cancel_while_the_stack_starts_stops_it_and_runs_nothing() -> Tested {
    let project = supabase("stack-cancel")?;
    project.mark("start-hangs", "")?;
    let ended = interrupted(&project, &PROGRAM, "starting", "-TERM")?;
    let log = project.log();
    assert_eq!(ended, Some(15), "{log}");
    assert!(log.contains("supabase stop\n"), "{log}");
    assert!(!log.contains("program"), "{log}");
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
    project
        .stack(&["start"])?
        .says(2, &["start is not a flag of stack"]);
    assert_eq!(project.log(), "");
    Ok(())
}
