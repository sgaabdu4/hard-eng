//! How long a page stays white before its first content, in a real browser at the speed of a phone.
mod screen_app;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, serve, tool};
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
