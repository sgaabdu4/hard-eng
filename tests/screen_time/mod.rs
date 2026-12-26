//! What the browser tests of the page in time share: a page, an app of pages, and the comparison with a plain base.
use super::browser_file::browser_file;
use super::screen_app::{Reply, browser, serve, tool};
use hard_eng::git::path_text;
use hard_eng::screen_run::{Outcome, Plan, run};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

pub type Fine = Result<(), Box<dyn std::error::Error>>;

pub const ROWS: &str = r#"["North bed has tomatoes", "South bed has beans", "East bed has kale"]"#;

pub fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} h1, h2, p {{ margin: 0 0 8px }} button {{ font: inherit; min-width: 44px; min-height: 44px }} input {{ font: inherit }}
header, main {{ display: block; padding: 16px }} .bone {{ height: 20px; margin: 0 0 12px; background: #ddd }}
</style></head><body>{body}</body></html>"
    )
}

/// An app with one document for each route, and the list of rows for each address that ends in `.json`, `.wasm` or `.ttf`.
/// An address that starts with `/slow` answers late.
pub fn app(pages: Vec<(&'static str, String)>) -> Result<String, std::io::Error> {
    serve(move |path| {
        if path.starts_with("/slow") {
            std::thread::sleep(Duration::from_millis(1800));
        }
        if [".json", ".wasm", ".ttf"]
            .iter()
            .any(|end| path.ends_with(end))
        {
            return Reply::ok(ROWS);
        }
        let found = pages.iter().find(|(route, _)| *route == path);
        found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
    })
}

/// The words of a run whose steps change no data, so each may run again to be judged in time.
pub fn kept_data() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let file = browser_file()?;
    let digest = "a".repeat(64);
    let words = [
        "--steps-keep-data",
        "--browser",
        path_text(&file)?,
        "--base-digest",
        &digest,
        "--head-digest",
        &digest,
    ];
    Ok(words.map(String::from).to_vec())
}

/// The routes of the pages. A script is none, and `/inner` is only the content of a frame.
pub fn routes_of(pages: &[(&'static str, String)]) -> Vec<&'static str> {
    let routes = pages.iter().map(|one| one.0);
    routes
        .filter(|route| !route.ends_with(".js") && *route != "/inner")
        .collect()
}

/// The base shows one plain line on each route.
pub fn served(pages: Vec<(&'static str, String)>) -> Result<(String, String), std::io::Error> {
    let old = page("<p style='padding:16px'>old</p>");
    let base = routes_of(&pages).into_iter();
    Ok((
        app(base.map(|route| (route, old.clone())).collect())?,
        app(pages)?,
    ))
}

/// `steps` belong to the route before them.
pub fn compared(
    width: &str,
    (base, head): (&str, &str),
    routes: &[&'static str],
    steps: &[(&'static str, &[&str])],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let more = if steps.is_empty() {
        browser()?
    } else {
        kept_data()?
    };
    let mut words = vec!["--base", base, "--head", head, "--width", width];
    words.extend(more.iter().map(String::as_str));
    for route in routes {
        words.extend(["--route", route]);
        for (_, state) in steps.iter().filter(|one| one.0 == *route) {
            words.extend(["--state", "used"]);
            words.extend(state.iter().copied());
        }
    }
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

pub fn of<'a>(lines: &'a [String], route: &str) -> Vec<&'a String> {
    let start = |line: &&String| {
        line.starts_with(&format!("{route} at ")) || line.starts_with(&format!("{route} in "))
    };
    lines.iter().filter(start).collect()
}

/// One of the four pages that the tests of a file open at the same time: with more, a slow machine shows no page at rest.
struct Place;

static TAKEN: Mutex<usize> = Mutex::new(0);
static IS_FREE: Condvar = Condvar::new();

impl Place {
    fn take() -> Self {
        let taken = TAKEN.lock().unwrap_or_else(PoisonError::into_inner);
        let mut taken = IS_FREE
            .wait_while(taken, |taken| *taken >= 4)
            .unwrap_or_else(PoisonError::into_inner);
        *taken += 1;
        Self
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        *TAKEN.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        IS_FREE.notify_one();
    }
}

/// Each planted route has a line with its words and no line with other words. Each other route has none.
pub fn assert_lines(
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
    planted: &[(&str, &str)],
) -> Fine {
    assert_lines_at("390", pages, steps, planted)
}

pub fn assert_lines_at(
    width: &str,
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
    planted: &[(&str, &str)],
) -> Fine {
    let routes = routes_of(&pages);
    let (base, head) = served(pages)?;
    // A page mostly waits for its own timers, so some pages are open side by side.
    let told: Vec<Result<Vec<String>, String>> = std::thread::scope(|scope| {
        let runs = routes.iter().map(|route| {
            let apps = (base.as_str(), head.as_str());
            scope.spawn(move || {
                let _place = Place::take();
                let outcome = compared(width, apps, &[*route], steps);
                outcome.map_or_else(|why| Err(why.to_string()), |told| Ok(told.new_lines()))
            })
        });
        let runs: Vec<_> = runs.collect();
        let ended = runs.into_iter().map(|run| run.join());
        ended
            .map(|told| told.unwrap_or_else(|_| Err("a page ended the test".into())))
            .collect()
    });
    for (route, lines) in routes.iter().zip(told) {
        let lines = lines?;
        let own = of(&lines, route);
        match planted.iter().find(|one| one.0 == *route) {
            Some((_, words)) => {
                assert!(!own.is_empty(), "{route}: no finding in {lines:?}");
                assert!(own.iter().all(|line| line.contains(words)), "{own:?}");
            }
            None => assert!(own.is_empty(), "{own:?}"),
        }
    }
    Ok(())
}
