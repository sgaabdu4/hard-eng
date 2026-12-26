//! What the browser tests of the page in time share: a page, an app of pages, and the comparison with a plain base.
use super::browser_file::browser_file;
use super::screen_app::{Reply, browser, serve, tool};
use hard_eng::git::path_text;
use hard_eng::screen_run::{Outcome, Plan, run};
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

/// The base shows one plain line on each route. `steps` belong to the route before them.
/// `/inner` is only the content of a frame, so it is no route of its own.
pub fn compared_at(
    width: &str,
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let routes = pages.iter().map(|one| one.0);
    let routes: Vec<&'static str> = routes
        .filter(|route| !route.ends_with(".js") && *route != "/inner")
        .collect();
    let base = routes
        .iter()
        .map(|route| (*route, page("<p style='padding:16px'>old</p>")));
    let base = app(base.collect())?;
    let head = app(pages)?;
    let more = if steps.is_empty() {
        browser()?
    } else {
        kept_data()?
    };
    let mut words = vec!["--base", &base, "--head", &head, "--width", width];
    words.extend(more.iter().map(String::as_str));
    for route in &routes {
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
    let routes = pages.iter().map(|one| one.0);
    let routes: Vec<&str> = routes
        .filter(|route| !route.ends_with(".js") && *route != "/inner")
        .collect();
    let lines = compared_at(width, pages, steps)?.new_lines();
    for route in routes {
        let own = of(&lines, route);
        match planted.iter().find(|one| one.0 == route) {
            Some((_, words)) => {
                assert!(!own.is_empty(), "{route}: no finding in {lines:?}");
                assert!(own.iter().all(|line| line.contains(words)), "{own:?}");
            }
            None => assert!(own.is_empty(), "{own:?}"),
        }
    }
    Ok(())
}
