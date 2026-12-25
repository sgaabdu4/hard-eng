//! Sound pages that rules of the old program refused, beside pages of the same shapes with a real fault, in one browser run.
mod screen_app;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, browser, serve, tool};

type Fine = Result<(), Box<dyn std::error::Error>>;

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} p, h1, h2, ul {{ margin: 0; padding: 0 }}
button {{ font: inherit; min-width: 44px; min-height: 44px }} main {{ padding: 24px }} .row {{ display: flex; gap: 12px; align-items: center }}
</style></head><body>{body}</body></html>"
    )
}

/// A tab bar right in the page container, and two status lines below it.
fn status_page(soon: &str) -> String {
    let tab = "border:0;background:none;color:#563933;padding:0";
    format!(
        "<main style='color:#2b1b17'><h1>Orders</h1><div role=tablist class=row><button role=tab aria-selected=true style='{tab}'>Open</button><button role=tab aria-selected=false style='{tab}'>Done</button></div><p style='color:#a03b26'>overdue</p><p style='color:{soon}'>due soon</p></main>"
    )
}

/// A card with tabs and a select on its content edge, above padded row buttons that each start with a lead.
fn led_rows(lead: &str, tabs: u32) -> String {
    let row = format!(
        "<button style='display:block;width:100%;padding:8px 12px;border:1px solid transparent;background:none;text-align:left'>north bed<span class=row>{lead}due on Monday</span></button>"
    );
    format!(
        "<main><div style='padding:20px;border:1px solid #777'><select aria-label=sort style='height:44px;font-size:16px'><option>all</option></select>{row}{row}</div><div role=tablist style='margin-left:{tabs}px;padding-top:24px'><button role=tab aria-selected=true style='border:0;background:none;padding:0'>Open</button></div><div style='padding:24px;border:1px solid #777'>orders</div></main>"
    )
}

/// Three cells with a divider between them. The first cell has no padding at its left.
fn figures(second: u32) -> String {
    let cell = |left: u32, line: &str| {
        format!(
            "<div style='flex:1;height:80px;padding:0 24px 0 {left}px;{line}'><p>12</p><p>beds</p></div>"
        )
    };
    let line = "border-right:1px solid #777";
    format!(
        "<main><div style='display:flex'>{}{}{}</div></main>",
        cell(0, line),
        cell(second, line),
        cell(24, "")
    )
}

/// A long page with a bar at the bottom of the window. Text, a link and a tab stand under it before the first scroll.
fn under_a_bar() -> String {
    let rows: String = (0..40)
        .map(|at| match at % 3 {
            0 => format!("<p style='height:50px'>bed {at}</p>"),
            1 => format!("<p style='height:50px'><a href=/bed/{at}>Open bed {at}</a></p>"),
            _ => format!("<div role=tablist style='height:50px'><button role=tab aria-selected=true>Tab {at}</button></div>"),
        })
        .collect();
    format!(
        "<main style='padding-bottom:84px'>{rows}</main><nav style='position:fixed;bottom:0;left:0;right:0;height:60px;background:#fff;border-top:1px solid #777'><a href=/ style='display:block;padding:16px 24px'>Home</a></nav>"
    )
}

/// The framework asks for the head of each linked page, and then for its data with a header.
fn prefetched() -> String {
    let links: String = (0..6)
        .map(|at| format!("<li><a href=/list/{at}.txt>list {at}</a></li>"))
        .collect();
    format!(
        "<main><h1>Lists</h1><ul style='list-style:none;line-height:44px'>{links}</ul></main><script>for (const a of document.links) fetch(a.href, {{ method: 'HEAD' }}).then(() => fetch(a.href, {{ headers: {{ 'next-router-prefetch': '1' }} }}))</script>"
    )
}

/// Issues 705, 933, 949, 957, 966, 971, 1185, 1232, 1345, 1446 and 1476.
#[test]
fn sound_pages_that_old_rules_refused_have_no_finding_and_a_fault_in_the_same_shape_has_one() -> Fine
{
    let square =
        "<span style='width:22px;height:22px;flex:none;background:#246;border-radius:4px'></span>";
    let tile = "<span style='width:32px;height:32px;flex:none;background:#246;color:#fff;text-align:center;line-height:32px'>NB</span>";
    let action =
        "<div class=row style='margin-left:auto'><button>Export</button><button>Add</button></div>";
    let icon = |size: u32| {
        format!("<svg width={size} height={size} aria-hidden=true><circle cx=10 cy=10 r=8 /></svg>")
    };
    let leads = format!(
        "<main style='padding:0'><div style='position:sticky;top:0;padding:16px 24px;background:#eee' class=row><span style='width:44px;height:44px;background:#246'></span><h2>Ada North</h2></div><div style='margin:24px;padding:16px;border:1px solid #777'><p class=row>{0}012 345</p><p class=row>{0}678 901</p></div></main>",
        icon(20)
    );
    let sound = [
        ("/status", status_page("#8a5a00")),
        ("/squares", led_rows(square, 0)),
        ("/tiles", led_rows(tile, 0)),
        ("/leads", leads),
        ("/figures", figures(24)),
        (
            "/title-row",
            format!("<main><div class=row><h1>Orders</h1>{action}</div><p>3 orders</p></main>"),
        ),
        (
            "/meta-row",
            format!(
                "<main><h1>Orders</h1><div class=row><span>3 orders</span>{action}</div></main>"
            ),
        ),
        ("/under-bar", under_a_bar()),
        ("/prefetched", prefetched()),
    ];
    let planted = [
        ("/status-pale", status_page("#e8c98a"), "has a contrast of"),
        (
            "/tabs-off",
            led_rows(square, 13),
            "does not start on the edge of the box below it, 10 px off",
        ),
        (
            "/figures-flush",
            figures(0),
            "stands within 4 px of a drawn border or divider",
        ),
        (
            "/list-lost",
            "<main><h1>Lists</h1><p>none</p></main><script>fetch('/gone.json').catch(() => {})</script>"
                .to_owned(),
            "a request for data gets status 404",
        ),
    ];
    let routes: Vec<&str> = sound
        .iter()
        .map(|row| row.0)
        .chain(planted.iter().map(|row| row.0))
        .collect();
    let head: Vec<(&str, String)> = sound
        .iter()
        .map(|row| (row.0, page(&row.1)))
        .chain(planted.iter().map(|row| (row.0, page(&row.1))))
        .collect();
    let head = serve(move |path| {
        let found = head.iter().find(|(route, _)| *route == path);
        match found {
            Some((_, body)) => Reply::ok(body),
            None if path.starts_with("/list/") => Reply::ok("data"),
            None => Reply::none(),
        }
    })?;
    let base = serve(|_| Reply::ok(&page("<main><p>old</p></main>")))?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "1280"];
    words.extend(browser.iter().map(String::as_str));
    words.extend(routes.iter().flat_map(|route| ["--route", route]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let lines = run(&plan, &tool()?, None)
        .map_err(|why| format!("{why:?}"))?
        .new_lines();
    let of = |route: &str| -> Vec<&String> {
        let start = format!("{route} at ");
        lines
            .iter()
            .filter(|line| line.starts_with(&start))
            .collect()
    };
    for (route, _) in &sound {
        assert!(of(route).is_empty(), "{:?}", of(route));
    }
    for (route, _, words) in &planted {
        let own = of(route);
        assert!(!own.is_empty(), "{route}: no finding in {lines:?}");
        assert!(own.iter().all(|line| line.contains(words)), "{own:?}");
    }
    Ok(())
}

/// A page that a fixed bar covers in part. No scroll shows the last line below a bar at the bottom, or the first line below a bar at the top.
fn barred(place: &str, holder: &str, body: &str) -> String {
    let rows = "<p style='height:50px'>bed</p>".repeat(30);
    let body = body.replace("ROWS", &rows);
    format!(
        "<main style='padding:0 24px'>{body}</main><{holder} style='position:fixed;{place}:0;left:0;right:0;height:60px;background:#fff'><a href=/ style='display:block;padding:16px 24px'>Home</a></{holder}>"
    )
}

#[test]
fn a_change_is_compared_with_the_same_element_and_its_line_says_what_to_mend() -> Fine {
    let old = "<main><p>old</p></main>";
    let pale = "<li style='color:#ccc'>bed</li>";
    let list = |rows: &str| format!("<main><ul>{rows}</ul></main>");
    let text = |colour: &str| format!("<main><p style='color:{colour}'>bed</p></main>");
    let long = |name: &str| {
        format!("{old}<script>console.error({{ {name}: '\u{1d400}'.repeat(9000) }})</script>")
    };
    let asked = format!("{old}<script>fetch('/gone.json?key=1').catch(() => {{}})</script>");
    let view = |name: &str| {
        format!(
            "<main><p id=p>old</p></main><script>if (`${{location.search}}${{location.hash}}`.includes('{name}')) p.style.color = '#ccc'</script>"
        )
    };
    // Each row is a route, its page at the base and at the head, and the words of its only line, if it has one.
    let rows: Vec<(&str, String, String, &[&str])> = vec![
        (
            "/before",
            list(pale),
            list(&format!("<li>bed</li>{pale}")),
            &[],
        ),
        (
            "/one-more",
            list(&format!("{pale}<li>bed</li>")),
            list(&format!("<li>bed</li>{pale}{pale}")),
            &["contrast of 1.60"],
        ),
        (
            "/worse",
            text("#999"),
            text("#ccc"),
            &["contrast of 1.60", "the limit is 4.5", "contrast of 2.84"],
        ),
        (
            "/cut-between",
            old.into(),
            long("abc"),
            &["a console error"],
        ),
        ("/cut-inside", old.into(), long("ab"), &["a console error"]),
        ("/asked", old.into(), asked, &["its address is /gone.json"]),
        (
            "/view?name=b",
            old.into(),
            view("name=b"),
            &["contrast of 1.60"],
        ),
        ("/view?name=c", old.into(), view("name=b"), &[]),
        ("/hash#/b", old.into(), view("#/b"), &["contrast of 1.60"]),
        (
            "/last-link",
            old.into(),
            barred(
                "bottom",
                "nav",
                "ROWS<p style='height:24px'><a href=/x>Open the plan</a></p>",
            ),
            &["drawn over"],
        ),
        (
            "/last-line",
            old.into(),
            barred("bottom", "nav", "ROWS<p>the last line of the page</p>"),
            &["drawn over"],
        ),
        (
            "/first-line",
            old.into(),
            barred(
                "top",
                "nav",
                "<p style='height:60px'>the first line of the page</p>ROWS",
            ),
            &["drawn over"],
        ),
        (
            "/free-end",
            old.into(),
            barred(
                "bottom",
                "nav",
                "ROWS<p>the last line</p><div style='height:80px'></div>",
            ),
            &[],
        ),
        // A notice that a person closes stands over the page for a while only.
        (
            "/notice",
            old.into(),
            barred("bottom", "aside", "ROWS<p>the last line</p>"),
            &[],
        ),
    ];
    let serve_side = |at: usize| {
        let pages: Vec<(String, String)> = rows
            .iter()
            .map(|(route, base, head, _)| {
                let path = route.split(['?', '#']).next().unwrap_or_default();
                (path.to_owned(), page([base, head][at]))
            })
            .collect();
        serve(move |path| {
            let path = path.split('?').next().unwrap_or_default();
            let found = pages.iter().find(|(name, _)| name == path);
            found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
        })
    };
    let (base, head) = (serve_side(0)?, serve_side(1)?);
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(browser.iter().map(String::as_str));
    words.extend(rows.iter().flat_map(|row| ["--route", row.0]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let lines = run(&plan, &tool()?, None)
        .map_err(|why| format!("{why:?}"))?
        .new_lines();
    for (route, _, _, parts) in &rows {
        let start = format!("{route} at ");
        let own: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with(&start))
            .collect();
        // The tool tells a long object of an error one time more, as a text.
        let most = if route.starts_with("/cut-") { 2 } else { 1 };
        assert_eq!(own.is_empty(), parts.is_empty(), "{route}: {own:?}");
        assert!(own.len() <= most, "{route}: {own:?}");
        for part in *parts {
            assert!(
                own.iter().all(|line| line.contains(part)),
                "{part}: {own:?}"
            );
        }
        assert!(own.iter().all(|line| !line.contains("key=1")), "{own:?}");
    }
    Ok(())
}
