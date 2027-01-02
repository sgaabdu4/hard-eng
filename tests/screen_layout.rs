//! The measures of a standing page in a real browser: for each one a planted page that fails and near-miss pages that pass.
mod screen_app;

use hard_eng::screen_run::{Outcome, Plan, run};
use screen_app::{Reply, browser, serve, tool};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

type Fine = Result<(), Box<dyn std::error::Error>>;
/// The route and the body of the head. The base shows one plain line of links on each route.
type Rows<'a> = &'a [(&'static str, &'a str)];

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} p {{ margin: 0 }} button {{ font: inherit; min-width: 44px; min-height: 44px }}
</style></head><body>{body}</body></html>"
    )
}

/// An app with one document for each route.
fn app(pages: Vec<(&'static str, String)>) -> Result<String, std::io::Error> {
    serve(move |path| {
        // `/late.svg` keeps a page loading past the intro of its heading.
        if path.ends_with(".svg") {
            if path == "/late.svg" {
                std::thread::sleep(std::time::Duration::from_secs(6));
            }
            return Reply::ok("<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'/>");
        }
        // A sheet with a short fade, and `/late.css` comes after the time that an intro may take.
        if path.ends_with(".css") {
            if path == "/late.css" {
                std::thread::sleep(std::time::Duration::from_millis(3500));
            }
            return Reply::ok("@keyframes in{from{opacity:0}} h1{animation:in .5s backwards}");
        }
        let found = pages
            .iter()
            .find(|(route, _)| route.split('#').next() == Some(path));
        found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
    })
}

fn compared(widths: &[&str], rows: Rows<'_>) -> Result<Outcome, Box<dyn std::error::Error>> {
    let old = "<p style='padding:16px'><a href=/orders>old</a> <a href=/product>one</a> <a href='#/orders'>all</a> <a href='#/beds'>beds</a></p>";
    let base: Vec<_> = rows.iter().map(|row| (row.0, old)).collect();
    compared_with(widths, &base, rows)
}

fn compared_with(
    widths: &[&str],
    base: Rows<'_>,
    rows: Rows<'_>,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let base = app(base.iter().map(|row| (row.0, page(row.1))).collect())?;
    let head = app(rows.iter().map(|row| (row.0, page(row.1))).collect())?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head];
    words.extend(browser.iter().map(String::as_str));
    words.extend(widths.iter().flat_map(|width| ["--width", width]));
    words.extend(rows.iter().flat_map(|row| ["--route", row.0]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

/// Each route gets at least one line with the words of its fault, and no line with other words.
fn assert_planted(widths: &[&str], rows: &[(&'static str, &str, &str)]) -> Fine {
    let pages: Vec<_> = rows.iter().map(|row| (row.0, row.1)).collect();
    let lines = compared(widths, &pages)?.new_lines();
    for (route, _, words) in rows {
        let own: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with(&format!("{route} at ")))
            .collect();
        assert!(!own.is_empty(), "{route}: no finding in {lines:?}");
        assert!(own.iter().all(|line| line.contains(words)), "{own:?}");
    }
    Ok(())
}

/// For pages that the audit cannot decide: no line of the measure under test.
fn assert_no_line(widths: &[&str], rows: Rows<'_>, words: &str) -> Fine {
    let lines = compared(widths, rows)?.new_lines();
    assert!(!lines.iter().any(|line| line.contains(words)), "{lines:?}");
    Ok(())
}

fn assert_clean(widths: &[&str], rows: Rows<'_>) -> Fine {
    assert_eq!(compared(widths, rows)?.new_lines(), Vec::<String>::new());
    Ok(())
}

/// Each near miss in a block of its own, so that one page holds them all.
fn joined(rows: &[&str]) -> String {
    rows.iter()
        .map(|row| format!("<div style='margin:24px 0'>{row}</div>"))
        .collect()
}

/// A column of fixed height: three notice cards, then a list that scrolls in the room that is left.
fn list_under_cards(height: u32) -> String {
    let card =
        "<div style='flex:none;height:150px;padding:16px;box-sizing:border-box'>notice</div>";
    let rows = "<li style='height:60px'></li>".repeat(12);
    format!(
        "<div style='display:flex;flex-direction:column;height:{height}px'>{card}{card}{card}<div style='flex:1;min-height:0;overflow-y:auto'><ul style='margin:0;padding:0 16px;list-style:none'>{rows}</ul></div></div>"
    )
}

#[test]
fn a_scroll_box_that_shows_less_than_its_first_row_is_new() -> Fine {
    let short = list_under_cards(495);
    let words = "shows less than its first row by 15 px";
    let table = "<p>orders</p><div style='height:40px;overflow-y:auto'><table><tbody><tr style='height:90px'><td></td></tr><tr style='height:90px'><td></td></tr><tr style='height:90px'><td></td></tr></tbody></table></div>";
    assert_planted(
        &["1280"],
        &[
            ("/list", &short, words),
            ("/table", table, "shows less than its first row by"),
        ],
    )?;
    let two_rows = list_under_cards(570);
    let closed = "<div tabindex=0 style='max-height:0;overflow:auto'><ul><li>a</li><li>b</li><li>c</li></ul></div><p style='padding:16px'>more</p>";
    let terms = "<div style='height:100px;overflow-y:auto;padding:0 16px'><p style='height:300px'>one long text of terms</p></div>";
    // Sections, messages and fieldsets are no rows, however tall the first one is.
    let chat = "<div tabindex=0 style='height:500px;overflow-y:auto;padding:0 16px'><div style='height:900px'>a long answer</div><div>yes</div><div>no</div></div>";
    let sections = "<div tabindex=0 style='height:100vh;overflow-y:auto;padding:0 16px'><section style='height:950px'>one</section><section style='height:900px'>two</section><section style='height:900px'>three</section></div>";
    assert_clean(
        &["1280"],
        &[
            ("/two", &two_rows),
            ("/closed", closed),
            ("/terms", terms),
            ("/chat", chat),
            ("/sections", sections),
        ],
    )
}

/// A frame with two panes and a divider. The style of the right pane is given.
fn split(left: &str, right: &str) -> String {
    format!(
        "<div style='margin:16px;display:flex;height:320px;border:1px solid #777'><aside style='width:240px;border-right:1px solid #777;{left}'><p>Ada</p></aside><section style='flex:1;{right}'><h2 style='margin:0'>Order 7</h2><div>paid on Monday</div><button>Send</button></section></div>"
    )
}

#[test]
fn content_against_a_drawn_border_or_divider_is_new() -> Fine {
    let words = "stands within 4 px of a drawn border";
    let uneven = split("padding:16px", "padding:0");
    let pressed = split("", "padding:16px");
    let card = "<div style='margin:16px;width:400px;height:90px;border:1px solid #777'><p style='padding:30px 0 0'>title of the card</p></div>";
    assert_planted(
        &["1280"],
        &[
            ("/uneven", &uneven, words),
            ("/divider", &pressed, words),
            ("/card", card, words),
        ],
    )?;
    let padded = split("padding:16px", "padding:16px");
    let rows = "<div style='margin:16px;width:300px;height:200px;border:1px solid #777'><a href=/ style='display:block;background:#dde;padding:12px 16px'>chosen row</a><a href=/b style='display:block;padding:12px 16px'>other row</a></div>";
    let media = "<div style='margin:16px;width:300px;border:1px solid #777'><img alt=x style='display:block;width:300px;height:100px' src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E\"><p style='padding:12px'>under the picture</p></div>";
    let badge = "<div style='position:relative;margin:16px;width:300px;height:120px;border:1px solid #777'><span style='position:absolute;right:0;top:0;background:#fd6;padding:0 2px'>New</span><p style='padding:40px 16px'>body</p></div>";
    let chip = "<div style='margin:16px'><span style='border:1px solid #777;padding:0 2px'>tag</span></div>";
    let label = "<fieldset style='margin:16px;width:300px;height:100px'><legend>Address</legend><p style='padding:8px'>street</p></fieldset>";
    let ruled = "<div style='padding:16px'><p>before</p><hr><p>after</p></div>";
    let composer = "<div style='margin:16px;width:400px;border:1px solid #777'><textarea aria-label=note style='display:block;width:100%;box-sizing:border-box;height:80px;border:0;padding:12px'></textarea></div>";
    // Controls that stand on the border fill their pane: only their text needs room.
    let mail = "<div style='display:flex;height:300px'><aside style='width:180px;border-right:1px solid #777;padding:16px'>Folders</aside><div style='flex:1'><a href=/m style='display:block;padding:16px;background:#e8eefc'>Ada</a></div></div>";
    let editor = "<div style='margin:16px;display:grid;grid-template-columns:200px 1fr;border:1px solid #777;height:300px'><ul style='margin:0;padding:8px 16px;border-right:1px solid #777'><li>a.js</li></ul><textarea aria-label=code style='border:0;background:#111;color:#eee;width:100%;height:100%;box-sizing:border-box;font-size:16px;padding:16px'></textarea></div>";
    let tabs = "<div style='margin:16px;border:1px solid #777'><div style='display:flex'><button style='flex:1;border:0;background:#dde'>Code</button><button style='flex:1;border:0;background:#eee'>Result</button></div><p style='padding:16px'>words</p></div>";
    let sheet = "<div style='margin:16px;border:1px solid #777;width:300px'><p style='padding:16px'>Delete the file?</p><div style='display:flex;border-top:1px solid #777'><button style='flex:1;border:0;background:none'>Cancel</button><button style='flex:1;border:0;border-left:1px solid #777;background:none'>Delete</button></div></div>";
    let stepper = "<div style='margin:16px;display:flex;border:1px solid #777;width:160px;height:64px'><button aria-label=Less style='flex:1;border:0;background:#eee'>-</button><span style='flex:1;display:grid;place-items:center'>2</span><button aria-label=More style='flex:1;border:0;background:#eee'>+</button></div>";
    let close = "<div style='margin:16px;width:300px;height:120px;border:1px solid #777'><button style='display:block;width:100%;padding:0;border:0;background:#dde;text-align:left'>Delete</button></div>";
    let field = "<div style='margin:16px;width:300px;height:120px;border:1px solid #777'><textarea aria-label=note style='display:block;width:50%;height:60px;border:0;padding:0;background:#eee'></textarea></div>";
    assert_planted(
        &["1280"],
        &[("/close", close, words), ("/field", field, words)],
    )?;
    let panes = joined(&[mail, editor, tabs, sheet, stepper]);
    assert_clean(&["390", "1280"], &[("/panes", &panes)])?;
    let near = joined(&[&padded, rows, media, badge, chip, label, ruled, composer]);
    assert_clean(&["1280"], &[("/near", &near)])
}

/// A tab bar at the left edge of main, above a card. The margin of each is given.
fn tabs_and_card(bar: &str, card: u32) -> String {
    format!(
        "<div role=tablist style='display:flex;{bar}'><button role=tab aria-selected=true style='border:0;background:none;padding:0 16px'>Open</button><button role=tab style='border:0;background:none;padding:0 16px'>Done</button></div><div style='margin:0 {card}px;padding:24px;border:1px solid #777'>orders</div>"
    )
}

fn tabs_over_card(bar: &str, card: u32) -> String {
    format!("<main>{}</main>", tabs_and_card(bar, card))
}

#[test]
fn a_bar_that_does_not_start_on_the_edge_of_the_box_below_it_is_new() -> Fine {
    let off = tabs_over_card("", 40);
    assert_planted(
        &["1280"],
        &[(
            "/off",
            &off,
            "does not start on the edge of the box below it, 24 px off",
        )],
    )?;
    let on_edge = tabs_and_card("margin:0 40px", 40);
    let on_text = tabs_and_card("margin:0 49px", 40);
    let centred = tabs_and_card("justify-content:center", 40);
    let at_end = tabs_and_card("justify-content:flex-end", 40);
    let full = "<div role=toolbar style='padding:0 24px'><button>Sort</button></div><div style='background:#eee;padding:16px'>orders</div>";
    let ends = "<main style='padding:16px'><div role=toolbar style='display:flex;justify-content:flex-end;gap:4px'><button style='border:0;background:none;width:105px;padding:0'>Filter</button><button style='border:0;background:none;width:105px;padding:0'>Sort</button><button style='border:0;background:none;width:100px;padding:0;text-align:right'>Export</button></div><div style='border:1px solid #777;padding:16px;min-height:200px'>orders</div></main>";
    let turned = format!("<div dir=rtl>{}</div>", tabs_over_card("margin:0 40px", 40));
    let turned_off = format!("<div dir=rtl>{off}</div>");
    assert_planted(
        &["1280"],
        &[("/turned-off", &turned_off, "does not start on the edge")],
    )?;
    assert_clean(&["390"], &[("/ends", ends), ("/turned", &turned)])?;
    let near = joined(&[&on_edge, &on_text, &centred, &at_end, full]);
    let near = format!("<main>{near}</main>");
    assert_clean(&["1280"], &[("/near", &near)])
}

const ICON: &str = "<svg width=20 height=20 viewBox='0 0 20 20' aria-hidden=true><path d='M2 4h16M2 10h16M2 16h16' stroke='white'/></svg>";

/// A dark top bar with a title and one icon button.
fn bar_with(button: &str) -> String {
    format!(
        "<header style='display:flex;align-items:center;justify-content:space-between;height:64px;padding:0 16px;background:#123456;color:#fff'><span>Plots</span><button aria-label=Menu style='width:44px;height:44px;padding:0;color:#fff;{button}'>{ICON}</button></header>"
    )
}

#[test]
fn an_icon_button_that_draws_a_box_in_a_bar_is_new() -> Fine {
    let ring = bar_with("background:none;border:1px solid #9ab");
    let filled = bar_with("background:#456789;border:0");
    let words = "is an icon button that draws a box in a bar";
    assert_planted(
        &["390"],
        &[("/ring", &ring, words), ("/filled", &filled, words)],
    )?;
    let bare = bar_with("background:none;border:0");
    let pressed = bare
        .replace("aria-label=Menu", "aria-label=Menu aria-pressed=true")
        .replace("background:none", "background:#456789");
    let in_main = "<main style='padding:16px;background:#123456'><button aria-label=Menu style='width:44px;height:44px;border:1px solid #9ab;background:none'><svg width=20 height=20></svg></button></main>";
    let pages = "<main style='padding:16px'><nav aria-label=pages style='width:200px'><button aria-label=Next style='width:44px;height:44px;border:1px solid #777;background:none'><svg width=20 height=20></svg></button></nav></main>";
    let avatar = "<header style='display:flex;justify-content:flex-end;height:64px;padding:10px 16px;box-sizing:border-box;background:#123456'><button aria-label=You style='width:44px;height:44px;padding:0;border:2px solid #fff;background:#fff'><img alt='' width=40 height=40 src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E\"></button></header>";
    assert_clean(
        &["390"],
        &[
            ("/bare", &bare),
            ("/pressed", &pressed),
            ("/main", in_main),
            ("/avatar", avatar),
            ("/pages", pages),
        ],
    )?;
    let boxed = format!(
        "<a href=/a aria-label=one style='width:44px;height:44px;display:grid;place-items:center;border:1px solid #777'>{ICON}</a>"
    );
    let pager = format!(
        "<main style='padding:16px'><nav aria-label=pages style='display:flex;justify-content:center;gap:4px'>{boxed}{boxed}</nav></main>"
    );
    let social = format!(
        "<p>words</p><footer style='display:flex;justify-content:center;padding:16px;background:#123456'>{boxed}</footer>"
    );
    let send = format!(
        "<div style='height:700px'></div><footer style='display:flex;gap:8px;padding:12px 16px'><input aria-label=Message style='flex:1;font-size:16px'><button aria-label=Send style='width:44px;border:0;background:#456789'>{ICON}</button></footer>"
    );
    let add = format!(
        "<nav style='position:fixed;left:0;right:0;bottom:0;display:flex;justify-content:space-around;padding:8px 0;background:#eee'><a href=/ style='display:flex;align-items:center'>Home</a><button aria-label=New style='width:52px;height:52px;border:0;border-radius:50%;background:#456789'>{ICON}</button></nav>"
    );
    assert_clean(
        &["390"],
        &[
            ("/pager", &pager),
            ("/social", &social),
            ("/send", &send),
            ("/add", &add),
        ],
    )
}

/// A top bar with a title and a filled button of the given height.
fn bar_button(bar: u32, button: u32) -> String {
    format!(
        "<header style='display:flex;align-items:center;justify-content:space-between;height:{bar}px;padding:0 16px;background:#eee'><span>Plots</span><button style='height:{button}px;min-height:0;border:0;background:#135;color:#fff'>New plot</button></header>"
    )
}

#[test]
fn a_button_that_nearly_fills_its_bar_is_new() -> Fine {
    let tight = bar_button(48, 44);
    assert_planted(
        &["390"],
        &[("/tight", &tight, "takes 92 % of the height of its bar")],
    )?;
    let roomy = bar_button(48, 34);
    let tab = "<nav style='display:flex;height:48px;padding:0 16px;background:#eee'><a href=/ style='display:flex;align-items:center;padding:0 16px;background:#135;color:#fff'>Home</a></nav>";
    let button = "<button style='border:0;background:#135;color:#fff'>New plot</button>";
    let head = format!(
        "<main style='padding:16px'><header style='display:flex;align-items:center;justify-content:space-between;height:48px'><h1 style='margin:0'>Plots</h1>{button}</header></main>"
    );
    let chips = "<main><nav aria-label=kinds style='display:flex;gap:8px;padding:0 16px 4px'><a href=/a style='display:flex;align-items:center;height:44px;border:1px solid #777;padding:0 16px'>Seeds</a></nav></main>";
    let card = format!(
        "<main style='padding:16px'><article><p>order 7</p><footer style='display:flex;padding-top:8px'>{button}</footer></article></main>"
    );
    assert_clean(
        &["390"],
        &[
            ("/roomy", &roomy),
            ("/tab", tab),
            ("/head", &head),
            ("/chips", chips),
            ("/card", &card),
        ],
    )
}

#[test]
fn a_bar_with_side_gaps_that_differ_is_new_at_each_width() -> Fine {
    let uneven = "<header style='display:flex;align-items:center;justify-content:space-between;height:64px;padding:0 3px 0 24px;background:#eee'><span>Plots</span><a href=/ aria-label=Home><svg width=44 height=44 aria-hidden=true><rect width=44 height=44 /></svg></a></header>";
    assert_planted(
        &["320", "1280"],
        &[("/uneven", uneven, "has side gaps that differ by 21 px")],
    )?;
    let near = uneven.replace("0 3px 0 24px", "0 22px 0 24px");
    let title = "<header style='height:64px;padding:16px 3px 0 24px;background:#eee'><span>Plots</span></header>";
    let actions = "<header style='display:flex;justify-content:flex-end;height:64px;padding:0 3px;background:#eee'><a href=/ aria-label=Home><svg width=44 height=44 aria-hidden=true></svg></a></header>";
    let words = "<header style='display:flex;align-items:center;justify-content:space-between;height:64px;padding:0 3px 0 24px;background:#eee'><span>Plots</span><span>help and more words</span></header>";
    let fine = joined(&[&near, title, actions, words]);
    assert_clean(&["320", "1280"], &[("/near", &fine)])
}

fn paragraph(style: &str) -> String {
    let words =
        "the harvest of the north bed was counted and written down for the next season ".repeat(6);
    format!("<p style='{style}'>{words}</p>")
}

fn prose(style: &str) -> String {
    format!("<main style='padding:16px'>{}</main>", paragraph(style))
}

#[test]
fn a_very_long_line_of_text_on_a_wide_screen_is_new() -> Fine {
    let long = prose("");
    let words = "the column of 1888 px has a line of text that is";
    let other = long.replacen("harvest", "gathering of the", 1);
    assert_planted(
        &["1920"],
        &[("/long", &long, words), ("/other", &other, words)],
    )?;
    let limited = paragraph("max-width:70ch");
    let one_line = "<p>A short note about the garden and its beds, which wraps on a small screen and stays on one line here.</p>";
    let code = "<pre>".to_owned() + &"x = 1; ".repeat(20) + "</pre>";
    let folded = format!(
        "<ul><li>Products of us<ul hidden>{}</ul></li></ul>",
        "<li><a href=/p>Product of the north bed</a></li>".repeat(20)
    );
    let near = joined(&[&limited, &code, one_line, &folded]);
    let near = format!("<main style='padding:16px'>{near}</main>");
    assert_clean(&["1920"], &[("/near", &near)])?;
    assert_clean(&["1280"], &[("/below", &long)])
}

/// A page of many rows in one column.
fn column(style: &str, rows: usize) -> String {
    let rows = "<p style='padding:16px'>a bed of the garden</p>".repeat(rows);
    format!("<main style='{style}'>{rows}</main>")
}

#[test]
fn a_phone_column_that_scrolls_on_a_wide_screen_is_new() -> Fine {
    let phone = column("max-width:430px;margin:0 auto", 30);
    assert_planted(&["1280"], &[("/phone", &phone, "beside one narrow column")])?;
    let sign_in = column("max-width:360px;margin:100px auto", 4);
    let beside = "<div style='display:flex'><nav style='width:200px'><a href=/>Home</a></nav>"
        .to_owned()
        + &column("width:430px", 30)
        + "</div>";
    let wide = column("max-width:700px;margin:0 auto", 30).replace(
        "a bed of the garden",
        &"a bed of the garden with many plants ".repeat(3),
    );
    assert_clean(
        &["1280"],
        &[
            ("/sign-in", &sign_in),
            ("/beside", &beside),
            ("/wide", &wide),
        ],
    )
}

#[test]
fn a_page_that_scrolls_a_little_with_nothing_there_is_new() -> Fine {
    let dead = "<div style='height:900px'><p>all</p></div><div style='height:20px'></div>";
    let below = "<header style='position:sticky;top:0;height:40px'>Shop</header><main style='height:100vh'><p>all</p></main>";
    let shell = "<header style='height:64px'>Shop</header><div style='display:grid;grid-template-columns:200px 1fr;align-items:start'><aside style='position:sticky;top:0;height:100vh'>Menu</aside><main><p>rows</p></main></div>";
    assert_planted(
        &["1280"],
        &[
            ("/dead", dead, "scrolls 20 px with nothing there"),
            ("/below", below, "scrolls 40 px with nothing there"),
            ("/shell", shell, "scrolls 64 px with nothing there"),
        ],
    )?;
    let still = "<div style='height:900px'><p>all</p></div>";
    let last = "<div style='height:900px'></div><p>the last line</p>";
    let long = "<div style='height:2000px'><p>all</p></div>";
    let framed = "<div style='margin-top:760px;height:160px;border:1px solid #777'><p style='padding:16px'>card</p></div>";
    // A page of its own height ends below the fold by its end padding, and a fixed bar needs its room.
    let padded = "<div style='min-height:100vh'><div style='padding:16px 16px 60px'><div style='height:870px'><p>terms</p></div></div></div>";
    let room = "<div style='height:100vh'><p>bread</p></div><div style='height:56px'></div><nav style='position:fixed;left:0;right:0;bottom:0;height:56px;background:#eee'><a href=/>Home</a></nav>";
    let rail = "<div style='display:grid;grid-template-columns:200px 1fr;align-items:start'><aside style='position:sticky;top:0;height:100vh'>Menu</aside><main style='padding-bottom:112px'><div style='height:830px'><p>rows</p></div></main></div>";
    assert_clean(
        &["1280"],
        &[
            ("/rail", rail),
            ("/still", still),
            ("/last", last),
            ("/long", long),
            ("/framed", framed),
            ("/padded", padded),
            ("/room", room),
        ],
    )
}

#[test]
fn a_detail_page_with_no_way_back_is_new() -> Fine {
    let alone = "<main style='padding:16px'><h1>Order</h1><a href=/ >Home</a></main>";
    let top = "<main style='padding:16px'><h1>Order</h1><button>Back to top</button></main>";
    let cancel = "<main style='padding:16px'><h1>Order</h1><button>Cancel order</button></main>";
    let notice = "<main style='padding:16px'><h1>Order</h1><div role=region aria-label='Cookie notice'><p>We use cookies.</p><button>Close</button></div></main>";
    let none = "has no link back to its list";
    assert_planted(
        &["390"],
        &[
            ("/orders/17", alone, none),
            ("/orders/1", top, none),
            ("/orders/2", cancel, none),
            ("/orders/3", notice, none),
            ("/app#/orders/4", alone, none),
        ],
    )?;
    let link = "<main style='padding:16px'><a href=/items/>All items</a><h1>Item</h1></main>";
    let button = "<main style='padding:16px'><button>Back</button><h1>File</h1></main>";
    let many = "<header style='padding:16px'><a href=/products>Products</a></header><main style='padding:16px'><h1>Chair</h1></main>";
    let hashed = "<main style='padding:16px'><a href='#/beds'>All beds</a><h1>Bed</h1></main>";
    let close = "<main style='padding:16px'><button aria-label='Close details'>x</button><h1>Bed</h1></main>";
    assert_clean(
        &["390"],
        &[
            ("/items/18", link),
            ("/files/9", button),
            ("/orders", alone),
            ("/product/12", many),
            ("/garden#/beds/3", hashed),
            ("/beds/5", close),
        ],
    )
}

#[test]
fn a_skipped_drawing_with_no_size_is_new() -> Fine {
    let unsized_block = "<div style='content-visibility:auto;padding:16px'>later</div>";
    assert_planted(&["390"], &[("/skip", unsized_block, "has no size")])?;
    let told = "<div style='content-visibility:auto;contain-intrinsic-size:auto 200px;padding:16px'>later</div>";
    let fixed = "<div style='content-visibility:auto;height:200px;padding:16px'>later</div>";
    assert_clean(&["390"], &[("/told", told), ("/fixed", fixed)])
}

#[test]
fn a_form_field_with_small_text_on_a_phone_is_new() -> Fine {
    let small = "<div style='padding:16px'><input aria-label=name style='font-size:13px;height:44px'></div>";
    assert_planted(&["390"], &[("/small", small, "has text under 16 px")])?;
    let fine = "<div style='padding:16px'><input aria-label=name style='font-size:16px;height:44px'><label><input type=checkbox style='width:24px;height:24px;font-size:11px'>yes</label></div>";
    assert_clean(&["390"], &[("/fine", fine)])?;
    assert_clean(&["768", "1280"], &[("/desk", small)])
}

#[test]
fn a_page_that_listens_for_unload_is_new() -> Fine {
    let listener = "<p>a</p><script>addEventListener('unload', () => {})</script>";
    let property = "<p>a</p><script>window.onunload = () => {}</script>";
    let words = "listens for unload";
    assert_planted(
        &["390"],
        &[
            ("/listener", listener, words),
            ("/property", property, words),
        ],
    )?;
    let hidden = "<p>a</p><script>addEventListener('pagehide', () => {}); addEventListener('beforeunload', () => {}); document.addEventListener('unload', () => {})</script>";
    assert_clean(&["390"], &[("/pagehide", hidden)])
}

#[test]
fn a_key_frame_rule_that_animates_a_size_or_a_place_is_new() -> Fine {
    let moved = |frames: &str, body: &str| {
        format!(
            "<style>@keyframes move {{ {frames} }} .move {{ animation: move .2s }} @media (prefers-reduced-motion: reduce) {{ .move {{ animation: none }} }}</style><p>a</p>{body}"
        )
    };
    let block = "<div class=move style='position:relative;width:200px;height:20px'>b</div>";
    let grow = moved("from { width: 0 } to { width: 200px }", block);
    let drop = moved("from { top: -40px } to { top: 0 }", block);
    let words = "is animated by its size or place";
    let shimmer = moved(
        "from { left: -80px } to { left: 100% }",
        "<style>.k { position: relative; overflow: hidden; height: 80px } .k::after { content: ''; position: absolute; top: 0; bottom: 0; width: 80px; background: #eee; animation: move 1.5s infinite } @media (prefers-reduced-motion: reduce) { .k::after { animation: none } }</style><div class=k></div>",
    );
    assert_planted(
        &["390"],
        &[
            ("/grow", &grow, words),
            ("/drop", &drop, words),
            ("/shimmer", &shimmer, words),
        ],
    )?;
    let slid = moved(
        "from { transform: translateX(-40px); opacity: 0 } to { transform: none; opacity: 1 }",
        block,
    );
    let height = "from { height: 0 } to { height: 40px }";
    let opened = moved(height, "<div class=move data-state=open>the answer</div>");
    let expanded = moved(
        height,
        "<button aria-expanded=true aria-controls=more>More</button><div id=more class=move>the answer</div>",
    );
    let progress = moved(
        "from { width: 0 } to { width: 90% }",
        "<div role=progressbar aria-valuenow=90 aria-label=upload style='width:200px'><div class=move style='height:8px;background:#444'></div></div>",
    );
    let unused = moved("from { width: 0 } to { width: 200px }", "<p>b</p>");
    assert_clean(
        &["390"],
        &[
            ("/slid", &slid),
            ("/opened", &opened),
            ("/expanded", &expanded),
            ("/progress", &progress),
            ("/unused", &unused),
        ],
    )
}

/// Layouts that rules of the old program refused and that are sound: the four title blocks with an action, stacked
/// buttons that draw no edge, and a table whose filled head stands on its body.
#[test]
fn layouts_that_old_rules_refused_have_no_finding() -> Fine {
    let action = "<button style='margin:0 16px'>New order</button>";
    let header = format!(
        "<div><header style='padding:16px'><h1>Orders</h1></header><div style='display:flex;justify-content:space-between;padding:0 16px'><span>3 orders</span>{action}</div></div>"
    );
    let contents = format!(
        "<div><h1 style='padding:0 16px'>Orders</h1><div style='display:contents'></div><div style='display:grid;grid-template-columns:1fr auto;padding:0 16px'><span style='grid-column:1/3'>all</span><span>3 orders</span>{action}</div></div>"
    );
    let painted = format!(
        "<div style='background:#fff'><h1 style='padding:0 16px'>Orders</h1><div style='background:#fff'>{action}</div></div>"
    );
    let toolbar = format!(
        "<div><h1 style='padding:0 16px'>Orders</h1><div><div role=toolbar style='padding:0 16px'><button>Sort</button></div><div style='display:flex;justify-content:space-between;padding:0 16px'><span>Total</span>{action}</div></div></div>"
    );
    let flat = "display:block;width:100%;padding:0 16px;background:transparent;border:0;text-align:left;border-radius:4px";
    let stacked = format!(
        "<div style='margin:16px;padding:16px;border:1px solid #777;border-radius:8px'><button style='{flat}'>Profile</button><button style='{flat}'>Billing</button></div>"
    );
    let row =
        "<tr><td style='padding:8px 16px'>North</td><td style='padding:8px 16px'>12</td></tr>";
    let table = format!(
        "<div style='padding:16px'><table style='border-collapse:collapse;border:1px solid #777'><thead style='background:#dde'><tr><th style='padding:8px 16px'>Bed</th><th style='padding:8px 16px'>Kg</th></tr></thead><tbody>{row}{row}</tbody></table></div>"
    );
    let titles = joined(&[&header, &contents, &painted, &toolbar]);
    let near = format!("<main>{titles}</main>{}", joined(&[&stacked, &table]));
    assert_clean(&["390", "768", "1280"], &[("/near", &near)])
}

#[test]
fn with_no_width_given_the_ends_of_the_width_range_are_measured() -> Fine {
    let small = "<div style='width:350px;padding:0'>a fixed part</div>";
    let large = prose("");
    let lines = compared(&[], &[("/small", small), ("/large", &large)])?.new_lines();
    for (route, words) in [
        ("/small", "30 px too wide after a resize to 320 px"),
        ("/large", "long after a resize to 2560 px"),
    ] {
        let hit = |line: &String| line.starts_with(route) && line.contains(words);
        assert!(lines.iter().any(hit), "{route}: {lines:?}");
    }
    let fits = "<div style='max-width:100%;width:350px'>a part</div>";
    // Sets its width once, at load: a resize alone would tell a fault that a fresh page does not have.
    let once = "<div id=d>a</div><script>d.style.width = innerWidth + 'px'</script>";
    // Adds its navigation only on a narrow page, after the resize.
    let grows = "<p>a</p><script>matchMedia('(max-width: 360px)').onchange = (at) => { if (at.matches) document.body.insertAdjacentHTML('afterbegin', '<nav><a href=/>Home</a></nav>') }</script>";
    let told = compared(&[], &[("/fits", fits), ("/once", once), ("/grows", grows)])?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert_eq!(told.measured, 18);
    Ok(())
}

/// The audit tool lists at most ten elements of a rule.
#[test]
fn a_page_with_more_faults_of_one_rule_than_the_audit_lists_is_measured_whole() -> Fine {
    let items: String = (0..23)
        .map(|at| format!("<li><div><span style='color:#bbb'>item {at}</span></div></li>"))
        .collect();
    let long = format!(
        "<main style='padding:16px'><p style='color:#bbb'>pale note</p><ul>{items}</ul></main>"
    );
    let lines = compared(&["390"], &[("/long", &long)])?.new_lines();
    let pale = lines
        .iter()
        .filter(|line| line.contains("has a contrast of"));
    assert_eq!(pale.count(), 24, "{lines:?}");
    Ok(())
}

const WORDS: &str = "the harvest of the north bed was counted and written down for the next season";

#[test]
fn a_heading_that_stands_nearer_to_the_text_above_it_is_new() -> Fine {
    let block = |above: u32, below: u32| {
        format!(
            "<main style='padding:16px;width:300px'><p>{WORDS}</p><h2 style='margin:{above}px 0 {below}px'>Beds</h2><p>{WORDS}</p></main>"
        )
    };
    let adrift = block(2, 40);
    assert_planted(
        &["390"],
        &[("/adrift", &adrift, "stands nearer to the text above it")],
    )?;
    let even = block(16, 16);
    let grouped = block(32, 8);
    let eyebrow = format!(
        "<main style='padding:16px'><p>Chapter 2</p><h2 style='margin:2px 0 32px'>Beds</h2><p>{WORDS}</p></main>"
    );
    let first = format!(
        "<main style='padding:16px'><h2 style='margin:0 0 32px'>Beds</h2><p>{WORDS}</p></main>"
    );
    let after_card = format!(
        "<main style='padding:16px;width:300px'><p style='border:1px solid #777;padding:12px'>{WORDS}</p><h2 style='margin:2px 0 40px'>Beds</h2><p>{WORDS}</p></main>"
    );
    assert_clean(
        &["390"],
        &[
            ("/even", &even),
            ("/grouped", &grouped),
            ("/eyebrow", &eyebrow),
            ("/first", &first),
            ("/after-card", &after_card),
        ],
    )
}

#[test]
fn text_that_another_thing_is_drawn_over_is_new() -> Fine {
    let words = "has text that another thing is drawn over";
    let spill = format!(
        "<main style='padding:16px;width:300px'><div style='height:24px'><p>{WORDS}</p></div><p>{WORDS}</p></main>"
    );
    let pulled = "<main style='padding:16px'><p>the last bed was counted</p><div style='position:relative;margin-top:-20px;height:60px;background:#dde'></div></main>";
    let badge = "<main style='padding:16px'><div style='position:relative;width:300px'><p>the last bed was counted</p><span style='position:absolute;left:40px;top:0;background:#fd6'>New</span></div></main>";
    let parked = format!(
        "{badge}<div role=dialog aria-modal=true aria-label=Menu inert style='position:fixed;top:0;bottom:0;left:0;width:280px;transform:translateX(-100%)'>menu</div>"
    );
    // A box that scrolls inside the page is scrolled to each of its lines.
    let inner = "<div style='display:flex;flex-direction:column;height:100vh'><header style='padding:16px'>Plots</header><main style='flex:1;overflow-y:auto;padding:16px'><div style='height:1200px'>north bed</div><div style='position:relative'><p>the last bed was counted</p><div style='position:absolute;inset:0;background:#cde'></div></div></main></div>";
    let cut = "<main style='padding:16px'><div style='position:relative;width:200px'><p style='overflow:hidden;white-space:nowrap;text-overflow:ellipsis'>the last bed of the garden was counted on Monday</p><span style='position:absolute;left:20px;top:0;background:#fd6'>New</span></div></main>";
    let face = "<main style='padding:16px'><div style='position:relative;width:300px;height:100px'><div style='position:absolute;inset:0;backface-visibility:hidden'><p>the last bed was counted</p></div><span style='position:absolute;left:40px;top:0;background:#fd6'>New</span></div></main>";
    let other = "<main style='padding:16px'><div style='position:relative'><span>north bed</span><span style='position:absolute;left:0;top:0'>south end</span></div></main>";
    let squares = "<main style='padding:16px'><div style='display:flex'><span style='width:32px;height:32px;background:#135;color:#fff'>AL</span><span style='width:32px;height:32px;background:#153;color:#fff;margin-left:-20px;position:relative'>MW</span></div></main>";
    let planted = [
        ("/parked", parked.as_str()),
        ("/spill", spill.as_str()),
        ("/pulled", pulled),
        ("/badge", badge),
        ("/inner", inner),
        ("/cut", cut),
        ("/face", face),
        ("/other", other),
        ("/squares", squares),
    ];
    let lines = compared(&["390"], &planted)?.new_lines();
    for (route, _) in planted {
        let hit = |line: &String| line.starts_with(&format!("{route} at ")) && line.contains(words);
        assert!(lines.iter().any(hit), "{route}: {lines:?}");
    }
    let menu = "<div style='padding:16px'><div style='position:relative'><button aria-expanded=true>More</button><div style='position:absolute;top:44px;left:0;width:240px;background:#fff;border:1px solid #777'><button>Rename</button><button>Delete</button></div></div><p>the last bed was counted</p></div>";
    let stretched = "<div style='padding:16px'><div style='position:relative;width:300px'><a href=/a class=s>Open</a><p>the last bed was counted</p></div><style>.s::after { content: ''; position: absolute; inset: 0 }</style></div>";
    let sticky = format!(
        "<main style='padding:16px'><header style='position:sticky;top:0;height:40px;background:#eee'>Plots</header><div style='margin-top:-20px'><p>{WORDS}</p></div></main>"
    );
    let caption = "<div style='padding:16px'><div style='position:relative;width:300px'><div style='height:100px;background:#345'></div><p style='position:absolute;bottom:8px;left:8px;color:#fff'>north bed</p></div></div>";
    let floating = "<div style='padding:16px'><div style='position:relative'><span style='position:absolute;left:8px;top:10px;pointer-events:none'>name of the bed</span><input aria-label=name style='width:300px;height:44px;font-size:16px;background:#fff'></div></div>";
    let scrolled = format!(
        "<div style='padding:16px;width:300px'><div style='height:60px;overflow:auto'><p>{WORDS}</p><p>{WORDS}</p></div><p style='position:relative;background:#eee'>{WORDS}</p></div>"
    );
    // Text that its own box cuts, a link that covers its card, the two faces of a card, two layers of the
    // same stars and round pictures that overlap.
    let clamp = format!(
        "<div style='padding:16px;width:200px'><p style='display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden'>{WORDS}</p><p style='background:#eee'>{WORDS}</p></div>"
    );
    let short = format!(
        "<div style='padding:16px;width:200px'><p style='max-height:24px;overflow:hidden'>{WORDS}</p><p style='background:#eee'>north bed</p><ul style='padding:0'><li style='display:flex'><p style='width:120px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis'>{WORDS}</p><span style='background:#fff'>12 March</span></li></ul></div>"
    );
    let link = "<div style='padding:16px'><div style='position:relative;border:1px solid #777;padding:16px;width:300px'><h2>the north bed</h2><p>the last bed was counted</p><a href=/a class=t style='display:inline-block;background:#135;color:#fff;padding:12px 16px'>Open</a></div><style>.t::after { content: ''; position: absolute; inset: 0; z-index: 1 }</style></div>";
    let flip = "<div style='padding:16px'><div style='position:relative;width:300px;height:200px;transform-style:preserve-3d'><div style='position:absolute;inset:0;backface-visibility:hidden;background:#fff;transform:rotateY(180deg)'>the back of the card</div><div style='position:absolute;inset:0;backface-visibility:hidden;background:#fff'>the front of the card</div></div></div>";
    let stars = "<div style='padding:16px'><div style='position:relative;display:inline-block;color:#666'><span>★★★★★</span><span style='position:absolute;left:0;top:0;width:80%;overflow:hidden;white-space:nowrap;color:#a15c00'>★★★★★</span></div></div>";
    let round = "width:32px;height:32px;border-radius:50%;color:#fff;font-size:12px;display:flex;align-items:center;justify-content:center;position:relative";
    let faces = format!(
        "<div style='padding:16px'><div style='display:flex'><span style='{round};background:#135'>MW</span><span style='{round};background:#153;margin-left:-12px'>AL</span></div></div>"
    );
    // The menu comes last, with free room below it in which it opens.
    let near = joined(&[
        &clamp, &short, link, flip, stars, &faces, stretched, caption, &scrolled, floating, menu,
    ]);
    let near = format!("<main>{near}<div style='height:120px'></div></main>");
    let lines = compared(&["390"], &[("/near", &near), ("/sticky", &sticky)])?.new_lines();
    assert!(!lines.iter().any(|line| line.contains(words)), "{lines:?}");
    let is_wide = |line: &String| line.starts_with("/near ") && line.contains("px too wide");
    assert!(!lines.iter().any(is_wide), "{lines:?}");
    Ok(())
}

#[test]
fn text_that_stays_see_through_on_the_first_screen_is_new() -> Fine {
    let text = format!("<p>{WORDS}, and {WORDS}</p>");
    let stuck =
        format!("<main style='padding:16px'><p>beds</p><div style='opacity:0'>{text}</div></main>");
    assert_planted(&["390"], &[("/stuck", &stuck, "is still see-through")])?;
    let hover =
        "<main style='padding:16px'><p>bed</p><span style='opacity:0'>edit this bed</span></main>";
    let slides = format!(
        "<main style='padding:16px;display:grid'><div style='grid-area:1/1'>{text}</div><div style='grid-area:1/1;opacity:0'>{text}</div></main>"
    );
    let hidden = format!(
        "<main style='padding:16px'><div aria-hidden=true style='opacity:0'>{text}</div><p>bed</p></main>"
    );
    let below = format!(
        "<main style='padding:16px'><p style='height:1200px'>bed</p><div style='opacity:0'>{text}</div></main>"
    );
    assert_clean(
        &["390"],
        &[
            ("/hover", hover),
            ("/slides", &slides),
            ("/hidden", &hidden),
            ("/below", &below),
        ],
    )
}

#[test]
fn an_open_menu_that_is_cut_off_is_new() -> Fine {
    let menu = |holder: &str, place: &str| {
        format!(
            "<main style='padding:16px'><div style='{holder}'><button aria-expanded=true aria-controls=m>More</button><div id=m role=menu style='{place};width:200px;background:#fff'><button role=menuitem>Rename</button><button role=menuitem>Delete</button></div></div></main>"
        )
    };
    let words = "is an open menu that is cut off";
    let boxed = menu(
        "position:relative;height:70px;overflow:hidden",
        "position:absolute;top:44px;left:0",
    );
    let low = menu("height:40px", "position:fixed;bottom:-20px;left:16px");
    assert_planted(
        &["390"],
        &[("/boxed", &boxed, words), ("/low", &low, words)],
    )?;
    let free = menu(
        "position:relative;height:70px",
        "position:absolute;top:44px;left:0",
    );
    let scrolls = menu(
        "position:relative;height:70px;overflow:auto",
        "position:absolute;top:44px;left:0",
    );
    let drawer = menu(
        "height:40px",
        "position:fixed;top:0;left:0;transform:translateX(-300px)",
    );
    let fixed = menu(
        "height:40px;overflow:hidden",
        "position:fixed;top:100px;left:16px",
    );
    assert_clean(
        &["390"],
        &[
            ("/free", &free),
            ("/scrolls", &scrolls),
            ("/drawer", &drawer),
            ("/fixed", &fixed),
        ],
    )
}

#[test]
fn a_block_of_text_that_touches_the_edge_of_the_page_is_new() -> Fine {
    let bare = format!("<main><p>{WORDS}</p></main>");
    assert_planted(
        &["390"],
        &[("/bare", &bare, "touches the edge of the page")],
    )?;
    let padded = format!("<main style='padding:0 16px'><p>{WORDS}</p></main>");
    let short = "<main><p>north bed</p></main>";
    let banner = format!("<main><p style='background:#eee;padding:8px 16px'>{WORDS}</p></main>");
    let strip = format!(
        "<main><div style='display:flex;overflow-x:auto'><p style='flex:none;width:240px'>{WORDS}</p><p style='flex:none;width:240px'>{WORDS}</p></div></main>"
    );
    assert_no_line(
        &["390"],
        &[
            ("/padded", &padded),
            ("/short", short),
            ("/banner", &banner),
            ("/strip", &strip),
        ],
        "touches the edge of the page",
    )
}

const PIXEL: &str =
    "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='40' height='40'/%3E";

#[test]
fn an_image_that_shows_nothing_is_new() -> Fine {
    let at = |image: &str| format!("<main style='padding:16px'>{image}</main>");
    let gone = at("<img alt=bed src=/gone.png width=40 height=40>");
    let empty = at("<img alt=bed src='' width=40 height=40>");
    let none = at("<img alt=bed width=40 height=40>");
    let lines = compared(
        &["390"],
        &[("/gone", &gone), ("/empty", &empty), ("/none", &none)],
    )?
    .new_lines();
    for route in ["/gone", "/empty", "/none"] {
        assert!(
            lines.iter().any(|line| line.starts_with(route)),
            "{route}: {lines:?}"
        );
    }
    let shown = format!("<img alt=bed src=\"{PIXEL}\">");
    let set = format!("<img alt=bed srcset=\"{PIXEL} 1x\">");
    let picture = format!("<picture><source srcset=\"{PIXEL}\"><img alt=bed></picture>");
    let waiting = "<img alt=bed hidden><p>bed</p>";
    let lazy = "<img alt=bed data-src=/bed.png width=40 height=40><img alt=desk data-original=/desk.png width=40 height=40><img alt=chair data-lazy=chair.webp width=40 height=40>";
    let near = at(&joined(&[&shown, &set, &picture, waiting, lazy]));
    assert_clean(&["390"], &[("/near", &near)])
}

/// The base shows the same button in full, so this is content that a change newly cuts.
#[test]
fn a_control_that_a_fixed_box_cuts_off_is_new() -> Fine {
    let card = |style: &str, more: &str| {
        format!(
            "<div style='{style}'><p style='height:80px'>order</p><button>Send</button></div>{more}"
        )
    };
    let page_of = |body: &str| format!("<main style='padding:16px'>{body}</main>");
    let cut = page_of(&card("height:100px;overflow:hidden", ""));
    assert_planted(
        &["390"],
        &[("/cut", &cut, "is cut off by a box that does not scroll")],
    )?;
    let fits = card("height:140px;overflow:hidden", "");
    let scrolls = card("height:100px;overflow:auto", "");
    let closed = card(
        "height:0;overflow:hidden",
        "<button aria-expanded=false>Details</button>",
    );
    let folded = card(
        "max-height:60px;overflow:hidden",
        "<button>Show more</button>",
    );
    let clamped = "<div style='padding:16px'><p style='display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden;width:200px'>one<br>two<br>three<br><a href=/a>four</a></p></div>";
    let parked = "<div style='padding:16px'><div style='height:200px;overflow:hidden;position:relative'><p>order</p><div style='position:absolute;bottom:0;left:0;transform:translateY(100%)'><button>Send</button></div></div></div>";
    let moved = "<div style='padding:16px'><div style='height:200px;overflow:hidden'><p>order</p><div style='translate:0 200px'><button>Send</button></div></div></div>";
    let ticker = "<main style='padding:16px'><div style='height:100px;overflow:hidden'><div style='animation:up 12s linear infinite'><a href=/a style='display:block;height:44px'>one</a><a href=/b style='display:block;height:44px'>two</a><a href=/c style='display:block;height:44px'>three</a><a href=/d style='display:block;height:44px'>four</a></div></div></main><style>@keyframes up { to { transform: translateY(-50%) } } @media (prefers-reduced-motion: reduce) { div { animation: none !important } }</style>";
    let crop = format!(
        "<div style='padding:16px'><div style='height:60px;overflow:hidden'><a href=/a><img alt=bed width=200 height=120 src=\"{PIXEL}\"></a></div></div>"
    );
    let near = page_of(&joined(&[
        &fits, &scrolls, &closed, &folded, &crop, clamped, parked, moved,
    ]));
    // The style of the ticker is global, so it stands on a page of its own.
    assert_clean(&["390"], &[("/near", &near), ("/ticker", ticker)])
}

/// A card that folds away. `head` is the header row, `script` what answers its clicks.
fn fold(head: &str, script: &str) -> String {
    format!(
        "<main style='padding:16px'><section><div id=row style='display:flex;justify-content:space-between'>{head}</div><div id=body><p style='padding:16px'>three beds</p></div></section></main><script>const t = document.getElementById('t'); const turn = () => {{ const open = t.getAttribute('aria-expanded') !== 'true'; t.setAttribute('aria-expanded', open); document.getElementById('body').hidden = !open; }}; {script}</script>"
    )
}

#[test]
fn a_fold_away_header_that_opens_only_from_its_small_button_is_new() -> Fine {
    let small =
        "<h2>Needs checking</h2><button id=t aria-expanded=true aria-label=Collapse>v</button>";
    let only = fold(small, "t.onclick = turn;");
    assert_planted(
        &["390"],
        &[("/only", &only, "opens only from its small button")],
    )?;
    let row = fold(small, "document.getElementById('row').onclick = turn;");
    let whole = fold(
        "<button id=t aria-expanded=true style='width:100%'><h2>Needs checking</h2></button>",
        "t.onclick = turn;",
    );
    // A menu beside a heading opens over the page and folds nothing away.
    let menu = fold(
        "<h2>Needs checking</h2><button id=t aria-expanded=false aria-label=More>v</button><span id=m hidden style='position:absolute'>Rename</span>",
        "t.onclick = () => { const open = t.getAttribute('aria-expanded') !== 'true'; t.setAttribute('aria-expanded', open); document.getElementById('m').hidden = !open; };",
    );
    let plain = fold("<h2>Needs checking</h2>", "");
    assert_clean(
        &["390"],
        &[
            ("/row", &row),
            ("/whole", &whole),
            ("/menu", &menu),
            ("/plain", &plain.replace("t.setAttribute", "void")),
        ],
    )
}

/// Designs that a person may dislike and that no measure can call wrong.
#[test]
fn matters_of_taste_have_no_finding() -> Fine {
    let nested = "<div style='padding:16px'><div style='border:1px solid #777;border-radius:12px;padding:16px'><p>north bed</p><div style='border:1px solid #777;border-radius:8px;padding:12px'>note of the week</div></div></div>";
    let corners = "<div style='padding:16px'><div style='border:1px solid #777;border-radius:16px;padding:6px'><div style='background:#dde;border-radius:14px;padding:12px'>tile</div></div></div>";
    let chosen = "<ul style='list-style:none;padding:0 16px'><li style='border-top:1px solid #777;display:flex;align-items:center;gap:8px'><input type=checkbox aria-label=north style='width:24px;height:24px'><button aria-pressed=true style='flex:1;border:0;background:#dde'>north bed</button></li><li style='border-top:1px solid #777;display:flex;align-items:center;gap:8px'><input type=checkbox aria-label=south style='width:24px;height:24px'><button style='flex:1;border:0;background:none'>south bed</button></li></ul>";
    let sizes = "<div style='display:flex;gap:16px;padding:16px'><a href=/a style='display:inline-block;padding:4px 16px;border-radius:8px;background:#135;color:#fff;font-size:12px'>Add</a><button style='height:44px;border-radius:12px;border:1px solid #777;background:none'>Skip</button></div>";
    // The whole row is the target of its short link.
    let stretched = "<ul style='list-style:none;padding:0 16px'><li style='position:relative;height:120px'><a class=s href=/a style='font-size:13px;line-height:23px'>north</a></li></ul><style>.s::after { content: ''; position: absolute; inset: 0 }</style>";
    let lists = "<div style='padding:16px'><ul style='list-style:none;padding:0'><li style='padding:12px'>north</li></ul><ul style='list-style:none;padding:0'><li style='padding:18px'>south</li></ul></div>";
    let gradient = "<div style='padding:16px'><h2 style='color:transparent;background:linear-gradient(90deg,#1e3a8a,#6d28d9);-webkit-background-clip:text;background-clip:text'>Grow <span>faster</span> today</h2></div>";
    let near = joined(&[gradient, nested, corners, chosen, sizes, stretched, lists]);
    let near = format!("<main>{near}</main>");
    assert_clean(&["390", "1280"], &[("/near", &near)])
}

/// A card form of another site: its text is pale and small, it animates its height and one of its requests never ends.
#[test]
fn a_frame_of_another_site_is_not_judged_and_does_not_stop_the_measure() -> Fine {
    let form = page(
        "<style>@keyframes grow { from { height: 10px } to { height: 60px } }</style><p style='color:#ccc'>card number of the person who pays for this order today</p><input aria-label=card style='font-size:12px'><div style='animation: grow 1s infinite alternate !important;border:1px solid #777'>x</div><script>fetch('/hang')</script>",
    );
    let other = serve(move |path| match path {
        "/pay" => Reply::ok(&form),
        "/hang" => {
            std::thread::sleep(std::time::Duration::from_secs(120));
            Reply::none()
        }
        _ => Reply::none(),
    })?
    .replace("127.0.0.1", "localhost");
    let pay = format!(
        "<main style='padding:16px'><h1>Pay</h1><iframe title=card src='{other}/pay' style='width:300px;height:220px;border:0'></iframe></main>"
    );
    let head = app(vec![("/pay", page(&pay))])?;
    let base = app(vec![(
        "/pay",
        page("<p style='padding:16px'><a href=/orders>old</a></p>"),
    )])?;
    let browser = browser()?;
    let mut words = vec![
        "--base", &base, "--head", &head, "--width", "390", "--route", "/pay",
    ];
    words.extend(browser.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    assert_eq!(outcome.measured, 2);
    Ok(())
}

/// The page script on a page of bordered boxes must cost about four times as much on four times the elements.
#[test]
fn the_measure_time_grows_in_line_with_the_page() -> Fine {
    let boxes = |count: usize| {
        let row = "<div style='border:1px solid #777;width:300px;height:100px'><h3 style='margin:0'>Bed</h3><a href=/a>open</a></div>";
        page(&format!(
            "<main style='display:flex;flex-wrap:wrap'>{}</main>",
            row.repeat(count)
        ))
    };
    let origin = app(vec![("/small", boxes(200)), ("/large", boxes(800))])?;
    let value = |script: &str| format!("({})", script.trim_end().trim_end_matches(';'));
    let script = include_str!("../src/screen_page.js")
        .replace("LAYOUT", &value(include_str!("../src/screen_layout.js")))
        .replace("MORE_RULES", &value(include_str!("../src/screen_boxes.js")))
        .replace("IS_LISTED", "false")
        .replace("TARGETS", "null");
    let timed = format!(
        "(async () => {{ const times = []; for (let take = 0; take < 3; take += 1) {{ const start = performance.now(); await {script}; times.push(performance.now() - start); }} return `ms=${{Math.round(Math.min(...times))}};`; }})()"
    );
    let sockets = std::env::temp_dir().join(format!("hs-scale-{}", std::process::id()));
    std::fs::create_dir_all(&sockets)?;
    let tool = tool()?;
    let browser = browser()?;
    let call = |words: &[&str], input: &str| -> Result<String, Box<dyn std::error::Error>> {
        let mut command = std::process::Command::new(&tool);
        command.env("AGENT_BROWSER_SOCKET_DIR", &sockets);
        command.env("XDG_DATA_HOME", sockets.join("data"));
        if let [_, program] = browser.as_slice() {
            command.args(["--executable-path", program]);
        }
        let mut child = command
            .args(["--session", "scale", "--json"])
            .args(words)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        std::io::Write::write_all(&mut child.stdin.take().ok_or("no input")?, input.as_bytes())?;
        let mut text = String::new();
        std::io::Read::read_to_string(&mut child.stdout.take().ok_or("no output")?, &mut text)?;
        child.wait()?;
        Ok(text)
    };
    let time = |route: &str| -> Result<f64, Box<dyn std::error::Error>> {
        call(&["open", &format!("{origin}{route}")], "")?;
        let answer = call(&["eval", "--stdin"], &timed)?;
        let told = answer
            .split_once("ms=")
            .and_then(|(_, rest)| rest.split_once(';'));
        Ok(told.ok_or_else(|| answer.clone())?.0.parse()?)
    };
    // The pages take turns, so that a busy moment of the machine does not fall on one of them alone.
    // A slow machine gets more turns: they lower noise, and never the growth itself.
    let fits = |(small, large): (f64, f64)| large < small * 7.0;
    let times = (0..9).try_fold((f64::MAX, f64::MAX), |best, turn| {
        if turn >= 3 && fits(best) {
            return Ok(best);
        }
        Ok::<_, Box<dyn std::error::Error>>((
            best.0.min(time("/small")?),
            best.1.min(time("/large")?),
        ))
    });
    call(&["close"], "")?;
    std::fs::remove_dir_all(&sockets)?;
    let best = times?;
    assert!(fits(best), "small and large page in ms: {best:?}");
    Ok(())
}

/// The base shows the button in full. A taller block above it in the head cuts it off.
#[test]
fn content_that_the_change_newly_cuts_off_is_new_and_a_cut_of_the_base_is_not() -> Fine {
    let card = |text: u32| {
        page(&format!(
            "<main style='padding:16px'><div style='height:200px;overflow:hidden'><p style='height:{text}px'>order</p><button>Send</button></div></main>"
        ))
    };
    let base = app(vec![("/worse", card(80)), ("/old", card(190))])?;
    let head = app(vec![("/worse", card(190)), ("/old", card(190))])?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(["--route", "/worse", "--route", "/old"]);
    words.extend(browser.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("is cut off by a box that does not scroll")),
        "{lines:?}"
    );
    assert!(
        lines.iter().all(|line| line.starts_with("/worse at ")),
        "{lines:?}"
    );
    Ok(())
}

/// The computed black ends in a zero, as a clear colour does.
#[test]
fn content_against_a_black_divider_is_new() -> Fine {
    let card = "<div style='margin:16px;width:400px;height:90px;border:1px solid #000'><p style='padding:30px 0 0'>title of the card</p></div>";
    assert_planted(
        &["1280"],
        &[("/card", card, "stands within 4 px of a drawn border")],
    )
}

/// Chrome lists custom properties in the order in which they came, where two share a place in its
/// table. So each load of this app sets them in the other order.
#[test]
fn a_page_with_css_variables_is_the_same_at_each_load() -> Fine {
    let loads = std::sync::atomic::AtomicUsize::new(0);
    let head = serve(move |path| {
        if path != "/" {
            return Reply::none();
        }
        let load = loads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut names: Vec<String> = (0..600).map(|at| format!("--leaf-{at}:{at}px;")).collect();
        if load % 2 == 1 {
            names.reverse();
        }
        Reply::ok(&page(&format!(
            "<style>:root{{{}}}</style><main style='padding:16px'><button id=b>Show</button><p id=p hidden>oak and pine</p></main><script>b.onclick=()=>{{p.hidden=false}}</script>",
            names.concat()
        )))
    })?;
    let base = app(vec![("/", page("<p style='padding:16px'>old</p>"))])?;
    let browser = browser()?;
    let mut words = vec![
        "--base", &base, "--head", &head, "--width", "390", "--route", "/",
    ];
    words.extend(["--state", "shown", "--click", "#b"]);
    words.extend(browser.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    Ok(())
}
/// Both apps serve the same documents, and each take is made two times because the digests are given.
fn twice(
    pages: &[(&'static str, &str)],
    more: &[&str],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let documents = || pages.iter().map(|one| (one.0, page(one.1))).collect();
    let base = app(documents())?;
    let head = app(documents())?;
    let browser = browser()?;
    let (one, two) = ("a".repeat(64), "b".repeat(64));
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(["--base-digest", &one, "--head-digest", &two]);
    words.extend(browser.iter().map(String::as_str));
    words.extend(pages.iter().flat_map(|one| ["--route", one.0]));
    words.extend(more);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

/// More faults than the audit lists, so that it reads the page again part by part.
fn many_pale_words(script: &str) -> String {
    let pale: String = (0..4)
        .map(|section| {
            let words: String = (0..12)
                .map(|at| format!("<p style='color:#999'>grey word {section}.{at}</p>"))
                .collect();
            format!("<section>{words}</section>")
        })
        .collect();
    format!(
        "<main style='padding:16px'>{pale}<p id=turn>steady</p></main><script>{script}</script>"
    )
}

#[test]
fn a_page_that_a_timer_changes_is_measured_at_one_moment() -> Fine {
    let late = many_pale_words("setTimeout(() => { turn.style.color = '#999' }, 3000)");
    let turning = many_pale_words(
        "let at = 0; setInterval(() => { at += 1; turn.textContent = ['oak', 'pine'][at % 2]; turn.style.color = at % 2 ? '#999' : '#111' }, 1300)",
    );
    let chain = many_pale_words(
        "const next = () => { turn.textContent += '.'; setTimeout(next, 400) }; setTimeout(next, 400)",
    );
    let frames = many_pale_words(
        "let at = 0; const next = () => { at += 1; turn.textContent = 'frame ' + at; requestAnimationFrame(next) }; requestAnimationFrame(next)",
    );
    let outcome = twice(
        &[
            ("/late", &late),
            ("/turning", &turning),
            ("/chain", &chain),
            ("/frames", &frames),
        ],
        &[],
    )?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    Ok(())
}

/// Words that the audit cannot decide, on a surface that is given.
fn words_on(style: &str, colour: &str) -> String {
    format!(
        "<style>main {{ padding: 24px; position: relative; z-index: 0 }} a {{ position: relative; display: block; padding: 12px 0; color: {colour}; text-decoration: none }} {style}</style><main><a href=/oak>Oak of the north</a></main>"
    )
}

/// The page of a Flutter app: a canvas shows it, and a layer that its filter makes clear names it for a screen reader.
fn canvas_with_names(layer: &str) -> String {
    format!(
        "<style>flt-semantics, h2, input {{ position: absolute; margin: 0; box-sizing: border-box }}</style><canvas width=390 height=700 style='display:block'></canvas><script>const pen = document.querySelector('canvas').getContext('2d'); pen.font = '18px sans-serif'; pen.fillText('Your orders', 16, 40)</script><flt-semantics style='left:0;top:0;width:390px;height:700px;filter:opacity(0%);color:rgba(0,0,0,0)'>{layer}</flt-semantics>"
    )
}

const NAMES: &str = "<h2 style='left:16px;top:14px;width:113px;height:28px;font-size:10px;overflow:hidden'>Your orders</h2><flt-semantics role=button tabindex=0 style='left:16px;top:80px;width:48px;height:48px;overflow:hidden'>Remove this order</flt-semantics><flt-semantics style='left:16px;top:160px;width:358px;height:26px'><span style='display:inline-block;white-space:nowrap'>The second parcel waits at the post office of the town until Friday</span></flt-semantics>";

#[test]
fn the_unseen_names_of_a_page_on_a_canvas_have_no_size_or_width() -> Fine {
    let field = "<input aria-label='Order number' style='left:16px;top:220px;width:358px;height:48px;font-size:13px'>";
    let good = canvas_with_names(&format!("{NAMES}{field}"));
    let back = "<flt-semantics role=button tabindex=0 style='left:300px;top:80px;width:48px;height:48px;overflow:hidden'>Back</flt-semantics>";
    let one = canvas_with_names(&format!("{NAMES}{back}"));
    assert_clean(&["390"], &[("/orders/7", &one)])?;
    let outcome = compared(&["390"], &[("/orders", &good)])?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    assert_eq!(
        outcome.told_lines(),
        ["contrast not checked for 3 texts at /orders at 390 px"]
    );
    // On any other page a part that a filter makes clear can still make the page scroll sideways.
    let wide = "<p>Your orders</p><div style='filter:opacity(0);width:900px;height:40px'></div>";
    assert_planted(&["390"], &[("/wide", wide, "px too wide")])?;
    // What a screen reader and a finger meet is still judged.
    let bare = "<input style='left:16px;top:220px;width:358px;height:48px'>";
    let small = "<flt-semantics role=button tabindex=0 aria-label=Edit style='left:200px;top:80px;width:12px;height:12px'></flt-semantics><flt-semantics role=button tabindex=0 aria-label=Add style='left:212px;top:80px;width:12px;height:12px'></flt-semantics>";
    assert_planted(
        &["390"],
        &[
            (
                "/bare",
                &canvas_with_names(&format!("{NAMES}{bare}")),
                "accessibility rule label",
            ),
            (
                "/small",
                &canvas_with_names(&format!("{NAMES}{small}")),
                "24 px",
            ),
        ],
    )
}

#[test]
fn a_contrast_that_the_audit_cannot_decide_is_computed_where_code_can() -> Fine {
    let dark = words_on("main { background: linear-gradient(#111, #222) }", "#fff");
    let parked = words_on(
        "a::before { content: ''; position: absolute; inset: 0; z-index: -1; background: #fc0; transform: scaleY(0) }",
        "#111",
    );
    let beside = words_on(
        "a { padding-left: 16px !important } a::before { content: ''; position: absolute; left: 0; top: 0; width: 4px; height: 100%; background: #111 }",
        "#111",
    );
    assert_clean(
        &["390"],
        &[("/dark", &dark), ("/parked", &parked), ("/beside", &beside)],
    )?;
    let pale = words_on("main { background: linear-gradient(#fff, #ddd) }", "#999");
    let under = words_on(
        "a::before { content: ''; position: absolute; inset: 0; z-index: -1; background: #fff }",
        "#999",
    );
    assert_planted(
        &["390"],
        &[
            ("/pale", &pale, "has a contrast of 2."),
            ("/under", &under, "has a contrast of 2."),
        ],
    )?;
    let photo = words_on(
        "main { background: url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='40' height='40'%3E%3Crect width='40' height='40' fill='%23246'/%3E%3C/svg%3E\") }",
        "#fff",
    );
    let outcome = compared(&["390", "1280"], &[("/photo", &photo), ("/more", &photo)])?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    assert_eq!(
        outcome.told_lines(),
        ["contrast not checked for 2 texts at /more at 390, 1280 px; /photo at 390, 1280 px"]
    );
    Ok(())
}

#[test]
fn the_way_to_an_element_with_the_id_undefined_names_its_place() -> Fine {
    let wide = "<main style='padding:16px'><p>one</p><div id=undefined style='width:3000px;white-space:nowrap'>one very wide row of words</div></main>";
    let lines = compared(&["1280"], &[("/wide", wide)])?.new_lines();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("find it with body > main:nth-child(1) > div:nth-child(2)"),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn one_fault_is_one_line_that_lists_its_widths() -> Fine {
    let wide = "<main style='padding:16px'><div style='width:3000px;white-space:nowrap'>one very wide row of words</div></main>";
    let long = format!(
        "<main style='padding:16px'><p>{}</p></main>",
        [WORDS; 6].join(" ")
    );
    let lines = compared(&["390", "768", "1280"], &[("/wide", wide)])?.new_lines();
    let wides: Vec<&String> = lines
        .iter()
        .filter(|line| line.starts_with("/wide "))
        .collect();
    assert_eq!(wides.len(), 1, "{lines:?}");
    assert!(
        wides[0].starts_with("/wide at 390, 768, 1280 px, "),
        "{wides:?}"
    );
    let longs = compared(&["1440", "1920"], &[("/long", &long)])?.new_lines();
    assert_eq!(longs.len(), 1, "{longs:?}");
    assert!(
        longs[0].starts_with("/long at 1440, 1920 px, "),
        "{longs:?}"
    );
    assert!(
        longs[0].contains("find it with body > main:nth-child(1) > p:nth-child(1)"),
        "{longs:?}"
    );
    Ok(())
}

/// A card of 300 px with what a heading, a strip or a link puts past its box.
fn card(body: &str) -> String {
    format!("<main style='padding:24px'><div style='width:300px'>{body}</div></main>")
}

#[test]
fn what_runs_past_a_box_and_hides_nothing_is_no_overflow() -> Fine {
    let strip = "<style>.strip{overflow:hidden}ul{display:flex;gap:64px;width:max-content;list-style:none;margin:0;padding:0;animation:drift 20s linear infinite}a{display:block;padding:12px;white-space:nowrap}@keyframes drift{to{transform:translateX(-50%)}}</style><main style='padding:24px'><div class=strip><ul><li><a href=/oak>Oak of the north</a></li><li><a href=/pine>Pine of the south</a></li><li><a href=/elm>Elm of the east</a></li><li><a href=/fir>Fir of the west</a></li></ul></div></main>";
    let clipped = "<main style='padding:24px'><div style='overflow:hidden;position:relative;height:200px'><p>Oak</p><span style='position:absolute;right:12px;top:40px;font-size:160px;line-height:1;white-space:nowrap;clip-path:inset(50%)'>Oakwood</span></div></main>";
    let skip = "<a href='#trees' style='position:absolute;width:1px;height:1px;margin:-1px;padding:8px 16px;overflow:hidden;clip-path:inset(50%);white-space:nowrap'>Skip to the trees</a><main><h1 id=trees style='margin:24px'>Trees</h1></main>";
    let until_focus = "<style>.skip{position:absolute;left:-20px;top:8px;padding:12px;display:block}.skip:focus{left:8px}</style><a class=skip href='#trees'>Skip to the trees</a><main><h1 id=trees style='margin:80px 24px'>Trees</h1></main>";
    let free = card(
        "<h2 style='font-size:40px;white-space:nowrap;width:120px'>Tall oakwood</h2><p>Words below.</p>",
    );
    let ringed = card(
        "<style>.day{position:relative;width:48px;height:48px;border:0;background:none}.day::after{content:'';position:absolute;inset:-6px;border:2px solid transparent}</style><button class=day>1</button>",
    );
    assert_clean(
        &["390"],
        &[
            ("/ringed", &ringed),
            ("/strip", strip),
            ("/clipped", clipped),
            ("/skip", skip),
            ("/focus", until_focus),
            ("/free", &free),
        ],
    )?;
    let name = card(
        "<div style='overflow:hidden;width:120px'><p style='white-space:nowrap'>Rowan of the northern hills</p></div>",
    );
    let neighbour = card(
        "<div style='display:flex'><p style='width:120px;white-space:nowrap'>Rowan of the northern hills</p><p>12 trees</p></div>",
    );
    let inline = card(
        "<div style='display:flex'><p style='width:120px;white-space:nowrap'>Rowan <b>of the northern hills</b></p><p>12 trees</p></div>",
    );
    let pages = [
        ("/name", &*name),
        ("/neighbour", &neighbour),
        ("/inline", &inline),
    ];
    let lines = compared(&["390"], &pages)?.new_lines();
    for route in ["/name ", "/neighbour ", "/inline "] {
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with(route) && line.contains("too wide")),
            "{route}: {lines:?}"
        );
    }
    Ok(())
}

#[test]
fn text_that_is_scrolled_out_of_a_row_is_not_flush_with_a_border() -> Fine {
    let row = "<main style='padding:24px'><div style='border:1px solid #888;padding:16px;width:260px'><div style='display:flex;gap:16px;overflow-x:auto'><span style='flex:0 0 158px;white-space:nowrap'>Oak</span><span style='flex:0 0 100px;text-align:right;white-space:nowrap'>Pine tree</span></div><p>Words in the card</p></div></main>";
    // A pane that scrolls ends at the lower border of its card and shows half of a line there.
    let pane = "<main style='padding:24px'><div style='border:1px solid #888;width:300px;height:200px;overflow:hidden'><div style='height:200px;overflow-y:auto;padding:0 16px'><p style='height:178px;padding-top:12px'>Oak</p><p>Pine of the south</p><p style='height:200px'>Elm</p></div></div></main>";
    assert_no_line(&["390"], &[("/row", row), ("/pane", pane)], "drawn border")
}

#[test]
fn a_prefetch_of_the_router_and_a_missing_icon_are_no_data_requests() -> Fine {
    let asking = |ask: &str| {
        format!(
            "<main style='padding:16px'><p id=p>Trees</p></main><script>(async () => {{ for (let at = 0; at < 5; at += 1) await fetch({ask}); }})()</script>"
        )
    };
    let query = asking("'/next?_rsc=' + at");
    let purpose = asking("'/next' + at, {headers: {purpose: 'prefetch'}}");
    let router = asking("'/next' + at, {headers: {'Next-Router-Prefetch': '1'}}");
    let outcome = compared(
        &["390"],
        &[
            ("/query", &query),
            ("/purpose", &purpose),
            ("/router", &router),
        ],
    )?;
    let told = outcome.told_lines();
    assert!(
        !told.iter().any(|line| line.contains("loading views")),
        "{told:?}"
    );
    let icon = "<link rel=icon href='/leaf.ico'><main style='padding:16px'><p>Trees</p></main>";
    let lines = compared(&["390"], &[("/icon", icon)])?.new_lines();
    assert!(
        !lines.iter().any(|line| line.contains("request for data")),
        "{lines:?}"
    );
    Ok(())
}

/// A window over the page. `top` is its distance from the top of the screen.
fn window(role: &str, top: u32, inside: &str) -> String {
    format!(
        "<div role={role} aria-modal=true aria-label='Window {top}' style='position:fixed;left:16px;right:16px;top:{top}px;max-height:500px;overflow-y:auto;padding:16px;background:#fff;border:1px solid #777'>{inside}</div>"
    )
}

const SAVE: &str = "<button style='background:#114;color:#fff;border:0'>Save</button>";
const CLOSE: &str = "<button style='background:none;border:0'>Not now</button>";

#[test]
fn two_open_windows_are_new_and_a_question_over_a_window_is_not() -> Fine {
    let first = window("dialog", 40, "<p>Order 7</p>");
    let second = window("dialog", 300, "<p>Pick a day</p>");
    let both = format!("{first}{second}");
    let native = "<dialog id=a>one</dialog><dialog id=b>two</dialog><script>a.showModal();b.showModal()</script>";
    let words = "is one of 2 windows that are open at once";
    assert_planted(
        &["1280"],
        &[("/both", &both, words), ("/native", native, words)],
    )?;
    let asked = format!(
        "{first}{}",
        window("alertdialog", 300, "<p>Discard the changes?</p>")
    );
    let nested = "<dialog id=a style='padding:0;border:0'><div role=dialog aria-modal=true aria-label=Order><p style='padding:16px'>one</p></div></dialog><script>a.showModal()</script>";
    let closed = format!("{first}<dialog>two</dialog><div hidden>{second}</div>");
    let beside = format!("{first}<div role=dialog aria-label=Chat style='padding:16px'>chat</div>");
    // A sheet and a drawer that are moved out, and a full-screen dialog that holds its panel.
    let sheet = "<div role=dialog aria-modal=true aria-label=Filters inert style='position:fixed;left:0;right:0;bottom:0;background:#fff;transform:translateY(100%)'><p>filters</p></div>";
    let drawer = "<div role=dialog aria-modal=true aria-label=Menu style='position:fixed;top:0;bottom:0;left:0;width:280px;background:#fff;transform:translateX(-100%)'><p>menu</p></div>";
    let parked = format!("{first}{sheet}{drawer}");
    let full = "<dialog id=a style='border:0;padding:0;width:100%;height:100%;max-width:none;max-height:none'><div role=dialog aria-modal=true aria-label=Order style='margin:100px;border:1px solid #777'><p style='padding:16px'>one</p></div></dialog><script>a.showModal()</script>";
    let rows = [
        ("/asked", asked.as_str()),
        ("/nested", nested),
        ("/closed", &closed),
        ("/beside", &beside),
        ("/parked", &parked),
        ("/full", full),
    ];
    assert_no_line(&["1280"], &rows, "windows that are open")
}

#[test]
fn a_main_button_of_a_window_below_the_first_view_of_a_phone_is_new() -> Fine {
    let long = "<div style='height:900px'>a long form</div>";
    let words = "is the main button of a window and lies";
    let low = window("dialog", 40, &format!("{long}{CLOSE}{SAVE}"));
    let submit = window(
        "dialog",
        40,
        &format!("{long}{CLOSE}<button type=submit style='background:none'>Send</button>"),
    );
    let off = format!(
        "<div role=dialog aria-modal=true aria-label=Pay style='position:fixed;left:0;right:0;top:0;background:#fff'>{long}{SAVE}</div>"
    );
    let typeless = window(
        "dialog",
        40,
        &format!(
            "<form>{long}<button type=button style='background:#ddd;border:0'>Cancel</button><button style='background:#114;color:#fff;border:0'>Send</button></form>"
        ),
    );
    // Both buttons are past the end of the window, though not past the end of the screen.
    let pair = window(
        "dialog",
        40,
        &format!("<div style='height:520px'>a form</div>{CLOSE}{SAVE}"),
    );
    let added = window(
        "dialog",
        40,
        &format!(
            "<form>{long}<button style='background:none'>Add a line</button><button type=submit style='background:none'>Send</button></form>"
        ),
    );
    let rows = [
        ("/low", low.as_str()),
        ("/submit", &submit),
        ("/off", &off),
        ("/typeless", &typeless),
        ("/pair", &pair),
        ("/added", &added),
    ];
    let lines = compared(&["390"], &rows)?.new_lines();
    for (route, _) in rows {
        let is_told = |line: &&String| line.starts_with(route) && line.contains(words);
        assert_eq!(lines.iter().filter(is_told).count(), 1, "{lines:?}");
    }
    let foot = format!("<div style='position:sticky;bottom:0;background:#fff'>{SAVE}</div>");
    let sticky = window("dialog", 40, &format!("{long}{foot}"));
    let short = window("dialog", 40, &format!("<p>one line</p>{CLOSE}{SAVE}"));
    let two = window("dialog", 40, &format!("{long}{SAVE}{SAVE}"));
    let page = format!("{long}{SAVE}");
    // A chosen row is no main button, and a tonal button in a long form is none while the actions stay in view.
    let chosen = window(
        "dialog",
        40,
        &format!("{long}<button aria-pressed=true style='background:#dde;border:0'>Welsh</button>"),
    );
    let tonal = format!(
        "<div role=dialog aria-modal=true aria-label=Person style='position:fixed;inset:16px;display:flex;flex-direction:column;background:#fff'><div style='flex:1;overflow-y:auto'>{long}<button type=button style='background:#dde;border:0'>Add a picture</button></div><div>{CLOSE}{CLOSE}</div></div>"
    );
    let fine = [
        ("/sticky", sticky.as_str()),
        ("/short", &short),
        ("/two", &two),
        ("/page", &page),
        ("/chosen", &chosen),
        ("/tonal", &tonal),
    ];
    assert_no_line(&["390"], &fine, words)?;
    assert_no_line(&["1280"], &[("/low", low.as_str())], words)
}

/// The base shows none of these, so each would be a new fault.
#[test]
fn a_parked_drawer_and_the_next_slide_of_a_carousel_are_not_too_wide() -> Fine {
    let slide = "<div style='flex:0 0 80%;border:1px solid #777;padding:16px'>a happy word of a customer</div>";
    let track = |moved: &str| {
        format!(
            "<main style='padding:16px'><div style='overflow:hidden'><div style='display:flex;gap:16px;{moved}'>{slide}{slide}{slide}</div></div></main>"
        )
    };
    let carousel = track("transform:translateX(0px)");
    let drawer = "<main style='padding:16px'><p>beds</p></main><aside style='position:fixed;top:0;right:0;bottom:0;width:300px;transform:translateX(100%);padding:16px'>Your cart <a href=/cart>Open cart</a></aside>";
    assert_clean(&["390"], &[("/carousel", &carousel), ("/drawer", drawer)])?;
    let still = track("");
    let out = drawer.replace("translateX(100%)", "translateX(50%)");
    assert_planted(
        &["390"],
        &[
            ("/still", &still, "px too wide"),
            ("/out", &out, "px too wide"),
        ],
    )
}

/// Pages in the form that real apps have, each refused once by a rule of the layout.
#[test]
fn usual_pages_that_a_layout_rule_could_take_for_a_fault_are_clean() -> Fine {
    let words = "The north bed was dug over in March and the first beans went in two weeks later, after the last frost.";
    let text = format!("<p style='max-width:640px'>{words}</p>");
    let terms = format!(
        "<div style='padding:16px'><div tabindex=0 role=region aria-label=Terms style='height:80px;overflow-y:auto'>{}</div></div>",
        format!("<p>{words} {words}</p>").repeat(4)
    );
    let links = "<a href=/>Home</a> <a href=/s style='margin-left:24px'>Seeds</a> <a href=/t style='margin-left:24px'>Tools</a> <a href=/p style='margin-left:24px'>Prices</a> <a href=/c style='margin-left:24px'>Contact</a>";
    let nav = format!(
        "<header style='padding:16px 24px'><nav>{links}</nav></header><main style='padding:16px'>{text}</main>"
    );
    let hero = format!(
        "<section style='color:#fff;padding:32px 16px;background:linear-gradient(90deg,#1e3a8a 0 60%,#dbeafe 100%)'><p style='width:40%'>{words}</p></section>"
    );
    let dark = format!(
        "<style>:root {{ color-scheme: dark }} body {{ background: none }}</style><main style='padding:16px;color:#fff'>{text}</main>"
    );
    let line = "<div style='padding:16px;max-width:300px'><p>Run <code style='border:1px solid #777'>hard-eng screen with each of the words that the text below this line explains</code> first.</p></div>";
    let more = "<div style='padding:16px'><div style='height:60px;overflow:hidden'><p>one</p><p><a href=/plan>Zum Plan</a></p><p>drei</p></div><button>Weiterlesen</button></div>";
    let part = format!(
        "<section style='height:300px;margin:16px;opacity:0;transition:opacity .2s'><h2>A year</h2><p>{words}</p></section>"
    );
    let reveal = format!(
        "<main>{}</main><script>const seen = new IntersectionObserver((all) => all.forEach((one) => {{ if (one.isIntersecting) one.target.style.opacity = 1; }}), {{ threshold: 0.6 }}); document.querySelectorAll('section').forEach((one) => seen.observe(one));</script>",
        part.repeat(8)
    );
    let near = format!("<main>{}</main>", joined(&[&terms, line, more]));
    assert_clean(
        &["390", "1280"],
        &[
            ("/near", &near),
            ("/hero", &hero),
            ("/nav", &nav),
            ("/dark", &dark),
            ("/reveal", &reveal),
        ],
    )
}

/// A click can write to the server, so a fold-away is read and never pressed.
#[test]
fn a_page_with_no_step_is_never_clicked() -> Fine {
    let writes = Arc::new(AtomicUsize::new(0));
    let card = page(
        "<main style='padding:16px'><section onclick=\"fetch('/done')\"><div style='display:flex;justify-content:space-between'><h2>Beds</h2><button aria-expanded=true aria-label=Fold onclick=\"fetch('/save')\">v</button></div><p>three beds</p></section></main>",
    );
    let count = Arc::clone(&writes);
    let head = serve(move |path| match path {
        "/a" => Reply::ok(&card),
        _ => {
            count.fetch_add(1, Ordering::SeqCst);
            Reply::none()
        }
    })?;
    let base = app(vec![("/a", page("<p>old</p>"))])?;
    let own = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--route", "/a"];
    words.extend(own.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(writes.load(Ordering::SeqCst), 0);
    Ok(())
}

/// #2038
#[test]
fn a_heading_or_main_button_that_an_intro_holds_back_is_new() -> Fine {
    let intro = "<style>@keyframes in{from{opacity:0}}@keyframes wait{0%,80%{visibility:hidden}}@keyframes pulse{50%{opacity:.6}}</style>";
    let shown = |style: &str, inside: &str| {
        format!("{intro}<main style='padding:16px'><div style='{style}'>{inside}</div></main>")
    };
    let title = "<h1>Fresh bread</h1>";
    let button = "<button style='height:44px;font-size:16px'>Order</button>";
    let hero = shown("animation:in 1s 4s backwards", title);
    let action = shown("animation:wait 5s", button);
    let soon = shown("animation:in 1s .3s backwards", title);
    let pulse = shown("", button).replace("height:44px", "animation:pulse 2s infinite;height:44px");
    let toast = shown("", title) + "<p style='animation:in 1s 4s backwards'>Saved</p>";
    let slide = shown("animation:pulse 1s 4s", title);
    assert_planted(
        &["1280"],
        &[
            ("/hero", &hero, "appears only after"),
            ("/action", &action, "appears only after"),
        ],
    )?;
    assert_no_line(
        &["1280"],
        &[
            ("/soon", &soon),
            ("/pulse", &pulse),
            ("/toast", &toast),
            ("/slide", &slide),
        ],
        "appears only after",
    )
}

/// The verdict reads the animation's own time, so neither a late sheet nor a slow image changes it.
#[test]
fn an_intro_is_judged_by_its_own_time_and_not_by_when_the_page_loads() -> Fine {
    let held = |image: &str| {
        format!(
            "<style>@keyframes in{{from{{opacity:0}}}}</style><main style='padding:16px'><h1 style='animation:in 1s 4s backwards'>Fresh bread</h1><img src='/{image}.svg' alt='' width='10' height='10'></main>"
        )
    };
    let styled = |sheet: &str| {
        format!(
            "<link rel=stylesheet href='/{sheet}.css'><main style='padding:16px'><h1>Fresh bread</h1></main>"
        )
    };
    // A script after the parser starts each of these intros, and no event tells of it.
    let scripted = |image: &str, start: &str| {
        format!(
            "<main style='padding:16px'><h1>Fresh bread</h1><img src='/{image}.svg' alt='' width='10' height='10'></main><script type=module>const title = document.querySelector('h1'); const frames = [{{opacity:0}},{{opacity:1}}]; const time = {{duration:1000,delay:4000,fill:'backwards'}}; {start}</script>"
        )
    };
    let animate = "title.animate(frames, time)";
    let built = "new Animation(new KeyframeEffect(title, frames, time)).play()";
    let (late_script, soon_script) = (scripted("late", animate), scripted("now", animate));
    let (late_built, soon_built) = (scripted("late", built), scripted("now", built));
    let (late, soon) = (held("late"), held("now"));
    let (late_sheet, soon_sheet) = (styled("late"), styled("now"));
    let plain = "<main style='padding:16px'><h1>Fresh bread</h1></main>";
    // An intro that the page cancels after it was read holds nothing back.
    let cancelled = |cancel: &str| {
        format!(
            "<style>@keyframes in{{from{{opacity:0}}}}h1{{animation:in 1s 4s backwards}}.ready h1{{animation:none}}</style><script>addEventListener('DOMContentLoaded',()=>{cancel})</script>{plain}"
        )
    };
    let by_class = cancelled("document.documentElement.classList.add('ready')");
    let by_call = cancelled("document.querySelector('h1').getAnimations()[0].cancel()");
    let lines = compared_with(
        &["1280"],
        &[
            ("/slow-base", &late),
            ("/new", plain),
            ("/late-sheet", &soon_sheet),
            ("/twice", &late_sheet),
            ("/script", &late_script),
            ("/built", &late_built),
            ("/class", plain),
            ("/call", plain),
        ],
        &[
            ("/slow-base", &soon),
            ("/new", &late),
            ("/late-sheet", &late_sheet),
            ("/twice", &late_sheet),
            ("/script", &soon_script),
            ("/built", &soon_built),
            ("/class", &by_class),
            ("/call", &by_call),
        ],
    )?
    .new_lines();
    assert!(
        matches!(&lines[..], [one] if one.starts_with("/new at ") && one.contains("appears only after 4000 ms")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn an_intro_that_plays_backwards_from_a_shown_heading_holds_nothing_back() -> Fine {
    let page = |style: &str| {
        format!(
            "<style>@keyframes in{{from{{opacity:0}}}}@keyframes out{{to{{opacity:0}}}}</style><main style='padding:16px'><h1 style='animation:{style}'>Fresh bread</h1></main>"
        )
    };
    let (normal, alternate, out) = (
        page("in 1s 4s both"),
        page("in 1s 4s alternate both"),
        page("out 1s 4s reverse backwards"),
    );
    let (reverse, turned) = (
        page("in 1s 4s reverse backwards"),
        page("in 1s 4s alternate-reverse both"),
    );
    assert_planted(
        &["1280"],
        &[
            ("/normal", &normal, "appears only after"),
            ("/alternate", &alternate, "appears only after"),
            ("/out", &out, "appears only after"),
        ],
    )?;
    assert_no_line(
        &["1280"],
        &[("/reverse", &reverse), ("/alternate-reverse", &turned)],
        "appears only after",
    )
}

#[test]
fn an_animation_that_the_intro_check_cannot_read_is_skipped_and_the_route_is_measured() -> Fine {
    // The frames of the animation of the text cannot be read, from the start of the page on.
    let odd = |start: &str| {
        format!(
            "<style>@keyframes in{{from{{opacity:0}}}}</style><script>const read = KeyframeEffect.prototype.getKeyframes; KeyframeEffect.prototype.getKeyframes = function () {{ if (this.target.tagName === 'P') throw new Error('odd effect'); return read.call(this); }}; addEventListener('DOMContentLoaded', () => {{ const [other, title] = document.querySelectorAll('p, h1'); {start} }});</script><main style='padding:16px'><p>rye</p><h1>Fresh bread</h1></main>"
        )
    };
    let animate = "other.animate([{opacity:.5},{opacity:1}], 9000);";
    let animated =
        "title.animate([{opacity:0},{opacity:1}], {duration:1000,delay:4000,fill:'backwards'});";
    let sheet = "other.style.animation = 'in 9s';";
    let styled = "title.style.animation = 'in 1s 4s backwards';";
    assert_eq!(
        compared_with(
            &["1280"],
            &[("/animate", &odd(animate)), ("/sheet", &odd(sheet))],
            &[
                ("/animate", &odd(&format!("{animate} {animated}"))),
                ("/sheet", &odd(&format!("{sheet} {styled}"))),
            ],
        )?
        .new_lines()
        .iter()
        .map(|line| (
            line.split(' ').next(),
            line.contains("appears only after 4000 ms")
        ))
        .collect::<Vec<_>>(),
        [(Some("/animate"), true), (Some("/sheet"), true)]
    );
    Ok(())
}

#[test]
fn the_intro_check_that_cannot_read_an_animation_leaves_the_script_of_the_page_running() -> Fine {
    let odd = "<main style='padding:16px'><h1>Fresh bread</h1></main><script type=module>const read = KeyframeEffect.prototype.getKeyframes; KeyframeEffect.prototype.getKeyframes = () => { throw new Error('odd effect') }; document.querySelector('h1').animate([{opacity:.5},{opacity:1}], 100); KeyframeEffect.prototype.getKeyframes = read;</script>";
    let plain = "<main style='padding:16px'><h1>Fresh bread</h1></main>";
    let lines = compared_with(&["1280"], &[("/odd", plain)], &[("/odd", odd)])?.new_lines();
    assert!(lines.is_empty(), "{lines:?}");
    Ok(())
}
