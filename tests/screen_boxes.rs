//! The measures of scroll boxes, rows, blocks, small text, broken button and badge words, late pictures, far ends of rows, blocks on the line of their card and lost fixed bars: for each one planted pages that fail and near-miss pages that pass.
mod command;
mod copied;
mod scratch;
mod screen_app;

use copied::copy_tree;
use hard_eng::screen_run::{Outcome, Plan, run};
use scratch::scratch;
use screen_app::{Reply, browser, data_home, serve, tool};
use std::path::PathBuf;
use std::sync::OnceLock;

type Fine = Result<(), Box<dyn std::error::Error>>;
type Rows<'a> = &'a [(&'static str, &'a str)];

const PICTURE: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='300' height='200'><rect width='300' height='200' fill='#246'/></svg>";

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} p {{ margin: 0 }} button {{ font: inherit; min-width: 44px; min-height: 44px }} * {{ box-sizing: border-box }}
</style></head><body>{body}</body></html>"
    )
}

fn app(pages: Vec<(&'static str, String)>) -> Result<String, std::io::Error> {
    serve(move |path| {
        if path == "/a.svg" {
            let headers = "Content-Type: image/svg+xml\r\n".into();
            return Reply {
                headers,
                ..Reply::ok(PICTURE)
            };
        }
        let found = pages.iter().find(|(route, _)| *route == path);
        found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
    })
}

fn compared(rows: Rows<'_>) -> Result<Outcome, Box<dyn std::error::Error>> {
    let old = page("<p style='padding:16px'><a href=/orders>old</a></p>");
    let base = app(rows.iter().map(|row| (row.0, old.clone())).collect())?;
    let head = app(rows.iter().map(|row| (row.0, page(row.1))).collect())?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "1280"];
    words.extend(browser.iter().map(String::as_str));
    words.extend(rows.iter().flat_map(|row| ["--route", row.0]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

/// A data folder of its own that holds the browser tool, for a start of the program.
fn data() -> Result<PathBuf, Box<dyn std::error::Error>> {
    static DATA: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let linked = DATA.get_or_init(|| {
        let link = || -> Result<PathBuf, Box<dyn std::error::Error>> {
            let data = scratch("screen-boxes-data")?;
            let tool = "tools/agent-browser";
            copy_tree(&data_home()?.join(tool), &data.join("hard-eng").join(tool))?;
            Ok(data)
        };
        link().map_err(|error| error.to_string())
    });
    Ok(linked.clone()?)
}

/// The new lines that the program itself prints for the pages.
fn printed(rows: Rows<'_>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let old = page("<p style='padding:16px'><a href=/orders>old</a></p>");
    let base = app(rows.iter().map(|row| (row.0, old.clone())).collect())?;
    let head = app(rows.iter().map(|row| (row.0, page(row.1))).collect())?;
    let browser = browser()?;
    let mut words = vec![
        "screen", "--base", &base, "--head", &head, "--width", "1280",
    ];
    words.extend(browser.iter().map(String::as_str));
    words.extend(rows.iter().flat_map(|row| ["--route", row.0]));
    let out = command::program()?
        .env("XDG_DATA_HOME", data()?)
        .args(&words)
        .output()?;
    let text = String::from_utf8([out.stdout, out.stderr].concat())?;
    Ok(text
        .lines()
        .filter_map(|line| line.strip_prefix("new: "))
        .map(str::to_owned)
        .collect())
}

/// Each planted page gets a line with the words and none with other words. Each near miss gets no line.
fn judge(words: &str, planted: Rows<'_>, near: Rows<'_>) -> Fine {
    let all: Vec<_> = planted.iter().chain(near).copied().collect();
    judge_lines(words, planted, near, &compared(&all)?.new_lines())
}

fn judge_lines(words: &str, planted: Rows<'_>, near: Rows<'_>, lines: &[String]) -> Fine {
    let of = |route: &str| -> Vec<&String> {
        let start = format!("{route} at ");
        lines
            .iter()
            .filter(|line| line.starts_with(&start))
            .collect()
    };
    let mut wrong = Vec::new();
    for (route, _) in planted {
        let own = of(route);
        if own.is_empty() || !own.iter().all(|line| line.contains(words)) {
            wrong.push(format!("{route} wants `{words}`: {own:?}"));
        }
    }
    let told = near.iter().flat_map(|(route, _)| of(route));
    wrong.extend(told.map(|line| format!("near miss: {line}")));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

fn lines(count: usize) -> String {
    (1..=count)
        .map(|at| format!("<p style='padding:8px 16px'>line {at} of the list</p>"))
        .collect()
}

/// Near misses on one page. Each has a box of its own, so that no rule finds a neighbour beside it.
fn one_page(rows: &[&str]) -> String {
    rows.iter()
        .map(|row| row.replace("<main", "<div").replace("</main>", "</div>"))
        .map(|row| format!("<div style='margin:24px 0'>{row}</div>"))
        .collect()
}

#[test]
fn a_scroll_box_inside_another_one_of_the_same_way_is_new() -> Fine {
    let many = lines(30);
    let inner = format!(
        "<main tabindex=0 style='height:600px;overflow-y:auto'>{many}<section tabindex=0 style='height:300px;overflow-y:auto'>{many}</section></main>"
    );
    let wide = "<p style='width:900px;padding:8px 16px'>a wide line</p>";
    let aside = format!(
        "<main tabindex=0 style='width:600px;overflow-x:auto'><div style='width:1400px'>{wide}<section tabindex=0 style='width:400px;overflow-x:auto'>{wide}</section></div></main>"
    );
    let board = format!(
        "<main tabindex=0 style='display:flex;gap:16px;width:600px;overflow-x:auto'><section tabindex=0 style='flex:none;width:400px;height:400px;overflow-y:auto'>{many}</section><section tabindex=0 style='flex:none;width:400px;height:400px;overflow-y:auto'>{many}</section></main>"
    );
    let on_page =
        format!("{many}<section tabindex=0 style='height:300px;overflow-y:auto'>{many}</section>");
    let short = format!(
        "<main tabindex=0 style='height:600px;overflow-y:auto'><p style='padding:16px'>one</p><section tabindex=0 style='height:300px;overflow-y:auto'>{many}</section></main>"
    );
    let fits = format!(
        "<section tabindex=0 style='height:300px;overflow-y:auto'>{}</section>",
        lines(2)
    );
    let code = format!(
        "<pre tabindex=0 style='margin:16px;height:100px;overflow:auto'>{}</pre>",
        "a line of code\n".repeat(20)
    );
    let around = |inside: &str| {
        format!(
            "<main tabindex=0 style='height:600px;overflow-y:auto;position:relative'>{many}{inside}</main>"
        )
    };
    let note = format!(
        "<textarea aria-label=note style='margin:16px;height:80px'>{}</textarea>",
        "a line\n".repeat(20)
    );
    let editor = format!(
        "<div tabindex=0 contenteditable=true role=textbox aria-label=text style='margin:16px;height:80px;overflow-y:auto;border:1px solid #777;padding:12px'>{many}</div>"
    );
    let options = format!(
        "<ul role=listbox tabindex=0 aria-label=towns style='margin:16px;padding:0;height:200px;overflow-y:auto'>{}</ul>",
        "<li role=option style='padding:8px 16px'>a town</li>".repeat(12)
    );
    let popover = format!(
        "<div tabindex=0 style='position:absolute;top:40px;left:16px;width:300px;height:200px;overflow-y:auto;background:#fff;border:1px solid #777'>{many}</div>"
    );
    let meant = around(&one_page(&[
        &fits, &code, &note, &editor, &options, &popover,
    ]));
    judge(
        "scrolls inside a box that scrolls the same way",
        &[("/list", &inner), ("/aside", &aside)],
        &[
            ("/board", &board),
            ("/page", &on_page),
            ("/short", &short),
            ("/meant", &meant),
        ],
    )
}

#[test]
fn a_list_whose_last_part_no_scroll_brings_into_view_is_new() -> Fine {
    let many = lines(40);
    let shell = |height: &str, end: &str| {
        format!(
            "<div style='height:100vh;overflow:hidden'><header style='height:64px;padding:16px'>Orders</header><main tabindex=0 style='height:{height};overflow-y:auto;{end}'>{many}</main></div>"
        )
    };
    let under = shell("100vh", "");
    let fixed = format!(
        "<div tabindex=0 style='position:fixed;top:64px;left:0;width:300px;height:100vh;overflow-y:auto'>{many}</div>"
    );
    let right = shell("calc(100vh - 64px)", "");
    let padded = shell("100vh", "padding-bottom:80px");
    let page = format!(
        "<p style='padding:16px'>Orders</p><main tabindex=0 style='height:100vh;overflow-y:auto'>{many}</main>"
    );
    let pane = format!(
        "<div tabindex=0 style='height:500px;overflow-y:auto'><p style='padding:16px'>Orders</p><section style='height:500px;overflow-y:hidden'>{}</section></div>",
        lines(3)
    );
    let parked = format!(
        "<p style='padding:16px'>Orders</p><div tabindex=0 style='position:fixed;left:0;top:0;width:300px;height:100vh;overflow-y:auto;transform:translateY(100%)'>{many}</div>"
    );
    let towns = format!(
        "<div tabindex=0 style='position:relative;height:300px;overflow-y:auto'><p style='padding:16px;height:500px'>Orders</p><ul role=listbox tabindex=0 aria-label=towns style='position:absolute;top:200px;left:16px;margin:0;padding:0;width:300px;height:200px;overflow-y:auto;background:#fff;border:1px solid #777'>{}</ul></div>",
        "<li role=option style='padding:8px 16px'>a town</li>".repeat(12)
    );
    let clip = format!(
        "<div style='height:200px;overflow-x:clip'><section tabindex=0 style='height:400px;overflow-y:auto'>{many}</section></div>"
    );
    judge(
        "can never be scrolled into view",
        &[("/under", &under), ("/fixed", &fixed)],
        &[
            ("/right", &right),
            ("/padded", &padded),
            ("/page", &page),
            ("/pane", &pane),
            ("/parked", &parked),
            ("/towns", &towns),
            ("/clip", &clip),
        ],
    )
}

#[test]
fn text_that_a_box_cuts_off_with_no_scroll_is_new() -> Fine {
    let many = lines(40);
    let pane = format!("<section style='height:300px;overflow:hidden'>{many}</section>");
    let held = format!(
        "<style>html, body {{ height: 100%; overflow: hidden }}</style><main>{many}</main>"
    );
    let more = format!(
        "<section style='height:300px;overflow:hidden'>{many}</section><p style='padding:16px'><button aria-expanded=false>Show more</button></p>"
    );
    let clamp = format!(
        "<p style='margin:16px;width:300px;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden'>{}</p>",
        "many words ".repeat(60)
    );
    let fold = format!(
        "<section style='height:0;overflow:hidden'>{many}</section><p style='padding:16px'>end</p>"
    );
    let dialog = format!(
        "<style>body {{ overflow: hidden }}</style><main>{many}</main><div role=dialog aria-modal=true aria-label=Cookies style='position:fixed;left:16px;bottom:16px;width:320px;padding:16px;background:#fff;border:1px solid #777'>We use cookies <button>Fine</button></div>"
    );
    let shell = format!(
        "<style>body {{ overflow: hidden }}</style><main tabindex=0 style='height:100vh;overflow-y:auto'>{many}</main>"
    );
    let slid = format!(
        "<section style='height:200px;overflow:hidden'><div style='transform:translateY(0)'>{many}</div></section>"
    );
    let drawer = "<section style='position:relative;height:200px;overflow:hidden'><p style='padding:16px'>Orders</p><div style='position:absolute;top:100%;left:0;padding:16px'>Sent on Tuesday</div></section>";
    let copy = format!(
        "<section aria-hidden=true style='height:200px;overflow:hidden'>{many}</section><p style='padding:16px'>end</p>"
    );
    let ticker = format!("<section style='height:40px;overflow:hidden'>{many}</section>");
    let clamped = format!(
        "<div style='margin:16px;width:300px;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:3;overflow:hidden'><span>{}</span></div>",
        "many words ".repeat(60)
    );
    let controlled = format!(
        "<p style='padding:16px'><button aria-controls=rest>Read it</button></p><p style='padding:16px'>Orders</p><div><section id=rest style='height:300px;overflow:hidden'>{many}</section></div>"
    );
    let chips = format!(
        "<div style='display:flex;flex-wrap:wrap;gap:8px;width:300px;height:56px;padding:8px;overflow:hidden'>{}</div>",
        "<span style='padding:8px'>a chip</span>".repeat(12)
    );
    let crop = "<div style='width:300px;height:200px;overflow:hidden'><img src=/a.svg alt=map width=300 height=200 style='display:block'><img src=/a.svg alt=map width=300 height=200 style='display:block'></div>";
    let rolling = "<main style='padding:16px'><div style='height:48px;overflow:hidden;font-size:32px'><div style='translate:0 0'><p style='height:48px'>Fresh</p><p style='height:48px'>Warm</p><p style='height:48px'>Dark</p></div></div></main>";
    let rolled = rolling.replace("translate:0 0", "transform:translateY(0)");
    let meant = one_page(&[
        &clamp,
        &fold,
        &slid,
        drawer,
        &copy,
        &ticker,
        &clamped,
        &controlled,
        &chips,
        crop,
        rolling,
        &rolled,
    ]);
    judge(
        "of its text",
        &[("/pane", &pane), ("/held", &held)],
        &[
            ("/more", &more),
            ("/dialog", &dialog),
            ("/shell", &shell),
            ("/meant", &meant),
        ],
    )
}

fn list(row: &str) -> String {
    format!(
        "<main style='width:600px'><ul style='margin:0;padding:0;list-style:none'>{}</ul></main>",
        format!("<li>{row}</li>").repeat(4)
    )
}

fn rows(style: &str, inside: &str) -> String {
    list(&format!(
        "<a href=/orders/7 style='display:block;padding:12px 16px;color:inherit;text-decoration:none;{style}'>{inside}</a>"
    ))
}

const ARROW: &str = "<svg width=16 height=16 aria-hidden=true viewBox='0 0 16 16'><path d='M6 3l5 5-5 5' stroke='#111' fill='none'/></svg>";

#[test]
fn rows_that_open_something_and_look_like_plain_text_are_new() -> Fine {
    let push = |words: &str| {
        list(&format!(
            "<button {words} style='display:block;width:100%;border:0;background:none;text-align:left;padding:12px 16px'>Order 7</button>"
        ))
    };
    let apart = "display:flex;justify-content:space-between";
    let plain = rows("", "Order 7, paid on Monday");
    let hash = plain.replace("/orders/7", "#/orders/7");
    let lead = rows(
        "display:flex;gap:8px",
        &format!("{ARROW}<span>Order 7</span>"),
    );
    let signed = rows(apart, &format!("<span>Order 7</span>{ARROW}"));
    let one_bare = signed.replacen(ARROW, "", 1);
    let pane = "<section aria-label=order style='position:absolute;top:0;left:620px;width:300px'>Order 7 was paid.</section>";
    let choice = push("aria-pressed=false").replacen("</main>", &format!("{pane}</main>"), 1);
    let popup = push("aria-haspopup=dialog");
    let toggles = push("aria-pressed=false");
    let answers = push("");
    let closed = push("aria-haspopup=dialog disabled");
    let part = plain.replace("/orders/7", "#order");
    let single = plain.replacen("/orders/7", "#order", 3);
    let arrow = rows("", "Order 7 ›");
    let link = rows("color:#0645ad", "Order 7");
    let underlined = rows("text-decoration:underline", "Order 7");
    let two = list(
        "<a href=/orders/7 style='color:inherit;text-decoration:none'>Order 7</a> <button>Pay</button>",
    );
    let menu = plain
        .replace("<main", "<nav aria-label=Main")
        .replace("</main>", "</nav>");
    let bar = plain
        .replace("<main style='", "<div style='position:fixed;top:0;left:0;")
        .replace("</main>", "</div>");
    let side = bar.replacen("<a ", "<a aria-current=page ", 1);
    let news = rows("", "<h3 style='margin:0;font:inherit'>A bridge opens</h3>");
    let pill = rows(
        apart,
        "<span>Order 7</span><span style='padding:0 12px;border-radius:12px;background:#dde'>paid</span>",
    );
    let drawn = format!("<style>a::after {{ content: '→'; float: right }}</style>{plain}");
    let away = format!(
        "<p style='padding:16px'>Orders</p><div style='position:absolute;top:80px;left:-700px'>{plain}</div>"
    );
    let meant = one_page(&[
        &signed,
        &toggles,
        &answers,
        &closed,
        &part,
        &single,
        &arrow,
        &link,
        &underlined,
        &two,
        &menu,
        &news,
        &pill,
    ]);
    judge(
        "opens something and looks like plain text",
        &[
            ("/plain", &plain),
            ("/hash", &hash),
            ("/lead", &lead),
            ("/one-bare", &one_bare),
            ("/choice", &choice),
            ("/popup", &popup),
            ("/bar", &bar),
        ],
        &[
            ("/meant", &meant),
            ("/side", &side),
            ("/drawn", &drawn),
            ("/away", &away),
        ],
    )
}

#[test]
fn two_drawn_blocks_with_no_gap_are_new_when_one_is_round() -> Fine {
    let filled = pair("background:#dde;border-radius:12px", "", "");
    let ringed = pair("border:1px solid #777;border-radius:12px", "", "");
    let gap = pair("background:#dde;border-radius:12px", "", "margin-top:8px");
    let joined = pair(
        "border:1px solid #777",
        "border-radius:12px 12px 0 0;border-bottom:0",
        "border-radius:0 0 12px 12px",
    );
    let square = pair("background:#dde", "", "");
    let chosen = pair("border-radius:12px", "background:#dde", "");
    let clear = "<div style='margin:16px;padding:16px;border:1px solid #777;border-radius:8px;width:300px'><button style='display:block;width:100%;border:0;background:none;border-radius:4px;text-align:left'>Profile</button><button style='display:block;width:100%;border:0;background:none;border-radius:4px;text-align:left'>Billing</button></div>";
    let round = "background:#dde;border-radius:12px";
    let unseen = pair(round, "", "visibility:hidden");
    let group = pair(round, "", "")
        .replacen("<main ", "<main><div role=group aria-label=orders ", 1)
        .replacen("</main>", "</div></main>", 1);
    let table = "<table style='margin:16px;border-spacing:0'><tr><td style='padding:16px;background:#dde;border-radius:12px'>7</td></tr></table>".replacen("</tr>", "</tr><tr><td style='padding:16px;background:#dde;border-radius:12px'>14</td></tr>", 1);
    let days = format!(
        "<div role=grid aria-label=days><div role=row>{}</div></div>",
        "<div role=gridcell style='padding:16px;background:#dde;border-radius:12px'>7</div>"
            .repeat(2)
    );
    let bars = "<div style='margin:16px;width:300px'><div style='height:12px;border-radius:6px;background:#246'></div><div style='height:12px;border-radius:6px;background:#789'></div><p>two bars</p></div>";
    let pile = pair(round, "", "margin-top:-12px;border:1px solid #777");
    let bubbles = pair(round, "margin-right:240px", "margin-left:240px");
    let under = pair("background:#dde", "border-radius:12px", "");
    let over = pair("background:#dde", "", "border-radius:12px");
    let inside = "<main style='padding:16px;width:400px'><div style='display:flex;justify-content:flex-end'><p style='flex:1'>Orders</p><button style='border-radius:8px'>New order</button></div><div style='border:1px solid #777;border-radius:8px;padding:16px'>Order 7</div></main>";
    let links = "<main style='padding:16px;width:400px'><p><a href=/a style='display:block;border-radius:8px;padding:12px'><span>Order 7</span></a></p><p><a href=/b style='display:block;border-radius:8px;padding:12px'><span>Order 8</span></a></p></main>";
    let corners = "<main style='padding:16px;width:400px'><p style='padding:16px;background:#dde'>Order 7</p><div style='padding:16px;border:1px solid #777'>Paid on Monday</div></main>";
    let hero = "<main><div style='background:#1e3a8a;color:#fff;padding:48px 16px;border-radius:0 0 32px 32px'>Fresh bread</div><div style='background:#dde;padding:48px 16px'>Our shops</div></main>";
    let steps = "<main style='padding:16px'><div style='display:flex;flex-direction:column;align-items:center;width:40px'><span style='width:32px;height:32px;border-radius:50%;background:#1e3a8a;color:#fff;text-align:center'>1</span><span style='width:4px;height:48px;background:#555'></span><span style='width:32px;height:32px;border-radius:50%;background:#1e3a8a;color:#fff;text-align:center'>2</span></div></main>";
    let label = "<main style='padding:16px;width:400px'><label for=n style='display:block;background:#dde;border-radius:8px;padding:12px'>Name</label><input id=n style='display:block;width:300px;height:44px;font-size:16px;border-radius:8px'></main>";
    // In columns, or the page is high and narrow enough for the rule of a narrow column.
    let meant = format!(
        "<div style='display:grid;grid-template-columns:repeat(3,1fr)'>{}</div>",
        one_page(&[
            &gap, &joined, &square, &chosen, clear, &unseen, &group, &table, &days, bars, &pile,
            &bubbles, links, corners, steps, label,
        ])
    );
    judge(
        "touches the drawn block above it",
        &[
            ("/filled", &filled),
            ("/ringed", &ringed),
            ("/under", &under),
            ("/over", &over),
            ("/inside", inside),
        ],
        &[("/meant", &meant), ("/hero", hero)],
    )
}

#[test]
fn text_under_eleven_pixels_is_new() -> Fine {
    let card = |size: &str, inside: &str| {
        format!(
            "<main style='padding:16px'><p>Orders of today</p><p style='font-size:{size}'>{inside}</p></main>"
        )
    };
    let tiny = card("10px", "sent on Monday");
    let shrunk =
        "<main style='padding:16px'><p>Price<sup style='font-size:.5em'>new</sup></p></main>";
    let least = card("11px", "sent on Monday");
    let hidden = card("10px", "<span style='display:none'>sent on Monday</span>");
    let dot = card("8px", "\u{2022}");
    let initials = card("10px", "<span aria-hidden=true>RS</span>");
    let code = card("10px", "<span>RS</span>");
    let unheard = card("10px", "<span aria-hidden=true>sent on Monday</span>");
    let meant = one_page(&[&least, &hidden, &dot, &initials]);
    judge(
        "less than the least size",
        &[
            ("/tiny", &tiny),
            ("/shrunk", shrunk),
            ("/code", &code),
            ("/unheard", &unheard),
        ],
        &[("/meant", &meant)],
    )
}

#[test]
fn a_button_whose_words_break_into_two_lines_is_new() -> Fine {
    let bar = |button: &str| {
        format!(
            "<main style='padding:16px'><p>Your order is ready.</p><div style='margin-top:16px;display:flex'>{button}</div></main>"
        )
    };
    let drawn =
        "border:1px solid #333;border-radius:6px;background:#fff;color:#111;padding:8px 12px";
    let narrow = bar(&format!(
        "<button style='{drawn};width:100px'>Save the order</button>"
    ));
    let link = bar(&format!(
        "<a href=/x style='{drawn};width:100px'><span>Save the</span> <span>order</span></a>"
    ));
    let styled = bar(&format!(
        "<button style='{drawn};width:100px'><svg aria-hidden=true width=16 height=16><style>.cls-1{{fill:none;stroke:#000;stroke-width:2px}}</style><rect class=cls-1 width=16 height=16 /></svg> Save the order</button>"
    ));
    let unseen = bar(&format!(
        "<button style='{drawn};width:100px'>Save the order<span style='display:none'> while the changes of this form go to the server</span></button>"
    ));
    let wide = bar(&format!("<button style='{drawn}'>Save the order</button>"));
    let unboxed = bar(&format!(
        "<button style='{drawn};width:100px'>Save the order<span style='display:contents'> while the changes of this form go to the server</span></button>"
    ));
    let vector = bar(&format!(
        "<button style='{drawn};width:100px'><svg width=64 height=16><text x=0 y=12 font-size=2>while the changes of this form go to the server</text></svg> Save the order</button>"
    ));
    let icon = bar(&format!(
        "<button style='{drawn}'><svg aria-hidden=true width=16 height=16 style='vertical-align:middle'><rect width=16 height=16 /></svg> Save</button>"
    ));
    let parts = bar(&format!(
        "<button style='{drawn};width:200px'><span style='display:block'>Small box</span><span style='display:block'>4 euro</span></button>"
    ));
    let choice = bar(&format!(
        "<button style='{drawn};width:300px;text-align:left'>Send it to me by post, and tell me by mail on the day it leaves the house</button>"
    ));
    let row = bar(&format!(
        "<button aria-pressed=false style='{drawn};width:150px;text-align:left'>Blood sugar or blood fat</button>"
    ));
    let plain = bar("<a href=/x style='width:100px'>Read more about the order</a>");
    let meant = one_page(&[&wide, &icon, &parts, &choice, &row, &plain]);
    judge(
        "a button whose words break into 2 lines",
        &[
            ("/narrow", &narrow),
            ("/link", &link),
            ("/styled", &styled),
            ("/unseen", &unseen),
        ],
        &[
            ("/meant", &meant),
            ("/unboxed", &unboxed),
            ("/vector", &vector),
        ],
    )
}

#[test]
fn a_badge_whose_words_break_into_two_lines_is_new() -> Fine {
    let cell = |width: &str, inside: &str| {
        format!(
            "<main style='padding:16px'><table><tr><td style='width:{width}'>12 March<br>{inside}</td><td>Order 7</td></tr></table></main>"
        )
    };
    let pill = "border-radius:999px;background:#fde68a;color:#111;padding:2px 8px;font-size:13px";
    let wrapped = cell(
        "70px",
        &format!("<span style='{pill}'>Payment unconfirmed</span>"),
    );
    let block = cell(
        "70px",
        &format!("<span style='{pill};display:inline-block'>Payment unconfirmed</span>"),
    );
    let whole = cell(
        "200px",
        &format!("<span style='{pill};display:inline-block'>Payment unconfirmed</span>"),
    );
    let kept = cell(
        "70px",
        &format!("<span style='{pill};display:inline-block;white-space:nowrap'>Paid</span>"),
    );
    let text = cell(
        "70px",
        "<span>Payment is not yet confirmed by the bank</span>",
    );
    let note = cell(
        "70px",
        &format!(
            "<span style='{pill};display:inline-block'>The bank has not yet sent word that the payment came in</span>"
        ),
    );
    let chat = format!(
        "<main style='padding:16px'><div style='display:flex;flex-direction:column;width:260px;gap:8px'><div style='{pill};max-width:70%'>Sure, see you at the station at six</div></div></main>"
    );
    let tiles = "<main style='padding:16px'><div style='display:grid;grid-template-columns:110px 110px;gap:8px'><div style='background:#f3f4f6;border-radius:8px;padding:8px'>Free returns within 30 days</div><div style='background:#f3f4f6;border-radius:8px;padding:8px'>Two year warranty</div></div></main>";
    let prose = "<main style='padding:16px'><p style='width:360px'>To undo the work, run the command <code style='background:#eee;border-radius:6px'>git worktree remove --force</code> and then switch back.</p></main>";
    let talk = "<main style='padding:16px'><div style='display:flex;width:300px;gap:8px'><img src=/a.svg alt=Avatar width=32 height=32 style='border-radius:50%'><div style='max-width:70%;background:#2563eb;color:#fff;border-radius:16px;padding:8px 12px'>Sure, see you at the station at six</div></div></main>";
    let options = "<main style='padding:16px'><table><tr><td style='width:90px'><code style='background:#eee;border-radius:6px'>--base-digest hex</code></td><td>The digest of the base</td></tr></table></main>";
    let tile = "<main style='padding:16px'><div style='width:90px;background:#f3f4f6;border-radius:8px;padding:8px'>Free returns every day</div></main>";
    let meant = one_page(&[
        &whole, &kept, &text, &note, &chat, tiles, prose, talk, options, tile,
    ]);
    let lined = format!(
        "<main style='padding:16px'><div style='display:flex;width:70px'><span style='{pill}'>Payment unconfirmed</span></div></main>"
    );
    let (full, over) = ("Payment unconfirmed here", "Payment unconfirmed today");
    assert_eq!((full.len(), over.len()), (24, 25));
    let badge = |label: &str| cell("150px", &format!("<span style='{pill}'>{label}</span>"));
    let (longest, too_long) = (badge(full), badge(over));
    let planted = [
        ("/longest", longest.as_str()),
        ("/wrapped", wrapped.as_str()),
        ("/block", block.as_str()),
        ("/lined", lined.as_str()),
    ];
    let near = [("/meant", meant.as_str()), ("/too-long", too_long.as_str())];
    let all: Vec<_> = planted.iter().chain(&near).copied().collect();
    judge_lines(
        "a badge whose words break into 2 lines",
        &planted,
        &near,
        &printed(&all)?,
    )
}

fn pair(both: &str, one: &str, two: &str) -> String {
    format!(
        "<main style='padding:16px;width:400px'><div style='padding:16px;{both};{one}'>Order 7</div><div style='padding:16px;{both};{two}'>Order 8</div></main>"
    )
}

fn picture(style: &str, outer: &str) -> String {
    format!(
        "<main><div style='padding:16px;{outer}'><img src=/a.svg alt=map {style}></div><p style='padding:16px;height:500px'>the text below</p></main>"
    )
}

#[test]
fn a_picture_with_no_size_that_pushes_the_text_is_new() -> Fine {
    let bare = picture("", "");
    let wide = picture(
        "style='display:block;width:100%;max-width:400px;height:auto'",
        "",
    );
    let sized = picture(
        "width=300 height=200 style='max-width:100%;height:auto'",
        "",
    );
    let ratio = picture("style='display:block;width:300px;aspect-ratio:3/2'", "");
    let boxed = picture("", "height:240px");
    let empty = picture("width=0 height=0 style='width:300px;height:auto'", "");
    let share = picture("style='width:300px;height:100%'", "");
    let far = format!("<div style='height:1400px'></div>{bare}");
    let small = picture("style='width:auto;height:24px'", "");
    let last = "<main><p style='padding:16px'>the text above</p><img src=/a.svg alt=map></main>";
    let aside = "<main style='display:flex;padding:16px;gap:16px'><img src=/a.svg alt=map width=300 height=200 style='flex:none;align-self:flex-start'><p style='height:300px'>the text beside</p></main>";
    let inline = bare.replacen(
        "/a.svg",
        &format!("\"data:image/svg+xml,{}\"", PICTURE.replace('#', "%23")),
        1,
    );
    judge(
        "has no size of its own",
        &[
            ("/bare", &bare),
            ("/wide", &wide),
            ("/empty", &empty),
            ("/share", &share),
        ],
        &[
            ("/sized", &sized),
            ("/ratio", &ratio),
            ("/boxed", &boxed),
            ("/far", &far),
            ("/small", &small),
            ("/last", last),
            ("/aside", aside),
            ("/inline", &inline),
        ],
    )
}

fn card(block: &str) -> String {
    format!(
        "<div style='margin:16px;width:400px;border:1px solid #777'><p style='padding:16px'>Order 7</p><div style='background:#dde;padding:12px 16px;{block}'>Paid on Monday</div><p style='padding:16px'>Sent on Tuesday</p></div>"
    )
}

#[test]
fn a_coloured_block_on_the_line_of_its_card_is_new() -> Fine {
    let left = card("margin-right:16px");
    let right = card("margin-left:16px");
    let inset = card("margin:0 16px");
    let band = card("");
    let ruled = card("background:none;border-bottom:1px solid #777;margin-right:16px");
    let ribbon = card("position:absolute;width:100px").replacen(
        "width:400px",
        "position:relative;width:400px",
        1,
    );
    let panes = "<div style='margin:16px;display:flex;width:400px;height:200px;border:1px solid #777'><aside style='width:120px;padding:16px;background:#dde'>Menu</aside><section style='padding:16px'>Order 7</section></div>";
    let bar = "<div style='margin:16px;width:400px;border:1px solid #777'><p style='padding:16px'>Order 7</p><div style='width:160px;height:16px;background:#246'></div><p style='padding:16px'>40 %</p></div>";
    let tag = card("width:max-content;border-radius:0 0 8px 0");
    let callout = card("").replacen("border:1px solid #777", "border-left:4px solid #777", 1);
    judge(
        "is a coloured block on the line of its card",
        &[("/left", &left), ("/right", &right)],
        &[
            ("/inset", &inset),
            ("/band", &band),
            ("/ribbon", &ribbon),
            ("/tag", &tag),
            ("/ruled", &ruled),
            ("/panes", panes),
            ("/bar", bar),
            ("/callout", &callout),
        ],
    )
}

fn barred(outer: &str, bar: &str) -> String {
    format!(
        "<div style='{outer}'><div style='position:fixed;left:0;top:0;width:100%;height:56px;padding:16px;background:#fff;{bar}'>Orders</div><div style='padding-top:56px'>{}</div></div>",
        lines(40)
    )
}

#[test]
fn a_fixed_bar_that_its_parent_carries_away_is_new() -> Fine {
    let words = "is fixed to a parent that is transformed or filtered";
    let moved = barred("transform:translateZ(0)", "");
    let filter = barred("filter:brightness(1)", "");
    let plain = barred("", "");
    let own = barred("", "transform:translateZ(0)");
    let layer = "<p style='padding:16px'>Orders</p><div style='position:fixed;left:16px;bottom:16px;width:300px;height:120px;transform:translateZ(0);background:#fff;border:1px solid #777'><div style='position:fixed;left:16px;top:16px'>Saved</div></div>";
    let menu = format!(
        "<header style='position:sticky;top:0;height:64px;padding:16px;background:#fff;backdrop-filter:blur(8px)'>Shop<nav style='position:fixed;left:0;right:0;top:64px;height:56px;padding:16px;background:#fff'>Orders</nav></header><div style='padding-top:80px'>{}</div>",
        lines(40)
    );
    let whole = "<div style='height:100vh;transform:translateZ(0)'><div style='position:fixed;left:0;top:0;width:100%;height:56px;padding:16px'>Orders</div></div>";
    judge(
        words,
        &[("/moved", &moved), ("/filter", &filter)],
        &[
            ("/plain", &plain),
            ("/own", &own),
            ("/layer", layer),
            ("/menu", &menu),
            ("/whole", whole),
        ],
    )
}

fn orders(list: &str, cells: &str) -> String {
    let row = |at| {
        format!(
            "<li style='padding:12px;border-bottom:1px solid #777'><div style='display:flex;justify-content:space-between'><span>Order {at}</span>{cells}</div></li>"
        )
    };
    let rows: String = (1..=4).map(row).collect();
    format!("<ul style='margin:0;padding:0;list-style:none;{list}'>{rows}</ul>")
}

/// #909
#[test]
fn rows_whose_ends_are_far_apart_on_a_wide_screen_are_new() -> Fine {
    let ends = orders("", "<span>Paid</span>");
    let table = "<table style='width:100%'><tbody><tr><td>Order 1<td align=right>Paid<tr><td>Order 2<td align=right>Paid<tr><td>Order 3<td align=right>Paid</table>";
    let narrow = orders("max-width:900px", "<span>Paid</span>");
    let cells = orders(
        "",
        "<span>Monday</span><span>7 parts</span><span>Paid</span>",
    );
    let dots = orders(
        "",
        "<span style='flex:1;border-bottom:1px dotted #333'></span><span>Paid</span>",
    );
    let two = "<div style='display:flex;justify-content:space-between;padding:12px'><b>Orders</b><span>Help</span></div><div style='display:flex;justify-content:space-between;padding:12px'><b>Open</b><span>7</span></div>";
    judge(
        "between their first and last content",
        &[("/ends", &ends), ("/table", table)],
        &[
            ("/narrow", &narrow),
            ("/cells", &cells),
            ("/dots", &dots),
            ("/two", two),
        ],
    )
}

/// The bars around a table are no rows of one list.
#[test]
fn bars_with_two_ends_around_the_main_part_are_no_list() -> Fine {
    let bar = |tag: &str, left: &str, right: &str| {
        format!(
            "<{tag} style='display:flex;justify-content:space-between;align-items:center;padding:12px 24px'>{left}{right}</{tag}>"
        )
    };
    let button = |text: &str| {
        format!("<button style='height:40px;padding:0 16px;font-size:16px'>{text}</button>")
    };
    let title = bar("div", "<h1 style='margin:0'>Orders</h1>", &button("New"));
    let tools = bar("div", &button("Filter"), &button("Export"));
    let pager = bar("div", "<span>1 to 20 of 300</span>", &button("Next"));
    let table = "<div style='height:400px;padding:24px;border:1px solid #777'>Orders</div>";
    let admin = format!("<div>{title}{tools}{table}{pager}</div>");
    // The same form three times, with the main part between them.
    let parted = format!("<div>{tools}{tools}{table}{tools}</div>");
    let shell = format!(
        "{}{}<main style='height:500px;padding:24px'>Text</main>{}",
        bar("header", "<b>Shop</b>", "<span>Ana</span>"),
        bar("nav", "<span>Home</span>", "<span>Help</span>"),
        bar("footer", "<span>2026 Shop</span>", "<span>Terms</span>"),
    );
    judge(
        "between their first and last content",
        &[],
        &[("/admin", &admin), ("/parted", &parted), ("/shell", &shell)],
    )
}
