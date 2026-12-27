//! What ends a start of Bun that does not end by itself.
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, project, said, text};
use super::moves::one;
use super::registry::shop;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Seconds for a question and for an install, bytes of an answer, KiB of memory.
const LIMITS: &str = "HARD_ENG_TEST_BUN_LIMITS";
const LONG: Duration = Duration::from_secs(60);

fn has_ended(ground: &Ground) -> Result<bool, Box<dyn Error>> {
    let pid = fs::read_to_string(ground.tools.join("below"))?;
    let place = Path::new("/proc").join(pid.trim()).join("stat");
    let state = fs::read_to_string(place).unwrap_or_default();
    Ok(state.is_empty() || state.contains(") Z "))
}

/// Starts a program below it and waits for that one.
const HANGS: &str = "sleep 300 & echo $! > \"$here/below\"; wait";

#[test]
fn a_name_whose_answer_never_comes_or_is_too_long_stops_no_other() -> Fine {
    let ground = project(
        "limits",
        &[("good", "1.0.0"), ("hangs", "1.0.0"), ("long", "1.0.0")],
    )?;
    ground.answers("good", "1.0.0", &[("1.0.0", MIDNIGHT - 90 * DAY)])?;
    ground.answer("hangs.runs", HANGS)?;
    ground.answer("long.runs", "yes")?;
    let start = Instant::now();
    let out = ground
        .command(&["refresh"], READ)?
        .env(LIMITS, "2,2,1048576,4194304")
        .output()?;
    assert!(start.elapsed() < LONG, "{:?}", start.elapsed());
    let all = said(&out);
    assert_eq!(out.status.code(), Some(0), "{all}");
    for part in [
        "not known: package hangs: Bun gave no answer in 2 seconds and was stopped",
        "not known: package long: Bun said more than 1 MiB and was stopped",
        "1 of 3 names are known",
    ] {
        assert!(all.contains(part), "no {part}: {all}");
    }
    assert!(has_ended(&ground)?, "a program below Bun goes on");
    let copy = ground.stored()?;
    assert!(matches!(copy.names.get("package good"), Some(Ok(_))));
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn a_reply_without_an_end_does_not_take_the_memory_of_the_machine() -> Fine {
    let shop = shop(
        "limits-memory",
        &[("package.json", &one(r#""a": "^1.0.0""#))],
    )?;
    shop.ground
        .holds(&[("a", "1.0.0"), (super::registry::ENDLESS, "1.0.0")])?;
    let start = Instant::now();
    let out = shop
        .command(&["refresh"])?
        .env(LIMITS, "50,50,67108864,716800")
        .output()?;
    assert!(start.elapsed() < LONG, "{:?}", start.elapsed());
    let all = said(&out);
    assert_eq!(out.status.code(), Some(0), "{all}");
    for part in [
        "not known: package endless: Bun took more than 700 MiB of memory and was stopped",
        "1 of 2 names are known",
    ] {
        assert!(all.contains(part), "no {part}: {all}");
    }
    Ok(())
}

#[test]
fn an_install_that_never_ends_is_stopped_and_each_byte_comes_back() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("limits-install", &[("package.json", &root)])?;
    shop.refreshed()?;
    shop.before_bun(&format!("[ \"$1\" = install ] && {{ {HANGS}; }}"))?;
    let out = shop
        .command(&["move"])?
        .env(LIMITS, "50,2,1048576,4194304")
        .output()?;
    let all = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let line = "  Bun gave no answer in 2 seconds and was stopped";
    assert!(all.lines().any(|own| own == line), "{all}");
    assert!(has_ended(&shop.ground)?, "a program below Bun goes on");
    assert!(shop.changed()?.is_empty());
    assert_eq!(shop.read("package.json")?, root);
    Ok(())
}

#[test]
fn an_interrupt_ends_the_whole_command_and_a_move_gives_its_bytes_back() -> Fine {
    let root = one(r#""a": "^1.0.0", "open": "^1.0.0""#);
    let shop = shop("limits-interrupt", &[("package.json", &root)])?;
    shop.refreshed()?;
    shop.before_bun(&format!(
        "if [ \"$2\" != registry ]; then echo >> \"$here/starts\"; {HANGS}; fi"
    ))?;
    for (words, signal) in [("move", "-INT"), ("refresh", "-TERM")] {
        let below = shop.ground.tools.join("below");
        let starts = shop.ground.tools.join("starts");
        for file in [&below, &starts] {
            if file.exists() {
                fs::remove_file(file)?;
            }
        }
        let child = shop
            .command(&[words])?
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let start = Instant::now();
        while !fs::read_to_string(&below).is_ok_and(|text| text.ends_with('\n')) {
            assert!(start.elapsed() < LONG, "Bun never started");
            std::thread::sleep(Duration::from_millis(20));
        }
        let pid = child.id().to_string();
        std::process::Command::new("kill")
            .args([signal, &pid])
            .status()?;
        let out = child.wait_with_output()?;
        assert!(start.elapsed() < LONG, "{words}");
        assert!(!out.status.success(), "{words}: {}", said(&out));
        assert!(has_ended(&shop.ground)?, "{words}: a program goes on");
        if words == "move" {
            let count = fs::read_to_string(&starts)?.lines().count();
            assert_eq!(count, 1, "no other start follows");
            assert!(said(&out).contains("interrupted"), "{}", said(&out));
        }
        assert!(shop.changed()?.is_empty(), "{words}");
    }
    Ok(())
}
