//! How long a page stays white before its first content, in a real browser at the speed of a phone.
mod copied;
mod scratch;
mod screen_app;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, serve, serve_asked, tool};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

type Fine = Result<(), Box<dyn std::error::Error>>;

const QUICK: &str = "<!doctype html><html><head><title>Beds</title></head><body><main><h1>Beds</h1><p>Three beds are open.</p></main></body></html>";
/// The script in the head holds the first drawing until it came.
const HELD: &str = "<!doctype html><html><head><title>Beds</title><script src=/late.js></script></head><body><main><h1>Beds</h1><p>Three beds are open.</p></main></body></html>";

/// The script holds the first drawing past the wait of 5 s.
const BLANK: &str = "<!doctype html><html><head><title>Beds</title><script src=/later.js></script></head><body><main><h1>Beds</h1><p>Three beds are open.</p></main></body></html>";

fn app(body: &'static str) -> Result<String, std::io::Error> {
    serve(move |path| match path {
        "/" if body.is_empty() => Reply::none(),
        "/" => Reply::ok(body),
        "/later.js" => {
            std::thread::sleep(Duration::from_millis(6000));
            Reply::ok("document.title = 'Beds';")
        }
        "/late.js" => {
            std::thread::sleep(Duration::from_millis(1600));
            Reply::ok("document.title = 'Beds';")
        }
        _ => Reply::none(),
    })
}

fn white(
    base: &'static str,
    head: &'static str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    white_at(base, head, "390")
}

fn white_at(
    base: &'static str,
    head: &'static str,
    width: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let (base, head) = (app(base)?, app(head)?);
    let program = screen_app::browser()?;
    if program.is_empty() {
        return Err("no browser is known; give one in HARD_ENG_TEST_BROWSER".into());
    }
    let mut words = vec![
        "--base", &base, "--head", &head, "--route", "/", "--width", width,
    ];
    words.extend(program.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    Ok(outcome.white)
}

#[test]
fn a_page_that_now_stays_white_over_a_second_is_new() -> Fine {
    let lines = white(QUICK, HELD)?;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("/ at 390 px: the page stays white for 1.")
            && lines[0].contains("the base takes 0."),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn a_page_as_slow_at_the_base_or_quick_in_both_is_not_new() -> Fine {
    assert_eq!(white(HELD, HELD)?, Vec::<String>::new());
    assert_eq!(white(QUICK, QUICK)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_new_page_that_stays_white_is_new_and_no_phone_width_measures_none() -> Fine {
    let lines = white("", HELD)?;
    assert!(
        lines.len() == 1 && lines[0].contains("the base has no such page"),
        "{lines:?}"
    );
    assert_eq!(white_at(QUICK, HELD, "1280")?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_run_with_no_phone_width_says_that_white_pages_are_not_judged() -> Fine {
    let (base, head) = (app(QUICK)?, app(HELD)?);
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    command
        .args(["screen", "--base", &base, "--head", &head])
        .args(["--route", "/", "--width", "375"])
        .args(screen_app::browser()?)
        .env("XDG_DATA_HOME", data("paint-no-phone")?);
    let out = lines(&mut command)?;
    let line = "screen: not judged: how long a page stays white, because no width is 390 px; add --width 390";
    assert!(out.contains(line), "{out}");
    Ok(())
}

#[test]
fn a_page_that_got_faster_than_a_blank_base_is_not_new() -> Fine {
    assert_eq!(white(BLANK, HELD)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_new_page_that_stays_white_past_the_wait_is_new() -> Fine {
    let lines = white("", BLANK)?;
    assert!(
        lines.len() == 1
            && lines[0].contains("more than 5 s")
            && lines[0].contains("the base has no such page"),
        "{lines:?}"
    );
    Ok(())
}

/// The white pass loads a page with no cache, so such a request is one of its own.
fn is_paint(heads: &str) -> bool {
    heads
        .to_ascii_lowercase()
        .contains("cache-control: no-cache")
}

/// A data folder with the screen tool and no pinned browser.
fn data(name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let data = scratch::scratch(name)?;
    let tool = "tools/agent-browser";
    let from = screen_app::data_home()?.join(tool);
    copied::copy_tree(&from, &data.join("hard-eng").join(tool))?;
    Ok(data)
}

/// The program's run of `/` at the width of a phone.
fn program(base: &str, head: &str, data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    command
        .args(["screen", "--base", base, "--head", head])
        .args(["--route", "/", "--width", "390"])
        .env("XDG_DATA_HOME", data);
    command
}

fn lines(command: &mut Command) -> Result<String, Box<dyn std::error::Error>> {
    let out = command.output()?;
    Ok(String::from_utf8([out.stdout, out.stderr].concat())?)
}

/// The lines of the program with the browser of the tests named.
fn told(name: &str, base: &str, head: &str) -> Result<String, Box<dyn std::error::Error>> {
    lines(program(base, head, &data(name)?).args(screen_app::browser()?))
}

#[test]
fn a_base_that_answers_an_empty_error_did_not_load_and_is_not_white() -> Fine {
    let base = serve_asked(|path, heads| match path {
        "/" if is_paint(heads) => Reply {
            status: "503 Service Unavailable",
            headers: String::new(),
            body: String::new(),
        },
        "/" => Reply::ok(QUICK),
        _ => Reply::none(),
    })?;
    let out = told("paint-empty", &base, &app(HELD)?)?;
    assert!(
        out.contains("the page stays white for 1.") && out.contains("or did not load"),
        "{out}"
    );
    Ok(())
}

#[test]
fn one_failed_load_of_the_base_keeps_the_loads_that_came() -> Fine {
    let failed = AtomicBool::new(false);
    let base = serve_asked(move |path, heads| match path {
        "/" if is_paint(heads) && !failed.swap(true, Ordering::SeqCst) => Reply {
            status: "503 Service Unavailable",
            headers: String::new(),
            body: "<p>busy</p>".into(),
        },
        "/" => Reply::ok(HELD),
        "/late.js" => {
            std::thread::sleep(Duration::from_millis(1600));
            Reply::ok("document.title = 'Beds';")
        }
        _ => Reply::none(),
    })?;
    let out = told("paint-once", &base, &app(HELD)?)?;
    assert!(out.contains("no new fault"), "{out}");
    Ok(())
}

/// A head that answers the first `failing` loads of the white pass with an error.
fn busy(failing: usize) -> Result<String, std::io::Error> {
    let asked = AtomicUsize::new(0);
    serve_asked(move |path, heads| match path {
        "/" if is_paint(heads) && asked.fetch_add(1, Ordering::SeqCst) < failing => Reply {
            status: "503 Service Unavailable",
            headers: String::new(),
            body: "<p>busy</p>".into(),
        },
        "/" => Reply::ok(HELD),
        "/late.js" => {
            std::thread::sleep(Duration::from_millis(1600));
            Reply::ok("document.title = 'Beds';")
        }
        _ => Reply::none(),
    })
}

#[test]
fn a_head_whose_first_load_fails_is_loaded_again() -> Fine {
    let out = told("paint-head-once", &app(QUICK)?, &busy(1)?)?;
    assert!(out.contains("the page stays white for 1."), "{out}");
    Ok(())
}

#[test]
fn a_head_with_no_load_that_came_is_told_as_not_judged() -> Fine {
    let out = told("paint-head-never", &app(QUICK)?, &busy(usize::MAX)?)?;
    assert!(
        out.contains("screen: not judged: how long / stays white, because it did not load"),
        "{out}"
    );
    Ok(())
}

#[test]
fn with_no_named_or_pinned_browser_the_chrome_of_the_machine_judges_white_pages() -> Fine {
    let data = data("paint-machine")?;
    let browser = screen_app::browser()?.pop();
    let browser = browser.ok_or("no browser is known; give one in HARD_ENG_TEST_BROWSER")?;
    let folder = data.join("machine");
    std::fs::create_dir(&folder)?;
    // A shell writes the file, so that no other thread of this test holds it open when it starts.
    let made = Command::new("sh")
        .args(["-c", "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(folder.join("google-chrome"))
        .arg(format!("#!/bin/sh\nexec '{browser}' \"$@\"\n"))
        .status()?;
    assert!(made.success(), "{made}");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths([folder].into_iter().chain(std::env::split_paths(&path)))?;
    let out = lines(program(&app(QUICK)?, &app(HELD)?, &data).env("PATH", path))?;
    assert!(out.contains("the page stays white for 1."), "{out}");
    Ok(())
}

/// The load of `/hang` takes longer than the browser waits for one order.
#[test]
fn a_page_that_answers_too_late_ends_only_its_own_load() -> Fine {
    let reply = |late: bool| {
        serve_asked(move |path, heads| match path {
            "/hang" => {
                if late && is_paint(heads) {
                    std::thread::sleep(Duration::from_secs(25));
                }
                Reply::ok(QUICK)
            }
            "/slow" => Reply::ok(if late { HELD } else { QUICK }),
            "/late.js" => {
                std::thread::sleep(Duration::from_millis(1600));
                Reply::ok("document.title = 'Beds';")
            }
            _ => Reply::none(),
        })
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    command
        .args(["screen", "--base", &reply(false)?, "--head", &reply(true)?])
        .args(["--route", "/hang", "--route", "/slow", "--width", "390"])
        .env("XDG_DATA_HOME", data("paint-hang")?)
        .args(screen_app::browser()?);
    let out = lines(&mut command)?;
    assert!(
        out.contains("/hang at 390 px: the page stays white for more than 5 s")
            && out.contains("/slow at 390 px: the page stays white for 1.")
            && !out.contains("not judged: how long"),
        "{out}"
    );
    Ok(())
}

/// Both routes are one document, which the browser does not load again for another hash.
#[test]
fn each_route_of_a_hash_router_gets_its_own_first_paint() -> Fine {
    let reply = |head: bool| {
        serve(move |path| {
            match path {
            "/" if head => Reply::ok(&QUICK.replace(
                "<title>",
                "<script>if (location.hash === '#/b') document.write('<script src=/late.js><\\/script>')</script><title>",
            )),
            "/" => Reply::ok(QUICK),
            "/late.js" => {
                std::thread::sleep(Duration::from_millis(1600));
                Reply::ok("document.title = 'Beds';")
            }
            _ => Reply::none(),
        }
        })
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_hard-eng"));
    command
        .args(["screen", "--base", &reply(false)?, "--head", &reply(true)?])
        .args(["--route", "/#/a", "--route", "/#/b", "--width", "390"])
        .env("XDG_DATA_HOME", data("paint-hash")?)
        .args(screen_app::browser()?);
    let out = lines(&mut command)?;
    assert!(
        out.contains("/#/b at 390 px: the page stays white for 1."),
        "{out}"
    );
    Ok(())
}
