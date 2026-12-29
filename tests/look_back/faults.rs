//! A fault of Hard Eng goes out only with a made-up project that shows it.

use super::super::Tested;
use super::super::support::write;
use super::super::ws::command::link_tools;
use super::super::ws::git;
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
            code == Some(0) && said.contains("No report for Hard Eng was made"),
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
    // The download of this one breaks, so nobody knows what it would say.
    let lost = LOCK
        .replace("0.0.1", "99.0.0")
        .replace("a b", &format!("{0} {0}", "a".repeat(64)));
    asks_newest(&world, Some(&lost))?;
    let (code, said) = fault(&world, SHOWN)?;
    assert!(
        code == Some(2) && said.contains("99.0.0 does not start"),
        "{said}"
    );
    let lacks = "bun 1.5.0 is not installed. Run x tools install.";
    let cases = [
        (
            "echo 'hard-eng version-only: yes'".to_owned(),
            "repaired in 99.0.0",
        ),
        (
            format!("case $1 in version-only) echo '{lacks}'; exit 1;; esac"),
            "did not run to its end",
        ),
        (
            "case $1 in tools) exit 1;; esac".to_owned(),
            "cannot be installed here",
        ),
    ];
    for (script, expected) in cases {
        let text = format!("#!/bin/sh\n{script}\n");
        let sum = hard_eng::tools::sha256_hex(text.as_bytes());
        let program = format!("hard-eng/programs/{sum}/hard-eng");
        write(&world.data, &program, &text)?;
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
        assert!(code == Some(2) && said.contains(expected), "{said}");
    }
    assert_eq!(calls(&world), "", "it asked GitHub");
    Ok(())
}

#[test]
fn a_run_that_judged_nothing_shows_no_fault() -> Tested {
    let world = reporting("fault-judged-nothing", None)?;
    asks_newest(&world, Some(LOCK))?;
    let sign = "wrong: hard-eng version-only: no.";
    let command = "run: version-only --base {base}";
    let cases = [
        (
            vec![("--base {base}", "--no"), (sign, "wrong: usage")],
            "did not run",
        ),
        (
            vec![
                (command, "run: check --base {base}"),
                (sign, "wrong: js-lint"),
            ],
            "did not run",
        ),
        (vec![(sign, "wrong: exit 1")], "says nothing of the fault"),
        (vec![(sign, "missing: total")], "names no job"),
        (
            vec![(sign, "missing: own-rules: total")],
            "one of these commands",
        ),
        (
            vec![("run: ", "run: check --base {base}\nrun: ")],
            "two times",
        ),
        (vec![("{base}", "nowhere")], "--base {base}"),
        (
            vec![(
                command,
                "run base: version-only --no\nrun: version-only --base {base}",
            )],
            "did not run",
        ),
        (
            vec![(
                "=== after src/total.ts\nexport const total = 2;",
                "=== removed src/apple.ts",
            )],
            "is not there",
        ),
        (
            vec![("before src/total.ts", "before .GIT/config")],
            "no file of an example",
        ),
        (vec![("total = 2;", "total = 2;\n~~~~")], "begins with ~~~~"),
    ];
    for (changes, expected) in cases {
        let example = changes.iter().fold(SHOWN.to_owned(), |text, (from, to)| {
            text.replacen(from, to, 1)
        });
        let (code, said) = fault(&world, &example)?;
        assert!(
            code == Some(2) && said.contains(expected),
            "{example}\n{said}"
        );
    }
    Ok(())
}

#[test]
fn a_job_counts_as_run_only_when_its_own_record_says_so() -> Tested {
    let world = reporting("fault-job-ran", None)?;
    link_tools(&world.data.join("hard-eng/tools"))?;
    asks_newest(&world, Some(LOCK))?;
    let example = |command: &str, change: &str| {
        format!(
            "run: {command}\nmissing: own-rules: apple bread\nshould: a small shop hears of its apple bread\n=== before package.json\n{{\"name\": \"shop\"}}\n=== before src/total.js\nexport const total = 1;\n=== after {change}\nexport const total = 2;\n"
        )
    };
    let (code, said) = fault(&world, &example("check --base {base}", "notes.txt"))?;
    assert!(
        code == Some(2) && said.contains("own-rules did not run"),
        "{said}"
    );
    for command in ["check --base {base}", "whole"] {
        let (code, said) = fault(&world, &example(command, "src/total.js"))?;
        assert!(
            code == Some(0) && said.contains("shows the fault"),
            "{command}: {said}"
        );
    }
    Ok(())
}

#[test]
fn the_text_of_the_issue_is_the_example_that_was_tried() -> Tested {
    let world = reporting("fault-same-text", None)?;
    asks_newest(&world, Some(LOCK))?;
    let (code, said) = fault(&world, &format!("{SHOWN}\n\n\n"))?;
    assert_eq!(code, Some(0), "{said}");
    let file = said.trim().rsplit(' ').next().ok_or("no file")?;
    let body = fs::read_to_string(file)?;
    fs::remove_file(file)?;
    assert!(body.contains(&format!("{SHOWN}\n\n\n~~~~")), "{body}");
    let (code, said) = fault(&world, &body)?;
    assert_eq!(code, Some(0), "{said}");
    let again = said.trim().rsplit(' ').next().ok_or("no file")?;
    assert_eq!(fs::read_to_string(again)?, body);
    fs::remove_file(again)?;
    Ok(())
}

#[test]
fn plain_code_of_any_language_passes_and_the_host_is_no_name() -> Tested {
    let world = reporting("fault-plain-code", None)?;
    git(
        &world.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/brimstok/orchard.git",
        ],
    )?;
    asks_newest(&world, Some(LOCK))?;
    let plain = [
        "def add(apples: int) -> int:",
        "suspend fun greet() = companion.name",
        "ch := make(chan int, 100000)",
        "grid: 1200 800 1024",
        "http://0.0.0.0:3000 https://github.com/x",
        "scale(0.5, 0.25, 0.125)",
        "import numpy as np",
        "logging.getLogger(__name__).info(\"subtotal\")",
        "const [quantity, setQuantity] = useState<Record<string, number>>({});",
        "transition: transform 200ms ease; grid-template-columns: repeat(3, minmax(0, 1fr));",
        "create table customers (id uuid primary key references orders (id) on delete cascade);",
        "Widget build(BuildContext context) => Padding(padding: EdgeInsets.all(8));",
    ];
    for text in plain {
        let (code, said) = fault(
            &world,
            &SHOWN.replace("total = 2;", &format!("total = 2; // {text}")),
        )?;
        assert_eq!(code, Some(0), "{text}: {said}");
        fs::remove_file(said.trim().rsplit(' ').next().ok_or("no file")?)?;
    }
    for text in [
        "06 12 34 56 78",
        "+43 1 234 56 78",
        "db.orange.io",
        "81.2.69.142/24",
        "brimstok",
        "1-415-555-2671",
        "43 664 123 4567",
        "4111 1111 1111 1111",
        "123-45-6789",
        "DE89 3704 0044 0532 0130 00",
        "key a1B2c3D4e5F6",
        "api.shop.ch",
    ] {
        let (code, said) = fault(
            &world,
            &SHOWN.replace("total = 2;", &format!("total = 2; // {text}")),
        )?;
        assert!(
            code == Some(2) && said.contains("nothing was tried"),
            "{text}: {said}"
        );
    }
    Ok(())
}
