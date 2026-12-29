//! A fault of Hard Eng goes out only with a made-up project that shows it.

use super::super::Tested;
use super::super::support::write;
use super::World;
use super::reports::{MADE, calls, learn, reporting};
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// The answer is right, so the "fault" stays for as long as the test.
const SHOWN: &str = "run: version-only --base {base}
wrong: hard-eng version-only: no.
should: a change of a price is a move of versions alone
=== before src/total.ts
export const total = 1;
=== after src/total.ts
export const total = 2;
";
const LOCK: &str = "hard-eng-lock 1\nlinux-x64 a b https://github.com/sgaabdu4/hard-eng/releases/download/hard-eng-0.0.1/hard-eng-0.0.1-linux-x64.gz\n";

/// GitHub's answer on the newest version comes from a stand-in for `curl`.
fn asks_newest(world: &World, lock: Option<&str>) -> Tested {
    let answer = match lock {
        Some(lock) => {
            write(&world.top, "lock", lock)?;
            "#!/bin/sh\ncat \"$GH_PLACE/lock\"\n"
        }
        None => "#!/bin/sh\nexit 22\n",
    };
    write(&world.top, "bin/curl", answer)?;
    fs::set_permissions(
        world.top.join("bin/curl"),
        fs::Permissions::from_mode(0o755),
    )?;
    Ok(())
}

fn fault(world: &World, text: &str) -> Result<(Option<i32>, String), Box<dyn Error>> {
    write(&world.top, "fault.txt", text)?;
    learn(world, &["--fault", "../fault.txt"])
}

#[test]
fn a_fault_that_the_example_shows_becomes_one_issue_that_holds_the_example() -> Tested {
    let world = reporting("fault-shown", Some(true))?;
    asks_newest(&world, Some(LOCK))?;
    let (code, said) = fault(&world, SHOWN)?;
    assert!(code == Some(0) && said.contains(MADE), "{said}");
    let sent = calls(&world);
    assert!(sent.contains(SHOWN.trim()), "{sent}");
    assert!(sent.contains("title=a change of a price"), "{sent}");
    assert!(sent.contains("\nchecked: "), "{sent}");
    let (code, said) = fault(&world, SHOWN)?;
    assert!(
        code == Some(0) && said.contains("an issue already"),
        "{said}"
    );
    assert_eq!(calls(&world), sent, "it asked GitHub again");
    Ok(())
}

#[test]
fn an_example_that_shows_nothing_or_does_not_run_is_not_sent() -> Tested {
    let world = reporting("fault-not-shown", Some(true))?;
    asks_newest(&world, Some(LOCK))?;
    let cases = [
        (
            "wrong: hard-eng version-only: no.",
            "wrong: a word that nothing prints",
            "does not show the fault",
        ),
        (
            "version-only --base {base}",
            "version-only --bases {base}",
            "did not run to its end",
        ),
        ("version-only", "merge", "starts none of these"),
        ("run: ", "ran: ", "write this form"),
    ];
    for (from, to, expected) in cases {
        let (code, said) = fault(&world, &SHOWN.replacen(from, to, 1))?;
        assert!(code == Some(2) && said.contains(expected), "{to}: {said}");
    }
    asks_newest(&world, None)?;
    let (code, said) = fault(&world, SHOWN)?;
    assert!(
        code == Some(2) && said.contains("which version is the newest"),
        "{said}"
    );
    assert_eq!(calls(&world), "", "it asked GitHub");
    Ok(())
}

#[test]
fn a_word_that_can_come_from_the_project_stops_the_example_before_it_runs() -> Tested {
    let world = reporting("fault-private", Some(true))?;
    asks_newest(&world, Some(LOCK))?;
    let private = [
        ("Clinic", "clinic"),
        ("price of Mrs Brimstok", "brimstok"),
        ("0664 123 4567", "0664 123 4567"),
        ("https://api.clinicportal.invalid/x", "clinicportal"),
        ("a1b2c3d4e5f6a7b8c9d0e1f2", "a1b2c3d4e5f6a7b8c9d0e1f2"),
        ("/Users/orange/shop", "/Users/orange/shop"),
        ("lemon@orange.io", "lemon@orange.io"),
    ];
    for (text, told) in private {
        let example = SHOWN.replace("total = 2", &format!("total = \"{text}\""));
        let (code, said) = fault(&world, &example)?;
        assert!(code == Some(2) && said.contains(told), "{text}: {said}");
        assert!(said.contains("nothing was tried"), "{text}: {said}");
    }
    let plain = SHOWN.replace(
        "total = 2",
        "total = [\"https://shop.example.com/apples?page=2\", \"lemon@example.com\", 1.26, 54321]",
    );
    let (code, said) = fault(&world, &plain)?;
    assert!(code == Some(0) && said.contains(MADE), "{said}");
    Ok(())
}

#[test]
fn without_the_setting_the_text_is_ready_and_nothing_is_sent() -> Tested {
    for (name, landed) in [("fault-off", None), ("fault-off-landed", Some(false))] {
        let world = reporting(name, landed)?;
        asks_newest(&world, Some(LOCK))?;
        let (code, said) = fault(&world, SHOWN)?;
        assert!(
            code == Some(0) && said.contains("Nothing was sent"),
            "{said}"
        );
        let file = said.trim().rsplit(' ').next().ok_or("no file")?;
        let body = fs::read_to_string(file)?;
        fs::remove_file(file)?;
        assert!(
            body.contains(SHOWN.trim()) && body.contains("\nchecked: "),
            "{body}"
        );
        assert_eq!(calls(&world), "", "it asked GitHub");
    }
    Ok(())
}

#[test]
fn a_fault_that_the_newest_version_repaired_is_not_sent() -> Tested {
    let world = reporting("fault-repaired", Some(true))?;
    let newest = "hard-eng version-only: yes";
    write(
        &world.top,
        "newest",
        &format!("#!/bin/sh\necho '{newest}'\n"),
    )?;
    let bytes = fs::read(world.top.join("newest"))?;
    let sum = hard_eng::tools::sha256_hex(&bytes);
    let program = format!("hard-eng/programs/{sum}/hard-eng");
    write(&world.data, &program, str::from_utf8(&bytes)?)?;
    fs::set_permissions(world.data.join(&program), fs::Permissions::from_mode(0o755))?;
    let line = |platform: &str| {
        format!(
            "{platform} {sum} {sum} https://github.com/sgaabdu4/hard-eng/releases/download/hard-eng-99.0.0/hard-eng-99.0.0-{platform}.gz\n"
        )
    };
    let lock = format!(
        "hard-eng-lock 1\n{}{}",
        line("linux-x64"),
        line("darwin-arm64")
    );
    asks_newest(&world, Some(&lock))?;
    let (code, said) = fault(&world, SHOWN)?;
    assert!(
        code == Some(2) && said.contains("repaired in 99.0.0"),
        "{said}"
    );
    assert_eq!(calls(&world), "", "it asked GitHub");
    Ok(())
}
