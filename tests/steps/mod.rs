use super::{Ran, TWO_TESTS, Tested, World, commit_all, git_in, ruled};
use serde_json::json;
use std::error::Error;
use std::fs;
use std::path::Path;

/// The gate and the file of its steps. While part 1 runs the scripts of the last public version, that version may have no
/// such file, and its gate asks for none.
pub(super) fn copy_gate(root: &Path) -> Tested {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(own.join("gate.sh"), root.join("gate.sh"))?;
    let steps = own.join("gate-steps.sh");
    if steps.exists() {
        fs::copy(steps, root.join("gate-steps.sh"))?;
    }
    Ok(())
}

/// A program of tests that fails as asked: SHAKY only with the others, BROKEN always, PANICS with a reason of more than one
/// line. It writes the failed ones to the log file, as libtest does.
const FAILING: &str = r#"#!/bin/sh
said="$*"; words=${said% --logfile *}
log=
[ "$words" = "$said" ] || log=${said##* --logfile }
echo "all $words" >> "$CALLS"
case "$words" in
    *--list*) cat "$TESTS" ;;
    "--exact ${SHAKY:-}" | "--exact --test-threads=9 ${SHAKY:-}") ;;
    *) red=0
        for name in ${SHAKY:-} ${BROKEN:-}; do
            case " $words " in *" $name "*) red=101; [ -z "$log" ] || echo "failed $name" >> "$log" ;; esac
        done
        # A test that was to panic has its reason before its name, and some reasons take more than one line.
        for name in ${PANICS:-}; do
            case " $words " in *" $name "*)
                red=101
                [ -z "$log" ] || printf 'failed: panic did not contain expected string\n      panic message: "one::b"\n expected substring: "x" %s\n' "$name" >> "$log" ;;
            esac
        done
        [ -z "$log" ] || echo "ok one::works" >> "$log"
        exit "$red" ;;
esac
"#;

#[test]
fn a_test_that_fails_with_the_others_and_passes_alone_is_named_unsteady_and_its_part_stays_red()
-> Tested {
    // The name as a build on GitHub printed it.
    let shaky = "screen_apps::an_app_that_ends_and_a_signal_stop_the_run_and_leave_nothing";
    let named = [shaky, "one::works", "one::a", "one::b", "one::c"];
    let world = World::new("gate-unsteady", &named)?;
    fs::write(world.dir.join("all"), FAILING)?;
    let alone = |ran: &Ran| -> Vec<String> {
        let all = ran
            .calls
            .iter()
            .filter(|call| call.starts_with("all --exact "));
        all.skip(1).cloned().collect()
    };
    let ran = world.part("1/1", &[("SHAKY", shaky)])?;
    assert_eq!(ran.code, Some(101), "{}", ran.err);
    let said = format!(
        "gate: unsteady: {shaky} failed with the others and passed alone. Repair the test; this part stays red."
    );
    assert!(ran.err.contains(&said), "{}", ran.err);
    assert_eq!(alone(&ran), [format!("all --exact {shaky}")]);
    // One that fails alone too is broken, not unsteady.
    let ran = world.part("1/1", &[("BROKEN", "one::a")])?;
    assert_eq!(ran.code, Some(101), "{}", ran.err);
    assert!(!ran.err.contains("unsteady"), "{}", ran.err);
    assert_eq!(alone(&ran), ["all --exact one::a"]);
    // Four failed tests are a real break: nothing runs again.
    let four = [("SHAKY", shaky), ("BROKEN", "one::a one::b one::c")];
    let ran = world.part("1/1", &four)?;
    assert_eq!(ran.code, Some(101), "{}", ran.err);
    assert!(!ran.err.contains("unsteady"), "{}", ran.err);
    assert_eq!(alone(&ran), Vec::<String>::new());
    // A reason of more than one line ends with the name, and what stands in the reason names no test.
    let ran = world.part("1/1", &[("PANICS", "one::a")])?;
    assert_eq!(ran.code, Some(101), "{}", ran.err);
    assert_eq!(alone(&ran), ["all --exact one::a"], "{}", ran.err);
    // A green run starts nothing more.
    let ran = world.part("1/1", &[])?;
    assert_eq!(alone(&ran), Vec::<String>::new(), "{}", ran.err);
    Ok(())
}

#[test]
fn the_lint_part_refuses_a_plan_that_names_another_version_or_a_size_its_test_does_not_hold()
-> Tested {
    let world = World::new("gate-plans", &["one::works"])?;
    let root = ruled(&world)?;
    let plan = |name: &str, outcome: &str, text: &str| -> Tested {
        let folder = root.join("features").join(name);
        fs::create_dir_all(&folder)?;
        let proof = json!({"kind": "test", "file": "tests/one.rs", "test": "adds"});
        let plan = json!({"outcome": outcome, "scope": "Sums.", "criteria": [
            {"id": "sums", "text": text, "proof": proof}
        ]});
        Ok(fs::write(folder.join("criteria.json"), plan.to_string())?)
    };
    // A plan of the last version, not changed since, may name it and older ones.
    plan("old", "Version 0.0.9 adds.", "It adds.")?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.1.0\"\n")?;
    commit_all(&root, "0.1.0")?;
    git_in(&root, &["tag", "hard-eng-0.1.0"])?;
    fs::write(root.join("Cargo.toml"), "[package]\nversion = \"0.2.0\"\n")?;
    fs::create_dir_all(root.join("release"))?;
    let notes = "## New in 0.2.0\n\n- **Sums:** they add up.\n";
    fs::write(root.join("release/notes.md"), notes)?;
    fs::write(root.join("release/proof.tsv"), "Sums\tone::adds\n")?;
    let adds = |body: &str| format!("{TWO_TESTS}\n#[test]\nfn adds() {{\n    {body}\n}}\n");
    fs::write(root.join("tests/one.rs"), adds("run();"))?;
    commit_all(&root, "0.2.0\n\nNotes: Sums")?;
    let lint = |outcome: &str, text: &str| -> Result<Ran, Box<dyn Error>> {
        plan("x", outcome, text)?;
        commit_all(&root, "a plan")?;
        world.gate_in(&root, &["lint"], &[])
    };
    for (outcome, text, why) in [
        (
            "Version 0.1.9 adds sums.",
            "It adds.",
            "features/x/criteria.json: outcome names Version 0.1.9, but this is 0.2.0",
        ),
        (
            "Sums, as the notes of 0.1.9 say.",
            "It adds.",
            "outcome names notes of 0.1.9, but this is 0.2.0",
        ),
        (
            "Hard Eng 0.3.0 adds sums.",
            "It adds.",
            "outcome names Hard Eng 0.3.0, but this is 0.2.0",
        ),
        (
            "It adds. Version 0.1.9 adds sums.",
            "It adds.",
            "outcome names Version 0.1.9, but this is 0.2.0",
        ),
        (
            "Hard Eng version 0.1.9 adds sums.",
            "It adds.",
            "outcome names Hard Eng version 0.1.9, but this is 0.2.0",
        ),
        (
            "Hard Eng v0.1.9 adds sums.",
            "It adds.",
            "outcome names Hard Eng v0.1.9, but this is 0.2.0",
        ),
        (
            "Hard Eng v 0.1.9 adds sums.",
            "It adds.",
            "outcome names Hard Eng v 0.1.9, but this is 0.2.0",
        ),
        (
            "Sums.",
            "The question has 291 characters.",
            "features/x/criteria.json: sums says 291 characters, and its test tests/one.rs::adds holds no 291",
        ),
    ] {
        let ran = lint(outcome, text)?;
        assert_eq!(ran.code, Some(1), "{why}: {}", ran.err);
        assert!(ran.err.contains(why), "{why}: {}", ran.err);
        assert!(
            ran.err
                .contains("a plan names what this version does not hold"),
            "{}",
            ran.err
        );
        assert!(!ran.err.contains("0.0.9"), "{}", ran.err);
    }
    for (outcome, text) in [
        ("Version 0.2.0 adds sums.", "It adds."),
        (
            "Dart Decimate 0.0.86 in place of 0.0.84.",
            "It reads what 0.1.0 read, two bytes a letter, in 9 characters.",
        ),
        (
            "Dart Decimate version 0.0.87 in place of version 0.0.86.",
            "It adds.",
        ),
        ("Moves Dart Decimate to Version 0.0.87.", "It adds."),
        (
            "Hard Eng version 0.2.0 pins Dart Decimate v0.0.87.",
            "It adds.",
        ),
    ] {
        let ran = lint(outcome, text)?;
        assert_eq!(ran.code, Some(0), "{text}: {}", ran.err);
    }
    fs::write(root.join("tests/one.rs"), adds("assert_eq!(n, 291);"))?;
    let ran = lint("Sums.", "The question has 291 characters.")?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    fs::write(root.join("tests/one.rs"), adds("assert!(n < 8_350);"))?;
    let ran = lint("Sums.", "All of it stays under 8,350 bytes.")?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    // Lines at the start of a raw string close nothing, and a test in a module ends where its brace does.
    let raw = "let page = r#\"\n<html>\n}\n#[x]\nfn y() {}\n\"#;\n    assert!(page.len() < 2_048);";
    fs::write(root.join("tests/one.rs"), adds(raw))?;
    let ran = lint("Sums.", "A page stays under 2048 bytes.")?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    // Nor does a brace at the start of a line of a plain string, also one with an escaped quote.
    let plain = "let s = \"a \\\"\n}\nb\";\n    assert_eq!(s.len(), 55);";
    fs::write(root.join("tests/one.rs"), adds(plain))?;
    let ran = lint("Sums.", "It has 55 characters.")?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    // A quote in a character or a comment starts no string, so the body still ends at its brace.
    let quotes = "let q = ('\"', '\\'', '\\\\', \"//\"); // one \" here\n    /* and \" */\n    run::<'static>();";
    let next = "#[test]\nfn next() {\n    assert_eq!(n, 77);\n}\n";
    fs::write(root.join("tests/one.rs"), adds(quotes) + next)?;
    let ran = lint("Sums.", "It has 77 characters.")?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("holds no 77"), "{}", ran.err);
    let module = |own: &str| {
        format!(
            "{TWO_TESTS}\nmod deep {{\n    #[test]\n    fn adds() {{\n        if true {{\n            run();\n        }}\n        {own}\n    }}\n\n    #[test]\n    fn next() {{\n        assert_eq!(n, 77);\n    }}\n}}\n"
        )
    };
    fs::write(root.join("tests/one.rs"), module("assert_eq!(n, 55);"))?;
    let ran = lint("Sums.", "It has 55 characters.")?;
    assert_eq!(ran.code, Some(0), "{}", ran.err);
    let ran = lint("Sums.", "It has 77 characters.")?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    assert!(ran.err.contains("holds no 77"), "{}", ran.err);
    // A size whose proof names no test is told as that.
    let bare = json!({"criteria": [
        {"id": "sums", "text": "It has 55 characters.", "proof": {"kind": "test", "file": "tests/one.rs"}}
    ]});
    fs::write(root.join("features/x/criteria.json"), bare.to_string())?;
    commit_all(&root, "a proof with no test")?;
    let ran = world.gate_in(&root, &["lint"], &[])?;
    assert_eq!(ran.code, Some(1), "{}", ran.err);
    let why = "sums says 55 characters, and its proof names no file or no test";
    assert!(ran.err.contains(why), "{}", ran.err);
    Ok(())
}
